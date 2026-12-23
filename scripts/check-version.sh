#!/bin/bash
# Checks that the version of the Tauri app stands in the same form everywhere, and optionally that a release tag names it:
#
#   Cargo.toml                    [workspace.package] version (stack-app inherits it with `version.workspace = true`)
#   tauri/src-tauri/Cargo.toml    its own `version`, when stack-app does not inherit
#   Cargo.lock                    the entry of stack-app (a stale one makes `cargo build --locked` fail)
#   tauri/package.json            version
#   tauri/src-tauri/tauri.conf.json   version: "../package.json" takes it from there (Tauri 2), a number is read as is,
#                                 none falls back to the Cargo version
#   <tag>                         `v<version>` (the release tag), when given
#
# To release: change the version in Cargo.toml and tauri/package.json (the two places), refresh Cargo.lock with
# `cargo update -p stack-app --offline` or any build, then run this. Exits 0 when everything agrees, 1 with a list when not.
#
# Usage: scripts/check-version.sh [<tag>]     e.g. scripts/check-version.sh v1.0.0
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
tag="${1:-}"
conf="$repo/tauri/src-tauri/tauri.conf.json"
app_manifest="$repo/tauri/src-tauri/Cargo.toml"

# The first `version = "x"` line inside a TOML table, e.g. toml_version Cargo.toml workspace.package
toml_version() {
  awk -v table="[$2]" '
    /^\[/ { in_table = ($0 == table); next }
    in_table && /^version[ \t]*=/ { gsub(/.*=[ \t]*"|".*/, ""); print; exit }
  ' "$1"
}

json_version() {
  node -e 'const v = JSON.parse(require("fs").readFileSync(process.argv[1], "utf8")).version; if (v !== undefined) console.log(v)' "$1"
}

workspace="$(toml_version "$repo/Cargo.toml" workspace.package)"
[ -n "$workspace" ] || { echo "No [workspace.package] version in Cargo.toml" >&2; exit 1; }

if grep -Eq '^version\.workspace[ \t]*=[ \t]*true' "$app_manifest"; then
  app_cargo="$workspace"
else
  app_cargo="$(toml_version "$app_manifest" package)"
fi

package="$(json_version "$repo/tauri/package.json")"

# Cargo.lock: the [[package]] block named stack-app
lock="$(awk '
  /^\[\[package\]\]/ { name = "" }
  /^name = / { gsub(/name = |"/, ""); name = $0 }
  name == "stack-app" && /^version = / { gsub(/version = |"/, ""); print; exit }
' "$repo/Cargo.lock")"

conf_raw="$(json_version "$conf")"
case "$conf_raw" in
  "") conf_version="$app_cargo" ;;
  *.json) conf_version="$(json_version "$(dirname "$conf")/$conf_raw")" ;;
  *) conf_version="$conf_raw" ;;
esac

report() { printf '  %-52s %s\n' "$1" "${2:-(missing)}"; }
echo "Versions:"
report "Cargo.toml [workspace.package]" "$workspace"
report "tauri/src-tauri/Cargo.toml (stack-app)" "$app_cargo"
report "Cargo.lock (stack-app)" "$lock"
report "tauri/package.json" "$package"
report "tauri/src-tauri/tauri.conf.json${conf_raw:+ ($conf_raw)}" "$conf_version"

expected="$workspace"
if [ -n "$tag" ]; then
  case "$tag" in
    v*) tag_version="${tag#v}" ;;
    *) echo "Not a release tag (v<version>): $tag" >&2; exit 1 ;;
  esac
  report "tag $tag" "$tag_version"
fi

status=0
for found in "$app_cargo" "$lock" "$package" "$conf_version" ${tag:+"$tag_version"}; do
  [ "$found" = "$expected" ] || status=1
done
if [ "$status" -ne 0 ]; then
  echo "The versions disagree." >&2
  exit 1
fi
echo "All agree: $expected"
