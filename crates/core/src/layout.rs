use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Key {
    pub id: u16,
    pub label: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub vk: u16,
    pub led_reference: u16,
    pub row: u8,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct KeyboardLayout {
    pub id: String,
    pub verified: bool,
    pub width: f32,
    pub height: f32,
    pub keys: Vec<Key>,
}
pub const MAX_KEYS: usize = 256;
impl KeyboardLayout {
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.id.is_empty()
                && self.id.len() <= 128
                && !self.keys.is_empty()
                && self.keys.len() <= MAX_KEYS,
            "Invalid keyboard layout"
        );
        anyhow::ensure!(
            self.width.is_finite()
                && self.height.is_finite()
                && self.width > 0.
                && self.height > 0.,
            "Invalid layout dimensions"
        );
        let mut ids = std::collections::BTreeSet::new();
        let mut leds = std::collections::BTreeSet::new();
        for k in &self.keys {
            anyhow::ensure!(
                (1..=MAX_KEYS as u16).contains(&k.id)
                    && ids.insert(k.id)
                    && leds.insert(k.led_reference)
                    && k.label.len() <= 64
                    && k.led_reference < 4096,
                "Invalid or duplicate key/LED"
            );
            anyhow::ensure!(
                [k.x, k.y, k.w, k.h].iter().all(|v| v.is_finite())
                    && k.x >= 0.
                    && k.y >= 0.
                    && k.w > 0.
                    && k.h > 0.
                    && k.x + k.w <= self.width + 0.01
                    && k.y + k.h <= self.height + 0.01,
                "Key lies outside layout"
            );
        }
        Ok(())
    }
    /// A legend change never changes the physical LED map or widens the USB allowlist.
    pub fn supports_confirmed_transport(&self) -> bool {
        let base = reference();
        self.keys.len() == base.keys.len()
            && self.keys.iter().zip(&base.keys).all(|(a, b)| {
                a.id == b.id
                    && a.led_reference == b.led_reference
                    && a.vk == b.vk
                    && a.x == b.x
                    && a.y == b.y
                    && a.w == b.w
                    && a.h == b.h
            })
    }
}
pub fn builtin(id: &str) -> Option<KeyboardLayout> {
    let preview = match id {
        "k500f-b94w-preview" => Some(include_str!(
            "../../../assets/layouts/k500f-b94w-preview.json"
        )),
        "k500-pro-b94-preview" => Some(include_str!(
            "../../../assets/layouts/k500-pro-b94-preview.json"
        )),
        "k500-b94-ansi-preview" => Some(include_str!(
            "../../../assets/layouts/k500-b94-ansi-preview.json"
        )),
        "k500-b94-mixed-preview" => Some(include_str!(
            "../../../assets/layouts/k500-b94-mixed-preview.json"
        )),
        _ => None,
    };
    if let Some(json) = preview {
        return serde_json::from_str(json).ok();
    }
    let mut layout = reference();
    match id {
        "" | "k500-b94-es" | "iso-es-oem-reference" => {}
        "k500-b94-en" => {
            for k in &mut layout.keys {
                k.label = match k.label.as_str() {
                    "Intro" => "Enter",
                    "Espacio" => "Space",
                    "Bloq Mayus" | "Bloq Mayús" => "Caps Lock",
                    "Mayus" | "Mayús" => "Shift",
                    "Retroceso" => "Backspace",
                    "Supr" => "Del",
                    "Impr" => "PrtSc",
                    "Bloq Num" => "Num Lock",
                    other => other,
                }
                .into();
            }
        }
        "k500-b94-ru" => {
            layout = builtin("k500-b94-en").expect("bundled English legends");
            let latin = "QWERTYUIOPASDFGHJKLZXCVBNM";
            let russian = "ЙЦУКЕНГШЩЗФЫВАПРОЛДЯЧСМИТЬ";
            for k in &mut layout.keys {
                if k.label.chars().count() == 1
                    && let Some(i) = latin.chars().position(|c| k.label == c.to_string())
                {
                    k.label = russian.chars().nth(i).unwrap().to_string();
                }
            }
        }
        _ => return None,
    }
    layout.id = if id.is_empty() || id == "iso-es-oem-reference" {
        "k500-b94-es"
    } else {
        id
    }
    .into();
    Some(layout)
}
pub fn catalog() -> Vec<KeyboardLayout> {
    [
        "k500-b94-es",
        "k500-b94-en",
        "k500-b94-ru",
        "k500-b94-ansi-preview",
        "k500-b94-mixed-preview",
        "k500f-b94w-preview",
        "k500-pro-b94-preview",
    ]
    .iter()
    .filter_map(|id| builtin(id))
    .collect()
}
pub fn reference() -> KeyboardLayout {
    serde_json::from_str(include_str!("../../../assets/layout.json")).expect("bundled layout")
}
