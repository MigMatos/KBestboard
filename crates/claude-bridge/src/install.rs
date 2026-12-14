use serde_json::{Value, json};
use std::path::PathBuf;

const EVENTS: [&str; 13] = [
    "SessionStart",
    "SessionEnd",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "PermissionRequest",
    "PermissionDenied",
    "Notification",
    "SubagentStart",
    "Stop",
    "StopFailure",
    "Elicitation",
];

fn settings_path() -> anyhow::Result<PathBuf> {
    let home =
        std::env::var_os("USERPROFILE").ok_or_else(|| anyhow::anyhow!("USERPROFILE ausente"))?;
    Ok(PathBuf::from(home).join(".claude").join("settings.json"))
}

fn ours(group: &Value) -> bool {
    group["hooks"].as_array().is_some_and(|h| {
        h.iter().any(|c| {
            c["command"]
                .as_str()
                .is_some_and(|c| c.contains("k500-claude") || c.contains("kbestboard-claude"))
        })
    })
}

fn installed_exe() -> anyhow::Result<PathBuf> {
    let target = crate::state::home().join("kbestboard-claude.exe");
    let current = std::env::current_exe()?;
    if std::fs::canonicalize(&current).ok() != std::fs::canonicalize(&target).ok() {
        std::fs::create_dir_all(target.parent().unwrap())?;
        let staged = target.with_extension("new");
        std::fs::copy(&current, &staged)?;
        let stop = crate::state::home().join("stop");
        std::fs::write(&stop, b"")?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(6);
        let moved = loop {
            if std::fs::rename(&staged, &target).is_ok() {
                break true;
            }
            if std::time::Instant::now() > deadline {
                break false;
            }
            std::thread::sleep(std::time::Duration::from_millis(150));
        };
        let _ = std::fs::remove_file(&stop);
        if !moved {
            let _ = std::fs::remove_file(&staged);
            anyhow::bail!("k500-claude está en uso; ciérralo antes de reinstalar");
        }
    }
    Ok(target)
}

fn edit(change: impl FnOnce(&mut serde_json::Map<String, Value>)) -> anyhow::Result<PathBuf> {
    let path = settings_path()?;
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| "{}".into());
    let mut settings: Value = serde_json::from_str(&text)?;
    let backup = path.with_extension(format!("json.k500-{}", crate::state::now_ms() / 1000));
    std::fs::write(&backup, &text)?;
    let map = settings
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("settings.json no es un objeto"))?;
    change(map);
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&settings)? + "\n")?;
    std::fs::rename(tmp, &path)?;
    Ok(backup)
}

pub fn install() -> anyhow::Result<()> {
    let exe = installed_exe()?;
    let command = |mode: &str| {
        format!(
            "\"{}\" {mode}",
            exe.display().to_string().replace('\\', "/")
        )
    };
    let backup = edit(|map| {
        let hooks = map.entry("hooks").or_insert_with(|| json!({}));
        if let Some(hooks) = hooks.as_object_mut() {
            for event in EVENTS {
                let list = hooks.entry(event).or_insert_with(|| json!([]));
                if let Some(list) = list.as_array_mut() {
                    list.retain(|g| !ours(g));
                    list.push(
                        json!({"hooks":[{"type":"command","command":command("hook"),"timeout":5}]}),
                    );
                }
            }
        }
        let keep = map.get("statusLine").is_some_and(|s| {
            !s["command"].as_str().unwrap_or("").contains("k500-claude")
                && !s["command"]
                    .as_str()
                    .unwrap_or("")
                    .contains("kbestboard-claude")
        });
        if !keep {
            map.insert(
                "statusLine".into(),
                json!({"type":"command","command":command("statusline"),"padding":0,"refreshInterval":60}),
            );
        }
    })?;
    println!(
        "Instalado en {}\nCopia de seguridad: {}",
        exe.display(),
        backup.display()
    );
    crate::daemon::ensure_running();
    Ok(())
}

pub fn uninstall() -> anyhow::Result<()> {
    let backup = edit(|map| {
        if let Some(hooks) = map.get_mut("hooks").and_then(Value::as_object_mut) {
            for list in hooks.values_mut().filter_map(Value::as_array_mut) {
                list.retain(|g| !ours(g));
            }
            hooks.retain(|_, v| v.as_array().is_none_or(|a| !a.is_empty()));
        }
        if map
            .get("hooks")
            .and_then(Value::as_object)
            .is_some_and(|h| h.is_empty())
        {
            map.remove("hooks");
        }
        if map.get("statusLine").is_some_and(|s| {
            s["command"].as_str().unwrap_or("").contains("k500-claude")
                || s["command"]
                    .as_str()
                    .unwrap_or("")
                    .contains("kbestboard-claude")
        }) {
            map.remove("statusLine");
        }
    })?;
    println!("Desinstalado. Copia de seguridad: {}", backup.display());
    Ok(())
}
