//! Durable orchestration for Belief.
//!
//! Transports supply peer-bound callers and typed values. This crate owns
//! authorization, Memory ordering, source watching, publication recovery and
//! repeat-identifiable subscriptions. Its sockets are served by the serving
//! every Nexus shares (`nexus-serving`), in [`server`].

use belief_nexus_core::{
    BeliefCore, ModuleResolving, PublicationContext, RecoveryOutcome, ResolveError, SnapshotChange, SourceObserving,
    WorkspaceFurnishing, WorkspaceRetrying,
};
pub use belief_nexus_wire::meta_call::Call_Data as MetaCall;
pub use belief_nexus_wire::public_call::Call_Data as PublicCall;
use belief_nexus_wire::meta_call;
use belief_nexus_wire::{Addressing, PlaceNaming, Setting};
use nexus_serving::NexusBootstrap;
use bootstrap::RunningUser;
use carried::EffectEmitting;
use emission_belief_nexus as emission;
use emission_belief_nexus::{ReportingFileFailure as _, SourceIdentifying as _};
use meta_signal_belief_nexus as meta;
use signal_belief_nexus as wire;
use std::{collections::HashMap, path::PathBuf};

pub mod bootstrap;
pub mod carried;
#[path = "matrix.rs"]
mod matrix;
mod predecessor;
pub mod server;
pub mod store;
pub mod watch;

pub use matrix::{
    CleanupMaintenance, Configuration, EventSequence, MetaPeers, NexusState, OrdinaryPeers, Source,
    SubscriberCapacity, SuccessfulGeneration, WorkspaceState,
};
pub use store::{BeliefMatrix, MatrixOpening};

/// One frame of a subscription: the owner's furnished workspaces when it
/// opens, then each furnishing.
pub type Frame = signal::Frame<wire::Workspaces, wire::Furnishing>;

/// What a Nexus starts from: its bootstrap, and what its place's deployment is read from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DaemonBootstrap<D = DeploymentFile> {
    pub nexus: NexusBootstrap,
    pub deployment: D,
}

/// The settings a place starts with: applied by the Nexus at its first start,
/// to a Matrix that holds nothing yet. A Matrix that exists holds the
/// configuration, and its deployment is not read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Deployment(pub Vec<meta::Set>);

/// The Signal file a place's deployment is compiled into, `belief-compile-deployment`'s output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeploymentFile(pub PathBuf);

/// What a place's deployment is read from, read only when the Matrix holds nothing yet.
pub trait DeploymentSource {
    /// The deployment, or why it cannot be read.
    fn deployment(&self) -> Result<Deployment, BootstrapError>;
}

impl DeploymentSource for Deployment {
    fn deployment(&self) -> Result<Deployment, BootstrapError> {
        Ok(self.clone())
    }
}

impl DeploymentSource for DeploymentFile {
    fn deployment(&self) -> Result<Deployment, BootstrapError> {
        use signal::Restorable as _;
        let bytes = std::fs::read(&self.0)
            .map_err(|error| BootstrapError::Deployment(format!("{}: {error}", self.0.display())))?;
        signal::Signal::<Vec<meta::Set>>::from(bytes)
            .restore()
            .map(Deployment)
            .map_err(|error| BootstrapError::Deployment(format!("{}: {error:?}", self.0.display())))
    }
}

/// A memory image the core is rebuilt from.
trait CoreRebuilding {
    /// The core that has observed every source and recovered every workspace the image holds, or `Err` where the image does not make one.
    fn rebuild_core(&self) -> Result<BeliefCore, ()>;
}

impl CoreRebuilding for MemoryImage {
    fn rebuild_core(&self) -> Result<BeliefCore, ()> {
        let mut core = BeliefCore::default();
        for source in &self.sources {
            core.observe(source.source_snapshot.clone().into())
                .map_err(|_| ())?;
        }
        for workspace in &self.workspaces {
            if let Some(successful) = &workspace.furnished_workspace_option {
                if !core.restore_furnished(
                    workspace.furnish_request.clone(),
                    successful.clone(),
                    workspace
                        .repository_state_vector
                        .iter()
                        .map(|state| (state.repository.clone(), state.source_revision.clone()))
                        .collect(),
                ) {
                    return Err(());
                }
            }
            if let Some(pending) = &workspace.publication_option {
                let defaults = workspace.placement_default_vector.iter().map(|value| (value.kind.clone(), value.placement.clone())).collect();
                let plan = core
                    .prepare_furnish_with_defaults(workspace.furnish_request.clone(), &defaults)
                    .map_err(|_| ())?;
                let context = PublicationContext {
                    owner: workspace.owner.clone(),
                    configuration_revision: workspace.configuration_revision,
                    layout: workspace.layout.clone(),
                    retention_policy: workspace.retention_policy.clone(),
                };
                if &core.begin_publication(&plan, context).map_err(|_| ())? != pending {
                    return Err(());
                }
            } else if workspace.furnished_workspace_option.is_none() {
                return Err(());
            }
        }
        Ok(core)
    }
}

/// A bootstrap whose admission the Nexus checks before it has any effect.
trait AdmissionChecking {
    /// Refuses a bootstrap whose admission is not valid.
    fn validate_bootstrap(&self) -> Result<(), BootstrapError>;
}

impl AdmissionChecking for NexusBootstrap {
    fn validate_bootstrap(&self) -> Result<(), BootstrapError> {
        belief_nexus_wire::ValidAdmission::try_from(&self.admission)
            .map_err(|_| BootstrapError::InvalidAdmission)?;
        Ok(())
    }
}

/// The configured peers of the Nexus.
trait PeerOwning {
    /// The owner of the peer whose identity is the caller's, when one is configured.
    fn peer_owner(&self, caller: &translator::Caller) -> Option<wire::Owner>;
}

impl PeerOwning for wire::PeerList {
    fn peer_owner(&self, caller: &translator::Caller) -> Option<wire::Owner> {
        self.0.iter().find(|peer| peer.peer_identity.user_id == caller.user_id && peer.peer_identity.process_id == caller.process_id)
            .map(|peer| wire::Owner::PeerId(peer.peer_id.clone()))
    }
}

/// A failure to resolve module names, refused as the public wire refuses it.
trait ResolveRefusing {
    /// The refusal a caller receives for this failure.
    fn resolve_refusal(self) -> wire::Refusal;
}

impl ResolveRefusing for ResolveError {
    fn resolve_refusal(self) -> wire::Refusal {
        match self {
            ResolveError::Ambiguous { name, sources } => {
                let Some(module_source) = sources.first().cloned() else {
                    return wire::Refusal::NotReady;
                };
                wire::Refusal::SourceFailure(wire::SourceFailure {
                    module_source,
                    source_operation: wire::SourceOperation::Resolving,
                    source_evidence: wire::SourceEvidence::Ambiguous(wire::Ambiguous_Data {
                        module_name: name,
                        module_source_vector: sources,
                    }),
                })
            }
            ResolveError::MissingPlacement(_) => wire::Refusal::NotReady,
        }
    }
}

/// A source the translator refused, as the public wire reports it.
trait SourceRefusing {
    /// The failure a caller receives, at the operation that was attempted.
    fn source_failure(self, operation: wire::SourceOperation) -> wire::SourceFailure;
}

impl SourceRefusing for emission::SourceRefusal {
    fn source_failure(self, operation: wire::SourceOperation) -> wire::SourceFailure {
        wire::SourceFailure {
            module_source: self.module_source,
            source_operation: operation,
            source_evidence: match self.source_evidence {
                emission::SourceEvidence::NotRepository => wire::SourceEvidence::NotRepository,
                emission::SourceEvidence::MainUnavailable => wire::SourceEvidence::MainUnavailable,
                emission::SourceEvidence::RevisionUnavailable => {
                    wire::SourceEvidence::RevisionUnavailable
                }
                emission::SourceEvidence::InvalidModule(value) => wire::SourceEvidence::InvalidModule(wire::InvalidModule {
                    module_name: value.module_name,
                    relative_path: value.relative_path,
                    invalid_placement: match value.invalid_placement {
                        emission::InvalidPlacement::Unknown(value) => wire::InvalidPlacement::Unknown(value),
                        emission::InvalidPlacement::NonScalar => wire::InvalidPlacement::NonScalar,
                        emission::InvalidPlacement::Duplicate => wire::InvalidPlacement::Duplicate,
                    },
                }),
                emission::SourceEvidence::Unreadable(value) => wire::SourceEvidence::Unreadable(wire::Unreadable_Data {
                    path: value.path,
                    string: value.string,
                }),
                emission::SourceEvidence::Translator(value) => wire::SourceEvidence::Translator(value),
            },
        }
    }
}

/// A workspace a file operation was refused for.
trait FileRefusing {
    /// The refusal of staging the workspace's files.
    fn file_refusal(self) -> wire::Refusal;
}

impl FileRefusing for wire::Workspace {
    fn file_refusal(self) -> wire::Refusal {
        wire::Refusal::FileFailure(wire::FileFailure {
            workspace: self,
            file_operation: wire::FileOperation::Staging,
            file_evidence: wire::FileEvidence::PermissionDenied,
        })
    }
}

/// A failure of the Matrix, as the public wire reports it.
trait MatrixFailing {
    /// The failure at the operation that was attempted.
    fn matrix_failure(self, operation: wire::MatrixOperation) -> wire::MatrixFailure;
}

impl MatrixFailing for MemoryError {
    fn matrix_failure(self, operation: wire::MatrixOperation) -> wire::MatrixFailure {
        wire::MatrixFailure {
            matrix_operation: operation,
            matrix_evidence: match self {
                MemoryError::Unavailable => wire::MatrixEvidence::Unavailable,
                MemoryError::Corrupt => wire::MatrixEvidence::Corrupt,
            },
        }
    }
}

/// A Matrix operation that could not be done.
trait MatrixRefusing {
    /// The refusal for the Matrix being unavailable at this operation.
    fn matrix_refusal(self) -> wire::Refusal;
}

impl MatrixRefusing for wire::MatrixOperation {
    fn matrix_refusal(self) -> wire::Refusal {
        wire::Refusal::MatrixFailure(MemoryError::Unavailable.matrix_failure(self))
    }
}

/// A refusal, as the kind of it that is announced.
trait RefusalClassifying {
    /// Which of the refusals this is.
    fn refusal_kind(&self) -> wire::RefusalKind;
}

