//! The real Nexus process, paired with this test process as its translator: its meta and public
//! sockets speak the exchange layer (greet, Query, Answer, End), a one-answer exchange is answered
//! once and ended, a Subscribe is answered with the frames of a stream and a refused one is
//! answered once and ended, direct peers are admitted by their configured binding, and the state
//! survives a restart.

use belief_nexus_wire::{meta_call, public_call, BeliefNexus};
use meta_signal_belief_nexus as meta;
use nexus_exchange::lane::{Frame, Kind, Lane, LaneReading, LaneWriting};
use nexus_exchange::ExchangeError;
use nexus_querying::{ExchangeFollowing, Patience, Querying, QueryingConnection};
use nexus_serving::{InstanceId, NexusBootstrap};
use nix::sys::inotify::{AddWatchFlags, InitFlags, Inotify};
use signal::{ByteViewable, Delivery, FrameBody, FrameWriting, Restorable, Signal, Signalizable};
use signal_belief_nexus as wire;
use std::ffi::OsStr;
use std::os::fd::AsFd;
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixDatagram, UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

type SocketPaths = nexus_exchange::SocketPaths<BeliefNexus>;

fn capacity() -> signal::FrameCapacity {
    signal::FrameCapacity::from(signal::MAXIMUM_SIGNAL_BYTES)
}

fn own_caller() -> translator::Caller {
    translator::Caller {
        user_id: translator::UserId(i64::from(nix::unistd::getuid().as_raw())),
        process_id: translator::ProcessId(i64::from(std::process::id())),
    }
}

/// Every answer of one public exchange, read until the Nexus ends it Completed.
fn public_answers(socket: &Path, caller: translator::Caller, query: wire::Input) -> Vec<wire::Output> {
    let stream = UnixStream::connect(socket).unwrap();
    let mut connection = QueryingConnection::<public_call::Input, public_call::Output>::greeted(
        stream,
        Patience::Until(Instant::now() + Duration::from_secs(30)),
        capacity(),
    )
    .unwrap();
    connection
        .open(public_call::Input::Call(public_call::Call_Data { caller, query }))
        .unwrap();
    let mut answers = Vec::new();
    connection
        .follow::<ExchangeError>(|response| {
            match response {
                public_call::Output::Answered(output) => answers.push(output),
                public_call::Output::Failed(message) => panic!("the Nexus failed: {message}"),
            }
            Ok(())
        })
        .expect("the exchange ends Completed");
    answers
}

/// One public exchange: greet, open the call, read its one answer and its End.
fn public(socket: &Path, caller: translator::Caller, query: wire::Input) -> wire::Output {
    let mut answers = public_answers(socket, caller, query);
    assert_eq!(answers.len(), 1, "a one-answer exchange is answered once: {answers:?}");
    answers.remove(0)
}

/// One meta exchange, as the paired translator: its one answer, then its End.
fn meta_exchange(socket: &Path, input: meta_call::Input) -> meta_call::Output {
    let stream = UnixStream::connect(socket).unwrap();
    let mut connection = QueryingConnection::<meta_call::Input, meta_call::Output>::greeted(
        stream,
        Patience::Until(Instant::now() + Duration::from_secs(30)),
        capacity(),
    )
    .unwrap();
    connection.open(input).unwrap();
    let mut answers = Vec::new();
    connection
        .follow::<ExchangeError>(|response| {
            answers.push(response);
            Ok(())
        })
        .expect("the meta exchange ends Completed");
    assert_eq!(answers.len(), 1, "a meta exchange is answered once: {answers:?}");
    answers.remove(0)
}

fn configure(socket: &Path, revision: i64, set: meta::Set) -> meta::Output {
    match meta_exchange(
        socket,
        meta_call::Input::Call(meta_call::Call_Data {
            caller: own_caller(),
            query: meta::Input::Configure(meta::ConfigureRequest {
                configuration_revision_option: Some(meta::ConfigurationRevision(revision)),
                set,
            }),
        }),
    ) {
        meta_call::Output::Answered(output) => output,
        other => panic!("configuration revision {revision} was not answered: {other:?}"),
    }
}

