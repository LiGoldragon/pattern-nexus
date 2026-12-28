//! The Belief Nexus's Matrix, kept by matrix-engine in the Place's `belief.matrix`: one record
//! per registered source, one per workspace, and the Nexus's own state, each a record of the
//! Matrix root `logos/matrix.logos`. A store writes only the records that changed, in one
//! atomic commit.

use crate::matrix::{EventSequence, NexusState, Source, WorkspaceState};
use crate::predecessor;
use crate::{MemoryError, MemoryImage, MemoryStore};
use matrix_engine::{
    AtomicCommit, Engine, EngineOpen, EngineRecord, EngineStoredRecord, FamilyName, MatrixDefinition,
    MatrixUpgrades, MatrixVersion, QueryPlan, RecordKey, SchemaHash, SchemaVersion, TableDescriptor,
    TableName, TableReference, UpgradeOutcome,
};
use rkyv::api::high::HighDeserializer;
use rkyv::bytecheck::CheckBytes;
use rkyv::rancor::{self, Strategy};
use rkyv::validation::archive::ArchiveValidator;
use rkyv::validation::shared::SharedValidator;
use rkyv::validation::Validator;
use std::path::Path;

/// The Matrix's tables and the key of its one Nexus record. These name the stored format,
/// not anything a person sets: a record whose shape changes takes a new schema label.
const SCHEMA_VERSION: SchemaVersion = SchemaVersion::new(1);
const SOURCES_TABLE: TableName = TableName::new("belief_sources_1");
const SOURCES_FAMILY: &str = "belief-sources";
const SOURCES_SCHEMA: &str = "belief-sources-2";
const PREDECESSOR_SOURCES_SCHEMA: &str = "belief-sources-1";
const WORKSPACES_TABLE: TableName = TableName::new("belief_workspaces_1");
const WORKSPACES_FAMILY: &str = "belief-workspaces";
const WORKSPACES_SCHEMA: &str = "belief-workspaces-1";
const NEXUS_TABLE: TableName = TableName::new("belief_nexus_1");
const NEXUS_FAMILY: &str = "belief-nexus";
const NEXUS_SCHEMA: &str = "belief-nexus-2";
const NEXUS_VERSION: MatrixVersion = MatrixVersion::new(2);
/// The Nexus record as 1.4.x stored it, upgraded on open.
const PREDECESSOR_NEXUS_SCHEMA: &str = "belief-nexus-1";
const PREDECESSOR_NEXUS_VERSION: MatrixVersion = MatrixVersion::new(1);
const NEXUS_KEY: &str = "nexus";

/// The archived form of a record, which the engine checks and reads back.
pub trait ArchivedRecord<Record>:
    rkyv::Deserialize<Record, HighDeserializer<rancor::Error>>
    + for<'validation> CheckBytes<
        Strategy<Validator<ArchiveValidator<'validation>, SharedValidator>, rancor::Error>,
    >
{
}

impl<Record, Archived> ArchivedRecord<Record> for Archived where
    Archived: rkyv::Deserialize<Record, HighDeserializer<rancor::Error>>
        + for<'validation> CheckBytes<
            Strategy<Validator<ArchiveValidator<'validation>, SharedValidator>, rancor::Error>,
        >
{
}

/// A record the Matrix keeps: its table, and the key it stands under.
pub trait Kept:
    EngineStoredRecord
    + rkyv::Archive<Archived: ArchivedRecord<Self>>
    + PartialEq
    + Send
    + Sync
    + 'static
{
    fn descriptor() -> TableDescriptor<Self>;
}

impl EngineRecord for Source {
    fn record_key(&self) -> RecordKey {
        match &self.source_snapshot.source_state {
            // The engine upgrades a row at its existing key. Preserve every old repository key.
            emission_belief_nexus::SourceState::RepositoryState(state) => RecordKey::new(state.repository.0 .0.clone()),
            // NUL cannot occur in a filesystem path: these two key spaces never overlap.
            emission_belief_nexus::SourceState::Directory(path) => RecordKey::new(format!("\0{}", path.0)),
        }
    }
}