impl RefusalClassifying for wire::Refusal {
    fn refusal_kind(&self) -> wire::RefusalKind {
        match self {
            wire::Refusal::SourceFailure(_) => wire::RefusalKind::Source,
            wire::Refusal::FileFailure(_) => wire::RefusalKind::File,
            wire::Refusal::MatrixFailure(_) => wire::RefusalKind::Matrix,
            wire::Refusal::NotAuthorized(_) => wire::RefusalKind::NotAuthorized,
            wire::Refusal::SubscriberCapacityReached(_) => {
                wire::RefusalKind::SubscriberCapacityReached
            }
            wire::Refusal::NotReady => wire::RefusalKind::NotReady,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum WatchEvidence {
    Source(wire::SourceFailure),
    Unobserved(nexus::Unobserved),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct WatchFailure {
    repository: wire::Repository,
    source_revision_option: Option<wire::SourceRevision>,
    evidence: WatchEvidence,
}

/// A watch that could not observe a repository.
trait WatchFailing {
    /// The failure of watching a repository whose main is unavailable, at the revision last observed.
    fn unavailable(repository: wire::Repository, revision: Option<wire::SourceRevision>) -> Self;
}

impl WatchFailing for WatchFailure {
    fn unavailable(repository: wire::Repository, revision: Option<wire::SourceRevision>) -> Self {
        WatchFailure {
            repository: repository.clone(),
            source_revision_option: revision,
            evidence: WatchEvidence::Source(wire::SourceFailure {
                module_source: wire::ModuleSource::Repository(repository),
                source_operation: wire::SourceOperation::Watching,
                source_evidence: wire::SourceEvidence::MainUnavailable,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct FakeEffects {
        replies: VecDeque<emission::Outcome>,
        unobserved: Option<nexus::Unobserved>,
        answer_revision: Option<meta::ConfigurationRevision>,
        calls: Vec<emission::Emission>,
        publish_from_query: bool,
        cleanup_failures: usize,
    }

    impl EmissionPort for FakeEffects {
        fn emit(
            &mut self,
            attempt: emission::EmissionAttempt,
        ) -> Result<emission::EmissionAttemptOutcome, nexus::Unobserved> {
            let revision = attempt.configuration_revision;
            let query = attempt.emission;
            self.calls.push(query.clone());
            if let Some(unobserved) = self.unobserved.take() {
                return Err(unobserved);
            }
            let response = if let Some(reply) = self.replies.pop_front() {
                reply
            } else {
                match query {
                    emission::Emission::Publish(publication) if self.publish_from_query => emission::Outcome::Publishing(emission::Publishing::PublicationState(emission::PublicationState {
                        workspace: publication.workspace,
                        publication_identity: emission::PublicationIdentity {
                            generation_id: publication.generation_id,
                            publication_revision: publication.intended_publication.0,
                        },
                    })),
                    emission::Emission::Clean(request) if self.cleanup_failures > 0 => {
                        self.cleanup_failures -= 1;
                        emission::Outcome::Cleaning(emission::Cleaning::FileFailure(wire::FileFailure { workspace: request.workspace, file_operation: wire::FileOperation::Cleaning, file_evidence: wire::FileEvidence::PermissionDenied }))
                    }
                    emission::Emission::Clean(request) => emission::Outcome::Cleaning(emission::Cleaning::CleanupState(emission::CleanupState { workspace: request.workspace, publication_identity: request.publication_identity, cleanup_outcome: emission::CleanupOutcome::Removed })),
                    _ => panic!("missing effect reply"),
                }
            };
            Ok(emission::EmissionAttemptOutcome {
                configuration_revision: self.answer_revision.take().unwrap_or(revision),
                outcome: response,
            })
        }
    }

    #[derive(Default)]
    struct FakeMemory {
        image: Option<MemoryImage>,
        stores: usize,
        fail_at: Option<usize>,
        commit_then_panic_at: Option<usize>,
        committed: Option<Arc<Mutex<Option<MemoryImage>>>>,
    }

    impl MemoryStore for FakeMemory {
        fn load(&mut self) -> Result<Option<MemoryImage>, MemoryError> {
            Ok(self.image.clone())
        }

        fn store(&mut self, image: &MemoryImage) -> Result<(), MemoryError> {
            self.stores += 1;
            if self.fail_at == Some(self.stores) {
                return Err(MemoryError::Unavailable);
            }
            let image = image.clone();
            self.image = Some(image.clone());
            if let Some(committed) = &self.committed {
                *committed.lock().unwrap() = Some(image);
            }
            if self.commit_then_panic_at == Some(self.stores) {
                panic!("simulated process loss after durable commit");
            }
            Ok(())
        }
    }

    fn caller() -> translator::Caller {
        translator::Caller {
            user_id: translator::UserId(1000),
            process_id: translator::ProcessId(44),
        }
    }

    fn peer() -> translator::PeerBinding {
        translator::PeerBinding {
            peer_id: translator::PeerId("client".into()),
            peer_identity: translator::PeerIdentity {
                user_id: translator::UserId(1000),
                process_id: translator::ProcessId(44),
            },
        }
    }

    fn bootstrap() -> DaemonBootstrap<Deployment> {
        DaemonBootstrap {
            nexus: NexusBootstrap {
                place: translator::Place {
                    place_name: translator::PlaceName("unit".into()),
                    runtime: translator::Runtime("/run".into()),
                    state: translator::State("/unused".into()),
                },
                admission: nexus_exchange::Admission {
                    frame_deadline_milliseconds: nexus_exchange::FrameDeadlineMilliseconds(5_000),
                    frame_capacity_bytes: nexus_exchange::FrameCapacityBytes(1_000_000),
                    retry_delay_milliseconds: nexus_exchange::RetryDelayMilliseconds(25),
                },
                peer_identity: translator::PeerIdentity {
                    user_id: translator::UserId(1000),
                    process_id: translator::ProcessId(44),
                },
                instance_id: nexus_serving::InstanceId("unit".into()),
            },
            deployment: Deployment::default(),
        }
    }

    fn layout() -> meta::Layout {
        meta::Layout {
            owned_root: meta::OwnedRoot(wire::RelativePath(".belief".into())),
            generations_directory: meta::GenerationsDirectory(wire::RelativePath(
                "generations".into(),
            )),
            current_link: meta::CurrentLink(wire::RelativePath("current".into())),
            settings_file: meta::SettingsFile(wire::RelativePath(".codex/config.toml".into())),
            instructions_setting: meta::InstructionsSetting("model_instructions_file".into()),
            instructions_file: meta::InstructionsFile(wire::RelativePath("instructions.md".into())),
            skills_directory: meta::SkillsDirectory(wire::RelativePath(".agents/skills".into())),
        }
    }

    fn ready_memory() -> MemoryImage {
        let peer = peer();
        MemoryImage {
            owner: wire::Owner::UserId(translator::UserId(1000)),
            configuration: Configuration {
                configuration_revision: meta::ConfigurationRevision(4),
                subscriber_capacity_option: Some(SubscriberCapacity(1)),
                ordinary_peers: OrdinaryPeers(wire::PeerList(vec![peer.clone()])),
                meta_peers_option: Some(MetaPeers(wire::PeerList(vec![peer.clone()]))),
                harness_layout_vector: vec![meta::HarnessLayout { harness: wire::Harness::Codex, layout: layout() }],
                placement_default_vector: vec![
                    meta::PlacementDefault { kind: wire::Kind::Spirit, placement: wire::Placement::SystemPrompt },
                    meta::PlacementDefault { kind: wire::Kind::Intent, placement: wire::Placement::SystemPrompt },
                    meta::PlacementDefault { kind: wire::Kind::Vision, placement: wire::Placement::Skills },
                    meta::PlacementDefault { kind: wire::Kind::Knowledge, placement: wire::Placement::Skills },
                    meta::PlacementDefault { kind: wire::Kind::Role, placement: wire::Placement::Skills },
                ],
                retention_policy: meta::RetentionPolicy::KeepAll,
                git_executable_option: Some(emission::GitExecutable(wire::ExecutablePath("git".into()))),
            },
            sources: Vec::new(),
            workspaces: Vec::new(),
            cleanup_maintenance: Vec::new(),
            next_event_sequence: 1,
        }
    }

    fn module() -> wire::ModuleName {
        wire::ModuleName {
            kind: wire::Kind::Vision,
            subject: wire::Subject("nexus".into()),
            version: wire::Version(0),
        }
    }

    fn repository() -> wire::Repository {
        wire::Repository(wire::Path("/repo".into()))
    }

    fn other_repository() -> wire::Repository {
        wire::Repository(wire::Path("/z-repo".into()))
    }

    fn repository_module_source() -> wire::ModuleSource {
        wire::ModuleSource::Repository(repository())
    }

    fn other_repository_module_source() -> wire::ModuleSource {
        wire::ModuleSource::Repository(other_repository())
    }

    fn directory_module_source() -> wire::ModuleSource {
        wire::ModuleSource::Directory(wire::Path("/directory".into()))
    }

    fn directory_module() -> wire::ModuleName {
        wire::ModuleName {
            kind: wire::Kind::Vision,
            subject: wire::Subject("directory-only".into()),
            version: wire::Version(0),
        }
    }

    fn snapshot_revision(snapshot: &emission::SourceSnapshot) -> &wire::SourceRevision {
        let emission::SourceState::RepositoryState(state) = &snapshot.source_state else {
            panic!("expected a repository snapshot")
        };
        &state.source_revision
    }

    fn workspace() -> wire::Workspace {
        wire::Workspace(wire::WorkspacePath("/work".into()))
    }

    fn workspace_named(name: &str) -> wire::Workspace {
        wire::Workspace(wire::WorkspacePath(format!("/work/{name}")))
    }

    fn snapshot(revision: &str, content: &str) -> emission::SourceSnapshot {
        emission::SourceSnapshot {
            source_state: emission::SourceState::RepositoryState(wire::RepositoryState {
                repository: repository(),
                source_revision: wire::SourceRevision(revision.into()),
            }),
            module_file_vector: vec![emission::ModuleFile {
                module_name: module(),
                relative_path: wire::RelativePath("vision/nexus/0.md".into()),
                placement_option: None,
                content: emission::Content(content.into()),
            }],
        }
    }

    fn other_snapshot(revision: &str, content: &str) -> emission::SourceSnapshot {
        emission::SourceSnapshot {
            source_state: emission::SourceState::RepositoryState(wire::RepositoryState {
                repository: other_repository(),
                source_revision: wire::SourceRevision(revision.into()),
            }),
            module_file_vector: vec![emission::ModuleFile {
                module_name: wire::ModuleName {
                    kind: wire::Kind::Knowledge,
                    subject: wire::Subject("unrelated".into()),
                    version: wire::Version(0),
                },
                relative_path: wire::RelativePath("knowledge/unrelated/0.md".into()),
                placement_option: None,
                content: emission::Content(content.into()),
            }],
        }
    }

    fn conflicting_snapshot(revision: &str, content: &str) -> emission::SourceSnapshot {
        emission::SourceSnapshot {
            source_state: emission::SourceState::RepositoryState(wire::RepositoryState {
                repository: other_repository(),
                source_revision: wire::SourceRevision(revision.into()),
            }),
            module_file_vector: vec![emission::ModuleFile {
                module_name: module(),
                relative_path: wire::RelativePath("vision/nexus/0.md".into()),
                placement_option: None,
                content: emission::Content(content.into()),
            }],
        }
    }

    fn directory_snapshot(content: &str) -> emission::SourceSnapshot {
        emission::SourceSnapshot {
            source_state: emission::SourceState::Directory(wire::Path("/directory".into())),
            module_file_vector: vec![emission::ModuleFile {
                module_name: directory_module(),
                relative_path: wire::RelativePath("vision/directory-only/0.md".into()),
                placement_option: None,
                content: emission::Content(content.into()),
            }],
        }
    }

    fn furnish_request() -> wire::FurnishRequest {
        wire::FurnishRequest {
            workspace: workspace(),
            harness: wire::Harness::Codex,
            module_name_vector: vec![module()],
        }
    }

    fn furnish_request_named(name: &str) -> wire::FurnishRequest {
        wire::FurnishRequest {
            workspace: workspace_named(name),
            harness: wire::Harness::Codex,
            module_name_vector: vec![module()],
        }
    }

    fn workspace_state(name: &str, owner: &wire::Owner) -> WorkspaceState {
        let configuration = ready_memory().configuration;
        WorkspaceState {
            owner: owner.clone(),
            furnish_request: furnish_request_named(name),
            configuration_revision: configuration.configuration_revision,
            layout: layout(),
            placement_default_vector: configuration.placement_default_vector,
            retention_policy: configuration.retention_policy,
            furnished_workspace_option: None,
            successful_generation_vector: Vec::new(),
            repository_state_vector: Vec::new(),
            publication_option: None,
        }
    }

    fn peer_owner(name: &str) -> wire::Owner {
        wire::Owner::PeerId(translator::PeerId(name.into()))
    }

    fn directory_module_bytes(daemon: &Daemon<FakeEffects, FakeMemory>) -> Vec<u8> {
        let mut core = daemon.memory.rebuild_core().unwrap();
        let defaults = daemon.memory.configuration.placement_default_vector.iter()
            .map(|value| (value.kind.clone(), value.placement.clone()))
            .collect();
        let request = wire::FurnishRequest {
            workspace: workspace_named("directory-index"),
            harness: wire::Harness::Codex,
            module_name_vector: vec![directory_module()],
        };
        let plan = core.prepare_furnish_with_defaults(request, &defaults).unwrap();
        plan.image.skills.into_iter().find(|skill| skill.name == directory_module())
            .expect("the directory module is in the source index").bytes
    }

    fn register(daemon: &mut Daemon<FakeEffects, FakeMemory>) {
        let response = daemon.handle(PublicCall {
            caller: caller(),
            query: wire::Input::Register(repository_module_source()),
        });
        assert!(matches!(response, wire::Output::Registered(_)));
    }

    fn published_after_snapshot(
        daemon: &Daemon<FakeEffects, FakeMemory>,
        next: &emission::SourceSnapshot,
        workspace: &wire::Workspace,
    ) -> emission::Outcome {
        let stored = daemon.workspace(workspace).unwrap();
        let mut core = daemon.memory.rebuild_core().unwrap();
        core.observe(next.clone().into()).unwrap();
        let defaults = stored.placement_default_vector.iter().map(|value| (value.kind.clone(), value.placement.clone())).collect();
        let plan = core.prepare_furnish_with_defaults(stored.furnish_request.clone(), &defaults).unwrap();
        let publication = core.begin_publication(&plan, PublicationContext {
            owner: stored.owner.clone(),
            configuration_revision: stored.configuration_revision,
            layout: stored.layout.clone(),
            retention_policy: stored.retention_policy.clone(),
        }).unwrap();
        emission::Outcome::Publishing(emission::Publishing::PublicationState(emission::PublicationState {
            workspace: workspace.clone(),
            publication_identity: emission::PublicationIdentity {
                generation_id: publication.generation_id,
                publication_revision: publication.intended_publication.0,
            },
        }))
    }

    #[test]
    fn login_owner_survives_cli_pid_changes_and_meta_rejects_other_login() {
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
            ].into(),
            publish_from_query: true,
            ..Default::default()
        };
        let memory = FakeMemory { image: Some(ready_memory()), ..Default::default() };
        let mut daemon = Daemon::start(bootstrap(), effects, memory).unwrap();
        let registered = daemon.handle(PublicCall { caller: caller(), query: wire::Input::Register(repository_module_source()) });
        assert!(matches!(registered, wire::Output::Registered(_)));
        let second = translator::Caller { user_id: translator::UserId(1000), process_id: translator::ProcessId(999) };
        let furnished = daemon.handle(PublicCall { caller: second.clone(), query: wire::Input::Furnish(furnish_request()) });
        assert!(matches!(furnished, wire::Output::Furnished(_)), "same login lost ownership: {furnished:?}");

        let current = daemon.memory.configuration.configuration_revision;
        let configured = daemon.configure(MetaCall { caller: second, query: meta::Input::Configure(meta::ConfigureRequest {
            configuration_revision_option: Some(current), set: meta::Set::SubscriberCapacity(200),
        }) });
        assert!(matches!(configured, meta::Output::Configured(_)));
        let unconditional = daemon.configure(MetaCall { caller: translator::Caller { user_id: translator::UserId(1000), process_id: translator::ProcessId(1001) }, query: meta::Input::Configure(meta::ConfigureRequest {
            configuration_revision_option: None, set: meta::Set::SubscriberCapacity(250),
        }) });
        let expected_revision = daemon.memory.configuration.configuration_revision;
        assert!(matches!(unconditional, meta::Output::Configured(meta::ConfiguredState { configuration_revision, .. }) if configuration_revision == expected_revision));
        let refused = daemon.configure(MetaCall { caller: translator::Caller { user_id: translator::UserId(2000), process_id: translator::ProcessId(999) }, query: meta::Input::Configure(meta::ConfigureRequest {
            configuration_revision_option: Some(daemon.memory.configuration.configuration_revision), set: meta::Set::SubscriberCapacity(300),
        }) });
        assert!(matches!(refused, meta::Output::ConfigureRefused(meta::ConfigurationRefusal::NotAuthorized(_))));
    }

    #[test]
    fn exhausted_configuration_revision_refuses_before_mutating_persisted_memory() {
        let mut image = ready_memory();
        image.configuration.configuration_revision = meta::ConfigurationRevision(i64::MAX);
        let expected = image.clone();
        let memory = FakeMemory { image: Some(image), ..Default::default() };
        let mut daemon = Daemon::start(bootstrap(), FakeEffects::default(), memory).unwrap();

        let response = daemon.configure(MetaCall {
            caller: caller(),
            query: meta::Input::Configure(meta::ConfigureRequest {
                configuration_revision_option: Some(meta::ConfigurationRevision(i64::MAX)),
                set: meta::Set::SubscriberCapacity(200),
            }),
        });

        assert!(matches!(response, meta::Output::ConfigureRefused(meta::ConfigurationRefusal::Unavailable)));
        assert_eq!(daemon.memory, expected);
        assert_eq!(daemon.store.image, Some(expected));
        assert_eq!(daemon.store.stores, 0);
    }

    #[test]
    fn an_admitted_peer_resolves_over_a_repository_another_owner_registered() {
        let mut image = ready_memory();
        let peer_two = translator::PeerBinding { peer_id: translator::PeerId("other".into()), peer_identity: translator::PeerIdentity { user_id: translator::UserId(1000), process_id: translator::ProcessId(55) } };
        image.configuration.ordinary_peers.0 .0.push(peer_two);
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
            ].into(), ..Default::default()
        };
        let memory = FakeMemory { image: Some(image), ..Default::default() };
        let mut daemon = Daemon::start(bootstrap(), effects, memory).unwrap();
        let first = wire::Owner::PeerId(translator::PeerId("client".into()));
        let registered = daemon.handle_as(PublicCall { caller: caller(), query: wire::Input::Register(repository_module_source()) }, first);
        assert!(matches!(registered, wire::Output::Registered(_)));
        let second_caller = translator::Caller { user_id: translator::UserId(1000), process_id: translator::ProcessId(55) };
        let response = daemon.handle_as(PublicCall { caller: second_caller, query: wire::Input::Resolve(vec![module()]) }, wire::Owner::PeerId(translator::PeerId("other".into())));
        assert!(matches!(response, wire::Output::Resolved(_)));
    }

    #[test]
    fn belief_matrix_round_trips_typed_state() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("belief.matrix");
        let mut image = ready_memory();
        image.sources = vec![
            Source { owner: image.owner.clone(), source_snapshot: snapshot("one", "one") },
            Source { owner: image.owner.clone(), source_snapshot: other_snapshot("two", "two") },
        ];
        image.workspaces = vec![
            workspace_state("first", &image.owner),
            workspace_state("second", &image.owner),
        ];
        let mut matrix = BeliefMatrix::open(&path).unwrap();
        matrix.store(&image).unwrap();
        drop(matrix);
        let mut matrix = BeliefMatrix::open(&path).unwrap();
        let loaded = matrix.load().unwrap().unwrap();
        assert_eq!(loaded, image);
        drop(matrix);

        let mut changed = image.clone();
        changed.sources.remove(0);
        changed.workspaces[1].retention_policy = meta::RetentionPolicy::KeepPrevious(meta::PositiveInteger(1));
        changed.next_event_sequence = 7;
        let mut matrix = BeliefMatrix::open(&path).unwrap();
        matrix.load().unwrap();
        matrix.store(&changed).unwrap();
        drop(matrix);
        let mut matrix = BeliefMatrix::open(&path).unwrap();
        let loaded = matrix.load().unwrap().unwrap();
        assert_eq!(loaded, changed);
    }

    #[test]
    fn startup_refuses_persisted_event_cursor_below_its_generated_bound() {
        for invalid in [0, i64::MIN] {
            let mut image = ready_memory();
            image.next_event_sequence = invalid;
            let committed = Arc::new(Mutex::new(None));
            let result = Daemon::start(
                bootstrap(),
                FakeEffects::default(),
                FakeMemory {
                    image: Some(image),
                    committed: Some(committed.clone()),
                    ..Default::default()
                },
            );

            assert!(matches!(result, Err(BootstrapError::CorruptState)));
            assert!(committed.lock().unwrap().is_none());
        }
    }

    #[test]
    fn startup_refuses_persisted_configuration_revision_below_its_generated_bound() {
        for invalid in [-1, i64::MIN] {
            let mut image = ready_memory();
            image.configuration.configuration_revision = meta::ConfigurationRevision(invalid);
            let committed = Arc::new(Mutex::new(None));
            let result = Daemon::start(
                bootstrap(),
                FakeEffects::default(),
                FakeMemory {
                    image: Some(image),
                    committed: Some(committed.clone()),
                    ..Default::default()
                },
            );

            assert!(matches!(result, Err(BootstrapError::CorruptState)));
            assert!(committed.lock().unwrap().is_none());
        }

        let mut zero = ready_memory();
        zero.configuration.configuration_revision = meta::ConfigurationRevision(0);
        let daemon = Daemon::start(
            bootstrap(),
            FakeEffects::default(),
            FakeMemory { image: Some(zero), ..Default::default() },
        ).unwrap();
        assert_eq!(daemon.memory.configuration.configuration_revision, meta::ConfigurationRevision(0));
    }

    #[test]
    fn register_observes_main_again_before_returning() {
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("two", "two"))),
            ]
            .into(),
            ..Default::default()
        };
        let memory = FakeMemory {
            image: Some(ready_memory()),
            ..Default::default()
        };
        let mut daemon = Daemon::start(bootstrap(), effects, memory).unwrap();
        let response = daemon.handle(PublicCall {
            caller: caller(),
            query: wire::Input::Register(repository_module_source()),
        });
        assert_eq!(response, wire::Output::Registered(repository_module_source()));
        assert_eq!(
            snapshot_revision(&daemon.memory.sources[0].source_snapshot),
            &wire::SourceRevision("two".into())
        );
    }

    #[test]
    fn register_rejects_a_snapshot_for_an_unrequested_repository_before_mutation() {
        let effects = FakeEffects {
            replies: [emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(other_snapshot("one", "other")))].into(),
            ..Default::default()
        };
        let initial = ready_memory();
        let memory = FakeMemory {
            image: Some(initial.clone()),
            ..Default::default()
        };
        let mut daemon = Daemon::start(bootstrap(), effects, memory).unwrap();

        let response = daemon.handle(PublicCall {
            caller: caller(),
            query: wire::Input::Register(repository_module_source()),
        });

        assert!(matches!(response, wire::Output::Refused(wire::Refusal::NotReady)));
        assert_eq!(daemon.memory, initial);
        assert_eq!(daemon.store.stores, 0);
        assert_eq!(daemon.effects.calls, vec![emission::Emission::Snapshot(repository_module_source())]);
    }

    #[test]
    fn register_refusals_are_bound_to_the_requested_repository() {
        let wrong_repository = emission::Outcome::Snapshotting(emission::Snapshotting::SourceRefusal(emission::SourceRefusal {
            module_source: other_repository_module_source(),
            source_operation: emission::SourceOperation::ReadingMain,
            source_evidence: emission::SourceEvidence::MainUnavailable,
        }));
        let wrong_variant = emission::Outcome::Publishing(emission::Publishing::PublicationRefusal(emission::PublicationRefusal {
            workspace: workspace(),
            publication_operation: emission::PublicationOperation::StagingGeneration,
            publication_evidence: emission::PublicationEvidence::PermissionDenied,
        }));
        let matching = emission::Outcome::Snapshotting(emission::Snapshotting::SourceRefusal(emission::SourceRefusal {
            module_source: repository_module_source(),
            source_operation: emission::SourceOperation::ReadingMain,
            source_evidence: emission::SourceEvidence::MainUnavailable,
        }));

        // Another repository's refusal is not this request's; another
        // emission's outcome leaves this emission unanswered.
        for (reply, expected) in [
            (wrong_repository, wire::Output::Refused(wire::Refusal::NotReady)),
            (wrong_variant, wire::Output::Unobserved(nexus::Unobserved::Unanswered)),
            (matching, wire::Output::Refused(wire::Refusal::SourceFailure(wire::SourceFailure {
                module_source: repository_module_source(),
                source_operation: wire::SourceOperation::Snapshotting,
                source_evidence: wire::SourceEvidence::MainUnavailable,
            }))),
        ] {
            let initial = ready_memory();
            let expected_resolution = wire::Resolution { found: wire::Found(Vec::new()), missing: wire::Missing(vec![module()]) };
            let mut daemon = Daemon::start(
                bootstrap(),
                FakeEffects { replies: [reply].into(), ..Default::default() },
                FakeMemory { image: Some(initial.clone()), ..Default::default() },
            ).unwrap();

            let response = daemon.handle(PublicCall { caller: caller(), query: wire::Input::Register(repository_module_source()) });

            assert_eq!(response, expected);
            assert_eq!(daemon.memory, initial);
            assert_eq!(daemon.store.image, Some(initial));
            assert_eq!(daemon.store.stores, 0);
            assert_eq!(daemon.core.resolve(&[module()]).unwrap(), expected_resolution);
            assert!(daemon.core.retry_workspaces().is_empty());
        }
    }

    #[test]
    fn an_outcome_at_another_configuration_revision_is_unanswered() {
        let initial = ready_memory();
        let outcome = emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(
            snapshot("one", "one"),
        ));
        let mut daemon = Daemon::start(
            bootstrap(),
            FakeEffects {
                replies: [outcome].into(),
                answer_revision: Some(meta::ConfigurationRevision(
                    initial.configuration.configuration_revision.0 + 1,
                )),
                ..Default::default()
            },
            FakeMemory {
                image: Some(initial.clone()),
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(
            daemon.handle(PublicCall {
                caller: caller(),
                query: wire::Input::Register(repository_module_source()),
            }),
            wire::Output::Unobserved(nexus::Unobserved::Unanswered),
        );
        assert_eq!(daemon.memory, initial);
        assert_eq!(daemon.store.stores, 0);
    }

    #[test]
    fn unreadable_directory_refusal_keeps_its_tag_and_path_evidence() {
        let unreadable = emission::Unreadable_Data {
            path: wire::Path("/directory/vision/witness/0.md".into()),
            string: "permission denied".into(),
        };
        let mut daemon = Daemon::start(
            bootstrap(),
            FakeEffects {
                replies: [emission::Outcome::Snapshotting(emission::Snapshotting::SourceRefusal(
                    emission::SourceRefusal {
                        module_source: directory_module_source(),
                        source_operation: emission::SourceOperation::ReadingTree,
                        source_evidence: emission::SourceEvidence::Unreadable(unreadable.clone()),
                    },
                ))].into(),
                ..Default::default()
            },
            FakeMemory { image: Some(ready_memory()), ..Default::default() },
        ).unwrap();

        let response = daemon.handle(PublicCall {
            caller: caller(),
            query: wire::Input::Register(directory_module_source()),
        });

        assert_eq!(response, wire::Output::Refused(wire::Refusal::SourceFailure(wire::SourceFailure {
            module_source: directory_module_source(),
            source_operation: wire::SourceOperation::Snapshotting,
            source_evidence: wire::SourceEvidence::Unreadable(wire::Unreadable_Data {
                path: unreadable.path,
                string: unreadable.string,
            }),
        })));
        assert!(daemon.memory.sources.is_empty());
        assert_eq!(daemon.store.stores, 0);
    }

    #[test]
    fn register_handoff_ignores_a_snapshot_for_another_repository() {
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(other_snapshot("two", "other"))),
            ]
            .into(),
            ..Default::default()
        };
        let memory = FakeMemory {
            image: Some(ready_memory()),
            ..Default::default()
        };
        let mut daemon = Daemon::start(bootstrap(), effects, memory).unwrap();

        let response = daemon.handle(PublicCall {
            caller: caller(),
            query: wire::Input::Register(repository_module_source()),
        });

        assert!(matches!(
            response,
            wire::Output::Registered(source) if source == repository_module_source()
        ));
        assert_eq!(daemon.memory.sources.len(), 1);
        assert_eq!(daemon.memory.sources[0].source_snapshot, snapshot("one", "one"));
        assert_eq!(daemon.store.stores, 1);
        assert_eq!(daemon.store.image, Some(daemon.memory.clone()));
    }

    #[test]
    fn directory_registration_is_one_shot_and_repository_observation_does_not_touch_it() {
        let mut daemon = Daemon::start(
            bootstrap(),
            FakeEffects {
                replies: [
                    emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(directory_snapshot("directory first bytes"))),
                    emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(other_snapshot("repo one", "repo one bytes"))),
                    emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(other_snapshot("repo one", "repo one bytes"))),
                    emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(other_snapshot("repo two", "repo two bytes"))),
                    emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(directory_snapshot("directory second bytes"))),
                ].into(),
                ..Default::default()
            },
            FakeMemory { image: Some(ready_memory()), ..Default::default() },
        ).unwrap();

        let directory_registration = daemon.handle(PublicCall {
            caller: caller(),
            query: wire::Input::Register(directory_module_source()),
        });
        assert_eq!(directory_registration, wire::Output::Registered(directory_module_source()));
        assert_eq!(daemon.effects.calls, vec![emission::Emission::Snapshot(directory_module_source())],
            "a directory is snapshotted exactly once on registration");
        assert!(daemon.registered_repositories().is_empty(), "directories are not watched repositories");
        assert_eq!(directory_module_bytes(&daemon), b"directory first bytes");

        let repository_registration = daemon.handle(PublicCall {
            caller: caller(),
            query: wire::Input::Register(other_repository_module_source()),
        });
        assert_eq!(repository_registration, wire::Output::Registered(other_repository_module_source()));
        assert_eq!(daemon.registered_repositories(), vec![other_repository()],
            "only repository sources enter the main-watch index");

        let before_observation = daemon.effects.calls.len();
        let observed = daemon.observe_repositories();
        assert!(matches!(
            observed.as_slice(),
            [Event { frame: Frame::Changed(wire::Furnishing::SourceChange(change)), .. }]
                if change.module_source == other_repository_module_source()
        ), "the changed unrelated repository is announced without a directory event: {observed:?}");
        assert_eq!(
            &daemon.effects.calls[before_observation..],
            &[emission::Emission::Snapshot(other_repository_module_source())],
            "observing an unrelated repository must not read the directory again"
        );
        assert_eq!(directory_module_bytes(&daemon), b"directory first bytes",
            "an unrelated repository observation leaves the directory's module index unchanged");

        let re_registered = daemon.handle(PublicCall {
            caller: caller(),
            query: wire::Input::Register(directory_module_source()),
        });
        assert_eq!(re_registered, wire::Output::Registered(directory_module_source()));
        assert_eq!(
            &daemon.effects.calls[daemon.effects.calls.len() - 1..],
            &[emission::Emission::Snapshot(directory_module_source())],
            "directory bytes are read again only when explicitly re-registered"
        );
        assert_eq!(directory_module_bytes(&daemon), b"directory second bytes");
        assert_eq!(daemon.registered_repositories(), vec![other_repository()]);
    }

    #[test]
    fn repeated_register_refurnishes_the_durably_observed_change() {
        let mut daemon = Daemon::start(
            bootstrap(),
            FakeEffects {
                replies: [
                    emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                    emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                ].into(),
                publish_from_query: true,
                ..Default::default()
            },
            FakeMemory { image: Some(ready_memory()), ..Default::default() },
        ).unwrap();
        register(&mut daemon);
        assert!(matches!(
            daemon.handle(PublicCall { caller: caller(), query: wire::Input::Furnish(furnish_request()) }),
            wire::Output::Furnished(_)
        ));
        let events = daemon.events.len();
        let next = snapshot("two", "two");
        let published = published_after_snapshot(&daemon, &next, &workspace());
        daemon.effects.replies.extend([
            emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(next.clone())),
            published,
            emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(next.clone())),
        ]);

        assert!(matches!(
            daemon.handle(PublicCall { caller: caller(), query: wire::Input::Register(repository_module_source()) }),
            wire::Output::Registered(source) if source == repository_module_source()
        ));
        let stored = daemon.workspace(&workspace()).unwrap();
        assert_eq!(stored.furnished_workspace_option.as_ref().unwrap().publication_revision, wire::PublicationRevision(2));
        assert!(stored.publication_option.is_none());
        assert_eq!(stored.repository_state_vector, vec![wire::RepositoryState {
            repository: repository(),
            source_revision: wire::SourceRevision("two".into()),
        }]);
        assert!(matches!(
            daemon.events.get(events..),
            Some([Event { frame: Frame::Changed(wire::Furnishing::FurnishedWorkspace(wire::FurnishedWorkspace {
                publication_revision: wire::PublicationRevision(2),
                ..
            })), .. }])
        ));

        daemon.effects.replies.push_back(emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(next)));
        assert!(daemon.observe_repositories().is_empty());
        assert_eq!(daemon.workspace(&workspace()).unwrap().furnished_workspace_option.as_ref().unwrap().publication_revision, wire::PublicationRevision(2));
    }

    #[test]
    fn repeated_register_refurnish_failure_preserves_prior_success() {
        let mut daemon = Daemon::start(
            bootstrap(),
            FakeEffects {
                replies: [
                    emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                    emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                ].into(),
                publish_from_query: true,
                ..Default::default()
            },
            FakeMemory { image: Some(ready_memory()), ..Default::default() },
        ).unwrap();
        register(&mut daemon);
        assert!(matches!(
            daemon.handle(PublicCall { caller: caller(), query: wire::Input::Furnish(furnish_request()) }),
            wire::Output::Furnished(_)
        ));
        let prior = daemon.workspace(&workspace()).unwrap().furnished_workspace_option.clone().unwrap();
        let events = daemon.events.len();
        let next = snapshot("two", "two");
        daemon.effects.replies.extend([
            emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(next.clone())),
            emission::Outcome::Publishing(emission::Publishing::PublicationRefusal(emission::PublicationRefusal {
                workspace: workspace(),
                publication_operation: emission::PublicationOperation::StagingGeneration,
                publication_evidence: emission::PublicationEvidence::PermissionDenied,
            })),
            emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(next)),
        ]);

        assert!(matches!(
            daemon.handle(PublicCall { caller: caller(), query: wire::Input::Register(repository_module_source()) }),
            wire::Output::Registered(_)
        ));
        let stored = daemon.workspace(&workspace()).unwrap();
        assert_eq!(stored.furnished_workspace_option, Some(prior));
        assert!(stored.publication_option.is_some());
        assert!(matches!(
            daemon.events.get(events..),
            Some([Event { frame: Frame::Changed(wire::Furnishing::RefurnishFailure(wire::RefurnishFailure {
                workspace: failed_workspace,
                refusal_kind: wire::RefusalKind::File,
            })), .. }]) if failed_workspace == &workspace()
        ));
    }

    #[test]
    fn repeated_register_store_failure_rolls_back_before_refurnish() {
        let mut daemon = Daemon::start(
            bootstrap(),
            FakeEffects {
                replies: [
                    emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                    emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                ].into(),
                publish_from_query: true,
                ..Default::default()
            },
            FakeMemory { image: Some(ready_memory()), ..Default::default() },
        ).unwrap();
        register(&mut daemon);
        assert!(matches!(
            daemon.handle(PublicCall { caller: caller(), query: wire::Input::Furnish(furnish_request()) }),
            wire::Output::Furnished(_)
        ));
        let before = daemon.memory.clone();
        let stores = daemon.store.stores;
        let publishes = daemon.effects.calls.iter().filter(|query| matches!(query, emission::Emission::Publish(_))).count();
        daemon.store.fail_at = Some(stores + 1);
        daemon.effects.replies.push_back(emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("two", "two"))));

        assert!(matches!(
            daemon.handle(PublicCall { caller: caller(), query: wire::Input::Register(repository_module_source()) }),
            wire::Output::Refused(wire::Refusal::MatrixFailure(wire::MatrixFailure {
                matrix_operation: wire::MatrixOperation::Recording,
                ..
            }))
        ));
        assert_eq!(daemon.memory, before);
        assert_eq!(daemon.store.image, Some(before));
        assert_eq!(daemon.store.stores, stores + 1);
        assert_eq!(daemon.effects.calls.iter().filter(|query| matches!(query, emission::Emission::Publish(_))).count(), publishes);
        assert_eq!(daemon.core.resolve(&[module()]).unwrap().found.0, vec![module()]);
    }

    #[test]
    fn pending_is_durable_before_publish_and_post_pointer_failure_keeps_it() {
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
            ]
            .into(),
            publish_from_query: true,
            ..Default::default()
        };
        let memory = FakeMemory {
            image: Some(ready_memory()),
            ..Default::default()
        };
        let mut daemon = Daemon::start(bootstrap(), effects, memory).unwrap();
        register(&mut daemon);
        daemon.store.fail_at = Some(daemon.store.stores + 2);
        let response = daemon.handle(PublicCall {
            caller: caller(),
            query: wire::Input::Furnish(furnish_request()),
        });
        assert!(matches!(
            response,
            wire::Output::MatrixAfterPublication(_)
        ));
        assert!(daemon.memory.workspaces[0].publication_option.is_some());
        assert!(daemon.store.image.as_ref().unwrap().workspaces[0]
            .publication_option
            .is_some());
    }

    #[test]
    fn exact_pending_recovers_after_restart() {
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
            ]
            .into(),
            publish_from_query: true,
            ..Default::default()
        };
        let memory = FakeMemory {
            image: Some(ready_memory()),
            ..Default::default()
        };
        let mut first = Daemon::start(bootstrap(), effects, memory).unwrap();
        register(&mut first);
        first.store.fail_at = Some(first.store.stores + 2);
        first.handle(PublicCall {
            caller: caller(),
            query: wire::Input::Furnish(furnish_request()),
        });
        let durable = first.store.image.clone().unwrap();
        let pending = durable.workspaces[0].publication_option.clone().unwrap();
        let inspection = emission::PublicationInspection {
            workspace: workspace(),
            publication_identity_option: Some(emission::PublicationIdentity {
                generation_id: pending.generation_id.clone(),
                publication_revision: pending.intended_publication.0,
            }),
            publication_manifest_option: Some(emission::PublicationManifest {
                generation_id: pending.generation_id,
                intended_publication: pending.intended_publication,
                repository_states: pending.repository_states,
                found_modules: pending.found_modules,
                missing_modules: pending.missing_modules,
            }),
        };
        let effects = FakeEffects {
            replies: [emission::Outcome::Inspecting(emission::Inspecting::PublicationInspection(inspection))].into(),
            ..Default::default()
        };
        let memory = FakeMemory {
            image: Some(durable),
            ..Default::default()
        };
        let second = Daemon::start(bootstrap(), effects, memory).unwrap();
        assert!(second.memory.workspaces[0].publication_option.is_none());
        assert!(second.memory.workspaces[0].furnished_workspace_option.is_some());
        assert!(second.effects.calls.iter().all(|query| {
            !matches!(query, emission::Emission::Publish(_))
        }));
    }

    #[test]
    fn startup_reconciles_the_source_commit_crash_window() {
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
            ]
            .into(),
            publish_from_query: true,
            ..Default::default()
        };
        let memory = FakeMemory { image: Some(ready_memory()), ..Default::default() };
        let mut daemon = Daemon::start(bootstrap(), effects, memory).unwrap();
        register(&mut daemon);
        assert!(matches!(
            daemon.handle(PublicCall { caller: caller(), query: wire::Input::Furnish(furnish_request()) }),
            wire::Output::Furnished(_)
        ));
        let old = daemon.memory.workspaces[0].furnished_workspace_option.clone().unwrap();
        let committed = Arc::new(Mutex::new(None));
        daemon.store.committed = Some(committed.clone());
        daemon.store.commit_then_panic_at = Some(daemon.store.stores + 1);
        daemon.effects.replies.push_back(emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("two", "two"))));
        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| daemon.observe_repositories()));
        assert!(panic.is_err(), "fixture must stop after the newer source snapshot is durable");

        let durable = committed.lock().unwrap().clone().unwrap();
        assert_eq!(snapshot_revision(&durable.sources[0].source_snapshot), &wire::SourceRevision("two".into()));
        assert_eq!(durable.workspaces[0].furnished_workspace_option, Some(old.clone()));
        assert!(durable.workspaces[0].publication_option.is_none());

        let effects = FakeEffects { publish_from_query: true, ..Default::default() };
        let restarted = Daemon::start(
            bootstrap(),
            effects,
            FakeMemory { image: Some(durable), ..Default::default() },
        )
        .unwrap();
        let recovered = restarted.memory.workspaces[0].furnished_workspace_option.as_ref().unwrap();
        assert_ne!(recovered.generation_id, old.generation_id);
        assert_eq!(recovered.publication_revision, wire::PublicationRevision(2));
        assert!(restarted.memory.workspaces[0].publication_option.is_none());
        assert_eq!(
            restarted.effects.calls.iter().filter(|query| matches!(query, emission::Emission::Publish(_))).count(),
            1
        );
    }

    #[test]
    fn startup_reconciles_each_affected_workspace_once() {
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
            ]
            .into(),
            publish_from_query: true,
            ..Default::default()
        };
        let mut daemon = Daemon::start(
            bootstrap(),
            effects,
            FakeMemory { image: Some(ready_memory()), ..Default::default() },
        )
        .unwrap();
        register(&mut daemon);
        for name in ["first", "second"] {
            assert!(matches!(
                daemon.handle(PublicCall { caller: caller(), query: wire::Input::Furnish(furnish_request_named(name)) }),
                wire::Output::Furnished(_)
            ));
        }
        let mut durable = daemon.memory.clone();
        durable.sources[0].source_snapshot = snapshot("two", "two");

        let restarted = Daemon::start(
            bootstrap(),
            FakeEffects { publish_from_query: true, ..Default::default() },
            FakeMemory { image: Some(durable), ..Default::default() },
        )
        .unwrap();
        assert_eq!(
            restarted.effects.calls.iter().filter(|query| matches!(query, emission::Emission::Publish(_))).count(),
            2
        );
        assert!(restarted.memory.workspaces.iter().all(|workspace| {
            workspace.publication_option.is_none()
                && workspace.furnished_workspace_option.as_ref().is_some_and(|value| value.publication_revision == wire::PublicationRevision(2))
        }));
    }

    #[test]
    fn ambiguous_settled_workspace_starts_and_preserves_its_success() {
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
            ]
            .into(),
            publish_from_query: true,
            ..Default::default()
        };
        let mut daemon = Daemon::start(
            bootstrap(),
            effects,
            FakeMemory { image: Some(ready_memory()), ..Default::default() },
        )
        .unwrap();
        register(&mut daemon);
        assert!(matches!(
            daemon.handle(PublicCall { caller: caller(), query: wire::Input::Furnish(furnish_request()) }),
            wire::Output::Furnished(_)
        ));
        let prior = daemon.memory.workspaces[0].furnished_workspace_option.clone().unwrap();
        let mut durable = daemon.memory.clone();
        durable.sources.push(Source {
            owner: wire::Owner::UserId(caller().user_id),
            source_snapshot: conflicting_snapshot("other", "ambiguous"),
        });

        let restarted = Daemon::start(
            bootstrap(),
            FakeEffects::default(),
            FakeMemory { image: Some(durable), ..Default::default() },
        )
        .expect("settled success with newly ambiguous sources is retry refusal, not corrupt Memory");
        assert_eq!(restarted.memory.workspaces[0].furnished_workspace_option, Some(prior));
        assert!(restarted.memory.workspaces[0].publication_option.is_none());
        assert!(restarted.events.iter().any(|event| matches!(
            event.frame,
            Frame::Changed(wire::Furnishing::RefurnishFailure(wire::RefurnishFailure { refusal_kind: wire::RefusalKind::Source, .. }))
        )));
        assert!(restarted.effects.calls.iter().all(|query| !matches!(query, emission::Emission::Publish(_))));
    }

    #[test]
    fn startup_retry_memory_failure_is_typed_and_the_next_restart_retries() {
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
            ]
            .into(),
            publish_from_query: true,
            ..Default::default()
        };
        let mut daemon = Daemon::start(
            bootstrap(),
            effects,
            FakeMemory { image: Some(ready_memory()), ..Default::default() },
        )
        .unwrap();
        register(&mut daemon);
        assert!(matches!(
            daemon.handle(PublicCall { caller: caller(), query: wire::Input::Furnish(furnish_request()) }),
            wire::Output::Furnished(_)
        ));
        let prior = daemon.memory.workspaces[0].furnished_workspace_option.clone().unwrap();
        let mut durable = daemon.memory.clone();
        durable.sources[0].source_snapshot = snapshot("two", "two");

        let failed = Daemon::start(
            bootstrap(),
            FakeEffects { publish_from_query: true, ..Default::default() },
            FakeMemory { image: Some(durable), fail_at: Some(1), ..Default::default() },
        )
        .unwrap();
        assert_eq!(failed.memory.workspaces[0].furnished_workspace_option, Some(prior));
        assert!(failed.memory.workspaces[0].publication_option.is_none());
        assert!(failed.events.iter().any(|event| matches!(
            event.frame,
            Frame::Changed(wire::Furnishing::RefurnishFailure(wire::RefurnishFailure { refusal_kind: wire::RefusalKind::Matrix, .. }))
        )));
        assert!(failed.effects.calls.iter().all(|query| !matches!(query, emission::Emission::Publish(_))));

        let durable = failed.store.image.clone().unwrap();
        let recovered = Daemon::start(
            bootstrap(),
            FakeEffects { publish_from_query: true, ..Default::default() },
            FakeMemory { image: Some(durable), ..Default::default() },
        )
        .unwrap();
        assert_eq!(
            recovered.effects.calls.iter().filter(|query| matches!(query, emission::Emission::Publish(_))).count(),
            1
        );
        assert!(recovered.memory.workspaces[0].publication_option.is_none());
        assert_eq!(
            recovered.memory.workspaces[0].furnished_workspace_option.as_ref().unwrap().publication_revision,
            wire::PublicationRevision(2)
        );
    }

    #[test]
    fn current_successful_basis_is_quiet_on_startup() {
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
            ]
            .into(),
            publish_from_query: true,
            ..Default::default()
        };
        let mut daemon = Daemon::start(
            bootstrap(),
            effects,
            FakeMemory { image: Some(ready_memory()), ..Default::default() },
        )
        .unwrap();
        register(&mut daemon);
        assert!(matches!(
            daemon.handle(PublicCall { caller: caller(), query: wire::Input::Furnish(furnish_request()) }),
            wire::Output::Furnished(_)
        ));

        let restarted = Daemon::start(
            bootstrap(),
            FakeEffects::default(),
            FakeMemory { image: Some(daemon.memory), ..Default::default() },
        )
        .unwrap();
        assert!(restarted.effects.calls.is_empty());
        assert!(restarted.memory.workspaces[0].publication_option.is_none());
    }

    #[test]
    fn unchanged_watch_is_quiet_and_subscriber_capacity_counts_active() {
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
            ]
            .into(),
            ..Default::default()
        };
        let memory = FakeMemory {
            image: Some(ready_memory()),
            ..Default::default()
        };
        let mut daemon = Daemon::start(bootstrap(), effects, memory).unwrap();
        register(&mut daemon);
        assert!(daemon.observe_repositories().is_empty());
        let first = daemon.subscribe(wire::Owner::UserId(caller().user_id)).unwrap();
        assert!(matches!(
            daemon.subscribe(wire::Owner::UserId(caller().user_id)),
            Err(wire::Refusal::SubscriberCapacityReached(1))
        ));
        daemon.unsubscribe(first.id);
        assert!(daemon.subscribe(wire::Owner::UserId(caller().user_id)).is_ok());
    }

    #[test]
    fn exhausted_event_sequence_refuses_or_drops_before_any_change() {
        let mut image = ready_memory();
        image.next_event_sequence = i64::MAX;
        let expected = image.clone();
        let mut daemon = Daemon::start(
            bootstrap(),
            FakeEffects::default(),
            FakeMemory { image: Some(image), ..Default::default() },
        )
        .unwrap();
        let owner = wire::Owner::UserId(caller().user_id);

        let refused = daemon.subscribe(owner.clone()).unwrap_err();
        assert!(matches!(
            refused,
            wire::Refusal::MatrixFailure(wire::MatrixFailure {
                matrix_operation: wire::MatrixOperation::Recording,
                ..
            })
        ));
        assert_eq!(daemon.memory, expected);
        assert_eq!(daemon.next_subscriber, 1);
        assert!(daemon.subscribers.is_empty());
        assert_eq!(daemon.store.stores, 0);

        daemon.event(owner, Frame::Opened(wire::Workspaces(Vec::new())));
        assert_eq!(daemon.memory, expected);
        assert!(daemon.events.is_empty());
        assert_eq!(daemon.store.stores, 0);
    }

    #[test]
    fn last_reservable_event_precedes_exhaustion_without_partial_subscription() {
        let mut image = ready_memory();
        image.configuration.subscriber_capacity_option = Some(SubscriberCapacity(2));
        image.next_event_sequence = i64::MAX - 1;
        let mut daemon = Daemon::start(
            bootstrap(),
            FakeEffects::default(),
            FakeMemory { image: Some(image), ..Default::default() },
        )
        .unwrap();
        let owner = wire::Owner::UserId(caller().user_id);

        let subscription = daemon.subscribe(owner.clone()).unwrap();
        assert_eq!(subscription.initial.sequence, i64::MAX - 1);
        assert_eq!(daemon.memory.next_event_sequence, i64::MAX);
        assert_eq!(daemon.store.stores, 1);
        let expected = daemon.memory.clone();

        let refused = daemon.subscribe(owner).unwrap_err();
        assert!(matches!(
            refused,
            wire::Refusal::MatrixFailure(wire::MatrixFailure {
                matrix_operation: wire::MatrixOperation::Recording,
                ..
            })
        ));
        assert_eq!(daemon.memory, expected);
        assert_eq!(daemon.next_subscriber, 2);
        assert_eq!(daemon.subscribers.len(), 1);
        assert_eq!(daemon.store.stores, 1);
    }

    #[test]
    fn exhausted_subscriber_id_refuses_before_event_or_subscription_change() {
        let image = ready_memory();
        let expected = image.clone();
        let mut daemon = Daemon::start(
            bootstrap(),
            FakeEffects::default(),
            FakeMemory { image: Some(image), ..Default::default() },
        )
        .unwrap();
        daemon.next_subscriber = i64::MAX;

        let refused = daemon
            .subscribe(wire::Owner::UserId(caller().user_id))
            .unwrap_err();

        assert!(matches!(
            refused,
            wire::Refusal::MatrixFailure(wire::MatrixFailure {
                matrix_operation: wire::MatrixOperation::Recording,
                ..
            })
        ));
        assert_eq!(daemon.memory, expected);
        assert_eq!(daemon.next_subscriber, i64::MAX);
        assert!(daemon.subscribers.is_empty());
        assert_eq!(daemon.store.stores, 0);
    }

    #[test]
    fn failed_subscription_recording_rolls_back_id_cursor_and_subscriber() {
        let image = ready_memory();
        let expected = image.clone();
        let mut daemon = Daemon::start(
            bootstrap(),
            FakeEffects::default(),
            FakeMemory {
                image: Some(image),
                fail_at: Some(1),
                ..Default::default()
            },
        )
        .unwrap();
        let owner = wire::Owner::UserId(caller().user_id);

        let refused = daemon.subscribe(owner.clone()).unwrap_err();
        assert!(matches!(
            refused,
            wire::Refusal::MatrixFailure(wire::MatrixFailure {
                matrix_operation: wire::MatrixOperation::Recording,
                ..
            })
        ));
        assert_eq!(daemon.memory, expected);
        assert_eq!(daemon.next_subscriber, 1);
        assert!(daemon.subscribers.is_empty());
        assert_eq!(daemon.store.stores, 1);
        assert_eq!(daemon.store.image, Some(expected));

        daemon.store.fail_at = None;
        let subscription = daemon.subscribe(owner).unwrap();
        assert_eq!(subscription.id, 1);
        assert_eq!(subscription.initial.sequence, 1);
        assert_eq!(daemon.memory.next_event_sequence, 2);
        assert_eq!(daemon.next_subscriber, 2);
        assert_eq!(daemon.subscribers.len(), 1);
        assert_eq!(daemon.store.stores, 2);
    }

    #[test]
    fn changed_watch_announces_only_successful_publication() {
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
            ]
            .into(),
            publish_from_query: true,
            ..Default::default()
        };
        let memory = FakeMemory {
            image: Some(ready_memory()),
            ..Default::default()
        };
        let mut daemon = Daemon::start(bootstrap(), effects, memory).unwrap();
        register(&mut daemon);
        assert!(matches!(
            daemon.handle(PublicCall {
                caller: caller(),
                query: wire::Input::Furnish(furnish_request()),
            }),
            wire::Output::Furnished(_)
        ));
        daemon
            .effects
            .replies
            .push_back(emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("two", "two"))));
        let events = daemon.observe_repositories();
        assert_eq!(events.len(), 2);
        assert!(matches!(&events[0].frame, Frame::Changed(wire::Furnishing::FurnishedWorkspace(_))));
        let Frame::Changed(wire::Furnishing::SourceChange(change)) = &events[1].frame else {
            panic!("a source's move is announced after its furnishing: {:?}", events[1].frame);
        };
        assert_eq!(change.module_source, repository_module_source());
        assert_eq!(change.changed_modules.0, vec![module()]);
        assert_eq!(change.refurnished_workspaces.0, vec![workspace()]);
        assert_eq!(
            snapshot_revision(&daemon.memory.sources[0].source_snapshot),
            &wire::SourceRevision("two".into())
        );
    }

    #[test]
    fn watch_mismatch_preserves_every_repository_and_workspace() {
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(other_snapshot("other-one", "other"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(other_snapshot("other-one", "other"))),
            ]
            .into(),
            publish_from_query: true,
            ..Default::default()
        };
        let memory = FakeMemory {
            image: Some(ready_memory()),
            ..Default::default()
        };
        let mut daemon = Daemon::start(bootstrap(), effects, memory).unwrap();
        register(&mut daemon);
        assert!(matches!(
            daemon.handle(PublicCall {
                caller: caller(),
                query: wire::Input::Register(other_repository_module_source()),
            }),
            wire::Output::Registered(_)
        ));
        assert!(matches!(
            daemon.handle(PublicCall {
                caller: caller(),
                query: wire::Input::Furnish(furnish_request()),
            }),
            wire::Output::Furnished(_)
        ));
        let before = daemon.memory.clone();
        let stores = daemon.store.stores;

        daemon.effects.replies.extend([
            emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(other_snapshot("other-two", "malformed"))),
            emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(other_snapshot("other-one", "other"))),
        ]);
        assert!(daemon.observe_repositories().is_empty());
        assert_eq!(daemon.memory, before);
        assert_eq!(daemon.store.stores, stores);
        assert_eq!(
            daemon.watch_failures,
            vec![WatchFailure::unavailable(repository(), Some(wire::SourceRevision("one".into())))]
        );
    }

    #[test]
    fn watch_keeps_an_unobserved_emission_as_transport_evidence() {
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
            ]
            .into(),
            ..Default::default()
        };
        let mut daemon = Daemon::start(
            bootstrap(),
            effects,
            FakeMemory {
                image: Some(ready_memory()),
                ..Default::default()
            },
        )
        .unwrap();
        register(&mut daemon);
        let before = daemon.memory.clone();
        daemon.effects.unobserved = Some(nexus::Unobserved::Rejection(
            nexus::Rejection::Undecodable,
        ));

        assert!(daemon.observe_repositories().is_empty());
        assert_eq!(daemon.memory, before);
        assert_eq!(
            daemon.watch_failures,
            vec![WatchFailure {
                repository: repository(),
                source_revision_option: Some(wire::SourceRevision("one".into())),
                evidence: WatchEvidence::Unobserved(nexus::Unobserved::Rejection(
                    nexus::Rejection::Undecodable,
                )),
            }]
        );
    }

    #[test]
    fn watch_refusals_are_bound_to_the_requested_repository() {
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(other_snapshot("other-one", "other"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(other_snapshot("other-one", "other"))),
            ].into(),
            publish_from_query: true,
            ..Default::default()
        };
        let mut daemon = Daemon::start(
            bootstrap(),
            effects,
            FakeMemory { image: Some(ready_memory()), ..Default::default() },
        ).unwrap();
        register(&mut daemon);
        assert!(matches!(
            daemon.handle(PublicCall { caller: caller(), query: wire::Input::Register(other_repository_module_source()) }),
            wire::Output::Registered(_)
        ));
        assert!(matches!(
            daemon.handle(PublicCall { caller: caller(), query: wire::Input::Furnish(furnish_request()) }),
            wire::Output::Furnished(_)
        ));
        let before = daemon.memory.clone();
        let stores = daemon.store.stores;
        let requested = daemon.core.requested(&workspace()).map(<[_]>::to_vec);
        let retry = daemon.core.retry_workspaces();
        let resolution = daemon.core.resolve(&[module()]).unwrap();
        let unchanged_other = || emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(other_snapshot("other-one", "other")));
        // Another repository's refusal leaves this one unavailable; another
        // emission's outcome leaves this emission unanswered.
        let unanswered = WatchFailure {
            repository: repository(),
            source_revision_option: Some(wire::SourceRevision("one".into())),
            evidence: WatchEvidence::Unobserved(nexus::Unobserved::Unanswered),
        };
        let malformed = [
            (
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceRefusal(emission::SourceRefusal {
                    module_source: other_repository_module_source(),
                    source_operation: emission::SourceOperation::ReadingMain,
                    source_evidence: emission::SourceEvidence::MainUnavailable,
                })),
                WatchFailure::unavailable(repository(), Some(wire::SourceRevision("one".into()))),
            ),
            (
                emission::Outcome::Publishing(emission::Publishing::PublicationRefusal(emission::PublicationRefusal {
                    workspace: workspace(),
                    publication_operation: emission::PublicationOperation::StagingGeneration,
                    publication_evidence: emission::PublicationEvidence::PermissionDenied,
                })),
                unanswered,
            ),
        ];

        for (refusal, failure) in malformed {
            daemon.effects.replies.extend([refusal, unchanged_other()]);
            assert!(daemon.observe_repositories().is_empty());
            assert_eq!(daemon.watch_failures, vec![failure]);
            assert_eq!(daemon.memory, before);
            assert_eq!(daemon.store.stores, stores);
            assert_eq!(daemon.core.requested(&workspace()).map(<[_]>::to_vec), requested);
            assert_eq!(daemon.core.retry_workspaces(), retry);
            assert_eq!(daemon.core.resolve(&[module()]).unwrap(), resolution);
        }

        daemon.effects.replies.extend([
            emission::Outcome::Snapshotting(emission::Snapshotting::SourceRefusal(emission::SourceRefusal {
                module_source: repository_module_source(),
                source_operation: emission::SourceOperation::ReadingTree,
                source_evidence: emission::SourceEvidence::MainUnavailable,
            })),
            unchanged_other(),
        ]);
        assert!(daemon.observe_repositories().is_empty());
        assert_eq!(daemon.watch_failures, vec![WatchFailure {
            repository: repository(),
            source_revision_option: Some(wire::SourceRevision("one".into())),
            evidence: WatchEvidence::Source(wire::SourceFailure {
                module_source: repository_module_source(),
                source_operation: wire::SourceOperation::Watching,
                source_evidence: wire::SourceEvidence::MainUnavailable,
            }),
        }]);
        assert_eq!(daemon.memory, before);
        assert_eq!(daemon.store.stores, stores);
        assert_eq!(daemon.core.requested(&workspace()).map(<[_]>::to_vec), requested);
        assert_eq!(daemon.core.retry_workspaces(), retry);
        assert_eq!(daemon.core.resolve(&[module()]).unwrap(), resolution);
    }

    #[test]
    fn subscriptions_project_initial_and_future_events_to_workspace_owner() {
        let mut image = ready_memory();
        image.configuration.subscriber_capacity_option = Some(SubscriberCapacity(3));
        image.configuration.ordinary_peers.0 .0.push(translator::PeerBinding {
            peer_id: translator::PeerId("other".into()),
            peer_identity: translator::PeerIdentity {
                user_id: translator::UserId(1000),
                process_id: translator::ProcessId(55),
            },
        });
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
            ]
            .into(),
            publish_from_query: true,
            ..Default::default()
        };
        let mut daemon = Daemon::start(
            bootstrap(),
            effects,
            FakeMemory { image: Some(image), ..Default::default() },
        )
        .unwrap();
        register(&mut daemon);
        let first_owner = peer_owner("client");
        let second_owner = peer_owner("other");
        let login_owner = wire::Owner::UserId(caller().user_id);
        for (owner, name) in [
            (first_owner.clone(), "first"),
            (second_owner.clone(), "second"),
            (login_owner.clone(), "login"),
        ] {
            assert!(matches!(
                daemon.handle_as(
                    PublicCall { caller: caller(), query: wire::Input::Furnish(furnish_request_named(name)) },
                    owner,
                ),
                wire::Output::Furnished(_)
            ));
        }

        let first = daemon.subscribe(first_owner.clone()).unwrap();
        let second = daemon.subscribe(second_owner.clone()).unwrap();
        let login = daemon.subscribe(login_owner.clone()).unwrap();
        for (subscription, expected) in [(&first, "first"), (&second, "second"), (&login, "login")] {
            assert!(matches!(
                &subscription.initial.frame,
                Frame::Opened(wire::Workspaces(values))
                    if values.len() == 1 && values[0].workspace == workspace_named(expected)
            ));
        }

        assert!(matches!(
            daemon.handle_as(
                PublicCall { caller: caller(), query: wire::Input::Furnish(furnish_request_named("first")) },
                first_owner.clone(),
            ),
            wire::Output::Furnished(_)
        ));
        assert!(matches!(
            daemon.drain(first.id).as_deref(),
            Some([Event { frame: Frame::Changed(wire::Furnishing::FurnishedWorkspace(_)), .. }])
        ));
        assert!(daemon.drain(second.id).unwrap().is_empty());
        assert!(daemon.drain(login.id).unwrap().is_empty());

        let first_failure = Frame::Changed(wire::Furnishing::CleanupFailure(wire::CleanupFailure {
            workspace: workspace_named("first"),
            generation_id: wire::GenerationId("sha256:first".into()),
            publication_revision: wire::PublicationRevision(1),
            file_failure: wire::FileFailure {
                workspace: workspace_named("first"),
                file_operation: wire::FileOperation::Cleaning,
                file_evidence: wire::FileEvidence::PermissionDenied,
            },
        }));
        daemon.event(first_owner.clone(), first_failure);
        for revision in 2..20 {
            let mut other = daemon.state(&second_owner)[0].clone();
            other.publication_revision = wire::PublicationRevision(revision);
            daemon.event(second_owner.clone(), Frame::Changed(wire::Furnishing::FurnishedWorkspace(other)));
        }
        assert!(matches!(
            daemon.drain(first.id).as_deref(),
            Some([Event { frame: Frame::Changed(wire::Furnishing::CleanupFailure(_)), .. }])
        ));
        assert_eq!(daemon.drain(login.id).unwrap(), Vec::<Event>::new());

        let mut first_changed = daemon.state(&first_owner)[0].clone();
        first_changed.publication_revision = wire::PublicationRevision(20);
        daemon.event(first_owner.clone(), Frame::Changed(wire::Furnishing::FurnishedWorkspace(first_changed)));
        assert!(matches!(
            daemon.drain(first.id).as_deref(),
            Some([Event { frame: Frame::Changed(wire::Furnishing::FurnishedWorkspace(_)), .. }])
        ));

        daemon.unsubscribe(second.id);
        let reconnected = daemon.subscribe(second_owner).unwrap();
        assert!(matches!(
            reconnected.initial.frame,
            Frame::Opened(wire::Workspaces(ref values))
                if values.len() == 1 && values[0].workspace == workspace_named("second")
        ));
    }

    #[test]
    fn cleanup_refusal_is_published_only_for_the_attempted_workspace_and_operation() {
        let mut image = ready_memory();
        image.configuration.ordinary_peers.0 .0.push(translator::PeerBinding {
            peer_id: translator::PeerId("other".into()),
            peer_identity: translator::PeerIdentity {
                user_id: translator::UserId(1000),
                process_id: translator::ProcessId(55),
            },
        });
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
            ]
            .into(),
            publish_from_query: true,
            ..Default::default()
        };
        let mut daemon = Daemon::start(
            bootstrap(),
            effects,
            FakeMemory { image: Some(image), ..Default::default() },
        )
        .unwrap();
        register(&mut daemon);
        let first_owner = peer_owner("client");
        let second_owner = peer_owner("other");
        for (owner, name) in [(first_owner.clone(), "first"), (second_owner, "second")] {
            assert!(matches!(
                daemon.handle_as(
                    PublicCall { caller: caller(), query: wire::Input::Furnish(furnish_request_named(name)) },
                    owner,
                ),
                wire::Output::Furnished(_)
            ));
        }
        let furnished = daemon.workspace(&workspace_named("first")).unwrap().furnished_workspace_option.clone().unwrap();
        let maintenance = CleanupMaintenance {
            workspace: workspace_named("first"),
            generation_id: furnished.generation_id,
            publication_revision: furnished.publication_revision,
        };
        daemon.memory.cleanup_maintenance.push(maintenance.clone());
        let subscription = daemon.subscribe(first_owner).unwrap();

        daemon.effects.unobserved = Some(nexus::Unobserved::Unanswered);
        daemon.run_cleanup(maintenance.clone());
        assert!(daemon.drain(subscription.id).unwrap().is_empty());
        assert!(daemon.memory.cleanup_maintenance.contains(&maintenance));

        daemon.effects.replies.push_back(emission::Outcome::Cleaning(emission::Cleaning::FileFailure(wire::FileFailure {
            workspace: workspace_named("second"),
            file_operation: wire::FileOperation::Cleaning,
            file_evidence: wire::FileEvidence::PermissionDenied,
        })));
        daemon.run_cleanup(maintenance.clone());
        assert!(daemon.drain(subscription.id).unwrap().is_empty());
        assert!(daemon.memory.cleanup_maintenance.contains(&maintenance));

        daemon.effects.replies.push_back(emission::Outcome::Cleaning(emission::Cleaning::FileFailure(wire::FileFailure {
            workspace: workspace_named("first"),
            file_operation: wire::FileOperation::Staging,
            file_evidence: wire::FileEvidence::PermissionDenied,
        })));
        daemon.run_cleanup(maintenance.clone());
        assert!(daemon.drain(subscription.id).unwrap().is_empty());
        assert!(daemon.memory.cleanup_maintenance.contains(&maintenance));

        daemon.effects.replies.push_back(emission::Outcome::Cleaning(emission::Cleaning::FileFailure(wire::FileFailure {
            workspace: workspace_named("first"),
            file_operation: wire::FileOperation::Cleaning,
            file_evidence: wire::FileEvidence::PermissionDenied,
        })));
        daemon.run_cleanup(maintenance.clone());
        assert!(matches!(
            daemon.drain(subscription.id).as_deref(),
            Some([Event {
                frame: Frame::Changed(wire::Furnishing::CleanupFailure(wire::CleanupFailure {
                    workspace,
                    file_failure: wire::FileFailure { workspace: failed_workspace, file_operation: wire::FileOperation::Cleaning, .. },
                    ..
                })),
                ..
            }]) if workspace == &workspace_named("first") && failed_workspace == &workspace_named("first")
        ));
        assert!(daemon.memory.cleanup_maintenance.contains(&maintenance));
        let clean_requests: Vec<_> = daemon.effects.calls.iter().filter_map(|query| match query {
            emission::Emission::Clean(request) => Some(request),
            _ => None,
        }).collect();
        assert_eq!(clean_requests.len(), 4);
        assert!(clean_requests.iter().all(|request| request.workspace == workspace_named("first")));
    }

    #[test]
    fn failed_refurnish_keeps_prior_success_and_emits_no_success() {
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
            ]
            .into(),
            publish_from_query: true,
            ..Default::default()
        };
        let mut daemon = Daemon::start(
            bootstrap(),
            effects,
            FakeMemory { image: Some(ready_memory()), ..Default::default() },
        )
        .unwrap();
        register(&mut daemon);
        assert!(matches!(
            daemon.handle(PublicCall { caller: caller(), query: wire::Input::Furnish(furnish_request()) }),
            wire::Output::Furnished(_)
        ));
        let subscription = daemon.subscribe(wire::Owner::UserId(caller().user_id)).unwrap();
        daemon.effects.replies.push_back(emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("two", "two"))));
        daemon.effects.replies.push_back(emission::Outcome::Publishing(emission::Publishing::PublicationRefusal(emission::PublicationRefusal {
                workspace: workspace(),
                publication_operation: emission::PublicationOperation::StagingGeneration,
                publication_evidence: emission::PublicationEvidence::PermissionDenied,
            })));
        daemon.effects.replies.push_back(emission::Outcome::Inspecting(emission::Inspecting::PublicationInspection(
            emission::PublicationInspection {
                workspace: workspace(),
                publication_identity_option: None,
                publication_manifest_option: None,
            },
        )));
        daemon.effects.replies.push_back(emission::Outcome::Publishing(emission::Publishing::PublicationRefusal(emission::PublicationRefusal {
                workspace: workspace(),
                publication_operation: emission::PublicationOperation::StagingGeneration,
                publication_evidence: emission::PublicationEvidence::PermissionDenied,
            })));
        daemon.observe_repositories();
        let events = daemon.drain(subscription.id).unwrap();
        assert!(!events.is_empty());
        assert!(events.iter().all(|event| match &event.frame {
            Frame::Changed(wire::Furnishing::RefurnishFailure(_)) => true,
            Frame::Changed(wire::Furnishing::SourceChange(change)) => change.refurnished_workspaces.0.is_empty(),
            _ => false,
        }));
        assert!(daemon.memory.workspaces[0].publication_option.is_some());
        assert!(daemon.memory.workspaces[0].furnished_workspace_option.is_some());
        let reconnect = daemon.subscribe(wire::Owner::UserId(caller().user_id)).unwrap_err();
        assert!(matches!(reconnect, wire::Refusal::SubscriberCapacityReached(1)));
        daemon.unsubscribe(subscription.id);
        let reconnect = daemon.subscribe(wire::Owner::UserId(translator::UserId(1000))).unwrap();
        assert!(matches!(reconnect.initial.frame, Frame::Opened(wire::Workspaces(ref values)) if values.len() == 1));
    }

    #[test]
    fn public_answers_each_unobserved_transport_outcome_whole() {
        for unobserved in [
            nexus::Unobserved::Unsubmitted,
            nexus::Unobserved::Rejection(nexus::Rejection::Unadmitted),
            nexus::Unobserved::Rejection(nexus::Rejection::Undecodable),
            nexus::Unobserved::Unanswered,
        ] {
            let initial = ready_memory();
            let mut daemon = Daemon::start(
                bootstrap(),
                FakeEffects {
                    unobserved: Some(unobserved.clone()),
                    ..Default::default()
                },
                FakeMemory {
                    image: Some(initial.clone()),
                    ..Default::default()
                },
            )
            .unwrap();

            assert_eq!(
                daemon.handle(PublicCall {
                    caller: caller(),
                    query: wire::Input::Register(repository_module_source()),
                }),
                wire::Output::Unobserved(unobserved),
            );
            assert_eq!(daemon.memory, initial);
            assert_eq!(daemon.store.stores, 0);
        }
    }

    #[test]
    fn furnish_and_pending_recovery_preserve_unobserved_transport_outcomes() {
        for unobserved in [
            nexus::Unobserved::Unsubmitted,
            nexus::Unobserved::Rejection(nexus::Rejection::Unadmitted),
            nexus::Unobserved::Rejection(nexus::Rejection::Undecodable),
            nexus::Unobserved::Unanswered,
        ] {
            let effects = FakeEffects {
                replies: [
                    emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                    emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                ]
                .into(),
                ..Default::default()
            };
            let mut daemon = Daemon::start(
                bootstrap(),
                effects,
                FakeMemory {
                    image: Some(ready_memory()),
                    ..Default::default()
                },
            )
            .unwrap();
            register(&mut daemon);

            daemon.effects.unobserved = Some(unobserved.clone());
            assert_eq!(
                daemon.handle(PublicCall {
                    caller: caller(),
                    query: wire::Input::Furnish(furnish_request()),
                }),
                wire::Output::Unobserved(unobserved.clone()),
            );
            assert!(daemon.memory.workspaces[0].publication_option.is_some());

            daemon.effects.unobserved = Some(unobserved.clone());
            assert_eq!(
                daemon.recover_pending(),
                vec![wire::Output::Unobserved(unobserved)],
            );
            assert!(daemon.memory.workspaces[0].publication_option.is_some());
        }
    }

    #[test]
    fn publication_refusals_are_bound_to_the_requested_workspace() {
        let wrong_workspace_refusal = || emission::Outcome::Publishing(emission::Publishing::PublicationRefusal(emission::PublicationRefusal {
            workspace: workspace_named("other"),
            publication_operation: emission::PublicationOperation::ReplacingPointer,
            publication_evidence: emission::PublicationEvidence::PermissionDenied,
        }));
        let wrong_variant_refusal = || emission::Outcome::Snapshotting(emission::Snapshotting::SourceRefusal(emission::SourceRefusal {
            module_source: repository_module_source(),
            source_operation: emission::SourceOperation::ReadingMain,
            source_evidence: emission::SourceEvidence::MainUnavailable,
        }));
        let matching_refusal = || emission::Outcome::Publishing(emission::Publishing::PublicationRefusal(emission::PublicationRefusal {
            workspace: workspace(),
            publication_operation: emission::PublicationOperation::ReplacingPointer,
            publication_evidence: emission::PublicationEvidence::PermissionDenied,
        }));
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                wrong_workspace_refusal(),
            ].into(),
            ..Default::default()
        };
        let mut daemon = Daemon::start(
            bootstrap(),
            effects,
            FakeMemory { image: Some(ready_memory()), ..Default::default() },
        ).unwrap();
        register(&mut daemon);

        assert!(matches!(
            daemon.handle(PublicCall { caller: caller(), query: wire::Input::Furnish(furnish_request()) }),
            wire::Output::Refused(wire::Refusal::NotReady)
        ));

        let expected_memory = daemon.memory.clone();
        let expected_store_image = daemon.store.image.clone();
        let expected_stores = daemon.store.stores;
        let expected_pending = daemon.core.pending_intent(&workspace()).cloned();
        let expected_requested = daemon.core.requested(&workspace()).map(<[_]>::to_vec);
        let expected_retry = daemon.core.retry_workspaces();
        let pending = expected_pending.as_ref().expect("furnish recorded a pending publication").publication.clone();

        macro_rules! assert_unchanged {
            () => {
                assert_eq!(daemon.memory, expected_memory);
                assert_eq!(daemon.store.image, expected_store_image);
                assert_eq!(daemon.store.stores, expected_stores);
                assert_eq!(daemon.core.pending_intent(&workspace()), expected_pending.as_ref());
                assert_eq!(daemon.core.requested(&workspace()).map(<[_]>::to_vec), expected_requested);
                assert_eq!(daemon.core.retry_workspaces(), expected_retry);
            };
        }

        daemon.effects.replies.push_back(wrong_workspace_refusal());
        assert!(matches!(daemon.publish(pending.clone()), wire::Output::Refused(wire::Refusal::NotReady)));
        assert_unchanged!();
        daemon.effects.replies.push_back(wrong_variant_refusal());
        assert_eq!(
            daemon.publish(pending.clone()),
            wire::Output::Unobserved(nexus::Unobserved::Unanswered),
        );
        assert_unchanged!();
        daemon.effects.replies.push_back(matching_refusal());
        assert!(matches!(
            daemon.publish(pending.clone()),
            wire::Output::Refused(wire::Refusal::FileFailure(wire::FileFailure {
                workspace: failed_workspace,
                file_operation: wire::FileOperation::Replacing,
                file_evidence: wire::FileEvidence::PermissionDenied,
            })) if failed_workspace == workspace()
        ));
        assert_unchanged!();

        // The inspection recovery makes is answered the same way.
        let inspection_refused = |workspace| emission::Outcome::Inspecting(emission::Inspecting::PublicationRefusal(emission::PublicationRefusal {
            workspace,
            publication_operation: emission::PublicationOperation::InspectingPointer,
            publication_evidence: emission::PublicationEvidence::PermissionDenied,
        }));
        daemon.effects.replies.push_back(inspection_refused(workspace_named("other")));
        assert!(matches!(daemon.recover_one(&workspace()), Some(wire::Output::Refused(wire::Refusal::NotReady))));
        assert_unchanged!();
        for bound in [wrong_variant_refusal(), matching_refusal()] {
            daemon.effects.replies.push_back(bound);
            assert_eq!(
                daemon.recover_one(&workspace()),
                Some(wire::Output::Unobserved(nexus::Unobserved::Unanswered)),
            );
            assert_unchanged!();
        }
        daemon.effects.replies.push_back(inspection_refused(workspace()));
        assert!(matches!(
            daemon.recover_one(&workspace()),
            Some(wire::Output::Refused(wire::Refusal::FileFailure(wire::FileFailure {
                workspace: failed_workspace,
                file_operation: wire::FileOperation::Inspecting,
                file_evidence: wire::FileEvidence::PermissionDenied,
            }))) if failed_workspace == workspace()
        ));
        assert_unchanged!();
    }

    #[test]
    fn published_state_completes_only_the_attempted_workspace() {
        let refusal_for = |workspace| emission::Outcome::Publishing(emission::Publishing::PublicationRefusal(emission::PublicationRefusal {
            workspace,
            publication_operation: emission::PublicationOperation::StagingGeneration,
            publication_evidence: emission::PublicationEvidence::PermissionDenied,
        }));
        let first = workspace_named("first");
        let second = workspace_named("second");
        let absent = workspace_named("absent");
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                refusal_for(first.clone()),
            ].into(),
            ..Default::default()
        };
        let mut daemon = Daemon::start(
            bootstrap(),
            effects,
            FakeMemory { image: Some(ready_memory()), ..Default::default() },
        ).unwrap();
        register(&mut daemon);
        assert!(matches!(
            daemon.handle(PublicCall { caller: caller(), query: wire::Input::Furnish(furnish_request_named("first")) }),
            wire::Output::Refused(wire::Refusal::FileFailure(_))
        ));
        daemon.effects.replies.push_back(refusal_for(second.clone()));
        assert!(matches!(
            daemon.handle(PublicCall { caller: caller(), query: wire::Input::Furnish(furnish_request_named("second")) }),
            wire::Output::Refused(wire::Refusal::FileFailure(_))
        ));

        let first_publication = daemon.workspace(&first).unwrap().publication_option.clone().unwrap();
        let second_publication = daemon.workspace(&second).unwrap().publication_option.clone().unwrap();
        let expected_memory = daemon.memory.clone();
        let expected_store_image = daemon.store.image.clone();
        let expected_stores = daemon.store.stores;
        let expected_first = daemon.core.pending_intent(&first).cloned();
        let expected_second = daemon.core.pending_intent(&second).cloned();

        macro_rules! assert_unchanged {
            () => {
                assert_eq!(daemon.memory, expected_memory);
                assert_eq!(daemon.store.image, expected_store_image);
                assert_eq!(daemon.store.stores, expected_stores);
                assert_eq!(daemon.core.pending_intent(&first), expected_first.as_ref());
                assert_eq!(daemon.core.pending_intent(&second), expected_second.as_ref());
                assert!(daemon.core.successful_publication(&first).is_none());
                assert!(daemon.core.successful_publication(&second).is_none());
            };
        }

        daemon.effects.replies.push_back(emission::Outcome::Publishing(emission::Publishing::PublicationState(emission::PublicationState {
            workspace: second.clone(),
            publication_identity: emission::PublicationIdentity {
                generation_id: second_publication.generation_id.clone(),
                publication_revision: second_publication.intended_publication.0,
            },
        })));
        assert!(matches!(daemon.publish(first_publication.clone()), wire::Output::Refused(wire::Refusal::NotReady)));
        assert_unchanged!();

        daemon.effects.replies.push_back(emission::Outcome::Publishing(emission::Publishing::PublicationState(emission::PublicationState {
            workspace: absent,
            publication_identity: emission::PublicationIdentity {
                generation_id: wire::GenerationId("absent".into()),
                publication_revision: wire::PublicationRevision(1),
            },
        })));
        assert!(matches!(daemon.publish(first_publication.clone()), wire::Output::Refused(wire::Refusal::NotReady)));
        assert_unchanged!();

        daemon.effects.replies.push_back(emission::Outcome::Publishing(emission::Publishing::PublicationState(emission::PublicationState {
            workspace: first.clone(),
            publication_identity: emission::PublicationIdentity {
                generation_id: wire::GenerationId("wrong".into()),
                publication_revision: first_publication.intended_publication.0,
            },
        })));
        assert!(matches!(
            daemon.publish(first_publication.clone()),
            wire::Output::Refused(wire::Refusal::FileFailure(wire::FileFailure { workspace, .. })) if workspace == first
        ));
        assert_unchanged!();

        daemon.effects.replies.push_back(emission::Outcome::Publishing(emission::Publishing::PublicationState(emission::PublicationState {
            workspace: first.clone(),
            publication_identity: emission::PublicationIdentity {
                generation_id: first_publication.generation_id.clone(),
                publication_revision: first_publication.intended_publication.0,
            },
        })));
        assert!(matches!(daemon.publish(first_publication), wire::Output::Furnished(wire::FurnishedWorkspace { workspace, .. }) if workspace == first));
        assert!(daemon.core.pending_intent(&first).is_none());
        assert!(daemon.core.successful_publication(&first).is_some());
        assert_eq!(daemon.core.pending_intent(&second), expected_second.as_ref());
        assert!(daemon.core.successful_publication(&second).is_none());
        assert_eq!(daemon.store.stores, expected_stores + 2);
        assert_eq!(daemon.store.image, Some(daemon.memory.clone()));
    }

    #[test]
    fn inspected_state_recovers_only_the_requested_workspace() {
        let refusal_for = |workspace| emission::Outcome::Publishing(emission::Publishing::PublicationRefusal(emission::PublicationRefusal {
            workspace,
            publication_operation: emission::PublicationOperation::InspectingPointer,
            publication_evidence: emission::PublicationEvidence::PermissionDenied,
        }));
        let exact_inspection = |workspace, publication: &emission::Publication| emission::PublicationInspection {
            workspace,
            publication_identity_option: Some(emission::PublicationIdentity {
                generation_id: publication.generation_id.clone(),
                publication_revision: publication.intended_publication.0,
            }),
            publication_manifest_option: Some(emission::PublicationManifest {
                generation_id: publication.generation_id.clone(),
                intended_publication: publication.intended_publication.clone(),
                repository_states: publication.repository_states.clone(),
                found_modules: publication.found_modules.clone(),
                missing_modules: publication.missing_modules.clone(),
            }),
        };
        let first = workspace_named("first");
        let second = workspace_named("second");
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                refusal_for(first.clone()),
            ].into(),
            ..Default::default()
        };
        let mut daemon = Daemon::start(
            bootstrap(),
            effects,
            FakeMemory { image: Some(ready_memory()), ..Default::default() },
        ).unwrap();
        register(&mut daemon);
        assert!(matches!(
            daemon.handle(PublicCall { caller: caller(), query: wire::Input::Furnish(furnish_request_named("first")) }),
            wire::Output::Refused(wire::Refusal::FileFailure(_))
        ));
        daemon.effects.replies.push_back(refusal_for(second.clone()));
        assert!(matches!(
            daemon.handle(PublicCall { caller: caller(), query: wire::Input::Furnish(furnish_request_named("second")) }),
            wire::Output::Refused(wire::Refusal::FileFailure(_))
        ));

        let first_publication = daemon.workspace(&first).unwrap().publication_option.clone().unwrap();
        let second_publication = daemon.workspace(&second).unwrap().publication_option.clone().unwrap();
        let expected_memory = daemon.memory.clone();
        let expected_store_image = daemon.store.image.clone();
        let expected_stores = daemon.store.stores;
        let expected_first = daemon.core.pending_intent(&first).cloned();
        let expected_second = daemon.core.pending_intent(&second).cloned();

        macro_rules! assert_unchanged {
            () => {
                assert_eq!(daemon.memory, expected_memory);
                assert_eq!(daemon.store.image, expected_store_image);
                assert_eq!(daemon.store.stores, expected_stores);
                assert_eq!(daemon.core.pending_intent(&first), expected_first.as_ref());
                assert_eq!(daemon.core.pending_intent(&second), expected_second.as_ref());
                assert!(daemon.core.successful_publication(&first).is_none());
                assert!(daemon.core.successful_publication(&second).is_none());
            };
        }

        daemon.effects.replies.push_back(emission::Outcome::Inspecting(emission::Inspecting::PublicationInspection(exact_inspection(second.clone(), &second_publication))));
        assert!(matches!(daemon.recover_one(&first), Some(wire::Output::Refused(wire::Refusal::NotReady))));
        assert_unchanged!();

        daemon.effects.replies.push_back(emission::Outcome::Inspecting(emission::Inspecting::PublicationInspection(emission::PublicationInspection {
            workspace: workspace_named("absent"),
            publication_identity_option: None,
            publication_manifest_option: None,
        })));
        assert!(matches!(daemon.recover_one(&first), Some(wire::Output::Refused(wire::Refusal::NotReady))));
        assert_unchanged!();

        daemon.effects.replies.push_back(emission::Outcome::Inspecting(emission::Inspecting::PublicationInspection(emission::PublicationInspection {
            workspace: first.clone(),
            publication_identity_option: Some(emission::PublicationIdentity {
                generation_id: wire::GenerationId("wrong".into()),
                publication_revision: first_publication.intended_publication.0,
            }),
            publication_manifest_option: None,
        })));
        assert!(matches!(
            daemon.recover_one(&first),
            Some(wire::Output::Refused(wire::Refusal::FileFailure(wire::FileFailure { workspace, .. }))) if workspace == first
        ));
        assert_unchanged!();

        daemon.effects.replies.push_back(emission::Outcome::Inspecting(emission::Inspecting::PublicationInspection(exact_inspection(first.clone(), &first_publication))));
        assert!(matches!(
            daemon.recover_one(&first),
            Some(wire::Output::Furnished(wire::FurnishedWorkspace { workspace, .. })) if workspace == first
        ));
        assert!(daemon.core.pending_intent(&first).is_none());
        assert!(daemon.core.successful_publication(&first).is_some());
        assert_eq!(daemon.core.pending_intent(&second), expected_second.as_ref());

        daemon.effects.replies.extend([
            emission::Outcome::Inspecting(emission::Inspecting::PublicationInspection(emission::PublicationInspection {
                workspace: second.clone(),
                publication_identity_option: None,
                publication_manifest_option: None,
            })),
            emission::Outcome::Publishing(emission::Publishing::PublicationState(emission::PublicationState {
                workspace: second.clone(),
                publication_identity: emission::PublicationIdentity {
                    generation_id: second_publication.generation_id,
                    publication_revision: second_publication.intended_publication.0,
                },
            })),
        ]);
        assert!(matches!(
            daemon.recover_one(&second),
            Some(wire::Output::Furnished(wire::FurnishedWorkspace { workspace, .. })) if workspace == second
        ));
        assert!(daemon.core.pending_intent(&second).is_none());
        assert!(daemon.core.successful_publication(&second).is_some());
        assert_eq!(daemon.store.image, Some(daemon.memory.clone()));
    }

    #[test]
    fn unrelated_repository_retry_failure_exposes_only_workspace_and_category() {
        let mut image = ready_memory();
        image.configuration.subscriber_capacity_option = Some(SubscriberCapacity(2));
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
            ]
            .into(),
            publish_from_query: true,
            ..Default::default()
        };
        let mut daemon = Daemon::start(
            bootstrap(),
            effects,
            FakeMemory { image: Some(image), ..Default::default() },
        )
        .unwrap();
        register(&mut daemon);
        daemon.effects.replies.extend([
            emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(other_snapshot("other-one", "same"))),
            emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(other_snapshot("other-one", "same"))),
        ]);
        assert!(matches!(
            daemon.handle(PublicCall {
                caller: caller(),
                query: wire::Input::Register(other_repository_module_source()),
            }),
            wire::Output::Registered(_)
        ));
        assert!(matches!(
            daemon.handle(PublicCall { caller: caller(), query: wire::Input::Furnish(furnish_request()) }),
            wire::Output::Furnished(_)
        ));
        let owner = wire::Owner::UserId(caller().user_id);
        let owned = daemon.subscribe(owner).unwrap();
        let other = daemon.subscribe(peer_owner("client")).unwrap();

        daemon.effects.replies.extend([
            emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
            emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(other_snapshot("other-two", "same"))),
            emission::Outcome::Publishing(emission::Publishing::PublicationRefusal(
                emission::PublicationRefusal {
                    workspace: workspace(),
                    publication_operation: emission::PublicationOperation::StagingGeneration,
                    publication_evidence: emission::PublicationEvidence::PermissionDenied,
                },
            )),
            emission::Outcome::Inspecting(emission::Inspecting::PublicationInspection(emission::PublicationInspection {
                workspace: workspace(),
                publication_identity_option: None,
                publication_manifest_option: None,
            })),
        ]);
        daemon.observe_repositories();
        let failures = daemon.drain(owned.id).unwrap();
        let expected_workspace = workspace();
        assert!(!failures.is_empty());
        assert!(failures.iter().all(|event| matches!(
            event.frame,
            Frame::Changed(wire::Furnishing::RefurnishFailure(wire::RefurnishFailure {
                ref workspace,
                refusal_kind: wire::RefusalKind::File,
            })) if workspace == &expected_workspace
        )));
        assert!(daemon.drain(other.id).unwrap().is_empty());
    }

    #[test]
    fn refusal_categories_discard_nested_diagnostics() {
        let module_source = repository_module_source();
        let module_name = module();
        let source_evidence = [
            wire::SourceEvidence::NotRepository,
            wire::SourceEvidence::MainUnavailable,
            wire::SourceEvidence::RevisionUnavailable,
            wire::SourceEvidence::InvalidModule(wire::InvalidModule {
                module_name: module_name.clone(),
                relative_path: wire::RelativePath("vision/nexus/0.md".into()),
                invalid_placement: wire::InvalidPlacement::Unknown("secret-placement".into()),
            }),
            wire::SourceEvidence::Ambiguous(wire::Ambiguous_Data {
                module_name,
                module_source_vector: vec![repository_module_source(), other_repository_module_source()],
            }),
            wire::SourceEvidence::Translator(wire::Diagnostic {
                executable_path: wire::ExecutablePath("/private/git".into()),
                exit_status_option: Some(wire::ExitStatus(7)),
                string: "private diagnostic".into(),
            }),
            wire::SourceEvidence::Unreadable(wire::Unreadable_Data {
                path: wire::Path("/private/directory/module.md".into()),
                string: "permission denied".into(),
            }),
        ];
        for source_evidence in source_evidence {
            let refusal = wire::Refusal::SourceFailure(wire::SourceFailure {
                module_source: module_source.clone(),
                source_operation: wire::SourceOperation::Watching,
                source_evidence,
            });
            assert_eq!(refusal.refusal_kind(), wire::RefusalKind::Source);
        }
        let caller = caller();
        let remaining = [
            (
                wire::Refusal::FileFailure(wire::FileFailure {
                    workspace: workspace(),
                    file_operation: wire::FileOperation::Staging,
                    file_evidence: wire::FileEvidence::PermissionDenied,
                }),
                wire::RefusalKind::File,
            ),
            (wire::MatrixOperation::Recovering.matrix_refusal(), wire::RefusalKind::Matrix),
            (wire::Refusal::NotAuthorized(caller), wire::RefusalKind::NotAuthorized),
            (wire::Refusal::SubscriberCapacityReached(4), wire::RefusalKind::SubscriberCapacityReached),
            (wire::Refusal::NotReady, wire::RefusalKind::NotReady),
        ];
        for (refusal, expected) in remaining {
            assert_eq!(refusal.refusal_kind(), expected);
        }
    }

    #[test]
    fn cross_owner_cannot_replace_workspace() {
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
            ]
            .into(),
            publish_from_query: true,
            ..Default::default()
        };
        let mut image = ready_memory();
        image.configuration.ordinary_peers.0 .0.push(translator::PeerBinding {
            peer_id: translator::PeerId("other".into()),
            peer_identity: translator::PeerIdentity {
                user_id: translator::UserId(1000),
                process_id: translator::ProcessId(55),
            },
        });
        let mut daemon = Daemon::start(
            bootstrap(),
            effects,
            FakeMemory { image: Some(image), ..Default::default() },
        )
        .unwrap();
        register(&mut daemon);
        assert!(matches!(
            daemon.handle_as(
                PublicCall { caller: caller(), query: wire::Input::Furnish(furnish_request()) },
                peer_owner("client"),
            ),
            wire::Output::Furnished(_)
        ));
        let response = daemon.handle_as(
            PublicCall { caller: caller(), query: wire::Input::Furnish(furnish_request()) },
            peer_owner("other"),
        );
        assert!(matches!(response, wire::Output::Refused(wire::Refusal::NotAuthorized(_))));
    }

    #[test]
    fn cleanup_failure_is_separate_and_retried_under_current_policy() {
        let effects = FakeEffects {
            replies: [
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
                emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))),
            ]
            .into(),
            publish_from_query: true,
            cleanup_failures: 2,
            ..Default::default()
        };
        let mut image = ready_memory();
        image.configuration.retention_policy =
            meta::RetentionPolicy::KeepPrevious(meta::PositiveInteger(1));
        let memory = FakeMemory {
            image: Some(image),
            ..Default::default()
        };
        let mut daemon = Daemon::start(bootstrap(), effects, memory).unwrap();
        register(&mut daemon);
        let response = daemon.handle(PublicCall {
            caller: caller(),
            query: wire::Input::Furnish(furnish_request()),
        });
        assert!(matches!(response, wire::Output::Furnished(_)));
        let response = daemon.handle(PublicCall {
            caller: caller(),
            query: wire::Input::Furnish(furnish_request()),
        });
        assert!(matches!(response, wire::Output::Furnished(_)));
        assert!(daemon.memory.workspaces[0].furnished_workspace_option.is_some());
        assert_eq!(daemon.memory.cleanup_maintenance.len(), 1);
        assert_eq!(daemon.memory.cleanup_maintenance[0].publication_revision, wire::PublicationRevision(1));
        assert!(daemon.memory.workspaces[0].publication_option.is_none());
        assert!(daemon
            .events
            .iter()
            .any(|event| matches!(event.frame, Frame::Changed(wire::Furnishing::CleanupFailure(_)))));
        assert!(matches!(
            daemon.handle(PublicCall {
                caller: caller(),
                query: wire::Input::Furnish(furnish_request()),
            }),
            wire::Output::Refused(wire::Refusal::NotReady)
        ));

        daemon
            .effects
            .replies
            .push_back(emission::Outcome::Snapshotting(emission::Snapshotting::SourceSnapshot(snapshot("one", "one"))));
        daemon.observe_repositories();
        assert!(daemon.memory.cleanup_maintenance.is_empty());
        assert!(daemon.memory.workspaces[0].furnished_workspace_option.is_some());
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BootstrapError {
    InvalidAdmission,
    Memory(MemoryError),
    CorruptState,
    Refused(bootstrap::BootstrapRefusal),
    Preparation(String),
    /// The deployment of a Matrix that holds nothing yet could not be read; nothing is stored.
    Deployment(String),
}

