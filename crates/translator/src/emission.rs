//! Restoring and doing one emission attempt under the translator settings its
//! wire value carries.

use crate::configuration::{Following as _, SettingsReading as _, TranslatorConfiguration};
use crate::generated::ConfigurationFault;
use emission_belief_nexus as emission;
use emission_belief_nexus::{Executing as _, FileEmission};
use signal::{Restorable as _, Signal};
use translator_serving::{EmissionRestoring, TranslatorError};

/// An emission attempt whose wire snapshot was coherent and whose configured
/// executor was constructed before the attempt can be done.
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
        let configuration = TranslatorConfiguration::try_from(&attempt.translator_configuration)?;
        if configuration.revision() != Some(&attempt.configuration_revision) {
            return Err(ConfigurationFault(
                "emission attempt revision does not match its snapshot".into(),
            ));
        }
        let git = configuration.git_executable().ok_or_else(|| {
            ConfigurationFault("emission attempt is awaiting Git executable".into())
        })?;
        let executor =
            FileEmission::try_from(std::path::PathBuf::from(git)).map_err(ConfigurationFault)?;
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
    use crate::configuration::snapshot_for_test;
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
        emission::Emission::Snapshot(public::Repository(public::RepositoryPath(
            "/definitely/missing".into(),
        )))
    }

    #[test]
    fn emission_outcome_carries_the_attempt_revision() {
        let attempt = emission::EmissionAttempt {
            configuration_revision: meta::ConfigurationRevision(7),
            translator_configuration: snapshot_for_test(7),
            emission: missing_repository(),
        };
        let outcome = restored(&attempt).unwrap().attempted();
        assert_eq!(
            outcome.configuration_revision,
            meta::ConfigurationRevision(7)
        );
        assert!(matches!(
            outcome.outcome,
            emission::Outcome::Snapshotting(emission::Snapshotting::Refused(_))
        ));
    }

    #[test]
    fn an_attempt_whose_settings_are_not_its_revision_is_not_restored_or_executed() {
        let attempt = emission::EmissionAttempt {
            configuration_revision: meta::ConfigurationRevision(8),
            translator_configuration: snapshot_for_test(7),
            emission: missing_repository(),
        };
        assert!(restored(&attempt).is_err());
    }
}
