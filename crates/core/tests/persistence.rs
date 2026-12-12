//! Scénarios de persistance par défaut : session + autosave + crash recovery.

use std::fs;
use std::path::PathBuf;

use blocnote_core::{
    AutosaveManager, Document, Eol, Session, SessionManager, TabState, TextEncoding,
};

fn workdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("blocnote-it-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn open_modify_close_reopen_restores_session_and_content() {
    let dir = workdir("session");
    let file = dir.join("notes.txt");
    fs::write(&file, "contenu initial\n").unwrap();

    // "Premier lancement" : ouverture + modification + autosave + sauvegarde de session.
    let session_mgr = SessionManager::with_file(dir.join("cfg/session.json"));
    let autosave = AutosaveManager::with_dir(dir.join("data/autosave"));

    let mut doc = Document::open(&file).unwrap();
    doc.text.push_str("modifie sans enregistrer\n");
    doc.modified = true;
    let key = AutosaveManager::key_for_path(&file);
    autosave.save(&key, &doc.text).unwrap();
    session_mgr
        .save(&Session {
            tabs: vec![TabState {
                path: Some(file.clone()),
                cursor_line: 1,
                cursor_col: 0,
                encoding: doc.encoding,
                eol: doc.eol,
            }],
            active: 0,
        })
        .unwrap();

    // "Second lancement" (après crash) : la session est restaurée…
    let session = session_mgr.load().expect("session restaurée");
    assert_eq!(session.tabs.len(), 1);
    assert_eq!(session.tabs[0].path.as_deref(), Some(file.as_path()));

    // …et comme l'autosave est plus récent que le fichier, son contenu est proposé.
    let mut doc2 = Document::open(&file).unwrap();
    let file_mtime = fs::metadata(&file).unwrap().modified().unwrap();
    let auto_mtime = autosave.mtime(&key).unwrap();
    assert!(auto_mtime >= file_mtime);
    if let Some(content) = autosave.load(&key) {
        if auto_mtime >= file_mtime {
            doc2.text = content;
            doc2.modified = true;
            doc2.recovered = true;
        }
    }
    assert!(doc2.recovered);
    assert!(doc2.text.contains("modifie sans enregistrer"));
}

#[test]
fn save_removes_autosave_and_marks_clean() {
    let dir = workdir("clean");
    let file = dir.join("a.txt");
    fs::write(&file, "v1\n").unwrap();
    let autosave = AutosaveManager::with_dir(dir.join("autosave"));
    let key = AutosaveManager::key_for_path(&file);

    let mut doc = Document::open(&file).unwrap();
    doc.text = "v2\n".into();
    doc.modified = true;
    autosave.save(&key, &doc.text).unwrap();

    doc.save().unwrap();
    autosave.remove(&key); // ce que fait la GUI après un enregistrement réussi

    assert!(!doc.modified);
    assert!(autosave.load(&key).is_none());
    assert_eq!(fs::read_to_string(&file).unwrap(), "v2\n");
}

#[test]
fn eol_and_encoding_survive_a_save_cycle() {
    let dir = workdir("eol");
    let file = dir.join("win.txt");
    fs::write(&file, b"a\r\nb\r\n").unwrap();
    let mut doc = Document::open(&file).unwrap();
    assert_eq!(doc.eol, Eol::Crlf);
    doc.encoding = TextEncoding::Utf8Bom;
    doc.text.push_str("c\n");
    doc.save().unwrap();
    let raw = fs::read(&file).unwrap();
    assert!(raw.starts_with(b"\xEF\xBB\xBF"));
    assert_eq!(&raw[3..], b"a\r\nb\r\nc\r\n");
}
