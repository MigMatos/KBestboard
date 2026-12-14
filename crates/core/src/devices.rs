//! Transport-independent extension boundary. Geometry never grants permission to send USB commands.
use crate::layout::KeyboardLayout;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AdapterDescriptor {
    pub id: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub revision: u16,
    pub usage_page: u16,
    pub usage: u16,
    pub feature_report_length: u16,
    pub transport: String,
}
pub fn confirmed() -> AdapterDescriptor {
    serde_json::from_str(include_str!("../../../assets/adapters/k500-b94.json"))
        .expect("bundled adapter")
}
/// Other hosts implement this trait; the effect engine itself has no Windows/HID dependency.
pub trait FrameSink {
    fn send(&mut self, layout: &KeyboardLayout, colors: &[[u8; 3]]) -> anyhow::Result<()>;
}
pub struct PreviewSink {
    pub colors: Vec<[u8; 3]>,
}
impl FrameSink for PreviewSink {
    fn send(&mut self, layout: &KeyboardLayout, colors: &[[u8; 3]]) -> anyhow::Result<()> {
        layout.validate()?;
        anyhow::ensure!(
            colors.len() == layout.keys.len(),
            "Frame length does not match layout"
        );
        self.colors = colors.to_vec();
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ColorCapability {
    Rgb,
    /// Physical emitter colors; only intensity can vary, if the transport supports it.
    FixedPerKey {
        colors: Vec<[u8; 3]>,
    },
}
pub fn project_colors(
    layout: &KeyboardLayout,
    frame: &[[u8; 3]],
    capability: &ColorCapability,
) -> anyhow::Result<Vec<[u8; 3]>> {
    layout.validate()?;
    anyhow::ensure!(
        frame.len() == layout.keys.len(),
        "Frame/layout length mismatch"
    );
    match capability {
        ColorCapability::Rgb => Ok(frame.to_vec()),
        ColorCapability::FixedPerKey { colors } => {
            anyhow::ensure!(
                colors.len() == frame.len(),
                "Fixed emitter map must cover every key"
            );
            Ok(frame
                .iter()
                .zip(colors)
                .map(|(animated, fixed)| {
                    let intensity = *animated.iter().max().unwrap_or(&0) as u16;
                    fixed.map(|channel| (channel as u16 * intensity / 255) as u8)
                })
                .collect())
        }
    }
}
