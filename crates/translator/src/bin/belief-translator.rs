use belief_nexus_translator::BeliefTranslator;
use translator_serving::{BootstrapReading, TranslatorBootstrap, TranslatorServing};

/// The translator takes its bootstrap from the pair launcher on standard
/// input and serves at once. It keeps nothing: the Nexus applies the
/// deployment itself, at its first start.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bootstrap = TranslatorBootstrap::read_standard_input()?;
    match BeliefTranslator::serve(BeliefTranslator, bootstrap)? {}
}
