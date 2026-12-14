use std::{collections::BTreeMap, sync::OnceLock};
static CATALOGS: OnceLock<BTreeMap<&'static str, BTreeMap<String, String>>> = OnceLock::new();
pub fn text(language: &str, source: &str) -> String {
    let catalogs = CATALOGS.get_or_init(|| {
        [
            ("en", include_str!("../../../locales/en.json")),
            ("es", include_str!("../../../locales/es.json")),
            ("ko", include_str!("../../../locales/ko.json")),
            ("zh-CN", include_str!("../../../locales/zh-CN.json")),
            ("ru", include_str!("../../../locales/ru.json")),
        ]
        .into_iter()
        .map(|(code, json)| (code, serde_json::from_str(json).expect("bundled locale")))
        .collect()
    });
    catalogs
        .get(language)
        .or_else(|| catalogs.get("en"))
        .and_then(|c| c.get(source))
        .cloned()
        .unwrap_or_else(|| source.into())
}
