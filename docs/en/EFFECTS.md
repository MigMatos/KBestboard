# Create portable effects

## Built-in layer

Use `examples/k500_api.py:layer()` to create required fields, or start from an exported layer. Color channels are floats 0–1; the host converts to 0–255 after composition. Common fields are `engine`, `enabled`, `palette` (1–16 colors), `color_mode`, `opacity`, `blend`, `brightness`, `intensity_min/max`, `speed`, `period_ms`, `angle`, `scale`, `reverse`, `seed`, `mask`, `exclude_mask`, `activity` and `cycle_steps`.

`period_ms:0` uses free speed; otherwise use 50–600000 ms. Breathing uses a complete envelope per period; its minimum/maximum are independent of the device output ceiling. Other engines use the period as their time unit. `cycle_palette`/`cycle_rgb` change color by cycle; a step `{name,cycles,layers}` contains 1–8 layers and 1–1000 cycles. Up to 32 steps repeat in order without nested sequences. `examples/v11-cycle-scene.json` demonstrates a color, split keyboard and wave.

Available families include solid, breathing/rainbow breathing, wave, radial, spiral, rainbow, comet, rain, fire, aurora, stars, ripple, plasma, checker, scan, snake, orbit, confetti, lightning, ocean, lava, snow, vortex, fireworks, heartbeat, blink, audio bars/spectrum/pulse/mood, screen/spatial/zone/dominant, clock and pixel art. Query `api.capabilities.engines` for exact IDs and installed version availability.

## JSON expression package

The expression-package API remains version 1, separate from the local permissions API. Start with `examples/aurora-custom.json` or `audio-orbits.json`, give it a unique safe ID, import it under Extensions, or put it in `data/effects/` and restart. A layer uses `engine:"script:<id>"`. A package contains `api_version`, `id`, `name`, `description`, `hue` and `intensity` instruction arrays.

Expressions are bounded stack programs: constants and supported operations over normalized `x`, `y`, time, audio and seed. They cannot access files, network, processes, raw USB or execute native code. Maximum 128 instructions/expression and 32 stack values. See `crates/core/src/script.rs` for the supported opcode set and validation, and the examples for valid ordering. Division by zero or a failing script discards that layer with a visible error rather than publishing a partial layer.

## Composition

`normal` interpolates, `add` saturates sums, `multiply` multiplies channels, `screen` and `max` avoid darkening lower channels. `brightness_mask` preserves lower hue while modulating intensity; `brightness_max` only raises lower intensity. `color` takes upper hue with lower intensity; `difference` and `invert` operate on actual lower colors. Opacity controls coverage.

Masks reference layout key IDs. `activity:lit|unlit` evaluates layers below before writing. Blackout remains final. A plugin additionally receives an immutable final reservation crop. These rules let the same expression work on different geometries without knowing a hardware packet.

## Screen/audio fields

`examples/capture-options.json` is a portable profile `settings` object. Assign it to a profile's `settings` (or pass it with `api.put`) to enable square-content edge filling, 250 ms corner retention and fast transients. Adjust its capture source and rates for the application. It never enables a physical adapter; older profiles retain their original capture behavior. Field ranges and capability discovery are documented in [API](API.md).

Audio supports orientation, gain, input minimum/maximum and floor. Screen effects support `vivid`, dark-content fallback fields (`dark_ratio`, `dark_color`, `dark_engine`, hold/fade/gain) and automatic RGB fallback with its timing fields. Capture source/smoothing belongs to the profile. Pixel art stores 17×6 optional RGB pixels per frame; clock uses local time. Those matrix effects are bounded but retain their 17×6 design on other shapes.

For a new native engine, keep sampling deterministic and bounded, register its ID in `effects::ENGINES`, add meaningful software tests and update both manuals. For a new keyboard, write an adapter or layout instead of hardcoding transport details into the effect.