/// The one Matrix path of a bootstrap, after it is validated and its Place prepared. Nothing is
/// bound or opened before this succeeds.
pub trait PreparesMemory {
    fn prepared_memory(&self, effective_user: i64) -> Result<PathBuf, BootstrapError>;
}

impl PreparesMemory for NexusBootstrap {
    fn prepared_memory(&self, effective_user: i64) -> Result<PathBuf, BootstrapError> {
        use bootstrap::Validating;
        use translator::placement::{Held, ScopedPreparation};
        self.validated(effective_user).map_err(BootstrapError::Refused)?;
        self.validate_bootstrap()?;
        self.place
            .with_prepared_place(|prepared| {
                Ok::<_, std::convert::Infallible>(prepared.state().join(belief_nexus_wire::BeliefNexus::memory_file().0))
            })
            .map_err(|held| match held {
                Held::Preparation(error) => BootstrapError::Preparation(error.to_string()),
                Held::Operation(never) => match never {},
            })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MemoryError {
    Unavailable,
    Corrupt,
}

pub trait MemoryStore {
    fn load(&mut self) -> Result<Option<MemoryImage>, MemoryError>;
    fn store(&mut self, image: &MemoryImage) -> Result<(), MemoryError>;
}

/// A Daemon that starts from the Matrix file its bootstrap names.
pub trait FileStarting: Starting<Store = BeliefMatrix> {
    /// Opens the Matrix file in the prepared place of the bootstrap and starts from it.
    fn start_file<D: DeploymentSource>(
        bootstrap: DaemonBootstrap<D>,
        effects: Self::Effects,
    ) -> Result<Self, BootstrapError>;
}

impl<E: EmissionPort> FileStarting for Daemon<E, BeliefMatrix> {
    fn start_file<D: DeploymentSource>(bootstrap: DaemonBootstrap<D>, effects: E) -> Result<Self, BootstrapError> {
        let store = BeliefMatrix::open(&bootstrap.nexus.prepared_memory(NexusBootstrap::effective_user())?).map_err(BootstrapError::Memory)?;
        Self::start(bootstrap, effects, store)
    }
}

/// The lane to the paired translator: one attempt sent, and what the lane
/// answers, the attempt's outcome or the lane's own failure.
pub trait EmissionPort {
    fn emit(&mut self, attempt: emission::EmissionAttempt) -> Result<emission::EmissionAttemptOutcome, nexus::Unobserved>;
}

impl Default for Configuration {
    fn default() -> Self {
        Self {
            configuration_revision: meta::ConfigurationRevision(0),
            subscriber_capacity_option: None,
            ordinary_peers: OrdinaryPeers(wire::PeerList(Vec::new())),
            meta_peers_option: None,
            harness_layout_vector: Vec::new(),
            placement_default_vector: Vec::new(),
            retention_policy: meta::RetentionPolicy::KeepAll,
            git_executable_option: None,
        }
    }
}

/// A configuration taking one setting.
trait Configuring {
    /// Takes one set at the next revision, or refuses it and stays whole.
    fn apply(&mut self, set: &meta::Set) -> Result<(), meta::ConfigurationRefusal>;
}

impl Configuring for Configuration {
    fn apply(&mut self, set: &meta::Set) -> Result<(), meta::ConfigurationRefusal> {
        let invalid = match set {
            meta::Set::SubscriberCapacity(value) if *value <= 0 => Some("must be positive"),
            meta::Set::RetentionPolicy(meta::RetentionPolicy::KeepPrevious(value))
                if value.0 <= 0 =>
            {
                Some("must be positive")
            }
            _ => None,
        };
        if let Some(message) = invalid {
            return Err(meta::ConfigurationRefusal::Invalid(meta::Invalid {
                setting_address: set.address(),
                string: message.into(),
            }));
        }
        let Some(next_revision) = self.configuration_revision.0.checked_add(1) else {
            return Err(meta::ConfigurationRefusal::Unavailable);
        };
        match set {
            meta::Set::SubscriberCapacity(value) => {
                self.subscriber_capacity_option = Some(SubscriberCapacity(*value))
            }
            meta::Set::PeerBinding(binding) => {
                let peers = &mut self.ordinary_peers.0 .0;
                peers.retain(|current| current.peer_id != binding.peer_id);
                peers.push(binding.clone());
            }
            meta::Set::RemovePeer(peer_id) => {
                self.ordinary_peers.0 .0.retain(|current| &current.peer_id != peer_id);
            }
            meta::Set::MetaPeers(value) => {
                self.meta_peers_option = Some(MetaPeers(value.clone()))
            }
            meta::Set::HarnessLayout(value) => {
                self.harness_layout_vector.retain(|current| current.harness != value.harness);
                self.harness_layout_vector.push(value.clone());
            }
            meta::Set::PlacementDefault(value) => {
                self.placement_default_vector.retain(|current| current.kind != value.kind);
                self.placement_default_vector.push(value.clone());
            }
            meta::Set::RetentionPolicy(value) => {
                self.retention_policy = value.clone()
            }
            meta::Set::GitExecutable(value) => {
                self.git_executable_option = Some(emission::GitExecutable(value.clone()))
            }
        }
        self.configuration_revision.0 = next_revision;
        Ok(())
    }
}

/// A configuration taking the deployment a place starts with.
trait Deploying {
    /// Applies each set of the deployment, each at the next revision. A set the configuration
    /// refuses is reported and passed over.
    fn deploy(&mut self, deployment: &Deployment);
}

impl Deploying for Configuration {
    fn deploy(&mut self, deployment: &Deployment) {
        for set in &deployment.0 {
            if let Err(refusal) = self.apply(set) {
                eprintln!("Belief Nexus deployment: {set:?} refused: {refusal:?}");
            }
        }
    }
}

/// A configuration that says which settings it still lacks.
trait ReadinessReporting {
    /// The settings not yet set, in their declared order.
    fn missing(&self) -> Vec<meta::SettingName>;

    /// Ready, or awaiting what is missing.
    fn readiness(&self) -> meta::Readiness;

    /// Whether nothing is missing.
    fn ready(&self) -> bool;
}

impl ReadinessReporting for Configuration {
    fn missing(&self) -> Vec<meta::SettingName> {
        let mut missing = Vec::new();
        if self.subscriber_capacity_option.is_none() {
            missing.push(meta::SettingName::SubscriberCapacity);
        }
        if self.meta_peers_option.is_none() {
            missing.push(meta::SettingName::MetaPeers);
        }
        if self.git_executable_option.is_none() {
            missing.push(meta::SettingName::GitExecutable);
        }
        missing
    }

    fn readiness(&self) -> meta::Readiness {
        let missing = self.missing();
        if missing.is_empty() {
            meta::Readiness::Ready
        } else {
            meta::Readiness::Awaiting(missing.unkeyed_addresses())
        }
    }

    fn ready(&self) -> bool {
        self.missing().is_empty()
    }
}

/// A configuration described to the meta caller.
trait ConfigurationReporting {
    /// Every value set, each as the Set that sets it, with the revision and
    /// readiness they make.
    fn current(&self) -> meta::CurrentConfiguration;
}

impl ConfigurationReporting for Configuration {
    fn current(&self) -> meta::CurrentConfiguration {
        let mut sets: Vec<meta::Set> = Vec::new();
        sets.extend(self.subscriber_capacity_option.map(|capacity| meta::Set::SubscriberCapacity(capacity.0)));
        sets.extend(self.ordinary_peers.0 .0.iter().cloned().map(meta::Set::PeerBinding));
        sets.extend(self.meta_peers_option.clone().map(|peers| meta::Set::MetaPeers(peers.0)));
        sets.extend(self.harness_layout_vector.iter().cloned().map(meta::Set::HarnessLayout));
        sets.extend(self.placement_default_vector.iter().cloned().map(meta::Set::PlacementDefault));
        sets.push(meta::Set::RetentionPolicy(self.retention_policy.clone()));
        sets.extend(self.git_executable_option.clone().map(|git| meta::Set::GitExecutable(git.0)));
        meta::CurrentConfiguration {
            configuration_revision: self.configuration_revision,
            set_vector: sets,
            readiness: self.readiness(),
        }
    }
}

/// A configuration that holds the layouts and placement defaults workspaces are furnished by.
trait FurnishingDefaults {
    /// The layout configured for a harness.
    fn layout_for(&self, harness: &wire::Harness) -> Option<meta::Layout>;

    /// The placement configured for each kind of module.
    fn placement_defaults(&self) -> HashMap<wire::Kind, wire::Placement>;
}

impl FurnishingDefaults for Configuration {
    fn layout_for(&self, harness: &wire::Harness) -> Option<meta::Layout> {
        self.harness_layout_vector.iter().find(|value| &value.harness == harness).map(|value| value.layout.clone())
    }

    fn placement_defaults(&self) -> HashMap<wire::Kind, wire::Placement> {
        self.placement_default_vector.iter().map(|value| (value.kind.clone(), value.placement.clone())).collect()
    }
}


/// What the Nexus holds while it runs, which its Matrix keeps: the Nexus's own state, every
/// registered source, and every workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoryImage {
    pub owner: wire::Owner,
    pub configuration: Configuration,
    pub sources: Vec<Source>,
    pub workspaces: Vec<WorkspaceState>,
    pub cleanup_maintenance: Vec<CleanupMaintenance>,
    pub next_event_sequence: i64,
}

impl From<wire::Owner> for MemoryImage {
    fn from(owner: wire::Owner) -> Self {
        Self {
            owner,
            configuration: Configuration::default(),
            sources: Vec::new(),
            workspaces: Vec::new(),
            cleanup_maintenance: Vec::new(),
            next_event_sequence: 1,
        }
    }
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub sequence: i64,
    pub owner: wire::Owner,
    pub frame: Frame,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subscription {
    pub id: i64,
    pub initial: Event,
}

#[derive(Clone, Debug)]
struct Subscriber {
    owner: wire::Owner,
    after: i64,
}

pub struct Daemon<E, M> {
    effects: E,
    store: M,
    memory: MemoryImage,
    core: BeliefCore,
    events: Vec<Event>,
    watch_failures: Vec<WatchFailure>,
    subscribers: HashMap<i64, Subscriber>,
    next_subscriber: i64,
    /// The sequence of the last event recorded, announced to every open
    /// subscription so it drains what is new for it.
    announced: tokio::sync::watch::Sender<i64>,
}

/// A Daemon that starts from its bootstrap.
pub trait Starting: Sized {
    /// The emission lane the Daemon carries its effects over.
    type Effects;
    /// The Matrix the Daemon keeps its memory in.
    type Store;

