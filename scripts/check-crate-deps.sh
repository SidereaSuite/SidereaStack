#!/usr/bin/env bash
# Checks the dependency rule of the Rust crates (SIDEREA-231): each workspace crate may depend only on the
# workspace crates listed below (normal, dev and build dependencies alike). The rule is the one the Swift package targets had.
set -euo pipefail

cd "$(dirname "$0")/.."

# crate -> allowed workspace dependencies (space separated). stack-reference (SIDEREA-232, compares results with the
# frozen results of the Swift core) may be a dependency of every crate, but only as a dev-dependency (checked below); it depends on none.
allowed() {
  case "$1" in
    stack-reference) echo "" ;;
    stack-core) echo "" ;;
    # stack-libraw (SIDEREA-241) wraps the vendored LibRaw and is the only crate with unsafe code; it depends on nothing.
    stack-libraw) echo "" ;;
    stack-io) echo "stack-core stack-libraw" ;;
    stack-modules | stack-astrometry) echo "stack-core" ;;
    stack-session) echo "stack-core stack-io" ;;
    stack-stacking) echo "stack-core stack-io stack-astrometry" ;;
    # The Tauri app (SIDEREA-238) is the top of the tree and may use every crate.
    stack-app) echo "stack-core stack-io stack-modules stack-astrometry stack-session stack-stacking" ;;
    # The benchmark of the Rust core (SIDEREA-256) times modules, stacking steps and file writing.
    stack-benchmark) echo "stack-core stack-io stack-modules stack-stacking" ;;
    *) echo "__unknown__" ;;
  esac
}

metadata=$(cargo metadata --format-version 1 --no-deps)
status=0
for crate in $(echo "$metadata" | jq -r '.packages[].name'); do
  allow=$(allowed "$crate")
  if [ "$allow" = "__unknown__" ]; then
    echo "error: $crate has no entry in scripts/check-crate-deps.sh" >&2
    status=1
    continue
  fi
  # Workspace crates are the dependencies that come from a path; `kind` is null for a normal dependency.
  while IFS=$'\t' read -r dep kind; do
    [ -z "$dep" ] && continue
    if [ "$dep" = stack-reference ] && [ "$kind" = dev ]; then continue; fi
    case " $allow " in
      *" $dep "*) ;;
      *) echo "error: $crate must not depend on $dep as a ${kind/null/normal} dependency (allowed: ${allow:-nothing})" >&2; status=1 ;;
    esac
  done < <(echo "$metadata" | jq -r --arg c "$crate" '.packages[] | select(.name == $c) | .dependencies[] | select(.path != null) | [.name, (.kind // "null")] | @tsv')
done

[ "$status" -eq 0 ] && echo "Crate dependencies follow the rule."
exit "$status"
