mod daemon;
mod install;
mod pipe;
mod render;
mod state;

use std::io::Read;

fn stdin_json() -> serde_json::Value {
    let mut text = String::new();
    let _ = std::io::stdin()
        .take(4 * 1024 * 1024)
        .read_to_string(&mut text);
    serde_json::from_str(&text).unwrap_or_default()
}

fn statusline() -> anyhow::Result<()> {
    let input = stdin_json();
    let limits = state::apply_statusline(&input)?;
    daemon::ensure_running();
    let now = state::now_ms();
    let label = if limits.five_hour.is_some() {
        "5h"
    } else {
        "7d"
    };
    let line = match limits.current(now) {
        Some(w) => {
            let left = (100. - w.used).clamp(0., 100.);
            let reset = if w.resets_at == 0 {
                "reiniciado".into()
            } else {
                format!("reinicia {}", daemon::local_clock(w.resets_at))
            };
            format!("K500 · {label} {left:.0}% libre · {reset}")
        }
        None => "K500 · sin datos de límite".into(),
    };
    println!("{line}");
    Ok(())
}

fn simulate(args: &[String]) -> anyhow::Result<()> {
    let mut sim = state::Simulation {
        until: state::now_ms() + 60_000,
        ..Default::default()
    };
    for arg in args {
        let (key, value) = arg.split_once('=').unwrap_or((arg, ""));
        match key {
            "activity" => sim.activity = serde_json::from_value(serde_json::json!(value)).ok(),
            "tools" => sim.tools_per_window = value.parse().ok(),
            "used" => {
                let mut w = sim.window.unwrap_or(state::Window {
                    used: 0.,
                    resets_at: 0,
                    length: 5 * 3600,
                });
                w.used = value.parse()?;
                sim.window = Some(w);
            }
            "minutes" => {
                let mut w = sim.window.unwrap_or(state::Window {
                    used: 0.,
                    resets_at: 0,
                    length: 5 * 3600,
                });
                w.resets_at = state::now_ms() / 1000 + (value.parse::<f64>()? * 60.) as u64;
                sim.window = Some(w);
            }
            "weekly" => {
                let mut w = sim.window.unwrap_or(state::Window {
                    used: 0.,
                    resets_at: 0,
                    length: 0,
                });
                w.length = 7 * 24 * 3600;
                sim.window = Some(w);
            }
            "nolimits" => sim.no_limits = true,
            "seconds" => sim.until = state::now_ms() + value.parse::<u64>()? * 1000,
            "off" => sim.until = 0,
            _ => anyhow::bail!("Opción desconocida: {key}"),
        }
    }
    state::write(&state::home().join("simulate.json"), &sim)?;
    daemon::ensure_running();
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let result = match args.get(1).map(String::as_str) {
        Some("hook") => {
            let _ = state::apply_hook(&stdin_json());
            daemon::ensure_running();
            Ok(())
        }
        Some("statusline") => statusline(),
        Some("run") => daemon::run(),
        Some("install") => install::install(),
        Some("uninstall") => install::uninstall(),
        Some("simulate") => simulate(&args[2..]),
        _ => {
            eprintln!(
                "Uso: k500-claude hook | statusline | run | install | uninstall | simulate [activity=working|attention|idle] [tools=N] [used=P] [minutes=M] [weekly] [nolimits] [seconds=S] [off]"
            );
            std::process::exit(2);
        }
    };
    if let Err(e) = result {
        eprintln!("k500-claude: {e:#}");
        std::process::exit(1);
    }
}
