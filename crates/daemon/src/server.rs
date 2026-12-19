//! The Belief Nexus's sockets, served by the serving every Nexus shares
//! (`nexus-serving`).
//!
//! The meta socket answers the paired translator, each exchange once, its
//! connections served on the runtime as the public socket's are; the public
//! socket answers the paired translator and every direct peer,
//! each exchange attempted on the state the [`Belief`] actor owns and
//! answered once, or for a Subscribe with the stream of the owner's
//! furnishings. Each external effect goes to the translator on the emission
//! lane. Watching the repositories stays the Nexus's own: a thread waits on
//! the kernel's word that a main may have moved, and asks the actor to
//! observe them once ([`crate::watch`]).

use crate::watch::{RepositoryWatch, WatchOpening, Watching};
use crate::{
    Answering, BeliefMatrix, Daemon, DaemonBootstrap, DeploymentSource, EmissionPort, Event, FileStarting, Frame, OwnerGranting,
    PublicCall, RepositoryObserving, Subscribing, Subscription,
};
use belief_nexus_wire::{meta_call, public_call, BeliefNexus, ValidAdmission};
use emission_belief_nexus as emission;
use nexus_serving::{
    ConnectionServing, EmissionLane, Emitting, Listeners, Listening, MetaAnswering, MetaServing,
    PeerAdmitting, PublicServing, Reply, SubscriptionClosing, TransportBounded,
};
use signal_belief_nexus as wire;
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

/// The Belief Nexus's four socket paths in its place.
pub type SocketPaths = nexus_serving::SocketPaths<BeliefNexus>;

/// One public connection, served with the Dispatcher's bodies.
pub type PublicConnection = nexus_serving::PublicConnection<Dispatcher>;

/// The emission lane to the paired translator. A failed exchange is unobserved,
/// not a refusal by the requested filesystem or Git operation.
pub struct SocketEmission {
    lane: EmissionLane,
    admission: ValidAdmission,
}

/// An emission lane opened over the Nexus's sockets.
pub trait EmissionOpening {
    /// The lane to the paired translator's socket, under the bootstrap's admission.
    fn new(paths: &SocketPaths, admission: ValidAdmission) -> Self;
}

impl EmissionOpening for SocketEmission {
    fn new(paths: &SocketPaths, admission: ValidAdmission) -> Self {
        Self {
            lane: EmissionLane::from(paths.translator.clone()),
            admission,
        }
    }
}

impl EmissionPort for SocketEmission {
    fn emit(&mut self, attempt: emission::EmissionAttempt) -> Result<emission::EmissionAttemptOutcome, nexus::Unobserved> {
        self.lane.emit(
            &attempt,
            self.admission.deadline,
            self.admission.frame_capacity,
        )
    }
}

/// Who a public connection was admitted as: the paired translator, which
/// carries a Caller of the Nexus's login, or a direct peer, whose declared
/// Caller must be the connection's own and whose owner is its configured
/// binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublicAuthority {
    Translator,
    Direct,
}

/// Who an exchange is answered for: the authority its connection was
/// admitted under, and the Caller the call carries.
pub type PublicGrant = (PublicAuthority, translator::Caller);

/// A subscription opened, with the announcements of every event recorded
/// from then on, or the refusal it is answered with once.
type OpenedSubscription = Result<(Subscription, tokio::sync::watch::Receiver<i64>), wire::Output>;

/// The public socket admits every peer: whether a direct peer is a
/// configured one is decided for each exchange, and an unconfigured one is
/// answered `Refused.NotAuthorized`.
pub struct Admitting;

impl PeerAdmitting for Admitting {
    type Authority = PublicAuthority;

    fn translator() -> PublicAuthority {
        PublicAuthority::Translator
    }

    fn peer(&self, _caller: &translator::Caller) -> PublicAuthority {
        PublicAuthority::Direct
    }
}

/// The transport the public socket is served within: the bootstrap's
/// admission deadline and frame capacity, as every Belief socket is.
pub struct Transport {
    admission: ValidAdmission,
}

impl TransportBounded for Transport {
    fn transport_timeout(&self) -> Duration {
        self.admission.deadline
    }

    fn frame_capacity(&self) -> signal::FrameCapacity {
        signal::FrameCapacity::from(self.admission.frame_capacity)
    }
}

/// The Nexus's state, owned by one actor: every input is one message,
/// handled one at a time. An attempt that emits waits for the translator in
/// place, so its worker is handed back to the runtime meanwhile.
#[derive(kameo::Actor)]
pub struct Belief {
    daemon: Daemon<SocketEmission, BeliefMatrix>,
    watch: Arc<RepositoryWatch>,
}