/// The configuration a running Nexus holds, as its meta socket answers an Observe.
fn observe(socket: &Path) -> meta::CurrentConfiguration {
    let observed = meta_exchange(
        socket,
        meta_call::Input::Call(meta_call::Call_Data { caller: own_caller(), query: meta::Input::Observe }),
    );
    let meta_call::Output::Answered(meta::Output::Observed(current)) = observed else {
        panic!("the configuration is observed: {observed:?}")
    };
    current
}

/// Each set configured in turn, from the revision the Nexus stands at: a fresh Nexus has already
/// taken its deployment and its own two sockets.
fn configure_each(socket: &Path, sets: Vec<meta::Set>) {
    let start = observe(socket).configuration_revision.0;
    for (at, set) in sets.into_iter().enumerate() {
        let revision = start + at as i64;
        let configured = configure(socket, revision, set);
        assert!(matches!(configured, meta::Output::Configured(_)), "configuration revision {revision} failed: {configured:?}");
    }
}

/// The paired translator's emission lane, answered with the real file emission.
fn serve_emissions(socket: &Path) {
    let listener = UnixListener::bind(socket).unwrap();
    thread::spawn(move || {
        use emission_belief_nexus::Executing as _;
        let executor = emission_belief_nexus::FileEmission::try_from(PathBuf::from("git")).unwrap();
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let request = stream.read_lane_frame(signal::MAXIMUM_SIGNAL_BYTES).unwrap();
            let attempt = Signal::<emission_belief_nexus::EmissionAttempt>::from(request.payload)
                .restore()
                .unwrap();
            let outcome = emission_belief_nexus::EmissionAttemptOutcome {
                configuration_revision: attempt.configuration_revision,
                outcome: executor.execute(attempt.emission),
            };
            stream
                .write_lane_frame(
                    &Frame {
                        lane: Lane::EmissionSignal,
                        kind: Kind::Answered,
                        payload: outcome.signalize().unwrap().bytes().to_vec(),
                    },
                    signal::MAXIMUM_SIGNAL_BYTES,
                )
                .unwrap();
        }
    });
}

fn place(directory: &Path, name: &str) -> translator::Place {
    translator::Place {
        place_name: translator::PlaceName(name.into()),
        runtime: translator::Runtime(directory.to_string_lossy().into_owned()),
        state: translator::State(directory.to_string_lossy().into_owned()),
    }
}

/// A bootstrap paired with this test process.
fn bootstrap(place: translator::Place) -> NexusBootstrap {
    let caller = own_caller();
    NexusBootstrap {
        place,
        admission: nexus_exchange::Admission {
            frame_deadline_milliseconds: nexus_exchange::FrameDeadlineMilliseconds(5_000),
            frame_capacity_bytes: nexus_exchange::FrameCapacityBytes(1_000_000),
            retry_delay_milliseconds: nexus_exchange::RetryDelayMilliseconds(25),
        },
        peer_identity: translator::PeerIdentity {
            user_id: caller.user_id,
            process_id: caller.process_id,
        },
        instance_id: InstanceId("process".into()),
    }
}

/// An empty deployment compiled into Signal, written in the test's directory, outside its place:
/// the Nexus starts unconfigured, as each test then configures it over the meta socket.
fn empty_deployment(directory: &Path) -> PathBuf {
    let path = directory.join("deployment.signal");
    std::fs::write(&path, Vec::<meta::Set>::new().signalize().unwrap().bytes()).unwrap();
    path
}

fn nexus_command(deployment: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_belief-nexus"));
    command
        .arg(deployment)
        .stdin(Stdio::piped())
        .env_remove("NOTIFY_SOCKET");
    command
}

fn start_nexus(bootstrap: &NexusBootstrap, command: &mut Command) -> Child {
    let mut child = command.spawn().unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_frame(
            &FrameBody::from(bootstrap.signalize().unwrap().bytes().to_vec()),
            signal::FrameCapacity::default(),
        )
        .unwrap();
    drop(child.stdin.take());
    child
}

fn spawn_nexus(bootstrap: &NexusBootstrap, deployment: &Path) -> Child {
    start_nexus(bootstrap, &mut nexus_command(deployment))
}

struct RunningNexus(Child);

