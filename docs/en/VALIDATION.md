# Release validation

Version 1.2.0 was checked with isolated Windows software fixtures before publication:

- 44 Rust tests across the core, host and optional bridge; formatting and Clippy with warnings rejected.
- IPC/configuration/editor integration: revision conflicts, invalid packages, preview ownership, persistence, four navigation tabs and transition/cycle/action dialogs.
- API consent, process-bound tokens, expiration/revocation, reserved-key isolation, partial frames, per-key blends and rapid scene changes.
- Application-window capture with left/right normalized crops, minimized-source fallback and an independent plugin capture source.
- Five offline editor locales, format-placeholder parity, grouped profile choices and preservation of user-authored names.
- A custom 104-key layout and 61/87/94/104/108/128-key engine fixtures; custom and research geometry never grant physical access.
- Visible animated preview measured approximately 55.7 paints/second on the local test desktop. This is one observation, not a guaranteed frame rate. The fixture brings its own window forward to avoid Windows occlusion throttling.
- Tracked-file privacy checks and paired English/Spanish documentation checks.

Every software fixture disables physical lighting; no HID writes or synthetic input are part of these checks. Manufacturer-package research uses static extraction only. Language drafts and newly researched hardware variants still require community/hardware review. GitHub Actions repeats the release checks; its run status is the authoritative record for the published build.

## Reliability regression checks

Version 1.2.1 adds descriptor/interface fixtures with independent unit/host identities, rejection of mouse and other-model interfaces, and a simulated `ERROR_NO_SUCH_DEVICE` disconnect. No personal USB instance, serial number or machine path is a compatibility criterion. `tests/startup.py` checks the production editor bridge from two installation folders without `--test-signals`, preserving process authentication and consent. IPC integration checks saved pause/resume status and the portable capture example. The release workflow also tests the effect core on Linux without Windows/USB dependencies.

The reliability changes add tests for latest-frame replacement, missed deadlines without bursts, bounded retries, cancellation decisions, disconnecting during backoff, slow successful transfers, recovery with a fresh frame after closing the old device, expiry of timing outliers, and global limits across external overrides. The workspace now contains 61 Rust tests.

`tests/reliability.py` deliberately exits or hangs only the isolated capture child, verifies that independent animation and IPC continue, exhausts the three delayed retries, exercises explicit retry and checks child termination when its parent exits. Both cases use `--no-lighting --test-signals`. These checks validate software containment, not a USB driver's cancellation behavior or guaranteed frame rate under every system load. The actual window-capture fixture still covers crops, minimized fallback and independent plugin sources. Physical smoothness remains a separate observation on the confirmed device.
