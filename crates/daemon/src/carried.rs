//! How the Nexus carries an emission to its translator: the emission's
//! variant of the `Emission` sent, its own outcome taken out of the
//! `Outcome` answered. An unobserved emission is not a domain refusal.
//!
//! What each emission does is the translator's, one function each
//! (`Emittable` in `emission-belief-nexus`); this is the Nexus's end of the
//! same emissions.

use crate::{Daemon, EmissionPort, MemoryStore};
use emission_belief_nexus as emission;
use emission_belief_nexus::Emitted;
use nexus::Unobserved;
use signal_belief_nexus as wire;

/// One emission as the Nexus carries it over the emission lane.
pub trait Carried: Emitted {
    /// The emission's own variant of what is sent.
    fn carried(self) -> emission::Emission;
    /// The emission's own outcome, when the answer is it.
    fn answered(outcome: emission::Outcome) -> Option<Self::Outcome>;
}

impl Carried for wire::ModuleSource {
    fn carried(self) -> emission::Emission {
        emission::Emission::Snapshot(self)
    }

    fn answered(outcome: emission::Outcome) -> Option<emission::Snapshotting> {
        let emission::Outcome::Snapshotting(snapshotting) = outcome else {
            return None;
        };
        Some(snapshotting)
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
}

/// A Daemon that carries its emissions to its translator.
pub(crate) trait EffectEmitting {
    /// One emission carried to the translator under the configuration as it
    /// stands, answered by its own outcome, or left unobserved when the
    /// translator did not answer it under that configuration.
    fn emit_effect<Effect: Carried>(
        &mut self,
        effect: Effect,
    ) -> Result<Effect::Outcome, Unobserved>;
}

impl<E: EmissionPort, M: MemoryStore> EffectEmitting for Daemon<E, M> {
    fn emit_effect<Effect: Carried>(
        &mut self,
        effect: Effect,
    ) -> Result<Effect::Outcome, Unobserved> {
        let revision = self.memory.configuration.configuration_revision;
        // With no Git to run, nothing is submitted.
        let Some(git_executable) = self.memory.configuration.git_executable_option.clone() else {
            return Err(Unobserved::Unsubmitted);
        };
        let attempt = emission::EmissionAttempt {
            configuration_revision: revision,
            git_executable,
            emission: effect.carried(),
        };
        let attempted = self.effects.emit(attempt)?;
        if attempted.configuration_revision != revision {
            return Err(Unobserved::Unanswered);
        }
        Effect::answered(attempted.outcome).ok_or(Unobserved::Unanswered)
    }
}