impl Kept for Source {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            SOURCES_TABLE,
            FamilyName::new(SOURCES_FAMILY),
            Self::schema_hash(),
        ).with_predecessor::<predecessor::Source>()
    }
}

impl MatrixDefinition for Source {
    fn matrix_version() -> MatrixVersion { MatrixVersion::new(2) }
    fn schema_hash() -> SchemaHash { SchemaHash::for_label(SOURCES_SCHEMA) }
}

impl MatrixDefinition for predecessor::Source {
    fn matrix_version() -> MatrixVersion { MatrixVersion::new(1) }
    fn schema_hash() -> SchemaHash { SchemaHash::for_label(PREDECESSOR_SOURCES_SCHEMA) }
}

impl EngineRecord for WorkspaceState {
    fn record_key(&self) -> RecordKey {
        RecordKey::new(self.furnish_request.workspace.0 .0.clone())
    }
}

impl Kept for WorkspaceState {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            WORKSPACES_TABLE,
            FamilyName::new(WORKSPACES_FAMILY),
            SchemaHash::for_label(WORKSPACES_SCHEMA),
        )
    }
}

impl EngineRecord for NexusState {
    fn record_key(&self) -> RecordKey {
        RecordKey::new(NEXUS_KEY)
    }
}

impl Kept for NexusState {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(NEXUS_TABLE, FamilyName::new(NEXUS_FAMILY), Self::schema_hash())
            .with_predecessor::<predecessor::NexusState>()
    }
}

/// The Nexus record's current definition: its configuration holds only the live settings.
impl MatrixDefinition for NexusState {
    fn matrix_version() -> MatrixVersion {
        NEXUS_VERSION
    }

    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label(NEXUS_SCHEMA)
    }
}

/// The Nexus record's definition as 1.4.x stored it, under the same table and family.
impl MatrixDefinition for predecessor::NexusState {
    fn matrix_version() -> MatrixVersion {
        PREDECESSOR_NEXUS_VERSION
    }

    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label(PREDECESSOR_NEXUS_SCHEMA)
    }
}

/// The Nexus's own record, as the image holds it.
pub trait NexusStateOfImage {
    fn nexus_state(&self) -> NexusState;
}

impl NexusStateOfImage for MemoryImage {
    fn nexus_state(&self) -> NexusState {
        NexusState {
            owner: self.owner.clone(),
            configuration: self.configuration.clone(),
            cleanup_maintenance_vector: self.cleanup_maintenance.clone(),
            event_sequence: EventSequence(self.next_event_sequence),
        }
    }
}

/// The image the Matrix's records make.
pub trait ImageOfRecords {
    fn image(nexus: NexusState, sources: Vec<Source>, workspaces: Vec<WorkspaceState>)
        -> Self;
}

impl ImageOfRecords for MemoryImage {
    fn image(
        nexus: NexusState,
        sources: Vec<Source>,
        workspaces: Vec<WorkspaceState>,
    ) -> Self {
        Self {
            owner: nexus.owner,
            configuration: nexus.configuration,
            sources,
            workspaces,
            cleanup_maintenance: nexus.cleanup_maintenance_vector,
            next_event_sequence: nexus.event_sequence.0,
        }
    }
}

/// The Belief Matrix, open.
pub struct BeliefMatrix {
    engine: Engine,
    sources: TableReference<Source>,
    workspaces: TableReference<WorkspaceState>,
    nexus: TableReference<NexusState>,
    /// What the Matrix holds, once read or written, so a store writes only what changed.
    held: Option<MemoryImage>,
}

/// A Matrix is opened at its path, where its tables are declared.
pub trait MatrixOpening: Sized {
    fn open(path: &Path) -> Result<Self, MemoryError>;
}

/// Both stored families have total typed upgrades.
trait UpgradedTable<Record> {
    fn table(self) -> Result<TableReference<Record>, MemoryError>;
}

impl<Record> UpgradedTable<Record> for UpgradeOutcome<Record, std::convert::Infallible> {
    fn table(self) -> Result<TableReference<Record>, MemoryError> {
        match self {
            Self::Upgraded(receipt) => Ok(receipt.table()),
            Self::AlreadyCurrent(table) => Ok(table),
            Self::Refused(refusal) => match *refusal.reason() {},
            Self::Failed(failure) => {
                eprintln!("Belief Matrix upgrade: {failure:?}");
                Err(MemoryError::Unavailable)
            }
        }
    }
}

