//! How the Nexus carries an emission to its translator: the emission's
//! variant of the `Emission` sent, its own outcome taken out of the
//! `Outcome` answered, and its refusal when the translator did not answer it.
//!
//! What each emission does is the translator's, one function each
//! (`Emittable` in `emission-belief-nexus`); this is the Nexus's end of the
//! same emissions.

use emission_belief_nexus as emission;
use emission_belief_nexus::Emitted;
use nexus_exchange::LaneFailure;
use signal_belief_nexus as wire;

/// Why an emission went unanswered: its lane failed, or its translator
/// answered under another configuration revision, or with another
/// emission's outcome. Its rendering is the diagnostic the emission's
/// refusal carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unanswered {
    LaneFailed(LaneFailure),
    OtherRevision,
    OtherOutcome,
}

/// The diagnostic a refusal carries for what went unanswered.
pub trait Diagnosed {
    fn diagnostic(&self) -> wire::Diagnostic;
}

impl Diagnosed for Unanswered {
    fn diagnostic(&self) -> wire::Diagnostic {
        wire::Diagnostic {
            executable_path: wire::ExecutablePath(String::new()),
            exit_status_option: None,
            string: format!("{self:?}"),
        }
    }
}

/// One emission as the Nexus carries it over the emission lane.
pub trait Carried: Emitted + Clone {
    /// The emission's own variant of what is sent.
    fn carried(self) -> emission::Emission;
    /// The emission's own outcome, when the answer is it.
    fn answered(outcome: emission::Outcome) -> Option<Self::Outcome>;
    /// The emission's refusal, when its translator did not answer it.
    fn unanswered(&self, unanswered: Unanswered) -> Self::Outcome;
}

impl Carried for wire::Repository {
    fn carried(self) -> emission::Emission {
        emission::Emission::Snapshot(self)
    }

    fn answered(outcome: emission::Outcome) -> Option<emission::Snapshotting> {
        let emission::Outcome::Snapshotting(snapshotting) = outcome else {
            return None;
        };
        Some(snapshotting)
    }

    fn unanswered(&self, unanswered: Unanswered) -> emission::Snapshotting {
        emission::Snapshotting::Refused(emission::SourceRefusal {
            repository: self.clone(),
            source_operation: emission::SourceOperation::ReadingMain,
            source_evidence: emission::SourceEvidence::Translator(unanswered.diagnostic()),
        })
    }
}

impl Carried for emission::Publication {
    fn carried(self) -> emission::Emission {
        emission::Emission::Publish(self)
    }

    fn answered(outcome: emission::Outcome) -> Option<emission::Publishing> {
        let emission::Outcome::Publishing(publishing) = outcome else {
            return None;
        };
        Some(publishing)
    }

    fn unanswered(&self, unanswered: Unanswered) -> emission::Publishing {
        emission::Publishing::Refused(emission::PublicationRefusal {
            workspace: self.workspace.clone(),
            publication_operation: emission::PublicationOperation::StagingGeneration,
            publication_evidence: emission::PublicationEvidence::Translator(
                unanswered.diagnostic(),
            ),
        })
    }
}

impl Carried for emission::InspectionRequest {
    fn carried(self) -> emission::Emission {
        emission::Emission::InspectPublication(self)
    }

    fn answered(outcome: emission::Outcome) -> Option<emission::Inspecting> {
        let emission::Outcome::Inspecting(inspecting) = outcome else {
            return None;
        };
        Some(inspecting)
    }

    fn unanswered(&self, unanswered: Unanswered) -> emission::Inspecting {
        emission::Inspecting::Refused(emission::PublicationRefusal {
            workspace: self.workspace.clone(),
            publication_operation: emission::PublicationOperation::InspectingPointer,
            publication_evidence: emission::PublicationEvidence::Translator(
                unanswered.diagnostic(),
            ),
        })
    }
}

impl Carried for emission::CleanupRequest {
    fn carried(self) -> emission::Emission {
        emission::Emission::Clean(self)
    }

    fn answered(outcome: emission::Outcome) -> Option<emission::Cleaning> {
        let emission::Outcome::Cleaning(cleaning) = outcome else {
            return None;
        };
        Some(cleaning)
    }

    fn unanswered(&self, unanswered: Unanswered) -> emission::Cleaning {
        emission::Cleaning::Refused(wire::FileFailure {
            workspace: self.workspace.clone(),
            file_operation: wire::FileOperation::Cleaning,
            file_evidence: wire::FileEvidence::Translator(unanswered.diagnostic()),
        })
    }
}