    /// Starts a Daemon from its bootstrap, its emission lane and its Matrix: a Matrix that holds
    /// nothing yet takes the deployment, read then and only then, and is stored with it before
    /// anything else; the state held is restored, and what a restart leaves pending is recovered.
    fn start<D: DeploymentSource>(
        bootstrap: DaemonBootstrap<D>,
        effects: Self::Effects,
        store: Self::Store,
    ) -> Result<Self, BootstrapError>;
}

impl<E: EmissionPort, M: MemoryStore> Starting for Daemon<E, M> {
    type Effects = E;
    type Store = M;

    fn start<D: DeploymentSource>(
        bootstrap: DaemonBootstrap<D>,
        effects: E,
        mut store: M,
    ) -> Result<Self, BootstrapError> {
        bootstrap.nexus.validate_bootstrap()?;
        let loaded = store.load().map_err(BootstrapError::Memory)?;
        let bootstrap_owner = bootstrap::Owning::owner(&bootstrap.nexus);
        let mut memory = loaded.clone().unwrap_or_else(|| MemoryImage::from(bootstrap_owner));
        if memory.next_event_sequence < 1 || memory.configuration.configuration_revision.0 < 0 {
            return Err(BootstrapError::CorruptState);
        }
        if loaded.is_none() {
            memory.configuration.deploy(&bootstrap.deployment.deployment()?);
            store.store(&memory).map_err(BootstrapError::Memory)?;
        }
        let core = memory.rebuild_core().map_err(|_| BootstrapError::CorruptState)?;
        let mut daemon = Self {
            effects,
            store,
            memory,
            core,
            events: Vec::new(),
            watch_failures: Vec::new(),
            subscribers: HashMap::new(),
            next_subscriber: 1,
            announced: tokio::sync::watch::Sender::new(0),
        };
        daemon.recover_pending();
        daemon.reconcile_startup();
        Ok(daemon)
    }
}

/// A Daemon that answers the public and meta calls it is given.
pub trait Answering {
    /// Answers one public call for the login that made it.
    fn handle(&mut self, call: PublicCall) -> wire::Output;