impl MatrixOpening for BeliefMatrix {
    fn open(path: &Path) -> Result<Self, MemoryError> {
        let mut engine = Engine::open(
            EngineOpen::new(path, SCHEMA_VERSION)
                .with_family(&Source::descriptor())
                .with_family(&WorkspaceState::descriptor())
                .with_family(&NexusState::descriptor()),
        )
        .map_err(|_| MemoryError::Unavailable)?;
        let sources = engine.upgrade_table::<predecessor::Source, Source>(Source::descriptor()).table()?;
        let workspaces = engine
            .register_table(WorkspaceState::descriptor())
            .map_err(|_| MemoryError::Unavailable)?;
        let nexus = engine.upgrade_table::<predecessor::NexusState, NexusState>(NexusState::descriptor()).table()?;
        Ok(Self {
            engine,
            sources,
            workspaces,
            nexus,
            held: None,
        })
    }
}

/// Every record of one table, in key order.
trait TableReading {
    fn every<Record: Kept>(
        &self,
        table: TableReference<Record>,
    ) -> Result<Vec<Record>, MemoryError>;
}

impl TableReading for BeliefMatrix {
    fn every<Record: Kept>(
        &self,
        table: TableReference<Record>,
    ) -> Result<Vec<Record>, MemoryError> {
        self.engine
            .match_records(QueryPlan::all(table))
            .map(|snapshot| snapshot.records().to_vec())
            .map_err(|_| MemoryError::Corrupt)
    }
}

impl MemoryStore for BeliefMatrix {
    fn load(&mut self) -> Result<Option<MemoryImage>, MemoryError> {
        let Some(nexus) = self.every(self.nexus)?.into_iter().next() else {
            return Ok(None);
        };
        let image = MemoryImage::image(
            nexus,
            self.every(self.sources)?,
            self.every(self.workspaces)?,
        );
        self.held = Some(image.clone());
        Ok(Some(image))
    }

    fn store(&mut self, image: &MemoryImage) -> Result<(), MemoryError> {
        let held = self.held.as_ref();
        let mut commit = self.engine.begin_atomic_commit();
        let nexus = image.nexus_state();
        commit = match held.map(NexusStateOfImage::nexus_state) {
            None => commit.assert(self.nexus, nexus),
            Some(before) if before != nexus => commit.mutate(self.nexus, nexus),
            Some(_) => commit,
        };
        let no_sources = Vec::new();
        commit = Changes::new(
            held.map_or(&no_sources, |before| &before.sources),
            &image.sources,
        )
        .into_commit(commit, self.sources);
        let no_workspaces = Vec::new();
        commit = Changes::new(
            held.map_or(&no_workspaces, |before| &before.workspaces),
            &image.workspaces,
        )
        .into_commit(commit, self.workspaces);
        if commit.operation_count() > 0 {
            self.engine
                .commit_atomic(commit)
                .map_err(|_| MemoryError::Unavailable)?;
        }
        self.held = Some(image.clone());
        Ok(())
    }
}

/// The records of one table before a store and after it.
struct Changes<'image, Record> {
    before: &'image [Record],
    after: &'image [Record],
}

/// The changes between two states of one table.
trait Committing<'image, Record: Kept>: Sized {
    /// The changes from the records before to the records after.
    fn new(before: &'image [Record], after: &'image [Record]) -> Self;

    /// Each record new to the table asserted, each changed one mutated, and each gone retracted.
    fn into_commit(self, commit: AtomicCommit, table: TableReference<Record>) -> AtomicCommit;
}

