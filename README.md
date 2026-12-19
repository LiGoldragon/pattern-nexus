# belief-nexus

Belief Nexus version 1 registers module sources, resolves typed module
names, and atomically furnishes Codex and Claude workspaces. Its ordinary and
meta contracts live in `signal-belief-nexus` and
`meta-signal-belief-nexus`.

`Register.Repository./example/modules` reads committed `refs/heads/main` and
watches that repository. `Register.Directory./example/modules` reads the files
as they stand, records the snapshot, and installs no watch. Register the
directory again to read edits; it has no Git revision and does not send change
notifications. If several sources hold the same name, resolution is ambiguous.

`Resolve`
returns found and missing names; missing is partial success. `Furnish` returns
`FurnishedPaths { SystemPromptPath, SkillsPath }`. A module can declare exact
frontmatter `placement: system` or `placement: on-demand`; otherwise the
stored Kind default applies. The packaged deployment defaults Spirit and
Intent to the bundle and Vision, Knowledge, and Role to skills. Invalid,
duplicate, or non-scalar placement frontmatter is a typed refusal.

Publication writes an immutable generation and swaps one owned `current`
pointer. Codex receives an absolute stable `model_instructions_file` and the
owned `.agents/skills` link. Claude receives owned root `CLAUDE.md` and
`.claude/skills` links. Foreign destinations are refused before the swap.
Subscriptions open with current state and then receive changes; committed-main
changes automatically refurnish affected workspaces, including module removal
and restoration.

The Nexus accepts binary Signal only, on the exchange layer every Nexus
shares (`nexus-serving`): each socket greets with its call contract's digest,
and every exchange is answered once, or for a Subscribe with the frames of a
`signal::Stream` (`Opened`, `Changed`, `Lagged`), and then ended. The paired
translator, on the serving every translator shares (`translator-serving`),
owns datom text, Git snapshots, and filesystem publication. Public commands
are:

```sh
belief-pair '{ <place-name> «<runtime-directory>» «<state-directory>» }'
belief '<ordinary datom>'
belief-meta '<meta datom>'
```

`belief-pair` takes exactly one typed `Place` and runs the pair launcher
every translator shares; its Nix package supplies the Nexus with its
deployment (`crates/translator/deployment.datom`, compiled into Signal by
`belief-compile-deployment` when the package is built), the translator, the admission
and the text budget. Each CLI takes its datom alone: its place is the one
`$XDG_CONFIG_HOME/nexus/belief.datom` (`~/.config/nexus/belief.datom`) names,
`{ <place-name> }`, resolved under `$XDG_RUNTIME_DIR/nexus/`. Socket names are
`belief.sock`, `belief-meta.sock`, `belief-translator.sock`, and
`belief-meta-translator.sock`. The Matrix is `belief.matrix` under State, a
matrix-engine store whose records `crates/daemon/ethos/matrix.ethos` declares:
each registered source, each workspace, and the Nexus's own state.

The Nexus takes its startup inputs from its deployment file and the framed
bootstrap. The daemon does not read a service manager's notification address
from the environment or announce readiness to it. The launcher pinned on
this branch does not announce readiness either: do not configure
`belief-pair` as a systemd `Type=notify` service. Use `Type=exec` for process
startup; that ordering does not signal that either socket is listening.

Text calls are owned by `Owner.Login(UserId)`, so separate CLI processes of the
same login share repositories and workspaces. An authenticated direct signal
peer is owned by its configured `Owner.Peer(PeerId)` after its declared Caller
matches kernel-observed PID and UID. Meta calls require the paired translator
transport and the login the Nexus runs as. Configuration changes one field
atomically: `None` is an authorized unconditional set; `Some(revision)` is
compare-and-set. `Configured` returns the resulting coherent revision. At its
first start, to a Matrix that holds nothing yet, the Nexus applies its
deployment from revision 0 and stores the result before it binds a socket; a
Matrix that exists holds the configuration, and the deployment is not applied
to it. The translator keeps nothing: the Git executable, the one setting it
runs by, reaches it inside each emission attempt.

`emission.ethos` is the Nexus-to-translator effect contract, an `Emission`
root: four emissions (Snapshot, Publish, InspectPublication, Clean), each
paired with its own outcome, what was done or the emission's own refusal.
Ethos Zero generates `Emission`, `Outcome` and `Emittable` from it; the
translator does each emission in its own `Emittable` (`FileEmission`), and the
Nexus carries each one over the emission lane (`crates/daemon/src/carried.rs`),
keeping an observed outcome separate from a failed exchange. An ordinary
caller whose requested operation went unobserved receives `Unobserved`,
not a filesystem or repository refusal.

## Nix and proof

The default flake package contains the Nexus, translator, pair, ordinary CLI,
and meta CLI. Individual selectors are `nexus`, `translator`, `pair`, `cli`,
and `meta-cli`. The committed root `Cargo.lock` fixes the graph.

```sh
nix flake check -L
./proof/run.sh
```

The proof uses the packaged pair and public CLIs, furnishes separate Codex and
Claude workspaces, and starts the installed real harnesses with existing login
credentials. See `PROOF.md`.