/// An actor that finds the owner a public connection acts as.
trait OwnerFinding {
    /// The owner the caller is admitted as under the authority, if it is admitted.
    fn owner(
        &self,
        authority: PublicAuthority,
        caller: &translator::Caller,
    ) -> Option<wire::Owner>;
}

impl OwnerFinding for Belief {
    fn owner(
        &self,
        authority: PublicAuthority,
        caller: &translator::Caller,
    ) -> Option<wire::Owner> {
        match authority {
            PublicAuthority::Translator => self.daemon.login_owner(caller),
            PublicAuthority::Direct => self.daemon.direct_owner(caller),
        }
    }
}

/// An actor that answers the messages the serving sends it.
trait MessageAnswering {
    /// Answers one public input other than Subscribe for its owner.
    fn attempt(
        &mut self,
        authority: PublicAuthority,
        call: PublicCall,
    ) -> Result<wire::Output, Infallible>;

    /// Opens a subscription for its owner, with the announcements of every
    /// event recorded from now on.
    fn open_subscription(
        &mut self,
        authority: PublicAuthority,
        call: PublicCall,
    ) -> Result<OpenedSubscription, Infallible>;

    /// The events recorded for a subscription since it last drained, or
    /// `None` once it is closed.
    fn drain_events(&mut self, id: i64) -> Result<Option<Vec<Event>>, Infallible>;

    /// A subscription's stream was dropped.
    fn release_subscription(&mut self, id: i64);

    /// Answers one meta exchange.
    fn answer_meta(&mut self, input: meta_call::Input) -> Result<meta_call::Output, Infallible>;

    /// Observes every registered repository once: a main may have moved.
    fn observe_repositories(&mut self);
}

#[kameo::messages]
impl MessageAnswering for Belief {
    #[message]
    fn attempt(
        &mut self,
        authority: PublicAuthority,
        call: PublicCall,
    ) -> Result<wire::Output, Infallible> {
        let Some(owner) = self.owner(authority, &call.caller) else {
            return Ok(wire::Output::Refused(wire::Refusal::NotAuthorized(
                call.caller,
            )));
        };
        let output = tokio::task::block_in_place(|| self.daemon.handle_as(call, owner));
        if let wire::Output::Registered(wire::ModuleSource::Repository(path)) = &output {
            self.watch.watch(&wire::Repository(path.clone()));
        }
        Ok(output)
    }

    #[message]
    fn open_subscription(
        &mut self,
        authority: PublicAuthority,
        call: PublicCall,
    ) -> Result<OpenedSubscription, Infallible> {
        let Some(owner) = self.owner(authority, &call.caller) else {
            return Ok(Err(wire::Output::Refused(wire::Refusal::NotAuthorized(
                call.caller,
            ))));
        };
        let announced = self.daemon.announcements();
        Ok(tokio::task::block_in_place(|| {
            self.daemon
                .open_subscription_as(call, owner)
                .map(|subscription| (subscription, announced))
        }))
    }

    #[message]
    fn drain_events(&mut self, id: i64) -> Result<Option<Vec<Event>>, Infallible> {
        Ok(self.daemon.drain(id))
    }

    #[message]
    fn release_subscription(&mut self, id: i64) {
        self.daemon.unsubscribe(id);
    }

    #[message]
    fn answer_meta(&mut self, input: meta_call::Input) -> Result<meta_call::Output, Infallible> {
        Ok(tokio::task::block_in_place(|| {
            self.daemon.meta_transport(input)
        }))
    }

    #[message]
    fn observe_repositories(&mut self) {
        tokio::task::block_in_place(|| {
            self.daemon.observe_repositories();
        });
    }
}

/// A subscription's place among the Nexus's subscribers, given back when its
/// stream is dropped, however the subscription ended.
struct SubscriptionLease {
    belief: kameo::actor::ActorRef<Belief>,
    id: i64,
}

impl Drop for SubscriptionLease {
    fn drop(&mut self) {
        let _ = self
            .belief
            .tell(ReleaseSubscription { id: self.id })
            .try_send();
    }
}

/// A subscription opened, to be streamed to its owner.
trait SubscriptionStreaming {
    /// The stream of one subscription: its opening frame, then each event
    /// recorded for it, drained when an event is announced.
    fn stream(
        self,
        belief: kameo::actor::ActorRef<Belief>,
        announced: tokio::sync::watch::Receiver<i64>,
    ) -> signal::Stream<wire::Workspaces, wire::Furnishing>;
}

