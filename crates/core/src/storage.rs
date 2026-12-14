use crate::model::Config;
use std::{fs, io::Write, path::Path};
pub const MAX_CONFIG_BYTES: u64 = 8 * 1024 * 1024;
pub fn read_config(path: &Path) -> anyhow::Result<Config> {
    anyhow::ensure!(
        fs::metadata(path)?.len() <= MAX_CONFIG_BYTES,
        "Configuración demasiado grande"
    );
    let config: Config = serde_json::from_slice(&fs::read(path)?)?;
    config.validate()?;
    Ok(config)
}
pub fn load(path: &Path) -> anyhow::Result<(Config, Option<String>)> {
    if !path.exists() {
        return Ok((Config::default(), None));
    }
    match read_config(path) {
        Ok(c) => Ok((c, None)),
        Err(e) => {
            let backup = path.with_extension("json.bak");
            match read_config(&backup) {
                Ok(c) => Ok((
                    c,
                    Some(format!("Configuración recuperada de copia anterior: {e}")),
                )),
                Err(_) => anyhow::bail!("Configuración dañada; no se sobrescribió: {e}"),
            }
        }
    }
}
pub fn save(path: &Path, config: &Config) -> anyhow::Result<()> {
    config.validate()?;
    let bytes = serde_json::to_vec_pretty(config)?;
    anyhow::ensure!(
        bytes.len() as u64 <= MAX_CONFIG_BYTES,
        "Configuración demasiado grande"
    );
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    let mut file = fs::File::create(&tmp)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    if path.exists() && read_config(path).is_ok() {
        fs::copy(path, path.with_extension("json.bak"))?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recover_and_reject_future_schema() {
        let dir = std::env::temp_dir().join(format!("k500-storage-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("config.json");
        let c = Config::default();
        save(&p, &c).unwrap();
        save(&p, &c).unwrap();
        fs::write(&p, b"broken").unwrap();
        assert!(load(&p).unwrap().1.is_some());
        let mut future = c;
        future.schema_version = 99;
        assert!(save(&p, &future).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
