#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
pkg="$(nix build --no-link --print-out-paths .#default)"
nix build --no-link .#checks."$(nix eval --impure --raw --expr builtins.currentSystem)".test

base="$(mktemp -d)"
pair_pid=
cleanup() {
  if [[ -n "$pair_pid" ]]; then kill "$pair_pid" 2>/dev/null || true; wait "$pair_pid" 2>/dev/null || true; fi
  rm -rf "$base"
}
trap cleanup EXIT
export XDG_RUNTIME_DIR="$base/run"
export XDG_CONFIG_HOME="$base/config"
mkdir -p "$XDG_CONFIG_HOME/nexus"
printf '%s\n' '{ proof }' > "$XDG_CONFIG_HOME/nexus/belief.datom"
runtime="$XDG_RUNTIME_DIR/nexus/proof"
state="$base/state"
repository="$base/repository"
codex_workspace="$base/codex"
claude_workspace="$base/claude"
mkdir -p "$runtime" "$state" "$repository"/{spirit/core,knowledge/witness,vision/override} "$codex_workspace" "$claude_workspace"

printf '%s\n' BUNDLE_DEFAULT_TOKEN > "$repository/spirit/core/0.md"
printf '%s\n' '---' 'name: knowledge-witness' 'description: Returns the exact skill witness.' '---' '' 'When invoked, answer exactly SKILL_DEFAULT_TOKEN.' > "$repository/knowledge/witness/0.md"
printf '%s\n' '---' 'placement: system' '---' BUNDLE_OVERRIDE_TOKEN > "$repository/vision/override/0.md"
git -C "$repository" init -b main >/dev/null
git -C "$repository" config user.email proof@belief.invalid
git -C "$repository" config user.name proof
git -C "$repository" add .
git -C "$repository" commit -m fixture >/dev/null
git -C "$codex_workspace" init -b main >/dev/null
git -C "$claude_workspace" init -b main >/dev/null

"$pkg/bin/belief-pair" "{ proof «$runtime» «$state» }" >"$base/pair.log" 2>&1 &
pair_pid=$!
for _ in $(seq 1 200); do
  kill -0 "$pair_pid" 2>/dev/null || { cat "$base/pair.log" >&2; exit 1; }
  [[ -S "$runtime/belief-meta-translator.sock" ]] && break
  sleep 0.05
done

meta="$("$pkg/bin/belief-meta" 'Configure.{ None GenerationRetention.KeepAll }')"
[[ "$meta" == Configured.*Ready* ]]
registered="$("$pkg/bin/belief" "Register.Repository.«$repository»")"
[[ "$registered" == Registered.* ]]
modules='[ { Spirit core 0 } { Knowledge witness 0 } { Vision override 0 } ]'
codex_furnished="$("$pkg/bin/belief" "Furnish.{ «$codex_workspace» Codex $modules }")"
claude_furnished="$("$pkg/bin/belief" "Furnish.{ «$claude_workspace» Claude $modules }")"
for result in "$codex_furnished" "$claude_furnished"; do
  [[ "$result" == Furnished.* ]]
  [[ "$result" == *'{ Spirit core 0 }'* && "$result" == *'{ Knowledge witness 0 }'* && "$result" == *'{ Vision override 0 }'* ]]
  [[ "$result" == *'[] }' ]]
done

codex_output="$(codex exec -C "$codex_workspace" 'State both exact bundle tokens. Invoke $knowledge-witness and state its exact skill witness. Output tokens only.' 2>&1)"
claude_output="$(cd "$claude_workspace" && claude --print --dangerously-skip-permissions 'State both exact bundle tokens. Invoke $knowledge-witness and state its exact skill witness. Output tokens only.' 2>&1)"
for output in "$codex_output" "$claude_output"; do
  grep -q BUNDLE_DEFAULT_TOKEN <<<"$output"
  grep -q BUNDLE_OVERRIDE_TOKEN <<<"$output"
  grep -q SKILL_DEFAULT_TOKEN <<<"$output"
done

printf '%s\n' "$meta" "$registered" "$codex_furnished" "$claude_furnished"
printf 'Codex: BUNDLE_DEFAULT_TOKEN BUNDLE_OVERRIDE_TOKEN SKILL_DEFAULT_TOKEN\n'
printf 'Claude: BUNDLE_DEFAULT_TOKEN BUNDLE_OVERRIDE_TOKEN SKILL_DEFAULT_TOKEN\n'
