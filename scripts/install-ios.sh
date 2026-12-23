#!/bin/bash
# Builds the latest pushed state (origin/main, or the ref given as $1) of the SidereaViewer app (Siderea Viewer) and installs it on
# a paired iPhone (SIDEREA-138), then launches it. Builds in a throwaway git worktree with its own DerivedData, like
# install-tauri.sh, so the working copy and the builds of running sessions are never touched. Signed with the development team
# (automatic signing, `-allowProvisioningUpdates`): the app needs the iCloud container to read the mirrored results.
#
# Device: the first paired iPhone19,4 (the development phone) unless SIDEREA_IOS_DEVICE names another one (UDID, CoreDevice id or name).
# A device that cannot be reached (phone away, off the network) is not an error: the script says so and exits 0 after the
# build, so a push never fails because of it. Exit codes: 0 installed or skipped, 1 build or install failed.
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
ref="${1:-origin/main}"
derived="$HOME/Library/Caches/Siderea-install-ios.noindex"
worktree="$(mktemp -d /tmp/siderea-install-ios.XXXXXX)"
devices_json="$(mktemp /tmp/siderea-devices.XXXXXX)"
trap 'git -C "$repo" worktree remove --force "$worktree" >/dev/null 2>&1 || true; rm -f "$devices_json"' EXIT

# The UDID of the target device, from CoreDevice's list.
xcrun devicectl list devices --json-output "$devices_json" >/dev/null 2>&1 || true
udid="$(SIDEREA_IOS_DEVICE="${SIDEREA_IOS_DEVICE:-}" python3 - "$devices_json" <<'PY'
import json, os, sys
wanted = os.environ.get("SIDEREA_IOS_DEVICE", "")
try:
    devices = json.load(open(sys.argv[1]))["result"]["devices"]
except Exception:
    sys.exit(0)
for device in devices:
    hardware, props = device.get("hardwareProperties", {}), device.get("deviceProperties", {})
    if hardware.get("platform") != "iOS" or hardware.get("reality") != "physical":
        continue
    names = {hardware.get("udid"), device.get("identifier"), props.get("name")}
    if (wanted and wanted in names) or (not wanted and hardware.get("productType") == "iPhone19,4"):
        print(hardware.get("udid"))
        break
PY
)"
if [ -z "$udid" ]; then
  echo "Skipped: no matching iOS device is paired with this Mac (SIDEREA_IOS_DEVICE='${SIDEREA_IOS_DEVICE:-}')."
  exit 0
fi

git -C "$repo" fetch --quiet origin
git -C "$repo" worktree add --quiet --detach "$worktree" "$ref"
echo "Building $(git -C "$worktree" log --oneline -1) for device $udid"

cd "$worktree"
xcodegen generate --quiet
xcodebuild -project SidereaStack.xcodeproj -scheme SidereaViewer -configuration Release \
  -destination 'generic/platform=iOS' -derivedDataPath "$derived" \
  -allowProvisioningUpdates DEVELOPMENT_TEAM=75QWYYP7DB -quiet build

app="$derived/Build/Products/Release-iphoneos/SidereaViewer.app"
if ! output="$(xcrun devicectl device install app --device "$udid" "$app" 2>&1)"; then
  if echo "$output" | grep -qiE "not (connected|available|paired)|unreachable|could not be found|timed out|locked|unavailable"; then
    echo "Skipped: the device is not reachable ($(echo "$output" | grep -m1 -iE "error|reason" || echo "see devicectl")). The app is built; run again with the phone nearby."
    exit 0
  fi
  echo "$output" >&2
  exit 1
fi
echo "Installed Siderea Viewer on $udid"

# A locked phone cannot launch the app; the install is what counts.
xcrun devicectl device process launch --terminate-existing --device "$udid" de.kuhlmay.siderea.viewer >/dev/null 2>&1 \
  && echo "Launched" || echo "Not launched (the device is probably locked)"
