//! Autosauvegarde périodique et récupération après crash.
//!
//! Les buffers modifiés sont écrits dans un répertoire de secours
//! (`~/.local/share/blocnote/autosave/`, `%LOCALAPPDATA%\BlocNote\autosave\`),
//! jamais à la place du fichier de l'utilisateur. Au lancement, si un autosave est
//! plus récent que le fichier (ou que le fichier a disparu), son contenu est proposé.

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::document::write_atomic;

pub struct AutosaveManager {
    pub dir: PathBuf,
}

impl Default for AutosaveManager {
    fn default() -> Self {
        Self::new()
    }
}

impl AutosaveManager {
    /// Répertoire par défaut dans le répertoire de données utilisateur.
    pub fn new() -> Self {
        let base = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("blocnote")
            .join("autosave");
        Self::with_dir(base)
    }

    pub fn with_dir(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Clé d'autosave stable pour un chemin de fichier.
    pub fn key_for_path(path: &Path) -> String {
        let mut h = DefaultHasher::new();
        path.to_string_lossy().hash(&mut h);
        format!("{:016x}", h.finish())
    }

    fn file_for(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{key}.autosave"))
    }

    /// Écrit un autosave (atomique).
    pub fn save(&self, key: &str, content: &str) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        write_atomic(&self.file_for(key), content.as_bytes())
    }

    /// Relit un autosave.
    pub fn load(&self, key: &str) -> Option<String> {
        fs::read_to_string(self.file_for(key)).ok()
    }

    /// Supprime un autosave (après un enregistrement réussi).
    pub fn remove(&self, key: &str) {
        let _ = fs::remove_file(self.file_for(key));
    }

    /// Date de modification d'un autosave.
    pub fn mtime(&self, key: &str) -> Option<SystemTime> {
        fs::metadata(self.file_for(key))
            .and_then(|m| m.modified())
            .ok()
    }

    /// Liste les autosaves présents : (clé, mtime).
    pub fn entries(&self) -> Vec<(String, SystemTime)> {
        let mut out = Vec::new();
        if let Ok(rd) = fs::read_dir(&self.dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x == "autosave") {
                    let key = p.file_stem().unwrap().to_string_lossy().into_owned();
                    if let Ok(m) = e.metadata().and_then(|m| m.modified()) {
                        out.push((key, m));
                    }
                }
            }
        }
        out
    }

    /// Supprime tous les autosaves (fermeture normale après enregistrement).
    pub fn clear(&self) {
        if let Ok(rd) = fs::read_dir(&self.dir) {
            for e in rd.flatten() {
                let _ = fs::remove_file(e.path());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn autosave_roundtrip_and_clear() {
        let dir = env::temp_dir().join(format!("blocnote-autosave-{}", std::process::id()));
        let mgr = AutosaveManager::with_dir(dir.clone());
        let key = AutosaveManager::key_for_path(Path::new("/tmp/mon fichier.txt"));
        assert!(mgr.load(&key).is_none());
        mgr.save(&key, "contenu modifie").unwrap();
        assert_eq!(mgr.load(&key).as_deref(), Some("contenu modifie"));
        assert!(mgr.mtime(&key).is_some());
        assert_eq!(mgr.entries().len(), 1);
        mgr.remove(&key);
        assert!(mgr.load(&key).is_none());
        mgr.save(&key, "x").unwrap();
        mgr.clear();
        assert!(mgr.entries().is_empty());
    }

    #[test]
    fn key_is_stable_and_path_dependent() {
        let a = AutosaveManager::key_for_path(Path::new("/tmp/a.txt"));
        let b = AutosaveManager::key_for_path(Path::new("/tmp/a.txt"));
        let c = AutosaveManager::key_for_path(Path::new("/tmp/b.txt"));
        assert_eq!(a, b);
        assert_ne!(a, c);
    }
}
