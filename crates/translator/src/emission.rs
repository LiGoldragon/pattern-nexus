//! Restoring and doing one emission attempt with the Git its wire value
//! carries.

use crate::generated::ConfigurationFault;
use emission_belief_nexus as emission;
use emission_belief_nexus::{Executing as _, FileEmission};
use signal::{Restorable as _, Signal};
use translator_serving::{EmissionRestoring, TranslatorError};

/// An emission attempt whose revision is not negative and whose executor,
/// the Git it carries, was constructed before the attempt can be done.
pub struct RestoredEmissionAttempt {
    configuration_revision: meta_signal_belief_nexus::ConfigurationRevision,
    emission: emission::Emission,
    executor: FileEmission,
}

impl EmissionRestoring for RestoredEmissionAttempt {
    fn restored(payload: Vec<u8>) -> Result<Self, TranslatorError> {
        let attempt = Signal::<emission::EmissionAttempt>::from(payload)
            .restore()
            .map_err(TranslatorError::Unarchivable)?;
        Self::try_from(attempt).map_err(|fault| TranslatorError::Signal(fault.0))
    }
}

impl TryFrom<emission::EmissionAttempt> for RestoredEmissionAttempt {
    type Error = ConfigurationFault;

    fn try_from(attempt: emission::EmissionAttempt) -> Result<Self, Self::Error> {
        if attempt.configuration_revision.0 < 0 {
            return Err(ConfigurationFault("negative configuration revision".into()));
        }
        let executor = FileEmission::try_from(std::path::PathBuf::from(&attempt.git_executable.0 .0))
            .map_err(ConfigurationFault)?;
        Ok(Self {
            configuration_revision: attempt.configuration_revision,
            emission: attempt.emission,
            executor,
        })
    }
}

/// One validated emission attempt, answered.
pub trait Attempting {
    /// Does the attempt and answers its outcome at the attempt's revision.
    fn attempted(self) -> emission::EmissionAttemptOutcome;
}

impl Attempting for RestoredEmissionAttempt {
    fn attempted(self) -> emission::EmissionAttemptOutcome {
        emission::EmissionAttemptOutcome {
            configuration_revision: self.configuration_revision,
            outcome: self.executor.execute(self.emission),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use meta_signal_belief_nexus as meta;
    use signal::{ByteViewable as _, Signalizable as _};
    use signal_belief_nexus as public;

    fn restored(
        attempt: &emission::EmissionAttempt,
    ) -> Result<RestoredEmissionAttempt, TranslatorError> {
        let signal = attempt.signalize().unwrap();
        RestoredEmissionAttempt::restored(signal.bytes().to_vec())
    }

    fn missing_repository() -> emission::Emission {
        emission::Emission::Snapshot(public::ModuleSource::Repository(public::Repository(public::Path(
            "/definitely/missing".into(),
        ))))
    }

    fn attempt(revision: i64, git: &str) -> emission::EmissionAttempt {
        emission::EmissionAttempt {
            configuration_revision: meta::ConfigurationRevision(revision),
            git_executable: emission::GitExecutable(public::ExecutablePath(git.into())),
            emission: missing_repository(),
        }
    }

    #[test]
    fn emission_outcome_carries_the_attempt_revision() {
        let outcome = restored(&attempt(7, "git")).unwrap().attempted();
        assert_eq!(
            outcome.configuration_revision,
            meta::ConfigurationRevision(7)
        );
        assert!(matches!(
            outcome.outcome,
            emission::Outcome::Snapshotting(emission::Snapshotting::SourceRefusal(refusal))
                if refusal.module_source == public::ModuleSource::Repository(public::Repository(public::Path(
                    "/definitely/missing".into(),
                )))
        ));
    }

    #[test]
    fn an_attempt_that_names_no_git_is_not_restored_or_executed() {
        assert!(restored(&attempt(7, "")).is_err());
    }

    #[test]
    fn an_attempt_at_a_negative_revision_is_not_restored_or_executed() {
        assert!(restored(&attempt(-1, "git")).is_err());
        assert!(restored(&attempt(0, "git")).is_ok());
    }
}
