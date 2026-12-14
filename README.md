<img src="assets/keycap.svg" width="80" alt="KBestboard keycap logo">

# KBestboard

Portable RGB lighting studio for Windows, with a reusable Rust effect engine and a native WPF editor. **The physical adapter currently targets the tested Machenike K500-B94 RGB USB revision only.** Similar names and cases do not imply protocol compatibility.

[Español](docs/es/README.md) · [Manual](docs/en/MANUAL.md) · [API and plugins](docs/en/API.md) · [Compatibility research](docs/en/COMPATIBILITY.md) · [Credits](CREDITS.md)

## Download and run

Download the Windows x64 **portable ZIP** from [Releases](https://github.com/MigMatos/KBestboard/releases), extract it to a writable folder, and open `KBestboard.exe`. On first launch, choose whether to start with Windows. Closing the editor leaves the engine in the system tray; use its tray menu to exit completely. Startup is per-user and can be changed in Settings.

The keyboard must already be in its volatile streaming/music lighting mode before connecting RGB. Close other lighting controllers. KBestboard does not flash firmware or persist lighting in the device. Unknown USB revisions and unverified transports remain blocked.

## Features

- Layers, masks, palettes, color/brightness blends, full 0–255 output range, configurable breathing envelopes and cycle compositions.
- Entry/exit transitions edited alongside the keyboard preview; reactive key/chord lighting and timed actions.
- Profiles with their own brightness, effect/capture rates, audio device/process, application-window capture and crop region.
- Local, process-bound API consent: permanent, current engine session, time-limited or denied. Application subprofiles stay separate from user profiles. A grouped profile opens an adjacent subprofile selector.
- Reserved-key plugins with per-profile allowlists and schedules. Partial frames and per-key blending are supported.
- English, Spanish, Korean, Simplified Chinese and Russian UI catalogs, loaded offline. AMOLED and light themes. Original project keycap icon and schematic keyboard drawing.
- Descriptor-based hardware matching, Spanish/English/Russian legend overlays, validated custom preview layouts and a transport-free effect crate for other hosts. Fixed-emitter color projection is available to adapter developers; it does **not** establish device support.
- Optional Claude Code indicator bridge, developer console and versioned software tests. Macro editing is hidden in this release.

## Build

Requirements: Windows x64, Rust 1.88+ / MSVC, Windows SDK shader compiler, .NET Framework 4.8 compiler and Python 3.11+. No browser runtime, administrator installation or paid service is required.

```powershell
powershell -ExecutionPolicy Bypass -File scripts/build.ps1 -Release
cargo test --workspace --locked --release
cargo clippy --workspace --locked --release -- -D warnings
python scripts/check_publication.py
python scripts/check_locales.py
python scripts/package.py --portable dist/KBestboard-1.2.0
```

GitHub Actions builds/test packages on pull requests and `main`. A matching `v1.2.0` tag publishes the first release after checks pass. Build products and personal data are ignored and never committed. The public source archive uses Git's tracked-file list, not an unrestricted directory walk.

## Extend and contribute

Read [effects](docs/en/EFFECTS.md), [plugins and API](docs/en/API.md), [keyboard adapters](docs/en/ADAPTERS.md), [localization](docs/en/LOCALIZATION.md), [security](docs/en/SECURITY.md) and [development](docs/en/DEVELOPMENT.md). Update English and Spanish manuals together; the persistent repository rule is in [AGENTS.md](AGENTS.md).

MIT licensed: free use, modification and distribution with attribution. This is a human-led, AI-assisted project; [CREDITS.md](CREDITS.md) distinguishes the owner, OpenAI Codex and Anthropic Claude without inventing contribution percentages. Not affiliated with or endorsed by any keyboard manufacturer.