impl Drop for RunningNexus {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

async fn call_when_public_socket_appears(receiver: UnixDatagram, notify_socket: &OsStr) {
    let directory = tempfile::tempdir().unwrap();
    let bootstrap = bootstrap(place(directory.path(), "readiness"));
    let paths = SocketPaths::from(&bootstrap.place);
    let runtime = paths.public.parent().unwrap();
    std::fs::create_dir_all(runtime).unwrap();
    assert!(!paths.public.exists());

    let inotify = Inotify::init(InitFlags::IN_CLOEXEC | InitFlags::IN_NONBLOCK).unwrap();
    inotify
        .add_watch(runtime, AddWatchFlags::IN_CREATE)
        .unwrap();
    let readable = tokio::io::unix::AsyncFd::new(inotify.as_fd()).unwrap();
    let _nexus = RunningNexus(start_nexus(
        &bootstrap,
        nexus_command(&empty_deployment(directory.path())).env("NOTIFY_SOCKET", notify_socket),
    ));

    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let events = readable
                .async_io(tokio::io::Interest::READABLE, |_| {
                    inotify.read_events().map_err(std::io::Error::from)
                })
                .await
                .unwrap();
            if events
                .iter()
                .any(|event| event.name.as_deref() == paths.public.file_name())
            {
                break;
            }
        }
    })
    .await
    .expect("the kernel reports creation of the public socket");

    // The client wakes on creation, but waits for the manager's readiness
    // signal before connecting. Neither exchange retries the connection.
    receiver
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let mut message = [0; 64];
    let read = receiver.recv(&mut message).expect("the Nexus announces readiness");
    assert_eq!(&message[..read], b"READY=1");
    assert!(
        matches!(
            public(&paths.public, own_caller(), wire::Input::Resolve(Vec::new())),
            wire::Output::Refused(wire::Refusal::NotReady),
        ),
        "the live public socket answers even before application configuration"
    );
    assert_eq!(
        observe(&paths.meta).configuration_revision,
        meta::ConfigurationRevision(0)
    );
}

#[tokio::test]
async fn the_client_wakes_on_socket_creation_and_calls_once_at_readiness() {
    let directory = tempfile::tempdir().unwrap();
    let notify = directory.path().join("notify.sock");
    call_when_public_socket_appears(UnixDatagram::bind(&notify).unwrap(), notify.as_os_str()).await;

    let name = format!("belief-readiness-{}", std::process::id());
    let address = SocketAddr::from_abstract_name(name.as_bytes()).unwrap();
    call_when_public_socket_appears(
        UnixDatagram::bind_addr(&address).unwrap(),
        OsStr::new(&format!("@{name}")),
    )
    .await;
}

#[test]
fn readiness_is_not_announced_when_the_public_socket_cannot_listen() {
    let directory = tempfile::tempdir().unwrap();
    let bootstrap = bootstrap(place(directory.path(), "blocked-readiness"));
    let paths = SocketPaths::from(&bootstrap.place);
    // A directory occupies the public socket path but leaves meta bindable.
    std::fs::create_dir_all(&paths.public).unwrap();
    let notify = directory.path().join("notify.sock");
    let receiver = UnixDatagram::bind(&notify).unwrap();
    let mut child = RunningNexus(start_nexus(
        &bootstrap,
        nexus_command(&empty_deployment(directory.path())).env("NOTIFY_SOCKET", &notify),
    ));
    assert!(!child.0.wait().unwrap().success());
    receiver.set_nonblocking(true).unwrap();
    let error = receiver
        .recv(&mut [0; 64])
        .expect_err("a failed start cannot announce readiness");
    assert_eq!(error.kind(), std::io::ErrorKind::WouldBlock);
}

fn wait_for(path: &Path) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !path.exists() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(5));
    }
    assert!(path.exists(), "{} did not appear", path.display());
}

fn layout(settings: &str, instructions_setting: &str, instructions: &str, skills: &str) -> meta::Layout {
    meta::Layout {
        owned_root: meta::OwnedRoot(wire::RelativePath(".belief".into())),
        generations_directory: meta::GenerationsDirectory(wire::RelativePath("generations".into())),
        current_link: meta::CurrentLink(wire::RelativePath("current".into())),
        settings_file: meta::SettingsFile(wire::RelativePath(settings.into())),
        instructions_setting: meta::InstructionsSetting(instructions_setting.into()),
        instructions_file: meta::InstructionsFile(wire::RelativePath(instructions.into())),
        skills_directory: meta::SkillsDirectory(wire::RelativePath(skills.into())),
    }
}

