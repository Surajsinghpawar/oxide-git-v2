# Contributing to OxideGit

Thanks for helping improve OxideGit!

## Architecture
- `crates/oxide-core` — pure Rust Git & GitHub backend (**no UI dependencies**, no C dependencies where avoidable). Use `gix` for fast read paths and the `git` CLI for write safety.
- `crates/oxide-app` — native **GPUI 0.3.0** desktop UI. Keep all Git work on background threads; never block the UI thread.

## Development & Verification
Always use the shared Cargo target directory on Windows:
```powershell
$env:CARGO_TARGET_DIR = 'C:\Users\suraj\.gemini\antigravity\scratch\oxide-git-bench\target'
cargo test -p oxide-core
cargo test -p oxide-app
cargo build --release -p oxide-app
```

## Benchmarks
Check performance budgets against `DESIGN_RULES.md`:
```powershell
cargo run --release -p oxide-core --example bench_v1 -- --check
```

## Guidelines
- Confirm every destructive action (`reset --hard`, `force push`, `clean`, `delete branch`).
- Add smart tooltips in `crates/oxide-app/src/tooltips.rs` for any new interactive control.
- Never log raw API keys, tokens, or credentials — pass diagnostics through `oxide_core::service::redact_secrets()`.
- Add unit or integration tests in `crates/oxide-core/tests/repo_suite.rs` for new Git operations.
