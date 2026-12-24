# Releasing Siderea Stack (Tauri app)

This is a repository document, not a help page: `docs/.vitepress/config.ts` lists it in `srcExclude`, so it is neither on
docs.siderea.de nor in the app's offline help.

A tag `v<version>` builds Siderea Stack for macOS, Windows and Linux, signs and notarizes the Mac app, and puts everything into a **draft**
GitHub release. Philipp checks the draft and publishes it. The run is `.github/workflows/release.yml`; every push and pull request is
checked by `.github/workflows/ci.yml` on all three systems (the repository is public, so the runners are free).

**Status: never run.** Both workflows were checked with `actionlint` only; they could not run before the repository existed on GitHub.

**Safety switch.** `release.yml` does nothing unless the repository variable `RELEASES_ENABLED` is `true`:
`gh variable set RELEASES_ENABLED --body true --repo SidereaSuite/SidereaStack`. A stray `git push --tags`, or a tag pushed before the
secrets exist, then builds nothing. Set it once the secrets below are in place; `gh variable delete RELEASES_ENABLED` switches releases off
again.

## What a release delivers

| Platform | Files | Built on |
|---|---|---|
| macOS | `Siderea-Stack_<version>_macOS-universal.dmg` (Apple silicon and Intel), signed and notarized | `macos-latest` |
| Windows | `Siderea-Stack_<version>_Windows-x64-setup.exe` (NSIS), `Siderea-Stack_<version>_Windows-x64-portable.zip` | `windows-latest` |
| Linux | `Siderea-Stack_<version>_Linux-x64.AppImage` and `.deb` | `ubuntu-22.04` |
| all | `SHA256SUMS.txt` over every file | |

- The file names come from `releaseAssetNamePattern` in `release.yml`.
- Linux builds on 22.04 because AppImage and `.deb` link against the glibc of the build machine; a build on 22.04 (glibc 2.35) runs on
  more distributions than one on 24.04 (glibc 2.39).
- The portable ZIP is the bare `stack-app.exe` (renamed `Siderea Stack.exe`) with the folders `catalogs/` and `help/` next to it, which
  `bundle.resources` of `tauri/src-tauri/tauri.conf.json` puts into the installer. Keep the ZIP step in `release.yml` in step with that list.
  It needs the WebView2 runtime of Windows 10/11.
- Windows files are **not signed** (see "Signing on Windows"). The release text says how to get past SmartScreen.
- Updates (since 1.0.1): `tauri/src-tauri/tauri.release.conf.json` switches on `createUpdaterArtifacts`, so every platform gets a signed
  update bundle (`Siderea-Stack_<version>_macOS-universal.app.tar.gz`, the setup `.exe`, the `.AppImage`) with its `.sig`, and
  `uploadUpdaterJson: true` writes `latest.json`. Siderea Launcher installs and updates the app from
  `https://github.com/SidereaSuite/SidereaStack/releases/latest/download/latest.json` and checks the signatures against the public key in
  its `catalog.json`. The app itself has no updater plugin, but the Tauri CLI refuses to sign update bundles without
  `plugins.updater.pubkey`, so `tauri.release.conf.json` carries the public key too. If the app ever gets the plugin, its `tauri.conf.json`
  takes the same key.
- The portable ZIP also holds `LICENSE`.
- For a pre-release tag such as `v1.0.0-rc.1` the bundles (and so the file names) carry `1.0.0`: the version files say `1.0.0`, see "Test tag".

## What CI checks

`ci.yml` mirrors `scripts/check-rust.sh` and adds the UI and the Tauri app:

1. `cargo fmt --all --check`
2. `cargo clippy --workspace --all-targets -- -D warnings`
3. `cargo test --workspace`: the small reference data (`testdata/reference/small`) and the RAW fixture (`testdata/raw`) are committed and
   run along. The large reference set is not in Git (`.gitignore`), and the tests that need it skip themselves with a notice
   (`ReferenceSet::large_or_skip` in `crates/reference`).
