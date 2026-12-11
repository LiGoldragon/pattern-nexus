//! Startup of the Nexus from the bootstrap every Nexus starts with: the bootstrap is validated
//! before any effect, and the Matrix file, `belief.matrix` in the Place's state directory, is
//! selected at the prepared Place under its exclusion before a socket is bound or the store is
//! opened.

use belief_nexus_daemon::bootstrap::RunningUser;
use belief_nexus_daemon::{
    BeliefMatrix, BootstrapError, Daemon, DaemonBootstrap, Deployment, DeploymentFile, EmissionPort,
    FileStarting, MatrixOpening, MemoryImage, MemoryStore, OrdinaryPeers, PreparesMemory, TranslatorSets,
};
use nexus_serving::{InstanceId, NexusBootstrap};
use emission_belief_nexus as emission;
use meta_signal_belief_nexus as meta;
use signal::{ByteViewable, FrameBody, FrameCapacity, FrameWriting, Signalizable};
use signal_belief_nexus as wire;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Tree {
    root: tempfile::TempDir,
}

impl Tree {
    fn new() -> Self {
        Self {
            root: tempfile::tempdir().expect("temporary tree"),
        }
    }
    fn path(&self) -> &Path {
        self.root.path()
    }
    fn runtime(&self) -> PathBuf {
        self.path().join("run/nexus/belief")
    }
    fn state(&self) -> PathBuf {
        self.path().join("state/nexus/belief")
    }
    /// An empty deployment, compiled into Signal, in the tree but outside the place.
    fn deployment(&self) -> PathBuf {
        let path = self.path().join("deployment.signal");
        std::fs::write(&path, Vec::<meta::Set>::new().signalize().unwrap().bytes()).unwrap();
        path
    }
    fn legacy(&self) -> PathBuf {
        self.path().join("state/metaflow/belief")
    }
}

fn user() -> translator::UserId {
    translator::UserId(NexusBootstrap::effective_user())
}

fn place(runtime: &Path, state: &Path) -> translator::Place {
    translator::Place {
        place_name: translator::PlaceName("belief".into()),
        runtime: translator::Runtime(runtime.to_string_lossy().into_owned()),
        state: translator::State(state.to_string_lossy().into_owned()),
    }
}

/// A bootstrap paired with this test process, which is alive for as long as the Nexus it starts.
fn bootstrap(place: translator::Place) -> NexusBootstrap {
    NexusBootstrap {
        place,
        admission: nexus_exchange::Admission {
            frame_deadline_milliseconds: nexus_exchange::FrameDeadlineMilliseconds(1_000),
            frame_capacity_bytes: nexus_exchange::FrameCapacityBytes(1_000_000),
            retry_delay_milliseconds: nexus_exchange::RetryDelayMilliseconds(25),
        },
        peer_identity: translator::PeerIdentity {
            user_id: user(),
            process_id: translator::ProcessId(i64::from(std::process::id())),
        },
        instance_id: InstanceId("startup".into()),
    }
}

/// The Matrix file every Belief Nexus keeps.
const MEMORY: &str = "belief.matrix";

fn standard(tree: &Tree) -> NexusBootstrap {
    bootstrap(place(&tree.runtime(), &tree.state()))
}

/// Writes a real store at `path` through the Matrix, and returns the image it holds.
fn stored_image(path: &Path) -> MemoryImage {
    let image = MemoryImage {
        owner: wire::Owner::Login(user()),
        configuration: belief_nexus_daemon::Configuration {
            configuration_revision: meta::ConfigurationRevision(0),
            subscriber_capacity_option: None,
            ordinary_peers: OrdinaryPeers(wire::PeerList(Vec::new())),
            meta_peers_option: None,
            harness_layout_vector: Vec::new(),
            placement_default_vector: Vec::new(),
            retention_policy: meta::RetentionPolicy::KeepAll,
            nexus_frame_capacity_option: None,
            nexus_transport_timeout_option: None,
            translator_sets: TranslatorSets(Vec::new()),
        },
        repositories: Vec::new(),
        workspaces: Vec::new(),
        cleanup_maintenance: Vec::new(),
        next_event_sequence: 1,
    };
    let mut matrix = BeliefMatrix::open(path).expect("open a Matrix");
    matrix.store(&image).expect("write a real store");
    image
}

/// What the Matrix at `path` holds now, opened and read afresh.
fn loaded_image(path: &Path) -> Option<MemoryImage> {
    BeliefMatrix::open(path)
        .expect("open the Matrix")
        .load()
        .expect("load the Matrix")
}

struct NoEmission;

