//! The Belief Nexus's translator as the serving every translator shares
//! (`translator-serving`) runs it: the bodies it writes for its public,
//! meta and emission lanes.
//!
//! The translator keeps nothing. Every setting is the Nexus's, kept in its
//! Matrix; the Nexus applies its deployment itself at its first start, and a
//! value a call needs reaches the translator inside the emission that makes it.

use belief_nexus_wire::{meta_call, public_call, BeliefNexus};
use emission_belief_nexus as emission;
use meta_signal_belief_nexus as meta;
use shared_translator::Caller;
use signal_belief_nexus as public;
use translator_serving::{EmissionAnswering, MetaTranslating, NexusFailure, PublicTranslating, Translator};

use crate::emission::{Attempting, RestoredEmissionAttempt};

/// The translator of one place, which keeps nothing of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BeliefTranslator;

impl Translator for BeliefTranslator {
    type Component = BeliefNexus;
}

impl PublicTranslating for BeliefTranslator {
    type PublicInput = public::Input;
    type PublicOutput = public::Output;
    type PublicCall = public_call::Input;
    type PublicResponse = public_call::Output;

    fn public_call(caller: Caller, input: public::Input) -> public_call::Input {
        public_call::Input::Call(public_call::Call_Data { caller, query: input })
    }

    fn public_answered(response: public_call::Output) -> Result<public::Output, NexusFailure> {
        match response {
            public_call::Output::Answered(output) => Ok(output),
            public_call::Output::Failed(message) => Err(NexusFailure(message)),
        }
    }
}

impl MetaTranslating for BeliefTranslator {
    type MetaInput = meta::Input;
    type MetaOutput = meta::Output;
    type MetaCall = meta_call::Input;
    type MetaResponse = meta_call::Output;

    fn meta_call(caller: Caller, input: meta::Input) -> meta_call::Input {
        meta_call::Input::Call(meta_call::Call_Data { caller, query: input })
    }

    fn meta_answered(response: meta_call::Output) -> Result<meta::Output, NexusFailure> {
        match response {
            meta_call::Output::Answered(output) => Ok(output),
            meta_call::Output::Failed(message) => Err(NexusFailure(message)),
        }
    }
}

impl EmissionAnswering for BeliefTranslator {
    type Emission = RestoredEmissionAttempt;
    type Outcome = emission::EmissionAttemptOutcome;

    /// The restored attempt carries the validated settings it is done under.
    fn emitted(
        &self,
        attempt: RestoredEmissionAttempt,
    ) -> Result<emission::EmissionAttemptOutcome, nexus::Unobserved> {
        Ok(attempt.attempted())
    }
}
