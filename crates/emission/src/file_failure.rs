//! Publication evidence as the public file refusal a caller receives.

use crate::{PublicationEvidence, PublicationOperation, PublicationRefusal};
use signal_belief_nexus::{
    Conflict_Data, FileEvidence, FileFailure, FileOperation, OutsideBoundary_Data, RelativePath,
};

/// What failed, at the workspace and operation the translator actually reported.
pub trait ReportingFileFailure {
    /// Projects the reported operation and evidence onto the public wire.
    fn file_failure(self) -> FileFailure;
}

impl ReportingFileFailure for PublicationRefusal {
    fn file_failure(self) -> FileFailure {
        FileFailure {
            workspace: self.workspace,
            file_operation: self.publication_operation.into(),
            file_evidence: self.publication_evidence.into(),
        }
    }
}

impl From<PublicationOperation> for FileOperation {
    fn from(operation: PublicationOperation) -> Self {
        match operation {
            PublicationOperation::StagingSettings
            | PublicationOperation::StagingGeneration
            | PublicationOperation::WritingManifest => Self::Staging,
            PublicationOperation::ReplacingPointer => Self::Replacing,
            PublicationOperation::InspectingPointer | PublicationOperation::InspectingManifest => {
                Self::Inspecting
            }
        }
    }
}

impl From<PublicationEvidence> for FileEvidence {
    fn from(evidence: PublicationEvidence) -> Self {
        match evidence {
            PublicationEvidence::OutsideBoundary(value) => {
                Self::OutsideBoundary(OutsideBoundary_Data {
                    first_relative_path: RelativePath(value.boundary_root.0 .0),
                    second_relative_path: RelativePath(value.boundary_candidate.0 .0),
                })
            }
            PublicationEvidence::DestinationUnavailable(value) => {
                Self::MissingRequired(RelativePath(value.0))
            }
            PublicationEvidence::PriorRevisionMismatch(value) => Self::Conflict(Conflict_Data {
                first_publication_revision_option: value.expected_revision.0,
                second_publication_revision_option: value.observed_revision.0,
            }),
            PublicationEvidence::OwnedPointerMismatch
            | PublicationEvidence::ManifestMismatch
            | PublicationEvidence::SettingsConflict
            | PublicationEvidence::InvalidSettings => Self::Conflict(Conflict_Data {
                first_publication_revision_option: None,
                second_publication_revision_option: None,
            }),
            PublicationEvidence::PermissionDenied => Self::PermissionDenied,
            PublicationEvidence::Translator(diagnostic) => Self::Translator(diagnostic),
        }
    }
}
