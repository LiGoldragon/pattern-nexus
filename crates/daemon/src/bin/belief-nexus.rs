use belief_nexus_daemon::server::NexusRunning;
use belief_nexus_daemon::{DaemonBootstrap, DeploymentFile};
use nexus_serving::{BootstrapReading, NexusBootstrap};

/// The Nexus takes the path of its deployment, the Signal file of the settings
/// its place starts with, as its one argument, and its bootstrap from the pair
/// launcher on standard input. The file is read only when the Matrix holds
/// nothing yet.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args_os().skip(1);
    let (Some(deployment), None) = (arguments.next(), arguments.next()) else {
        return Err("usage: belief-nexus <deployment signal file>".into());
    };
    let bootstrap = {
        let mut input = std::io::stdin().lock();
        let bootstrap = NexusBootstrap::read_bootstrap(&mut input)?;
        drop(input);
        bootstrap
    };
    nix::unistd::close(0)?;
    DaemonBootstrap { nexus: bootstrap, deployment: DeploymentFile(deployment.into()) }.run()
}
