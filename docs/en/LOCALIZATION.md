# Localization

UI catalogs are embedded from `locales/en.json`, `es.json`, `ko.json`, `zh-CN.json` and `ru.json`. Runtime works offline; it never sends user profile names, application names or paths to a translation service. Language selection is saved in `settings.language`; the default/fallback is English. Key legends are selected independently.

The imported editor uses Spanish source phrases as stable lookup keys. `I18n.T` handles fixed phrases and message fragments, `Ui.Text`/`Ui.Button` localize text, and combo-box templates localize presentation without changing selected IDs. Protocol identifiers, paths, numeric values and user-authored content must stay unchanged. New UI strings must be added to all five catalogs. Use `I18n.Preserve` for user content that could collide with a translation key.

Initial catalogs contain machine-assisted drafts and need community language review. Review punctuation, variables, technical terms, line wrapping and consent wording; do not assume a draft is linguistically certified. Translation does not run during build or application startup. `python scripts/check_locales.py` validates language coverage and key parity.

Project names and executable names are invariant across locales. The checker rejects translations of KBestboard and changed format placeholders. Lighting, layer color, capture source and entry/exit terms receive context-specific overrides rather than literal translations.

Documentation has matching `docs/en/` and `docs/es/` files. Update both in the same change, including examples and compatibility status. `AGENTS.md` stores that project instruction; `scripts/check_publication.py` checks the paired filenames before release.
