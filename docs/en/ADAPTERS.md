# Portable effects and keyboard adapters

## Boundaries

`crates/core` owns geometry, effects, composition, scripts, actions and transitions. It does not depend on Windows, USB or a specific transport. `KeyboardLayout` describes key IDs, labels, coordinates, sizes, virtual keys and LED references. `FrameSink` is the host boundary; `PreviewSink` is an executable example with no physical output.

Validate layouts before rendering: 1–256 unique IDs, finite positive dimensions, contained key rectangles and unique bounded LED references. A frame contains exactly one RGB triplet per `layout.keys` item, in that array's order. Masks use **IDs**, not array indexes or virtual-key codes. Never derive a different device's LED order from its visual position alone.

Built-in Spanish, English and Russian overlays share the tested B94 geometry/LED order and only change legends. They do not verify other physical language editions. Automatic selection checks the full USB descriptor for output and Windows input language for legend choice; USB cannot reliably identify printed keycaps.

## Custom preview layout

Place a JSON layout in `data/layouts/`, restart the engine, and select it in Settings. Use `assets/layout.json` as a schema example. Files are size/count bounded and validated; they cannot override bundled IDs. Custom files are **always preview-only**, even if their JSON says `verified:true`. Fixed 17×6 clock/pixel art is bounded when another geometry has no corresponding pixels.

## Add an output adapter

1. Identify exact VID, PID, revision, collection, usage page, usage and report lengths read-only.
2. Keep packet encoding separate from geometry and effects. Implement `FrameSink` in a host, not raw HID access in an effect/plugin.
3. Add deterministic encoder tests, full bounds validation, exclusive ownership, limits/timeouts and a stop-on-error path.
4. Document how per-key streaming is enabled and what persists. Never infer protocol from a similar model name.
5. Keep the adapter research-only until its report semantics and LED mapping have evidence. Physical verification is a separate step.

The shipped `assets/adapters/k500-b94.json` describes the one compiled allowlist entry. `assets/device-research.json` records other candidates without enabling them. Bluetooth and 2.4 GHz are separate transports, not aliases of USB.

## Fixed emitter colors

`ColorCapability::FixedPerKey` and `project_colors` project an effect's intensity onto a supplied physical emitter map. A red animation cannot make a fixed green LED red; black remains off. This requires a measured fixed map and verified per-key intensity control. Mixed Light marketing alone establishes neither. The project intentionally ships no guessed fixed rainbow map or packet encoder for it.

Effects/plugins should query capabilities, use normalized geometry, locate keys by semantic label/virtual key when appropriate and avoid assuming 95 entries or a particular numpad. `tests/portability.rs` exercises 61, 87, 94, 104, 108 and 128-key fixtures without touching hardware.
