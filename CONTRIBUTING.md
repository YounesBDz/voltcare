# Contributing to VoltCare

Thank you for helping improve **VoltCare**!

## Development Prerequisites

- Windows 10/11 (`x86_64`) for live mode (Linux/macOS work for fixture `--root` mode & unit tests)
- Rust stable toolchain (`rustup.rs`)

## Local Checks Before Opening a PR

```powershell
cargo fmt --check
cargo clippy --workspace -- -D warnings
cargo test --workspace
```

All pull requests must pass `cargo fmt --check`, `cargo clippy --workspace -- -D warnings`, and `cargo test --workspace` with zero warnings.

## Design Rules

- Keep VoltCare **100% offline** with zero telemetry or network dependencies.
- Keep destructive actions (`clean`, `boost`) **dry-run by default** (`--apply` required to mutate).
- Never follow symlinks/reparse points in file walks.
- Document any CLI or JSON schema changes in `spec/SPEC.md` and `docs/`.
