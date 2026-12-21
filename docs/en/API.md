# Applications, plugins and local API

## Connection and consent

The backward-compatible named pipe is `\\.\pipe\K500Studio-<current-user SID>`. It is local-only and ACL-limited. Messages are UTF-8 JSON preceded by a 4-byte little-endian length, maximum 8 MiB. Read the response using the same framing and acknowledge with byte `01` before closing. Responses contain `ok` and either `result` or `error`. Retry a busy pipe; keep a three-second transfer deadline. `examples/k500_api.py` is a standard-library client with heartbeat and context-manager cleanup.

Start from a long-lived process:

```json
{"op":"api.authorize","id":"org.example.app","name":"Example","kind":"application","keys":[]}
```

A plugin uses `"kind":"plugin"` and explicit key IDs. IDs contain ASCII letters/digits, dot, hyphen or underscore, maximum 128 characters. Never claim a different program's identity. The engine obtains actual PID, process creation time and executable path from the pipe; client-supplied PID/path is not trusted.

Poll the same request every 500 ms while `status` is `pending`. Approved returns a `session`; denied returns no token. Consent choices are permanent, this engine session, 1–8760 hours or denied. Pending expires after 120 seconds. A token is tied to the actual process and cannot be borrowed by another PID. Send a heartbeat every 1.5 seconds; five seconds without traffic, process exit, revocation or grant expiry stops control. Permanent grants identify executable path, not binary signature. Interpreter scripts therefore share an executable identity; use a dedicated executable for independent distribution.

## Operations

Every operation below includes `session`.

| Operation | Fields and behavior |
|---|---|
| `api.capabilities` | Engines, installed scripts, blend IDs, current layout/order, reservations and limits. Query rather than hardcode a key count. |
| `api.heartbeat` / `api.close` | Renew / release session. |
| `api.get` | Own group, profiles and revision; compare fields or missing IDs to detect manual changes. |
| `api.put` | `profile`, `revision`: create/replace a complete subprofile. |
| `api.patch` | `profile_id`, `patch`, `revision`: recursively merge objects; arrays/scalars/null replace values. ID cannot change. |
| `api.delete` | `profile_id`, `revision`: remove one child. |
| `api.activate` | `profile_id` or null, `revision`: choose/deactivate a child. |
| `api.frame` | `colors`: exactly one RGB 0–255 triplet or null per current layout key. A null entry preserves underlying output. Entire null releases the direct frame. Optional `blend`, `opacity`, `blends` (one valid ID/null per key). Frames expire after five seconds even with heartbeat. |

Writes return a new group `revision` and warnings. Re-read after conflicts; do not overwrite user changes with a stale copy. Unknown effect IDs are skipped with explicit warnings; invalid data rejects the write. There are no push events: poll `api.get` at a useful rate. Limits: 128 groups, 64 children/group, 32 layers/scene, 32 actions/profile. Subprofile IDs are globally unique: prefix them with the application ID. External clients cannot edit user/other groups, global settings, macros or remaps. Internal editor/permission/debug operations reject third-party callers.

```python
from k500_api import Client, layer, profile
with Client("org.example.app", "Example") as api:
    group = api.group()
    item = profile("org.example.app.main", "Main", [layer("breathe", (0, 1, .5))])
    item["scene"]["layers"][0].update(period_ms=2200, intensity_min=0, intensity_max=1)
    result = api.put(item, group["revision"])
    api.activate(item["id"], result["revision"])
    # Keep the application alive while it uses lighting.
```

## Profile model

A profile requires `id`, `name`, `rules:[]`, `scene:{name,layers,blackout:[]}`, `assignments:{}` and `remaps:{}`. Optional `entry`, `exit`, `settings`, `plugins`, `actions` receive validated defaults. Blackout is applied after overlays/actions. External groups persist separately from user profiles but only control while their process/session is active. User deletion revokes the group; reauthorization is necessary. Screen-off behavior and temporary editor preview have priority.

`settings.enabled` activates overrides. Null `brightness`, `render_fps`, `device_fps`, `capture` inherit global values. `brightness_min`, `brightness_max`, `brightness_min_threshold` preserve hue and leave intentional black off; `load_compensation` is 0–0.9, default off. Requested rates remain subject to useful rendering/USB throughput.

