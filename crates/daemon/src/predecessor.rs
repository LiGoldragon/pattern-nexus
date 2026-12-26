//! The Nexus record as 1.4.x stored it: the predecessor of the `belief-nexus` family's current
//! definition, read only to upgrade a store on open, and frozen.
//!
//! Hand-written, as 1.4.5's generated `matrix.rs` declared it. Each type whose archive has not
//! changed since is the current one.
//!
//! The meta contract 1.4.0's `Set` and the types only it holds (`ByteLimit`, `Timeout`,
//! `NodeLimit`, `DepthLimit`, `Budget`, `SocketPath`), and the ordinary contract 0.8.0's
//! `ExecutablePath`, are frozen here as they stood, with the derive they had: the daemon no
//! longer depends on those contracts, which pinned a signal that cannot share a graph with the
//! one it builds on. Their archive is the one 1.4.x wrote; `tests::frozen_set_archives_as_1_4_0_did`
//! pins every variant's bytes, written by the 1.4.0 crates themselves. The engine's schema
//! identity of the record is a label hash and not derived from these types: it stays in `store.rs`
//! (`belief-nexus-1`, family `belief-nexus`, table `belief_nexus_1`).

use crate::matrix::{CleanupMaintenance, EventSequence, MetaPeers, OrdinaryPeers, SubscriberCapacity};
use matrix_engine::{Decision, UpgradeFrom};
use meta_signal_belief_nexus as meta;

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timeout(pub i64);

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ByteLimit(pub i64);

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeLimit(pub i64);

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DepthLimit(pub i64);

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Budget {
    pub node_limit: NodeLimit,
    pub depth_limit: DepthLimit,
}

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SocketPath(pub String);

/// The ordinary contract 0.8.0's executable path, the type of the Git a 1.4.x translator ran.
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ExecutablePath(pub String);

/// The meta contract 1.4.0's setting, each variant in its order. The Nexus record held the
/// translator's: those the Nexus then applied to the translator, `GitExecutable` among them.
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Set {
    SubscriberCapacity(i64),
    Peer(translator::PeerBinding),
    RemovePeer(translator::PeerId),
    MetaPeers(signal_belief_nexus::PeerList),
    HarnessLayout(meta::HarnessLayout),
    PlacementDefault(meta::PlacementDefault),
    GenerationRetention(meta::RetentionPolicy),
    NexusFrameCapacity(ByteLimit),
    NexusTransportTimeout(Timeout),
    NexusSocket(SocketPath),
    MetaNexusSocket(SocketPath),
    CallTimeout(Timeout),
    OutputLimit(ByteLimit),
    TextBudget(Budget),
    TranslatorFrameCapacity(ByteLimit),
    TranslatorTransportTimeout(Timeout),
    GitExecutable(ExecutablePath),
}

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct NexusState {
    pub owner: signal_belief_nexus::Owner,
    pub configuration: Configuration,
    pub cleanup_maintenance_vector: Vec<CleanupMaintenance>,
    pub event_sequence: EventSequence,
}

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct NexusFrameCapacity(pub ByteLimit);

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct NexusTransportTimeout(pub Timeout);

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct TranslatorSets(pub Vec<Set>);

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
            Set::GitExecutable(path) => Some(emission_belief_nexus::GitExecutable(signal_belief_nexus::ExecutablePath(path.0))),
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
                source_state: emission_belief_nexus::SourceState::RepositoryState(signal_belief_nexus::RepositoryState {
                    repository: snapshot.repository,
                    source_revision: snapshot.source_revision,
                }),
                module_file_vector: snapshot.module_files,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use signal_belief_nexus as wire;

    fn binding(id: &str, user: i64, process: i64) -> translator::PeerBinding {
        translator::PeerBinding {
            peer_id: translator::PeerId(id.into()),
            peer_identity: translator::PeerIdentity { user_id: translator::UserId(user), process_id: translator::ProcessId(process) },
        }
    }

    /// Every variant of the 1.4.0 `Set`, the very values the 1.4.0 crates serialized into
    /// `tests/fixtures/set-1.4.0.hex` (written by a 1.4.0 build from the same list).
    fn every_set() -> Vec<Set> {
        let layout = meta::Layout {
            owned_root: meta::OwnedRoot(wire::RelativePath(".belief".into())),
            generations_directory: meta::GenerationsDirectory(wire::RelativePath("generations".into())),
            current_link: meta::CurrentLink(wire::RelativePath("current".into())),
            settings_file: meta::SettingsFile(wire::RelativePath(".codex/config.toml".into())),
            instructions_setting: meta::InstructionsSetting("model_instructions_file".into()),
            instructions_file: meta::InstructionsFile(wire::RelativePath("instructions.md".into())),
            skills_directory: meta::SkillsDirectory(wire::RelativePath(".agents/skills".into())),
        };
        vec![
            Set::SubscriberCapacity(0x1122_3344_5566_7788),
            Set::Peer(binding("peer-one", 1000, 4242)),
            Set::RemovePeer(translator::PeerId("peer-gone".into())),
            Set::MetaPeers(wire::PeerList(vec![binding("meta-peer", 1001, 77)])),
            Set::HarnessLayout(meta::HarnessLayout { harness: wire::Harness::Codex, layout }),
            Set::PlacementDefault(meta::PlacementDefault { kind: wire::Kind::Vision, placement: wire::Placement::Skills }),
            Set::GenerationRetention(meta::RetentionPolicy::KeepPrevious(meta::PositiveInteger(2))),
            Set::NexusFrameCapacity(ByteLimit(0x0102_0304_0506_0708)),
            Set::NexusTransportTimeout(Timeout(0x1112_1314_1516_1718)),
            Set::NexusSocket(SocketPath("/run/example/belief.sock".into())),
            Set::MetaNexusSocket(SocketPath("/run/example/belief-meta.sock".into())),
            Set::CallTimeout(Timeout(0x2122_2324_2526_2728)),
            Set::OutputLimit(ByteLimit(0x3132_3334_3536_3738)),
            Set::TextBudget(Budget { node_limit: NodeLimit(0x4142_4344_4546_4748), depth_limit: DepthLimit(0x5152_5354_5556_5758) }),
            Set::TranslatorFrameCapacity(ByteLimit(0x6162_6364_6566_6768)),
            Set::TranslatorTransportTimeout(Timeout(0x7172_7374_7576_7778)),
            Set::GitExecutable(ExecutablePath("/example/bin/git".into())),
        ]
    }

    fn hexadecimal(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn bytes_of(hexadecimal: &str) -> Vec<u8> {
        (0..hexadecimal.len()).step_by(2).map(|at| u8::from_str_radix(&hexadecimal[at..at + 2], 16).unwrap()).collect()
    }

    /// The archive of every variant is the 1.4.0 contract's own: the fixture is its bytes, and the
    /// archived enum is the 58 bytes it measured. These frozen types write the same bytes and read
    /// them back.
    #[test]
    fn frozen_set_archives_as_1_4_0_did() {
        let fixture = include_str!("../tests/fixtures/set-1.4.0.hex").trim();
        let written = rkyv::to_bytes::<rkyv::rancor::Error>(&every_set()).unwrap();
        assert_eq!(hexadecimal(&written), fixture, "the frozen Set no longer archives as 1.4.0's did");
        let read = rkyv::from_bytes::<Vec<Set>, rkyv::rancor::Error>(&bytes_of(fixture)).unwrap();
        assert_eq!(read, every_set());
        assert_eq!(std::mem::size_of::<ArchivedSet>(), 58, "1.4.0's archived Set measured 58 bytes");
    }
}
