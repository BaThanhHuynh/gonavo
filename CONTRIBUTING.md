# Contributing to Gonavo

Thank you for taking the time to improve Gonavo. Contributions of bug reports, documentation updates, translations and pull requests are welcome.

By participating in this project, you agree to abide by the [Code of Conduct](CODE_OF_CONDUCT.md). All contributions are licensed under the [GNU General Public License v3.0](LICENSE) (`GPL-3.0-only`).

## Before you start

Gonavo aims to stay small, fast and native on Windows:

- Keep dependencies minimal. Do not introduce heavy runtimes, background web engines or telemetry.
- Respect Windows security boundaries. Never weaken NTFS access checks, named-pipe impersonation or SHA-256 update verification.
- Keep user-facing text localized across all nine supported languages in `src/i18n.rs` (English, Vietnamese, Simplified Chinese, Japanese, Russian, Korean, Spanish, French and German), and keep layout tests passing at all DPI scales.
- Open an issue first for large features or architectural changes so we can agree on scope before you invest significant time.

## Reporting bugs and requesting features

- For bugs, use the [Bug report](https://github.com/qivarnq3g/gonavo/issues/new?template=bug_report.yml) form and include your Gonavo version, Windows version, edition (Installer or Portable) and steps to reproduce.
- For feature ideas, use the [Feature request](https://github.com/qivarnq3g/gonavo/issues/new?template=feature_request.yml) form and describe the workflow problem you want to solve.
- For security vulnerabilities, do not open a public issue. Follow [SECURITY.md](SECURITY.md) instead.

## Development setup

You need Windows 10 or 11 (x64), the current stable Rust toolchain (`x86_64-pc-windows-msvc`), and Visual Studio Build Tools with the "Desktop development with C++" workload.

```powershell
git clone https://github.com/qivarnq3g/gonavo.git
cd gonavo
cargo test --locked
```

To build release binaries in a regular (non-administrator) terminal and run the search window without installing the service:

```powershell
cargo build --release --locked
cargo run --release -- launch
```

If you need to test the Windows indexing service locally, run `.\target\release\gonavo.exe install` in an elevated PowerShell window after building.

## Pull request checklist

1. Fork the repository and create a focused branch from `main`.
2. Add or update unit and integration tests covering your change.
3. Run the exact checks enforced by CI:

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

4. If your change affects the search window, Settings window, context menu or Liquid Glass shaders, test it visually across Light and Dark modes and attach before/after screenshots to the pull request.
5. Keep commits focused and describe why the change is needed, not just what lines changed.

Release versions, `CHANGELOG.md` release sections and Git tags are managed by the maintainer when cutting a release.