Capture fields: `video_fps` 1–60, `audio_fps` 5–120, `monitor`, `follow_active_monitor`, normalized `region:[x,y,width,height]` or null, RGB 0–1 `fallback`, `audio_device`, optional executable `audio_application`, `application`, `application_foreground_only`, and `smoothing_ms`. Process audio depends on OS support. A window's absence/minimization uses fallback. Matching capture configurations share work; different preview/plugin sources remain isolated.

Optional capture post-processing: `spatial_content_aspect` (null or 0.25–4; 1 for centered square content), `spatial_edge_hold_ms` (0–2000), and `fast_transients` (default false). Filling affects only dark side cells: it interpolates the four latest corner colors, holds missing corners for the requested time then fades over 100 ms, and preserves true full-frame blackouts immediately. It never changes `application`, `monitor` or `region`. Inferred symmetric bounds can widen without shrinking during sparse scenes. `fast_transients` bypasses smoothing for full-black frames and channel jumps of at least 0.25. `api.capabilities.capture_features` advertises `spatial_fill` and `fast_transients`. Capture/render pacing is independent of the physical output ceiling; physical output still obeys that ceiling and uses the newest frame.

## Plugin reservations and schedules

`plugins:{mode:"none|all|selected",ids:[],windows:[]}` defaults to none on every profile. A window contains `plugin_id`, `days` (Monday=0), `start_minute`, `end_minute`, optional `from_date`/`through_date` (`YYYYMMDD`). Multiple windows form a union; start greater than end crosses midnight. No window means always eligible if allowed by mode. User/app subprofiles can have different policies.

Plugins use the same subprofile/effect/action/frame API, but final output is clipped to both session keys and the approved group reservation. Expanding keys needs new consent. Inversion/multiply see real lower-layer colors. Overlapping reservations compose in group order. A plugin never gains firmware/raw HID access. See `examples/v11_plugin.py` and the optional [Claude bridge](CLAUDE.md).

## Reactive actions and transitions

Actions require `id`, `name`, `enabled`, `keys`, `event` (`press|release`), `shape` (`circle|cross|square|diamond|keys|all|row|column`), `origin` (`pressed|center`), `duration_ms` (50–60000), `delay_ms`/`cooldown_ms` (0–60000), `radius`, `blend`, `opacity`, `idle`/`transitions` (`overlay|replace|ignore`) and 1–8 `layers`. Empty keys means any key; a chord requires every member down. At most 32 executions coexist; synthetic input is ignored and no text is recorded.

Entry/exit fields: `enabled`, `effect`, `duration_ms` (0–60000), `reverse`, `palette`, `color_style` and `origin`/`origin_keys`. Effects: none, fade, radial, square, diamond, random, wipe, rgb or an installed `script:<id>`. Color styles: preserve, single, rainbow, wave, random. Origins: center, retained, target_lit/unlit, source_lit/unlit, selection. Shared keys survive differential changes. See [effects](EFFECTS.md) and the source model for the complete evolving schema.

## Reliability diagnostics

Internal editor `status.paused` reports the saved global pause independently of USB connection state. It does not grant external API access or automatically change a user's pause choice.

Global `settings.device_fps_limit` is optional (`null` or 1–20 Hz). The default `null` preserves older behavior. It caps every physical output request, including external subprofiles, without changing `render_fps` or capture settings. It is not a subprofile override: global `device_fps_limit:15` caps a subprofile's `device_fps:30` at 15 Hz before transport adaptation.

Internal editor `status` and `dev.status` add `capture_worker` (`phase:idle|running|recovering|faulted`, `pid`, `restarts`, `error`, `last_progress_ms`). Internal `retry_capture` resets the capture retry budget. These operations remain restricted to the trusted editor/host; external clients continue using `api.*`.

Lighting status retains existing fields and adds `phase:disconnected|streaming|recovering|blocked|faulted`, `retry_attempts`, `recoveries`, `replaced_frames`, `rate_limit_hz`, `last_send_age_ms`, `frame_age_ms`, `guard_ms` and `schedule_late_ms`. `last_send_age_ms` is null before the first successful transfer; millisecond fields describe monotonic local durations. `last_transfer_ms` and `p95_transfer_ms` measure only the HID call, excluding the original-controller check. Measured `actual_hz` becomes zero after three seconds without a successful send; duplicate suppression can lower it for static scenes.
