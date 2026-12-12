//! Persistance de la session : onglets ouverts, curseur, encodage, EOL actif.
//!
//! Stockée en JSON dans le répertoire de configuration utilisateur
//! (`$XDG_CONFIG_HOME/blocnote/session.json` sur Linux, `%APPDATA%\BlocNote\session.json`
//! sur Windows) et restaurée automatiquement au démarrage.

use std::fs;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::document::write_atomic;
use crate::text::{Eol, TextEncoding};

/// État persisté d'un onglet.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TabState {
    pub path: Option<PathBuf>,
    pub cursor_line: usize,
    pub cursor_col: usize,
    pub encoding: TextEncoding,
    pub eol: Eol,
}

/// Session complète de l'application.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub tabs: Vec<TabState>,
    pub active: usize,
}

pub struct SessionManager {
    pub file: PathBuf,
}

impl Default for SessionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionManager {
    /// Chemin par défaut dans le répertoire de configuration utilisateur.
    pub fn new() -> Self {
        let base = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("blocnote");
        Self::with_file(base.join("session.json"))
    }

    pub fn with_file(file: PathBuf) -> Self {
        Self { file }
    }

    /// Charge la session persistée (`None` si absente ou illisible).
    pub fn load(&self) -> Option<Session> {
        let content = fs::read_to_string(&self.file).ok()?;
        serde_json::from_str(&content).ok()
    }

    /// Sauvegarde la session (écriture atomique).
    pub fn save(&self, session: &Session) -> io::Result<()> {
        if let Some(parent) = self.file.parent() {
            fs::create_dir_all(parent)?;
        }
        let data = serde_json::to_string_pretty(session).map_err(io::Error::other)?;
        write_atomic(&self.file, data.as_bytes())
    }

    /// Supprime la session persistée.
    pub fn clear(&self) {
        let _ = fs::remove_file(&self.file);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn session_roundtrip() {
        let dir = env::temp_dir().join(format!("blocnote-session-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mgr = SessionManager::with_file(dir.join("session.json"));
        let session = Session {
            tabs: vec![TabState {
                path: Some(PathBuf::from("/tmp/a.txt")),
                cursor_line: 3,
                cursor_col: 7,
                encoding: TextEncoding::Utf8Bom,
                eol: Eol::Crlf,
            }],
            active: 0,
        };
        mgr.save(&session).unwrap();
        let loaded = mgr.load().expect("session chargée");
        assert_eq!(loaded.tabs.len(), 1);
        assert_eq!(loaded.tabs[0].cursor_line, 3);
        assert_eq!(loaded.tabs[0].eol, Eol::Crlf);
        mgr.clear();
        assert!(mgr.load().is_none());
    }
}
