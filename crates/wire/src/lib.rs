//! The Belief Nexus's own wire: its call contracts and its name. The exchange
//! layer, the lanes and the admission they share are every Nexus's, in
//! `nexus-exchange`, and the bootstrap a Nexus starts with is every Nexus's,
//! in `nexus-serving`.
//!
//! The query of every exchange is a Call with its Caller: `public_call::Input`
//! on the public socket and `meta_call::Input` on the meta socket, each
//! greeting with the digest of its own authored source. The kinds declared in
//! `ethos/` are generated into `src/generated/` by ethos-zero; the flake's
//! check refuses a committed generation that differs from what the source
//! generates.

pub mod exchange;
// A meta Call carries the meta query whole, beside a restore that carries
// nothing: the generated enum is as large as its query.
#[allow(clippy::large_enum_variant)]
#[rustfmt::skip]
#[path = "generated/meta_call.rs"]
pub mod meta_call;
#[rustfmt::skip]
#[path = "generated/public_call.rs"]
pub mod public_call;

pub use nexus_exchange::ValidAdmission;

use meta_signal_belief_nexus as meta;
use nexus_exchange::{ComponentName, ComponentTitle, Named, SocketNaming};

/// The Belief Nexus, which its sockets and its memory file are named after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeliefNexus;

impl Named for BeliefNexus {
    fn name() -> ComponentName {
        ComponentName("belief".into())
    }

    fn title() -> ComponentTitle {
        ComponentTitle("Belief Nexus".into())
    }
}

/// What the Belief Nexus's place names: its sockets and its memory file.
pub trait PlaceNaming {
    /// `belief.sock` and `belief-meta.sock` are the Nexus's own;
    /// `belief-translator.sock` and `belief-meta-translator.sock` its
    /// translator's.
    fn socket_names() -> nexus_exchange::SocketNames;

    /// The Belief Nexus's Matrix file in its place's state directory: `belief.matrix`.
    fn memory_file() -> nexus_exchange::MemoryFile;
}

impl PlaceNaming for BeliefNexus {
    fn socket_names() -> nexus_exchange::SocketNames {
        BeliefNexus::name().socket_names()
    }

    fn memory_file() -> nexus_exchange::MemoryFile {
        nexus_exchange::MemoryFile(format!("{}.matrix", BeliefNexus::name().0))
    }
}

/// What a setting says of itself: its name, its address and its keeper.
pub trait Setting {
    /// The name of the setting this set changes.
    fn name(&self) -> meta::SettingName;

    /// The name of the setting this set changes, with its key where it has one.
    fn address(&self) -> meta::SettingAddress;

    /// Which of the two keeps the setting: the translator or the Nexus.
    fn keeper(&self) -> meta::Keeper;
}

impl Setting for meta::Set {
    fn name(&self) -> meta::SettingName {
        match self {
            meta::Set::SubscriberCapacity(_) => meta::SettingName::SubscriberCapacity,
            meta::Set::Peer(_) | meta::Set::RemovePeer(_) => meta::SettingName::OrdinaryPeers,
            meta::Set::MetaPeers(_) => meta::SettingName::MetaPeers,
            meta::Set::HarnessLayout(_) => meta::SettingName::HarnessLayouts,
            meta::Set::PlacementDefault(_) => meta::SettingName::PlacementDefaults,
            meta::Set::GenerationRetention(_) => meta::SettingName::GenerationRetention,
            meta::Set::NexusFrameCapacity(_) => meta::SettingName::NexusFrameCapacity,
            meta::Set::NexusTransportTimeout(_) => meta::SettingName::NexusTransportTimeout,
            meta::Set::NexusSocket(_) => meta::SettingName::NexusSocket,
            meta::Set::MetaNexusSocket(_) => meta::SettingName::MetaNexusSocket,
            meta::Set::CallTimeout(_) => meta::SettingName::CallTimeout,
            meta::Set::OutputLimit(_) => meta::SettingName::OutputLimit,
            meta::Set::TextBudget(_) => meta::SettingName::TextBudget,
            meta::Set::TranslatorFrameCapacity(_) => meta::SettingName::TranslatorFrameCapacity,
            meta::Set::TranslatorTransportTimeout(_) => meta::SettingName::TranslatorTransportTimeout,
            meta::Set::GitExecutable(_) => meta::SettingName::GitExecutable,
        }
    }

    fn address(&self) -> meta::SettingAddress {
        let setting_key_option = match self {
            meta::Set::HarnessLayout(value) => Some(meta::SettingKey::Harness(value.harness.clone())),
            meta::Set::PlacementDefault(value) => Some(meta::SettingKey::Kind(value.kind.clone())),
            _ => None,
        };
        meta::SettingAddress { setting_name: self.name(), setting_key_option }
    }

    fn keeper(&self) -> meta::Keeper {
        match self {
            meta::Set::NexusSocket(_)
            | meta::Set::MetaNexusSocket(_)
            | meta::Set::CallTimeout(_)
            | meta::Set::OutputLimit(_)
            | meta::Set::TextBudget(_)
            | meta::Set::TranslatorFrameCapacity(_)
            | meta::Set::TranslatorTransportTimeout(_)
            | meta::Set::GitExecutable(_) => meta::Keeper::Translator,
            _ => meta::Keeper::Nexus,
        }
    }
}

/// What a list of setting names becomes as addresses.
pub trait Addressing {
    /// The addresses of these settings, none of them keyed.
    fn unkeyed_addresses(self) -> Vec<meta::SettingAddress>;
}

impl Addressing for Vec<meta::SettingName> {
    fn unkeyed_addresses(self) -> Vec<meta::SettingAddress> {
        self.into_iter()
            .map(|setting_name| meta::SettingAddress { setting_name, setting_key_option: None })
            .collect()
    }
}

/// Sets read for the settings the translator needs before it is ready.
pub trait TranslatorLacking {
    /// The translator settings that none of these sets gives, in their declared order.
    fn translator_missing(&self) -> Vec<meta::SettingName>;
}

impl TranslatorLacking for [meta::Set] {
    fn translator_missing(&self) -> Vec<meta::SettingName> {
        let required = [
            meta::SettingName::NexusSocket,
            meta::SettingName::MetaNexusSocket,
            meta::SettingName::CallTimeout,
            meta::SettingName::OutputLimit,
            meta::SettingName::TextBudget,
            meta::SettingName::TranslatorFrameCapacity,
            meta::SettingName::TranslatorTransportTimeout,
            meta::SettingName::GitExecutable,
        ];
        required
            .into_iter()
            .filter(|name| !self.iter().any(|set| set.keeper() == meta::Keeper::Translator && set.name() == *name))
            .collect()
    }
}
