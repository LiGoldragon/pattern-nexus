//! The Nexus record as 1.4.x stored it: the predecessor of the `belief-nexus` family's current
//! definition, read only to upgrade a store on open, and frozen.
//!
//! Hand-written, as 1.4.5's generated `matrix.rs` declared it. Each type whose archive has not
//! changed since is the current one. The meta contract's `Set`, `ByteLimit` and `Timeout` are its
//! 1.4.0 release's own, so the archive read is the one written.

use crate::matrix::{CleanupMaintenance, EventSequence, MetaPeers, OrdinaryPeers, SubscriberCapacity};
use matrix_engine::{Decision, UpgradeFrom};
use meta_signal_belief_nexus as meta;
use meta_signal_belief_nexus_1_4 as meta_1_4;

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct NexusState {
    pub owner: signal_belief_nexus::Owner,
    pub configuration: Configuration,
    pub cleanup_maintenance_vector: Vec<CleanupMaintenance>,
    pub event_sequence: EventSequence,
}

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct NexusFrameCapacity(pub meta_1_4::ByteLimit);

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct NexusTransportTimeout(pub meta_1_4::Timeout);

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct TranslatorSets(pub Vec<meta_1_4::Set>);

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Configuration {
    pub configuration_revision: meta::ConfigurationRevision,
    pub subscriber_capacity_option: Option<SubscriberCapacity>,
    pub ordinary_peers: OrdinaryPeers,
    pub meta_peers_option: Option<MetaPeers>,
    pub harness_layout_vector: Vec<meta::HarnessLayout>,
    pub placement_default_vector: Vec<meta::PlacementDefault>,
    pub retention_policy: meta::RetentionPolicy,
    pub nexus_frame_capacity_option: Option<NexusFrameCapacity>,
    pub nexus_transport_timeout_option: Option<NexusTransportTimeout>,
    pub translator_sets: TranslatorSets,
}

/// A 1.4.x Nexus record, upgraded: every value it holds is kept but the nine retired settings,
/// and its Git executable, the one of the translator's settings still read, becomes the
/// configuration's own. Every record upgrades.
impl UpgradeFrom<NexusState> for crate::matrix::NexusState {
    type Refusal = std::convert::Infallible;

    fn upgrade_from(predecessor: NexusState) -> Decision<Self, Self::Refusal> {
        let configuration = predecessor.configuration;
        let git_executable_option = configuration.translator_sets.0.into_iter().find_map(|set| match set {
            meta_1_4::Set::GitExecutable(path) => Some(emission_belief_nexus::GitExecutable(signal_belief_nexus::ExecutablePath(path.0))),
            _ => None,
        });
        Decision::Ready(Self {
            owner: predecessor.owner,
            configuration: crate::matrix::Configuration {
                configuration_revision: configuration.configuration_revision,
                subscriber_capacity_option: configuration.subscriber_capacity_option,
                ordinary_peers: configuration.ordinary_peers,
                meta_peers_option: configuration.meta_peers_option,
                harness_layout_vector: configuration.harness_layout_vector,
                placement_default_vector: configuration.placement_default_vector,
                retention_policy: configuration.retention_policy,
                git_executable_option,
            },
            cleanup_maintenance_vector: predecessor.cleanup_maintenance_vector,
            event_sequence: predecessor.event_sequence,
        })
    }
}

/// The source family through 1.5: an owner and a repository snapshot. The old ModuleSource
/// entry and today's ModuleFile have exactly the same four fields and archives; only their
/// name changed. The source selector did not exist in these bytes.
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub owner: signal_belief_nexus::Owner,
    pub source_snapshot: RepositorySnapshot,
}

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct RepositorySnapshot {
    pub repository: signal_belief_nexus::Repository,
    pub source_revision: signal_belief_nexus::SourceRevision,
    pub module_files: Vec<emission_belief_nexus::ModuleFile>,
}

impl UpgradeFrom<Source> for crate::matrix::Source {
    type Refusal = std::convert::Infallible;

    fn upgrade_from(previous: Source) -> Decision<Self, Self::Refusal> {
        let snapshot = previous.source_snapshot;
        Decision::Ready(Self {
            owner: previous.owner,
            source_snapshot: emission_belief_nexus::SourceSnapshot {
                source_state: emission_belief_nexus::SourceState::Repository(signal_belief_nexus::RepositoryState {
                    repository: snapshot.repository,
                    source_revision: snapshot.source_revision,
                }),
                module_file_vector: snapshot.module_files,
            },
        })
    }
}