impl<'image, Record: Kept> Committing<'image, Record> for Changes<'image, Record> {
    fn new(before: &'image [Record], after: &'image [Record]) -> Self {
        Self { before, after }
    }

    fn into_commit(self, mut commit: AtomicCommit, table: TableReference<Record>) -> AtomicCommit {
        for record in self.after {
            let key = record.record_key();
            commit = match self.before.iter().find(|before| before.record_key() == key) {
                None => commit.assert(table, record.clone()),
                Some(before) if before != record => commit.mutate(table, record.clone()),
                Some(_) => commit,
            };
        }
        for before in self.before {
            let key = before.record_key();
            if !self.after.iter().any(|record| record.record_key() == key) {
                commit = commit.retract(table, key);
            }
        }
        commit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matrix::{Configuration, EventSequence, MetaPeers, OrdinaryPeers, SubscriberCapacity};
    use meta_signal_belief_nexus as meta;
    use signal_belief_nexus as wire;

    impl EngineRecord for predecessor::NexusState {
        fn record_key(&self) -> RecordKey {
            RecordKey::new(NEXUS_KEY)
        }
    }

    impl EngineRecord for predecessor::Source {
        fn record_key(&self) -> RecordKey {
            RecordKey::new(self.source_snapshot.repository.0 .0.clone())
        }
    }

    fn original_sources() -> TableDescriptor<predecessor::Source> {
        TableDescriptor::new(SOURCES_TABLE, FamilyName::new(SOURCES_FAMILY), predecessor::Source::schema_hash())
    }

    fn git() -> wire::ExecutablePath {
        wire::ExecutablePath("/example/bin/git".into())
    }

    /// A Nexus record as 1.4.x wrote it: the frame settings set, and the translator's sets
    /// holding retired values around its Git.
    fn predecessor_state() -> predecessor::NexusState {
        predecessor::NexusState {
            owner: wire::Owner::UserId(translator::UserId(1000)),
            configuration: predecessor::Configuration {
                configuration_revision: meta::ConfigurationRevision(19),
                subscriber_capacity_option: Some(SubscriberCapacity(64)),
                ordinary_peers: OrdinaryPeers(wire::PeerList(Vec::new())),
                meta_peers_option: Some(MetaPeers(wire::PeerList(Vec::new()))),
                harness_layout_vector: Vec::new(),
                placement_default_vector: vec![meta::PlacementDefault {
                    kind: wire::Kind::Vision,
                    placement: wire::Placement::Skills,
                }],
                retention_policy: meta::RetentionPolicy::KeepPrevious(meta::PositiveInteger(2)),
                nexus_frame_capacity_option: Some(predecessor::NexusFrameCapacity(predecessor::ByteLimit(8_388_608))),
                nexus_transport_timeout_option: Some(predecessor::NexusTransportTimeout(predecessor::Timeout(70_000))),
                translator_sets: predecessor::TranslatorSets(vec![
                    predecessor::Set::CallTimeout(predecessor::Timeout(70_000)),
                    predecessor::Set::GitExecutable(predecessor::ExecutablePath(git().0)),
                    predecessor::Set::NexusSocket(predecessor::SocketPath("/run/example/belief.sock".into())),
                ]),
            },
            cleanup_maintenance_vector: Vec::new(),
            event_sequence: EventSequence(41),
        }
    }

    /// Writes `state` as 1.4.x did: the three tables, the Nexus record under its first definition.
    fn write_predecessor(path: &Path, state: predecessor::NexusState) {
        let predecessor_descriptor = TableDescriptor::<predecessor::NexusState>::new(
            NEXUS_TABLE,
            FamilyName::new(NEXUS_FAMILY),
            SchemaHash::for_label(PREDECESSOR_NEXUS_SCHEMA),
        );
        let mut engine = Engine::open(
            EngineOpen::new(path, SCHEMA_VERSION)
                .with_family(&original_sources())
                .with_family(&WorkspaceState::descriptor())
                .with_family(&predecessor_descriptor),
        )
        .unwrap();
        engine.register_table(original_sources()).unwrap();
        engine.register_table(WorkspaceState::descriptor()).unwrap();
        let nexus = engine.register_table(predecessor_descriptor).unwrap();
        engine.commit_atomic(engine.begin_atomic_commit().assert(nexus, state)).unwrap();
    }

    #[test]
    fn a_store_1_4_wrote_is_upgraded_on_open_keeping_all_but_the_retired_settings() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("belief.matrix");
        let old = predecessor_state();
        write_predecessor(&path, old.clone());

        let upgraded = BeliefMatrix::open(&path).unwrap().load().unwrap().expect("the Nexus record");
        let expected = Configuration {
            configuration_revision: old.configuration.configuration_revision,
            subscriber_capacity_option: old.configuration.subscriber_capacity_option,
            ordinary_peers: old.configuration.ordinary_peers.clone(),
            meta_peers_option: old.configuration.meta_peers_option.clone(),
            harness_layout_vector: old.configuration.harness_layout_vector.clone(),
            placement_default_vector: old.configuration.placement_default_vector.clone(),
            retention_policy: old.configuration.retention_policy.clone(),
            git_executable_option: Some(emission_belief_nexus::GitExecutable(git())),
        };
        assert_eq!(upgraded.owner, old.owner);
        assert_eq!(upgraded.configuration, expected);
        assert_eq!(upgraded.next_event_sequence, old.event_sequence.0);
        assert!(upgraded.sources.is_empty() && upgraded.workspaces.is_empty());

        let reopened = BeliefMatrix::open(&path).unwrap().load().unwrap();
        assert_eq!(reopened, Some(upgraded), "a second open finds the store already current");
    }
    /// A real store: the Belief Nexus 1.4.5 daemon (3b8102f, on signal 13) wrote
    /// `tests/fixtures/belief-1.4.5.matrix` as a running process, configured over its meta socket
    /// (revision 17), with a registered repository and one furnished workspace. This build opens
    /// it, upgrades the Nexus and source records, and keeps every value.
    #[test]
    fn a_store_the_real_1_4_5_daemon_wrote_is_upgraded_and_its_data_survives() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("belief.matrix");
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/belief-1.4.5.matrix"), &path).unwrap();
        let place = "/tmp/belief-proof.fc9xPs/place145";

        let image = BeliefMatrix::open(&path).unwrap().load().unwrap().expect("the Nexus record");
        assert_eq!(image.owner, wire::Owner::UserId(translator::UserId(1001)));
        assert_eq!(image.next_event_sequence, 2);
        assert!(image.cleanup_maintenance.is_empty());

        let configuration = &image.configuration;
        assert_eq!(configuration.configuration_revision, meta::ConfigurationRevision(17));
        assert_eq!(configuration.subscriber_capacity_option, Some(SubscriberCapacity(2)));
        let peer = |id: &str, process: i64| translator::PeerBinding {
            peer_id: translator::PeerId(id.into()),
            peer_identity: translator::PeerIdentity { user_id: translator::UserId(1001), process_id: translator::ProcessId(process) },
        };
        assert_eq!(configuration.ordinary_peers.0 .0, vec![peer("flow-peer", 4242)]);
        let meta_peers = &configuration.meta_peers_option.as_ref().expect("the meta peers").0 .0;
        assert_eq!(meta_peers.len(), 1);
        assert_eq!(meta_peers[0].peer_id, translator::PeerId("process-test".into()));
        assert_eq!(configuration.harness_layout_vector.len(), 2);
        assert_eq!(configuration.harness_layout_vector[0].harness, wire::Harness::Codex);
        assert_eq!(configuration.harness_layout_vector[1].harness, wire::Harness::Claude);
        assert_eq!(configuration.harness_layout_vector[0].layout.settings_file.0, wire::RelativePath(".codex/config.toml".into()));
        assert_eq!(
            configuration.placement_default_vector,
            vec![
                meta::PlacementDefault { kind: wire::Kind::Spirit, placement: wire::Placement::SystemPrompt },
                meta::PlacementDefault { kind: wire::Kind::Knowledge, placement: wire::Placement::Skills },
            ]
        );
        assert_eq!(configuration.retention_policy, meta::RetentionPolicy::KeepAll);
        // The Git of the 1.4.x translator's sets became the configuration's own.
        assert_eq!(configuration.git_executable_option, Some(emission_belief_nexus::GitExecutable(wire::ExecutablePath("git".into()))));

        let [source] = &image.sources[..] else { panic!("one source: {:?}", image.sources) };
        let emission_belief_nexus::SourceState::RepositoryState(state) = &source.source_snapshot.source_state else {
            panic!("a 1.4.x source is a repository")
        };
        assert_eq!(state.repository.0, wire::Path(format!("{place}/beliefs")));
        assert_eq!(state.source_revision.0, "8dfbf7232cd24934fbfa68ef7adf47952ace219f");
        let mut names: Vec<_> = source.source_snapshot.module_file_vector.iter().map(|file| file.relative_path.0.clone()).collect();
        names.sort();
        assert_eq!(names, vec!["knowledge/witness/0.md", "spirit/core/0.md"]);

        let [workspace] = &image.workspaces[..] else { panic!("one workspace") };
        assert_eq!(workspace.furnish_request.workspace.0 .0, format!("{place}/first"));
        assert_eq!(workspace.configuration_revision, meta::ConfigurationRevision(17));
        assert_eq!(workspace.repository_state_vector, vec![state.clone()]);
        assert!(workspace.furnished_workspace_option.is_some());

        let reopened = BeliefMatrix::open(&path).unwrap().load().unwrap();
        assert_eq!(reopened, Some(image), "a second open finds the store already current");
    }

    #[test]
    fn upgraded_repository_keeps_its_key_when_a_directory_has_the_same_path() {
        use emission_belief_nexus::{ModuleFile, SourceSnapshot, SourceState};
        let temporary = tempfile::tempdir().unwrap();
        let file = temporary.path().join("belief.matrix");
        let old_nexus = predecessor_state();
        write_predecessor(&file, old_nexus.clone());
        let path = wire::Path("/example/modules".into());
        let owner = old_nexus.owner;
        let module = ModuleFile {
            module_name: wire::ModuleName { kind: wire::Kind::Spirit, subject: wire::Subject("same".into()), version: wire::Version(1) },
            relative_path: wire::RelativePath("spirit/same/1.md".into()),
            placement_option: Some(wire::Placement::SystemPrompt),
            content: emission_belief_nexus::Content("committed bytes".into()),
        };
        {
            let old_descriptor = TableDescriptor::<predecessor::NexusState>::new(
                NEXUS_TABLE, FamilyName::new(NEXUS_FAMILY), predecessor::NexusState::schema_hash());
            let mut engine = Engine::open(EngineOpen::new(&file, SCHEMA_VERSION)
                .with_family(&original_sources()).with_family(&WorkspaceState::descriptor())
                .with_family(&old_descriptor)).unwrap();
            let table = engine.register_table(original_sources()).unwrap();
            let old = predecessor::Source { owner: owner.clone(), source_snapshot: predecessor::RepositorySnapshot {
                repository: wire::Repository(path.clone()), source_revision: wire::SourceRevision("before".into()),
                module_files: vec![module.clone()],
            }};
            engine.commit_atomic(engine.begin_atomic_commit().assert(table, old)).unwrap();
        }
        let mut store = BeliefMatrix::open(&file).unwrap();
        let mut image = store.load().unwrap().unwrap();
        let [repository] = &mut image.sources[..] else { panic!("one old source") };
        assert_eq!(repository.owner, owner);
        assert_eq!(repository.source_snapshot.module_file_vector, vec![module]);
        let SourceState::RepositoryState(state) = &mut repository.source_snapshot.source_state else { panic!("the old source was a repository") };
        assert_eq!(state.repository.0, path);
        assert_eq!(state.source_revision.0, "before");
        state.source_revision = wire::SourceRevision("after".into());
        let updated_repository = repository.clone();
        let directory = Source { owner, source_snapshot: SourceSnapshot {
            source_state: SourceState::Directory(path), module_file_vector: Vec::new(),
        }};
        image.sources.push(directory.clone());
        store.store(&image).unwrap();
        drop(store);
        let mut reopened = BeliefMatrix::open(&file).unwrap();
        let mut image = reopened.load().unwrap().unwrap();
        assert_eq!(image.sources.len(), 2);
        assert!(image.sources.contains(&updated_repository));
        assert!(image.sources.contains(&directory));
        image.sources.retain(|source| source != &directory);
        reopened.store(&image).unwrap();
        drop(reopened);
        assert_eq!(BeliefMatrix::open(&file).unwrap().load().unwrap().unwrap().sources, vec![updated_repository]);
    }

}
