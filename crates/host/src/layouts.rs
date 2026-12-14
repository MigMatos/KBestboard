use k500_core::layout::{self, KeyboardLayout};
use std::{collections::BTreeMap, path::Path};
pub fn load(path: &Path) -> BTreeMap<String, KeyboardLayout> {
    let mut result = layout::catalog()
        .into_iter()
        .map(|l| (l.id.clone(), l))
        .collect::<BTreeMap<_, _>>();
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten().take(64) {
            let p = entry.path();
            if p.extension().is_none_or(|e| e != "json")
                || entry.metadata().is_err()
                || entry.metadata().is_ok_and(|m| m.len() > 1024 * 1024)
            {
                continue;
            }
            let candidate = std::fs::read(p)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<KeyboardLayout>(&bytes).ok());
            if let Some(mut l) = candidate
                && l.validate().is_ok()
                && !result.contains_key(&l.id)
            {
                l.verified = false;
                result.insert(l.id.clone(), l);
            }
        }
    }
    result
}
pub fn automatic_id() -> &'static str {
    use windows::Win32::UI::{
        Input::KeyboardAndMouse::GetKeyboardLayout,
        WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    };
    let language =
        (unsafe { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)) }.0
            as usize
            & 0x3ff) as u16;
    match language {
        0x0a => "k500-b94-es",
        0x19 => "k500-b94-ru",
        _ => "k500-b94-en",
    }
}
pub fn selected<'a>(
    settings: &k500_core::model::Settings,
    layouts: &'a BTreeMap<String, KeyboardLayout>,
) -> &'a KeyboardLayout {
    let id = if settings.keyboard_layout.is_empty() {
        automatic_id()
    } else {
        &settings.keyboard_layout
    };
    layouts
        .get(id)
        .unwrap_or_else(|| layouts.get("k500-b94-es").expect("bundled layout"))
}
pub fn can_send(
    settings: &k500_core::model::Settings,
    layouts: &BTreeMap<String, KeyboardLayout>,
) -> bool {
    let l = selected(settings, layouts);
    layout::builtin(&l.id).is_some() && l.supports_confirmed_transport()
}