/// Every setting a ready Nexus needs, its ordinary peers as given.
fn ready_sets(ordinary_peers: Vec<translator::PeerBinding>) -> Vec<meta::Set> {
    let caller = own_caller();
    let identity = translator::PeerBinding {
        peer_id: translator::PeerId("process-test".into()),
        peer_identity: translator::PeerIdentity {
            user_id: caller.user_id,
            process_id: caller.process_id,
        },
    };
    vec![
        meta::Set::SubscriberCapacity(2),
        meta::Set::MetaPeers(wire::PeerList(vec![identity])),
        meta::Set::HarnessLayout(meta::HarnessLayout {
            harness: wire::Harness::Codex,
            layout: layout(".codex/config.toml", "model_instructions_file", "instructions.md", ".agents/skills"),
        }),
        meta::Set::HarnessLayout(meta::HarnessLayout {
            harness: wire::Harness::Claude,
            layout: layout("CLAUDE.md", "unused-for-claude", "CLAUDE.md", ".claude/skills"),
        }),
        meta::Set::PlacementDefault(meta::PlacementDefault {
            kind: wire::Kind::Spirit,
            placement: wire::Placement::SystemPrompt,
        }),
        meta::Set::PlacementDefault(meta::PlacementDefault {
            kind: wire::Kind::Knowledge,
            placement: wire::Placement::Skills,
        }),
        meta::Set::GitExecutable(wire::ExecutablePath("git".into())),
    ]
    .into_iter()
    .enumerate()
    .flat_map(|(at, set)| {
        // The ordinary peers are admitted third, where their list once stood.
        let peers = if at == 2 { ordinary_peers.clone() } else { Vec::new() };
        peers.into_iter().map(meta::Set::Peer).chain(std::iter::once(set))
    })
    .collect()
}

fn repository_fixture(repository: &Path) {
    std::fs::create_dir_all(repository.join("spirit/core")).unwrap();
    std::fs::create_dir_all(repository.join("knowledge/witness")).unwrap();
    std::fs::write(repository.join("spirit/core/0.md"), "The exact Claude bundle witness is CLAUDE_BUNDLE_WITNESS.\n").unwrap();
    std::fs::write(repository.join("knowledge/witness/0.md"), "---\nname: knowledge-witness\ndescription: Use for the Belief Nexus Claude proof.\n---\nState the exact skill witness CLAUDE_SKILL_WITNESS.\n").unwrap();
    for args in [["init", "-b", "main"].as_slice(), ["config", "user.email", "belief@example.test"].as_slice(), ["config", "user.name", "Belief Test"].as_slice(), ["add", "."].as_slice(), ["commit", "-m", "fixture"].as_slice()] {
        assert!(Command::new("git").arg("-C").arg(repository).args(args).status().unwrap().success());
    }
}

fn furnish_request(workspace: &Path, harness: wire::Harness, names: &[(wire::Kind, &str)]) -> wire::Input {
    wire::Input::Furnish(wire::FurnishRequest {
        workspace: wire::Workspace(wire::WorkspacePath(workspace.to_string_lossy().into_owned())),
        harness,
        module_name_vector: names
            .iter()
            .map(|(kind, subject)| wire::ModuleName { kind: kind.clone(), subject: wire::Subject((*subject).into()), version: wire::Version(0) })
            .collect(),
    })
}

/// Lets a direct peer child go on: its Nexus is configured as the test needs.
fn open_gate(child: &mut Child) {
    use std::io::Write;
    child.stdin.take().unwrap().write_all(b"go\n").unwrap();
}

