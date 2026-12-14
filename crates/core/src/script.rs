//! Bounded expression VM. No loops, recursion, I/O, imports, or native callbacks.
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Instruction {
    Number(f32),
    Op(String),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EffectManifest {
    pub api_version: u32,
    pub id: String,
    pub name: String,
    pub description: String,
    pub hue: Vec<Instruction>,
    pub intensity: Vec<Instruction>,
}
#[derive(Clone, Copy)]
pub struct Context {
    pub x: f32,
    pub y: f32,
    pub t: f32,
    pub audio: f32,
    pub seed: f32,
}
fn arity(op: &str) -> Option<(usize, usize)> {
    Some(match op {
        "x" | "y" | "t" | "audio" | "seed" => (0, 1),
        "sin" | "cos" | "abs" | "fract" | "floor" | "sqrt" | "clamp" | "neg" => (1, 1),
        "+" | "-" | "*" | "/" | "min" | "max" | "atan2" => (2, 1),
        _ => return None,
    })
}
fn validate_program(p: &[Instruction]) -> anyhow::Result<()> {
    anyhow::ensure!(
        !p.is_empty() && p.len() <= 128,
        "Expresión: 1 a 128 instrucciones"
    );
    let mut depth = 0;
    for i in p {
        let (take, give) = match i {
            Instruction::Number(n) => {
                anyhow::ensure!(n.is_finite() && n.abs() <= 1e6, "Constante inválida");
                (0, 1)
            }
            Instruction::Op(s) => {
                arity(s).ok_or_else(|| anyhow::anyhow!("Operador no permitido: {s}"))?
            }
        };
        anyhow::ensure!(depth >= take, "Faltan operandos");
        depth = depth - take + give;
        anyhow::ensure!(depth <= 32, "Pila máxima: 32 valores");
    }
    anyhow::ensure!(depth == 1, "La expresión debe producir un valor");
    Ok(())
}
impl EffectManifest {
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(self.api_version == 1, "API de efectos incompatible");
        anyhow::ensure!(
            !self.id.is_empty()
                && self.id.len() <= 64
                && self
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'),
            "ID de efecto inválido"
        );
        anyhow::ensure!(
            !self.name.is_empty() && self.name.len() <= 128 && self.description.len() <= 2048,
            "Metadatos demasiado largos"
        );
        validate_program(&self.hue)?;
        validate_program(&self.intensity)
    }
    pub fn sample(&self, c: Context) -> anyhow::Result<(f32, f32)> {
        Ok((eval(&self.hue, c)?, eval(&self.intensity, c)?.clamp(0., 1.)))
    }
}
pub fn eval(p: &[Instruction], c: Context) -> anyhow::Result<f32> {
    // Validate public input before indexing; the renderer only stores validated packages.
    validate_program(p)?;
    let mut stack = [0f32; 32];
    let mut n = 0;
    for i in p {
        let value = match i {
            Instruction::Number(v) => *v,
            Instruction::Op(op) => match op.as_str() {
                "x" => c.x,
                "y" => c.y,
                "t" => c.t,
                "audio" => c.audio,
                "seed" => c.seed,
                "sin" | "cos" | "abs" | "fract" | "floor" | "sqrt" | "clamp" | "neg" => {
                    n -= 1;
                    let a = stack[n];
                    match op.as_str() {
                        "sin" => a.sin(),
                        "cos" => a.cos(),
                        "abs" => a.abs(),
                        "fract" => a.rem_euclid(1.),
                        "floor" => a.floor(),
                        "sqrt" => a.max(0.).sqrt(),
                        "clamp" => a.clamp(0., 1.),
                        _ => -a,
                    }
                }
                _ => {
                    n -= 1;
                    let b = stack[n];
                    n -= 1;
                    let a = stack[n];
                    match op.as_str() {
                        "+" => a + b,
                        "-" => a - b,
                        "*" => a * b,
                        "/" => {
                            anyhow::ensure!(b.abs() > 1e-8, "División por cero");
                            a / b
                        }
                        "min" => a.min(b),
                        "max" => a.max(b),
                        "atan2" => a.atan2(b),
                        _ => unreachable!(),
                    }
                }
            },
        };
        anyhow::ensure!(
            value.is_finite() && value.abs() <= 1e12,
            "Resultado fuera de rango"
        );
        stack[n] = value;
        n += 1;
    }
    Ok(stack[0])
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_io_unbounded_and_division_zero() {
        assert!(validate_program(&[Instruction::Op("shell".into())]).is_err());
        assert!(validate_program(&vec![Instruction::Number(1.); 129]).is_err());
        let p = vec![
            Instruction::Number(1.),
            Instruction::Number(0.),
            Instruction::Op("/".into()),
        ];
        assert!(
            eval(
                &p,
                Context {
                    x: 0.,
                    y: 0.,
                    t: 0.,
                    audio: 0.,
                    seed: 0.
                }
            )
            .is_err()
        );
    }
}
