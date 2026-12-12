//! Préférences utilisateur (JSON dans le répertoire de configuration).

use std::fs;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::document::write_atomic;

/// Préférences de l'application. Tout est activé par défaut (persistance par défaut).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Intervalle d'autosauvegarde en secondes.
    pub autosave_interval_secs: u64,
    /// Restaurer la session au démarrage.
    pub restore_session: bool,
    /// Seuil (Mo) au-delà duquel un fichier s'ouvre en lecture seule.
    pub large_file_threshold_mb: u64,
    /// Recherche insensible à la casse.
    pub case_sensitive_search: bool,
    /// Interpréter la recherche comme une expression régulière.
    pub use_regex: bool,
    /// Langue de l'interface ("fr" ou "en").
    pub language: String,
    /// Thème de l'interface ("light" ou "dark") — clair par défaut, façon Notepad++.
    pub theme: String,
    /// Derniers fichiers ouverts (menu « Ouvrir récent »), plus récent en premier.
    pub recent_files: Vec<PathBuf>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            autosave_interval_secs: 30,
            restore_session: true,
            large_file_threshold_mb: 50,
            case_sensitive_search: false,
            use_regex: false,
            language: "fr".to_string(),
            theme: "light".to_string(),
            recent_files: Vec::new(),
        }
    }
}

pub struct ConfigManager {
    pub file: PathBuf,
}

impl Default for ConfigManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ConfigManager {
    pub fn new() -> Self {
        let base = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("blocnote");
        Self::with_file(base.join("config.json"))
    }

    pub fn with_file(file: PathBuf) -> Self {
        Self { file }
    }

    pub fn load(&self) -> Option<Config> {
        let content = fs::read_to_string(&self.file).ok()?;
        serde_json::from_str(&content).ok()
    }

    pub fn save(&self, config: &Config) -> io::Result<()> {
        if let Some(parent) = self.file.parent() {
            fs::create_dir_all(parent)?;
        }
        let data = serde_json::to_string_pretty(config).map_err(io::Error::other)?;
        write_atomic(&self.file, data.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn config_defaults_are_persistent_by_default() {
        let c = Config::default();
        assert!(c.restore_session);
        assert_eq!(c.autosave_interval_secs, 30);
    }

    #[test]
    fn config_roundtrip() {
        let dir = env::temp_dir().join(format!("blocnote-config-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mgr = ConfigManager::with_file(dir.join("config.json"));
        assert!(mgr.load().is_none());
        let c = Config {
            language: "en".into(),
            recent_files: vec![PathBuf::from("/tmp/a.py"), PathBuf::from("/tmp/b.json")],
            ..Default::default()
        };
        mgr.save(&c).unwrap();
        let loaded = mgr.load().unwrap();
        assert_eq!(loaded.language, "en");
        assert_eq!(loaded.recent_files.len(), 2);
    }

    #[test]
    fn old_config_without_recent_files_still_loads() {
        // Un config.json ancien (sans le champ recent_files) doit charger avec la valeur par défaut.
        let dir = env::temp_dir().join(format!("blocnote-config-old-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let f = dir.join("config.json");
        fs::write(&f, r#"{"autosave_interval_secs": 60}"#).unwrap();
        let mgr = ConfigManager::with_file(f);
        let c = mgr.load().unwrap();
        assert_eq!(c.autosave_interval_secs, 60);
        assert!(c.recent_files.is_empty());
        assert!(c.restore_session);
    }
}
