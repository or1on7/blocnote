//! Noyau de BlocNote, indépendant de toute GUI.
//!
//! - [`document`] : modèle de document (contenu, encodage, EOL, sauvegarde atomique)
//! - [`text`] : encodages et fins de ligne
//! - [`session`] : persistance de la session (onglets ouverts, curseur, encodage)
//! - [`autosave`] : autosauvegarde périodique et récupération après crash
//! - [`config`] : préférences utilisateur
//! - [`search`] : recherche / remplacement (substring ou regex)

pub mod autosave;
pub mod config;
pub mod document;
pub mod search;
pub mod session;
pub mod text;

pub use autosave::AutosaveManager;
pub use config::{Config, ConfigManager};
pub use document::{write_atomic, Document, DEFAULT_LARGE_FILE_THRESHOLD};
pub use search::{find_all, replace_all};
pub use session::{Session, SessionManager, TabState};
pub use text::{Eol, TextEncoding};
