#!/bin/bash
# Builds the latest pushed state (origin/main) of the Tauri app (tauri/, the rewrite, SIDEREA-229) as a release build and installs it
# to /Applications as "Siderea Stack.app" (SIDEREA-253, SIDEREA-260). It replaces the Swift app of the same name.
#
# Builds in a throwaway git worktree, so the working copy and its running dev builds are never touched. The cargo target folder is
# a fixed one in ~/Library/Caches (outside the worktree, so the dependencies are compiled once, not on every run, and apart from the
# working copy's target/). Signed ad hoc, which is enough to run on the Mac that built it; the signed and notarized build for
# other Macs is scripts/package-tauri.sh. The ad hoc app carries NO entitlements: the iCloud ones in tauri/src-tauri/Entitlements.plist
# are restricted, a provisioning profile has to authorize them, and an ad hoc signed app with one of them does not start.
#
# Usage: scripts/install-tauri.sh [<ref>]     default: origin/main
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
ref="${1:-origin/main}"
bundle_id=de.kuhlmay.siderea.stack
installed="/Applications/Siderea Stack.app"

# An installer or a root-owned copy cannot be replaced from here: say so before the build instead of halfway through the removal.
if [ -e "$installed" ] && [ "$(stat -f %u "$installed")" != "$(id -u)" ]; then
  echo "$installed belongs to another user. Run once:" >&2
  echo "  sudo chown -R $(id -un) \"$installed\"" >&2
  exit 1
fi

cache="$HOME/Library/Caches/Siderea-tauri.noindex"
mkdir -p "$cache"
worktree="$(mktemp -d /tmp/siderea-tauri-install.XXXXXX)"
trap 'git -C "$repo" worktree remove --force "$worktree" >/dev/null 2>&1 || true; rm -rf "$worktree"' EXIT

git -C "$repo" fetch --quiet origin
git -C "$repo" worktree add --quiet --detach "$worktree" "$ref"
echo "Building $(git -C "$worktree" log --oneline -1)"

cd "$worktree"
# The toolchain rust-toolchain.toml pins, as in package-tauri.sh (a Homebrew `rust` ahead of rustup in PATH would ignore the pin).
if command -v rustup >/dev/null 2>&1; then
  PATH="$(dirname "$(rustup which cargo)"):$PATH"
fi
# Tauri runs `xattr -cr` on the bundle: the system tool has to win over a Python `xattr` (Anaconda) that knows no -r.
PATH="/usr/bin:$PATH"
export PATH
# The build must not pick up a signing identity or notarization credentials from the shell: this one is ad hoc and local.
unset APPLE_SIGNING_IDENTITY APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD APPLE_ID APPLE_PASSWORD APPLE_TEAM_ID \
  APPLE_API_KEY APPLE_API_ISSUER APPLE_API_KEY_PATH
export CARGO_TARGET_DIR="$cache/target"
pnpm --dir tauri install --frozen-lockfile --config.confirmModulesPurge=false
# `beforeBuildCommand` builds the docs (the bundled help) and the front end.
# `entitlements: null` drops the file tauri.conf.json names (the release build's iCloud keys) from this ad hoc build.
pnpm --dir tauri tauri build --bundles app --config '{"bundle": {"macOS": {"entitlements": null}}}'

app="$CARGO_TARGET_DIR/release/bundle/macos/Siderea Stack.app"
[ -d "$app" ] || { echo "No app bundle at $app" >&2; exit 1; }
# Seal the bundle: Tauri leaves only the linker's signature on the binary.
codesign --force --deep --sign - "$app"
if codesign -d --entitlements - "$app" 2>&1 | grep -q "com.apple.developer"; then
  echo "The ad hoc signed app carries restricted entitlements and would not start" >&2; exit 1
fi

# Quit a running copy by bundle id (the process is called stack-app like the dev builds, which must stay untouched).
if pgrep -f "$installed/Contents/MacOS/" >/dev/null; then
  osascript -e "tell application id \"$bundle_id\" to quit" >/dev/null 2>&1 || true
  # A quit that does not take (open dialog) would leave the old version running: wait, then terminate that copy only.
  for _ in $(seq 1 10); do pgrep -f "$installed/Contents/MacOS/" >/dev/null || break; sleep 1; done
  pkill -f "$installed/Contents/MacOS/" >/dev/null 2>&1 || true
fi
rm -rf "$installed"
ditto "$app" "$installed"
# Only the installed copy should show up in Launchpad, Spotlight and "Open With".
lsregister=/System/Library/Frameworks/CoreServices.framework/Versions/A/Frameworks/LaunchServices.framework/Versions/A/Support/lsregister
"$lsregister" -u "$app" >/dev/null 2>&1 || true
"$lsregister" -f "$installed"
echo "Installed $installed ($(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$installed/Contents/Info.plist"))"
