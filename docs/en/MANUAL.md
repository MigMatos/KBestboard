# User manual

## Start and persistence

Extract the portable ZIP before running `KBestboard.exe`; do not run from inside an archive. First launch asks about per-user Windows startup. The editor can close while the engine remains in the tray. Use **Exit engine** in the tray to stop it. No service or administrator installation is required. Moving the portable changes its startup path: disable and re-enable startup in Settings.

Settings and profiles live in `data/config.json`, consent in `data/permissions.json`, user effects in `data/effects/`, optional preview layouts in `data/layouts/`, and local diagnostic logs in `data/logs/`. Back up `data/` before upgrading. Never upload it with a bug report without reviewing/redacting it.

## Connect

Only the descriptor-confirmed K500-B94 RGB wired revision can receive physical output. Its streaming/music mode must already be enabled, and other lighting controllers must be closed. Press **Connect RGB**. Unknown devices are not probed with arbitrary commands. Disconnect/reconnect may require restoring streaming mode. Bluetooth/2.4 GHz, Mixed Light and Pro/F revisions are not automatically treated as this transport.

## Profiles and layers

Selecting a profile changes the editor; **Use profile** changes the active keyboard profile. **Automatic** returns to application rules. General is the fallback. Primary profile selection contains user profiles and group headers, never a flat list of external subprofiles. Selecting a group opens an adjacent child selector. Manage/revoke external groups under Extensions.

Add effects as layers or explicitly replace a composition with a library scene. Edit color, animation, zone and source in the inspector. Masks/exclusions select keys; **Keep off** imposes black after composition. Normal, additive, multiply, screen, maximum, brightness-reference, color-preserving, difference and inversion blends are available. **Configure selection** edits a reversible draft.

Breathing has a full period and configurable minimum/maximum intensity. Cycle steps can each contain multiple layers and repeat in order. Entry/exit checkboxes and timeline live beside the preview; their inspector edits duration, origin, shape and color. Reactive actions support key/chord press/release, delay, cooldown and composition policies. Macros/key remapping are not exposed in this release.

## Preview and capture

The preview displays logical colors before the final USB brightness ceiling. **View on keyboard without saving** temporarily leases the editor's draft; disabling, minimizing, closing or losing its heartbeat restores saved behavior. Saving is explicit. Close with changes offers save/discard/continue.

Profile Configuration can override brightness, rate, audio endpoint/process and screen/window capture. Region coordinates are normalized to the source; drag the crop editor or enter percentages. Missing/minimized sources use fallback. Matching capture sources are shared; different plugin/preview sources are isolated. No audio recordings or screenshots are stored by normal lighting capture.

UI language is independent of key legends. Settings supports English, Spanish, Korean, Simplified Chinese and Russian. Auto legends use Windows input language as a heuristic; select an override when keycaps differ. Custom layouts remain preview-only. Unverified physical layouts are not enabled by choosing a JSON file.

## Troubleshooting

If RGB cannot connect, verify the exact descriptor/revision, streaming mode and competing controllers. Open the developer console with `Ctrl+Shift+D` for local status. Frequency requests do not guarantee USB throughput; transfer time and device limits determine actual output. Never flash another model's firmware to make it look compatible.
