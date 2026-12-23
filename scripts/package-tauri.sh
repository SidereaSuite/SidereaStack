#!/bin/bash
# Builds the disk image for a released version of Siderea Stack, the Tauri app (tauri/, the rewrite, SIDEREA-229, ticket SIDEREA-253):
# releases/<version>/Siderea-Stack-<version>-OSX-Universal.dmg (plus the app and SHA256SUMS), universal for Intel and Apple Silicon
# Macs, signed with Developer ID Application, notarized and stapled: it opens on any Mac without a Gatekeeper warning.
#
# TAG: `v<version>` (since SIDEREA-260 the Tauri app is the app; the Swift app's tags v0.9.1 and older stay as they are).
#
# iCloud: the viewer mirror needs the iCloud container entitlements of tauri/src-tauri/Entitlements.plist, which Developer ID only
# honours with a provisioning profile embedded in the app. The script looks the profile up at run time among the profiles Xcode
# manages (`~/Library/Developer/Xcode/UserData/Provisioning Profiles`): the "Mac Team Direct" one for de.kuhlmay.siderea.stack with
# the container iCloud.de.kuhlmay.siderea (the one Xcode made for the Swift app's export; it is the viewer's container too). It is embedded as
# Contents/embedded.provisionprofile through a config override, never committed. Without it the script stops before the build.
#
# Archives the tag in a throwaway git worktree (the working copy and its dev builds stay untouched), builds the universal app with
# `tauri build` and signs it there, notarizes and staples the app, swaps that stapled app into Tauri's disk image (so the window
# layout stays), signs the image, notarizes and staples it, and lets Gatekeeper (spctl) judge both. Tauri itself does not notarize
# here: that needs an Apple ID password in the environment, this script uses the notarytool keychain profile (see the release skill).
#
# Needs once per Mac: the certificate "Developer ID Application: Philipp Kuhlmay (75QWYYP7DB)" in the login keychain, the notarytool
# profile "siderea-notary" (`xcrun notarytool store-credentials siderea-notary --apple-id <id> --team-id 75QWYYP7DB`) and the two
# Rust targets for a universal build (`rustup target add aarch64-apple-darwin x86_64-apple-darwin`).
#
# Usage: scripts/package-tauri.sh <version>     e.g. scripts/package-tauri.sh 1.0.0   (archives the tag v1.0.0)
set -euo pipefail

version="${1:?usage: scripts/package-tauri.sh <version>}"
team=75QWYYP7DB
identity="Developer ID Application: Philipp Kuhlmay ($team)"
notary_profile=siderea-notary
tag="v$version"
bundle_id=de.kuhlmay.siderea.stack
icloud_container=iCloud.de.kuhlmay.siderea

repo="$(cd "$(dirname "$0")/.." && pwd)"
out="$repo/releases/$version"
name="Siderea-Stack-$version-OSX-Universal"
dmg="$out/$name.dmg"
app_name="Siderea Stack.app"
cache="$HOME/Library/Caches/Siderea-tauri.noindex"
work="$(mktemp -d /tmp/siderea-tauri-package.XXXXXX)"
worktree="$work/src"
mounted=""
cleanup() {
  [ -n "$mounted" ] && hdiutil detach -quiet -force "$mounted" >/dev/null 2>&1 || true
  git -C "$repo" worktree remove --force "$worktree" >/dev/null 2>&1 || true
  rm -rf "$work"
}
trap cleanup EXIT

