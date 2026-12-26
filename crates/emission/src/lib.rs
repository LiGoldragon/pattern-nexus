#![allow(
    dead_code,
    non_camel_case_types,
    non_snake_case,
    unused_extern_crates,
    clippy::type_complexity
)]
#[rustfmt::skip]
extern crate alloc;
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct EmissionAttempt {
    pub configuration_revision: meta_signal_belief_nexus::ConfigurationRevision,
    pub git_executable: GitExecutable,
    pub emission: Emission,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct EmissionAttemptOutcome {
    pub configuration_revision: meta_signal_belief_nexus::ConfigurationRevision,
    pub outcome: Outcome,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct GitExecutable(pub signal_belief_nexus::ExecutablePath);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord))]
pub struct Content(pub alloc::string::String);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for Content {
    fn as_word(&self) -> &str {
        datom_codec::Keying::as_word(&self.0)
    }
    fn from_word(word: &str) -> Self {
        Self(datom_codec::Keying::from_word(word))
    }
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord))]
pub struct AbsolutePath(pub alloc::string::String);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for AbsolutePath {
    fn as_word(&self) -> &str {
        datom_codec::Keying::as_word(&self.0)
    }
    fn from_word(word: &str) -> Self {
        Self(datom_codec::Keying::from_word(word))
    }
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct ModuleFile {
    pub module_name: signal_belief_nexus::ModuleName,
    pub relative_path: signal_belief_nexus::RelativePath,
    pub placement_option: core::option::Option<signal_belief_nexus::Placement>,
    pub content: Content,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum SourceState {
    RepositoryState(signal_belief_nexus::RepositoryState),
    Directory(signal_belief_nexus::Path),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct SourceSnapshot {
    pub source_state: SourceState,
    pub module_file_vector: alloc::vec::Vec<ModuleFile>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct SkillFile {
    pub relative_path: signal_belief_nexus::RelativePath,
    pub content: Content,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct WorkspaceImage {
    pub harness: signal_belief_nexus::Harness,
    pub layout: meta_signal_belief_nexus::Layout,
    pub content: Content,
    pub skill_file_vector: alloc::vec::Vec<SkillFile>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct RepositoryStates(pub alloc::vec::Vec<signal_belief_nexus::RepositoryState>);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct FoundModules(pub alloc::vec::Vec<signal_belief_nexus::ModuleName>);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct MissingModules(pub alloc::vec::Vec<signal_belief_nexus::ModuleName>);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct PriorPublication(
    pub core::option::Option<signal_belief_nexus::PublicationRevision>,
);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct IntendedPublication(pub signal_belief_nexus::PublicationRevision);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct PublicationManifest {
    pub generation_id: signal_belief_nexus::GenerationId,
    pub intended_publication: IntendedPublication,
    pub repository_states: RepositoryStates,
    pub found_modules: FoundModules,
    pub missing_modules: MissingModules,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Publication {
    pub workspace: signal_belief_nexus::Workspace,
    pub generation_id: signal_belief_nexus::GenerationId,
    pub prior_publication: PriorPublication,
    pub intended_publication: IntendedPublication,
    pub workspace_image: WorkspaceImage,
    pub repository_states: RepositoryStates,
    pub found_modules: FoundModules,
    pub missing_modules: MissingModules,
    pub retention_policy: meta_signal_belief_nexus::RetentionPolicy,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct PublicationIdentity {
    pub generation_id: signal_belief_nexus::GenerationId,
    pub publication_revision: signal_belief_nexus::PublicationRevision,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct PublicationState {
    pub workspace: signal_belief_nexus::Workspace,
    pub publication_identity: PublicationIdentity,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct InspectionRequest {
    pub workspace: signal_belief_nexus::Workspace,
    pub publication_identity: PublicationIdentity,
    pub layout: meta_signal_belief_nexus::Layout,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct PublicationInspection {
    pub workspace: signal_belief_nexus::Workspace,
    pub publication_identity_option: core::option::Option<PublicationIdentity>,
    pub publication_manifest_option: core::option::Option<PublicationManifest>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct CleanupRequest {
    pub workspace: signal_belief_nexus::Workspace,
    pub publication_identity: PublicationIdentity,
    pub layout: meta_signal_belief_nexus::Layout,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum CleanupOutcome {
    Removed,
    AlreadyAbsent,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct CleanupState {
    pub workspace: signal_belief_nexus::Workspace,
    pub publication_identity: PublicationIdentity,
    pub cleanup_outcome: CleanupOutcome,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum SourceOperation {
    ReadingMain,
    ReadingTree,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum PublicationOperation {
    StagingSettings,
    StagingGeneration,
    WritingManifest,
    ReplacingPointer,
    InspectingPointer,
    InspectingManifest,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum InvalidPlacement {
    Unknown(alloc::string::String),
    NonScalar,
    Duplicate,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct InvalidModule {
    pub module_name: signal_belief_nexus::ModuleName,
    pub relative_path: signal_belief_nexus::RelativePath,
    pub invalid_placement: InvalidPlacement,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Unreadable_Data {
    pub path: signal_belief_nexus::Path,
    pub string: alloc::string::String,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum SourceEvidence {
    NotRepository,
    MainUnavailable,
    RevisionUnavailable,
    InvalidModule(InvalidModule),
    Translator(signal_belief_nexus::Diagnostic),
    Unreadable(Unreadable_Data),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct SourceRefusal {
    pub module_source: signal_belief_nexus::ModuleSource,
    pub source_operation: SourceOperation,
    pub source_evidence: SourceEvidence,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord))]
pub struct BoundaryRoot(pub AbsolutePath);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for BoundaryRoot {
    fn as_word(&self) -> &str {
        datom_codec::Keying::as_word(&self.0)
    }
    fn from_word(word: &str) -> Self {
        Self(datom_codec::Keying::from_word(word))
    }
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord))]
pub struct BoundaryCandidate(pub AbsolutePath);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for BoundaryCandidate {
    fn as_word(&self) -> &str {
        datom_codec::Keying::as_word(&self.0)
    }
    fn from_word(word: &str) -> Self {
        Self(datom_codec::Keying::from_word(word))
    }
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct BoundaryEvidence {
    pub boundary_root: BoundaryRoot,
    pub boundary_candidate: BoundaryCandidate,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct ExpectedRevision(
    pub core::option::Option<signal_belief_nexus::PublicationRevision>,
);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct ObservedRevision(
    pub core::option::Option<signal_belief_nexus::PublicationRevision>,
);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct RevisionEvidence {
    pub expected_revision: ExpectedRevision,
    pub observed_revision: ObservedRevision,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum PublicationEvidence {
    OutsideBoundary(BoundaryEvidence),
    DestinationUnavailable(AbsolutePath),
    PriorRevisionMismatch(RevisionEvidence),
    OwnedPointerMismatch,
    ManifestMismatch,
    SettingsConflict,
    InvalidSettings,
    PermissionDenied,
    Translator(signal_belief_nexus::Diagnostic),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct PublicationRefusal {
    pub workspace: signal_belief_nexus::Workspace,
    pub publication_operation: PublicationOperation,
    pub publication_evidence: PublicationEvidence,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Snapshotting {
    SourceSnapshot(SourceSnapshot),
    SourceRefusal(SourceRefusal),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Publishing {
    PublicationState(PublicationState),
    PublicationRefusal(PublicationRefusal),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Inspecting {
    PublicationInspection(PublicationInspection),
    PublicationRefusal(PublicationRefusal),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Cleaning {
    CleanupState(CleanupState),
    FileFailure(signal_belief_nexus::FileFailure),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Emission {
    Snapshot(signal_belief_nexus::ModuleSource),
    Publish(Publication),
    InspectPublication(InspectionRequest),
    Clean(CleanupRequest),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Outcome {
    Snapshotting(Snapshotting),
    Publishing(Publishing),
    Inspecting(Inspecting),
    Cleaning(Cleaning),
}
#[rustfmt::skip]
pub trait Emitted {
    type Outcome;
}
#[rustfmt::skip]
impl Emitted for signal_belief_nexus::ModuleSource {
    type Outcome = Snapshotting;
}
#[rustfmt::skip]
impl Emitted for Publication {
    type Outcome = Publishing;
}
#[rustfmt::skip]
impl Emitted for InspectionRequest {
    type Outcome = Inspecting;
}
#[rustfmt::skip]
impl Emitted for CleanupRequest {
    type Outcome = Cleaning;
}
/// The emission body uses the translator’s back end and keeps its generated outcome.
pub trait Emittable<Translator>: Emitted {
    fn emit(&self, translator: &Translator) -> Self::Outcome;
}

mod file_failure;
pub use file_failure::ReportingFileFailure;
pub mod module_text;
use module_text::{FrontMatter, ModuleText};
use signal::{ByteViewable as _, Restorable as _, Signal, Signalizable as _};
use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::Write as _;
use std::os::unix::fs::symlink;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

/// The process-side implementation of Belief's external effects.
///
/// The executable is supplied configuration. Each publication carries the
/// coherent retention policy selected by the Nexus. The Nexus sends only
/// typed `Emission` values and never observes command lines or paths
/// that have not passed through this boundary. Each emission is one call,
/// its `Emittable` below.
#[derive(Clone, Debug)]
pub struct FileEmission {
    git_executable: PathBuf,
}

impl TryFrom<PathBuf> for FileEmission {
    type Error = String;

    fn try_from(git_executable: PathBuf) -> Result<Self, Self::Error> {
        if git_executable.as_os_str().is_empty() { return Err("git executable must be named".into()); }
        Ok(Self { git_executable })
    }
}

use signal_belief_nexus as wire;

pub trait SourceIdentifying {
    fn module_source(&self) -> wire::ModuleSource;
    fn repository_state(&self) -> Option<&wire::RepositoryState>;
}

impl SourceIdentifying for SourceState {
    fn module_source(&self) -> wire::ModuleSource {
        match self {
            Self::RepositoryState(state) => wire::ModuleSource::Repository(state.repository.clone()),
            Self::Directory(path) => wire::ModuleSource::Directory(path.clone()),
        }
    }

    fn repository_state(&self) -> Option<&wire::RepositoryState> {
        match self { Self::RepositoryState(state) => Some(state), Self::Directory(_) => None }
    }
}

trait SourceReading {
    fn snapshot_result(&self, source: &wire::ModuleSource) -> Result<SourceSnapshot, SnapshotFailure>;
    fn repository_snapshot(&self, path: &wire::Path) -> Result<SourceSnapshot, SnapshotFailure>;
}

impl SourceReading for FileEmission {
    fn snapshot_result(&self, source: &wire::ModuleSource) -> Result<SourceSnapshot, SnapshotFailure> {
        match source {
            wire::ModuleSource::Repository(path) => self.repository_snapshot(&path.0),
            wire::ModuleSource::Directory(path) => path.directory_snapshot()
                .map_err(TreeRefusing::tree_refusal),
        }
    }

    fn repository_snapshot(&self, path: &wire::Path) -> Result<SourceSnapshot, SnapshotFailure> {
        let root = PathBuf::from(&path.0);
        if !root.is_dir() {
            return Err(SnapshotFailure {
                source_operation: SourceOperation::ReadingMain,
                source_evidence: SourceEvidence::NotRepository,
            });
        }
        if let Err(diagnostic) = self.git(&root, ["rev-parse", "--git-dir"]) {
            return Err(SnapshotFailure {
                source_operation: SourceOperation::ReadingMain,
                source_evidence: if diagnostic.exit_status_option.is_some() {
                    SourceEvidence::NotRepository
                } else {
                    SourceEvidence::Translator(diagnostic)
                },
            });
        }

        // Resolve the commit once. Every later read names this object, so a
        // concurrently moving main cannot braid two revisions into a snapshot.
        let revision = self.git(&root, ["rev-parse", "--verify", "refs/heads/main^{commit}"])
            .map_err(|diagnostic| SnapshotFailure {
                source_operation: SourceOperation::ReadingMain,
                source_evidence: if diagnostic.exit_status_option.is_some() {
                    SourceEvidence::MainUnavailable
                } else {
                    SourceEvidence::Translator(diagnostic)
                },
            })?;
        let revision = String::from_utf8(revision)
            .ok()
            .map(|value| value.trim().to_owned())
            .filter(|value| value.is_git_object_id())
            .ok_or(SnapshotFailure {
                source_operation: SourceOperation::ReadingMain,
                source_evidence: SourceEvidence::RevisionUnavailable,
            })?;

        let listing = self
            .git_bytes(&root, [OsStr::new("ls-tree"), OsStr::new("-r"), OsStr::new("-z"), OsStr::new("--name-only"), OsStr::new(&revision)])
            .map_err(|diagnostic| SnapshotFailure {
                source_operation: SourceOperation::ReadingTree,
                source_evidence: SourceEvidence::Translator(diagnostic),
            })?;
        let paths = listing.split(|b| *b == 0).filter(|raw| !raw.is_empty())
            .map(|raw| std::str::from_utf8(raw).map(str::to_owned).map_err(|_| SourceEvidence::RevisionUnavailable));
        let modules = paths.read_modules(|path| {
            let object = format!("{revision}:{path}");
            let bytes = self.git_bytes(&root, [OsStr::new("show"), OsStr::new(&object)])
                .map_err(SourceEvidence::Translator)?;
            String::from_utf8(bytes).map_err(|_| SourceEvidence::RevisionUnavailable)
        }).map_err(TreeRefusing::tree_refusal)?;
        Ok(SourceSnapshot {
            source_state: SourceState::RepositoryState(wire::RepositoryState {
                repository: wire::Repository(path.clone()), source_revision: wire::SourceRevision(revision),
            }),
            module_file_vector: modules,
        })
    }
}

/// A reader reports its failed operation; the emission already names the source.
#[derive(Debug)]
struct SnapshotFailure {
    source_operation: SourceOperation,
    source_evidence: SourceEvidence,
}

trait TreeRefusing {
    fn tree_refusal(self) -> SnapshotFailure;
}

impl TreeRefusing for SourceEvidence {
    fn tree_refusal(self) -> SnapshotFailure {
        SnapshotFailure { source_operation: SourceOperation::ReadingTree, source_evidence: self }
    }
}

trait ModuleListing {
    fn read_modules(self, read: impl FnMut(&str) -> Result<String, SourceEvidence>) -> Result<Vec<ModuleFile>, SourceEvidence>;
}

impl<I: Iterator<Item = Result<String, SourceEvidence>>> ModuleListing for I {
    fn read_modules(self, mut read: impl FnMut(&str) -> Result<String, SourceEvidence>) -> Result<Vec<ModuleFile>, SourceEvidence> {
        let mut modules = Vec::new();
        for path in self {
            let path = path?;
            let Some(module_name) = path.module_name_from_path() else { continue };
            let content = read(&path)?;
            let relative_path = wire::RelativePath(path);
            let placement_option = ModuleText::from(content.as_str()).placement_from_frontmatter(&module_name, &relative_path)
                .map_err(SourceEvidence::InvalidModule)?;
            modules.push(ModuleFile { module_name, relative_path, placement_option, content: Content(content) });
        }
        modules.sort_by(|a,b| a.relative_path.0.cmp(&b.relative_path.0));
        Ok(modules)
    }
}

trait DirectoryReading {
    fn directory_snapshot(&self) -> Result<SourceSnapshot, SourceEvidence>;
}

impl DirectoryReading for wire::Path {
    fn directory_snapshot(&self) -> Result<SourceSnapshot, SourceEvidence> {
        let root = Path::new(&self.0);
        let mut paths = Vec::new();
        for kind in root.directory_entries()? {
            if kind.file_name().to_str().and_then(ModuleKindReading::module_kind).is_none() || !kind.entry_type()?.is_dir() { continue; }
            for subject in kind.path().directory_entries()? {
                if !subject.entry_type()?.is_dir() { continue; }
                for version in subject.path().directory_entries()? {
                    let file = version.path();
                    let relative = file.strip_prefix(root).expect("entry below its directory");
                    if let Some(relative) = relative.to_str() {
                        if version.entry_type()?.is_file() { paths.push(relative.to_owned()); }
                    }
                }
            }
        }
        let modules = paths.into_iter().map(Ok).read_modules(|relative| {
            let file = root.join(relative);
            fs::read_to_string(&file).map_err(|e| file.unreadable(e))
        })?;
        Ok(SourceSnapshot { source_state: SourceState::Directory(self.clone()), module_file_vector: modules })
    }
}

trait PathEvidencing {
    fn unreadable(&self, error: std::io::Error) -> SourceEvidence;
}

impl PathEvidencing for Path {
    fn unreadable(&self, error: std::io::Error) -> SourceEvidence {
        SourceEvidence::Unreadable(Unreadable_Data { path: wire::Path(self.to_string_lossy().into_owned()), string: error.to_string() })
    }
}

trait DirectoryListing {
    fn directory_entries(&self) -> Result<Vec<fs::DirEntry>, SourceEvidence>;
}

impl DirectoryListing for Path {
    fn directory_entries(&self) -> Result<Vec<fs::DirEntry>, SourceEvidence> {
        let mut entries = fs::read_dir(self).map_err(|e| self.unreadable(e))?
            .collect::<Result<Vec<_>, _>>().map_err(|e| self.unreadable(e))?;
        entries.sort_by_key(fs::DirEntry::file_name);
        Ok(entries)
    }
}

trait EntryInspecting {
    fn entry_type(&self) -> Result<fs::FileType, SourceEvidence>;
}

impl EntryInspecting for fs::DirEntry {
    fn entry_type(&self) -> Result<fs::FileType, SourceEvidence> {
        self.file_type().map_err(|e| self.path().unreadable(e))
    }
}

/// A file emission running its Git executable.
trait GitRunning {
    /// Runs Git in a root with arguments known at compile time and answers its output.
    fn git<const N: usize>(&self, root: &Path, args: [&str; N]) -> Result<Vec<u8>, signal_belief_nexus::Diagnostic>;

    /// Runs Git in a root with arguments and answers its output.
    fn git_bytes<I, S>(&self, root: &Path, args: I) -> Result<Vec<u8>, signal_belief_nexus::Diagnostic>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>;

    /// The diagnostic of a Git run that did not succeed.
    fn diagnostic(&self, status: Option<i64>, text: String) -> signal_belief_nexus::Diagnostic;
}

impl GitRunning for FileEmission {
    fn git<const N: usize>(&self, root: &Path, args: [&str; N]) -> Result<Vec<u8>, signal_belief_nexus::Diagnostic> {
        self.git_bytes(root, args.map(OsStr::new))
    }

    fn git_bytes<I, S>(&self, root: &Path, args: I) -> Result<Vec<u8>, signal_belief_nexus::Diagnostic>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let output = Command::new(&self.git_executable)
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .map_err(|error| self.diagnostic(None, error.to_string()))?;
        if output.status.success() {
            Ok(output.stdout)
        } else {
            Err(self.diagnostic(output.status.code().map(|value| value as i64), String::from_utf8_lossy(&output.stderr).into_owned()))
        }
    }

    fn diagnostic(&self, status: Option<i64>, text: String) -> signal_belief_nexus::Diagnostic {
        signal_belief_nexus::Diagnostic {
            executable_path: signal_belief_nexus::ExecutablePath(self.git_executable.to_string_lossy().into_owned()),
            exit_status_option: status.map(signal_belief_nexus::ExitStatus),
            string: text,
        }
    }
}

/// A file emission writing one publication.
trait PublicationWriting {
    /// Replaces the workspace's owned publication, or refuses with the evidence.
    fn publish_result(&self, publication: &Publication) -> Result<PublicationState, PublicationRefusal>;
}

impl PublicationWriting for FileEmission {
    fn publish_result(&self, publication: &Publication) -> Result<PublicationState, PublicationRefusal> {
        let workspace = PathBuf::from(&((publication.workspace.0).0));
        let operation = PublicationOperation::StagingGeneration;
        let paths = PublicationPaths::new(&workspace, &publication.workspace_image.layout)
            .map_err(|evidence| evidence.publication_refusal(publication, operation.clone()))?;
        paths.prevalidate(publication)
            .map_err(|evidence| evidence.publication_refusal(publication, operation.clone()))?;
        let identity = publication.identity();
        let existing = paths.resolve_publication(&identity, &publication.workspace)?;
        let intended_manifest = publication.manifest();
        if existing.as_ref().is_some_and(|value| value.manifest != intended_manifest) {
            return Err(PublicationEvidence::ManifestMismatch.publication_refusal(publication, PublicationOperation::InspectingManifest));
        }

        let current = paths.inspect_current(publication)?;
        let observed = current.as_ref().map(|(_, manifest)| manifest.intended_publication.0);
        if observed != publication.prior_publication.0 {
            return Err(PublicationEvidence::PriorRevisionMismatch(RevisionEvidence {
                    expected_revision: ExpectedRevision(publication.prior_publication.0),
                    observed_revision: ObservedRevision(observed),
                }).publication_refusal(publication, PublicationOperation::InspectingManifest));
        }

        fs::create_dir_all(&paths.generations)
            .and_then(|_| fs::create_dir_all(paths.settings.parent().expect("settings has parent")))
            .and_then(|_| fs::create_dir_all(paths.skills_link.parent().expect("skills has parent")))
            .map_err(|error| PublicationEvidence::io_evidence(&paths.workspace, error).publication_refusal(publication, operation.clone()))?;

        paths.prepare_capability_links(publication)
            .map_err(|evidence| evidence.publication_refusal(publication, PublicationOperation::StagingGeneration))?;
        paths.write_settings(publication)
            .map_err(|evidence| evidence.publication_refusal(publication, PublicationOperation::StagingSettings))?;

        let generation = if let Some(existing) = existing {
            existing.path
        } else {
            let generation = paths.publication_directory(&identity)
                .map_err(|evidence| evidence.publication_refusal(publication, operation.clone()))?;
            paths.stage_generation(publication, &generation, &intended_manifest)
                .map_err(|evidence| evidence.publication_refusal(publication, operation.clone()))?;
            generation
        };

        paths.replace_current(publication, &generation)?;
        Ok(PublicationState {
            workspace: publication.workspace.clone(),
            publication_identity: identity,
        })
    }
}

/// What the translator does with the emission it is sent: the one call that
/// emission makes, its outcome answered in the emission's own place.
pub trait Executing {
    fn execute(&self, emission: Emission) -> Outcome;
}

impl Executing for FileEmission {
    fn execute(&self, emission: Emission) -> Outcome {
        match emission {
            Emission::Snapshot(repository) => Outcome::Snapshotting(repository.emit(self)),
            Emission::Publish(publication) => Outcome::Publishing(publication.emit(self)),
            Emission::InspectPublication(request) => Outcome::Inspecting(request.emit(self)),
            Emission::Clean(request) => Outcome::Cleaning(request.emit(self)),
        }
    }
}

/// Reads the requested source, tagging any refusal with that source.
impl Emittable<FileEmission> for wire::ModuleSource {
    fn emit(&self, files: &FileEmission) -> Snapshotting {
        match files.snapshot_result(self) {
            Ok(snapshot) => Snapshotting::SourceSnapshot(snapshot),
            Err(failure) => Snapshotting::SourceRefusal(SourceRefusal {
                module_source: self.clone(),
                source_operation: failure.source_operation,
                source_evidence: failure.source_evidence,
            }),
        }
    }
}

/// Replaces one owned publication atomically.
impl Emittable<FileEmission> for Publication {
    fn emit(&self, files: &FileEmission) -> Publishing {
        match files.publish_result(self) {
            Ok(state) => Publishing::PublicationState(state),
            Err(refusal) => Publishing::PublicationRefusal(refusal),
        }
    }
}

/// Observes one workspace's publication pointer and manifest, untrusted.
impl Emittable<FileEmission> for InspectionRequest {
    fn emit(&self, _files: &FileEmission) -> Inspecting {
        let refused = |publication_evidence| {
            Inspecting::PublicationRefusal(PublicationRefusal {
                workspace: self.workspace.clone(),
                publication_operation: PublicationOperation::InspectingPointer,
                publication_evidence,
            })
        };
        let workspace = PathBuf::from(&((self.workspace.0).0));
        let paths = match PublicationPaths::new(&workspace, &self.layout) {
            Ok(paths) => paths,
            Err(evidence) => return refused(evidence),
        };
        if let Err(refusal) = paths.resolve_publication(&self.publication_identity, &self.workspace) {
            return Inspecting::PublicationRefusal(refusal);
        }
        match paths.inspect_untrusted(&self.workspace) {
            Ok((pointer, manifest)) => Inspecting::PublicationInspection(PublicationInspection {
                workspace: self.workspace.clone(),
                publication_identity_option: pointer,
                publication_manifest_option: manifest,
            }),
            Err(refusal) => Inspecting::PublicationRefusal(refusal),
        }
    }
}

/// Removes one proven-owned superseded generation, idempotently.
impl Emittable<FileEmission> for CleanupRequest {
    fn emit(&self, _files: &FileEmission) -> Cleaning {
        let workspace = PathBuf::from(&((self.workspace.0).0));
        let paths = match PublicationPaths::new(&workspace, &self.layout) {
            Ok(paths) => paths,
            Err(evidence) => return Cleaning::FileFailure(evidence.cleanup_failure(&self.workspace)),
        };
        match paths.cleanup(&self.publication_identity, &self.workspace) {
            Ok(cleanup_outcome) => Cleaning::CleanupState(CleanupState {
                workspace: self.workspace.clone(),
                publication_identity: self.publication_identity.clone(),
                cleanup_outcome,
            }),
            Err(evidence) => Cleaning::FileFailure(evidence.cleanup_failure(&self.workspace)),
        }
    }
}

/// A module's text read for the placement its front matter names.
trait PlacementReading {
    /// The placement the front matter names, or none; an invalid one is refused as an invalid module.
    fn placement_from_frontmatter(
        &self,
        module_name: &signal_belief_nexus::ModuleName,
        relative_path: &signal_belief_nexus::RelativePath,
    ) -> Result<Option<signal_belief_nexus::Placement>, InvalidModule>;
}

impl PlacementReading for ModuleText<'_> {
    fn placement_from_frontmatter(
        &self,
        module_name: &signal_belief_nexus::ModuleName,
        relative_path: &signal_belief_nexus::RelativePath,
    ) -> Result<Option<signal_belief_nexus::Placement>, InvalidModule> {
        let invalid = |invalid_placement| InvalidModule { module_name: module_name.clone(), relative_path: relative_path.clone(), invalid_placement };
        let values = self.values("placement");
        if values.len() > 1 {
            return Err(invalid(InvalidPlacement::Duplicate));
        }
        // The belief repositories' spelling: the system prompt, or loaded on demand.
        values
            .first()
            .map(|value| match *value {
                "system" => Ok(signal_belief_nexus::Placement::SystemPrompt),
                "on-demand" => Ok(signal_belief_nexus::Placement::Skills),
                "" => Err(invalid(InvalidPlacement::NonScalar)),
                value if matches!(value.as_bytes().first(), Some(b'[' | b'{' | b'|' | b'>')) => Err(invalid(InvalidPlacement::NonScalar)),
                value => Err(invalid(InvalidPlacement::Unknown(value.into()))),
            })
            .transpose()
    }
}

/// What identifies a publication.
trait Identified {
    /// The identity of the publication: its generation and its revision.
    fn identity(&self) -> PublicationIdentity;
}

impl Identified for Publication {
    fn identity(&self) -> PublicationIdentity {
        PublicationIdentity {
            generation_id: self.generation_id.clone(),
            publication_revision: self.intended_publication.0,
        }
    }
}

impl Identified for PublicationManifest {
    fn identity(&self) -> PublicationIdentity {
        PublicationIdentity {
            generation_id: self.generation_id.clone(),
            publication_revision: self.intended_publication.0,
        }
    }
}

/// A publication's manifest.
pub trait Manifesting {
    /// The manifest a publication intends to leave in its generation.
    fn manifest(&self) -> PublicationManifest;
}

impl Manifesting for Publication {
    fn manifest(&self) -> PublicationManifest {
        PublicationManifest {
            generation_id: self.generation_id.clone(),
            intended_publication: self.intended_publication.clone(),
            repository_states: self.repository_states.clone(),
            found_modules: self.found_modules.clone(),
            missing_modules: self.missing_modules.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct LegacyContentDirectory(signal_belief_nexus::GenerationId);

#[derive(Clone, Debug, PartialEq, Eq)]
struct PublicationDirectory(PublicationIdentity);

#[derive(Clone, Debug, PartialEq, Eq)]
enum PublicationAddress {
    Legacy(LegacyContentDirectory),
    Publication(PublicationDirectory),
}

#[derive(Debug)]
struct ResolvedPublication {
    path: PathBuf,
    manifest: PublicationManifest,
}

#[derive(Debug)]
struct PublicationPaths {
    workspace: PathBuf,
    owned: PathBuf,
    generations: PathBuf,
    current: PathBuf,
    settings: PathBuf,
    instructions: PathBuf,
    skills_link: PathBuf,
}

/// Publication paths opened in a workspace.
trait PublicationOpening: Sized {
    /// Opens the paths of a workspace under a layout, refusing a workspace that is not a plain directory.
    fn new(workspace: &Path, layout: &meta_signal_belief_nexus::Layout) -> Result<Self, PublicationEvidence>;
}

impl PublicationOpening for PublicationPaths {
    fn new(workspace: &Path, layout: &meta_signal_belief_nexus::Layout) -> Result<Self, PublicationEvidence> {
        if !workspace.is_dir()
            || fs::symlink_metadata(workspace).map(|metadata| metadata.file_type().is_symlink()).unwrap_or(true)
        {
            return Err(PublicationEvidence::DestinationUnavailable(AbsolutePath(workspace.to_string_lossy().into_owned())));
        }
        let owned_rel = ((layout.owned_root.0).0).safe_relative()?;
        let generations_rel = ((layout.generations_directory.0).0).safe_relative()?;
        let current_rel = ((layout.current_link.0).0).safe_relative()?;
        let settings_rel = ((layout.settings_file.0).0).safe_relative()?;
        let instructions_rel = ((layout.instructions_file.0).0).safe_relative()?;
        let skills_rel = ((layout.skills_directory.0).0).safe_relative()?;
        let owned = workspace.join(owned_rel);
        Ok(Self {
            workspace: workspace.to_owned(),
            generations: owned.join(generations_rel),
            current: owned.join(current_rel),
            settings: workspace.join(settings_rel),
            instructions: instructions_rel,
            skills_link: workspace.join(skills_rel),
            owned,
        })
    }
}

/// Publication paths validating what a publication would write.
trait PublicationValidating {
    /// Checks that the publication would stay within the workspace's owned paths.
    fn prevalidate(&self, publication: &Publication) -> Result<(), PublicationEvidence>;

    /// Checks that a generation id is one plain path component.
    fn validate_generation(&self, generation: &signal_belief_nexus::GenerationId) -> Result<(), PublicationEvidence>;
}

impl PublicationValidating for PublicationPaths {
    fn prevalidate(&self, publication: &Publication) -> Result<(), PublicationEvidence> {
        for path in [&self.owned, &self.generations, &self.settings, &self.skills_link] {
            self.workspace.ensure_no_ancestor_symlink(path)?;
        }
        if let Ok(metadata) = fs::symlink_metadata(&self.owned) {
            if !metadata.is_dir() || metadata.file_type().is_symlink() {
                return Err(PublicationEvidence::boundary(&self.workspace, &self.owned));
            }
        }
        match publication.workspace_image.harness {
            signal_belief_nexus::Harness::Codex => if let Ok(metadata) = fs::symlink_metadata(&self.settings) {
                if !metadata.is_file() || metadata.file_type().is_symlink() { return Err(PublicationEvidence::boundary(&self.workspace, &self.settings)); }
            },
            signal_belief_nexus::Harness::Claude => if let Ok(metadata) = fs::symlink_metadata(&self.settings) {
                if !metadata.file_type().is_symlink() || fs::read_link(&self.settings).ok().as_deref() != Some(self.current.join(&self.instructions).as_path()) { return Err(PublicationEvidence::boundary(&self.workspace, &self.settings)); }
            },
        }
        if let Ok(metadata) = fs::symlink_metadata(&self.skills_link) {
            let expected = match publication.workspace_image.harness { signal_belief_nexus::Harness::Codex => PathBuf::from("../.belief/current/skills"), signal_belief_nexus::Harness::Claude => self.current.join("skills") };
            if !metadata.file_type().is_symlink() || fs::read_link(&self.skills_link).ok().as_deref() != Some(expected.as_path()) {
                return Err(PublicationEvidence::boundary(&self.workspace, &self.skills_link));
            }
        }
        let _ = self.rendered_settings(publication)?;
        let publication_directory = self.publication_directory(&publication.identity())?;
        let mut skill_paths = Vec::new();
        for skill in &publication.workspace_image.skill_file_vector {
            let relative = skill.relative_path.0.safe_relative()?;
            if skill_paths.iter().any(|existing: &PathBuf|
                relative.starts_with(existing) || existing.starts_with(&relative))
            {
                return Err(PublicationEvidence::PermissionDenied);
            }
            skill_paths.push(relative.clone());
            let candidate = publication_directory.join("skills").join(relative);
            if !candidate.starts_with(&self.generations) {
                return Err(PublicationEvidence::boundary(&self.generations, &candidate));
            }
        }
        let _ = self.legacy_directory(&publication.generation_id)?;
        Ok(())
    }

    fn validate_generation(&self, generation: &signal_belief_nexus::GenerationId) -> Result<(), PublicationEvidence> {
        if generation.0.is_empty() || generation.0.contains('/') || generation.0.contains('\\') || generation.0 == "." || generation.0 == ".." {
            return Err(PublicationEvidence::boundary(&self.generations, &self.generations.join(&generation.0)));
        }
        Ok(())
    }
}

/// Publication paths addressing generations.
trait PublicationAddressing {
    /// The directory a generation had before publications were addressed by revision.
    fn legacy_directory(&self, generation: &signal_belief_nexus::GenerationId) -> Result<PathBuf, PublicationEvidence>;

    /// The directory name of a publication: its revision and its generation id in hex.
    fn publication_component(&self, identity: &PublicationIdentity) -> Result<String, PublicationEvidence>;

    /// The directory of a publication under the generations directory.
    fn publication_directory(&self, identity: &PublicationIdentity) -> Result<PathBuf, PublicationEvidence>;
}

impl PublicationAddressing for PublicationPaths {
    fn legacy_directory(&self, generation: &signal_belief_nexus::GenerationId) -> Result<PathBuf, PublicationEvidence> {
        self.validate_generation(generation)?;
        Ok(self.generations.join(&generation.0))
    }

    fn publication_component(&self, identity: &PublicationIdentity) -> Result<String, PublicationEvidence> {
        self.validate_generation(&identity.generation_id)?;
        if identity.publication_revision.0 <= 0 {
            return Err(PublicationEvidence::boundary(&self.generations, &self.generations.join(identity.publication_revision.0.to_string())));
        }
        let mut hex = String::with_capacity(identity.generation_id.0.len() * 2);
        for byte in identity.generation_id.0.as_bytes() {
            use std::fmt::Write as _;
            write!(&mut hex, "{byte:02x}").expect("writing to String cannot fail");
        }
        Ok(format!("publication-{}-{hex}", identity.publication_revision.0))
    }

    fn publication_directory(&self, identity: &PublicationIdentity) -> Result<PathBuf, PublicationEvidence> {
        Ok(self.generations.join(self.publication_component(identity)?))
    }
}

/// Publication paths inspecting what is published.
trait PublicationInspecting {
    /// Reads the manifest of one candidate directory, if it exists, and how it is addressed.
    fn inspect_candidate(&self, path: &Path) -> Result<Option<(PublicationAddress, PublicationManifest)>, PublicationEvidence>;

    /// Finds the one directory a publication identity is already published in, if any.
    fn resolve_publication(
        &self,
        identity: &PublicationIdentity,
        workspace: &signal_belief_nexus::Workspace,
    ) -> Result<Option<ResolvedPublication>, PublicationRefusal>;

    /// Reads the current publication, refusing a pointer and manifest that disagree.
    fn inspect_current(&self, publication: &Publication) -> Result<Option<(PublicationIdentity, PublicationManifest)>, PublicationRefusal>;

    /// Reads the current pointer and its manifest, trusting neither.
    fn inspect_untrusted(
        &self,
        workspace: &signal_belief_nexus::Workspace,
    ) -> Result<(Option<PublicationIdentity>, Option<PublicationManifest>), PublicationRefusal>;
}

impl PublicationInspecting for PublicationPaths {
    fn inspect_candidate(&self, path: &Path) -> Result<Option<(PublicationAddress, PublicationManifest)>, PublicationEvidence> {
        let metadata = match fs::symlink_metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(PublicationEvidence::io_evidence(path, error)),
        };
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return Err(PublicationEvidence::ManifestMismatch);
        }
        let manifest = PublicationManifest::read_manifest(&path.join("manifest.signal")).map_err(|_| PublicationEvidence::ManifestMismatch)?;
        let component = path.file_name().and_then(|value| value.to_str()).ok_or(PublicationEvidence::ManifestMismatch)?;
        let legacy = component == manifest.generation_id.0;
        let publication = component == self.publication_component(&manifest.identity())?;
        let address = match (legacy, publication) {
            (true, false) => PublicationAddress::Legacy(LegacyContentDirectory(manifest.generation_id.clone())),
            (false, true) => PublicationAddress::Publication(PublicationDirectory(manifest.identity())),
            _ => return Err(PublicationEvidence::ManifestMismatch),
        };
        Ok(Some((address, manifest)))
    }

    fn resolve_publication(
        &self,
        identity: &PublicationIdentity,
        workspace: &signal_belief_nexus::Workspace,
    ) -> Result<Option<ResolvedPublication>, PublicationRefusal> {
        let staging = |evidence: PublicationEvidence| evidence.inspection_refusal(workspace, PublicationOperation::StagingGeneration);
        let inspecting = |evidence: PublicationEvidence| evidence.inspection_refusal(workspace, PublicationOperation::InspectingManifest);
        let legacy = self.legacy_directory(&identity.generation_id).map_err(staging)?;
        let publication = self.publication_directory(identity).map_err(staging)?;
        if legacy == publication {
            return Err(staging(PublicationEvidence::ManifestMismatch));
        }
        let legacy_value = self.inspect_candidate(&legacy);
        let publication_value = self.inspect_candidate(&publication);
        let legacy_value = legacy_value.map_err(inspecting)?;
        let publication_value = publication_value.map_err(inspecting)?;
        let mut matching = Vec::new();
        if let Some((_, manifest)) = legacy_value {
            if manifest.identity() == *identity {
                matching.push(ResolvedPublication { path: legacy, manifest });
            }
        }
        if let Some((_, manifest)) = publication_value {
            if manifest.identity() != *identity {
                return Err(inspecting(PublicationEvidence::ManifestMismatch));
            }
            matching.push(ResolvedPublication { path: publication, manifest });
        }
        match matching.len() {
            0 => Ok(None),
            1 => Ok(matching.pop()),
            _ => Err(inspecting(PublicationEvidence::ManifestMismatch)),
        }
    }

    fn inspect_current(&self, publication: &Publication) -> Result<Option<(PublicationIdentity, PublicationManifest)>, PublicationRefusal> {
        let (pointer, manifest) = self.inspect_untrusted(&publication.workspace)?;
        match (pointer, manifest) {
            (None, None) => Ok(None),
            (Some(pointer), Some(manifest)) if pointer.generation_id == manifest.generation_id && pointer.publication_revision == manifest.intended_publication.0 => Ok(Some((pointer, manifest))),
            _ => Err(PublicationEvidence::ManifestMismatch.publication_refusal(publication, PublicationOperation::InspectingManifest)),
        }
    }

    fn inspect_untrusted(
        &self,
        workspace: &signal_belief_nexus::Workspace,
    ) -> Result<(Option<PublicationIdentity>, Option<PublicationManifest>), PublicationRefusal> {
        let target = match fs::read_link(&self.current) {
            Ok(target) => target,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok((None, None)),
            Err(error) => return Err(PublicationEvidence::io_evidence(&self.current, error).inspection_refusal(workspace, PublicationOperation::InspectingPointer)),
        };
        let absolute = self.owned.join(&target);
        let relative = absolute.strip_prefix(&self.generations)
            .map_err(|_| PublicationEvidence::boundary(&self.generations, &absolute).inspection_refusal(workspace, PublicationOperation::InspectingPointer))?;
        if relative.components().count() != 1 {
            return Err(PublicationEvidence::boundary(&self.generations, &absolute).inspection_refusal(workspace, PublicationOperation::InspectingPointer));
        }
        let (_, manifest) = self.inspect_candidate(&absolute)
            .map_err(|evidence| evidence.inspection_refusal(workspace, PublicationOperation::InspectingManifest))?
            .ok_or_else(|| PublicationEvidence::ManifestMismatch.inspection_refusal(workspace, PublicationOperation::InspectingManifest))?;
        let pointer = manifest.identity();
        Ok((Some(pointer), Some(manifest)))
    }
}

/// Publication paths staging and replacing a publication.
trait PublicationStaging {
    /// Makes the skills link and the Claude settings link where they are absent.
    fn prepare_capability_links(&self, publication: &Publication) -> Result<(), PublicationEvidence>;

    /// Writes the rendered settings, if they change anything.
    fn write_settings(&self, publication: &Publication) -> Result<(), PublicationEvidence>;

    /// The settings text the publication renders, or none when it changes nothing.
    fn rendered_settings(&self, publication: &Publication) -> Result<Option<String>, PublicationEvidence>;

    /// Writes a generation into a staging directory and renames it into place.
    fn stage_generation(&self, publication: &Publication, generation: &Path, manifest: &PublicationManifest) -> Result<(), PublicationEvidence>;

    /// Points the current link at a generation, if the prior revision still stands.
    fn replace_current(&self, publication: &Publication, generation: &Path) -> Result<(), PublicationRefusal>;
}

impl PublicationStaging for PublicationPaths {
    fn prepare_capability_links(&self, publication: &Publication) -> Result<(), PublicationEvidence> {
        if self.skills_link.exists() || fs::symlink_metadata(&self.skills_link).is_ok() {
        } else {
            let target = match publication.workspace_image.harness { signal_belief_nexus::Harness::Codex => PathBuf::from("../.belief/current/skills"), signal_belief_nexus::Harness::Claude => self.current.join("skills") };
            symlink(target, &self.skills_link).map_err(|error| PublicationEvidence::io_evidence(&self.skills_link, error))?;
            self.skills_link.sync_parent().map_err(|error| PublicationEvidence::io_evidence(&self.skills_link, error))?;
        }
        if matches!(publication.workspace_image.harness, signal_belief_nexus::Harness::Claude)
            && !self.settings.exists() && fs::symlink_metadata(&self.settings).is_err() {
            symlink(self.current.join(&self.instructions), &self.settings).map_err(|error| PublicationEvidence::io_evidence(&self.settings, error))?;
            self.settings.sync_parent().map_err(|error| PublicationEvidence::io_evidence(&self.settings, error))?;
        }
        Ok(())
    }

    fn write_settings(&self, publication: &Publication) -> Result<(), PublicationEvidence> {
        let Some(rendered) = self.rendered_settings(publication)? else { return Ok(()) };
        self.settings.atomic_file(rendered.as_bytes()).map_err(|error| PublicationEvidence::io_evidence(&self.settings, error))
    }

    fn rendered_settings(&self, publication: &Publication) -> Result<Option<String>, PublicationEvidence> {
        if matches!(publication.workspace_image.harness, signal_belief_nexus::Harness::Claude) { return Ok(None); }
        let existing = match fs::read_to_string(&self.settings) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(PublicationEvidence::io_evidence(&self.settings, error)),
        };
        let mut document = existing.parse::<toml_edit::DocumentMut>()
            .map_err(|_| PublicationEvidence::InvalidSettings)?;
        let key = &publication.workspace_image.layout.instructions_setting.0;
        if key.is_empty() { return Err(PublicationEvidence::InvalidSettings); }
        let value = self.current.join(&self.instructions).to_string_lossy().into_owned();
        let marker = format!("{key}_belief_nexus_managed");
        match document.get(key) {
            None => {
                if document.get(&marker).is_some() { return Err(PublicationEvidence::SettingsConflict); }
                document[key] = toml_edit::value(value.clone());
                document[&marker] = toml_edit::value(value);
            }
            Some(item) => {
                let owned_value = item.as_str() == Some(value.as_str())
                    && document.get(&marker).and_then(toml_edit::Item::as_str) == Some(value.as_str());
                if !owned_value { return Err(PublicationEvidence::SettingsConflict); }
            }
        }
        let rendered = document.to_string();
        if rendered == existing { Ok(None) } else { Ok(Some(rendered)) }
    }

    fn stage_generation(&self, publication: &Publication, generation: &Path, manifest: &PublicationManifest) -> Result<(), PublicationEvidence> {
        let address = self.publication_component(&publication.identity())?;
        let staging = self.generations.join(format!(".staging-{address}-{}", std::process::id()));
        if fs::symlink_metadata(&staging).is_ok() {
            return Err(PublicationEvidence::PermissionDenied);
        }
        fs::create_dir(&staging).map_err(|error| PublicationEvidence::io_evidence(&staging, error))?;
        let result = (|| {
            let instructions = staging.join(&self.instructions);
            if let Some(parent) = instructions.parent() { fs::create_dir_all(parent).map_err(|error| PublicationEvidence::io_evidence(parent, error))?; }
            instructions.write_synced(publication.workspace_image.content.0.as_bytes()).map_err(|error| PublicationEvidence::io_evidence(&instructions, error))?;
            let skills = staging.join("skills");
            fs::create_dir(&skills).map_err(|error| PublicationEvidence::io_evidence(&skills, error))?;
            for skill in &publication.workspace_image.skill_file_vector {
                let relative = skill.relative_path.0.safe_relative()?;
                let target = skills.join(relative);
                if let Some(parent) = target.parent() { fs::create_dir_all(parent).map_err(|error| PublicationEvidence::io_evidence(parent, error))?; }
                target.write_synced(skill.content.0.as_bytes()).map_err(|error| PublicationEvidence::io_evidence(&target, error))?;
            }
            let archived = manifest.signalize().map_err(|_| PublicationEvidence::ManifestMismatch)?;
            staging.join("manifest.signal").write_synced(archived.bytes()).map_err(|error| PublicationEvidence::io_evidence(&staging, error))?;
            staging.sync_directory().map_err(|error| PublicationEvidence::io_evidence(&staging, error))?;
            fs::rename(&staging, generation).map_err(|error| PublicationEvidence::io_evidence(generation, error))?;
            self.generations.sync_directory().map_err(|error| PublicationEvidence::io_evidence(&self.generations, error))
        })();
        if result.is_err() {
            // The staging name is owned and unreachable from current. Best-effort
            // cleanup cannot change the published generation.
            let _ = fs::remove_dir_all(&staging);
        }
        result
    }

    fn replace_current(&self, publication: &Publication, generation: &Path) -> Result<(), PublicationRefusal> {
        let observed = self.inspect_current(publication)?.map(|(_, manifest)| manifest.intended_publication.0);
        if observed != publication.prior_publication.0 {
            return Err(PublicationEvidence::PriorRevisionMismatch(RevisionEvidence {
                    expected_revision: ExpectedRevision(publication.prior_publication.0),
                    observed_revision: ObservedRevision(observed),
                }).publication_refusal(publication, PublicationOperation::ReplacingPointer));
        }
        let relative = generation.strip_prefix(&self.owned)
            .map_err(|_| PublicationEvidence::boundary(&self.owned, generation).publication_refusal(publication, PublicationOperation::ReplacingPointer))?;
        let address = self.publication_component(&publication.identity())
            .map_err(|evidence| evidence.publication_refusal(publication, PublicationOperation::ReplacingPointer))?;
        let temporary = self.owned.join(format!(".current-{address}-{}", std::process::id()));
        symlink(relative, &temporary)
            .map_err(|error| PublicationEvidence::io_evidence(&temporary, error).publication_refusal(publication, PublicationOperation::ReplacingPointer))?;
        fs::rename(&temporary, &self.current)
            .map_err(|error| PublicationEvidence::io_evidence(&self.current, error).publication_refusal(publication, PublicationOperation::ReplacingPointer))?;
        self.owned.sync_directory()
            .map_err(|error| PublicationEvidence::io_evidence(&self.owned, error).publication_refusal(publication, PublicationOperation::ReplacingPointer))
    }
}

/// Publication paths removing a superseded generation.
trait PublicationCleaning {
    /// Removes one owned generation that the current pointer no longer names, idempotently.
    fn cleanup(
        &self,
        target: &PublicationIdentity,
        workspace: &signal_belief_nexus::Workspace,
    ) -> Result<CleanupOutcome, PublicationEvidence>;
}

impl PublicationCleaning for PublicationPaths {
    fn cleanup(
        &self,
        target: &PublicationIdentity,
        workspace: &signal_belief_nexus::Workspace,
    ) -> Result<CleanupOutcome, PublicationEvidence> {
        let Some(resolved) = self.resolve_publication(target, workspace).map_err(|refusal| refusal.publication_evidence)? else {
            return Ok(CleanupOutcome::AlreadyAbsent);
        };
        // Observation alone authorizes nothing. Re-read the owned pointer
        // immediately before the one exact removal and refuse its target.
        let current = self.inspect_untrusted(workspace).map_err(|refusal| refusal.publication_evidence)?.0;
        if current.as_ref() == Some(target) { return Err(PublicationEvidence::OwnedPointerMismatch); }
        fs::remove_dir_all(&resolved.path).map_err(|error| PublicationEvidence::io_evidence(&resolved.path, error))?;
        self.generations.sync_directory().map_err(|error| PublicationEvidence::io_evidence(&self.generations, error))?;
        Ok(CleanupOutcome::Removed)
    }
}

/// Text read as a path inside a workspace.
trait RelativeSafety {
    /// The text as a relative path of plain components, or the evidence it lies outside.
    fn safe_relative(&self) -> Result<PathBuf, PublicationEvidence>;
}

impl RelativeSafety for str {
    fn safe_relative(&self) -> Result<PathBuf, PublicationEvidence> {
        let path = Path::new(self);
        if path.as_os_str().is_empty() || path.is_absolute() || path.components().any(|part| !matches!(part, Component::Normal(_))) {
            return Err(PublicationEvidence::OutsideBoundary(BoundaryEvidence {
                boundary_root: BoundaryRoot(AbsolutePath(".".into())),
                boundary_candidate: BoundaryCandidate(AbsolutePath(self.into())),
            }));
        }
        Ok(path.to_owned())
    }
}

/// Text read as a Git object name.
trait GitObjectNaming {
    /// Whether the text is the hex id of a Git object.
    fn is_git_object_id(&self) -> bool;
}

impl GitObjectNaming for str {
    fn is_git_object_id(&self) -> bool {
        matches!(self.len(), 40 | 64) && self.bytes().all(|byte| byte.is_ascii_hexdigit())
    }
}

/// Text read as the path of a module in a repository.
trait ModulePathReading {
    /// The module the path names, as kind, subject and version, if it names one.
    fn module_name_from_path(&self) -> Option<signal_belief_nexus::ModuleName>;
}

trait ModuleKindReading {
    fn module_kind(&self) -> Option<wire::Kind>;
}

impl ModuleKindReading for str {
    fn module_kind(&self) -> Option<wire::Kind> {
        Some(match self {
            "spirit" => signal_belief_nexus::Kind::Spirit,
            "intent" => signal_belief_nexus::Kind::Intent,
            "vision" => signal_belief_nexus::Kind::Vision,
            "knowledge" => signal_belief_nexus::Kind::Knowledge,
            "role" => signal_belief_nexus::Kind::Role,
            _ => return None,
        })
    }
}

impl ModulePathReading for str {
    fn module_name_from_path(&self) -> Option<signal_belief_nexus::ModuleName> {
        let mut parts = self.split('/');
        let kind = parts.next()?.module_kind()?;
        // kind/subject/version.md: the version is the file's own name, a decimal
        // integer written as it is read back.
        let subject = parts.next()?;
        let version = parts.next()?.strip_suffix(".md")?;
        if subject.is_empty() || parts.next().is_some() { return None; }
        let number = version.parse::<i64>().ok().filter(|number| *number >= 0 && number.to_string() == version)?;
        Some(signal_belief_nexus::ModuleName {
            kind,
            subject: signal_belief_nexus::Subject(subject.into()),
            version: signal_belief_nexus::Version(number),
        })
    }
}

/// A workspace path whose ancestors are checked for links.
trait AncestryChecking {
    /// Checks that no ancestor of the target below this workspace is a symlink.
    fn ensure_no_ancestor_symlink(&self, target: &Path) -> Result<(), PublicationEvidence>;
}

impl AncestryChecking for Path {
    fn ensure_no_ancestor_symlink(&self, target: &Path) -> Result<(), PublicationEvidence> {
        let relative = target.strip_prefix(self).map_err(|_| PublicationEvidence::boundary(self, target))?;
        let mut cursor = self.to_owned();
        for part in relative.components() {
            cursor.push(part);
            match fs::symlink_metadata(&cursor) {
                Ok(metadata) if metadata.file_type().is_symlink() && cursor != target => return Err(PublicationEvidence::boundary(self, &cursor)),
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
                Err(error) => return Err(PublicationEvidence::io_evidence(&cursor, error)),
            }
        }
        Ok(())
    }
}

/// Publication evidence made from what was found.
trait Evidencing: Sized {
    /// The evidence that a candidate path lies outside a root.
    fn boundary(root: &Path, candidate: &Path) -> Self;

    /// The evidence an I/O error at a path amounts to.
    fn io_evidence(path: &Path, error: std::io::Error) -> Self;
}

impl Evidencing for PublicationEvidence {
    fn boundary(root: &Path, candidate: &Path) -> Self {
        PublicationEvidence::OutsideBoundary(BoundaryEvidence {
            boundary_root: BoundaryRoot(AbsolutePath(root.to_string_lossy().into_owned())),
            boundary_candidate: BoundaryCandidate(AbsolutePath(candidate.to_string_lossy().into_owned())),
        })
    }

    fn io_evidence(path: &Path, error: std::io::Error) -> Self {
        match error.kind() {
            std::io::ErrorKind::PermissionDenied => PublicationEvidence::PermissionDenied,
            std::io::ErrorKind::NotFound => PublicationEvidence::DestinationUnavailable(AbsolutePath(path.to_string_lossy().into_owned())),
            _ => PublicationEvidence::PermissionDenied,
        }
    }
}

/// Publication evidence reported as the refusal or failure it makes.
trait Refusing {
    /// The evidence as the refusal of a publication's operation.
    fn publication_refusal(self, publication: &Publication, operation: PublicationOperation) -> PublicationRefusal;

    /// The evidence as the refusal of an inspection of a workspace.
    fn inspection_refusal(self, workspace: &signal_belief_nexus::Workspace, operation: PublicationOperation) -> PublicationRefusal;

    /// The evidence as the failure to clean a workspace.
    fn cleanup_failure(self, workspace: &signal_belief_nexus::Workspace) -> signal_belief_nexus::FileFailure;
}

impl Refusing for PublicationEvidence {
    fn publication_refusal(self, publication: &Publication, operation: PublicationOperation) -> PublicationRefusal {
        PublicationRefusal { workspace: publication.workspace.clone(), publication_operation: operation, publication_evidence: self }
    }

    fn inspection_refusal(self, workspace: &signal_belief_nexus::Workspace, operation: PublicationOperation) -> PublicationRefusal {
        PublicationRefusal { workspace: workspace.clone(), publication_operation: operation, publication_evidence: self }
    }

    fn cleanup_failure(self, workspace: &signal_belief_nexus::Workspace) -> signal_belief_nexus::FileFailure {
        signal_belief_nexus::FileFailure {
            workspace: workspace.clone(),
            file_operation: signal_belief_nexus::FileOperation::Cleaning,
            file_evidence: self.into(),
        }
    }
}

/// A path written so that the write survives a crash.
trait Durable {
    /// Writes a new file with these bytes and syncs it.
    fn write_synced(&self, bytes: &[u8]) -> std::io::Result<()>;

    /// Replaces the file with these bytes through a synced temporary file and a rename.
    fn atomic_file(&self, bytes: &[u8]) -> std::io::Result<()>;

    /// Syncs the directory the path stands in.
    fn sync_parent(&self) -> std::io::Result<()>;

    /// Syncs the directory at the path.
    fn sync_directory(&self) -> std::io::Result<()>;
}

impl Durable for Path {
    fn write_synced(&self, bytes: &[u8]) -> std::io::Result<()> {
        let mut file = OpenOptions::new().write(true).create_new(true).open(self)?;
        file.write_all(bytes)?;
        file.sync_all()
    }

    fn atomic_file(&self, bytes: &[u8]) -> std::io::Result<()> {
        let temporary = self.with_extension(format!("belief-{}.tmp", std::process::id()));
        let mut file = OpenOptions::new().write(true).create_new(true).open(&temporary)?;
        if let Ok(metadata) = fs::metadata(self) {
            file.set_permissions(metadata.permissions())?;
        }
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temporary, self)?;
        self.sync_parent()
    }

    fn sync_parent(&self) -> std::io::Result<()> {
        self.parent().expect("owned self has parent").sync_directory()
    }

    fn sync_directory(&self) -> std::io::Result<()> {
        File::open(self)?.sync_all()
    }
}

/// A publication manifest read from its file.
trait ManifestReading: Sized {
    /// Reads the manifest the file holds.
    fn read_manifest(path: &Path) -> Result<Self, ()>;
}

impl ManifestReading for PublicationManifest {
    fn read_manifest(path: &Path) -> Result<Self, ()> {
        let bytes = fs::read(path).map_err(|_| ())?;
        Signal::<PublicationManifest>::from(bytes).restore().map_err(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use meta_signal_belief_nexus::{
        CurrentLink, GenerationsDirectory, InstructionsFile, InstructionsSetting, Layout,
        OwnedRoot, SettingsFile, SkillsDirectory,
    };

    #[test]
    fn frontmatter_placement_is_exact_typed_and_optional() {
        let name = signal_belief_nexus::ModuleName { kind: signal_belief_nexus::Kind::Vision, subject: signal_belief_nexus::Subject("nexus".into()), version: signal_belief_nexus::Version(0) };
        let path = signal_belief_nexus::RelativePath("vision/nexus/0.md".into());
        assert_eq!(ModuleText::from("body").placement_from_frontmatter(&name, &path).unwrap(), None);
        assert_eq!(ModuleText::from("---\nbody\nplacement: on-demand").placement_from_frontmatter(&name, &path).unwrap(), None);
        assert_eq!(ModuleText::from("---\nplacement: system\n---\nbody").placement_from_frontmatter(&name, &path).unwrap(), Some(signal_belief_nexus::Placement::SystemPrompt));
        assert_eq!(ModuleText::from("---\nplacement: on-demand\n---\nbody").placement_from_frontmatter(&name, &path).unwrap(), Some(signal_belief_nexus::Placement::Skills));
        assert!(matches!(ModuleText::from("---\nplacement: system-prompt\n---").placement_from_frontmatter(&name, &path).unwrap_err().invalid_placement, InvalidPlacement::Unknown(_)));
        assert_eq!(ModuleText::from("---\n---\nplacement: on-demand").placement_from_frontmatter(&name, &path).unwrap(), None);
        assert!(matches!(ModuleText::from("---\nplacement: elsewhere\n---").placement_from_frontmatter(&name, &path).unwrap_err().invalid_placement, InvalidPlacement::Unknown(_)));
        assert!(matches!(ModuleText::from("---\nplacement: [on-demand]\n---").placement_from_frontmatter(&name, &path).unwrap_err().invalid_placement, InvalidPlacement::NonScalar));
        assert!(matches!(ModuleText::from("---\nplacement: on-demand\nplacement: system\n---").placement_from_frontmatter(&name, &path).unwrap_err().invalid_placement, InvalidPlacement::Duplicate));
    }
    use signal::{ByteViewable, Restorable, Signal, Signalizable};
    use signal_belief_nexus::{
        GenerationId, Kind, ModuleName, PublicationRevision, RelativePath, Repository,
        Path as SourcePath, RepositoryState, SourceRevision, Subject, Workspace, WorkspacePath,
    };
    use std::process::Command;

    fn layout() -> Layout {
        Layout {
            owned_root: OwnedRoot(RelativePath(".belief".into())),
            generations_directory: GenerationsDirectory(RelativePath("generations".into())),
            current_link: CurrentLink(RelativePath("current".into())),
            settings_file: SettingsFile(RelativePath(".codex/config.toml".into())),
            instructions_setting: InstructionsSetting("model_instructions_file".into()),
            instructions_file: InstructionsFile(RelativePath("model-instructions.md".into())),
            skills_directory: SkillsDirectory(RelativePath(".agents/skills".into())),
        }
    }

    fn claude_layout() -> Layout {
        Layout {
            owned_root: OwnedRoot(RelativePath(".belief".into())),
            generations_directory: GenerationsDirectory(RelativePath("generations".into())),
            current_link: CurrentLink(RelativePath("current".into())),
            settings_file: SettingsFile(RelativePath("CLAUDE.md".into())),
            instructions_setting: InstructionsSetting("unused-for-claude".into()),
            instructions_file: InstructionsFile(RelativePath("CLAUDE.md".into())),
            skills_directory: SkillsDirectory(RelativePath(".claude/skills".into())),
        }
    }

    fn publication(root: &Path, generation: &str, prior: Option<i64>, intended: i64, instruction: &str, skills: Vec<SkillFile>) -> Publication {
        Publication {
            workspace: Workspace(WorkspacePath(root.to_string_lossy().into_owned())),
            generation_id: GenerationId(generation.into()),
            prior_publication: PriorPublication(prior.map(PublicationRevision)),
            intended_publication: IntendedPublication(PublicationRevision(intended)),
            workspace_image: WorkspaceImage { harness: signal_belief_nexus::Harness::Codex, layout: layout(), content: Content(instruction.into()), skill_file_vector: skills },
            repository_states: RepositoryStates(vec![RepositoryState {
                repository: Repository(SourcePath("/source".into())),
                source_revision: SourceRevision(format!("revision-{intended}")),
            }]),
            found_modules: FoundModules(vec![ModuleName { kind: Kind::Vision, subject: Subject("nexus".into()), version: signal_belief_nexus::Version(0) }]),
            missing_modules: MissingModules(vec![],),
            retention_policy: meta_signal_belief_nexus::RetentionPolicy::KeepAll,
        }
    }

    fn publication_component_for(generation: &str, revision: i64) -> String {
        let hex: String = generation.as_bytes().iter().map(|byte| format!("{byte:02x}")).collect();
        format!("publication-{revision}-{hex}")
    }

    fn write_publication_directory(publication: &Publication, generation: &Path) {
        fs::create_dir_all(generation.join("skills")).unwrap();
        fs::write(generation.join("model-instructions.md"), &publication.workspace_image.content.0).unwrap();
        let manifest = publication.manifest().signalize().unwrap();
        fs::write(generation.join("manifest.signal"), manifest.bytes()).unwrap();
    }

    fn install_legacy(publication: &Publication, current: bool) -> PathBuf {
        let workspace = Path::new(&(publication.workspace.0).0);
        let owned = workspace.join(".belief");
        let generation = owned.join("generations").join(&publication.generation_id.0);
        write_publication_directory(publication, &generation);
        if current {
            let current_path = owned.join("current");
            if fs::symlink_metadata(&current_path).is_ok() { fs::remove_file(&current_path).unwrap(); }
            symlink(PathBuf::from("generations").join(&publication.generation_id.0), current_path).unwrap();
        }
        generation
    }

    fn run_git(root: &Path, args: &[&str]) {
        let status = Command::new("git").arg("-C").arg(root).args(args).status().expect("run git fixture");
        assert!(status.success(), "git fixture failed: {args:?}");
    }

    fn filesystem_tree(root: &Path) -> Vec<(PathBuf, String, Vec<u8>)> {
        fn visit(root: &Path, directory: &Path, found: &mut Vec<(PathBuf, String, Vec<u8>)>) {
            let mut entries: Vec<_> = fs::read_dir(directory).unwrap().map(Result::unwrap).collect();
            entries.sort_by_key(|entry| entry.path());
            for entry in entries {
                let path = entry.path();
                let relative = path.strip_prefix(root).unwrap().to_owned();
                let metadata = fs::symlink_metadata(&path).unwrap();
                if metadata.file_type().is_symlink() {
                    found.push((relative, "symlink".into(), fs::read_link(path).unwrap().to_string_lossy().as_bytes().to_vec()));
                } else if metadata.is_dir() {
                    found.push((relative, "directory".into(), Vec::new()));
                    visit(root, &path, found);
                } else {
                    found.push((relative, "file".into(), fs::read(path).unwrap()));
                }
            }
        }

        let mut found = Vec::new();
        visit(root, root, &mut found);
        found
    }

    #[test]
    fn publication_carries_prior_and_intended_revision_with_owned_layout() {
        let publication = Publication {
            workspace: Workspace(WorkspacePath("/tmp/work".into())),
            generation_id: GenerationId("sha256:generation".into()),
            prior_publication: PriorPublication(Some(PublicationRevision(3))),
            intended_publication: IntendedPublication(PublicationRevision(4)),
            workspace_image: WorkspaceImage { harness: signal_belief_nexus::Harness::Codex, layout: layout(), content: Content("instructions".into()), skill_file_vector: vec![] },
            repository_states: RepositoryStates(vec![]),
            found_modules: FoundModules(vec![]),
            missing_modules: MissingModules(vec![ModuleName { kind: Kind::Vision, subject: Subject("missing".into()), version: signal_belief_nexus::Version(0) }]),
            retention_policy: meta_signal_belief_nexus::RetentionPolicy::KeepAll,
        };
        let query = Emission::Publish(publication);
        let archived = query.signalize().expect("archive emission");
        assert_eq!(Signal::<Emission>::from(archived.bytes().to_vec()).restore().unwrap(), query);
    }

    #[test]
    fn inspection_returns_pointer_and_manifest_as_separate_recovery_evidence() {
        let response = Outcome::Inspecting(Inspecting::PublicationInspection(PublicationInspection {
            workspace: Workspace(WorkspacePath("/tmp/work".into())),
            publication_identity_option: Some(PublicationIdentity { generation_id: GenerationId("sha256:generation".into()), publication_revision: PublicationRevision(4) }),
            publication_manifest_option: Some(PublicationManifest {
                generation_id: GenerationId("sha256:generation".into()),
                intended_publication: IntendedPublication(PublicationRevision(4)),
                repository_states: RepositoryStates(vec![]),
                found_modules: FoundModules(vec![]),
                missing_modules: MissingModules(vec![]),
            }),
        }));
        let archived = response.signalize().expect("archive inspection");
        assert_eq!(Signal::<Outcome>::from(archived.bytes().to_vec()).restore().unwrap(), response);
    }

    #[test]
    fn publish_and_inspect_preserve_pointer_and_manifest_failure_stages() {
        fn request(publication: &Publication) -> InspectionRequest {
            InspectionRequest {
                workspace: publication.workspace.clone(),
                publication_identity: publication.identity(),
                layout: publication.workspace_image.layout.clone(),
            }
        }

        fn assert_operation(response: Outcome, expected: PublicationOperation) {
            assert!(matches!(
                response,
                Outcome::Publishing(Publishing::PublicationRefusal(PublicationRefusal {
                    publication_operation,
                    ..
                })) | Outcome::Inspecting(Inspecting::PublicationRefusal(PublicationRefusal {
                    publication_operation,
                    ..
                })) if publication_operation == expected
            ));
        }

        let emission = FileEmission::try_from(PathBuf::from("git")).unwrap();
        for publish in [false, true] {
            for pointer in ["file", "escape"] {
                let workspace = tempfile::tempdir().unwrap();
                fs::create_dir_all(workspace.path().join(".belief/generations")).unwrap();
                let current = workspace.path().join(".belief/current");
                if pointer == "file" {
                    fs::write(current, "not a pointer").unwrap();
                } else {
                    symlink("../outside", current).unwrap();
                }
                let publication = publication(workspace.path(), "requested", None, 1, "instructions", vec![]);
                let response = if publish {
                    emission.execute(Emission::Publish(publication))
                } else {
                    emission.execute(Emission::InspectPublication(request(&publication)))
                };
                assert_operation(response, PublicationOperation::InspectingPointer);
            }

            for manifest in ["missing", "corrupt"] {
                let workspace = tempfile::tempdir().unwrap();
                let generation = workspace.path().join(".belief/generations/broken");
                fs::create_dir_all(&generation).unwrap();
                if manifest == "corrupt" {
                    fs::write(generation.join("manifest.signal"), "not a manifest").unwrap();
                }
                symlink("generations/broken", workspace.path().join(".belief/current")).unwrap();
                let publication = publication(workspace.path(), "requested", None, 1, "instructions", vec![]);
                let response = if publish {
                    emission.execute(Emission::Publish(publication))
                } else {
                    emission.execute(Emission::InspectPublication(request(&publication)))
                };
                assert_operation(response, PublicationOperation::InspectingManifest);
            }
        }

        let workspace = tempfile::tempdir().unwrap();
        let publication = publication(workspace.path(), "valid", None, 1, "instructions", vec![]);
        assert!(matches!(emission.execute(Emission::Publish(publication.clone())), Outcome::Publishing(Publishing::PublicationState(_))));
        assert!(matches!(
            emission.execute(Emission::InspectPublication(request(&publication))),
            Outcome::Inspecting(Inspecting::PublicationInspection(PublicationInspection {
                publication_identity_option: Some(_),
                publication_manifest_option: Some(_),
                ..
            }))
        ));
    }

    #[test]
    fn publication_validates_existing_state_before_directory_effects() {
        let emission = FileEmission::try_from(PathBuf::from("git")).unwrap();

        for pointer in ["file", "escape"] {
            let workspace = tempfile::tempdir().unwrap();
            fs::create_dir(workspace.path().join(".belief")).unwrap();
            let current = workspace.path().join(".belief/current");
            if pointer == "file" {
                fs::write(current, "not a pointer").unwrap();
            } else {
                symlink("../outside", current).unwrap();
            }
            let before = filesystem_tree(workspace.path());

            assert!(matches!(emission.execute(Emission::Publish(publication(
                workspace.path(), "requested", None, 1, "instructions", vec![]
            ))), Outcome::Publishing(Publishing::PublicationRefusal(_))));
            assert_eq!(filesystem_tree(workspace.path()), before);
        }

        for manifest in ["missing", "corrupt"] {
            let workspace = tempfile::tempdir().unwrap();
            let generation = workspace.path().join(".belief/generations/broken");
            fs::create_dir_all(&generation).unwrap();
            if manifest == "corrupt" {
                fs::write(generation.join("manifest.signal"), "not a manifest").unwrap();
            }
            symlink("generations/broken", workspace.path().join(".belief/current")).unwrap();
            let before = filesystem_tree(workspace.path());

            assert!(matches!(emission.execute(Emission::Publish(publication(
                workspace.path(), "requested", None, 1, "instructions", vec![]
            ))), Outcome::Publishing(Publishing::PublicationRefusal(_))));
            assert_eq!(filesystem_tree(workspace.path()), before);
        }

        let workspace = tempfile::tempdir().unwrap();
        let prior = publication(workspace.path(), "prior", None, 1, "prior", vec![]);
        install_legacy(&prior, true);
        let before = filesystem_tree(workspace.path());
        assert!(matches!(emission.execute(Emission::Publish(publication(
            workspace.path(), "requested", None, 2, "instructions", vec![]
        ))), Outcome::Publishing(Publishing::PublicationRefusal(PublicationRefusal {
            publication_evidence: PublicationEvidence::PriorRevisionMismatch(_),
            ..
        }))));
        assert_eq!(filesystem_tree(workspace.path()), before);

        let workspace = tempfile::tempdir().unwrap();
        assert!(matches!(emission.execute(Emission::Publish(publication(
            workspace.path(), "valid", None, 1, "instructions", vec![]
        ))), Outcome::Publishing(Publishing::PublicationState(_))));
        assert!(workspace.path().join(".belief/generations").is_dir());
        assert!(workspace.path().join(".codex").is_dir());
        assert!(workspace.path().join(".agents").is_dir());
    }

    #[test]
    fn requested_publication_candidate_failures_keep_the_inspection_stage_without_effects() {
        let emission = FileEmission::try_from(PathBuf::from("git")).unwrap();

        for manifest in ["missing", "corrupt"] {
            let workspace = tempfile::tempdir().unwrap();
            let candidate = workspace.path().join(".belief/generations")
                .join(publication_component_for("requested", 1));
            fs::create_dir_all(&candidate).unwrap();
            if manifest == "corrupt" {
                fs::write(candidate.join("manifest.signal"), "not a manifest").unwrap();
            }
            let before = filesystem_tree(workspace.path());
            let requested = publication(workspace.path(), "requested", None, 1, "instructions", vec![]);

            assert!(matches!(
                emission.execute(Emission::Publish(requested.clone())),
                Outcome::Publishing(Publishing::PublicationRefusal(PublicationRefusal {
                    workspace: refused_workspace,
                    publication_operation: PublicationOperation::InspectingManifest,
                    publication_evidence: PublicationEvidence::ManifestMismatch,
                })) if refused_workspace == requested.workspace
            ));
            assert_eq!(filesystem_tree(workspace.path()), before);
        }

        let workspace = tempfile::tempdir().unwrap();
        let requested = publication(workspace.path(), "requested", None, 1, "instructions", vec![]);
        let candidate = workspace.path().join(".belief/generations")
            .join(publication_component_for("requested", 1));
        write_publication_directory(&requested, &candidate);
        assert!(matches!(emission.execute(Emission::Publish(requested)), Outcome::Publishing(Publishing::PublicationState(_))));
        assert_eq!(fs::read_link(workspace.path().join(".belief/current")).unwrap(),
            PathBuf::from("generations").join(publication_component_for("requested", 1)));

        let workspace = tempfile::tempdir().unwrap();
        let invalid = publication(workspace.path(), "../invalid", None, 1, "instructions", vec![]);
        assert!(matches!(
            emission.execute(Emission::Publish(invalid)),
            Outcome::Publishing(Publishing::PublicationRefusal(PublicationRefusal {
                publication_operation: PublicationOperation::StagingGeneration,
                ..
            }))
        ));
    }

    #[test]
    fn snapshot_reads_one_committed_main_tree_and_ignores_worktree_changes() {
        let repository = tempfile::tempdir().unwrap();
        run_git(repository.path(), &["init", "-b", "main"]);
        run_git(repository.path(), &["config", "user.email", "belief@example.test"]);
        run_git(repository.path(), &["config", "user.name", "Belief Test"]);
        fs::create_dir_all(repository.path().join("vision/nexus")).unwrap();
        fs::create_dir_all(repository.path().join("vision/old")).unwrap();
        fs::create_dir(repository.path().join("nested")).unwrap();
        fs::write(repository.path().join("vision/nexus/0.md"), "committed\n").unwrap();
        fs::write(repository.path().join("vision/old.md"), "a two-part path is no module\n").unwrap();
        fs::write(repository.path().join("vision/old/01.md"), "a version not written as it is read\n").unwrap();
        fs::write(repository.path().join("nested/ignored.md"), "ignored\n").unwrap();
        run_git(repository.path(), &["add", "."]);
        run_git(repository.path(), &["commit", "-m", "fixture"]);
        fs::write(repository.path().join("vision/nexus/0.md"), "working tree\n").unwrap();

        let emission = FileEmission::try_from(PathBuf::from("git")).unwrap();
        let response = emission.execute(Emission::Snapshot(wire::ModuleSource::Repository(wire::Repository(SourcePath(repository.path().to_string_lossy().into_owned())))));
        let Outcome::Snapshotting(Snapshotting::SourceSnapshot(snapshot)) = response else { panic!("snapshot refused: {response:?}") };
        let directory = wire::ModuleSource::Directory(SourcePath(repository.path().to_string_lossy().into_owned()));
        let current = emission.snapshot_result(&directory).unwrap();
        assert_eq!(current.source_state.module_source(), directory);
        assert!(current.source_state.repository_state().is_none());
        assert_eq!(current.module_file_vector.len(), 1);
        assert_eq!(current.module_file_vector[0].content.0, "working tree\n");
        assert!(snapshot.source_state.repository_state().unwrap().source_revision.0.is_git_object_id());
        assert_eq!(snapshot.module_file_vector.len(), 1);
        assert_eq!(snapshot.module_file_vector[0].content.0, "committed\n");
        assert_eq!(snapshot.module_file_vector[0].relative_path.0, "vision/nexus/0.md");
        assert_eq!(snapshot.module_file_vector[0].module_name.version, signal_belief_nexus::Version(0));
    }

    #[test]
    fn directory_reads_modules_without_git_and_reports_file_errors() {
        let root = tempfile::tempdir().unwrap();
        let files = FileEmission::try_from(root.path().join("absent-git")).unwrap();
        let source = wire::ModuleSource::Directory(SourcePath(root.path().to_string_lossy().into_owned()));
        fs::create_dir_all(root.path().join("intent/example")).unwrap();
        fs::write(root.path().join("intent/example/1.md"), "---\nplacement: system\n---\nbody").unwrap();
        fs::write(root.path().join("intent/example/0.md"), "older").unwrap();
        symlink(root.path(), root.path().join("intent/cycle")).unwrap();
        let snapshot = files.snapshot_result(&source).unwrap();
        let modules = snapshot.module_file_vector;
        assert_eq!(modules.len(), 2);
        assert_eq!(modules[0].module_name.version, wire::Version(0));
        assert_eq!(modules[1].placement_option, Some(wire::Placement::SystemPrompt));
        let broken = root.path().join("intent/example/2.md");
        fs::write(&broken, [0xff]).unwrap();
        assert!(matches!(source.emit(&files), Snapshotting::SourceRefusal(SourceRefusal {
            module_source, source_evidence: SourceEvidence::Unreadable(Unreadable_Data { path, string }), ..
        }) if module_source == source && path.0 == broken.to_string_lossy() && !string.is_empty()));
    }

    #[test]
    fn unavailable_main_and_git_launch_failure_keep_distinct_typed_evidence() {
        let committed = tempfile::tempdir().unwrap();
        run_git(committed.path(), &["init", "-b", "other"]);
        run_git(committed.path(), &["config", "user.email", "belief@example.test"]);
        run_git(committed.path(), &["config", "user.name", "Belief Test"]);
        fs::write(committed.path().join("README.md"), "other branch\n").unwrap();
        run_git(committed.path(), &["add", "."]);
        run_git(committed.path(), &["commit", "-m", "fixture"]);

        let unborn = tempfile::tempdir().unwrap();
        run_git(unborn.path(), &["init", "-b", "main"]);
        let emission = FileEmission::try_from(PathBuf::from("git")).unwrap();
        for root in [committed.path(), unborn.path()] {
            let repository = wire::ModuleSource::Repository(wire::Repository(SourcePath(root.to_string_lossy().into_owned())));
            assert!(matches!(
                emission.execute(Emission::Snapshot(repository.clone())),
                Outcome::Snapshotting(Snapshotting::SourceRefusal(SourceRefusal {
                    module_source: refused,
                    source_operation: SourceOperation::ReadingMain,
                    source_evidence: SourceEvidence::MainUnavailable,
                })) if refused == repository
            ));
        }

        let repository = wire::ModuleSource::Repository(wire::Repository(SourcePath(committed.path().to_string_lossy().into_owned())));
        let missing_git = committed.path().join("missing-git-executable");
        let emission = FileEmission::try_from(missing_git.clone()).unwrap();
        assert!(matches!(
            emission.execute(Emission::Snapshot(repository.clone())),
            Outcome::Snapshotting(Snapshotting::SourceRefusal(SourceRefusal {
                module_source: refused,
                source_operation: SourceOperation::ReadingMain,
                source_evidence: SourceEvidence::Translator(signal_belief_nexus::Diagnostic {
                    executable_path,
                    exit_status_option: None,
                    ..
                }),
            })) if refused == repository && executable_path.0 == missing_git.to_string_lossy()
        ));
    }

    #[test]
    fn publication_preserves_settings_and_swaps_one_owned_pointer_atomically() {
        let workspace = tempfile::tempdir().unwrap();
        fs::create_dir(workspace.path().join(".codex")).unwrap();
        fs::write(workspace.path().join(".codex/config.toml"), "model = \"gpt-test\"\n[sandbox]\nmode = \"strict\"\n").unwrap();
        fs::write(workspace.path().join("unrelated.txt"), "keep").unwrap();
        let emission = FileEmission::try_from(PathBuf::from("git")).unwrap();
        let first = publication(
            workspace.path(),
            "generation-one",
            None,
            1,
            "first instructions",
            vec![SkillFile { relative_path: RelativePath("nexus/SKILL.md".into()), content: Content("first skill".into()) }],
        );
        assert!(matches!(emission.execute(Emission::Publish(first)), Outcome::Publishing(Publishing::PublicationState(_))));
        let first_component = publication_component_for("generation-one", 1);
        assert_eq!(fs::read_link(workspace.path().join(".belief/current")).unwrap(), PathBuf::from("generations").join(&first_component));
        assert_eq!(fs::read_link(workspace.path().join(".agents/skills")).unwrap(), PathBuf::from("../.belief/current/skills"));
        assert_eq!(fs::read_to_string(workspace.path().join("unrelated.txt")).unwrap(), "keep");
        let settings = fs::read_to_string(workspace.path().join(".codex/config.toml")).unwrap();
        assert!(settings.contains("model = \"gpt-test\""));
        assert!(settings.contains("mode = \"strict\""));
        assert!(settings.contains(&format!("model_instructions_file = \"{}/.belief/current/model-instructions.md\"", workspace.path().display())));

        let invalid = publication(
            workspace.path(), "generation-invalid", Some(1), 2, "invalid",
            vec![SkillFile { relative_path: RelativePath("../escape".into()), content: Content("escape".into()) }],
        );
        assert!(matches!(emission.execute(Emission::Publish(invalid)), Outcome::Publishing(Publishing::PublicationRefusal(_))));
        assert_eq!(fs::read_link(workspace.path().join(".belief/current")).unwrap(), PathBuf::from("generations").join(&first_component));
        assert!(!workspace.path().join(".belief/generations").join(publication_component_for("generation-invalid", 2)).exists());

        let second = publication(workspace.path(), "generation-two", Some(1), 2, "second instructions", vec![]);
        assert!(matches!(emission.execute(Emission::Publish(second)), Outcome::Publishing(Publishing::PublicationState(_))));
        let second_component = publication_component_for("generation-two", 2);
        assert_eq!(fs::read_link(workspace.path().join(".belief/current")).unwrap(), PathBuf::from("generations").join(&second_component));
        assert_eq!(fs::read_to_string(workspace.path().join(".belief/generations").join(first_component).join("model-instructions.md")).unwrap(), "first instructions");

        let inspected = emission.execute(Emission::InspectPublication(InspectionRequest {
            workspace: Workspace(WorkspacePath(workspace.path().to_string_lossy().into_owned())),
            publication_identity: PublicationIdentity { generation_id: GenerationId("generation-two".into()), publication_revision: PublicationRevision(2) },
            layout: layout(),
        }));
        let Outcome::Inspecting(Inspecting::PublicationInspection(observed)) = inspected else { panic!("inspection refused: {inspected:?}") };
        assert_eq!(observed.publication_identity_option.as_ref().unwrap().generation_id, GenerationId("generation-two".into()));
        let manifest = observed.publication_manifest_option.unwrap();
        assert_eq!(manifest.generation_id, GenerationId("generation-two".into()));
        assert_eq!(manifest.intended_publication, IntendedPublication(PublicationRevision(2)));
        assert_eq!(manifest.repository_states.0.len(), 1);
        assert_eq!(manifest.found_modules.0.len(), 1);
    }

    #[test]
    fn claude_publication_installs_only_owned_capability_links() {
        let workspace = tempfile::tempdir().unwrap();
        fs::write(workspace.path().join("unrelated.txt"), "keep").unwrap();
        let emission = FileEmission::try_from(PathBuf::from("git")).unwrap();
        let mut first = publication(
            workspace.path(), "claude-one", None, 1, "claude instructions",
            vec![SkillFile { relative_path: RelativePath("witness/SKILL.md".into()), content: Content("claude skill".into()) }],
        );
        first.workspace_image.harness = signal_belief_nexus::Harness::Claude;
        first.workspace_image.layout = claude_layout();
        assert!(matches!(emission.execute(Emission::Publish(first)), Outcome::Publishing(Publishing::PublicationState(_))));
        assert_eq!(fs::read_link(workspace.path().join("CLAUDE.md")).unwrap(), workspace.path().join(".belief/current/CLAUDE.md"));
        assert_eq!(fs::read_link(workspace.path().join(".claude/skills")).unwrap(), workspace.path().join(".belief/current/skills"));
        assert_eq!(fs::read_to_string(workspace.path().join("CLAUDE.md")).unwrap(), "claude instructions");
        assert_eq!(fs::read_to_string(workspace.path().join(".claude/skills/witness/SKILL.md")).unwrap(), "claude skill");
        assert_eq!(fs::read_to_string(workspace.path().join("unrelated.txt")).unwrap(), "keep");

        let foreign = tempfile::tempdir().unwrap();
        fs::write(foreign.path().join("CLAUDE.md"), "foreign").unwrap();
        let mut refused = publication(foreign.path(), "claude-one", None, 1, "ours", vec![]);
        refused.workspace_image.harness = signal_belief_nexus::Harness::Claude;
        refused.workspace_image.layout = claude_layout();
        assert!(matches!(emission.execute(Emission::Publish(refused)), Outcome::Publishing(Publishing::PublicationRefusal(_))));
        assert_eq!(fs::read_to_string(foreign.path().join("CLAUDE.md")).unwrap(), "foreign");
        assert!(!foreign.path().join(".belief/current").exists());

        let foreign_skills = tempfile::tempdir().unwrap();
        fs::create_dir_all(foreign_skills.path().join(".claude/skills")).unwrap();
        fs::write(foreign_skills.path().join(".claude/skills/keep"), "foreign").unwrap();
        let mut refused = publication(foreign_skills.path(), "claude-one", None, 1, "ours", vec![]);
        refused.workspace_image.harness = signal_belief_nexus::Harness::Claude;
        refused.workspace_image.layout = claude_layout();
        assert!(matches!(emission.execute(Emission::Publish(refused)), Outcome::Publishing(Publishing::PublicationRefusal(_))));
        assert_eq!(fs::read_to_string(foreign_skills.path().join(".claude/skills/keep")).unwrap(), "foreign");
    }

    #[test]
    fn publication_preserves_foreign_current_and_settings_ownership() {
        let emission = FileEmission::try_from(PathBuf::from("git")).unwrap();

        let regular = tempfile::tempdir().unwrap();
        fs::create_dir_all(regular.path().join(".belief")).unwrap();
        fs::write(regular.path().join(".belief/current"), "foreign").unwrap();
        let response = emission.execute(Emission::Publish(publication(regular.path(), "one", None, 1, "instructions", vec![])));
        assert!(matches!(response, Outcome::Publishing(Publishing::PublicationRefusal(_))));
        assert_eq!(fs::read_to_string(regular.path().join(".belief/current")).unwrap(), "foreign");

        let linked = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::create_dir_all(linked.path().join(".belief")).unwrap();
        symlink(outside.path(), linked.path().join(".belief/current")).unwrap();
        let response = emission.execute(Emission::Publish(publication(linked.path(), "one", None, 1, "instructions", vec![])));
        assert!(matches!(response, Outcome::Publishing(Publishing::PublicationRefusal(_))));
        assert_eq!(fs::read_link(linked.path().join(".belief/current")).unwrap(), outside.path());

        for existing in [
            "model_instructions_file = \".belief/current/model-instructions.md\"\n",
            "model_instructions_file = \"foreign.md\"\n",
            "model_instructions_file = [\n",
        ] {
            let workspace = tempfile::tempdir().unwrap();
            fs::create_dir_all(workspace.path().join(".codex")).unwrap();
            fs::write(workspace.path().join(".codex/config.toml"), existing).unwrap();
            let response = emission.execute(Emission::Publish(publication(workspace.path(), "one", None, 1, "instructions", vec![])));
            assert!(matches!(response, Outcome::Publishing(Publishing::PublicationRefusal(_))));
            assert_eq!(fs::read_to_string(workspace.path().join(".codex/config.toml")).unwrap(), existing);
            assert!(!workspace.path().join(".belief/current").exists());
        }
    }

    #[test]
    fn settings_merge_preserves_unrelated_nested_toml_exactly() {
        let workspace = tempfile::tempdir().unwrap();
        fs::create_dir_all(workspace.path().join(".codex")).unwrap();
        let unrelated = "model = \"gpt-test\" # keep comment\n[nested]\narray = [1, 2, 3]\ninline = { answer = 42 }\n";
        fs::write(workspace.path().join(".codex/config.toml"), unrelated).unwrap();
        let emission = FileEmission::try_from(PathBuf::from("git")).unwrap();
        assert!(matches!(emission.execute(Emission::Publish(publication(workspace.path(), "one", None, 1, "instructions", vec![]))), Outcome::Publishing(Publishing::PublicationState(_))));
        let rendered = fs::read_to_string(workspace.path().join(".codex/config.toml")).unwrap();
        assert!(rendered.contains("model = \"gpt-test\" # keep comment\n"));
        assert!(rendered.contains("[nested]\narray = [1, 2, 3]\ninline = { answer = 42 }\n"));
        let before = unrelated.parse::<toml_edit::DocumentMut>().unwrap();
        let after = rendered.parse::<toml_edit::DocumentMut>().unwrap();
        assert_eq!(before["model"].as_str(), after["model"].as_str());
        assert_eq!(before["nested"].to_string(), after["nested"].to_string());
    }

    #[test]
    fn publication_refuses_unowned_skill_destination_and_owned_root_symlink() {
        let emission = FileEmission::try_from(PathBuf::from("git")).unwrap();
        let occupied = tempfile::tempdir().unwrap();
        fs::create_dir_all(occupied.path().join(".agents/skills")).unwrap();
        fs::write(occupied.path().join(".agents/skills/unrelated"), "keep").unwrap();
        let response = emission.execute(Emission::Publish(publication(occupied.path(), "generation", None, 1, "instructions", vec![])));
        assert!(matches!(response, Outcome::Publishing(Publishing::PublicationRefusal(_))));
        assert_eq!(fs::read_to_string(occupied.path().join(".agents/skills/unrelated")).unwrap(), "keep");
        assert!(!occupied.path().join(".belief/current").exists());

        let linked = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        symlink(outside.path(), linked.path().join(".belief")).unwrap();
        let response = emission.execute(Emission::Publish(publication(linked.path(), "generation", None, 1, "instructions", vec![])));
        assert!(matches!(response, Outcome::Publishing(Publishing::PublicationRefusal(_))));
        assert!(!outside.path().join("current").exists());
    }

    #[test]
    fn cleanup_removes_only_the_exact_noncurrent_owned_generation_idempotently() {
        let emission = FileEmission::try_from(PathBuf::from("git")).unwrap();
        let workspace = tempfile::tempdir().unwrap();
        let first = publication(workspace.path(), "first", None, 1, "first", vec![]);
        assert!(matches!(emission.execute(Emission::Publish(first)), Outcome::Publishing(Publishing::PublicationState(_))));
        let second = publication(workspace.path(), "second", Some(1), 2, "second", vec![]);
        assert!(matches!(emission.execute(Emission::Publish(second)), Outcome::Publishing(Publishing::PublicationState(_))));

        let request = CleanupRequest {
            workspace: Workspace(WorkspacePath(workspace.path().to_string_lossy().into_owned())),
            publication_identity: PublicationIdentity { generation_id: GenerationId("first".into()), publication_revision: PublicationRevision(1) }, layout: layout(),
        };
        assert!(matches!(emission.execute(Emission::Clean(request.clone())), Outcome::Cleaning(Cleaning::CleanupState(CleanupState {
            cleanup_outcome: CleanupOutcome::Removed, ..
        }))));
        assert!(matches!(emission.execute(Emission::Clean(request)), Outcome::Cleaning(Cleaning::CleanupState(CleanupState {
            cleanup_outcome: CleanupOutcome::AlreadyAbsent, ..
        }))));
        let current = CleanupRequest {
            workspace: Workspace(WorkspacePath(workspace.path().to_string_lossy().into_owned())),
            publication_identity: PublicationIdentity { generation_id: GenerationId("second".into()), publication_revision: PublicationRevision(2) }, layout: layout(),
        };
        assert!(matches!(emission.execute(Emission::Clean(current)), Outcome::Cleaning(Cleaning::FileFailure(signal_belief_nexus::FileFailure {
            file_operation: signal_belief_nexus::FileOperation::Cleaning, ..
        }))));
        assert!(workspace.path().join(".belief/generations").join(publication_component_for("second", 2)).is_dir());
    }

    #[test]
    fn same_generation_publications_coexist_and_cleanup_targets_the_exact_pair() {
        let emission = FileEmission::try_from(PathBuf::from("git")).unwrap();
        let workspace = tempfile::tempdir().unwrap();
        let first = publication(workspace.path(), "g", None, 1, "same", vec![]);
        let legacy = install_legacy(&first, true);
        let second = publication(workspace.path(), "g", Some(1), 2, "same", vec![]);
        let response = emission.execute(Emission::Publish(second));
        assert!(matches!(response, Outcome::Publishing(Publishing::PublicationState(PublicationState {
            publication_identity: PublicationIdentity { generation_id: GenerationId(ref value), publication_revision: PublicationRevision(2) }, ..
        })) if value == "g"));
        let current = fs::read_link(workspace.path().join(".belief/current")).unwrap();
        assert_eq!(current, PathBuf::from("generations").join(publication_component_for("g", 2)));
        assert!(legacy.is_dir());

        let cleaned = emission.execute(Emission::Clean(CleanupRequest {
            workspace: Workspace(WorkspacePath(workspace.path().to_string_lossy().into_owned())),
            publication_identity: PublicationIdentity { generation_id: GenerationId("g".into()), publication_revision: PublicationRevision(1) },
            layout: layout(),
        }));
        assert!(matches!(cleaned, Outcome::Cleaning(Cleaning::CleanupState(CleanupState { cleanup_outcome: CleanupOutcome::Removed, .. }))));
        assert!(!legacy.exists());
        assert!(workspace.path().join(".belief/generations").join(publication_component_for("g", 2)).is_dir());
    }

    #[test]
    fn exact_legacy_pending_publication_is_reused_without_rewrite() {
        let emission = FileEmission::try_from(PathBuf::from("git")).unwrap();
        let workspace = tempfile::tempdir().unwrap();
        let first = publication(workspace.path(), "old", None, 1, "old", vec![]);
        install_legacy(&first, true);
        let pending = publication(workspace.path(), "same", Some(1), 2, "same", vec![]);
        let legacy = install_legacy(&pending, false);
        let before = fs::metadata(&legacy).unwrap().modified().unwrap();
        assert!(matches!(emission.execute(Emission::Publish(pending)), Outcome::Publishing(Publishing::PublicationState(_))));
        assert_eq!(fs::read_link(workspace.path().join(".belief/current")).unwrap(), PathBuf::from("generations/same"));
        assert_eq!(fs::metadata(&legacy).unwrap().modified().unwrap(), before);
        assert!(!workspace.path().join(".belief/generations").join(publication_component_for("same", 2)).exists());
    }

    #[test]
    fn matching_legacy_and_publication_addresses_refuse_without_changing_current() {
        let emission = FileEmission::try_from(PathBuf::from("git")).unwrap();
        let workspace = tempfile::tempdir().unwrap();
        let prior = publication(workspace.path(), "old", None, 1, "old", vec![]);
        install_legacy(&prior, true);
        let requested = publication(workspace.path(), "g", Some(1), 2, "same", vec![]);
        install_legacy(&requested, false);
        let canonical = workspace.path().join(".belief/generations").join(publication_component_for("g", 2));
        write_publication_directory(&requested, &canonical);
        let before = fs::read_link(workspace.path().join(".belief/current")).unwrap();
        assert!(matches!(emission.execute(Emission::Publish(requested)), Outcome::Publishing(Publishing::PublicationRefusal(_))));
        assert_eq!(fs::read_link(workspace.path().join(".belief/current")).unwrap(), before);
    }

    #[test]
    fn canonical_path_owned_by_another_legacy_identity_refuses_without_effect() {
        let emission = FileEmission::try_from(PathBuf::from("git")).unwrap();
        let workspace = tempfile::tempdir().unwrap();
        let prior = publication(workspace.path(), "old", None, 1, "old", vec![]);
        install_legacy(&prior, true);
        let occupied_name = publication_component_for("g", 2);
        let occupied = publication(workspace.path(), &occupied_name, Some(1), 1, "occupied", vec![]);
        install_legacy(&occupied, false);
        let before = fs::read_link(workspace.path().join(".belief/current")).unwrap();
        let requested = publication(workspace.path(), "g", Some(1), 2, "same", vec![]);
        assert!(matches!(emission.execute(Emission::Publish(requested)), Outcome::Publishing(Publishing::PublicationRefusal(_))));
        assert_eq!(fs::read_link(workspace.path().join(".belief/current")).unwrap(), before);
    }

    #[test]
    fn invalid_requested_canonical_manifest_refuses_before_capability_effects() {
        let emission = FileEmission::try_from(PathBuf::from("git")).unwrap();
        let workspace = tempfile::tempdir().unwrap();
        let requested = publication(workspace.path(), "g", None, 1, "same", vec![]);
        let canonical = workspace.path().join(".belief/generations").join(publication_component_for("g", 1));
        fs::create_dir_all(&canonical).unwrap();
        fs::write(canonical.join("manifest.signal"), b"invalid").unwrap();
        assert!(matches!(emission.execute(Emission::Publish(requested)), Outcome::Publishing(Publishing::PublicationRefusal(_))));
        assert!(!workspace.path().join(".belief/current").exists());
        assert!(!workspace.path().join(".agents/skills").exists());
        assert!(!workspace.path().join(".codex/config.toml").exists());
    }

    #[test]
    fn duplicate_skill_destination_refuses_before_capability_effects() {
        let emission = FileEmission::try_from(PathBuf::from("git")).unwrap();
        let duplicate_skills = vec![
            SkillFile { relative_path: RelativePath("witness/SKILL.md".into()), content: Content("first".into()) },
            SkillFile { relative_path: RelativePath("witness/SKILL.md".into()), content: Content("second".into()) },
        ];

        let fresh = tempfile::tempdir().unwrap();
        let refused = publication(fresh.path(), "duplicate", None, 1, "instructions", duplicate_skills.clone());
        assert!(matches!(emission.execute(Emission::Publish(refused)), Outcome::Publishing(Publishing::PublicationRefusal(PublicationRefusal {
            publication_operation: PublicationOperation::StagingGeneration,
            publication_evidence: PublicationEvidence::PermissionDenied,
            ..
        }))));
        assert!(fs::read_dir(fresh.path()).unwrap().next().is_none());

        let existing = tempfile::tempdir().unwrap();
        fs::create_dir_all(existing.path().join(".codex")).unwrap();
        let settings = b"model = \"gpt-test\" # exact\n";
        fs::write(existing.path().join(".codex/config.toml"), settings).unwrap();
        fs::write(existing.path().join("keep"), b"foreign").unwrap();
        let refused = publication(existing.path(), "duplicate", None, 1, "instructions", duplicate_skills);
        assert!(matches!(emission.execute(Emission::Publish(refused)), Outcome::Publishing(Publishing::PublicationRefusal(_))));
        assert_eq!(fs::read(existing.path().join(".codex/config.toml")).unwrap(), settings);
        assert_eq!(fs::read(existing.path().join("keep")).unwrap(), b"foreign");
        assert!(!existing.path().join(".belief").exists());
        assert!(!existing.path().join(".agents").exists());

        let distinct = tempfile::tempdir().unwrap();
        let valid = publication(distinct.path(), "distinct", None, 1, "instructions", vec![
            SkillFile { relative_path: RelativePath("first/SKILL.md".into()), content: Content("first".into()) },
            SkillFile { relative_path: RelativePath("second/SKILL.md".into()), content: Content("second".into()) },
        ]);
        assert!(matches!(emission.execute(Emission::Publish(valid)), Outcome::Publishing(Publishing::PublicationState(_))));
        assert_eq!(fs::read_to_string(distinct.path().join(".agents/skills/first/SKILL.md")).unwrap(), "first");
        assert_eq!(fs::read_to_string(distinct.path().join(".agents/skills/second/SKILL.md")).unwrap(), "second");
    }

    #[test]
    fn ancestor_skill_destinations_refuse_before_capability_effects_in_either_order() {
        let emission = FileEmission::try_from(PathBuf::from("git")).unwrap();
        for (generation, paths) in [
            ("file-first", ["witness", "witness/SKILL.md"]),
            ("directory-first", ["witness/SKILL.md", "witness"]),
        ] {
            let workspace = tempfile::tempdir().unwrap();
            let refused = publication(workspace.path(), generation, None, 1, "instructions", paths.into_iter().map(|path|
                SkillFile { relative_path: RelativePath(path.into()), content: Content(path.into()) }
            ).collect());
            assert!(matches!(emission.execute(Emission::Publish(refused)), Outcome::Publishing(Publishing::PublicationRefusal(PublicationRefusal {
                publication_operation: PublicationOperation::StagingGeneration,
                publication_evidence: PublicationEvidence::PermissionDenied,
                ..
            }))));
            assert!(fs::read_dir(workspace.path()).unwrap().next().is_none());
        }

        let existing = tempfile::tempdir().unwrap();
        fs::create_dir_all(existing.path().join(".codex")).unwrap();
        let settings = b"model = \"gpt-test\" # exact\n";
        fs::write(existing.path().join(".codex/config.toml"), settings).unwrap();
        fs::write(existing.path().join("keep"), b"foreign").unwrap();
        let refused = publication(existing.path(), "ancestor", None, 1, "instructions", vec![
            SkillFile { relative_path: RelativePath("witness".into()), content: Content("file".into()) },
            SkillFile { relative_path: RelativePath("witness/SKILL.md".into()), content: Content("nested".into()) },
        ]);
        assert!(matches!(emission.execute(Emission::Publish(refused)), Outcome::Publishing(Publishing::PublicationRefusal(_))));
        assert_eq!(fs::read(existing.path().join(".codex/config.toml")).unwrap(), settings);
        assert_eq!(fs::read(existing.path().join("keep")).unwrap(), b"foreign");
        assert!(!existing.path().join(".belief").exists());
        assert!(!existing.path().join(".agents").exists());
    }

    #[test]
    fn canonical_codec_round_trips_utf8_and_is_pair_injective() {
        let workspace = tempfile::tempdir().unwrap();
        let paths = PublicationPaths::new(workspace.path(), &layout()).unwrap();
        let unicode = PublicationIdentity { generation_id: GenerationId("信念".into()), publication_revision: PublicationRevision(2) };
        assert_eq!(paths.publication_component(&unicode).unwrap(), "publication-2-e4bfa1e5bfb5");
        assert!(paths.publication_component(&PublicationIdentity {
            generation_id: GenerationId("g".into()),
            publication_revision: PublicationRevision(0),
        }).is_err());
        let pairs = [
            PublicationIdentity { generation_id: GenerationId("g".into()), publication_revision: PublicationRevision(2) },
            PublicationIdentity { generation_id: GenerationId("g2".into()), publication_revision: PublicationRevision(2) },
            PublicationIdentity { generation_id: GenerationId("g".into()), publication_revision: PublicationRevision(23) },
            PublicationIdentity { generation_id: GenerationId("publication-2-67".into()), publication_revision: PublicationRevision(1) },
        ];
        let names: std::collections::HashSet<_> = pairs.iter().map(|value| paths.publication_component(value).unwrap()).collect();
        assert_eq!(names.len(), pairs.len());
    }

    #[test]
    fn canonical_looking_legacy_name_remains_legacy() {
        let emission = FileEmission::try_from(PathBuf::from("git")).unwrap();
        let workspace = tempfile::tempdir().unwrap();
        let publication = publication(workspace.path(), "publication-2-67", None, 1, "legacy", vec![]);
        let legacy = install_legacy(&publication, false);
        assert!(matches!(emission.execute(Emission::Publish(publication)), Outcome::Publishing(Publishing::PublicationState(_))));
        assert_eq!(fs::read_link(workspace.path().join(".belief/current")).unwrap(), PathBuf::from("generations/publication-2-67"));
        assert!(legacy.is_dir());
    }
}
