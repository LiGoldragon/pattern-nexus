//! Pure domain state for Belief.
//!
//! Source acquisition and filesystem publication are effects.  This crate
//! consumes complete, immutable source snapshots and produces complete,
//! immutable workspace images; it never reads a checkout or edits a workspace.

use emission_belief_nexus as emission;
use emission_belief_nexus::module_text::{ModuleText, Placed};
use emission_belief_nexus::{Manifesting, SourceIdentifying};
use meta_signal_belief_nexus as meta;
use sha2::{Digest, Sha256};
use signal_belief_nexus as wire;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleFile {
    pub name: wire::ModuleName,
    pub relative_path: wire::RelativePath,
    pub placement: Option<wire::Placement>,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceSnapshot {
    pub source_state: emission::SourceState,
    pub modules: Vec<ModuleFile>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SnapshotError {
    InvalidModulePath {
        name: wire::ModuleName,
        path: wire::RelativePath,
    },
    DuplicateModule {
        source: wire::ModuleSource,
        name: wire::ModuleName,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolveError {
    Ambiguous {
        name: wire::ModuleName,
        sources: Vec<wire::ModuleSource>,
    },
    MissingPlacement(wire::Kind),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PublicationPlanError {
    StalePlan,
    InvalidLayout(wire::RelativePath),
    ConflictingDestinations(wire::RelativePath, wire::RelativePath),
    NonTextModule(wire::ModuleName),
    RevisionExhausted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompletionError {
    NoPendingPublication,
    PublicationIdentityMismatch,
    RecoveryEvidenceMismatch,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecoveryOutcome {
    Finalized(wire::FurnishedWorkspace),
    Retry,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicationContext {
    pub owner: wire::Owner,
    pub configuration_revision: meta::ConfigurationRevision,
    pub layout: meta::Layout,
    pub retention_policy: meta::RetentionPolicy,
}

/// The complete intent that Memory must durably store before Publish is emitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingIntent {
    pub owner: wire::Owner,
    pub harness: wire::Harness,
    pub configuration_revision: meta::ConfigurationRevision,
    pub requested: Vec<wire::ModuleName>,
    pub publication: emission::Publication,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillAsset {
    pub name: wire::ModuleName,
    pub bytes: Vec<u8>,
}

/// A complete generation, independent of any filesystem layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceImage {
    pub model_instructions: Vec<u8>,
    pub skills: Vec<SkillAsset>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FurnishPlan {
    pub workspace: wire::Workspace,
    pub harness: wire::Harness,
    pub requested: Vec<wire::ModuleName>,
    pub found: Vec<wire::ModuleName>,
    pub missing: Vec<wire::ModuleName>,
    pub image: WorkspaceImage,
    pub generation_id: wire::GenerationId,
    pub placement_defaults: HashMap<wire::Kind, wire::Placement>,
    /// The observed revisions used to construct this exact image.
    pub source_revisions: Vec<(wire::Repository, wire::SourceRevision)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotChange {
    pub source_state: emission::SourceState,
    pub changed: Vec<wire::ModuleName>,
    pub retry_workspaces: Vec<wire::Workspace>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SuccessfulPublication {
    pub generation_id: wire::GenerationId,
    pub publication_revision: wire::PublicationRevision,
    pub source_revisions: Vec<(wire::Repository, wire::SourceRevision)>,
    pub furnished_paths: wire::FurnishedPaths,
}

#[derive(Clone, Debug)]
struct IndexedModule {
    source: ModuleFile,
}

#[derive(Clone, Debug)]
struct SourceIndex {
    source_state: emission::SourceState,
    modules: HashMap<wire::ModuleName, IndexedModule>,
}

#[derive(Clone, Debug)]
struct WorkspaceRecord {
    harness: wire::Harness,
    requested: Vec<wire::ModuleName>,
    successful: Option<SuccessfulPublication>,
    last_found: Vec<wire::ModuleName>,
    last_missing: Vec<wire::ModuleName>,
    pending: Option<PendingPublication>,
}

#[derive(Clone, Debug)]
struct PendingPublication {
    intent: PendingIntent,
}

/// Belief's in-memory domain state.
#[derive(Default)]
pub struct BeliefCore {
    sources: HashMap<wire::ModuleSource, SourceIndex>,
    workspaces: HashMap<wire::Workspace, WorkspaceRecord>,
}

/// A core that takes in what its sources hold.
pub trait SourceObserving {
    /// Atomically replaces one source's observed index after validating the
    /// entire snapshot.  An invalid snapshot leaves the prior observation intact.
    fn observe(&mut self, snapshot: SourceSnapshot) -> Result<SnapshotChange, SnapshotError>;

    /// The observed revision of every repository, in repository order.
    fn repository_states(&self) -> Vec<wire::RepositoryState>;
}

impl SourceObserving for BeliefCore {
    fn observe(&mut self, snapshot: SourceSnapshot) -> Result<SnapshotChange, SnapshotError> {
        let source = snapshot.source_state.module_source();
        let replacement = SourceIndex::try_from(&snapshot)?;
        let previous = self.sources.get(&source);
        let changed = replacement.changed_names(previous);
        let affected: HashSet<_> = changed.iter().cloned().collect();

        self.sources.insert(source, replacement);
        let source_state = snapshot.source_state;

        let mut retry_workspaces: Vec<_> = self
            .workspaces
            .iter()
            .filter(|(_, record)| {
                record.requested.iter().any(|name| affected.contains(name))
                    || record.successful.as_ref().is_some_and(|successful| {
                        source_state.repository_state().is_some_and(|state| {
                            successful.source_revisions.iter().any(|(repository, revision)| {
                                repository == &state.repository
                                    && revision != &state.source_revision
                            })
                        })
                    })
            })
            .map(|(workspace, _)| workspace.clone())
            .collect();
        retry_workspaces.sort_by_key(|workspace| workspace.sort_key());

        Ok(SnapshotChange {
            source_state,
            changed,
            retry_workspaces,
        })
    }

    fn repository_states(&self) -> Vec<wire::RepositoryState> {
        self.sources.all_revisions().into_iter()
            .map(|(repository, source_revision)| wire::RepositoryState { repository, source_revision })
            .collect()
    }
}

/// A core that names the modules its sources hold.
pub trait ModuleResolving {
    /// Which of the requested modules are found and which are missing.
    fn resolve(&self, requested: &[wire::ModuleName]) -> Result<wire::Resolution, ResolveError>;
}

impl ModuleResolving for BeliefCore {
    fn resolve(
        &self,
        requested: &[wire::ModuleName],
    ) -> Result<wire::Resolution, ResolveError> {
        let resolved = self.resolve_sources(requested)?;
        Ok(wire::Resolution {
            found: wire::Found(
                resolved
                    .iter()
                    .filter_map(|item| item.as_ref().map(|(_, module)| module.source.name.clone()))
                    .collect(),
            ),
            missing: wire::Missing(
                requested
                    .iter()
                    .zip(resolved)
                    .filter_map(|(name, item)| item.is_none().then_some(name.clone()))
                    .collect(),
            ),
        })
    }
}

/// A core that finds each requested module in the source that holds it.
trait SourceResolving {
    /// The tagged source and module for each requested name, none where it is absent.
    fn resolve_sources<'a>(
        &'a self,
        requested: &[wire::ModuleName],
    ) -> Result<Vec<Option<(&'a wire::ModuleSource, &'a IndexedModule)>>, ResolveError>;
}

impl SourceResolving for BeliefCore {
    fn resolve_sources<'a>(
        &'a self,
        requested: &[wire::ModuleName],
    ) -> Result<Vec<Option<(&'a wire::ModuleSource, &'a IndexedModule)>>, ResolveError> {
        requested
            .iter()
            .map(|name| {
                let mut matches: Vec<_> = self
                    .sources
                    .iter()
                    .filter_map(|(source, index)| {
                        index.modules.get(name).map(|module| (source, module))
                    })
                    .collect();
                matches.sort_by(|(left, _), (right, _)| left.cmp_source(right));
                match matches.len() {
                    0 => Ok(None),
                    1 => Ok(matches.pop()),
                    _ => Err(ResolveError::Ambiguous {
                        name: name.clone(),
                        sources: matches
                            .into_iter()
                            .map(|(source, _)| source.clone())
                            .collect(),
                    }),
                }
            })
            .collect()
    }
}

/// A core that furnishes workspaces: plans, publishes and recovers them.
pub trait WorkspaceFurnishing {
    /// Records the desired workspace request and returns a complete candidate.
    /// If resolution or later publication fails, the previous successful state is
    /// untouched and this request remains eligible for retry.
    fn prepare_furnish_with_defaults(
        &mut self,
        request: wire::FurnishRequest,
        defaults: &HashMap<wire::Kind, wire::Placement>,
    ) -> Result<FurnishPlan, ResolveError>;

    /// Persists the exact publication intent in domain state before returning the
    /// effect.  The caller must durably record this state before it emits Publish.
    fn begin_publication(
        &mut self,
        plan: &FurnishPlan,
        context: PublicationContext,
    ) -> Result<emission::Publication, PublicationPlanError>;

    /// The publication intent a workspace has pending, if any.
    fn pending_intent(&self, workspace: &wire::Workspace) -> Option<&PendingIntent>;

    /// Accepts an effect result only when it names the exact pending publication.
    fn complete_publication(
        &mut self,
        state: &emission::PublicationState,
    ) -> Result<wire::FurnishedWorkspace, CompletionError>;

    /// Recovers a publication whose pointer was replaced before Memory recorded
    /// success.  Pointer and manifest are independent evidence and both must match
    /// every identity-bearing field of the pending intent.
    fn recover_publication(
        &mut self,
        inspection: &emission::PublicationInspection,
    ) -> Result<RecoveryOutcome, CompletionError>;

    /// The last publication a workspace is known to have completed, if any.
    fn successful_publication(&self, workspace: &wire::Workspace) -> Option<&SuccessfulPublication>;

    /// Restores a Memory-confirmed publication without rebuilding its old image
    /// from today's repository snapshots.
    fn restore_furnished(
        &mut self,
        request: wire::FurnishRequest,
        furnished: wire::FurnishedWorkspace,
        source_revisions: Vec<(wire::Repository, wire::SourceRevision)>,
    ) -> bool;
}

impl WorkspaceFurnishing for BeliefCore {
    fn prepare_furnish_with_defaults(
        &mut self,
        request: wire::FurnishRequest,
        defaults: &HashMap<wire::Kind, wire::Placement>,
    ) -> Result<FurnishPlan, ResolveError> {
        let workspace = request.workspace.clone();
        let requested = request.module_name_vector.deduplicated();
        let record = self
            .workspaces
            .entry(workspace.clone())
            .or_insert_with(|| WorkspaceRecord {
                harness: request.harness.clone(),
                requested: Vec::new(),
                successful: None,
                last_found: Vec::new(),
                last_missing: Vec::new(),
                pending: None,
            });
        record.harness = request.harness.clone();
        record.requested = requested.clone();

        let resolved = self.resolve_sources(&requested)?;
        let found: Vec<_> = resolved
            .iter()
            .filter_map(|item| {
                item.as_ref()
                    .map(|(_, module)| module.source.name.clone())
            })
            .collect();
        let missing: Vec<_> = requested
            .iter()
            .zip(&resolved)
            .filter_map(|(name, item)| item.is_none().then_some(name.clone()))
            .collect();
        let image = WorkspaceImage::build(&resolved, defaults)?;
        let source_revisions = self.sources.all_revisions();
        let generation_id = image.generation_id(&workspace);

        Ok(FurnishPlan {
            workspace,
            harness: request.harness,
            requested,
            found,
            missing,
            image,
            generation_id,
            placement_defaults: defaults.clone(),
            source_revisions,
        })
    }

    fn begin_publication(
        &mut self,
        plan: &FurnishPlan,
        context: PublicationContext,
    ) -> Result<emission::Publication, PublicationPlanError> {
        context.layout.validate_layout()?;
        if !self.plan_is_current(plan) {
            return Err(PublicationPlanError::StalePlan);
        }
        let prior = self
            .workspaces
            .get(&plan.workspace)
            .and_then(|record| record.successful.as_ref())
            .map(|successful| successful.publication_revision);
        let intended = wire::PublicationRevision(
            prior
                .as_ref()
                .map_or(Ok(1), |revision| revision.0.checked_add(1).ok_or(()))
                .map_err(|()| PublicationPlanError::RevisionExhausted)?,
        );
        let publication = emission::Publication {
            workspace: plan.workspace.clone(),
            generation_id: plan.generation_id.clone(),
            prior_publication: emission::PriorPublication(prior),
            intended_publication: emission::IntendedPublication(intended),
            workspace_image: plan.image.emission_image(plan.harness.clone(), context.layout.clone())?,
            repository_states: emission::RepositoryStates(
                plan.source_revisions
                    .iter()
                    .map(|(repository, source_revision)| wire::RepositoryState {
                        repository: repository.clone(),
                        source_revision: source_revision.clone(),
                    })
                    .collect(),
            ),
            found_modules: emission::FoundModules(plan.found.clone()),
            missing_modules: emission::MissingModules(plan.missing.clone()),
            retention_policy: context.retention_policy,
        };
        self.workspaces
            .get_mut(&plan.workspace)
            .expect("a current furnish plan has a workspace record")
            .pending = Some(PendingPublication {
            intent: PendingIntent {
                owner: context.owner,
                harness: plan.harness.clone(),
                configuration_revision: context.configuration_revision,
                requested: plan.requested.clone(),
                publication: publication.clone(),
            },
        });
        Ok(publication)
    }

    fn pending_intent(&self, workspace: &wire::Workspace) -> Option<&PendingIntent> {
        Some(&self.workspaces.get(workspace)?.pending.as_ref()?.intent)
    }

    fn complete_publication(
        &mut self,
        state: &emission::PublicationState,
    ) -> Result<wire::FurnishedWorkspace, CompletionError> {
        let pending = self
            .workspaces
            .get(&state.workspace)
            .and_then(|record| record.pending.clone())
            .ok_or(CompletionError::NoPendingPublication)?;
        let expected_identity = emission::PublicationIdentity {
            generation_id: pending.intent.publication.generation_id.clone(),
            publication_revision: pending.intent.publication.intended_publication.0,
        };
        if state.publication_identity != expected_identity {
            return Err(CompletionError::PublicationIdentityMismatch);
        }
        self.commit_pending(&state.workspace)
    }

    fn recover_publication(
        &mut self,
        inspection: &emission::PublicationInspection,
    ) -> Result<RecoveryOutcome, CompletionError> {
        let pending = self
            .workspaces
            .get(&inspection.workspace)
            .and_then(|record| record.pending.as_ref())
            .ok_or(CompletionError::NoPendingPublication)?;
        let expected_pointer = emission::PublicationIdentity {
            generation_id: pending.intent.publication.generation_id.clone(),
            publication_revision: pending.intent.publication.intended_publication.0,
        };
        let expected_manifest = pending.intent.publication.manifest();
        if inspection.publication_identity_option.as_ref() == Some(&expected_pointer) {
            if inspection.publication_manifest_option.as_ref() != Some(&expected_manifest) {
                return Err(CompletionError::RecoveryEvidenceMismatch);
            }
            return self
                .commit_pending(&inspection.workspace)
                .map(RecoveryOutcome::Finalized);
        }
        let prior_pointer = self
            .workspaces
            .get(&inspection.workspace)
            .and_then(|record| record.successful.as_ref())
            .map(|successful| emission::PublicationIdentity {
                generation_id: successful.generation_id.clone(),
                publication_revision: successful.publication_revision,
            });
        if inspection.publication_identity_option == prior_pointer {
            Ok(RecoveryOutcome::Retry)
        } else {
            Err(CompletionError::RecoveryEvidenceMismatch)
        }
    }

    fn successful_publication(
        &self,
        workspace: &wire::Workspace,
    ) -> Option<&SuccessfulPublication> {
        self.workspaces.get(workspace)?.successful.as_ref()
    }

    fn restore_furnished(
        &mut self,
        request: wire::FurnishRequest,
        furnished: wire::FurnishedWorkspace,
        source_revisions: Vec<(wire::Repository, wire::SourceRevision)>,
    ) -> bool {
        if request.workspace != furnished.workspace {
            return false;
        }
        let requested = request.module_name_vector.deduplicated();
        self.workspaces.insert(
            request.workspace,
            WorkspaceRecord {
                harness: request.harness,
                requested,
                successful: Some(SuccessfulPublication {
                    generation_id: furnished.generation_id,
                    publication_revision: furnished.publication_revision,
                    source_revisions,
                    furnished_paths: furnished.furnished_paths,
                }),
                last_found: furnished.found.0,
                last_missing: furnished.missing.0,
                pending: None,
            },
        );
        true
    }
}

/// A core that commits a pending publication and judges a furnish plan against it.
trait PublicationCommitting {
    /// Whether the plan still describes exactly what the core would build now.
    fn plan_is_current(&self, plan: &FurnishPlan) -> bool;

    /// Turns a workspace's pending publication into its successful one.
    fn commit_pending(
        &mut self,
        workspace: &wire::Workspace,
    ) -> Result<wire::FurnishedWorkspace, CompletionError>;
}

impl PublicationCommitting for BeliefCore {
    fn plan_is_current(&self, plan: &FurnishPlan) -> bool {
        let Some(record) = self.workspaces.get(&plan.workspace) else {
            return false;
        };
        if record.harness != plan.harness || record.requested != plan.requested {
            return false;
        }
        let Ok(resolved) = self.resolve_sources(&plan.requested) else {
            return false;
        };
        let Ok(image) = WorkspaceImage::build(&resolved, &plan.placement_defaults) else { return false };
        plan.image == image
            && plan.generation_id == image.generation_id(&plan.workspace)
            && plan.source_revisions == self.sources.all_revisions()
    }

    fn commit_pending(
        &mut self,
        workspace: &wire::Workspace,
    ) -> Result<wire::FurnishedWorkspace, CompletionError> {
        let record = self
            .workspaces
            .get_mut(workspace)
            .ok_or(CompletionError::NoPendingPublication)?;
        let pending = record
            .pending
            .take()
            .ok_or(CompletionError::NoPendingPublication)?;
        if record.requested != pending.intent.requested || record.harness != pending.intent.harness
        {
            record.pending = Some(pending);
            return Err(CompletionError::PublicationIdentityMismatch);
        }
        let publication = pending.intent.publication;
        let found = publication.found_modules.0.clone();
        let missing = publication.missing_modules.0.clone();
        record.successful = Some(SuccessfulPublication {
            generation_id: publication.generation_id.clone(),
            publication_revision: publication.intended_publication.0,
            source_revisions: publication
                .repository_states
                .0
                .iter()
                .map(|state| (state.repository.clone(), state.source_revision.clone()))
                .collect(),
            furnished_paths: publication.workspace.furnished_paths(&publication.workspace_image.layout),
        });
        record.last_found = found.clone();
        record.last_missing = missing.clone();
        Ok(wire::FurnishedWorkspace {
            workspace: workspace.clone(),
            generation_id: publication.generation_id,
            publication_revision: publication.intended_publication.0,
            furnished_paths: publication.workspace.furnished_paths(&publication.workspace_image.layout),
            found: wire::Found(found),
            missing: wire::Missing(missing),
        })
    }
}

/// A core that knows which workspaces are asking again.
pub trait WorkspaceRetrying {
    /// The modules a workspace last asked for, if it has asked.
    fn requested(&self, workspace: &wire::Workspace) -> Option<&[wire::ModuleName]>;

    /// The workspaces whose furnishing is to be tried again, in workspace order.
    fn retry_workspaces(&self) -> Vec<wire::Workspace>;
}

impl WorkspaceRetrying for BeliefCore {
    fn requested(&self, workspace: &wire::Workspace) -> Option<&[wire::ModuleName]> {
        Some(&self.workspaces.get(workspace)?.requested)
    }

    fn retry_workspaces(&self) -> Vec<wire::Workspace> {
        let mut workspaces: Vec<_> = self
            .workspaces
            .iter()
            .filter(|(_, record)| self.needs_retry(record))
            .map(|(workspace, _)| workspace.clone())
            .collect();
        workspaces.sort_by_key(|workspace| workspace.sort_key());
        workspaces
    }
}

/// A core that judges whether one workspace's record is out of date.
trait RetryJudging {
    /// Whether the record has no success, or the sources or the modules found have moved.
    fn needs_retry(&self, record: &WorkspaceRecord) -> bool;
}

impl RetryJudging for BeliefCore {
    fn needs_retry(&self, record: &WorkspaceRecord) -> bool {
        let Some(successful) = &record.successful else {
            return true;
        };
        if self.resolve_sources(&record.requested).is_err() {
            return true;
        }
        let current = self.sources.all_revisions();
        successful.source_revisions != current
            || record.last_found.len() + record.last_missing.len() != record.requested.len()
            || self.resolve(&record.requested).is_ok_and(|resolution| {
                resolution.found.0 != record.last_found
                    || resolution.missing.0 != record.last_missing
            })
    }
}

/// A workspace's place on disk, from the layout it is furnished under.
trait PathFurnishing {
    /// The system prompt and skills paths of this workspace under the layout.
    fn furnished_paths(&self, layout: &meta::Layout) -> wire::FurnishedPaths;
}

impl PathFurnishing for wire::Workspace {
    fn furnished_paths(&self, layout: &meta::Layout) -> wire::FurnishedPaths {
        let root = self.0 .0.trim_end_matches('/');
        let owned = layout.owned_root.0 .0.trim_matches('/');
        let current = layout.current_link.0 .0.trim_matches('/');
        let instructions = layout.instructions_file.0 .0.trim_matches('/');
        let skills = layout.skills_directory.0 .0.trim_matches('/');
        wire::FurnishedPaths {
            system_prompt_path: wire::SystemPromptPath(format!("{root}/{owned}/{current}/{instructions}")),
            skills_path: wire::SkillsPath(format!("{root}/{skills}")),
        }
    }
}

impl From<emission::SourceSnapshot> for SourceSnapshot {
    fn from(snapshot: emission::SourceSnapshot) -> Self {
        Self {
            source_state: snapshot.source_state,
            modules: snapshot
                .module_file_vector
                .into_iter()
                .map(|module| ModuleFile {
                    name: module.module_name,
                    relative_path: module.relative_path,
                    placement: module.placement_option,
                    bytes: module.content.0.into_bytes(),
                })
                .collect(),
        }
    }
}

/// A workspace image as the effect crate publishes it.
trait ImageEmitting {
    /// The image for the harness, laid out as the layout says, or the module that is not text.
    fn emission_image(
        &self,
        harness: wire::Harness,
        layout: meta::Layout,
    ) -> Result<emission::WorkspaceImage, PublicationPlanError>;
}

impl ImageEmitting for WorkspaceImage {
    fn emission_image(
        &self,
        harness: wire::Harness,
        layout: meta::Layout,
    ) -> Result<emission::WorkspaceImage, PublicationPlanError> {
        let content = String::from_utf8(self.model_instructions.clone()).map_err(|_| {
            PublicationPlanError::NonTextModule(wire::ModuleName {
                kind: wire::Kind::Spirit,
                subject: wire::Subject("bundle".into()),
                version: wire::Version(0),
            })
        })?;
        let mut skill_file_vector = Vec::with_capacity(self.skills.len());
        for skill in &self.skills {
            let content = String::from_utf8(skill.bytes.clone())
                .map_err(|_| PublicationPlanError::NonTextModule(skill.name.clone()))?;
            skill_file_vector.push(emission::SkillFile {
                relative_path: wire::RelativePath(format!(
                    "{}-{}-{}/SKILL.md",
                    skill.name.kind.directory_name(),
                    skill.name.subject.0,
                    skill.name.version.0
                )),
                content: emission::Content(content),
            });
        }
        Ok(emission::WorkspaceImage {
            harness,
            layout,
            content: emission::Content(content),
            skill_file_vector,
        })
    }
}

/// A layout whose destinations are checked before anything is published under it.
trait LayoutValidating {
    /// Refuses a layout with an unsafe path or destinations that overlap.
    fn validate_layout(&self) -> Result<(), PublicationPlanError>;
}

impl LayoutValidating for meta::Layout {
    fn validate_layout(&self) -> Result<(), PublicationPlanError> {
        let paths = [
            &self.owned_root.0,
            &self.generations_directory.0,
            &self.current_link.0,
            &self.settings_file.0,
            &self.instructions_file.0,
            &self.skills_directory.0,
        ];
        for path in paths {
            if !path.0.is_safe_relative() {
                return Err(PublicationPlanError::InvalidLayout(path.clone()));
            }
        }
        // These are the three independently owned workspace destinations.  Internal
        // generation/current/instruction names are relative to owned_root.
        let owned = &self.owned_root.0 .0;
        let settings = &self.settings_file.0 .0;
        let skills = &self.skills_directory.0 .0;
        for (first, second) in [(owned, settings), (owned, skills), (settings, skills)] {
            if first.overlaps(second) {
                return Err(PublicationPlanError::ConflictingDestinations(
                    wire::RelativePath(first.clone()),
                    wire::RelativePath(second.clone()),
                ));
            }
        }
        let generations = &self.generations_directory.0 .0;
        let current = &self.current_link.0 .0;
        if generations.overlaps(current) {
            return Err(PublicationPlanError::ConflictingDestinations(
                wire::RelativePath(generations.clone()),
                wire::RelativePath(current.clone()),
            ));
        }
        Ok(())
    }
}

/// Text read as a path inside a workspace.
trait PathChecking {
    /// Whether the text is a relative path of plain components.
    fn is_safe_relative(&self) -> bool;

    /// Whether the two paths are the same, or one lies inside the other.
    fn overlaps(&self, other: &str) -> bool;
}

impl PathChecking for str {
    fn is_safe_relative(&self) -> bool {
        !self.is_empty()
            && !self.starts_with('/')
            && !self.contains('\0')
            && self
                .split('/')
                .all(|component| !component.is_empty() && component != "." && component != "..")
    }

    fn overlaps(&self, other: &str) -> bool {
        self == other
            || other
                .strip_prefix(self)
                .is_some_and(|rest| rest.starts_with('/'))
            || self
                .strip_prefix(other)
                .is_some_and(|rest| rest.starts_with('/'))
    }
}

impl TryFrom<&SourceSnapshot> for SourceIndex {
    type Error = SnapshotError;

    fn try_from(snapshot: &SourceSnapshot) -> Result<Self, SnapshotError> {
        let mut modules = HashMap::new();
        for source in &snapshot.modules {
            if !source.name.subject.0.is_valid_subject()
                || source.relative_path.0 != source.name.expected_path()
            {
                return Err(SnapshotError::InvalidModulePath {
                    name: source.name.clone(),
                    path: source.relative_path.clone(),
                });
            }
            if modules
                .insert(
                    source.name.clone(),
                    IndexedModule {
                        source: source.clone(),
                    },
                )
                .is_some()
            {
                return Err(SnapshotError::DuplicateModule {
                    source: snapshot.source_state.module_source(),
                    name: source.name.clone(),
                });
            }
        }
        Ok(SourceIndex {
            source_state: snapshot.source_state.clone(),
            modules,
        })
    }
}

/// Text read as the subject of a module.
trait SubjectChecking {
    /// Whether the text can stand as a single path component naming a subject.
    fn is_valid_subject(&self) -> bool;
}

impl SubjectChecking for str {
    fn is_valid_subject(&self) -> bool {
        !self.is_empty() && self != "." && self != ".." && !self.contains(['/', '\\', '\0'])
    }
}

/// A module name as the repository lays it out.
trait ModulePathing {
    /// The path of the module's file: kind, subject and version.
    fn expected_path(&self) -> String;
}

impl ModulePathing for wire::ModuleName {
    fn expected_path(&self) -> String {
        format!("{}/{}/{}.md", self.kind.directory_name(), self.subject.0, self.version.0)
    }
}

/// A kind of module as its directory is named.
trait KindNaming {
    /// The lower-case name of the kind's directory.
    fn directory_name(&self) -> &'static str;
}

impl KindNaming for wire::Kind {
    fn directory_name(&self) -> &'static str {
        match self {
            wire::Kind::Spirit => "spirit",
            wire::Kind::Intent => "intent",
            wire::Kind::Vision => "vision",
            wire::Kind::Knowledge => "knowledge",
            wire::Kind::Role => "role",
        }
    }
}

/// An observed repository compared with the one it replaces.
trait IndexComparing {
    /// The names of the modules added, removed or changed since the previous index, in module order.
    fn changed_names(&self, previous: Option<&SourceIndex>) -> Vec<wire::ModuleName>;
}

impl IndexComparing for SourceIndex {
    fn changed_names(&self, previous: Option<&SourceIndex>) -> Vec<wire::ModuleName> {
        let mut names: HashSet<_> = self.modules.keys().cloned().collect();
        if let Some(previous) = previous {
            names.extend(previous.modules.keys().cloned());
            names.retain(
                |name| match (previous.modules.get(name), self.modules.get(name)) {
                    (Some(old), Some(new)) => {
                        old.source.bytes != new.source.bytes
                            || old.source.relative_path != new.source.relative_path
                            || old.source.placement != new.source.placement
                    }
                    _ => true,
                },
            );
        }
        let mut names: Vec<_> = names.into_iter().collect();
        names.sort_by_key(|name| name.sort_key());
        names
    }
}

/// A workspace image built from the modules found.
trait ImageBuilding: Sized {
    /// The image of the resolved modules: system prompt modules joined, skills kept apart,
    /// each placed as its own placement or its kind's default says.
    fn build(
        resolved: &[Option<(&wire::ModuleSource, &IndexedModule)>],
        defaults: &HashMap<wire::Kind, wire::Placement>,
    ) -> Result<Self, ResolveError>;
}

impl ImageBuilding for WorkspaceImage {
    fn build(
        resolved: &[Option<(&wire::ModuleSource, &IndexedModule)>],
        defaults: &HashMap<wire::Kind, wire::Placement>,
    ) -> Result<Self, ResolveError> {
        let mut prompt_modules = Vec::new();
        let mut skills = Vec::new();
        for (_, module) in resolved.iter().flatten() {
            let placement = module.source.placement.clone().or_else(|| defaults.get(&module.source.name.kind).cloned()).ok_or_else(|| ResolveError::MissingPlacement(module.source.name.kind.clone()))?;
            match placement {
                wire::Placement::SystemPrompt => prompt_modules.push(&module.source),
                wire::Placement::Skills => skills.push(SkillAsset {
                    name: module.source.name.clone(),
                    bytes: module.source.bytes.clone(),
                }),
            }
        }
        prompt_modules.sort_by_key(|module| module.name.sort_key());
        skills.sort_by_key(|skill| skill.name.sort_key());

        // Each module stands under its name and its description, its front
        // matter left out, a blank line between one module and the next.
        let mut model_instructions = Vec::new();
        for module in prompt_modules {
            if !model_instructions.is_empty() {
                if !model_instructions.ends_with(b"\n") {
                    model_instructions.push(b'\n');
                }
                model_instructions.push(b'\n');
            }
            match std::str::from_utf8(&module.bytes) {
                Ok(text) => model_instructions
                    .extend_from_slice(ModuleText::from(text).placed(&module.name).as_bytes()),
                Err(_) => model_instructions.extend_from_slice(&module.bytes),
            }
            if !model_instructions.ends_with(b"\n") {
                model_instructions.push(b'\n');
            }
        }
        Ok(WorkspaceImage {
            model_instructions,
            skills,
        })
    }
}

/// The repository revisions observed among all sources.
trait RevisionListing {
    /// Every repository with its observed revision, in repository order.
    fn all_revisions(&self) -> Vec<(wire::Repository, wire::SourceRevision)>;
}

impl RevisionListing for HashMap<wire::ModuleSource, SourceIndex> {
    fn all_revisions(&self) -> Vec<(wire::Repository, wire::SourceRevision)> {
        let mut revisions: Vec<_> = self
            .values()
            .filter_map(|index| {
                index.source_state.repository_state().map(|state| {
                    (state.repository.clone(), state.source_revision.clone())
                })
            })
            .collect();
        revisions.sort_by_key(|(repository, _)| repository.sort_key());
        revisions
    }
}

/// A workspace image that names its own generation.
trait ImageIdentifying {
    /// The generation id of this image as furnished to the workspace.
    fn generation_id(&self, workspace: &wire::Workspace) -> wire::GenerationId;
}

impl ImageIdentifying for WorkspaceImage {
    fn generation_id(&self, workspace: &wire::Workspace) -> wire::GenerationId {
        let mut digest = Sha256::new();
        digest.absorb(workspace.0 .0.as_bytes());
        digest.absorb(&self.model_instructions);
        for skill in &self.skills {
            digest.absorb(skill.name.kind.directory_name().as_bytes());
            digest.absorb(skill.name.subject.0.as_bytes());
            digest.absorb(&skill.name.version.0.to_le_bytes());
            digest.absorb(&skill.bytes);
        }
        wire::GenerationId(format!("sha256:{:x}", digest.finalize()))
    }
}

/// A digest that takes bytes together with their length.
trait Absorbing {
    /// Takes the length of the bytes, then the bytes.
    fn absorb(&mut self, bytes: &[u8]);
}

impl Absorbing for Sha256 {
    fn absorb(&mut self, bytes: &[u8]) {
        self.update((bytes.len() as u64).to_le_bytes());
        self.update(bytes);
    }
}

/// A list of module names, to be made a set.
trait Deduplicating {
    /// The names once each, in module order.
    fn deduplicated(self) -> Vec<wire::ModuleName>;
}

impl Deduplicating for Vec<wire::ModuleName> {
    fn deduplicated(self) -> Vec<wire::ModuleName> {
        let mut seen = HashSet::new();
        let mut names: Vec<_> = self
            .into_iter()
            .filter(|name| seen.insert(name.clone()))
            .collect();
        names.sort_by_key(|name| name.sort_key());
        names
    }
}

/// A name that sorts by a key of its own.
trait SortKeyed {
    /// The key the name sorts by.
    fn sort_key(&self) -> String;
}

impl SortKeyed for wire::ModuleName {
    fn sort_key(&self) -> String {
        let rank = match self.kind {
            wire::Kind::Spirit => 0,
            wire::Kind::Intent => 1,
            wire::Kind::Vision => 2,
            wire::Kind::Knowledge => 3,
            wire::Kind::Role => 4,
        };
        format!("{rank}:{}:{:020}", self.subject.0, self.version.0)
    }
}

impl SortKeyed for wire::Repository {
    fn sort_key(&self) -> String {
        self.0 .0.clone()
    }
}

/// A source order that keeps source kind and path as typed data.
trait SourceOrdering {
    /// Repository sources precede directory sources, then sort by their actual paths.
    fn cmp_source(&self, other: &Self) -> std::cmp::Ordering;
}

impl SourceOrdering for wire::ModuleSource {
    fn cmp_source(&self, other: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering::{Greater, Less};
        match (self, other) {
            (wire::ModuleSource::Repository(left), wire::ModuleSource::Repository(right)) => {
                left.cmp(right)
            }
            (wire::ModuleSource::Repository(_), wire::ModuleSource::Directory(_)) => Less,
            (wire::ModuleSource::Directory(_), wire::ModuleSource::Repository(_)) => Greater,
            (wire::ModuleSource::Directory(left), wire::ModuleSource::Directory(right)) => {
                left.cmp(right)
            }
        }
    }
}

impl SortKeyed for wire::Workspace {
    fn sort_key(&self) -> String {
        self.0 .0.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_defaults() -> HashMap<wire::Kind, wire::Placement> {
        HashMap::from([
            (wire::Kind::Spirit, wire::Placement::SystemPrompt),
            (wire::Kind::Intent, wire::Placement::SystemPrompt),
            (wire::Kind::Vision, wire::Placement::Skills),
            (wire::Kind::Knowledge, wire::Placement::Skills),
            (wire::Kind::Role, wire::Placement::Skills),
        ])
    }

    trait PrepareWithTestDefaults {
        fn prepare_furnish(&mut self, request: wire::FurnishRequest) -> Result<FurnishPlan, ResolveError>;
    }

    impl PrepareWithTestDefaults for BeliefCore {
        fn prepare_furnish(&mut self, request: wire::FurnishRequest) -> Result<FurnishPlan, ResolveError> {
            self.prepare_furnish_with_defaults(request, &test_defaults())
        }
    }

    fn name(kind: wire::Kind, subject: &str) -> wire::ModuleName {
        wire::ModuleName {
            kind,
            subject: wire::Subject(subject.into()),
            version: wire::Version(0),
        }
    }

    fn repo(path: &str) -> wire::Repository {
        wire::Repository(wire::Path(path.into()))
    }

    fn repository_source(path: &str) -> wire::ModuleSource {
        wire::ModuleSource::Repository(wire::Repository(wire::Path(path.into())))
    }

    fn directory_source(path: &str) -> wire::ModuleSource {
        wire::ModuleSource::Directory(wire::Path(path.into()))
    }

    fn directory_state(path: &str) -> emission::SourceState {
        emission::SourceState::Directory(wire::Path(path.into()))
    }

    fn workspace(path: &str) -> wire::Workspace {
        wire::Workspace(wire::WorkspacePath(path.into()))
    }

    fn snapshot(
        repository: &str,
        revision: &str,
        modules: Vec<(wire::ModuleName, &[u8])>,
    ) -> SourceSnapshot {
        SourceSnapshot {
            source_state: emission::SourceState::RepositoryState(wire::RepositoryState {
                repository: repo(repository),
                source_revision: wire::SourceRevision(revision.into()),
            }),
            modules: modules
                .into_iter()
                .map(|(name, bytes)| ModuleFile {
                    relative_path: wire::RelativePath(name.expected_path()),
                    placement: None,
                    name,
                    bytes: bytes.to_vec(),
                })
                .collect(),
        }
    }

    fn directory_snapshot(
        directory: &str,
        modules: Vec<(wire::ModuleName, &[u8])>,
    ) -> SourceSnapshot {
        SourceSnapshot {
            source_state: directory_state(directory),
            modules: modules
                .into_iter()
                .map(|(name, bytes)| ModuleFile {
                    relative_path: wire::RelativePath(name.expected_path()),
                    placement: None,
                    name,
                    bytes: bytes.to_vec(),
                })
                .collect(),
        }
    }

    fn request(workspace_path: &str, names: Vec<wire::ModuleName>) -> wire::FurnishRequest {
        wire::FurnishRequest {
            workspace: workspace(workspace_path),
            harness: wire::Harness::Codex,
            module_name_vector: names,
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
            instructions_file: meta::InstructionsFile(wire::RelativePath(
                "model-instructions.md".into(),
            )),
            skills_directory: meta::SkillsDirectory(wire::RelativePath(".agents/skills".into())),
        }
    }

    fn publication_context() -> PublicationContext {
        PublicationContext {
            owner: wire::Owner::UserId(translator::UserId(1000)),
            configuration_revision: meta::ConfigurationRevision(3),
            layout: layout(),
            retention_policy: meta::RetentionPolicy::KeepAll,
        }
    }

    fn publish(core: &mut BeliefCore, plan: &FurnishPlan) -> wire::FurnishedWorkspace {
        let publication = core.begin_publication(plan, publication_context()).unwrap();
        core.complete_publication(&emission::PublicationState {
            workspace: publication.workspace,
            publication_identity: emission::PublicationIdentity {
                generation_id: publication.generation_id,
                publication_revision: publication.intended_publication.0,
            },
        })
        .unwrap()
    }

    #[test]
    fn module_path_is_exactly_kind_subject_version_md_and_snapshot_replacement_is_atomic() {
        let good = name(wire::Kind::Vision, "nexus");
        let mut core = BeliefCore::default();
        core.observe(snapshot("/r", "one", vec![(good.clone(), b"old")]))
            .unwrap();

        assert_eq!(good.expected_path(), "vision/nexus/0.md");
        for bad in [
            "vision/nexus.md",
            "vision/nexus/0.md/extra",
            "../vision/nexus/0.md",
            "vision/deep/nexus/0.md",
            "vision/nexus/1.md",
            "intent/nexus/0.md",
        ] {
            let mut invalid = snapshot("/r", "two", vec![(good.clone(), b"new")]);
            invalid.modules[0].relative_path = wire::RelativePath(bad.into());
            assert!(matches!(
                core.observe(invalid),
                Err(SnapshotError::InvalidModulePath { .. })
            ));
            assert_eq!(
                core.repository_states()[0].source_revision,
                wire::SourceRevision("one".into())
            );
        }

        for subject in ["", ".", "..", "deep/nexus", "deep\\nexus"] {
            let unsafe_name = name(wire::Kind::Vision, subject);
            let invalid = snapshot("/r", "two", vec![(unsafe_name, b"new")]);
            assert!(matches!(
                core.observe(invalid),
                Err(SnapshotError::InvalidModulePath { .. })
            ));
        }
    }

    #[test]
    fn furnish_places_spirit_and_intent_in_bundle_and_every_other_kind_in_skills() {
        let spirit = name(wire::Kind::Spirit, "core");
        let intent = name(wire::Kind::Intent, "design");
        let vision = name(wire::Kind::Vision, "nexus");
        let mut core = BeliefCore::default();
        core.observe(snapshot(
            "/r",
            "one",
            vec![
                (vision.clone(), b"vision"),
                (intent.clone(), b"intent"),
                (spirit.clone(), b"spirit"),
            ],
        ))
        .unwrap();
        let plan = core
            .prepare_furnish(request("/w", vec![vision.clone(), spirit, intent]))
            .unwrap();
        assert_eq!(
            plan.image.model_instructions,
            b"# { Spirit core 0 }\n\nspirit\n\n# { Intent design 0 }\n\nintent\n"
        );
        assert_eq!(
            plan.image.skills,
            vec![SkillAsset {
                name: vision,
                bytes: b"vision".to_vec()
            }]
        );
        assert!(plan.missing.is_empty());
    }

    #[test]
    fn removed_and_restored_modules_recompute_from_persisted_request() {
        let vision = name(wire::Kind::Vision, "nexus");
        let mut core = BeliefCore::default();
        core.observe(snapshot("/r", "one", vec![(vision.clone(), b"one")]))
            .unwrap();
        let first = core
            .prepare_furnish(request("/w", vec![vision.clone()]))
            .unwrap();
        publish(&mut core, &first);

        let removed = core.observe(snapshot("/r", "two", vec![])).unwrap();
        assert_eq!(removed.changed, vec![vision.clone()]);
        assert_eq!(removed.retry_workspaces, vec![workspace("/w")]);
        let absent = core
            .prepare_furnish(request(
                "/w",
                core.requested(&workspace("/w")).unwrap().to_vec(),
            ))
            .unwrap();
        assert_eq!(absent.missing, vec![vision.clone()]);
        assert!(absent.image.skills.is_empty());

        core.observe(snapshot("/r", "three", vec![(vision.clone(), b"three")]))
            .unwrap();
        let restored = core
            .prepare_furnish(request(
                "/w",
                core.requested(&workspace("/w")).unwrap().to_vec(),
            ))
            .unwrap();
        assert_eq!(restored.found, vec![vision]);
        assert_eq!(restored.image.skills[0].bytes, b"three");
    }

    #[test]
    fn ambiguity_refuses_candidate_and_preserves_prior_success() {
        let vision = name(wire::Kind::Vision, "nexus");
        let mut core = BeliefCore::default();
        core.observe(snapshot("/a", "a1", vec![(vision.clone(), b"a")]))
            .unwrap();
        let first = core
            .prepare_furnish(request("/w", vec![vision.clone()]))
            .unwrap();
        let published = publish(&mut core, &first);
        core.observe(snapshot("/b", "b1", vec![(vision.clone(), b"b")]))
            .unwrap();

        let error = core
            .prepare_furnish(request("/w", vec![vision.clone()]))
            .unwrap_err();
        assert_eq!(
            error,
            ResolveError::Ambiguous {
                name: vision,
                sources: vec![repository_source("/a"), repository_source("/b")]
            }
        );
        let success = core.successful_publication(&workspace("/w")).unwrap();
        assert_eq!(success.generation_id, published.generation_id);
        assert_eq!(success.publication_revision, wire::PublicationRevision(1));
        assert_eq!(core.retry_workspaces(), vec![workspace("/w")]);
    }

    #[test]
    fn equal_repository_and_directory_paths_remain_distinct_ambiguous_sources() {
        let vision = name(wire::Kind::Vision, "nexus");
        let mut core = BeliefCore::default();
        core.observe(snapshot("/same", "r1", vec![(vision.clone(), b"repo")]))
            .unwrap();
        core.observe(directory_snapshot("/same", vec![(vision.clone(), b"directory")]))
            .unwrap();

        assert_eq!(
            core.resolve(std::slice::from_ref(&vision)),
            Err(ResolveError::Ambiguous {
                name: vision,
                sources: vec![repository_source("/same"), directory_source("/same")],
            })
        );
    }

    #[test]
    fn directory_sources_are_indexed_but_only_repositories_are_reported_as_provenance() {
        let spirit = name(wire::Kind::Spirit, "core");
        let vision = name(wire::Kind::Vision, "nexus");
        let mut core = BeliefCore::default();
        core.observe(snapshot("/repo", "r1", vec![(spirit.clone(), b"repo")]))
            .unwrap();
        core.observe(directory_snapshot("/directory", vec![(vision.clone(), b"directory")]))
            .unwrap();

        assert_eq!(
            core.repository_states(),
            vec![wire::RepositoryState {
                repository: repo("/repo"),
                source_revision: wire::SourceRevision("r1".into()),
            }]
        );
        let plan = core
            .prepare_furnish(request("/w", vec![vision, spirit]))
            .unwrap();
        assert_eq!(
            plan.source_revisions,
            vec![(repo("/repo"), wire::SourceRevision("r1".into()))]
        );
        let publication = core.begin_publication(&plan, publication_context()).unwrap();
        assert_eq!(
            publication.repository_states.0,
            vec![wire::RepositoryState {
                repository: repo("/repo"),
                source_revision: wire::SourceRevision("r1".into()),
            }]
        );
    }

    #[test]
    fn failed_or_stale_publication_never_advances_success_and_remains_retryable() {
        let vision = name(wire::Kind::Vision, "nexus");
        let role = name(wire::Kind::Role, "worker");
        let mut core = BeliefCore::default();
        core.observe(snapshot(
            "/r",
            "one",
            vec![(vision.clone(), b"one"), (role.clone(), b"role")],
        ))
        .unwrap();
        let old = core
            .prepare_furnish(request("/w", vec![vision.clone()]))
            .unwrap();
        assert_eq!(core.retry_workspaces(), vec![workspace("/w")]);
        assert!(core.successful_publication(&workspace("/w")).is_none());

        let old_publication = core.begin_publication(&old, publication_context()).unwrap();
        let current = core.prepare_furnish(request("/w", vec![role])).unwrap();
        let current_publication = core
            .begin_publication(&current, publication_context())
            .unwrap();
        assert_eq!(
            core.complete_publication(&emission::PublicationState {
                workspace: old_publication.workspace,
                publication_identity: emission::PublicationIdentity {
                    generation_id: old_publication.generation_id,
                    publication_revision: old_publication.intended_publication.0,
                },
            }),
            Err(CompletionError::PublicationIdentityMismatch)
        );
        assert!(core.successful_publication(&workspace("/w")).is_none());
        core.complete_publication(&emission::PublicationState {
            workspace: current_publication.workspace,
            publication_identity: emission::PublicationIdentity {
                generation_id: current_publication.generation_id,
                publication_revision: current_publication.intended_publication.0,
            },
        })
        .unwrap();
        assert!(core.retry_workspaces().is_empty());
    }

    #[test]
    fn observed_revision_advances_separately_from_successful_revision() {
        let vision = name(wire::Kind::Vision, "nexus");
        let mut core = BeliefCore::default();
        core.observe(snapshot("/r", "one", vec![(vision.clone(), b"one")]))
            .unwrap();
        let plan = core
            .prepare_furnish(request("/w", vec![vision.clone()]))
            .unwrap();
        publish(&mut core, &plan);

        core.observe(snapshot("/r", "two", vec![(vision, b"two")]))
            .unwrap();
        assert_eq!(
            core.repository_states()[0].source_revision,
            wire::SourceRevision("two".into())
        );
        assert_eq!(
            core.successful_publication(&workspace("/w"))
                .unwrap()
                .source_revisions,
            vec![(repo("/r"), wire::SourceRevision("one".into()))]
        );
        assert_eq!(core.retry_workspaces(), vec![workspace("/w")]);
    }

    #[test]
    fn adding_an_unrelated_repository_does_not_retry_a_current_workspace() {
        let vision = name(wire::Kind::Vision, "nexus");
        let mut core = BeliefCore::default();
        core.observe(snapshot("/a", "a1", vec![(vision.clone(), b"vision")]))
            .unwrap();
        let plan = core
            .prepare_furnish(request("/w", vec![vision]))
            .unwrap();
        publish(&mut core, &plan);

        let change = core.observe(snapshot("/b", "b1", vec![])).unwrap();
        assert!(change.changed.is_empty());
        assert!(change.retry_workspaces.is_empty());
    }

    #[test]
    fn identical_images_have_workspace_unique_generation_identity() {
        let vision = name(wire::Kind::Vision, "nexus");
        let mut core = BeliefCore::default();
        core.observe(snapshot("/r", "one", vec![(vision.clone(), b"same")]))
            .unwrap();
        let first = core
            .prepare_furnish(request("/first", vec![vision.clone()]))
            .unwrap();
        let second = core
            .prepare_furnish(request("/second", vec![vision]))
            .unwrap();
        assert_eq!(first.image, second.image);
        assert_ne!(first.generation_id, second.generation_id);
    }

    #[test]
    fn pending_intent_binds_owner_config_basis_request_and_image_before_publish() {
        let spirit = name(wire::Kind::Spirit, "core");
        let vision = name(wire::Kind::Vision, "nexus");
        let mut core = BeliefCore::default();
        core.observe(snapshot("/a", "a1", vec![(spirit.clone(), b"spirit")]))
            .unwrap();
        core.observe(snapshot("/b", "b1", vec![(vision.clone(), b"vision")]))
            .unwrap();
        let plan = core
            .prepare_furnish(request("/w", vec![vision.clone(), spirit.clone()]))
            .unwrap();
        let context = publication_context();
        let publication = core.begin_publication(&plan, context.clone()).unwrap();
        let pending = core.pending_intent(&workspace("/w")).unwrap();

        assert_eq!(pending.owner, context.owner);
        assert_eq!(
            pending.configuration_revision,
            context.configuration_revision
        );
        assert_eq!(pending.harness, wire::Harness::Codex);
        assert_eq!(pending.requested, vec![spirit, vision]);
        assert_eq!(pending.publication, publication);
        assert_eq!(
            publication.repository_states.0,
            vec![
                wire::RepositoryState {
                    repository: repo("/a"),
                    source_revision: wire::SourceRevision("a1".into())
                },
                wire::RepositoryState {
                    repository: repo("/b"),
                    source_revision: wire::SourceRevision("b1".into())
                }
            ]
        );
    }

    #[test]
    fn ownership_is_prevalidated_before_pending_or_prior_success_changes() {
        let vision = name(wire::Kind::Vision, "nexus");
        let mut core = BeliefCore::default();
        core.observe(snapshot("/r", "one", vec![(vision.clone(), b"one")]))
            .unwrap();
        let plan = core.prepare_furnish(request("/w", vec![vision])).unwrap();
        let mut context = publication_context();
        context.layout.settings_file =
            meta::SettingsFile(wire::RelativePath(".belief/config.toml".into()));
        assert!(matches!(
            core.begin_publication(&plan, context),
            Err(PublicationPlanError::ConflictingDestinations(_, _))
        ));
        assert!(core.pending_intent(&workspace("/w")).is_none());
        assert!(core.successful_publication(&workspace("/w")).is_none());
    }

    #[test]
    fn recovery_finalizes_only_exact_pointer_and_manifest_and_preserves_pending_otherwise() {
        let vision = name(wire::Kind::Vision, "nexus");
        let mut core = BeliefCore::default();
        core.observe(snapshot("/r", "one", vec![(vision.clone(), b"one")]))
            .unwrap();
        let plan = core.prepare_furnish(request("/w", vec![vision])).unwrap();
        let publication = core
            .begin_publication(&plan, publication_context())
            .unwrap();

        let retry = emission::PublicationInspection {
            workspace: workspace("/w"),
            publication_identity_option: None,
            publication_manifest_option: None,
        };
        assert_eq!(
            core.recover_publication(&retry).unwrap(),
            RecoveryOutcome::Retry
        );
        assert!(core.pending_intent(&workspace("/w")).is_some());

        let mismatch = emission::PublicationInspection {
            workspace: workspace("/w"),
            publication_identity_option: Some(emission::PublicationIdentity {
                generation_id: publication.generation_id.clone(),
                publication_revision: publication.intended_publication.0,
            }),
            publication_manifest_option: None,
        };
        assert_eq!(
            core.recover_publication(&mismatch),
            Err(CompletionError::RecoveryEvidenceMismatch)
        );
        assert!(core.pending_intent(&workspace("/w")).is_some());

        let exact = emission::PublicationInspection {
            workspace: workspace("/w"),
            publication_identity_option: Some(emission::PublicationIdentity {
                generation_id: publication.generation_id.clone(),
                publication_revision: publication.intended_publication.0,
            }),
            publication_manifest_option: Some(publication.manifest()),
        };
        assert!(matches!(
            core.recover_publication(&exact),
            Ok(RecoveryOutcome::Finalized(_))
        ));
        assert!(core.pending_intent(&workspace("/w")).is_none());
        assert_eq!(
            core.successful_publication(&workspace("/w"))
                .unwrap()
                .publication_revision,
            publication.intended_publication.0
        );
    }
}