    /// Answers one public call for the owner it is admitted as.
    fn handle_as(&mut self, call: PublicCall, owner: wire::Owner) -> wire::Output;

    /// Answers one meta call: observes the configuration, or applies one setting under the revision the caller expects.
    fn configure(&mut self, call: MetaCall) -> meta::Output;

    /// Answers the one call on a meta connection.
    fn meta_transport(&mut self, input: meta_call::Input) -> meta_call::Output;

    /// The repositories registered, each watched for its main moving.
    fn registered_repositories(&self) -> Vec<wire::Repository>;
}

impl<E: EmissionPort, M: MemoryStore> Answering for Daemon<E, M> {
    fn handle(&mut self, call: PublicCall) -> wire::Output {
        let owner = wire::Owner::UserId(call.caller.user_id);
        self.handle_as(call, owner)
    }

    fn handle_as(&mut self, call: PublicCall, owner: wire::Owner) -> wire::Output {
        if !self.owner_allowed(&owner) {
            return wire::Output::Refused(wire::Refusal::NotAuthorized(call.caller));
        }
        if !self.memory.configuration.ready() {
            return wire::Output::Refused(wire::Refusal::NotReady);
        }
        match call.query {
            wire::Input::Register(repository) => self.register(owner, call.caller, repository),
            // An admitted caller resolves over every registered repository,
            // as it furnishes over them.
            wire::Input::Resolve(names) => self
                .core
                .resolve(&names)
                .map(wire::Output::Resolved)
                .unwrap_or_else(|error| wire::Output::Refused(error.resolve_refusal())),
            wire::Input::Furnish(request) => self.furnish(owner, call.caller, request),
            wire::Input::Subscribe => self
                .subscribe(owner)
                .map(|subscription| wire::Output::Subscribed(subscription.initial.frame))
                .unwrap_or_else(wire::Output::Refused),
        }
    }