# The provisioning profile for Developer ID: its application identifier is "<team>.<bundle id>", it lists the iCloud container, it is a
# Developer ID ("Direct") profile, which has no device list (ProvisionsAllDevices), and it has not expired. The latest expiry wins.
# Only these metadata keys are read; the certificates inside the profile are never touched.
find_profile() {
  local folder file decoded now expires best_expiry="" best=""
  now="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  for folder in "$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles" "$HOME/Library/MobileDevice/Provisioning Profiles"; do
    [ -d "$folder" ] || continue
    for file in "$folder"/*.provisionprofile; do
      [ -e "$file" ] || continue
      decoded="$work/profile.plist"
      security cms -D -i "$file" > "$decoded" 2>/dev/null || continue
      [ "$(plutil -extract Entitlements.com\\.apple\\.application-identifier raw "$decoded" 2>/dev/null)" = "$team.$bundle_id" ] || continue
      [ "$(plutil -extract ProvisionsAllDevices raw "$decoded" 2>/dev/null)" = true ] || continue
      plutil -extract Entitlements.com\\.apple\\.developer\\.icloud-container-identifiers json -o - "$decoded" 2>/dev/null \
        | grep -q "\"$icloud_container\"" || continue
      expires="$(plutil -extract ExpirationDate raw "$decoded" 2>/dev/null)" || continue
      [[ "$expires" > "$now" ]] || continue
      if [[ "$expires" > "$best_expiry" ]]; then best_expiry="$expires"; best="$file"; fi
    done
  done
  rm -f "$work/profile.plist"
  [ -n "$best" ] && echo "$best"
}

# Fail before the long build when something the later steps need is missing.
identities="$(security find-identity -v -p codesigning)"
[[ "$identities" == *"$identity"* ]] || { echo "Missing certificate: $identity" >&2; exit 1; }
xcrun notarytool history --keychain-profile "$notary_profile" >/dev/null 2>&1 \
  || { echo "Missing notarytool profile: $notary_profile" >&2; exit 1; }
profile="$(find_profile)" || true
if [ -z "$profile" ]; then
  {
    echo "No Developer ID provisioning profile for $bundle_id with the iCloud container $icloud_container."
    echo "The app needs it for the iCloud entitlements (the viewer mirror). Create it once:"
    echo "  1. developer.apple.com > Certificates, Identifiers & Profiles > Profiles > +"
    echo "  2. Distribution > Developer ID > Mac (continue), App ID: $bundle_id (it needs the iCloud capability with $icloud_container)"
    echo "  3. Certificate: the Developer ID Application certificate, name e.g. \"Mac Team Direct Provisioning Profile: $bundle_id\""
    echo "  4. Download it and open it (double click): Xcode keeps it in ~/Library/Developer/Xcode/UserData/Provisioning Profiles."
  } >&2
  exit 1
fi
security cms -D -i "$profile" > "$work/profile.plist"
echo "Provisioning profile: $(plutil -extract Name raw "$work/profile.plist") ($(basename "$profile"), expires $(plutil -extract ExpirationDate raw "$work/profile.plist"))"
rm -f "$work/profile.plist"
# The config override that embeds it as Contents/embedded.provisionprofile (`bundle.macOS.files` maps a path in the bundle to a file).
cp "$profile" "$work/embedded.provisionprofile"
cat > "$work/tauri-profile.json" <<EOF
{"bundle": {"macOS": {"files": {"embedded.provisionprofile": "$work/embedded.provisionprofile"}}}}
EOF
if ! command -v rustup >/dev/null 2>&1; then
  echo "rustup not found: the universal build needs the Rust targets aarch64-apple-darwin and x86_64-apple-darwin" >&2; exit 1
fi
# The toolchain is the one rust-toolchain.toml pins, so ask from inside the repo.
installed_targets="$(cd "$repo" && rustup target list --installed)"
missing=""
for triple in aarch64-apple-darwin x86_64-apple-darwin; do
  [[ $'\n'"$installed_targets"$'\n' == *$'\n'"$triple"$'\n'* ]] || missing="$missing $triple"
done
[ -z "$missing" ] || { echo "Missing Rust targets for a universal build. Run once:" >&2; echo "  rustup target add$missing" >&2; exit 1; }
[ -e "$dmg" ] && { echo "Already built: $dmg" >&2; exit 1; }

git -C "$repo" fetch --quiet origin --tags
git -C "$repo" rev-parse --verify --quiet "refs/tags/$tag" >/dev/null \
  || { echo "No tag $tag (the release tag is v<version>, see /release)" >&2; exit 1; }
git -C "$repo" worktree add --quiet --detach "$worktree" "$tag"
echo "Packaging $(git -C "$worktree" log --oneline -1)"

cd "$worktree"
scripts/check-version.sh "$tag"

# Use rustup's toolchain (the pinned one carries both targets). A Homebrew `rust` ahead of it in PATH only knows the host target.
PATH="$(dirname "$(rustup which cargo)"):$PATH"
# Tauri runs `xattr -cr` on the bundle: the system tool has to win over a Python `xattr` (Anaconda) that knows no -r.
PATH="/usr/bin:$PATH"
export PATH

# One notarization: submits the file, waits, and fails unless Apple accepted it (the log says why when not).
notarize() {
  local result id
  result="$(xcrun notarytool submit "$1" --keychain-profile "$notary_profile" --wait 2>&1)" || true
  echo "$result" | tail -3
  if [[ "$result" != *"status: Accepted"* ]]; then
    id="$(echo "$result" | awk '/^ *id:/ { print $2; exit }')"
    [ -z "$id" ] || xcrun notarytool log "$id" --keychain-profile "$notary_profile" >&2 || true
    echo "Notarization of $1 failed" >&2
    exit 1
  fi
}

# Tauri signs the app with this identity (hardened runtime, timestamp). Notarization credentials in the shell would make Tauri
# notarize on its own, with a different flow: keep them out.
unset APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD APPLE_ID APPLE_PASSWORD APPLE_TEAM_ID APPLE_API_KEY APPLE_API_ISSUER APPLE_API_KEY_PATH
export APPLE_SIGNING_IDENTITY="$identity"
export CARGO_TARGET_DIR="$cache/target"
pnpm --dir tauri install --frozen-lockfile --config.confirmModulesPurge=false
# `beforeBuildCommand` builds the docs (the bundled help) and the front end.
# The disk image script lays out the window through Finder (AppleScript). Without a Finder session or the Automation permission that
# fails; the retry (cheap, everything is compiled) sets CI, which makes Tauri skip the layout: the image then opens with default
# icon placement instead of the arranged window.
tauri_build=(pnpm --dir tauri tauri build --target universal-apple-darwin --bundles app,dmg --config "$work/tauri-profile.json")
if ! "${tauri_build[@]}"; then
  echo "Bundling failed (Finder not scriptable?): retrying the disk image without the window layout" >&2
  CI=true "${tauri_build[@]}"
fi

bundles="$CARGO_TARGET_DIR/universal-apple-darwin/release/bundle"
app="$bundles/macos/$app_name"
built_dmg="$(find "$bundles/dmg" -maxdepth 1 -name '*.dmg' | head -1)"
[ -d "$app" ] && [ -n "$built_dmg" ] || { echo "Tauri produced no app or disk image under $bundles" >&2; exit 1; }

built="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist")"
[ "$built" = "$version" ] || { echo "The tag builds version $built, not $version" >&2; exit 1; }
# One universal build must run on Intel and Apple Silicon Macs.
archs="$(lipo -archs "$app/Contents/MacOS/stack-app")"
case "$archs" in *arm64*x86_64*|*x86_64*arm64*) ;; *) echo "Not universal: $archs" >&2; exit 1;; esac
codesign --verify --deep --strict "$app"
# The iCloud entitlements and the profile that authorizes them have to be in the app: without either the app does not start.
[ -f "$app/Contents/embedded.provisionprofile" ] || { echo "The app carries no embedded.provisionprofile" >&2; exit 1; }
entitlements="$(codesign -d --entitlements - --xml "$app" 2>/dev/null)"
for key in com.apple.developer.icloud-container-identifiers com.apple.developer.ubiquity-container-identifiers "$icloud_container"; do
  [[ "$entitlements" == *"$key"* ]] || { echo "The signed app lacks $key in its entitlements" >&2; exit 1; }
done

echo "Notarizing the app"
ditto -c -k --keepParent "$app" "$work/app.zip"
notarize "$work/app.zip"
xcrun stapler staple -q "$app"

# Put the stapled app into Tauri's disk image: convert to a writable one, replace the app, convert back (the layout stays).
echo "Building the disk image"
hdiutil convert "$built_dmg" -quiet -format UDRW -o "$work/rw.dmg"
mounted="$work/mnt"
mkdir -p "$mounted"
hdiutil attach "$work/rw.dmg" -quiet -nobrowse -noverify -noautoopen -mountpoint "$mounted"
rm -rf "${mounted:?}/$app_name"
ditto "$app" "$mounted/$app_name"
hdiutil detach -quiet "$mounted"
mounted=""
hdiutil convert "$work/rw.dmg" -quiet -format UDZO -imagekey zlib-level=9 -o "$work/$name.dmg"
codesign --sign "$identity" --timestamp "$work/$name.dmg"

echo "Notarizing the disk image"
notarize "$work/$name.dmg"
xcrun stapler staple -q "$work/$name.dmg"
xcrun stapler validate "$work/$name.dmg"

# The final word is Gatekeeper's: both have to pass as notarized Developer ID.
spctl -a -vv -t exec "$app"
spctl -a -vv -t open --context context:primary-signature "$work/$name.dmg"

mkdir -p "$out"
mv "$work/$name.dmg" "$dmg"
ditto "$app" "$out/$app_name"
(cd "$out" && shasum -a 256 "$name.dmg" > "Siderea-Stack-$version-OSX-SHA256SUMS.txt")
echo "Built $dmg"
