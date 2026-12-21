# Development and release

## Local workflow

Windows x64 needs Rust/MSVC 1.88+, Windows SDK `fxc.exe`, .NET Framework 4.8 compiler and Python 3.11+. The effect crate can be used/tested independently on other platforms. Run `scripts/build.ps1 -Release`; use `-Offline` only when dependencies are cached. The script creates the original project icon, compiles the shader and embeds the five catalogs. Generated assets stay ignored.

```powershell
cargo fmt --all -- --check
cargo test --workspace --locked --release
cargo clippy --workspace --locked --release -- -D warnings
python scripts/check_locales.py
python scripts/check_publication.py
python tests/integration.py --host dist/KBestboard-1.2.1/kbestboard-host.exe --output test-output/local
python tests/api_v11.py --host dist/KBestboard-1.2.1/kbestboard-host.exe
python tests/portability.py --host dist/KBestboard-1.2.1/kbestboard-host.exe
python tests/startup.py --host dist/KBestboard-1.2.1/kbestboard-host.exe
```

Fixtures always use `--no-lighting`, their own pipe and temporary data. `--test-signals` exposes fixture-only consent/key queues **only together with physical output disabled**; it is not a production access path. Window capture tests need an interactive local desktop and use a deterministic fixture window, not screenshots of private applications. Never run a physical calibration as a software regression test.

The startup fixture omits `--test-signals` and compiles console clients using the production editor bridge. It verifies the bundled editor's access, another folder's immediate host-location error, denial of other internal operations and unchanged consent. RGB fixtures simulate `ERROR_NO_SUCH_DEVICE` (`433`) and verify descriptor matching without opening hardware. For a separate read-only local inventory, use `--diagnose-devices --no-lighting --out device-diagnostics.json`; it exits before normal startup and never opens a writable HID handle.

## Documentation and privacy

Public docs live in paired `docs/en` and `docs/es` folders; update both. `AGENTS.md` persists this requirement. Keep all five locale key sets aligned. User settings, assistant state, credentials, captures, downloaded packages and historical builds belong in ignored private folders.

Stage only reviewed source. The source ZIP is generated from `git ls-files` and rechecked; the portable allowlist includes binaries, public examples/manuals, attribution and safe starter configuration. No recursive workspace upload is used. Compiler products, raw manufacturer archives and personal settings are not first-commit material.

## GitHub Actions

Pull requests and `main` build/test without write permission. A `v<workspace version>` tag enables a separate release job after the build passes. Actions are pinned to full commit SHAs, credentials are not persisted in checkout, and only the release job receives `contents:write`. Release assets are the portable ZIP, tracked-source ZIP and SHA-256 files.

For another release, update Cargo/versioned paths, release notes and both manuals together. Push the matching tag after source/privacy checks. Do not call a local build an Actions build; the published artifact provenance must match the actual job.

## Capture and output reliability

Capture/render pacing does not inherit the physical USB ceiling. The render loop samples at its requested/adaptive rate; physical submissions keep their own deadline. Full-monitor samples carry their source aspect ratio to optional portable processing in `screen_spatial`: corner memory never delays full-black frames, and adaptive smoothing passes hard/local flashes immediately. Options default off for existing profiles and do not alter capture mode or crop. Core tests cover spatial geometry, corner expiry, black/white flashes and backward-compatible validation.

Native audio/video resources live in one supervised `--capture-worker --no-lighting` child of the host executable. This private mode branches before normal startup and cannot initialize lighting, tray, input hooks or public IPC. The parent uses inherited anonymous pipes, bounded length-prefixed JSON and revision/source identifiers. It shares equivalent sources, keeps the latest samples, and performs easing/composition independently. A Windows kill-on-close job contains the child if the parent exits. A four-second progress watchdog and three delayed retries contain native exceptions and stalled capture calls; changing sources or internal `retry_capture` resets the budget. Do not attempt to catch foreign native exceptions with Rust `catch_unwind`.

RGB uses a latest-frame mailbox, monotonic deadlines without catch-up bursts, a four-second USB timing window and gradual rate recovery. Descriptor checks and the exclusive device lock remain mandatory on every reopen. Cancellation requests target the dedicated synchronous I/O thread; the old device/lock must remain owned until its operation completes. Uncancellable I/O blocks reopening rather than permitting concurrent senders. Diagnostics use a bounded asynchronous log writer.

Run `python tests/reliability.py --host dist/KBestboard-1.2.1/kbestboard-host.exe` for isolated helper-exit and helper-hang fixtures. `--capture-test-fault exit|hang` requires both `--no-lighting` and `--test-signals`; it is not a production recovery interface. Rust fixtures use fake output devices and virtual timing for queue saturation, slow success, retry classification, fresh frames after reopening and rate recovery. They never open USB. Window capture regression remains `tests/capture_v11.py` with its deterministic window fixture.
