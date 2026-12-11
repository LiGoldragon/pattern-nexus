//! The Belief Nexus's Matrix, kept by matrix-engine in the Place's `belief.matrix`: one record
//! per registered source, one per workspace, and the Nexus's own state, each a record of the
//! Matrix root `ethos/matrix.ethos`. A store writes only the records that changed, in one
//! atomic commit.

use crate::matrix::{EventSequence, NexusState, Source, WorkspaceState};
use crate::{MemoryError, MemoryImage, MemoryStore};
use matrix_engine::{
    AtomicCommit, Engine, EngineOpen, EngineRecord, EngineStoredRecord, FamilyName, QueryPlan,
    RecordKey, SchemaHash, SchemaVersion, TableDescriptor, TableName, TableReference,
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
const SOURCES_SCHEMA: &str = "belief-sources-1";
const WORKSPACES_TABLE: TableName = TableName::new("belief_workspaces_1");
const WORKSPACES_FAMILY: &str = "belief-workspaces";
const WORKSPACES_SCHEMA: &str = "belief-workspaces-1";
const NEXUS_TABLE: TableName = TableName::new("belief_nexus_1");
const NEXUS_FAMILY: &str = "belief-nexus";
const NEXUS_SCHEMA: &str = "belief-nexus-1";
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
        RecordKey::new(self.source_snapshot.repository.0 .0.clone())
    }
}

impl Kept for Source {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            SOURCES_TABLE,
            FamilyName::new(SOURCES_FAMILY),
            SchemaHash::for_label(SOURCES_SCHEMA),
        )
    }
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
        TableDescriptor::new(
            NEXUS_TABLE,
            FamilyName::new(NEXUS_FAMILY),
            SchemaHash::for_label(NEXUS_SCHEMA),
        )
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
    fn image(nexus: NexusState, repositories: Vec<Source>, workspaces: Vec<WorkspaceState>)
        -> Self;
}

impl ImageOfRecords for MemoryImage {
    fn image(
        nexus: NexusState,
        repositories: Vec<Source>,
        workspaces: Vec<WorkspaceState>,
    ) -> Self {
        Self {
            owner: nexus.owner,
            configuration: nexus.configuration,
            repositories,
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

impl MatrixOpening for BeliefMatrix {
    fn open(path: &Path) -> Result<Self, MemoryError> {
        let mut engine = Engine::open(
            EngineOpen::new(path, SCHEMA_VERSION)
                .with_family(&Source::descriptor())
                .with_family(&WorkspaceState::descriptor())
                .with_family(&NexusState::descriptor()),
        )
        .map_err(|_| MemoryError::Unavailable)?;
        let sources = engine
            .register_table(Source::descriptor())
            .map_err(|_| MemoryError::Unavailable)?;
        let workspaces = engine
            .register_table(WorkspaceState::descriptor())
            .map_err(|_| MemoryError::Unavailable)?;
        let nexus = engine
            .register_table(NexusState::descriptor())
            .map_err(|_| MemoryError::Unavailable)?;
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
            held.map_or(&no_sources, |before| &before.repositories),
            &image.repositories,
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