impl SubscriptionStreaming for Subscription {
    fn stream(
        self,
        belief: kameo::actor::ActorRef<Belief>,
        announced: tokio::sync::watch::Receiver<i64>,
    ) -> signal::Stream<wire::Workspaces, wire::Furnishing> {
        use futures_util::StreamExt;
        let lease = SubscriptionLease {
            belief,
            id: self.id,
        };
        let opened = futures_util::stream::once(std::future::ready(self.initial.frame));
        let changes = futures_util::stream::unfold(
            (lease, announced, std::collections::VecDeque::<Frame>::new()),
            |(lease, mut announced, mut pending)| async move {
                loop {
                    if let Some(frame) = pending.pop_front() {
                        return Some((frame, (lease, announced, pending)));
                    }
                    announced.changed().await.ok()?;
                    let events = lease
                        .belief
                        .ask(DrainEvents { id: lease.id })
                        .await
                        .ok()??;
                    pending.extend(events.into_iter().map(|event| event.frame));
                }
            },
        );
        let frames: std::pin::Pin<Box<dyn futures_util::Stream<Item = Frame> + Send>> =
            Box::pin(opened.chain(changes));
        signal::Stream::from(frames)
    }
}

/// The public socket's bodies: every exchange is a Call carrying its Caller,
/// admitted under the connection's authority, and attempted on the state the
/// [`Belief`] actor owns.
#[derive(Clone)]
pub struct Dispatcher {
    belief: kameo::actor::ActorRef<Belief>,
    transport: Arc<Transport>,
}

/// A dispatcher whose actor can end under it.
trait Ending {
    /// The actor ended, and no answer can be given: the Nexus ends, and its
    /// pair with it.
    fn ended(error: impl std::fmt::Display) -> !;
}

impl Ending for Dispatcher {
    fn ended(error: impl std::fmt::Display) -> ! {
        eprintln!("Belief Nexus actor ended: {error}");
        std::process::exit(1)
    }
}

impl PublicServing for Dispatcher {
    type Component = BeliefNexus;
    type Query = public_call::Input;
    type Response = public_call::Output;
    type Output = wire::Output;
    type State = wire::Workspaces;
    type Change = wire::Furnishing;
    type Configuration = Transport;
    type Authority = PublicAuthority;
    type Grant = PublicGrant;
    type Input = wire::Input;

    fn configuration(&self) -> Option<Arc<Transport>> {
        Some(Arc::clone(&self.transport))
    }

    /// The paired translator carries the Caller it observed; a direct peer's
    /// declared Caller must be the connection's own, or the connection ends
    /// unanswered.
    fn admitted(
        &self,
        authority: &PublicAuthority,
        caller: &translator::Caller,
        query: public_call::Input,
    ) -> Option<(PublicGrant, wire::Input)> {
        let public_call::Input::Call(call) = query;
        if *authority == PublicAuthority::Direct
            && (call.caller.user_id != caller.user_id
                || call.caller.process_id != caller.process_id)
        {
            eprintln!(
                "Belief Nexus public request failed: declared caller does not match live peer"
            );
            return None;
        }
        Some(((*authority, call.caller), call.query))
    }

    fn answer(
        &self,
        grant: PublicGrant,
        input: wire::Input,
        _configuration: Arc<Transport>,
    ) -> Reply<wire::Output, wire::Workspaces, wire::Furnishing> {
        let (authority, caller) = grant;
        let call = PublicCall {
            caller,
            query: input,
        };
        if matches!(call.query, wire::Input::Subscribe) {
            match self
                .belief
                .ask(OpenSubscription { authority, call })
                .blocking_send()
            {
                Ok(Ok((subscription, announced))) => {
                    Reply::Subscribed(subscription.stream(self.belief.clone(), announced))
                }
                Ok(Err(refusal)) => Reply::Once(refusal),
                Err(error) => Self::ended(error),
            }
        } else {
            match self.belief.ask(Attempt { authority, call }).blocking_send() {
                Ok(output) => Reply::Once(output),
                Err(error) => Self::ended(error),
            }
        }
    }

    fn carried(&self, _grant: &PublicGrant, _closing: &Arc<SubscriptionClosing>) -> bool {
        true
    }

    fn answered(output: wire::Output) -> public_call::Output {
        public_call::Output::Answered(output)
    }

    fn subscribed(frame: Frame) -> wire::Output {
        wire::Output::Subscribed(frame)
    }
}

/// The meta socket's body: each meta exchange answered once by the actor.
/// The meta contract has no subscription, so its stream carries no frame:
/// its state and change are uninhabited.
pub struct MetaDispatcher {
    belief: kameo::actor::ActorRef<Belief>,
}

/// One meta connection, served with the MetaDispatcher's body.
pub type MetaConnection = nexus_serving::MetaConnection<MetaDispatcher>;

impl MetaAnswering for MetaDispatcher {
    type Component = BeliefNexus;
    type Query = meta_call::Input;
    type Response = meta_call::Output;
    type State = Infallible;
    type Change = Infallible;

    fn answer(&self, input: meta_call::Input) -> Reply<meta_call::Output, Infallible, Infallible> {
        Reply::Once(match self.belief.ask(AnswerMeta { input }).blocking_send() {
            Ok(output) => output,
            Err(error) => meta_call::Output::Failed(error.to_string()),
        })
    }

