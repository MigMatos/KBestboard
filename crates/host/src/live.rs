//! A temporary editor lease. Never serialized with the saved configuration.
use crate::engine::PreviewAnimation;
use k500_core::model::Scene;
use std::time::{Duration, Instant};
pub const TIMEOUT: Duration = Duration::from_secs(2);
#[derive(Clone)]
pub struct Lease {
    pub owner: String,
    pub plugins: k500_core::automation::PluginPolicy,
    pub settings: k500_core::automation::ProfileSettings,
    pub actions: Vec<k500_core::automation::ActionSpec>,
    pub profile_id: String,
    pub scene: Scene,
    pub animation: Option<PreviewAnimation>,
    pub unsaved: bool,
    pub refreshed: Instant,
}
impl Lease {
    pub fn active(&self) -> bool {
        self.refreshed.elapsed() < TIMEOUT
    }
    pub fn status(value: Option<&Self>) -> serde_json::Value {
        match value.filter(|p| p.active()) {
            Some(p) => {
                serde_json::json!({"active":true,"owner":p.owner,"unsaved":p.unsaved,"expires_in_ms":TIMEOUT.saturating_sub(p.refreshed.elapsed()).as_millis()})
            }
            None => {
                serde_json::json!({"active":false,"owner":null,"unsaved":false,"expires_in_ms":0})
            }
        }
    }
}
pub fn validate_owner(owner: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        !owner.is_empty()
            && owner.len() <= 64
            && owner
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-'),
        "Identificador de editor inválido"
    );
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disconnected_editor_loses_lease_without_persistence() {
        let mut l = Lease {
            owner: "test".into(),
            plugins: Default::default(),
            settings: Default::default(),
            actions: vec![],
            profile_id: String::new(),
            scene: Scene {
                name: "temporary".into(),
                layers: vec![],
                blackout: vec![],
            },
            animation: None,
            unsaved: true,
            refreshed: Instant::now(),
        };
        assert!(l.active());
        l.refreshed -= TIMEOUT;
        assert!(!l.active());
        assert_eq!(Lease::status(Some(&l))["active"], false);
        assert!(validate_owner("../bad").is_err());
    }
}
