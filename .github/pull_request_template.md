## What and why

<!-- What does this change, and why? Link the issue if there is one. -->

## Checklist

- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` pass
- [ ] `pnpm --dir tauri test` and `pnpm --dir tauri typecheck` pass
- [ ] `cargo deny check` passes; new dependencies are GPL-compatible
- [ ] New or changed behaviour has a test that fails without the change
- [ ] The user documentation in `docs/` is updated in English and German where the change affects it (and `whats-new.md` in both languages); new texts of the interface are in the `locales/` files for both languages
- [ ] New features are in the Rust crates and the Tauri app (Swift and Windows take bug fixes only)
- [ ] Commit messages follow `[TYPE] SIDEREA-N - Message` (external contributors may omit the ticket)