    fn subscribed(frame: signal::Frame<Infallible, Infallible>) -> meta_call::Output {
        match frame {
            signal::Frame::Opened(never) | signal::Frame::Lagged(never) => match never {},
            signal::Frame::Changed(never) => match never {},
        }
    }
}

/// Belief's own watch on its repositories.
trait Following {
    /// Each time a main may have moved, every registered repository is
    /// observed once.
    fn follow(&self, belief: kameo::actor::ActorRef<Belief>);
}

impl Following for RepositoryWatch {
    fn follow(&self, belief: kameo::actor::ActorRef<Belief>) {
        while self.wait() {
            if belief.ask(ObserveRepositories).blocking_send().is_err() {
                return;
            }
        }
    }
}

/// The service manager's readiness notification, when it supplied an address.
struct SystemdReadiness;

trait ReadinessAnnouncing {
    fn announce_ready() -> std::io::Result<()>;
}

impl ReadinessAnnouncing for SystemdReadiness {
    fn announce_ready() -> std::io::Result<()> {
        use std::os::linux::net::SocketAddrExt;
        use std::os::unix::net::{SocketAddr, UnixDatagram};
        use std::path::Path;

        let Some(target) = std::env::var_os("NOTIFY_SOCKET") else {
            return Ok(());
        };
        let address = match target.as_encoded_bytes().strip_prefix(b"@") {
            Some(name) => SocketAddr::from_abstract_name(name),
            None => SocketAddr::from_pathname(Path::new(&target)),
        }?;
        UnixDatagram::unbound()?.send_to_addr(b"READY=1", &address)?;
        Ok(())
    }
}

/// A Nexus bootstrap, with the deployment its place starts with, that can be run.
pub trait NexusRunning {
    /// Starts the Nexus its bootstrap names and serves it until a listener fails
    /// for good: the state is restored first, from the memory file in the
    /// prepared place, or, where that holds nothing yet, the deployment is
    /// applied and stored; then both sockets listen, and the service manager
    /// can be notified. Each socket is accepted on a thread of its own and
    /// every connection served on the runtime; the watch on the registered
    /// repositories waits on a thread of its own.
    fn run(self) -> Result<(), Box<dyn std::error::Error>>;
}

impl<D: DeploymentSource + Clone> NexusRunning for DaemonBootstrap<D> {
    fn run(self) -> Result<(), Box<dyn std::error::Error>> {
        let admission = ValidAdmission::try_from(&self.nexus.admission)
            .map_err(|message| format!("invalid bootstrap admission: {message}"))?;
        let paths = SocketPaths::from(&self.nexus.place);
        let daemon = Daemon::start_file(self.clone(), SocketEmission::new(&paths, admission))
            .map_err(|error| format!("bootstrap: {error:?}"))?;
        let listeners = Arc::new(Listeners::<BeliefNexus>::bind(
            &self.nexus.place,
            admission,
            self.nexus.peer_identity,
        )?);
        listeners.publish_public(listeners.stage_public()?);

        let watch = Arc::new(RepositoryWatch::new()?);
        for repository in daemon.registered_repositories() {
            watch.watch(&repository);
        }

        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()?;
        let belief = {
            use kameo::actor::Spawn;
            let _entered = runtime.enter();
            Belief::spawn_with_mailbox(Belief { daemon, watch: Arc::clone(&watch) }, kameo::mailbox::unbounded())
        };

        let meta = Arc::clone(&listeners);
        let meta_answering = Arc::new(MetaDispatcher {
            belief: belief.clone(),
        });
        let meta_runtime = runtime.handle().clone();
        std::thread::spawn(move || loop {
            match meta.accept_meta() {
                Ok(stream) => {
                    meta_runtime.spawn(MetaConnection::serve(
                        stream,
                        Arc::clone(&meta_answering),
                        meta.admission(),
                    ));
                }
                Err(error) => {
                    eprintln!("Belief Nexus meta listener failed permanently: {error}");
                    std::process::exit(1);
                }
            }
        });
        let followed = belief.clone();
        std::thread::spawn(move || watch.follow(followed));

        let dispatcher = Dispatcher {
            belief,
            transport: Arc::new(Transport { admission }),
        };
        if let Err(error) = SystemdReadiness::announce_ready() {
            eprintln!("Belief Nexus readiness notification failed: {error}");
        }
        loop {
            let accepted = listeners
                .accept_public(&Admitting)
                .map_err(|error| format!("Belief Nexus public listener failed permanently: {error}"))?;
            runtime.spawn(PublicConnection::serve(
                accepted.stream,
                accepted.authority,
                dispatcher.clone(),
                Arc::clone(&dispatcher.transport),
            ));
        }
    }
}
