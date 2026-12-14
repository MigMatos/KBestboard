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