4. Linux only: `scripts/check-crate-deps.sh` (the dependency rule of the crates)
5. `pnpm --dir tauri typecheck` and `pnpm --dir tauri test`
6. `pnpm --dir tauri tauri build --debug --no-bundle`: a probe build of the Tauri app without bundle and without signing. Its
   `beforeBuildCommand` builds the help site (`docs/`) and the frontend, so a broken help page fails here.
7. Linux only: `cargo deny check` (licences and advisories, `deny.toml`)

Toolchains: the pinned Rust (`rust-toolchain.toml`), Node 24, pnpm 12. LibRaw is vendored C++ that `crates/libraw` compiles: Linux gets
`g++` from `build-essential`, macOS has clang, Windows the Visual Studio C++ tools of the runner image. Linux also installs the Tauri
libraries (`libwebkit2gtk-4.1-dev` and friends). All actions are pinned by commit SHA with the version as a comment.

## Secrets (set up once)

The certificate and the API key are the same as for `SidereaPlanets` and `SidereaShow` (they belong to the team, not to the app), so the easy
way is **organization secrets** in `SidereaSuite` with access for `SidereaStack`: Settings of the organization, Secrets and variables, Actions
(`gh secret set <NAME> --org SidereaSuite --repos SidereaStack`); the alternative is one repository secret each:
`gh secret set <NAME> --repo SidereaSuite/SidereaStack`. The provisioning profile is specific to this app. Nothing of this belongs into the repo.

| Secret | Content |
|---|---|
| `APPLE_CERTIFICATE` | the "Developer ID Application" certificate with its private key as `.p12`, base64 encoded |
| `APPLE_CERTIFICATE_PASSWORD` | the password the `.p12` was protected with on export |
| `APPLE_SIGNING_IDENTITY` | name of the certificate: `Developer ID Application: <Name> (75QWYYP7DB)` |
| `APPLE_API_KEY` | key ID of the App Store Connect API key (ten characters) |
| `APPLE_API_ISSUER` | issuer ID of the same key (a UUID) |
| `APPLE_API_KEY_CONTENT` | content of `AuthKey_<ID>.p8`, including the `-----BEGIN PRIVATE KEY-----` lines |
| `APPLE_PROVISIONING_PROFILE` | the Developer ID provisioning profile of `de.kuhlmay.siderea.stack`, base64 encoded |
| `TAURI_SIGNING_PRIVATE_KEY` | the updater key of this app (its own, not shared with the other apps), content of the key file |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | the password of that key |

The first job (`preflight`) stops the run with a list of the missing ones before any draft exists and before a macOS runner starts.
Windows and Linux need only the updater key.

**Updater key.** Made once, on Philipp's Mac; the private half never leaves the key file and the secret:

```bash
pnpm --dir tauri tauri signer generate -w ~/.tauri/siderea-stack.key     # asks for a password
gh secret set TAURI_SIGNING_PRIVATE_KEY --repo SidereaSuite/SidereaStack < ~/.tauri/siderea-stack.key
gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --repo SidereaSuite/SidereaStack
```

The public half (`~/.tauri/siderea-stack.key.pub`) is not secret: it goes into `plugins.updater.pubkey` of
`tauri/src-tauri/tauri.release.conf.json` and into the `stack` entry of Siderea Launcher's `catalog.json`.
**Keep a backup of the key file.** Without it no release can be signed for the installed apps; a new key makes every installed copy deaf
to updates until the launcher's catalog carries the new public key.

**Export the certificate.** Keychain Access, login, "My Certificates": expand "Developer ID Application: … (75QWYYP7DB)" (the private key has
to hang below it), right-click, "Export", format `.p12`, set a password. Then:

```bash
base64 -i Certificate.p12 | gh secret set APPLE_CERTIFICATE --org SidereaSuite --repos SidereaStack
gh secret set APPLE_CERTIFICATE_PASSWORD --org SidereaSuite --repos SidereaStack      # asks for the value
security find-identity -v -p codesigning                                              # shows the name for APPLE_SIGNING_IDENTITY
```

Delete the `.p12` afterwards. A `.dmg` needs only the Application certificate, not the "Developer ID Installer" one of the old PKG.

**API key for notarization.** appstoreconnect.apple.com, Users and Access, Integrations, App Store Connect API, Team Keys, "Generate API Key"
with the role "Developer". The key ID is in the list, the issuer ID above it. The `.p8` can be downloaded **once**: keep it (password
manager). The key replaces the Apple ID with an app-specific password.

```bash
gh secret set APPLE_API_KEY --org SidereaSuite --repos SidereaStack              # key ID
gh secret set APPLE_API_ISSUER --org SidereaSuite --repos SidereaStack           # issuer ID
gh secret set APPLE_API_KEY_CONTENT --org SidereaSuite --repos SidereaStack < AuthKey_XXXXXXXXXX.p8
```

(If an Apple ID with an app-specific password is preferred instead, Tauri also reads `APPLE_ID`, `APPLE_PASSWORD` and `APPLE_TEAM_ID`; the
workflow would have to pass those and `preflight` check them. The API key is the choice of the sibling repositories.)

**Provisioning profile.** `tauri/src-tauri/Entitlements.plist` carries the iCloud keys (the viewer mirror). They are restricted
entitlements: a Developer ID app with them only launches when a matching profile is embedded as `Contents/embedded.provisionprofile`. The
workflow decodes the secret, checks it (application identifier `75QWYYP7DB.de.kuhlmay.siderea.stack`, container
`iCloud.de.kuhlmay.siderea`, not expired) before the build, and embeds it through a config override (`bundle.macOS.files`), as
`scripts/package-tauri.sh` does. After the build a step checks that the profile is in the app and that the signed entitlements contain
`com.apple.developer.icloud-container-identifiers`. The profile is the "Mac Team Direct" one for the bundle id (created once at
developer.apple.com, Profiles, Distribution, Developer ID; `scripts/package-tauri.sh` prints the steps when it is missing). Xcode keeps the
file in `~/Library/Developer/Xcode/UserData/Provisioning Profiles` under a UUID name; pick the right one by its content, not its name:

```bash
dir="$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles"
for f in "$dir"/*.provisionprofile; do
  security cms -D -i "$f" > /tmp/profile.plist 2>/dev/null || continue
  [ "$(plutil -extract Entitlements.com\\.apple\\.application-identifier raw /tmp/profile.plist 2>/dev/null)" = "75QWYYP7DB.de.kuhlmay.siderea.stack" ] \
    && echo "$(plutil -extract ExpirationDate raw /tmp/profile.plist)  $f"
done; rm -f /tmp/profile.plist
base64 -i "<the file with the latest expiry>" | gh secret set APPLE_PROVISIONING_PROFILE --repo SidereaSuite/SidereaStack
```

A profile is valid for a limited time; when it expires, the run stops in `Prepare the provisioning profile`: renew it at
developer.apple.com, download and open it, and set the secret again.

## Cutting a release

1. **Set the version** to the same number in the root `Cargo.toml` (`[workspace.package]`, which `stack-app` inherits), `Cargo.lock`,
   `tauri/package.json` and `tauri/src-tauri/tauri.conf.json` (it reads `package.json`). `scripts/check-version.sh v<version>` checks all of
   them; the run stops in `preflight` when the tag does not match.
2. **Changelog:** `docs/whats-new.md` (English), a section `## <version> — <date>`. Its body becomes the text of the release; the
   `<Badge>` lines are dropped and links to help pages (`/guide/...`) point to `https://docs.siderea.de`. A pre-release such as
   `1.0.0-rc.1` takes the section `## 1.0.0-rc.1` or, if there is none, the one of `1.0.0`. Without any section the draft gets the
   placeholder "Release notes will follow." and the log shows a warning, so edit the draft before publishing. A note on the unsigned Windows
   files (SmartScreen: "More info → Run anyway") is appended to every release text. The German page is not used.