    fn configure(&mut self, call: MetaCall) -> meta::Output {
        if self.memory.owner != wire::Owner::UserId(call.caller.user_id) {
            return meta::Output::ConfigureRefused(meta::ConfigurationRefusal::NotAuthorized(
                call.caller,
            ));
        }
        let request = match call.query {
            meta::Input::Configure(request) => request,
            meta::Input::Observe => {
                return meta::Output::Observed(self.memory.configuration.current());
            }
        };
        if request.configuration_revision_option.as_ref().is_some_and(|expected|
            expected != &self.memory.configuration.configuration_revision)
        {
            return meta::Output::ConfigureRefused(meta::ConfigurationRefusal::StaleRevision(
                meta::StaleRevision {
                    configuration_revision_option: request.configuration_revision_option,
                    configuration_revision: self.memory.configuration.configuration_revision,
                },
            ));
        }
        let set = request.set.clone();
        let previous = self.memory.configuration.clone();
        if let Err(refusal) = self.memory.configuration.apply(&set) {
            return meta::Output::ConfigureRefused(refusal);
        }
        if self.persist().is_err() {
            self.memory.configuration = previous;
            return meta::Output::ConfigureRefused(meta::ConfigurationRefusal::Unavailable);
        }
        meta::Output::Configured(meta::ConfiguredState {
            set,
            configuration_revision: self.memory.configuration.configuration_revision,
            readiness: self.memory.configuration.readiness(),
        })
    }