impl EmissionPort for NoEmission {
    fn emit(
        &mut self,
        _: emission::EmissionAttempt,
    ) -> Result<emission::EmissionAttemptOutcome, nexus::Unobserved> {
        unreachable!("startup emits nothing")
    }
}

#[test]
fn a_legacy_only_state_directory_is_moved_intact_and_the_real_store_is_loaded_not_replaced() {
    let tree = Tree::new();
    std::fs::create_dir_all(tree.legacy()).unwrap();
    let original = stored_image(&tree.legacy().join(MEMORY));
    let moved_bytes = std::fs::read(tree.legacy().join(MEMORY)).unwrap();
    let value = standard(&tree);
    let path = value.prepared_memory(NexusBootstrap::effective_user()).expect("prepared");
    assert_eq!(path, tree.state().join(MEMORY));
    assert!(!tree.legacy().exists(), "the legacy directory is gone");
    assert_eq!(
        std::fs::read(&path).unwrap(),
        moved_bytes,
        "bytes preserved by the move"
    );
    assert_eq!(
        loaded_image(&path).as_ref(),
        Some(&original),
        "the store survived the move"
    );
    let daemon = Daemon::start_file(DaemonBootstrap { nexus: value, deployment: Deployment::default() }, NoEmission)
        .expect("start over the moved store");
    drop(daemon);
    assert_eq!(
        loaded_image(&path).as_ref(),
        Some(&original),
        "the store was loaded, not replaced by a fresh one"
    );
}

#[test]
fn current_only_and_neither_select_the_current_path_without_creating_the_file() {
    let tree = Tree::new();
    let value = standard(&tree);
    let path = value.prepared_memory(NexusBootstrap::effective_user()).expect("neither");
    assert!(tree.state().is_dir() && tree.runtime().is_dir());
    assert!(
        !path.exists(),
        "a fresh place makes no store before the daemon opens it"
    );
    let original = stored_image(&path);
    assert_eq!(
        value
            .prepared_memory(NexusBootstrap::effective_user())
            .expect("current only"),
        path
    );
    assert_eq!(loaded_image(&path).as_ref(), Some(&original));
}

#[test]
fn both_directories_are_a_typed_preparation_conflict_and_neither_is_changed() {
    let tree = Tree::new();
    std::fs::create_dir_all(tree.legacy()).unwrap();
    std::fs::create_dir_all(tree.state()).unwrap();
    std::fs::write(tree.legacy().join(MEMORY), b"legacy").unwrap();
    std::fs::write(tree.state().join(MEMORY), b"current").unwrap();
    let error = standard(&tree)
        .prepared_memory(NexusBootstrap::effective_user())
        .unwrap_err();
    assert!(matches!(error, BootstrapError::Preparation(_)), "{error:?}");
    assert_eq!(
        std::fs::read(tree.legacy().join(MEMORY)).unwrap(),
        b"legacy"
    );
    assert_eq!(
        std::fs::read(tree.state().join(MEMORY)).unwrap(),
        b"current"
    );
}

#[test]
fn an_explicit_place_keeps_its_decoys_and_looks_for_no_legacy_directory() {
    let tree = Tree::new();
    let state = tree.path().join("custom-state");
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(state.join("decoy"), b"decoy").unwrap();
    std::fs::create_dir_all(tree.legacy()).unwrap();
    std::fs::write(tree.legacy().join(MEMORY), b"unrelated legacy").unwrap();
    let value = bootstrap(place(&tree.path().join("custom-run"), &state));
    let path = value.prepared_memory(NexusBootstrap::effective_user()).expect("explicit");
    assert_eq!(path, state.join(MEMORY));
    assert_eq!(std::fs::read(state.join("decoy")).unwrap(), b"decoy");
    assert_eq!(
        std::fs::read(tree.legacy().join(MEMORY)).unwrap(),
        b"unrelated legacy"
    );
}

/// Bootstraps refused before any effect: an unsafe place name, an unnormalized root, and a
/// paired translator of another login.
fn invalid_bootstraps(tree: &Tree) -> Vec<NexusBootstrap> {
    let mut unsafe_name = standard(tree);
    unsafe_name.place.place_name = translator::PlaceName("a/b".into());
    let mut unnormalized = standard(tree);
    unnormalized.place.runtime = translator::Runtime(format!("{}/./run", tree.path().display()));
    let mut other_login = standard(tree);
    other_login.peer_identity.user_id = translator::UserId(NexusBootstrap::effective_user() + 1);
    vec![unsafe_name, unnormalized, other_login]
}

