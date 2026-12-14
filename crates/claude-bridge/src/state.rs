use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const TOOL_WINDOW_MS: u64 = 20_000;
const STALE_WORK_MS: u64 = 10 * 60_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Activity {
    #[default]
    Idle,
    Working,
    Attention,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Session {
    pub activity: Activity,
    pub updated: u64,
    pub tools: Vec<u64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Window {
    pub used: f32,
    pub resets_at: u64,
    pub length: u64,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Limits {
    pub five_hour: Option<Window>,
    pub seven_day: Option<Window>,
    pub updated: u64,
}

impl Limits {
    pub fn current(&self, now: u64) -> Option<Window> {
        let refresh = |w: Window| {
            if w.resets_at.saturating_mul(1000) > now {
                w
            } else {
                Window {
                    used: 0.,
                    resets_at: 0,
                    ..w
                }
            }
        };
        self.five_hour.or(self.seven_day).map(refresh)
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Simulation {
    pub until: u64,
    pub activity: Option<Activity>,
    pub tools_per_window: Option<usize>,
    pub window: Option<Window>,
    #[serde(default)]
    pub no_limits: bool,
}

pub struct Snapshot {
    pub activity: Activity,
    pub tool_rate: usize,
    pub window: Option<Window>,
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub fn home() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("K500Studio")
        .join("claude")
}

fn read<T: for<'a> Deserialize<'a> + Default>(path: &Path) -> T {
    std::fs::metadata(path)
        .ok()
        .filter(|m| m.len() <= 1024 * 1024)
        .and_then(|_| std::fs::read(path).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn write<T: Serialize>(path: &Path, value: &T) -> anyhow::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&tmp, serde_json::to_vec(value)?)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn session_path(id: &str) -> Option<PathBuf> {
    let clean: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(80)
        .collect();
    (!clean.is_empty()).then(|| home().join("sessions").join(format!("{clean}.json")))
}

pub fn apply_hook(event: &Value) -> anyhow::Result<()> {
    let Some(path) = event["session_id"].as_str().and_then(session_path) else {
        return Ok(());
    };
    let name = event["hook_event_name"].as_str().unwrap_or("");
    if name == "SessionEnd" {
        let _ = std::fs::remove_file(path);
        return Ok(());
    }
    let mut session: Session = read(&path);
    let now = now_ms();
    let next = match name {
        "UserPromptSubmit" | "SubagentStart" | "SubagentStop" | "PermissionDenied" => {
            Some(Activity::Working)
        }
        "PreToolUse" | "PostToolUse" | "PostToolUseFailure" => {
            session
                .tools
                .retain(|t| now.saturating_sub(*t) < TOOL_WINDOW_MS);
            if session.tools.len() >= 2048 {
                session.tools.remove(0);
            }
            session.tools.push(now);
            Some(Activity::Working)
        }
        "PermissionRequest" | "Elicitation" => Some(Activity::Attention),
        "Notification" => match event["notification_type"].as_str().unwrap_or("") {
            "permission_prompt" | "elicitation_dialog" => Some(Activity::Attention),
            "idle_prompt" => Some(Activity::Idle),
            _ => None,
        },
        "Stop" | "StopFailure" | "Interrupt" | "SessionStart" => Some(Activity::Idle),
        _ => None,
    };
    if let Some(next) = next {
        session.activity = next;
    }
    session.updated = now;
    write(&path, &session)
}

pub fn apply_statusline(input: &Value) -> anyhow::Result<Limits> {
    let parse = |v: &Value, length: u64| {
        Some(Window {
            used: v["used_percentage"].as_f64()? as f32,
            resets_at: v["resets_at"]
                .as_u64()
                .or_else(|| v["resets_at"].as_f64().map(|f| f as u64))?,
            length,
        })
    };
    let limits = Limits {
        five_hour: parse(&input["rate_limits"]["five_hour"], 5 * 3600),
        seven_day: parse(&input["rate_limits"]["seven_day"], 7 * 24 * 3600),
        updated: now_ms(),
    };
    if limits.five_hour.is_some() || limits.seven_day.is_some() {
        write(&home().join("limits.json"), &limits)?;
        return Ok(limits);
    }
    Ok(read(&home().join("limits.json")))
}

pub fn snapshot() -> Snapshot {
    let now = now_ms();
    let mut activity = Activity::Idle;
    let mut tool_rate = 0;
    if let Ok(dir) = std::fs::read_dir(home().join("sessions")) {
        for entry in dir.flatten().take(64) {
            let s: Session = read(&entry.path());
            let age = now.saturating_sub(s.updated);
            if age > 24 * 3_600_000 {
                let _ = std::fs::remove_file(entry.path());
                continue;
            }
            let a = match s.activity {
                Activity::Working if age > STALE_WORK_MS => Activity::Idle,
                a => a,
            };
            activity = match (activity, a) {
                (Activity::Attention, _) | (_, Activity::Attention) => Activity::Attention,
                (Activity::Working, _) | (_, Activity::Working) => Activity::Working,
                _ => Activity::Idle,
            };
            if a == Activity::Working {
                tool_rate += s
                    .tools
                    .iter()
                    .filter(|t| now.saturating_sub(**t) < TOOL_WINDOW_MS)
                    .count();
            }
        }
    }
    let limits: Limits = read(&home().join("limits.json"));
    let mut snapshot = Snapshot {
        activity,
        tool_rate,
        window: limits.current(now),
    };
    let sim: Simulation = read(&home().join("simulate.json"));
    if sim.until > now {
        if let Some(a) = sim.activity {
            snapshot.activity = a;
        }
        if let Some(r) = sim.tools_per_window {
            snapshot.tool_rate = r;
        }
        if sim.window.is_some() || sim.no_limits {
            snapshot.window = sim.window;
        }
    }
    snapshot
}