    fn meta_transport(&mut self, input: meta_call::Input) -> meta_call::Output {
        match input {
            meta_call::Input::Call(call) => meta_call::Output::Answered(self.configure(call)),
        }
    }

    fn registered_repositories(&self) -> Vec<wire::Repository> {
        self.core.repository_states().into_iter().map(|state| state.repository)
            .collect()
    }
}

/// A Daemon that opens subscriptions and hands each the events recorded for it.
pub trait Subscribing {
    /// Opens a subscription for the login that made the call.
    fn open_subscription(&mut self, call: PublicCall) -> Result<Subscription, wire::Output>;

    /// Opens a subscription for the owner the call is admitted as, or refuses it.
    fn open_subscription_as(&mut self, call: PublicCall, owner: wire::Owner) -> Result<Subscription, wire::Output>;

    /// Records an opening frame and adds a subscriber for the owner, within the subscriber capacity.
    fn subscribe(&mut self, owner: wire::Owner) -> Result<Subscription, wire::Refusal>;

    /// The events recorded for a subscriber since it last drained, or None once it is closed.
    fn drain(&mut self, id: i64) -> Option<Vec<Event>>;

    /// Closes a subscriber and drops the events only it still held.
    fn unsubscribe(&mut self, id: i64);

    /// The owner a subscriber was opened for.
    fn subscriber_owner(&self, id: i64) -> Option<&wire::Owner>;

    /// Announces the sequence of each event recorded from now on.
    fn announcements(&self) -> tokio::sync::watch::Receiver<i64>;
}

impl<E: EmissionPort, M: MemoryStore> Subscribing for Daemon<E, M> {
    fn open_subscription(&mut self, call: PublicCall) -> Result<Subscription, wire::Output> {
        let owner = wire::Owner::UserId(call.caller.user_id);
        self.open_subscription_as(call, owner)
    }

    fn open_subscription_as(&mut self, call: PublicCall, owner: wire::Owner) -> Result<Subscription, wire::Output> {
        if !self.owner_allowed(&owner) {
            return Err(wire::Output::Refused(wire::Refusal::NotAuthorized(
                call.caller,
            )));
        }
        if !self.memory.configuration.ready() {
            return Err(wire::Output::Refused(wire::Refusal::NotReady));
        }
        if !matches!(call.query, wire::Input::Subscribe) {
            return Err(wire::Output::Refused(wire::Refusal::NotReady));
        }
        self.subscribe(owner).map_err(wire::Output::Refused)
    }

    fn subscribe(&mut self, owner: wire::Owner) -> Result<Subscription, wire::Refusal> {
        let capacity = self.memory.configuration.subscriber_capacity_option.map_or(0, |capacity| capacity.0);
        if self.subscribers.len() as i64 >= capacity {
            return Err(wire::Refusal::SubscriberCapacityReached(capacity));
        }
        let id = self.next_subscriber;
        let Some(next_subscriber) = id.checked_add(1) else {
            return Err(wire::MatrixOperation::Recording.matrix_refusal());
        };
        let opened = Frame::Opened(wire::Workspaces(self.state(&owner)));
        let Some(initial) = self.next_event(owner.clone(), opened) else {
            return Err(wire::MatrixOperation::Recording.matrix_refusal());
        };
        self.next_subscriber = next_subscriber;
        self.subscribers.insert(
            id,
            Subscriber {
                owner,
                after: initial.sequence,
            },
        );
        if self.persist().is_err() {
            self.subscribers.remove(&id);
            self.memory.next_event_sequence = initial.sequence;
            self.next_subscriber = id;
            return Err(wire::MatrixOperation::Recording.matrix_refusal());
        }
        Ok(Subscription { id, initial })
    }

    fn drain(&mut self, id: i64) -> Option<Vec<Event>> {
        let subscriber = self.subscribers.get_mut(&id)?;
        let events: Vec<_> = self
            .events
            .iter()
            .filter(|event| event.sequence > subscriber.after)
            .filter(|event| event.owner == subscriber.owner)
            .cloned()
            .collect();
        subscriber.after = self.memory.next_event_sequence - 1;
        self.prune_events();
        Some(events)
    }

    fn unsubscribe(&mut self, id: i64) {
        self.subscribers.remove(&id);
        self.prune_events();
    }

    fn subscriber_owner(&self, id: i64) -> Option<&wire::Owner> {
        Some(&self.subscribers.get(&id)?.owner)
    }

    fn announcements(&self) -> tokio::sync::watch::Receiver<i64> {
        self.announced.subscribe()
    }
}

/// A Daemon that observes its registered repositories.
pub trait RepositoryObserving {
    /// Observes every registered repository once, then retries what failed before: the watch calls it whenever a main may have moved.
    fn observe_repositories(&mut self) -> Vec<Event>;
}

impl<E: EmissionPort, M: MemoryStore> RepositoryObserving for Daemon<E, M> {
    fn observe_repositories(&mut self) -> Vec<Event> {
        let offset = self.events.len();
        self.watch_failures.clear();
        for held in self.core.repository_states() {
            let repository = held.repository;
            let old_revision = held.source_revision;
            let source = wire::ModuleSource::Repository(repository.clone());
            let snapshotting = match self.emit_effect(source.clone()) {
                Ok(snapshotting) => snapshotting,
                Err(unobserved) => {
                    self.watch_failures.push(WatchFailure {
                        repository,
                        source_revision_option: Some(old_revision),
                        evidence: WatchEvidence::Unobserved(unobserved),
                    });
                    continue;
                }
            };
            match snapshotting {
                emission::Snapshotting::SourceSnapshot(snapshot)
                    if snapshot.source_state.module_source() != source => self
                        .watch_failures
                        .push(WatchFailure::unavailable(repository, Some(old_revision))),
                emission::Snapshotting::SourceSnapshot(snapshot)
                    if snapshot.source_state.repository_state().is_some_and(|state| state.source_revision == old_revision) => {}
                emission::Snapshotting::SourceSnapshot(snapshot) => self.apply_snapshot(snapshot),
                emission::Snapshotting::SourceRefusal(refusal)
                    if refusal.module_source == source =>
                {
                    let failure = refusal.source_failure(wire::SourceOperation::Watching);
                    self.watch_failures.push(WatchFailure {
                        repository,
                        source_revision_option: Some(old_revision),
                        evidence: WatchEvidence::Source(failure),
                    });
                }
                _ => self.watch_failures.push(WatchFailure::unavailable(
                    repository,
                    Some(old_revision),
                )),
            }
        }
        self.retry_pending_events();
        self.retry_cleanup_maintenance();
        self.maintain_workspaces();
        self.events[offset..].to_vec()
    }
}

/// A Daemon that recovers the publications a restart left pending.
pub trait Recovering {
    /// Recovers each workspace whose publication was left pending, answering each recovery.
    fn recover_pending(&mut self) -> Vec<wire::Output>;
}

impl<E: EmissionPort, M: MemoryStore> Recovering for Daemon<E, M> {
    fn recover_pending(&mut self) -> Vec<wire::Output> {
        let workspaces: Vec<_> = self
            .memory
            .workspaces
            .iter()
            .filter(|record| record.publication_option.is_some())
            .map(|record| record.furnish_request.workspace.clone())
            .collect();
        workspaces
            .into_iter()
            .filter_map(|workspace| self.recover_one(&workspace))
            .collect()
    }
}

/// A Daemon that grants a caller the owner it acts as.
pub trait OwnerGranting {
    /// The owner of the configured peer a caller is, if it is one.
    fn direct_owner(&self, caller: &translator::Caller) -> Option<wire::Owner>;

    /// The login owner of a caller, if the Nexus admits it.
    fn login_owner(&self, caller: &translator::Caller) -> Option<wire::Owner>;
}

impl<E: EmissionPort, M: MemoryStore> OwnerGranting for Daemon<E, M> {
    fn direct_owner(&self, caller: &translator::Caller) -> Option<wire::Owner> {
        self.memory.configuration.ordinary_peers.0.peer_owner(caller)
    }

    fn login_owner(&self, caller: &translator::Caller) -> Option<wire::Owner> {
        let owner = wire::Owner::UserId(caller.user_id);
        self.owner_allowed(&owner).then_some(owner)
    }
}

/// A Daemon that reconciles what it restored with the sources as they stand.
trait StartupReconciling {
    /// Furnishes again each workspace the restored sources left out of date.
    fn reconcile_startup(&mut self);
}

impl<E: EmissionPort, M: MemoryStore> StartupReconciling for Daemon<E, M> {
    fn reconcile_startup(&mut self) {
        let workspaces = self.core.retry_workspaces();
        for workspace in workspaces {
            let Some(stored) = self.workspace(&workspace).cloned() else {
                continue;
            };
            if stored.publication_option.is_some() {
                continue;
            }
            let owner = stored.owner.clone();
            if let wire::Output::Refused(refusal) = self.furnish(
                owner.clone(),
                translator::Caller {
                    user_id: translator::UserId(0),
                    process_id: translator::ProcessId(0),
                },
                stored.furnish_request,
            ) {
                self.event(owner, Frame::Changed(wire::Furnishing::RefurnishFailure(wire::RefurnishFailure {
                    workspace,
                    refusal_kind: refusal.refusal_kind(),
                })));
            }
        }
    }
}

/// A Daemon that records the events its subscribers drain.
trait EventRecording {
    /// The furnished workspaces an owner holds, in workspace order.
    fn state(&self, owner: &wire::Owner) -> Vec<wire::FurnishedWorkspace>;

    /// Records an event for an owner and announces it, or leaves it unrecorded when the Matrix refuses it.
    fn event(&mut self, owner: wire::Owner, frame: Frame);

    /// The next event of the sequence for an owner, or None when the sequence is spent.
    fn next_event(&mut self, owner: wire::Owner, frame: Frame) -> Option<Event>;

    /// Drops the events every subscriber has drained.
    fn prune_events(&mut self);
}

impl<E: EmissionPort, M: MemoryStore> EventRecording for Daemon<E, M> {
    fn state(&self, owner: &wire::Owner) -> Vec<wire::FurnishedWorkspace> {
        let mut furnished: Vec<_> = self
            .memory
            .workspaces
            .iter()
            .filter(|workspace| workspace.owner == *owner)
            .filter_map(|workspace| workspace.furnished_workspace_option.clone())
            .collect();
        furnished.sort_by_key(|value| value.workspace.0 .0.clone());
        furnished
    }

    fn event(&mut self, owner: wire::Owner, frame: Frame) {
        let Some(event) = self.next_event(owner, frame) else {
            return;
        };
        if self.persist().is_ok() {
            let sequence = event.sequence;
            self.events.push(event);
            self.announced.send_replace(sequence);
        } else {
            self.memory.next_event_sequence -= 1;
        }
    }

    fn next_event(&mut self, owner: wire::Owner, frame: Frame) -> Option<Event> {
        let sequence = self.memory.next_event_sequence;
        self.memory.next_event_sequence = sequence.checked_add(1)?;
        Some(Event { sequence, owner, frame })
    }

    fn prune_events(&mut self) {
        let after = self
            .subscribers
            .values()
            .map(|subscriber| subscriber.after)
            .min()
            .unwrap_or(self.memory.next_event_sequence - 1);
        self.events.retain(|event| event.sequence > after);
    }
}

/// A Daemon that registers sources and applies their changes.
trait SourceRegistering {
    /// Records the source as read. Only a repository has a watch handoff and refurnishes on change.
    fn register(&mut self, owner: wire::Owner, caller: translator::Caller, source: wire::ModuleSource) -> wire::Output;

    /// Records a source snapshot in the core and the Matrix, restoring both when the Matrix refuses it.
    fn install_source(
        &mut self,
        owner: wire::Owner,
        snapshot: emission::SourceSnapshot,
    ) -> Result<SnapshotChange, ()>;

    /// Records a changed snapshot of a registered repository and announces what it changed.
    fn apply_snapshot(&mut self, snapshot: emission::SourceSnapshot);

    /// A source's main moved: each owner the source or a workspace furnished again belongs to is told what changed, and which of its workspaces were furnished again.
    fn announce_source_change(
        &mut self,
        source: wire::ModuleSource,
        changed_modules: wire::ChangedModules,
        refurnished: Vec<(wire::Owner, wire::Workspace)>,
    );
}

impl<E: EmissionPort, M: MemoryStore> SourceRegistering for Daemon<E, M> {
    fn register(&mut self, owner: wire::Owner, caller: translator::Caller, source: wire::ModuleSource) -> wire::Output {
        if self
            .memory
            .sources
            .iter()
            .any(|stored| stored.owner != owner)
        {
            return wire::Output::Refused(wire::Refusal::NotAuthorized(caller));
        }
        let snapshotting = match self.emit_effect(source.clone()) {
            Ok(snapshotting) => snapshotting,
            Err(unobserved) => return wire::Output::Unobserved(unobserved),
        };
        let first = match snapshotting {
            emission::Snapshotting::SourceSnapshot(snapshot) if snapshot.source_state.module_source() == source => snapshot,
            emission::Snapshotting::SourceRefusal(refusal) if refusal.module_source == source => {
                return wire::Output::Refused(wire::Refusal::SourceFailure(refusal.source_failure(
                    wire::SourceOperation::Snapshotting,
                )));
            }
            _ => return wire::Output::Refused(wire::Refusal::NotReady),
        };
        let first_state = first.source_state.clone();
        let change = match self.install_source(owner, first) {
            Ok(change) => change,
            Err(()) => return wire::Output::Refused(wire::MatrixOperation::Recording.matrix_refusal()),
        };
        if let emission::SourceState::RepositoryState(_) = first_state {
            self.refurnish_changed_workspaces(change);
            // Only a repository has a watch handoff to close.
            if let Ok(emission::Snapshotting::SourceSnapshot(next)) = self.emit_effect(source.clone()) {
                if next.source_state.module_source() == source && next.source_state != first_state {
                    self.apply_snapshot(next);
                }
            }
        }
        wire::Output::Registered(source)
    }

    fn install_source(
        &mut self,
        owner: wire::Owner,
        snapshot: emission::SourceSnapshot,
    ) -> Result<SnapshotChange, ()> {
        let previous = self.memory.clone();
        let change = self.core.observe(snapshot.clone().into()).map_err(|_| ())?;
        if let Some(stored) = self.source_mut(&snapshot.source_state.module_source()) {
            stored.source_snapshot = snapshot;
        } else {
            self.memory
                .sources
                .push(Source { owner, source_snapshot: snapshot });
        }
        self.sort();
        if self.persist().is_err() {
            self.memory = previous;
            self.core = self.memory.rebuild_core().map_err(|_| ())?;
            return Err(());
        }
        Ok(change)
    }

    fn apply_snapshot(&mut self, snapshot: emission::SourceSnapshot) {
        let previous = self.memory.clone();
        let Some(state) = snapshot.source_state.repository_state().cloned() else { return; };
        let repository = state.repository;
        let source = wire::ModuleSource::Repository(repository.clone());
        let revision = state.source_revision;
        let change = match self.core.observe(snapshot.clone().into()) {
            Ok(change) => change,
            Err(_) => {
                self.watch_failures.push(WatchFailure::unavailable(
                    repository,
                    Some(revision),
                ));
                return;
            }
        };
        if let Some(stored) = self.source_mut(&source) {
            stored.source_snapshot = snapshot;
        }
        if self.persist().is_err() {
            self.memory = previous;
            if let Ok(core) = self.memory.rebuild_core() {
                self.core = core;
            }
            return;
        }
        let changed_modules = wire::ChangedModules(change.changed.clone());
        let refurnished = self.refurnish_changed_workspaces(change);
        if !changed_modules.0.is_empty() {
            self.announce_source_change(source, changed_modules, refurnished);
        }
    }

    fn announce_source_change(
        &mut self,
        source: wire::ModuleSource,
        changed_modules: wire::ChangedModules,
        refurnished: Vec<(wire::Owner, wire::Workspace)>,
    ) {
        let mut owners: Vec<wire::Owner> = self
            .memory
            .sources
            .iter()
            .filter(|stored| stored.source_snapshot.source_state.module_source() == source)
            .map(|stored| stored.owner.clone())
            .collect();
        for (owner, _) in &refurnished {
            if !owners.iter().any(|known| known == owner) {
                owners.push(owner.clone());
            }
        }
        for owner in owners {
            let workspaces = refurnished
                .iter()
                .filter(|(refurnished_owner, _)| *refurnished_owner == owner)
                .map(|(_, workspace)| workspace.clone())
                .collect();
            let change = wire::SourceChange {
                module_source: source.clone(),
                changed_modules: changed_modules.clone(),
                refurnished_workspaces: wire::RefurnishedWorkspaces(workspaces),
            };
            self.event(owner, Frame::Changed(wire::Furnishing::SourceChange(change)));
        }
    }
}

/// A Daemon that furnishes workspaces and settles their publications.
trait PublicationRunning {
    /// Furnishes a workspace for an owner: plans the publication, records it as pending and publishes it.
    fn furnish(&mut self, owner: wire::Owner, caller: translator::Caller, request: wire::FurnishRequest) -> wire::Output;

