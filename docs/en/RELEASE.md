# KBestboard 1.2.1 — lighting recovery and portable startup

- Show global pause in the editor's live status, independently of USB connection state.
- Identify the active host's editor when another portable folder receives an API error; offer a handoff without changing permissions.
- Recover transient USB removal, including `0x800701B1`, with bounded retries, descriptor revalidation and fresh frames. Manual disconnect, a changed identity or competing controller stops recovery.
- Keep one USB operation in flight, bound cancellation, prevent concurrent senders and adapt USB pacing independently of capture/render rates.
- Isolate native audio/video capture in a supervised child with fallback and bounded recovery. Add an optional global physical rate limit covering external subprofiles.
- Add `--diagnose-devices --no-lighting` for read-only descriptor identification and portable, optional screen edge filling/fast transients. Existing configurations keep the new capture options disabled.
- Expand software fixtures for device faults, process identity, different installation folders, variable layouts and capture crashes/hangs. Keep five offline catalogs and paired manuals aligned.

## Compatibility and upgrade

The effect core supports validated layouts and independent `FrameSink` hosts. Fixtures cover 61, 87, 94, 104, 108 and 128 keys. USB discovery does not depend on a personal device instance, serial number, account or installation path.

Physical output remains limited to the compiled K500-B94 RGB wired adapter: VID `258A`, PID `0049`, revision `0103`, vendor interface/usage and 382-byte feature report. Mixed Light, F/Pro and wireless transports remain research-only. Other physical devices require their own verified adapters; a preview geometry does not establish USB support.

Back up `data/`, exit the old host from the tray and extract the new portable to a writable folder. Preserve your own `data/`; never overwrite it with the archive's clean starter configuration. Open the editor beside its host. If effects are paused, clear **Pause lighting and capture** in Settings and save. Deliberate pause and permission choices are preserved.

Windows portable/source ZIPs and SHA-256 checksums are published by the validated version-tag GitHub Actions run after software checks. Fixtures never write lighting or inject input. See [validation](VALIDATION.md) and the [Spanish release notes](../es/RELEASE.md).
