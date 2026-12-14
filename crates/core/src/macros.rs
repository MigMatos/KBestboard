use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MacroStep {
    pub action: String,
    pub key: u16,
    pub delay_ms: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MacroSequence {
    pub id: String,
    pub name: String,
    pub repeat: u16,
    pub steps: Vec<MacroStep>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TimelineEvent {
    pub at_ms: u64,
    pub action: String,
    pub key: u16,
}
impl MacroSequence {
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.id.is_empty() && !self.name.trim().is_empty(),
            "Macro sin nombre"
        );
        anyhow::ensure!(
            (1..=100).contains(&self.repeat) && self.steps.len() <= 10000,
            "Macro excede los límites de simulación"
        );
        let mut held = BTreeSet::new();
        let mut duration = 0u64;
        for step in &self.steps {
            anyhow::ensure!(step.delay_ms <= 60000, "Espera máxima: 60 segundos");
            duration += step.delay_ms as u64;
            anyhow::ensure!(
                ["down", "up", "tap", "wait"].contains(&step.action.as_str()),
                "Acción desconocida"
            );
            if step.action != "wait" {
                anyhow::ensure!((1..=254).contains(&step.key), "Código de tecla inválido");
            }
            match step.action.as_str() {
                "down" => {
                    anyhow::ensure!(held.insert(step.key), "Tecla ya presionada");
                }
                "up" => {
                    anyhow::ensure!(held.remove(&step.key), "Liberación sin pulsación");
                }
                "tap" => anyhow::ensure!(!held.contains(&step.key), "Tap sobre tecla presionada"),
                _ => {}
            }
        }
        anyhow::ensure!(held.is_empty(), "La macro deja teclas presionadas");
        anyhow::ensure!(
            duration * self.repeat as u64 <= 3_600_000,
            "Duración máxima: una hora"
        );
        Ok(())
    }
    pub fn simulate(&self) -> anyhow::Result<Vec<TimelineEvent>> {
        self.validate()?;
        anyhow::ensure!(
            self.steps.len() * self.repeat as usize <= 20000,
            "Demasiados eventos para la vista previa"
        );
        let mut out = Vec::new();
        let mut time = 0;
        for _ in 0..self.repeat {
            for s in &self.steps {
                time += s.delay_ms as u64;
                if s.action != "wait" {
                    out.push(TimelineEvent {
                        at_ms: time,
                        action: s.action.clone(),
                        key: s.key,
                    });
                }
            }
        }
        Ok(out)
    }
}
pub fn execute_real() -> anyhow::Result<()> {
    anyhow::bail!("Ejecución real bloqueada: falta autorización y validación de entrada")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_stuck_keys_and_never_executes() {
        let m = MacroSequence {
            id: "x".into(),
            name: "x".into(),
            repeat: 1,
            steps: vec![MacroStep {
                action: "down".into(),
                key: 65,
                delay_ms: 0,
            }],
        };
        assert!(m.validate().is_err());
        assert!(execute_real().is_err());
    }
}
