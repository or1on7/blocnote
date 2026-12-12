//! Modèle de document : contenu, métadonnées et sauvegarde atomique.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::text::{detect_and_decode, encode, Eol, TextEncoding};

/// Seuil par défaut au-delà duquel un fichier est ouvert en lecture seule (50 Mo).
pub const DEFAULT_LARGE_FILE_THRESHOLD: u64 = 50 * 1024 * 1024;

/// Un document ouvert dans un onglet.
#[derive(Debug, Clone)]
pub struct Document {
    /// Chemin du fichier (`None` pour un document « Sans titre »).
    pub path: Option<PathBuf>,
    /// Contenu texte, toujours normalisé en LF en interne.
    pub text: String,
    pub encoding: TextEncoding,
    pub eol: Eol,
    /// Modifié depuis le dernier enregistrement.
    pub modified: bool,
    /// Ouvert en lecture seule (fichier volumineux).
    pub read_only: bool,
    /// Contenu rechargé depuis l'autosave (crash recovery).
    pub recovered: bool,
}

impl Document {
    pub fn untitled() -> Self {
        Self {
            path: None,
            text: String::new(),
            encoding: TextEncoding::Utf8,
            eol: Eol::Lf,
            modified: false,
            read_only: false,
            recovered: false,
        }
    }

    /// Ouvre un fichier avec le seuil de lecture seule par défaut.
    pub fn open(path: &Path) -> io::Result<Self> {
        Self::open_with_threshold(path, DEFAULT_LARGE_FILE_THRESHOLD)
    }

    /// Ouvre un fichier ; au-delà de `threshold` octets, lecture seule.
    pub fn open_with_threshold(path: &Path, threshold: u64) -> io::Result<Self> {
        let bytes = fs::read(path)?;
        let read_only = bytes.len() as u64 > threshold;
        let (encoding, raw) = detect_and_decode(&bytes);
        let eol = Eol::detect(&raw);
        let text = Eol::to_lf(&raw);
        Ok(Self {
            path: Some(path.to_path_buf()),
            text,
            encoding,
            eol,
            modified: false,
            read_only,
            recovered: false,
        })
    }

    /// Nom affiché dans l'onglet.
    pub fn display_name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Sans titre".to_string())
    }

    /// Sérialise le document : texte converti vers l'EOL d'origine, puis encodé.
    pub fn to_bytes(&self) -> Vec<u8> {
        encode(&Eol::from_lf(&self.text, self.eol), self.encoding)
    }

    /// Enregistre le document à son chemin courant.
    pub fn save(&mut self) -> io::Result<()> {
        let path = self
            .path
            .clone()
            .ok_or_else(|| io::Error::other("document sans chemin"))?;
        self.save_as(&path)
    }

    /// Enregistre le document sous `path` (écriture atomique), puis met à jour l'état.
    pub fn save_as(&mut self, path: &Path) -> io::Result<()> {
        write_atomic(path, &self.to_bytes())?;
        self.path = Some(path.to_path_buf());
        self.modified = false;
        Ok(())
    }
}

/// Écrit `data` dans `path` de façon atomique : fichier temporaire dans le même
/// répertoire, écriture, puis renommage. Les permissions du fichier existant sont
/// préservées. Un crash en cours d'écriture ne laisse jamais `path` tronqué.
pub fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    // Préserver les permissions du fichier remplacé (Unix).
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(path) {
            let mut perm = meta.permissions();
            perm.set_mode(meta.permissions().mode() & 0o777);
            let _ = tmp.as_file().set_permissions(perm);
        }
    }
    tmp.write_all(data)?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    fn tmpdir() -> PathBuf {
        let d = env::temp_dir().join(format!("blocnote-test-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn open_detects_encoding_and_eol() {
        let dir = tmpdir();
        let p = dir.join("crlf-utf8bom.txt");
        let mut data = b"\xEF\xBB\xBF".to_vec();
        data.extend_from_slice(b"ligne1\r\nligne2\r\n");
        fs::write(&p, &data).unwrap();
        let doc = Document::open(&p).unwrap();
        assert_eq!(doc.encoding, TextEncoding::Utf8Bom);
        assert_eq!(doc.eol, Eol::Crlf);
        assert_eq!(doc.text, "ligne1\nligne2\n");
        assert!(!doc.modified);
    }

    #[test]
    fn save_is_atomic_and_keeps_eol_and_encoding() {
        let dir = tmpdir();
        let p = dir.join("out.txt");
        fs::write(&p, b"a\r\nb\r\n").unwrap();
        let mut doc = Document::open(&p).unwrap();
        doc.text.push_str("c\n");
        doc.modified = true;
        doc.save().unwrap();
        assert!(!doc.modified);
        // Le fichier sur disque conserve CRLF et pas de BOM (UTF-8 par défaut détecté sans BOM)
        assert_eq!(fs::read(&p).unwrap(), b"a\r\nb\r\nc\r\n");
    }

    #[test]
    fn save_as_changes_path() {
        let dir = tmpdir();
        let p = dir.join("nouveau.txt");
        let mut doc = Document::untitled();
        doc.text = "hello\n".into();
        doc.save_as(&p).unwrap();
        assert_eq!(doc.path.as_deref(), Some(p.as_path()));
        assert_eq!(fs::read_to_string(&p).unwrap(), "hello\n");
    }

    #[test]
    fn write_atomic_preserves_unix_permissions() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let dir = tmpdir();
            let p = dir.join("perm.txt");
            fs::write(&p, b"old").unwrap();
            fs::set_permissions(&p, fs::Permissions::from_mode(0o640)).unwrap();
            write_atomic(&p, b"new").unwrap();
            let mode = fs::metadata(&p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o640);
            assert_eq!(fs::read(&p).unwrap(), b"new");
        }
    }

    #[test]
    fn large_file_opens_read_only() {
        let dir = tmpdir();
        let p = dir.join("gros.txt");
        fs::write(&p, vec![b'x'; 2048]).unwrap();
        let doc = Document::open_with_threshold(&p, 1024).unwrap();
        assert!(doc.read_only);
        let doc2 = Document::open_with_threshold(&p, 4096).unwrap();
        assert!(!doc2.read_only);
    }
}
