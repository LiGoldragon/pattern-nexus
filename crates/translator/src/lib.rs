//! The Belief Nexus's translator: the settings an emission carries, checked
//! whole, and the external effects it does for the Nexus; the bodies it
//! writes for the serving every translator shares (`translator-serving`);
//! its CLIs on the client end (`translator-client`); and the tool that
//! compiles a deployment's text into the Signal file the Nexus reads at its
//! first start (`belief-compile-deployment`). The translator keeps nothing.
//!
//! The kinds declared in `ethos/translator.ethos` are generated into
//! `src/generated/translator.rs` by ethos-zero; the flake's check refuses a
//! committed generation that differs from what the source generates.

mod configuration;
pub mod emission;
#[rustfmt::skip]
#[path = "generated/translator.rs"]
pub mod generated;
pub mod server;

pub use server::BeliefTranslator;

/// A deployment text read for the settings a place starts with.
pub trait DeploymentReading {
    /// The settings the place starts with, as its deployment names them: one
    /// datom, a vector of the meta contract's `Set`, read whole within
    /// Signal's own bounds.
    fn deployment_sets(&self) -> Result<Vec<meta_signal_belief_nexus::Set>, String>;
}

impl DeploymentReading for str {
    fn deployment_sets(&self) -> Result<Vec<meta_signal_belief_nexus::Set>, String> {
        use translator_serving::Budgeting;
        shared_translator::decode::<Vec<meta_signal_belief_nexus::Set>>(
            self,
            &mut translator_serving::ValidTextBudget::MAXIMUM.budget(),
        )
        .map_err(|error| format!("{error:?}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use meta_signal_belief_nexus as meta;
    use signal_belief_nexus as public;

    #[test]
    fn the_deployment_names_eighteen_settings_each_once() {
        let sets = include_str!("../deployment.datom").deployment_sets().expect("the deployment reads");
        assert_eq!(sets.len(), 18, "{sets:?}");
        assert_eq!(sets[0], meta::Set::SubscriberCapacity(64));
        assert!(sets.contains(&meta::Set::PlacementDefault(meta::PlacementDefault {
            kind: public::Kind::Vision,
            placement: public::Placement::Skills,
        })));
        assert!(sets.iter().any(|set| matches!(
            set,
            meta::Set::HarnessLayout(meta::HarnessLayout { harness: public::Harness::Claude, layout })
                if layout.instructions_setting.0 == "unused-for-claude"
                    && layout.skills_directory.0 .0 == ".claude/skills"
        )));
        assert_eq!(
            sets.last(),
            Some(&meta::Set::GitExecutable(public::ExecutablePath("@git@".into())))
        );
    }

    #[test]
    fn a_deployment_that_is_not_a_vector_of_settings_is_refused() {
        assert!("SubscriberCapacity.64".deployment_sets().is_err());
        assert!("[ NotASetting.1 ]".deployment_sets().is_err());
    }
}