3. **Check locally** like CI does: `scripts/check-rust.sh`, `pnpm --dir tauri typecheck`, `pnpm --dir tauri test`.
4. **Commit and tag:** `git tag -a v<version> -m "Siderea Stack <version>"`.
5. **Push:** `git push origin <branch> v<version>`. `RELEASES_ENABLED` has to be `true`. The run takes about 45 to 90 minutes (the
   universal Mac build compiles twice with LTO; notarization adds a few minutes).
6. **Check the draft** (Releases, draft `Siderea Stack <version>`): every file of the table above is there, the text is right,
   `SHA256SUMS.txt` exists. Open the `.dmg` on a Mac: Gatekeeper must not warn (`spctl -a -vv -t exec "/Applications/Siderea Stack.app"`
   says "Notarized Developer ID") and the app must start (it does not without the profile). Start the installer on Windows (SmartScreen
   will warn, see below) and the AppImage on Linux at least once.
7. **Publish** ("Publish release").

**Test tag.** The same with a pre-release: tag `v1.0.0-rc.1` on a commit whose version files say `1.0.0`. `scripts/check-version.sh` compares
the whole version and would reject `1.0.0-rc.1`, so `preflight` hands it the tag without the suffix (`v1.0.0`). The draft is named
`Siderea Stack 1.0.0-rc.1` and marked as a pre-release (a tag with a `-`); the files inside are named `1.0.0`, because the version files
and so the bundles are. Afterwards delete draft and tag: `gh release delete v1.0.0-rc.1 --cleanup-tag --yes`, and the local tag with
`git tag -d v1.0.0-rc.1`.

**The run is red.** The jobs are independent; "Re-run failed jobs" repeats only the red ones and reuses the same draft (files with the same
name are replaced). If notarization is rejected, the submission ID is in the log; `xcrun notarytool log <id> --key … --key-id … --issuer …`
names the reason. To move the tag: `gh release delete v<version> --cleanup-tag --yes` (draft and remote tag), `git tag -d v<version>`, tag again.

## Local fallback

`scripts/package-tauri.sh <version>` builds, signs and notarizes the Mac app on Philipp's Mac with the Developer ID certificate in the
keychain and the profile Xcode keeps, from the tag `v<version>`. It is the way to check a signing problem without waiting for a runner, or
to ship the Mac app when the workflow is switched off. What it produces and what it needs: the header of the script.

## Signing on Windows

The Windows installer and the portable exe are **unsigned** (decision: 1.0 ships unsigned): SmartScreen warns on the first start
("Windows protected your PC"), and some browsers flag the download. The release text says so ("More info → Run anyway") and
`SHA256SUMS.txt` lets users check the files. Free signing for open source projects (SignPath Foundation) needs an application with review
and adds a submit and approval step to `release.yml`; it is an option for later, and its current terms have to be looked up first.

## Things that only a real run can show

- That the config override with `bundle.macOS.files` embeds the profile when `tauri-action` passes it in `args` (it works with
  `tauri build` in `scripts/package-tauri.sh`), and that the signed app passes the "Verify profile and entitlements" step.
- That the Windows runner builds LibRaw (vendored C++) and the app with `+crt-static` (`.cargo/config.toml`).
- That the tests of all three systems pass; the Rust tests have run on macOS only.
- That the portable ZIP starts: the folder layout of `catalogs/` and `help/` next to the exe is derived from `bundle.resources`.
- Disk space and time on the Linux runner (the "Free disk space" step is copied from `../SidereaShow`), and the 45 to 90 minutes for the macOS build.
- That the organization secrets reach `SidereaStack`.
