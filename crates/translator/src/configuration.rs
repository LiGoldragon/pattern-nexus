//! The configuration carried by a single emission, validated before execution.

use crate::generated::ConfigurationFault;
use belief_nexus_wire::{Addressing, TranslatorLacking};
use meta_signal_belief_nexus as meta;
use signal_belief_nexus as public;
use translator_serving::ValidTextBudget;

impl From<&str> for ConfigurationFault {
    fn from(message: &str) -> Self {
        Self(message.into())
    }
}

/// The executable named by a validated snapshot. Nothing survives the call.
pub(crate) struct TranslatorConfiguration<'a> {
    pub(crate) git_executable: Option<&'a public::ExecutablePath>,
}

impl<'a> TryFrom<&'a meta::TranslatorConfiguration> for TranslatorConfiguration<'a> {
    type Error = ConfigurationFault;

    fn try_from(snapshot: &'a meta::TranslatorConfiguration) -> Result<Self, Self::Error> {
        if snapshot.configuration_revision.0 < 0 {
            return Err("negative configuration revision".into());
        }
        let mut git_executable = None;
        let mut seen = std::collections::HashSet::new();
        for set in &snapshot.set_vector {
            if !seen.insert(std::mem::discriminant(set)) {
                return Err("duplicate setting in emission snapshot".into());
            }
            match set {
                meta::Set::NexusSocket(_) | meta::Set::MetaNexusSocket(_) => {}
                meta::Set::CallTimeout(value) | meta::Set::TranslatorTransportTimeout(value)
                    if value.0 > 0 => {}
                meta::Set::OutputLimit(value) if value.0 > 0 => {}
                meta::Set::TextBudget(value) if ValidTextBudget::try_from(&translator_serving::TextLimits {
                    node_limit: translator_serving::NodeLimit(value.node_limit.0),
                    depth_limit: translator_serving::DepthLimit(value.depth_limit.0),
                }).is_ok() => {}
                meta::Set::TranslatorFrameCapacity(value)
                    if usize::try_from(value.0).ok().is_some_and(|n| n > 0 && n <= signal::MAXIMUM_SIGNAL_BYTES) => {}
                meta::Set::GitExecutable(value) if !value.0.is_empty() => git_executable = Some(value),
                _ => return Err("invalid setting in emission snapshot".into()),
            }
        }
        let missing = snapshot.set_vector.translator_missing();
        let derived = if missing.is_empty() {
            meta::Readiness::Ready
        } else {
            meta::Readiness::Awaiting(missing.unkeyed_addresses())
        };
        if derived != snapshot.readiness {
            return Err("translator readiness is not derived from its settings".into());
        }
        Ok(Self { git_executable })
    }
}

#[cfg(test)]
pub(crate) use tests::snapshot_for_test;

#[cfg(test)]
mod tests {
    use super::*;

    fn complete_snapshot(revision: i64) -> meta::TranslatorConfiguration {
        meta::TranslatorConfiguration {
            configuration_revision: meta::ConfigurationRevision(revision),
            set_vector: vec![
                meta::Set::NexusSocket(meta::SocketPath("ordinary".into())),
                meta::Set::MetaNexusSocket(meta::SocketPath("meta".into())),
                meta::Set::CallTimeout(meta::Timeout(100)),
                meta::Set::OutputLimit(meta::ByteLimit(1000)),
                meta::Set::TextBudget(meta::Budget {
                    node_limit: meta::NodeLimit(1000),
                    depth_limit: meta::DepthLimit(64),
                }),
                meta::Set::TranslatorFrameCapacity(meta::ByteLimit(1000)),
                meta::Set::TranslatorTransportTimeout(meta::Timeout(100)),
                meta::Set::GitExecutable(public::ExecutablePath("git".into())),
            ],
            readiness: meta::Readiness::Ready,
        }
    }

    #[test]
    fn snapshots_refuse_negative_revisions() {
        assert!(TranslatorConfiguration::try_from(&complete_snapshot(-1)).is_err());
        assert!(TranslatorConfiguration::try_from(&complete_snapshot(0)).is_ok());
    }

    #[test]
    fn snapshot_rejects_duplicate_nexus_owned_and_false_readiness() {
        let mut duplicate = complete_snapshot(1);
        duplicate.set_vector.push(meta::Set::CallTimeout(meta::Timeout(200)));
        assert!(TranslatorConfiguration::try_from(&duplicate).is_err());

        let mut nexus_owned = complete_snapshot(1);
        nexus_owned.set_vector.push(meta::Set::SubscriberCapacity(10));
        assert!(TranslatorConfiguration::try_from(&nexus_owned).is_err());

        let mut false_readiness = complete_snapshot(1);
        false_readiness.set_vector.pop();
        assert!(TranslatorConfiguration::try_from(&false_readiness).is_err());
    }

    pub(crate) fn snapshot_for_test(revision: i64) -> meta::TranslatorConfiguration {
        complete_snapshot(revision)
    }
}
