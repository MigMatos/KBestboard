# Compatibility and evidence

## Physical support

The compiled RGB transport matches VID `258A`, PID `0049`, revision `0103`, the vendor collection/usage and 382-byte feature report. Those checks all matter. The project has prior local evidence for that unit's volatile RGB stream and partial LED-map verification; this release does not claim new physical tests. Automatic detection means descriptor matching, not guessing from a product string.

Spanish/English/Russian built-in legend overlays preserve identical geometry, IDs and LED order. They help use the known layout with different key legends/input languages, but do not independently establish that every regional keyboard uses the same controller. ISO/ANSI/ABNT2 can change key shape/count/wiring; a visual-only JSON cannot bypass the allowlist.

## Other variants

| Model | Primary evidence | Release status |
|---|---|---|
| K500-B94 Mixed Light | Manufacturer listing identifies wired, 94 keys and ABNT2; its download catalog separates an ARGB/mixed application from RGB. | Research-only. Fixed-emitter colors are a candidate capability; exact color map and per-key intensity control are unverified. |
| K500F-B94W | Manufacturer download catalog has a distinct tri-mode package, separate from K500F-B81/B81W and Ultra. | Research-only. Exact suffix, wired descriptor and packet semantics must be established. |
| K500 Pro-B94 wired | Download catalog separates a wired RGB application from Pro-B94W. | Research-only. Similar geometry is insufficient evidence of the same protocol. |
| K500 Pro-B94W | Manufacturer product page lists USB/Bluetooth/2.4 GHz; separate application package. | Research-only for each transport. No wireless output adapter. |
| K500F 81-key listing | Manufacturer lists 81 keys and wired operation. | Different geometry; do not confuse it with F-B94W. |
| K500-B61 ISO | Manufacturer provides a distinct ISO model. | Different geometry; preview/adapter development only. |

## Static package research

Read-only INI extraction found these **package identifiers**, not verified device descriptors:

| Package | Wired VID:PID | Wireless VID:PID |
|---|---|---|
| Mixed/ARGB B94 | `258A:002A` | Not declared |
| RGB B94 | `258A:0049` | Not declared |
| F-B94W | `258A:010C` | `3554:FA09` |
| Pro wired catalog package | `258A:010C` | `3554:FA09` |
| Pro-B94W bundle application | `258A:010C` | `3554:FA09` |

The Pro wired download contains a configuration titled Pro-B94W; the wireless bundle includes one named K98 PRO. Catalog labels alone cannot identify the controller. The bundle's firmware executable was excluded from extraction and never run.

The RGB package's English, Russian, Thai and Korean configurations have 94 keys; Spanish has 95, including the ISO extra key. `k500-b94-ansi-preview` and `k500-b94-mixed-preview` provide geometry-only previews derived from key rectangles/numeric mappings. They cannot enable physical output. Mixed Light's exact emitter colors are unknown; its preview does not reproduce a verified physical rainbow.

`k500f-b94w-preview` adds the package's 94-key geometry, and `k500-pro-b94-preview` adds its 95-key Brazilian configuration. These are also preview-only; regional configuration files do not prove that a particular sold unit has that geometry or LED order.

The official Chinese catalog was queried read-only for K500 model/configuration entries. Application packages for Mixed/ARGB, RGB, F-B94W, Pro-B94 wired and Pro-B94W were downloaded into an ignored local research directory. Their archive/container structure and configuration data can be inspected without running installers. Firmware tools were not executed or used to infer safe volatile commands. No package, extracted asset, installer code or signed download query is redistributed.

A package name/configuration or the presence of an HID API is **not** proof of packet meaning, per-key streaming, volatile behavior or correct LED order. Where evidence is incomplete the transport stays disabled. The reusable engine and fixed-emitter projection prepare an adapter boundary; they do not silently enable these models.

Sources: [official catalog](https://www.machenike.com/offline/driverUnit), [Mixed Light product](https://global.machenike.com/products/k500-b94_mixed-light), [K500F product](https://global.machenike.com/products/k500f), [Pro product](https://global.machenike.com/products/k500pro), [B61 ISO product](https://global.machenike.com/products/k500-b61-iso). The global catalog had a certificate-expiry problem during direct retrieval; the Chinese official portal was reachable with normal certificate validation.

## What would enable another adapter

Provide read-only descriptors, precise region/layout, report/packet documentation or a bounded capture of a known volatile lighting operation, a key/LED map and matching encoder tests. Wired and receiver/Bluetooth evidence must remain distinct. The maintainer should review that evidence and perform a separately authorized hardware check before adding a compiled allowlist entry. Never flash another model's firmware for compatibility testing.
