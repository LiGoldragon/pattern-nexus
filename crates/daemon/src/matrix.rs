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
pub struct Source {
    pub owner: signal_belief_nexus::Owner,
    pub source_snapshot: emission_belief_nexus::SourceSnapshot,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct WorkspaceState {
    pub owner: signal_belief_nexus::Owner,
    pub furnish_request: signal_belief_nexus::FurnishRequest,
    pub configuration_revision: meta_signal_belief_nexus::ConfigurationRevision,
    pub layout: meta_signal_belief_nexus::Layout,
    pub placement_default_vector: alloc::vec::Vec<
        meta_signal_belief_nexus::PlacementDefault,
    >,
    pub retention_policy: meta_signal_belief_nexus::RetentionPolicy,
    pub furnished_workspace_option: core::option::Option<
        signal_belief_nexus::FurnishedWorkspace,
    >,
    pub successful_generation_vector: alloc::vec::Vec<SuccessfulGeneration>,
    pub repository_state_vector: alloc::vec::Vec<signal_belief_nexus::RepositoryState>,
    pub publication_option: core::option::Option<emission_belief_nexus::Publication>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct NexusState {
    pub owner: signal_belief_nexus::Owner,
    pub configuration: Configuration,
    pub cleanup_maintenance_vector: alloc::vec::Vec<CleanupMaintenance>,
    pub event_sequence: EventSequence,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct EventSequence(pub i64);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct SubscriberCapacity(pub i64);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct OrdinaryPeers(pub signal_belief_nexus::PeerList);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct MetaPeers(pub signal_belief_nexus::PeerList);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct NexusFrameCapacity(pub meta_signal_belief_nexus::ByteLimit);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct NexusTransportTimeout(pub meta_signal_belief_nexus::Timeout);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct TranslatorSets(pub alloc::vec::Vec<meta_signal_belief_nexus::Set>);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Configuration {
    pub configuration_revision: meta_signal_belief_nexus::ConfigurationRevision,
    pub subscriber_capacity_option: core::option::Option<SubscriberCapacity>,
    pub ordinary_peers: OrdinaryPeers,
    pub meta_peers_option: core::option::Option<MetaPeers>,
    pub harness_layout_vector: alloc::vec::Vec<meta_signal_belief_nexus::HarnessLayout>,
    pub placement_default_vector: alloc::vec::Vec<
        meta_signal_belief_nexus::PlacementDefault,
    >,
    pub retention_policy: meta_signal_belief_nexus::RetentionPolicy,
    pub nexus_frame_capacity_option: core::option::Option<NexusFrameCapacity>,
    pub nexus_transport_timeout_option: core::option::Option<NexusTransportTimeout>,
    pub translator_sets: TranslatorSets,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct SuccessfulGeneration {
    pub generation_id: signal_belief_nexus::GenerationId,
    pub publication_revision: signal_belief_nexus::PublicationRevision,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct CleanupMaintenance {
    pub workspace: signal_belief_nexus::Workspace,
    pub generation_id: signal_belief_nexus::GenerationId,
    pub publication_revision: signal_belief_nexus::PublicationRevision,
}
