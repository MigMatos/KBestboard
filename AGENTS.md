# KBestboard contributor instructions

- Maintain public documentation in **English and Spanish together**. Each `docs/en/<name>.md` must have `docs/es/<name>.md`; keep headings, examples, API fields and compatibility status in sync. Root README is English and links to the Spanish README. A documentation change is incomplete until both languages are updated.
- Never commit `data/`, personal configuration, logs, captures, raw driver downloads, build output, assistant state directories, credentials or machine paths. Run `python scripts/check_publication.py` before a commit or release.
- Keep the five offline UI catalogs (`en`, `es`, `ko`, `zh-CN`, `ru`) aligned. Do not translate protocol IDs, executable paths or user-authored names. No online translation dependency at runtime.
- Physical USB output is enabled only for the compiled, descriptor-checked K500-B94 adapter. A similar case, product name, wireless mode, JSON geometry or color projection is never evidence of transport compatibility. Record research-only devices explicitly.
- The effect crate must remain independent of Windows and USB. New hosts implement `FrameSink`; they must validate frame length and layout before device I/O. Do not add arbitrary raw HID commands to the public API.
- New effect/plugin features need portable examples and paired manuals. Keep application subprofiles separate from user profiles; plugin output is always clipped to the approved key reservation.
- Keep MIT attribution and CREDITS.md. Be clear about human, Codex and Claude contributions; do not invent per-line authorship or contribution percentages for the imported snapshot.
- Use test fixtures with `--no-lighting`. Never activate physical output, inject input or execute downloaded manufacturer installers as part of CI/security checks.
- Build with `scripts/build.ps1`; generated icons/shaders belong under ignored paths. GitHub Actions releases must use a validated version tag, read-only build permissions, pinned actions and a separate release job.
