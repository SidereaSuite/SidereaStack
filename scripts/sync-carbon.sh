#!/bin/bash
# Copies the generated Carbon design tokens from the SidereaDesign repo into this repo. The copies are checked in and never edited by
# hand: SidereaDesign is the only place where a value is written. Each copy names the SidereaDesign commit it comes from in its
# first line.
#
#   scripts/sync-carbon.sh [<path of SidereaDesign>]     default: ../SidereaDesign
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
design="${1:-$root/../SidereaDesign}"

[ -f "$design/dist/Carbon.swift" ] || { echo "no dist/Carbon.swift in $design" >&2; exit 1; }
if [ -n "$(git -C "$design" status --porcelain -- dist tokens)" ]; then
  echo "SidereaDesign has uncommitted changes in dist/ or tokens/; commit them first, the copies name a commit" >&2
  exit 1
fi
commit="$(git -C "$design" rev-parse --short HEAD)"

{ echo "// Copied from SidereaDesign $commit by scripts/sync-carbon.sh."; cat "$design/dist/Carbon.swift"; } > "$root/AppMobile/Design/Carbon.swift"
{ echo "/* Copied from SidereaDesign $commit by scripts/sync-carbon.sh. */"; cat "$design/dist/carbon.css"; } > "$root/docs/.vitepress/theme/carbon-tokens.css"
{ echo "/* Copied from SidereaDesign $commit by scripts/sync-carbon.sh. */"; cat "$design/dist/carbon.css"; } > "$root/tauri/src/styles/carbon-tokens.css"

echo "Carbon tokens copied from SidereaDesign $commit"