#[test]
fn direct_peer_child() {
    let Some(socket) = std::env::var_os("BELIEF_DIRECT_PEER_SOCKET") else { return };
    // The parent opens the gate on stdin once the Nexus is configured.
    let mut gate = String::new();
    std::io::stdin().read_line(&mut gate).unwrap();
    assert_eq!(gate.trim(), "go", "direct peer gate never opened");
    let caller = own_caller();
    let socket = Path::new(&socket);
    let authorized = std::env::var_os("BELIEF_DIRECT_PEER_AUTHORIZED").is_some();
    if authorized {
        let repository = wire::ModuleSource::Repository(wire::Path(std::env::var("BELIEF_DIRECT_REPOSITORY").unwrap()));
        let response = public(socket, caller.clone(), wire::Input::Register(repository.clone()));
        assert_eq!(response, wire::Output::Registered(repository), "configured direct Register failed");
        let workspace = PathBuf::from(std::env::var("BELIEF_DIRECT_WORKSPACE").unwrap());
        let response = public(socket, caller.clone(), furnish_request(&workspace, wire::Harness::Codex, &[(wire::Kind::Spirit, "core")]));
        let wire::Output::Furnished(furnished) = response else { panic!("configured direct Furnish failed: {response:?}") };
        assert_eq!(furnished.workspace.0 .0, workspace.to_string_lossy());
        assert!(Path::new(&(furnished.furnished_paths.system_prompt_path.0)).exists());
        assert_eq!(PathBuf::from(&furnished.furnished_paths.skills_path.0), workspace.join(".agents/skills"));
        assert!(Path::new(&(furnished.furnished_paths.skills_path.0)).exists());
        let claude_workspace = PathBuf::from(std::env::var("BELIEF_DIRECT_CLAUDE_WORKSPACE").unwrap());
        let response = public(socket, caller, furnish_request(&claude_workspace, wire::Harness::Claude, &[(wire::Kind::Spirit, "core"), (wire::Kind::Knowledge, "witness")]));
        let wire::Output::Furnished(furnished) = response else { panic!("configured direct Claude Furnish failed: {response:?}") };
        assert_eq!(furnished.workspace.0 .0, claude_workspace.to_string_lossy());
        assert!(Path::new(&(furnished.furnished_paths.system_prompt_path.0)).exists());
        assert_eq!(PathBuf::from(&furnished.furnished_paths.skills_path.0), claude_workspace.join(".claude/skills"));
        assert!(Path::new(&(furnished.furnished_paths.skills_path.0)).exists());
    } else {
        let workspace = PathBuf::from(std::env::var("BELIEF_DIRECT_WORKSPACE").unwrap());
        let response = public(socket, caller, furnish_request(&workspace, wire::Harness::Codex, &[(wire::Kind::Spirit, "core")]));
        assert!(matches!(response, wire::Output::Refused(wire::Refusal::NotAuthorized(_))), "unconfigured direct peer was admitted: {response:?}");
    }
}

