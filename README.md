# Siderea Stack

Siderea Stack is a free app for stacking and processing astrophotography images. Import light, dark, flat and bias frames into a
project, analyze them and weed out the bad ones, stack them, then stretch, finish and export the result. It is inspired by
professional astro processing tools and deliberately much smaller. Free software under the GPL-3.0-or-later.

User documentation (English and German): <https://docs.siderea.de>. The same pages are inside the app under Help.

## Layout

Siderea Stack is written in Rust with a Tauri 2 and Vue 3 front end: one app for macOS, Windows and Linux (epic SIDEREA-229, ticket
SIDEREA-260). It replaced the earlier SwiftUI Mac app and the WinUI Windows app; their last state is the tag `v0.9.1`. The iPhone and iPad
app, Siderea Viewer, stays in Swift.

```
crates/            Rust workspace: stack-core, -io, -modules, -astrometry, -session, -stacking, -libraw, -reference, -benchmark
tauri/             The Tauri 2 app: Vue 3 + TypeScript (src) and the Rust shell (src-tauri)
docs/              User documentation (VitePress, English and German)
scripts/           Build, check and maintenance scripts
testdata/          Reference results of the Swift core (v0.9.1) and a RAW fixture, for the Rust tests
AppMobile/         Siderea Viewer for iPhone and iPad (SwiftUI), with the package Packages/SidereaViewerKit
Design/, DESIGN.md App icon, mockups and the design rules ("Carbon")
```

`CLAUDE.md` and `.claude/architecture/` describe the architecture and the conventions in detail; `.claude/CODE_INDEX.md` says where
something lives.

## Build from source

The Rust core and the Tauri app need:

- **Rust** through [rustup](https://rustup.rs/). The toolchain is pinned in `rust-toolchain.toml`; rustup installs it (with clippy
  and rustfmt) the first time you run `cargo` in the checkout.
- **Node.js 22.12 or newer** and **pnpm** (`corepack enable`).
- A **C++ compiler**: the crate `stack-libraw` compiles the bundled LibRaw.
- The system libraries of [Tauri 2](https://tauri.app/start/prerequisites/) for your platform.

```bash
git clone https://github.com/SidereaSuite/SidereaStack.git
cd SidereaStack

cd tauri
pnpm install
pnpm tauri dev          # starts the app with hot reload
```

Do not start the debug binary directly: a debug build expects the Vite dev server, which `pnpm tauri dev` starts for you.

Run the tests and the checks:

```bash
cargo test --workspace      # the Rust crates and the app shell
pnpm --dir tauri test       # front end tests
scripts/check-rust.sh       # fmt, clippy -D warnings, tests, crate dependency rule
cargo deny check            # licences and advisories of the Rust crates
```

Siderea Viewer (iOS) needs Xcode and [XcodeGen](https://github.com/yonaskolb/XcodeGen): `xcodegen generate`, then open
`SidereaStack.xcodeproj` and pick the scheme `SidereaViewer`; its tests run with `swift test --package-path Packages/SidereaViewerKit`.
The documentation site: `pnpm --dir docs dev`.

## Contributing

Bug reports, ideas and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for the setup, the checks a change has to
pass and the commit format.

## License

Siderea Stack is free software under the [GNU General Public License, version 3 or later](LICENSE).

Third-party code and data:

- LibRaw 0.22.2, unmodified, under the LGPL 2.1 (`crates/libraw/vendor/LibRaw`; LibRaw is dual-licensed under the LGPL 2.1
  and the CDDL 1.0, and Siderea Stack uses it under the LGPL 2.1).
- The sky catalogs (Tycho-2, OpenNGC under CC BY-SA 4.0, IAU star names, IAU constellation boundaries): sources and licences in
  [`CATALOG-LICENSES.md`](crates/astrometry/catalogs/CATALOG-LICENSES.md).
- IBM Plex Sans (SIL Open Font License 1.1), the Rust crates and the npm packages: see the
  [third-party licenses](https://docs.siderea.de/guide/licenses) page; the notice for the dependencies is generated with
  [cargo-about](https://github.com/EmbarkStudios/cargo-about) (`about.toml`).