#[test]
fn an_invalid_bootstrap_has_no_effect_through_the_library_either() {
    let tree = Tree::new();
    for value in invalid_bootstraps(&tree) {
        let place = value.place.clone();
        assert!(
            matches!(
                value.prepared_memory(NexusBootstrap::effective_user()),
                Err(BootstrapError::Refused(_))
            ),
            "{place:?}"
        );
        assert!(
            !tree.path().join("state").exists() && !tree.path().join("run").exists(),
            "{place:?}"
        );
        let started = Daemon::start_file(DaemonBootstrap { nexus: value, deployment: Deployment::default() }, NoEmission);
        assert!(started.is_err());
        assert!(
            !tree.path().join("state").exists(),
            "start_file shares the validator: {place:?}"
        );
    }
}

// The real daemon process.

/// The real daemon, given the deployment `Tree::deployment` writes.
fn spawn(deployment: &Path) -> Child {
    Command::new(env!("CARGO_BIN_EXE_belief-nexus"))
        .arg(deployment)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

fn frame(child: &mut Child, bytes: Vec<u8>) {
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_frame(&FrameBody::from(bytes), FrameCapacity::default())
        .unwrap();
}

fn exits(child: &mut Child) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Some(status) = child.try_wait().unwrap() {
            return !status.success();
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    false
}

fn nothing_made(tree: &Tree) -> bool {
    !tree.path().join("state").exists() && !tree.path().join("run").exists()
}

#[test]
fn a_frame_that_is_not_a_bootstrap_is_refused_before_it_is_read() {
    let tree = Tree::new();
    let mut first = spawn(&tree.deployment());
    frame(&mut first, vec![0, 1, 2, 3, 4, 5, 6, 7]);
    assert!(exits(&mut first), "a frame of no bootstrap is refused");
    let mut bytes = standard(&tree)
        .signalize()
        .unwrap()
        .bytes()
        .to_vec();
    bytes.truncate(bytes.len() / 2);
    let mut second = spawn(&tree.deployment());
    frame(&mut second, bytes);
    assert!(exits(&mut second), "a cut bootstrap is refused");
    let mut third = spawn(&tree.deployment());
    drop(third.stdin.take());
    assert!(exits(&mut third), "an empty pipe is refused");
    assert!(
        nothing_made(&tree),
        "no directory, socket or store was made"
    );
}

#[test]
fn an_invalid_direct_bootstrap_is_refused_with_no_directory_socket_or_store() {
    let tree = Tree::new();
    for value in invalid_bootstraps(&tree) {
        let mut child = spawn(&tree.deployment());
        frame(&mut child, value.signalize().unwrap().bytes().to_vec());
        assert!(exits(&mut child), "{value:?}");
    }
    assert!(nothing_made(&tree));
}

#[test]
fn a_valid_direct_bootstrap_does_prepare_and_bind() {
    let tree = Tree::new();
    let value = bootstrap(
        place(
            &tree.path().join("custom-run"),
            &tree.path().join("custom-state"),
        ),
    );
    let mut child = spawn(&tree.deployment());
    frame(&mut child, value.signalize().unwrap().bytes().to_vec());
    let socket = tree.path().join("custom-run/belief.sock");
    let deadline = Instant::now() + Duration::from_secs(10);
    while !socket.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    let bound = socket.exists();
    let _ = child.kill();
    let _ = child.wait();
    assert!(
        bound,
        "the positive control binds, so the no-effect checks above are not vacuous"
    );
    assert!(tree.path().join("custom-state").join(MEMORY).exists());
}

/// The published 0.3.0 `NexusBootstrap`, field for field, from meta-signal-belief-nexus at
/// `9c90892` src/lib.rs. One representative retained old frame, sent where the bootstrap belongs.
mod previous {
    #[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
    pub struct SocketPath(pub String);
    #[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
    pub struct OrdinarySocket(pub SocketPath);
    #[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
    pub struct MetaSocket(pub SocketPath);
    #[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
    pub struct EmissionTranslatorSocket(pub SocketPath);
    #[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
    pub struct MemoryPath(pub String);
    #[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
    pub struct ByteLimit(pub i64);
    #[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
    pub struct Timeout(pub i64);
    #[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
    pub struct Admission {
        pub byte_limit: ByteLimit,
        pub timeout: Timeout,
    }
    #[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
    pub struct PairedTranslator {
        pub user_id: translator::UserId,
        pub group_id: translator::GroupId,
        pub process_id: translator::ProcessId,
    }
    #[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
    pub struct BootstrapOwner(pub signal_belief_nexus::Owner);
    #[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
    pub struct NexusBootstrap {
        pub ordinary_socket: OrdinarySocket,
        pub meta_socket: MetaSocket,
        pub emission_translator_socket: EmissionTranslatorSocket,
        pub memory_path: MemoryPath,
        pub admission: Admission,
        pub paired_translator: PairedTranslator,
        pub bootstrap_owner: BootstrapOwner,
    }
}

#[test]
fn a_retained_old_bootstrap_sent_as_the_first_frame_is_refused_before_any_effect() {
    let tree = Tree::new();
    let runtime = tree.runtime();
    let old = previous::NexusBootstrap {
        ordinary_socket: previous::OrdinarySocket(previous::SocketPath(
            runtime.join("ordinary.sock").to_string_lossy().into_owned(),
        )),
        meta_socket: previous::MetaSocket(previous::SocketPath(
            runtime.join("meta.sock").to_string_lossy().into_owned(),
        )),
        emission_translator_socket: previous::EmissionTranslatorSocket(previous::SocketPath(
            runtime
                .join("translator.sock")
                .to_string_lossy()
                .into_owned(),
        )),
        memory_path: previous::MemoryPath(
            tree.state().join(MEMORY).to_string_lossy().into_owned(),
        ),
        admission: previous::Admission {
            byte_limit: previous::ByteLimit(1_000_000),
            timeout: previous::Timeout(1_000),
        },
        paired_translator: previous::PairedTranslator {
            user_id: user(),
            group_id: translator::GroupId(0),
            process_id: translator::ProcessId(1),
        },
        bootstrap_owner: previous::BootstrapOwner(wire::Owner::Login(user())),
    };
    let bytes = rkyv::to_bytes::<rkyv::rancor::Error>(&old)
        .unwrap()
        .to_vec();
    let mut child = spawn(&tree.deployment());
    frame(&mut child, bytes);
    assert!(exits(&mut child), "the old frame is not a bootstrap");
    assert!(
        nothing_made(&tree),
        "no directory, socket or store was made"
    );
}

/// A deployment whose first set the configuration refuses: it is reported and passed over, and
/// the rest is applied.
fn deployment() -> Deployment {
    Deployment(vec![
        meta::Set::SubscriberCapacity(0),
        meta::Set::SubscriberCapacity(64),
        meta::Set::GitExecutable(wire::ExecutablePath("/example/bin/git".into())),
    ])
}

#[test]
fn a_fresh_matrix_is_stored_first_with_the_deployment_and_a_held_one_takes_none() {
    let tree = Tree::new();
    let value = standard(&tree);
    let path = value.prepared_memory(NexusBootstrap::effective_user()).expect("prepared");
    let daemon = Daemon::start_file(
        DaemonBootstrap { nexus: value.clone(), deployment: deployment() },
        NoEmission,
    )
    .expect("a fresh start");
    drop(daemon);
    let stored = loaded_image(&path).expect("the first stored image");
    assert_eq!(
        stored.configuration.configuration_revision,
        meta::ConfigurationRevision(4),
        "two of the deployment's sets, then the Nexus's two sockets, one revision each"
    );
    assert_eq!(stored.configuration.subscriber_capacity_option.map(|capacity| capacity.0), Some(64));
    assert_eq!(
        stored.configuration.translator_sets,
        TranslatorSets(vec![
            meta::Set::GitExecutable(wire::ExecutablePath("/example/bin/git".into())),
            meta::Set::NexusSocket(meta::SocketPath(tree.runtime().join("belief.sock").to_string_lossy().into_owned())),
            meta::Set::MetaNexusSocket(meta::SocketPath(
                tree.runtime().join("belief-meta.sock").to_string_lossy().into_owned()
            )),
        ])
    );

    let held = Daemon::start_file(
        DaemonBootstrap { nexus: value, deployment: DeploymentFile(tree.path().join("missing.signal")) },
        NoEmission,
    )
    .expect("a restart, its deployment file gone");
    drop(held);
    assert_eq!(
        loaded_image(&path),
        Some(stored),
        "a Matrix that exists holds the configuration, and its deployment is not read"
    );
}

#[test]
fn a_fresh_matrix_whose_deployment_cannot_be_read_stores_nothing() {
    let tree = Tree::new();
    let value = standard(&tree);
    let path = value.prepared_memory(NexusBootstrap::effective_user()).expect("prepared");
    let started = Daemon::start_file(
        DaemonBootstrap { nexus: value, deployment: DeploymentFile(tree.path().join("missing.signal")) },
        NoEmission,
    );
    assert!(matches!(started, Err(BootstrapError::Deployment(_))), "{:?}", started.err());
    assert_eq!(loaded_image(&path), None, "nothing is stored, so a later start applies the deployment");
}
