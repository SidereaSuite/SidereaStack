# Contributing to Siderea Stack

Thanks for helping. Bug reports, feature ideas, documentation fixes and pull requests are all welcome. For a larger change, open an
issue first so we can agree on the direction before you spend time on it.

Siderea Stack is licensed under the GPL-3.0-or-later. By contributing you agree that your contribution is licensed the same way.

## Where to work

Siderea Stack is a Rust workspace (`crates/`) with a Tauri 2 app (`tauri/`). Only the iOS viewer (`AppMobile/`,
`Packages/SidereaViewerKit`) is Swift. The earlier Swift Mac app and the Windows app are gone from `main`; their last state is the tag
`v0.9.1`.

## Setup

Prerequisites (Rust through rustup, Node.js, pnpm, a C++ compiler, the Tauri system libraries) are listed in the
[README](README.md#build-from-source).

```bash
git clone https://github.com/SidereaSuite/SidereaStack.git
cd SidereaStack
cd tauri && pnpm install
```

## Development commands

```bash
cd tauri && pnpm tauri dev                # run the app with hot reload
cargo test --workspace                    # Rust: the crates and the app shell
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
pnpm --dir tauri test                     # front end tests (vitest)
pnpm --dir tauri typecheck                # vue-tsc
scripts/check-rust.sh                     # fmt, clippy, tests and the crate dependency rule in one go
cargo deny check                          # licences and advisories of the Rust crates
pnpm --dir docs build                     # the documentation site
```

`cargo deny` comes from [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) (`cargo install cargo-deny --locked`).
Do not start the debug binary of the app directly: a debug build waits for the Vite dev server, which `pnpm tauri dev` starts.

## Before you open a pull request

Run this locally first so the pull request starts green:

- [ ] `cargo fmt --all --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] `pnpm --dir tauri test` and `pnpm --dir tauri typecheck`
- [ ] `cargo deny check`

Tests that need image files which are not in the repository skip themselves and pass.

Rules for the code:

- The crate dependency rule holds (`scripts/check-crate-deps.sh`): `stack-core` depends on nothing; `-io`, `-modules` and `-astrometry`
  only on `-core` and never on each other. Modules do not read files, readers do not process.
- Only `stack-libraw` may contain `unsafe` code.
- TypeScript is strict: no `any`.
- Code comments are in English.
- New or changed behaviour comes with a test that fails without the change.
- Keep a change focused. Do not mix a refactoring with a bug fix.
- A new processing function is one file plus one registry line, with no UI code: see `crates/modules/ADDING_A_MODULE.md`.

## Dependencies and licences

Every new dependency has to be compatible with the GPL-3.0-or-later. Rust crates are checked by `cargo deny` against the list in
`deny.toml`. If a licence is missing from the list, check it against the
[GNU license list](https://www.gnu.org/licenses/license-list.html) and explain it in the pull request before adding it. A licence goes
into `deny.toml` and `about.toml` together. Prefer a small amount of own code to a large dependency for one function.

## User documentation

The user documentation lives in `docs/` (VitePress), English at the root and German under `docs/de/`. When a change affects what users
see or do (buttons, texts, shortcuts, steps, values), update both languages in the same pull request and add a line to
`docs/whats-new.md` and `docs/de/whats-new.md`. The rules are in [`docs/README.md`](docs/README.md).

## Translations

The interface is available in English (the source) and German; user-visible text of the Tauri app and of the crates lives in
`locales/{en,de}.json` files (`tauri/src/locales/`, `crates/<crate>/locales/`), see `tauri/README.md`. Corrections to a translation are
welcome, from a pull request or from an issue that names the text and your better wording.

## Commits

```
[TYPE] SIDEREA-N - Message in English
```

- Types: `[TASK]`, `[FEATURE]`, `[BUGFIX]`. Put `!!!` in front for a breaking change.
- `SIDEREA-N` is the maintainer's ticket key. **External contributors may leave the ticket out**, for example
  `[BUGFIX] Fix the crash when a FITS file has no header`; the maintainer adds the key when merging.
- Imperative mood, no full stop, details in the body.

## Reporting bugs and ideas

Use the issue forms: a bug report asks for your system, the app version and the steps to reproduce. Please do not attach large image
files to an issue; describe them and offer a link or a short excerpt instead.