    /// Carries one publication to the translator and records the workspace as furnished when it answers.
    fn publish(&mut self, publication: emission::Publication) -> wire::Output;

    /// Furnishes again each workspace a change touched, and answers those furnished, with their owners.
    fn refurnish_changed_workspaces(&mut self, change: SnapshotChange) -> Vec<(wire::Owner, wire::Workspace)>;

    /// Settles the pending publication of one workspace from what the translator finds published.
    fn recover_one(&mut self, workspace: &wire::Workspace) -> Option<wire::Output>;

    /// Recovers each pending publication and announces those that stay refused.
    fn retry_pending_events(&mut self);

    /// Cleans after each furnished workspace that has no publication pending.
    fn maintain_workspaces(&mut self);
}

impl<E: EmissionPort, M: MemoryStore> PublicationRunning for Daemon<E, M> {
    fn furnish(&mut self, owner: wire::Owner, caller: translator::Caller, request: wire::FurnishRequest) -> wire::Output {
        if self
            .workspace(&request.workspace)
            .is_some_and(|stored| stored.owner != owner)
        {
            return wire::Output::Refused(wire::Refusal::NotAuthorized(caller));
        }
        if self
            .workspace(&request.workspace)
            .is_some_and(|stored| stored.publication_option.is_some())
        {
            return wire::Output::Refused(wire::Refusal::NotReady);
        }
        if self
            .memory
            .cleanup_maintenance
            .iter()
            .any(|maintenance| maintenance.workspace == request.workspace)
        {
            self.retry_cleanup_workspace(&request.workspace);
            if self
                .memory
                .cleanup_maintenance
                .iter()
                .any(|maintenance| maintenance.workspace == request.workspace)
            {
                return wire::Output::Refused(wire::Refusal::NotReady);
            }
        }
        let previous = self.memory.clone();
        let revision = self.memory.configuration.configuration_revision;
        let Some(layout) = self.memory.configuration.layout_for(&request.harness) else { return wire::Output::Refused(wire::Refusal::NotReady) };
        let placement_defaults = self.memory.configuration.placement_default_vector.clone();
        let defaults = self.memory.configuration.placement_defaults();
        let retention = self.memory.configuration.retention_policy.clone();
        let plan = match self.core.prepare_furnish_with_defaults(request.clone(), &defaults) {
            Ok(plan) => plan,
            Err(error) => return wire::Output::Refused(error.resolve_refusal()),
        };
        let publication = match self.core.begin_publication(
            &plan,
            PublicationContext {
                owner: owner.clone(),
                configuration_revision: revision,
                layout: layout.clone(),
                retention_policy: retention.clone(),
            },
        ) {
            Ok(publication) => publication,
            Err(_) => return wire::Output::Refused(request.workspace.clone().file_refusal()),
        };
        if let Some(stored) = self.workspace_mut(&request.workspace) {
            stored.owner = owner;
            stored.furnish_request = request.clone();
            stored.configuration_revision = revision;
            stored.layout = layout;
            stored.placement_default_vector = placement_defaults;
            stored.retention_policy = retention;
            stored.publication_option = Some(publication.clone());
        } else {
            self.memory.workspaces.push(WorkspaceState {
                owner,
                furnish_request: request.clone(),
                configuration_revision: revision,
                layout,
                placement_default_vector: placement_defaults,
                retention_policy: retention,
                furnished_workspace_option: None,
                successful_generation_vector: Vec::new(),
                repository_state_vector: Vec::new(),
                publication_option: Some(publication.clone()),
            });
        }
        self.sort();
        if self.persist().is_err() {
            self.memory = previous;
            if let Ok(core) = self.memory.rebuild_core() {
                self.core = core;
            }
            return wire::Output::Refused(wire::MatrixOperation::BeginningPublication.matrix_refusal());
        }
        self.publish(publication)
    }

    fn publish(&mut self, publication: emission::Publication) -> wire::Output {
        let requested_workspace = publication.workspace.clone();
        let publishing = match self.emit_effect(publication) {
            Ok(publishing) => publishing,
            Err(unobserved) => return wire::Output::Unobserved(unobserved),
        };
        match publishing {
            emission::Publishing::PublicationState(state) if state.workspace == requested_workspace => {
                let furnished = match self.core.complete_publication(&state) {
                    Ok(furnished) => furnished,
                    Err(_) => return wire::Output::Refused(state.workspace.file_refusal()),
                };
                let before = self.workspace(&state.workspace).cloned();
                let owner = before.as_ref().map(|stored| stored.owner.clone());
                if let Some(stored) = self.workspace_mut(&state.workspace) {
                    if let Some(previous) = stored.furnished_workspace_option.take() {
                        stored.successful_generation_vector.push(SuccessfulGeneration {
                            generation_id: previous.generation_id,
                            publication_revision: previous.publication_revision,
                        });
                    }
                    stored.furnished_workspace_option = Some(furnished.clone());
                    stored.repository_state_vector = stored
                        .publication_option
                        .as_ref()
                        .map(|pending| pending.repository_states.0.clone())
                        .unwrap_or_default();
                    stored.publication_option = None;
                }
                if let Err(error) = self.persist() {
                    if let Some(before) = before {
                        if let Some(stored) = self.workspace_mut(&state.workspace) {
                            *stored = before;
                        }
                    }
                    if let Ok(core) = self.memory.rebuild_core() {
                        self.core = core;
                    }
                    let failure = wire::MatrixAfterPublication {
                        workspace: state.workspace,
                        generation_id: state.publication_identity.generation_id,
                        publication_revision: state.publication_identity.publication_revision,
                        matrix_failure: error.matrix_failure(
                            wire::MatrixOperation::CompletingPublication,
                        ),
                    };
                    if let Some(owner) = owner {
                        self.event(owner, Frame::Changed(wire::Furnishing::MatrixAfterPublication(failure.clone())));
                    }
                    return wire::Output::MatrixAfterPublication(failure);
                }
                if let Some(owner) = owner {
                    self.event(owner, Frame::Changed(wire::Furnishing::FurnishedWorkspace(furnished.clone())));
                }
                self.clean_after_success(&furnished);
                wire::Output::Furnished(furnished)
            }
            emission::Publishing::PublicationRefusal(refusal) if refusal.workspace == requested_workspace => {
                wire::Output::Refused(wire::Refusal::FileFailure(refusal.file_failure()))
            }
            _ => wire::Output::Refused(wire::Refusal::NotReady),
        }
    }

    fn refurnish_changed_workspaces(&mut self, change: SnapshotChange) -> Vec<(wire::Owner, wire::Workspace)> {
        let mut refurnished = Vec::new();
        for workspace in change.retry_workspaces {
            let Some(stored) = self.workspace(&workspace).cloned() else {
                continue;
            };
            let owner = stored.owner.clone();
            match self.furnish(owner.clone(), translator::Caller { user_id: translator::UserId(0), process_id: translator::ProcessId(0) }, stored.furnish_request) {
                wire::Output::Furnished(_) => refurnished.push((owner, workspace)),
                wire::Output::Refused(refusal) => {
                    self.event(owner, Frame::Changed(wire::Furnishing::RefurnishFailure(wire::RefurnishFailure {
                        workspace,
                        refusal_kind: refusal.refusal_kind(),
                    })));
                }
                _ => {}
            }
        }
        refurnished
    }

    fn recover_one(&mut self, workspace: &wire::Workspace) -> Option<wire::Output> {
        let stored = self.workspace(workspace)?.clone();
        let response = match self.emit_effect(emission::InspectionRequest {
            workspace: workspace.clone(),
            publication_identity: emission::PublicationIdentity {
                generation_id: stored.publication_option.as_ref()?.generation_id.clone(),
                publication_revision: stored.publication_option.as_ref()?.intended_publication.0,
            },
            layout: stored.layout.clone(),
        }) {
            Ok(inspecting) => inspecting,
            Err(unobserved) => return Some(wire::Output::Unobserved(unobserved)),
        };
        match response {
            emission::Inspecting::PublicationInspection(inspection) if inspection.workspace == *workspace => {
                match self.core.recover_publication(&inspection) {
                    Ok(RecoveryOutcome::Finalized(furnished)) => {
                        let previous = self.memory.clone();
                        if let Some(record) = self.workspace_mut(workspace) {
                            if let Some(previous) = record.furnished_workspace_option.take() {
                                record.successful_generation_vector.push(SuccessfulGeneration {
                                    generation_id: previous.generation_id,
                                    publication_revision: previous.publication_revision,
                                });
                            }
                            record.furnished_workspace_option = Some(furnished.clone());
                            record.repository_state_vector = record
                                .publication_option
                                .as_ref()
                                .map(|pending| pending.repository_states.0.clone())
                                .unwrap_or_default();
                            record.publication_option = None;
                        }
                        if self.persist().is_err() {
                            self.memory = previous;
                            if let Ok(core) = self.memory.rebuild_core() {
                                self.core = core;
                            }
                            let failure = wire::MatrixAfterPublication {
                                workspace: workspace.clone(),
                                generation_id: furnished.generation_id,
                                publication_revision: furnished.publication_revision,
                                matrix_failure: MemoryError::Unavailable.matrix_failure(
                                    wire::MatrixOperation::CompletingPublication,
                                ),
                            };
                            self.event(stored.owner.clone(), Frame::Changed(wire::Furnishing::MatrixAfterPublication(failure.clone())));
                            return Some(wire::Output::MatrixAfterPublication(failure));
                        }
                        self.event(stored.owner.clone(), Frame::Changed(wire::Furnishing::FurnishedWorkspace(furnished.clone())));
                        self.clean_after_success(&furnished);
                        Some(wire::Output::Furnished(furnished))
                    }
                    Ok(RecoveryOutcome::Retry) => {
                        stored.publication_option.map(|pending| self.publish(pending))
                    }
                    Err(_) => Some(wire::Output::Refused(workspace.clone().file_refusal())),
                }
            }
            emission::Inspecting::PublicationRefusal(refusal) if refusal.workspace == *workspace => {
                Some(wire::Output::Refused(wire::Refusal::FileFailure(refusal.file_failure())))
            }
            _ => Some(wire::Output::Refused(wire::Refusal::NotReady)),
        }
    }

    fn retry_pending_events(&mut self) {
        let workspaces: Vec<_> = self
            .memory
            .workspaces
            .iter()
            .filter(|record| record.publication_option.is_some())
            .map(|record| record.furnish_request.workspace.clone())
            .collect();
        for workspace in workspaces {
            let owner = self.workspace(&workspace).map(|record| record.owner.clone());
            if let Some(response) = self.recover_one(&workspace) {
                if let (wire::Output::Refused(refusal), Some(owner)) = (response, owner) {
                    self.event(owner, Frame::Changed(wire::Furnishing::RefurnishFailure(wire::RefurnishFailure {
                        workspace,
                        refusal_kind: refusal.refusal_kind(),
                    })));
                }
            }
        }
    }

    fn maintain_workspaces(&mut self) {
        let furnished: Vec<_> = self
            .memory
            .workspaces
            .iter()
            .filter(|record| record.publication_option.is_none())
            .filter_map(|record| record.furnished_workspace_option.clone())
            .collect();
        for workspace in furnished {
            self.clean_after_success(&workspace);
        }
    }
}

/// A Daemon that cleans the generations a workspace no longer keeps.
trait GenerationCleaning {
    /// Starts the cleanup of the next generation a furnished workspace may drop, or retries one already begun.
    fn clean_after_success(&mut self, furnished: &wire::FurnishedWorkspace);

    /// The earlier generations a workspace may drop under the retention policy, none of them pending.
    fn cleanup_candidates(&self, workspace: &wire::Workspace) -> Vec<SuccessfulGeneration>;

    /// Carries one cleanup to the translator and records its outcome.
    fn run_cleanup(&mut self, maintenance: CleanupMaintenance);

    /// Retries each cleanup left unfinished.
    fn retry_cleanup_maintenance(&mut self);

    /// Retries a workspace's unfinished cleanup, or drops it once its generation is no longer removable.
    fn retry_cleanup_workspace(&mut self, workspace: &wire::Workspace);
}

impl<E: EmissionPort, M: MemoryStore> GenerationCleaning for Daemon<E, M> {
    fn clean_after_success(&mut self, furnished: &wire::FurnishedWorkspace) {
        if self
            .workspace(&furnished.workspace)
            .is_some_and(|stored| stored.publication_option.is_some())
        {
            return;
        }
        if self
            .memory
            .cleanup_maintenance
            .iter()
            .any(|maintenance| maintenance.workspace == furnished.workspace)
        {
            self.retry_cleanup_workspace(&furnished.workspace);
            return;
        }
        let Some(target) = self
            .cleanup_candidates(&furnished.workspace)
            .first()
            .cloned()
        else {
            return;
        };
        let maintenance = CleanupMaintenance {
            workspace: furnished.workspace.clone(),
            generation_id: target.generation_id,
            publication_revision: target.publication_revision,
        };
        self.memory.cleanup_maintenance.push(maintenance.clone());
        if self.persist().is_err() {
            self.memory
                .cleanup_maintenance
                .retain(|value| value != &maintenance);
            return;
        }
        self.run_cleanup(maintenance);
    }

    fn cleanup_candidates(&self, workspace: &wire::Workspace) -> Vec<SuccessfulGeneration> {
        let Some(stored) = self.workspace(workspace) else {
            return Vec::new();
        };
        let keep = match self.memory.configuration.retention_policy {
            meta::RetentionPolicy::KeepAll => return Vec::new(),
            meta::RetentionPolicy::KeepPrevious(ref value) => value.0.max(1) as usize,
        };
        let total = stored.successful_generation_vector.len() + usize::from(stored.furnished_workspace_option.is_some());
        let removable = total.saturating_sub(keep);
        let protected: Vec<_> = self
            .memory
            .workspaces
            .iter()
            .filter_map(|record| record.publication_option.as_ref())
            .map(|pending| emission::PublicationIdentity {
                generation_id: pending.generation_id.clone(),
                publication_revision: pending.intended_publication.0,
            })
            .collect();
        stored
            .successful_generation_vector
            .iter()
            .take(removable)
            .filter(|generation| !protected.contains(&emission::PublicationIdentity {
                generation_id: generation.generation_id.clone(),
                publication_revision: generation.publication_revision,
            }))
            .cloned()
            .collect()
    }

    fn run_cleanup(&mut self, maintenance: CleanupMaintenance) {
        let Some(stored) = self.workspace(&maintenance.workspace).cloned() else {
            return;
        };
        let owner = stored.owner.clone();
        let request = emission::CleanupRequest {
            workspace: maintenance.workspace.clone(),
            publication_identity: emission::PublicationIdentity {
                generation_id: maintenance.generation_id.clone(),
                publication_revision: maintenance.publication_revision,
            },
            layout: stored.layout,
        };
        match self.emit_effect(request) {
            Ok(emission::Cleaning::CleanupState(state))
                if state.workspace == maintenance.workspace
                    && state.publication_identity.generation_id == maintenance.generation_id
                    && state.publication_identity.publication_revision == maintenance.publication_revision =>
            {
                let previous = self.memory.clone();
                if let Some(stored) = self.workspace_mut(&maintenance.workspace) {
                    stored
                        .successful_generation_vector
                        .retain(|generation| generation.generation_id != maintenance.generation_id
                            || generation.publication_revision != maintenance.publication_revision);
                }
                self.memory
                    .cleanup_maintenance
                    .retain(|value| value != &maintenance);
                if self.persist().is_err() {
                    self.memory = previous;
                }
            }
            Ok(emission::Cleaning::FileFailure(file_failure))
                if file_failure.workspace == maintenance.workspace
                    && file_failure.file_operation == wire::FileOperation::Cleaning =>
            {
                self.event(owner, Frame::Changed(wire::Furnishing::CleanupFailure(wire::CleanupFailure {
                    workspace: maintenance.workspace,
                    generation_id: maintenance.generation_id,
                    publication_revision: maintenance.publication_revision,
                    file_failure,
                })));
            }
            _ => {}
        }
    }

    fn retry_cleanup_maintenance(&mut self) {
        let workspaces: Vec<_> = self
            .memory
            .cleanup_maintenance
            .iter()
            .map(|maintenance| maintenance.workspace.clone())
            .collect();
        for workspace in workspaces {
            self.retry_cleanup_workspace(&workspace);
        }
    }

    fn retry_cleanup_workspace(&mut self, workspace: &wire::Workspace) {
        if self
            .workspace(workspace)
            .is_some_and(|record| record.publication_option.is_some())
        {
            return;
        }
        let Some(maintenance) = self
            .memory
            .cleanup_maintenance
            .iter()
            .find(|maintenance| &maintenance.workspace == workspace)
            .cloned()
        else {
            return;
        };
        let eligible = self
            .cleanup_candidates(workspace)
            .iter()
            .any(|candidate| candidate.generation_id == maintenance.generation_id
                && candidate.publication_revision == maintenance.publication_revision);
        if eligible {
            self.run_cleanup(maintenance);
        } else {
            let previous = self.memory.clone();
            self.memory
                .cleanup_maintenance
                .retain(|value| value != &maintenance);
            if self.persist().is_err() {
                self.memory = previous;
            }
        }
    }
}

/// A Daemon that decides which owners it admits.
trait OwnerChecking {
    /// Whether an owner is the Nexus login or a configured peer.
    fn owner_allowed(&self, owner: &wire::Owner) -> bool;
}

impl<E: EmissionPort, M: MemoryStore> OwnerChecking for Daemon<E, M> {
    fn owner_allowed(&self, owner: &wire::Owner) -> bool {
        match owner {
            wire::Owner::UserId(_) => owner == &self.memory.owner,
            wire::Owner::PeerId(peer_id) => self.memory.configuration.ordinary_peers.0 .0.iter().any(|peer| &peer.peer_id == peer_id),
        }
    }
}

/// A Daemon that keeps its memory image in the Matrix.
trait MatrixKeeping {
    /// Stores the memory image in the Matrix.
    fn persist(&mut self) -> Result<(), MemoryError>;

    /// The registered source, for change.
    fn source_mut(&mut self, source: &wire::ModuleSource) -> Option<&mut Source>;

    /// The recorded state of a workspace.
    fn workspace(&self, workspace: &wire::Workspace) -> Option<&WorkspaceState>;

    /// The recorded state of a workspace, for change.
    fn workspace_mut(&mut self, workspace: &wire::Workspace) -> Option<&mut WorkspaceState>;

    /// Orders the registered sources and workspaces by their paths.
    fn sort(&mut self);
}

impl<E: EmissionPort, M: MemoryStore> MatrixKeeping for Daemon<E, M> {
    fn persist(&mut self) -> Result<(), MemoryError> {
        self.store.store(&self.memory)
    }

    fn source_mut(&mut self, source: &wire::ModuleSource) -> Option<&mut Source> {
        self.memory
            .sources
            .iter_mut()
            .find(|stored| &stored.source_snapshot.source_state.module_source() == source)
    }

    fn workspace(&self, workspace: &wire::Workspace) -> Option<&WorkspaceState> {
        self.memory
            .workspaces
            .iter()
            .find(|stored| &stored.furnish_request.workspace == workspace)
    }

    fn workspace_mut(&mut self, workspace: &wire::Workspace) -> Option<&mut WorkspaceState> {
        self.memory
            .workspaces
            .iter_mut()
            .find(|stored| &stored.furnish_request.workspace == workspace)
    }

    fn sort(&mut self) {
        self.memory
            .sources
            .sort_by_key(matrix_engine::EngineRecord::record_key);
        self.memory
            .workspaces
            .sort_by_key(|value| value.furnish_request.workspace.0 .0.clone());
    }
}
