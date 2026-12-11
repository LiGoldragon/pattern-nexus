use std::io::Write as _;

use belief_nexus_translator::DeploymentReading;
use signal::{ByteViewable as _, Signalizable as _};

/// Compiles a deployment, the settings a place starts with, from its text on
/// standard input into the Signal the Nexus reads at its first start, written
/// to standard output.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let deployment = std::io::read_to_string(std::io::stdin().lock())?;
    let sets = deployment.deployment_sets()?;
    let signal = sets.signalize().map_err(|error| format!("{error:?}"))?;
    std::io::stdout().lock().write_all(signal.bytes())?;
    Ok(())
}