#[test]
fn nexus_process_serves_authenticated_meta_and_ordinary_signal() {
    let directory = tempfile::tempdir().unwrap();
    let bootstrap = bootstrap(place(directory.path(), "process"));
    let paths = SocketPaths::from(&bootstrap.place);
    serve_emissions(&paths.translator);
    let mut child = spawn_nexus(&bootstrap, &empty_deployment(directory.path()));
    wait_for(&paths.meta);
    wait_for(&paths.public);
    let repository = directory.path().join("beliefs");
    let workspace = directory.path().join("workspace");
    let claude_workspace = directory.path().join("claude-workspace");
    repository_fixture(&repository);
    std::fs::create_dir_all(&workspace).unwrap();
    std::fs::create_dir_all(&claude_workspace).unwrap();
    let current = std::env::current_exe().unwrap();
    let mut authorized = Command::new(&current)
        .args(["--exact", "direct_peer_child", "--nocapture"])
        .stdin(Stdio::piped())
        .env("BELIEF_DIRECT_PEER_SOCKET", &paths.public)
        .env("BELIEF_DIRECT_PEER_AUTHORIZED", "1")
        .env("BELIEF_DIRECT_REPOSITORY", &repository)
        .env("BELIEF_DIRECT_WORKSPACE", &workspace)
        .env("BELIEF_DIRECT_CLAUDE_WORKSPACE", &claude_workspace)
        .spawn().unwrap();
    let binding = translator::PeerBinding {
        peer_id: translator::PeerId("flow-peer".into()),
        peer_identity: translator::PeerIdentity {
            user_id: translator::UserId(i64::from(nix::unistd::getuid().as_raw())),
            process_id: translator::ProcessId(i64::from(authorized.id())),
        },
    };
    configure_each(&paths.meta, ready_sets(vec![binding]));
    open_gate(&mut authorized);
    assert!(authorized.wait().unwrap().success(), "configured direct peer process failed");
    assert_eq!(std::fs::read_link(claude_workspace.join("CLAUDE.md")).unwrap(), claude_workspace.join(".belief/current/CLAUDE.md"));
    assert_eq!(std::fs::read_link(claude_workspace.join(".claude/skills")).unwrap(), claude_workspace.join(".belief/current/skills"));
    if let Some(claude) = std::env::var_os("BELIEF_LIVE_CLAUDE") {
        let output = Command::new(claude).current_dir(&claude_workspace)
            .args(["--print", "--dangerously-skip-permissions", "State the exact bundle witness. Invoke $knowledge-witness and state its exact skill witness."])
            .output().unwrap();
        assert!(output.status.success(), "Claude failed: {}", String::from_utf8_lossy(&output.stderr));
        let witness = String::from_utf8(output.stdout).unwrap();
        assert!(witness.contains("CLAUDE_BUNDLE_WITNESS"), "Claude omitted bundle witness: {witness}");
        assert!(witness.contains("CLAUDE_SKILL_WITNESS"), "Claude omitted skill witness: {witness}");
    }

    let mut refused = Command::new(&current)
        .args(["--exact", "direct_peer_child", "--nocapture"])
        .stdin(Stdio::piped())
        .env("BELIEF_DIRECT_PEER_SOCKET", &paths.public)
        .env("BELIEF_DIRECT_WORKSPACE", &workspace)
        .spawn().unwrap();
    open_gate(&mut refused);
    assert!(refused.wait().unwrap().success(), "unconfigured direct peer process did not receive typed refusal");
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn every_exchange_is_answered_on_its_own_connection_and_the_configuration_is_observed() {
    let directory = tempfile::tempdir().unwrap();
    let bootstrap = bootstrap(place(directory.path(), "exchange"));
    let paths = SocketPaths::from(&bootstrap.place);
    serve_emissions(&paths.translator);
    let mut child = spawn_nexus(&bootstrap, &empty_deployment(directory.path()));
    wait_for(&paths.meta);
    wait_for(&paths.public);
    assert!(
        matches!(public(&paths.public, own_caller(), wire::Input::Resolve(Vec::new())), wire::Output::Refused(wire::Refusal::NotReady)),
        "an unconfigured Nexus answers NotReady"
    );
    // A refused Subscribe is answered once and its exchange ended, as every exchange is.
    let refused = public_answers(&paths.public, own_caller(), wire::Input::Subscribe);
    assert_eq!(refused, vec![wire::Output::Refused(wire::Refusal::NotReady)], "a refused Subscribe ends after its refusal");
    configure_each(&paths.meta, ready_sets(Vec::new()));
    let stale = configure(&paths.meta, 0, meta::Set::SubscriberCapacity(25));
    assert!(matches!(stale, meta::Output::ConfigureRefused(meta::ConfigurationRefusal::StaleRevision(_))), "{stale:?}");
    let current = observe(&paths.meta);
    assert_eq!(current.readiness, meta::Readiness::Ready);
    assert!(
        current.set_vector.contains(&meta::Set::GitExecutable(wire::ExecutablePath("git".into()))),
        "the Git an emission carries is observed: {current:?}"
    );

    // Two exchanges, each on its own connection, are each answered.
    let call = |query| public_call::Input::Call(public_call::Call_Data { caller: own_caller(), query });
    for _ in 0..2 {
        let stream = UnixStream::connect(&paths.public).unwrap();
        let mut connection = QueryingConnection::<public_call::Input, public_call::Output>::greeted(
            stream,
            Patience::Until(Instant::now() + Duration::from_secs(30)),
            capacity(),
        )
        .unwrap();
        connection.open(call(wire::Input::Resolve(Vec::new()))).unwrap();
        match connection.delivery().unwrap() {
            Some(Delivery::Answer(response)) => {
                assert!(matches!(response, public_call::Output::Answered(wire::Output::Resolved(_))));
            }
            Some(_) => panic!("the connection gave no answer"),
            None => panic!("the connection closed before its answer"),
        }
    }

    // A connection that does not greet first is ended.
    let mut ungreeted = UnixStream::connect(&paths.public).unwrap();
    let opening = signal::Dispatch::Query(call(wire::Input::Resolve(Vec::new())));
    ungreeted.write_frame(&FrameBody::from(opening.signalize().unwrap().bytes().to_vec()), capacity()).unwrap();
    ungreeted.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let mut ending = Vec::new();
    std::io::Read::read_to_end(&mut ungreeted, &mut ending).unwrap();
    assert!(!ending.is_empty(), "the connection is ended with the fault it names");

    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn a_subscription_streams_its_frames_and_the_state_survives_a_restart() {
    let directory = tempfile::tempdir().unwrap();
    let bootstrap = bootstrap(place(directory.path(), "stream"));
    let paths = SocketPaths::from(&bootstrap.place);
    serve_emissions(&paths.translator);
    let mut child = spawn_nexus(&bootstrap, &empty_deployment(directory.path()));
    wait_for(&paths.meta);
    wait_for(&paths.public);
    configure_each(&paths.meta, ready_sets(Vec::new()));
    let repository = directory.path().join("beliefs");
    repository_fixture(&repository);
    let first = directory.path().join("first");
    let second = directory.path().join("second");
    std::fs::create_dir_all(&first).unwrap();
    std::fs::create_dir_all(&second).unwrap();
    let source = wire::ModuleSource::Repository(wire::Path(repository.to_string_lossy().into_owned()));
    let registered = public(&paths.public, own_caller(), wire::Input::Register(source.clone()));
    assert_eq!(registered, wire::Output::Registered(source));
    let furnished = public(&paths.public, own_caller(), furnish_request(&first, wire::Harness::Codex, &[(wire::Kind::Spirit, "core")]));
    assert!(matches!(furnished, wire::Output::Furnished(_)), "{furnished:?}");

    let stream = UnixStream::connect(&paths.public).unwrap();
    let mut subscription = QueryingConnection::<public_call::Input, public_call::Output>::greeted(
        stream,
        Patience::Until(Instant::now() + Duration::from_secs(30)),
        capacity(),
    )
    .unwrap();
    subscription
        .open(public_call::Input::Call(public_call::Call_Data { caller: own_caller(), query: wire::Input::Subscribe }))
        .unwrap();
    let mut frame = || match subscription.delivery().unwrap() {
        Some(Delivery::Answer(response)) => match response {
            public_call::Output::Answered(wire::Output::Subscribed(frame)) => frame,
            other => panic!("a subscription answered something else: {other:?}"),
        },
        _ => panic!("the subscription gave no frame"),
    };
    let signal::Frame::Opened(wire::Workspaces(opened)) = frame() else { panic!("the first frame is not Opened") };
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].workspace.0 .0, first.to_string_lossy());

    let furnished = public(&paths.public, own_caller(), furnish_request(&second, wire::Harness::Codex, &[(wire::Kind::Spirit, "core")]));
    assert!(matches!(furnished, wire::Output::Furnished(_)), "{furnished:?}");
    let signal::Frame::Changed(wire::Furnishing::Furnished(changed)) = frame() else { panic!("the next frame is not the furnishing") };
    assert_eq!(changed.workspace.0 .0, second.to_string_lossy());

    // A commit on the source's main is seen by the Nexus's watch, with no
    // polling: the subscription is told what changed.
    std::fs::write(repository.join("spirit/core/0.md"), "The core, rewritten.\n").unwrap();
    assert!(Command::new("git").arg("-C").arg(&repository).args(["commit", "-q", "-am", "rewrite core"]).status().unwrap().success());
    let source_change = (0..4)
        .find_map(|_| match frame() {
            signal::Frame::Changed(wire::Furnishing::Changed(change)) => Some(change),
            _ => None,
        })
        .expect("the subscription is told the source changed");
    assert_eq!(
        source_change.changed_modules.0,
        vec![wire::ModuleName { kind: wire::Kind::Spirit, subject: wire::Subject("core".into()), version: wire::Version(0) }]
    );
    assert_eq!(source_change.refurnished_workspaces.0.len(), 2, "{source_change:?}");
    drop(subscription);

    child.kill().unwrap();
    child.wait().unwrap();
    for socket in [&paths.public, &paths.meta] {
        if socket.exists() {
            std::fs::remove_file(socket).unwrap();
        }
    }
    let mut restarted = spawn_nexus(&bootstrap, &empty_deployment(directory.path()));
    wait_for(&paths.public);
    let resolved = public(&paths.public, own_caller(), wire::Input::Resolve(vec![wire::ModuleName { kind: wire::Kind::Spirit, subject: wire::Subject("core".into()), version: wire::Version(0) }]));
    let wire::Output::Resolved(resolution) = resolved else { panic!("the restarted Nexus did not resolve: {resolved:?}") };
    assert_eq!(resolution.found.0.len(), 1, "the registered repository survived the restart");
    restarted.kill().unwrap();
    restarted.wait().unwrap();
}
