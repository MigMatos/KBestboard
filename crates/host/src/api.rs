//! Local, process-authenticated API. No client-supplied PID or executable is trusted.
use crate::{Shared, ipc::Peer};
use k500_core::{
    automation::ExternalGroup,
    model::{Profile, Scene},
    script::EffectManifest,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    path::Path,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn id() -> String {
    unsafe {
        windows::Win32::System::Com::CoCreateGuid()
            .map(|v| format!("{v:?}"))
            .unwrap_or_else(|_| format!("{}-{}", now(), std::process::id()))
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Grant {
    pub id: String,
    pub kind: String,
    pub executable: String,
    pub keys: Vec<u16>,
    pub expires: Option<u64>,
    pub denied: bool,
    #[serde(default)]
    pub session_only: bool,
}
#[derive(Clone, Serialize)]
pub struct Pending {
    pub request_id: String,
    pub id: String,
    pub name: String,
    pub kind: String,
    pub keys: Vec<u16>,
    pub peer: Peer,
    #[serde(skip)]
    pub at: Option<Instant>,
}
#[derive(Clone)]
pub struct Session {
    pub peer: Peer,
    pub id: String,
    pub kind: String,
    pub keys: Vec<u16>,
    pub at: Instant,
    pub frame: Option<Vec<[u8; 3]>>,
    pub frame_mask: Vec<bool>,
    pub frame_blends: Vec<Option<String>>,
    pub frame_at: Instant,
    pub blend: String,
    pub opacity: f32,
}
#[derive(Default)]
pub struct Registry {
    pub grants: Vec<Grant>,
    pub pending: Vec<Pending>,
    pub sessions: BTreeMap<String, Session>,
}
impl Registry {
    pub fn load(path: &Path) -> Self {
        let grants = std::fs::read(path)
            .ok()
            .filter(|b| b.len() <= 1024 * 1024)
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            grants,
            ..Self::default()
        }
    }
    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        let bytes = serde_json::to_vec_pretty(
            &self
                .grants
                .iter()
                .filter(|g| !g.session_only)
                .collect::<Vec<_>>(),
        )?;
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, bytes)?;
        std::fs::rename(tmp, path)?;
        Ok(())
    }
    pub fn prune(&mut self) {
        self.sessions
            .retain(|_, s| s.at.elapsed() < Duration::from_secs(5) && s.peer.alive());
        self.pending.retain(|p| {
            p.at.is_some_and(|t| t.elapsed() < Duration::from_secs(120)) && p.peer.alive()
        });
        let grants = &self.grants;
        self.sessions.retain(|_, s| {
            grants.iter().any(|g| {
                g.id == s.id
                    && g.kind == s.kind
                    && g.executable.eq_ignore_ascii_case(&s.peer.executable)
                    && !g.denied
                    && g.expires.is_none_or(|e| e > now())
                    && (s.kind != "plugin" || s.keys.iter().all(|k| g.keys.contains(k)))
            })
        });
    }
}
fn known(engine: &str, scripts: &BTreeMap<String, EffectManifest>) -> bool {
    k500_core::effects::ENGINES.iter().any(|e| e.0 == engine)
        || engine
            .strip_prefix("script:")
            .is_some_and(|id| scripts.contains_key(id))
}
fn sanitize(
    scene: &mut Scene,
    scripts: &BTreeMap<String, EffectManifest>,
    warnings: &mut Vec<String>,
) {
    scene.layers.retain_mut(|l| {
        if !known(&l.engine, scripts) {
            warnings.push(format!("Motor no disponible: {}", l.engine));
            return false;
        }
        for step in &mut l.cycle_steps {
            step.layers.retain(|c| {
                let ok = known(&c.engine, scripts);
                if !ok {
                    warnings.push(format!("Motor no disponible: {}", c.engine));
                }
                ok
            });
        }
        l.cycle_steps.retain(|s| !s.layers.is_empty());
        true
    });
}
pub fn dispatch(
    state: &Shared,
    config_path: &Path,
    grants_path: &Path,
    req: &Value,
    peer: &Peer,
    internal: bool,
    pipe: &str,
) -> anyhow::Result<Value> {
    let op = req["op"].as_str().unwrap_or("");
    let mut s = state.lock().unwrap();
    s.api.prune();
    if op == "api.authorize" {
        let app_id = req["id"].as_str().unwrap_or("");
        let name = req["name"].as_str().unwrap_or(app_id);
        let kind = req["kind"].as_str().unwrap_or("application");
        anyhow::ensure!(
            !app_id.is_empty()
                && app_id.len() <= 128
                && app_id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
                && !name.is_empty()
                && name.len() <= 128
                && ["application", "plugin"].contains(&kind),
            "Identidad de aplicación inválida"
        );
        anyhow::ensure!(
            s.config.external_groups.iter().all(|g| g.id != app_id
                || (g.kind == kind && g.executable.eq_ignore_ascii_case(&peer.executable))),
            "Ese ID pertenece a otro ejecutable o tipo de cliente"
        );
        let mut keys: Vec<u16> =
            serde_json::from_value(req.get("keys").cloned().unwrap_or(json!([])))?;
        keys.sort_unstable();
        keys.dedup();
        anyhow::ensure!(
            keys.len() <= k500_core::layout::MAX_KEYS
                && keys
                    .iter()
                    .all(|k| (1..=k500_core::layout::MAX_KEYS as u16).contains(k))
                && (kind != "plugin" || !keys.is_empty()),
            "El plugin necesita una reserva válida de teclas"
        );
        if let Some(g) = s.api.grants.iter().find(|g| {
            g.id == app_id
                && g.kind == kind
                && g.executable.eq_ignore_ascii_case(&peer.executable)
                && g.expires.is_none_or(|e| e > now())
        }) {
            if g.denied {
                return Ok(json!({"status":"denied"}));
            }
            if kind != "plugin" || keys.iter().all(|k| g.keys.contains(k)) {
                if let Some((token, _)) = s.api.sessions.iter().find(|(_, v)| {
                    v.peer == *peer && v.id == app_id && v.kind == kind && v.keys == keys
                }) {
                    return Ok(json!({"status":"approved","session":token,"heartbeat_ms":1500}));
                }
                anyhow::ensure!(s.api.sessions.len() < 128, "Demasiadas sesiones");
                let token = id();
                s.api.sessions.insert(
                    token.clone(),
                    Session {
                        peer: peer.clone(),
                        id: app_id.into(),
                        kind: kind.into(),
                        keys,
                        at: Instant::now(),
                        frame: None,
                        frame_mask: vec![],
                        frame_blends: vec![],
                        frame_at: Instant::now(),
                        blend: "normal".into(),
                        opacity: 1.,
                    },
                );
                return Ok(json!({"status":"approved","session":token,"heartbeat_ms":1500}));
            }
        }
        if let Some(p) = s
            .api
            .pending
            .iter()
            .find(|p| p.peer == *peer && p.id == app_id && p.kind == kind && p.keys == keys)
        {
            return Ok(json!({"status":"pending","request_id":p.request_id}));
        }
        anyhow::ensure!(
            s.api.pending.len() < 8 && !s.api.pending.iter().any(|p| p.peer == *peer),
            "Ya hay una solicitud pendiente de este proceso"
        );
        let request_id = id();
        s.api.pending.push(Pending {
            request_id: request_id.clone(),
            id: app_id.into(),
            name: name.into(),
            kind: kind.into(),
            keys,
            peer: peer.clone(),
            at: Some(Instant::now()),
        });
        drop(s);
        if !state.lock().unwrap().test_signals {
            use std::os::windows::process::CommandExt;
            let editor = std::env::current_exe()?.with_file_name("KBestboard.exe");
            if let Err(e) = std::process::Command::new(editor)
                .args(["--permission", &request_id, "--pipe", pipe])
                .creation_flags(0x08000000)
                .spawn()
            {
                state.lock().unwrap().warning = Some(format!("No se pudo abrir el permiso: {e}"));
            }
        }
        return Ok(json!({"status":"pending","request_id":request_id}));
    }
    if ["api.permissions", "api.prompt", "api.decide", "api.revoke"].contains(&op) {
        anyhow::ensure!(internal, "Sólo el editor puede administrar permisos");
        if op == "api.permissions" {
            return Ok(
                json!({"grants":s.api.grants,"pending":s.api.pending,"sessions":s.api.sessions.values().map(|v| json!({"id":v.id,"kind":v.kind,"pid":v.peer.pid})).collect::<Vec<_>>()}),
            );
        }
        if op == "api.prompt" {
            let pending = s
                .api
                .pending
                .iter()
                .find(|p| Some(p.request_id.as_str()) == req["request_id"].as_str())
                .ok_or_else(|| anyhow::anyhow!("Solicitud caducada"))?;
            let mut value = json!(pending);
            value["language"] = json!(s.config.settings.language);
            value["key_labels"] = json!(
                crate::layouts::selected(&s.config.settings, &s.layouts)
                    .keys
                    .iter()
                    .filter(|k| pending.keys.contains(&k.id))
                    .map(|k| k.label.clone())
                    .collect::<Vec<_>>()
            );
            return Ok(value);
        }
        if op == "api.revoke" {
            let app_id = req["id"].as_str().unwrap_or("");
            s.api.grants.retain(|g| g.id != app_id);
            s.api.sessions.retain(|_, g| g.id != app_id);
            s.api.pending.retain(|g| g.id != app_id);
            s.api.save(grants_path)?;
            return Ok(json!({"revoked":true}));
        }
        let index = s
            .api
            .pending
            .iter()
            .position(|p| Some(p.request_id.as_str()) == req["request_id"].as_str())
            .ok_or_else(|| anyhow::anyhow!("Solicitud caducada"))?;
        let decision = req["decision"].as_str().unwrap_or("");
        anyhow::ensure!(
            ["always", "session", "hours", "deny"].contains(&decision),
            "Decisión inválida"
        );
        let hours = req["hours"].as_u64().unwrap_or(1);
        anyhow::ensure!((1..=8760).contains(&hours), "Horas fuera de rango");
        let p = s.api.pending.remove(index);
        s.api.grants.retain(|g| {
            !(g.id == p.id
                && g.kind == p.kind
                && g.executable.eq_ignore_ascii_case(&p.peer.executable))
        });
        s.api.grants.push(Grant {
            id: p.id.clone(),
            kind: p.kind.clone(),
            executable: p.peer.executable,
            keys: p.keys.clone(),
            expires: if decision == "hours" {
                Some(now() + hours * 3600)
            } else {
                None
            },
            denied: decision == "deny",
            session_only: decision == "session",
        });
        s.api.save(grants_path)?;
        if decision != "deny" && s.config.external_groups.iter().any(|g| g.id == p.id) {
            if let Some(g) = s.config.external_groups.iter_mut().find(|g| g.id == p.id) {
                g.reserved_keys = p.keys.clone();
                g.revision += 1;
            }
            k500_core::storage::save(config_path, &s.config)?;
            s.revision += 1;
        } else if decision != "deny" {
            let executable = s.api.grants.last().unwrap().executable.clone();
            s.config.external_groups.push(ExternalGroup {
                id: p.id,
                name: p.name,
                kind: p.kind,
                executable,
                profiles: vec![],
                active_profile: None,
                reserved_keys: p.keys,
                revision: 0,
            });
            k500_core::storage::save(config_path, &s.config)?;
            s.revision += 1;
        }
        return Ok(json!({"decision":decision}));
    }
    let token = req["session"].as_str().unwrap_or("");
    let session = s
        .api
        .sessions
        .get_mut(token)
        .ok_or_else(|| anyhow::anyhow!("Sesión ausente, revocada o caducada"))?;
    anyhow::ensure!(session.peer == *peer, "La sesión pertenece a otro proceso");
    session.at = Instant::now();
    let session = session.clone();
    if op == "api.heartbeat" {
        return Ok(json!({"active":true}));
    }
    if op == "api.close" {
        s.api.sessions.remove(token);
        return Ok(json!({"active":false}));
    }
    if op == "api.capabilities" {
        return Ok(
            json!({"api_version":"1.1","capture_features":["spatial_fill","fast_transients"],"engines":k500_core::effects::ENGINES.as_slice(),"scripts":s.scripts.keys().collect::<Vec<_>>(),"blends":k500_core::effects::BLENDS,"layout":crate::layouts::selected(&s.config.settings,&s.layouts),"reserved_keys":session.keys,"max_profiles":64,"max_layers":32,"frame_ttl_ms":5000}),
        );
    }
    if op == "api.frame" {
        let frame: Option<Vec<Option<[u8; 3]>>> = serde_json::from_value(req["colors"].clone())?;
        anyhow::ensure!(
            frame.as_ref().is_none_or(|f| f.len()
                == crate::layouts::selected(&s.config.settings, &s.layouts)
                    .keys
                    .len()),
            "Frame length must match api.capabilities.layout; each color is RGB or null"
        );
        let mask = frame
            .as_ref()
            .filter(|f| f.iter().any(Option::is_none))
            .map(|f| f.iter().map(Option::is_some).collect())
            .unwrap_or_default();
        let frame = frame.map(|f| f.into_iter().map(Option::unwrap_or_default).collect());
        let blends: Vec<Option<String>> = match req.get("blends") {
            Some(v) if !v.is_null() => serde_json::from_value(v.clone())?,
            _ => vec![],
        };
        anyhow::ensure!(
            (blends.is_empty()
                || blends.len()
                    == crate::layouts::selected(&s.config.settings, &s.layouts)
                        .keys
                        .len())
                && blends
                    .iter()
                    .flatten()
                    .all(|b| k500_core::effects::BLENDS.contains(&b.as_str())),
            "Blend array must match the selected layout"
        );
        let blend = req["blend"].as_str().unwrap_or("normal");
        let opacity = req["opacity"].as_f64().unwrap_or(1.) as f32;
        anyhow::ensure!(
            k500_core::effects::BLENDS.contains(&blend)
                && opacity.is_finite()
                && (0.0..=1.).contains(&opacity),
            "Mezcla inválida"
        );
        let v = s.api.sessions.get_mut(token).unwrap();
        v.frame = frame;
        v.frame_mask = mask;
        v.frame_blends = blends;
        v.frame_at = Instant::now();
        v.blend = blend.into();
        v.opacity = opacity;
        return Ok(json!({"accepted":true}));
    }
    let gi = s
        .config
        .external_groups
        .iter()
        .position(|g| {
            g.id == session.id
                && g.kind == session.kind
                && g.executable.eq_ignore_ascii_case(&session.peer.executable)
        })
        .ok_or_else(|| {
            anyhow::anyhow!("El usuario eliminó el grupo; solicita autorización de nuevo")
        })?;
    if op == "api.get" {
        return Ok(
            json!({"group":s.config.external_groups[gi],"revision":s.config.external_groups[gi].revision}),
        );
    }
    anyhow::ensure!(
        req["revision"].as_u64() == Some(s.config.external_groups[gi].revision),
        "Conflicto de revisión: vuelve a leer el grupo"
    );
    let mut config = s.config.clone();
    let group = &mut config.external_groups[gi];
    let mut warnings = vec![];
    match op {
        "api.put" | "api.patch" => {
            let mut value = req["profile"].clone();
            if op == "api.patch" {
                let profile_id = req["profile_id"].as_str().unwrap_or("");
                value = serde_json::to_value(
                    group
                        .profiles
                        .iter()
                        .find(|p| p.id == profile_id)
                        .ok_or_else(|| anyhow::anyhow!("Subperfil inexistente"))?,
                )?;
                merge(&mut value, &req["patch"]);
                anyhow::ensure!(
                    value["id"].as_str() == Some(profile_id),
                    "No se puede cambiar el ID mediante patch"
                );
            }
            let mut profile: Profile = serde_json::from_value(value)?;
            anyhow::ensure!(
                profile.rules.is_empty()
                    && profile.assignments.is_empty()
                    && profile.remaps.is_empty(),
                "Los subperfiles externos sólo controlan iluminación"
            );
            sanitize(&mut profile.scene, &s.scripts, &mut warnings);
            for a in &mut profile.actions {
                let mut scene = Scene {
                    name: a.name.clone(),
                    layers: a.layers.clone(),
                    blackout: vec![],
                };
                sanitize(&mut scene, &s.scripts, &mut warnings);
                a.layers = scene.layers;
            }
            profile.actions.retain(|a| !a.layers.is_empty());
            if let Some(i) = group.profiles.iter().position(|p| p.id == profile.id) {
                group.profiles[i] = profile;
            } else {
                group.profiles.push(profile);
            }
        }
        "api.delete" => {
            let profile_id = req["profile_id"].as_str().unwrap_or("");
            group.profiles.retain(|p| p.id != profile_id);
            if group.active_profile.as_deref() == Some(profile_id) {
                group.active_profile = None;
            }
        }
        "api.activate" => {
            let id = req["profile_id"].as_str();
            anyhow::ensure!(
                id.is_none_or(|id| group.profiles.iter().any(|p| p.id == id)),
                "Subperfil inexistente"
            );
            group.active_profile = id.map(String::from);
        }
        _ => anyhow::bail!("Operación API desconocida"),
    }
    group.revision += 1;
    let revision = group.revision;
    config.validate()?;
    k500_core::storage::save(config_path, &config)?;
    s.config = config;
    s.revision += 1;
    if let Some(w) = warnings.first() {
        s.warning = Some(w.clone());
    }
    Ok(json!({"revision":revision,"warnings":warnings}))
}
fn merge(target: &mut Value, patch: &Value) {
    if let (Some(t), Some(p)) = (target.as_object_mut(), patch.as_object()) {
        for (key, value) in p {
            if let Some(old) = t.get_mut(key) {
                merge(old, value);
            } else {
                t.insert(key.clone(), value.clone());
            }
        }
    } else {
        *target = patch.clone();
    }
}
