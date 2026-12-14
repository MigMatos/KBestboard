use crate::model::Config;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Foreground {
    pub executable: String,
    pub title: String,
}
fn normalize(s: &str) -> String {
    s.replace('/', "\\")
        .trim_start_matches("\\\\?\\")
        .to_lowercase()
}
pub fn resolve(config: &Config, fg: &Foreground) -> (usize, String) {
    if let Some(id) = &config.manual_profile
        && let Some(i) = config.profiles.iter().position(|p| &p.id == id)
    {
        return (i, "Selección manual fijada".into());
    }
    for (i, p) in config.profiles.iter().enumerate().skip(1) {
        for r in &p.rules {
            if r.enabled
                && !r.executable.is_empty()
                && normalize(&r.executable) == normalize(&fg.executable)
                && fg
                    .title
                    .to_lowercase()
                    .contains(&r.title_contains.to_lowercase())
            {
                return (i, format!("Aplicación activa: {}", p.name));
            }
        }
    }
    (0, "Sin regla coincidente · perfil general".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Rule;
    #[test]
    fn precedence_and_exact_paths() {
        let mut c = Config::default();
        let mut p = c.profiles[0].clone();
        p.id = "app".into();
        p.rules.push(Rule {
            executable: r"C:\Apps\Editor.exe".into(),
            title_contains: "code".into(),
            enabled: true,
        });
        c.profiles.push(p);
        assert_eq!(
            resolve(
                &c,
                &Foreground {
                    executable: "c:/apps/EDITOR.exe".into(),
                    title: "Code - project".into()
                }
            )
            .0,
            1
        );
        assert_eq!(
            resolve(
                &c,
                &Foreground {
                    executable: r"D:\Apps\Editor.exe".into(),
                    title: "Code".into()
                }
            )
            .0,
            0
        );
        c.manual_profile = Some("app".into());
        assert_eq!(resolve(&c, &Foreground::default()).0, 1);
    }
}
