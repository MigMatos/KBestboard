# Development and release

## Local workflow

Windows x64 needs Rust/MSVC 1.88+, Windows SDK `fxc.exe`, .NET Framework 4.8 compiler and Python 3.11+. The effect crate can be used/tested independently on other platforms. Run `scripts/build.ps1 -Release`; use `-Offline` only when dependencies are cached. The script creates the original project icon, compiles the shader and embeds the five catalogs. Generated assets stay ignored.

```powershell
cargo fmt --all -- --check
cargo test --workspace --locked --release
cargo clippy --workspace --locked --release -- -D warnings
python scripts/check_locales.py
python scripts/check_publication.py
python tests/integration.py --host dist/KBestboard-1.2.0/kbestboard-host.exe --output test-output/local
python tests/api_v11.py --host dist/KBestboard-1.2.0/kbestboard-host.exe
python tests/portability.py --host dist/KBestboard-1.2.0/kbestboard-host.exe
```

Fixtures always use `--no-lighting`, their own pipe and temporary data. `--test-signals` exposes fixture-only consent/key queues **only together with physical output disabled**; it is not a production access path. Window capture tests need an interactive local desktop and use a deterministic fixture window, not screenshots of private applications. Never run a physical calibration as a software regression test.

## Documentation and privacy

Public docs live in paired `docs/en` and `docs/es` folders; update both. `AGENTS.md` persists this requirement. Keep all five locale key sets aligned. User settings, assistant state, credentials, captures, downloaded packages and historical builds belong in ignored private folders.

Stage only reviewed source. The source ZIP is generated from `git ls-files` and rechecked; the portable allowlist includes binaries, public examples/manuals, attribution and safe starter configuration. No recursive workspace upload is used. Compiler products, raw manufacturer archives and personal settings are not first-commit material.

## GitHub Actions

Pull requests and `main` build/test without write permission. A `v<workspace version>` tag enables a separate release job after the build passes. Actions are pinned to full commit SHAs, credentials are not persisted in checkout, and only the release job receives `contents:write`. Release assets are the portable ZIP, tracked-source ZIP and SHA-256 files.

For another release, update Cargo/versioned paths, release notes and both manuals together. Push the matching tag after source/privacy checks. Do not call a local build an Actions build; the published artifact provenance must match the actual job.
