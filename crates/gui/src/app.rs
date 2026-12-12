//! Fenêtre principale de BlocNote (egui), inspirée de l'interface de Notepad++ :
//! barre de menus, barre d'outils, onglets, panneau de recherche, barre d'état.
//! La persistance (session + autosave) est branchée sur `blocnote-core`.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use blocnote_core::{
    default_extension, file_type_name_for_path, find_all, replace_all, syntax_name_for_path,
    AutosaveManager, Config, ConfigManager, Document, Eol, Session, SessionManager, TabState,
    TextEncoding, FILE_TYPES,
};

/// Au-delà de cette taille, pas de coloration syntaxique (perf du rendu).
const HIGHLIGHT_MAX_BYTES: usize = 2 * 1024 * 1024;

use crate::i18n::I18n;

/// Un onglet = un document + état UI (curseur).
struct Tab {
    doc: Document,
    id: u64,
    /// Dernière position connue du curseur (ligne, colonne), 0-based.
    cursor: Option<(usize, usize)>,
    /// Curseur à restaurer au premier rendu (session restaurée).
    pending_cursor: Option<(usize, usize)>,
}

/// Action demandée par un raccourci clavier ou un bouton.
/// Certaines variantes ne sont déclenchées que par les menus/boutons
/// (les raccourcis globaux n'en construisent qu'une partie).
#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq)]
enum AppAction {
    New,
    Open,
    Save,
    SaveAs,
    SaveAll,
    CloseTab,
    NextTab,
    PrevTab,
    Find,
    Replace,
    Quit,
    Cut,
    Copy,
    Paste,
    Undo,
    Redo,
    SelectAll,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    ThemeLight,
    ThemeDark,
    About,
}

/// Action en attente de confirmation (modifications non enregistrées).
enum Confirm {
    Quit,
    CloseTab(usize),
}

pub struct App {
    tabs: Vec<Tab>,
    active: usize,
    next_id: u64,
    config: Config,
    config_manager: ConfigManager,
    session_manager: SessionManager,
    autosave: AutosaveManager,
    last_autosave: Instant,
    search_open: bool,
    search_query: String,
    replace_with: String,
    last_counted_query: String,
    search_count: usize,
    all_tabs_counts: Vec<usize>,
    /// Sélection courante de l'éditeur, en octets (start, end).
    last_selection: Option<(usize, usize)>,
    status_msg: String,
    confirm: Option<Confirm>,
    show_about: bool,
    i18n: I18n,
}

/// Envoie un événement clavier à egui (les boutons Annuler/Couper/… simulent
/// les raccourcis, consommés par le TextEdit qui a le focus).
fn send_key(ctx: &egui::Context, key: egui::Key, modifiers: egui::Modifiers) {
    ctx.input_mut(|i| {
        i.events.push(egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers,
        });
    });
}

/// Convertit un index de caractères en (ligne, colonne), 0-based.
fn line_col_of(text: &str, char_index: usize) -> (usize, usize) {
    let mut line = 0;
    let mut col = 0;
    for (i, ch) in text.chars().enumerate() {
        if i >= char_index {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 0;
        } else {
            col += 1;
        }
    }
    (line, col)
}

/// Convertit (ligne, colonne) 0-based en index de caractères (borné à la fin du texte).
fn char_index_of_line_col(text: &str, line: usize, col: usize) -> usize {
    let mut current_line = 0;
    let mut index = 0;
    let mut col_count = 0;
    for ch in text.chars() {
        if current_line == line && col_count == col {
            return index;
        }
        index += 1;
        if ch == '\n' {
            current_line += 1;
            col_count = 0;
        } else {
            col_count += 1;
        }
    }
    index
}

/// Convertit un index de caractères en offset d'octets.
fn char_to_byte(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map(|(b, _)| b)
        .unwrap_or(text.len())
}

impl App {
    pub fn new(args: &[String]) -> Self {
        let config_manager = ConfigManager::new();
        let config = config_manager.load().unwrap_or_default();
        let i18n = I18n::load(&config.language);
        let session_manager = SessionManager::new();
        let autosave = AutosaveManager::new();

        let mut app = Self {
            tabs: Vec::new(),
            active: 0,
            next_id: 1,
            config,
            config_manager,
            session_manager,
            autosave,
            last_autosave: Instant::now(),
            search_open: false,
            search_query: String::new(),
            replace_with: String::new(),
            last_counted_query: String::new(),
            search_count: 0,
            all_tabs_counts: Vec::new(),
            last_selection: None,
            status_msg: String::new(),
            confirm: None,
            show_about: false,
            i18n,
        };

        // Fichiers passés en ligne de commande.
        for arg in args.iter().filter(|a| !a.starts_with('-')) {
            app.open_path(PathBuf::from(arg));
        }

        // Restauration de session (persistance par défaut).
        if app.tabs.is_empty() && app.config.restore_session {
            if let Some(session) = app.session_manager.load() {
                for state in &session.tabs {
                    if let Some(p) = &state.path {
                        let idx = app.tabs.len();
                        app.open_path(p.clone());
                        if let Some(tab) = app.tabs.get_mut(idx) {
                            tab.pending_cursor = Some((state.cursor_line, state.cursor_col));
                        }
                    } else {
                        app.new_tab();
                    }
                }
                if !session.tabs.is_empty() {
                    app.active = session.active.min(app.tabs.len().saturating_sub(1));
                }
            }
        }

        if app.tabs.is_empty() {
            app.new_tab();
        }
        app
    }

    // ------------------------------------------------------------------ onglets

    fn new_tab(&mut self) {
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(Tab {
            doc: Document::untitled(),
            id,
            cursor: None,
            pending_cursor: None,
        });
        self.active = self.tabs.len() - 1;
        self.save_session();
    }

    fn open_path(&mut self, path: PathBuf) {
        let threshold = self.config.large_file_threshold_mb * 1024 * 1024;
        match Document::open_with_threshold(&path, threshold) {
            Ok(mut doc) => {
                // Récupération après crash : autosave plus récent que le fichier,
                // ou fichier supprimé depuis.
                let key = AutosaveManager::key_for_path(&path);
                if let Some(content) = self.autosave.load(&key) {
                    let file_mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
                    let auto_mtime = self.autosave.mtime(&key);
                    let newer = match (file_mtime, auto_mtime) {
                        (None, Some(_)) => true,
                        (Some(f), Some(a)) => a > f,
                        _ => false,
                    };
                    if newer {
                        doc.text = content;
                        doc.modified = true;
                        doc.recovered = true;
                        self.status_msg = self.i18n.t("status_recovered");
                    }
                }
                // Menu « Ouvrir récent » : le fichier ouvert passe en tête de liste.
                if let Some(p) = &doc.path {
                    let p = p.clone();
                    self.config.recent_files.retain(|r| *r != p);
                    self.config.recent_files.insert(0, p);
                    self.config.recent_files.truncate(10);
                    self.save_config();
                }
                let id = self.next_id;
                self.next_id += 1;
                self.tabs.push(Tab {
                    doc,
                    id,
                    cursor: None,
                    pending_cursor: None,
                });
                self.active = self.tabs.len() - 1;
            }
            Err(e) => {
                self.status_msg = format!(
                    "{} : {} ({e})",
                    self.i18n.t("status_open_error"),
                    path.display()
                );
            }
        }
        self.save_session();
    }

    fn open_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new().pick_file() {
            self.open_path(path);
        }
    }

    fn close_tab(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        if self.tabs[i].doc.modified {
            self.confirm = Some(Confirm::CloseTab(i));
        } else {
            self.remove_tab(i);
        }
    }

    fn remove_tab(&mut self, i: usize) {
        if let Some(t) = self.tabs.get(i) {
            if let Some(p) = &t.doc.path {
                self.autosave.remove(&AutosaveManager::key_for_path(p));
            }
        }
        if i < self.tabs.len() {
            self.tabs.remove(i);
        }
        if self.active >= self.tabs.len() {
            self.active = self.tabs.len().saturating_sub(1);
        }
        self.save_session();
    }

    fn next_tab(&mut self, forward: bool) {
        if self.tabs.len() < 2 {
            return;
        }
        if forward {
            self.active = (self.active + 1) % self.tabs.len();
        } else {
            self.active = (self.active + self.tabs.len() - 1) % self.tabs.len();
        }
        self.save_session();
    }

    // ------------------------------------------------------------- enregistrement

    fn save_active(&mut self) {
        if self.tabs.is_empty() {
            return;
        }
        if self.tabs[self.active].doc.path.is_none() {
            self.save_as_dialog();
            return;
        }
        let (res, path) = {
            let tab = &mut self.tabs[self.active];
            (tab.doc.save(), tab.doc.path.clone())
        };
        match res {
            Ok(()) => {
                if let Some(p) = path {
                    self.autosave.remove(&AutosaveManager::key_for_path(&p));
                }
                let name = self.tabs[self.active].doc.display_name();
                self.status_msg = format!("{} : {name}", self.i18n.t("status_saved"));
            }
            Err(e) => {
                self.status_msg = format!("{e}");
            }
        }
        self.save_session();
    }

    fn save_as_dialog(&mut self) {
        if self.tabs.is_empty() {
            return;
        }
        let current_path = self.tabs[self.active].doc.path.clone();

        // Filtres par type de fichier (comme Notepad++), nom par défaut adapté.
        let mut dlg = rfd::FileDialog::new();
        for ft in FILE_TYPES {
            dlg = dlg.add_filter(
                format!("{} (*.{})", ft.name, ft.extensions.join(", *.")),
                ft.extensions,
            );
        }
        let default_name = match &current_path {
            Some(p) => p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "sans-titre.txt".to_string()),
            None => format!(
                "sans-titre.{}",
                current_path
                    .as_deref()
                    .map(default_extension)
                    .unwrap_or("txt")
            ),
        };
        let picked = dlg.set_file_name(&default_name).save_file();
        if let Some(mut path) = picked {
            // Si l'utilisateur a tapé un nom sans extension, ajouter celle du type
            // courant (ou .txt par défaut).
            if path.extension().is_none() {
                let ext = current_path
                    .as_deref()
                    .map(default_extension)
                    .unwrap_or("txt");
                path = path.with_extension(ext);
            }
            let res = self.tabs[self.active].doc.save_as(&path);
            match res {
                Ok(()) => {
                    self.autosave.remove(&AutosaveManager::key_for_path(&path));
                    self.status_msg =
                        format!("{} : {}", self.i18n.t("status_saved"), path.display());
                }
                Err(e) => self.status_msg = format!("{e}"),
            }
            self.save_session();
        }
    }

    fn save_all(&mut self) {
        for i in 0..self.tabs.len() {
            if self.tabs[i].doc.modified {
                if self.tabs[i].doc.path.is_none() {
                    continue; // "Enregistrer sous…" manuel pour les sans-titre
                }
                let res = self.tabs[i].doc.save();
                if res.is_ok() {
                    if let Some(p) = self.tabs[i].doc.path.clone() {
                        self.autosave.remove(&AutosaveManager::key_for_path(&p));
                    }
                }
            }
        }
        self.status_msg = self.i18n.t("status_saved");
        self.save_session();
    }

    // ------------------------------------------------------- couper/copier/coller

    fn selection_or_cursor_bytes(&self) -> Option<(usize, usize)> {
        if let Some(tab) = self.tabs.get(self.active) {
            if let Some((a, b)) = self.last_selection {
                return Some((a, b));
            }
            let c = tab.cursor?;
            let ci = char_index_of_line_col(&tab.doc.text, c.0, c.1);
            let byte = char_to_byte(&tab.doc.text, ci);
            return Some((byte, byte));
        }
        None
    }

    fn copy_selection(&self) {
        let Some((a, b)) = self.last_selection else {
            return;
        };
        if let Some(tab) = self.tabs.get(self.active) {
            if a < b {
                if let Ok(mut cb) = arboard::Clipboard::new() {
                    let _ = cb.set_text(tab.doc.text[a..b].to_string());
                }
            }
        }
    }

    fn cut_selection(&mut self) {
        let Some((a, b)) = self.last_selection else {
            return;
        };
        if a >= b || self.tabs.is_empty() {
            return;
        }
        let (clip, new_text, ci) = {
            let tab = &self.tabs[self.active];
            let s = tab.doc.text[a..b].to_string();
            let mut t = tab.doc.text.clone();
            t.replace_range(a..b, "");
            let ci = t[..a].chars().count();
            (s, t, ci)
        };
        if let Ok(mut cb) = arboard::Clipboard::new() {
            let _ = cb.set_text(clip);
        }
        let tab = &mut self.tabs[self.active];
        tab.doc.text = new_text;
        tab.doc.modified = true;
        tab.pending_cursor = Some(line_col_of(&tab.doc.text, ci));
        self.last_selection = None;
        self.save_session();
    }

    fn paste_clipboard(&mut self) {
        let Ok(mut cb) = arboard::Clipboard::new() else {
            return;
        };
        let Ok(text) = cb.get_text() else { return };
        if text.is_empty() || self.tabs.is_empty() {
            return;
        }
        let Some((a, b)) = self.selection_or_cursor_bytes() else {
            return;
        };
        let (new_text, ci) = {
            let tab = &self.tabs[self.active];
            let mut t = tab.doc.text.clone();
            t.replace_range(a..b, &text);
            let ci = t[..a].chars().count() + text.chars().count();
            (t, ci)
        };
        let tab = &mut self.tabs[self.active];
        tab.doc.text = new_text;
        tab.doc.modified = true;
        tab.pending_cursor = Some(line_col_of(&tab.doc.text, ci));
        self.save_session();
    }

    // ------------------------------------------------------------- persistance

    fn save_session(&self) {
        let tabs = self
            .tabs
            .iter()
            .map(|t| TabState {
                path: t.doc.path.clone(),
                cursor_line: t.cursor.map(|c| c.0).unwrap_or(0),
                cursor_col: t.cursor.map(|c| c.1).unwrap_or(0),
                encoding: t.doc.encoding,
                eol: t.doc.eol,
            })
            .collect();
        let session = Session {
            tabs,
            active: self.active,
        };
        if let Err(e) = self.session_manager.save(&session) {
            eprintln!("blocnote: session non sauvegardée: {e}");
        }
    }

    fn save_config(&self) {
        if let Err(e) = self.config_manager.save(&self.config) {
            eprintln!("blocnote: config non sauvegardée: {e}");
        }
    }

    fn autosave_dirty(&self) {
        for t in &self.tabs {
            if t.doc.modified {
                let key = t
                    .doc
                    .path
                    .as_ref()
                    .map(|p| AutosaveManager::key_for_path(p))
                    .unwrap_or_else(|| format!("untitled-{}", t.id));
                if let Err(e) = self.autosave.save(&key, &t.doc.text) {
                    eprintln!("blocnote: autosave: {e}");
                }
            }
        }
    }

    // ----------------------------------------------------------------- fermeture

    fn ask_quit(&mut self, ctx: &egui::Context) {
        if self.tabs.iter().any(|t| t.doc.modified) {
            self.confirm = Some(Confirm::Quit);
        } else {
            self.quit_now(ctx);
        }
    }

    fn quit_now(&mut self, ctx: &egui::Context) {
        self.save_session();
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn resolve_confirm(&mut self, ctx: &egui::Context) {
        match self.confirm.take() {
            Some(Confirm::Quit) => self.quit_now(ctx),
            Some(Confirm::CloseTab(i)) => self.remove_tab(i),
            None => {}
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // --- thème (clair par défaut, façon Notepad++) ---
        let visuals = if self.config.theme == "dark" {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        ctx.set_visuals(visuals);

        // --- raccourcis globaux ---
        let mut action: Option<AppAction> = None;
        ctx.input_mut(|i| {
            let ctrl = egui::Modifiers::CTRL;
            let ctrl_shift = egui::Modifiers::CTRL | egui::Modifiers::SHIFT;
            let sc = |m: egui::Modifiers, k: egui::Key| egui::KeyboardShortcut::new(m, k);
            if i.consume_shortcut(&sc(ctrl, egui::Key::N)) {
                action = Some(AppAction::New);
            }
            if i.consume_shortcut(&sc(ctrl, egui::Key::O)) {
                action = Some(AppAction::Open);
            }
            if i.consume_shortcut(&sc(ctrl, egui::Key::S)) {
                action = Some(AppAction::Save);
            }
            if i.consume_shortcut(&sc(ctrl_shift, egui::Key::S)) {
                action = Some(AppAction::SaveAs);
            }
            if i.consume_shortcut(&sc(ctrl, egui::Key::W)) {
                action = Some(AppAction::CloseTab);
            }
            if i.consume_shortcut(&sc(ctrl, egui::Key::F)) {
                action = Some(AppAction::Find);
            }
            if i.consume_shortcut(&sc(ctrl, egui::Key::H)) {
                action = Some(AppAction::Replace);
            }
            if i.consume_shortcut(&sc(ctrl, egui::Key::Q)) {
                action = Some(AppAction::Quit);
            }
            if i.consume_shortcut(&sc(ctrl, egui::Key::Tab)) {
                action = Some(AppAction::NextTab);
            }
            if i.consume_shortcut(&sc(ctrl_shift, egui::Key::Tab)) {
                action = Some(AppAction::PrevTab);
            }
            if i.consume_shortcut(&sc(ctrl, egui::Key::Equals)) {
                action = Some(AppAction::ZoomIn);
            }
            if i.consume_shortcut(&sc(ctrl, egui::Key::Minus)) {
                action = Some(AppAction::ZoomOut);
            }
            if i.consume_shortcut(&sc(ctrl, egui::Key::Num0)) {
                action = Some(AppAction::ZoomReset);
            }
        });
        match action {
            Some(AppAction::New) => self.new_tab(),
            Some(AppAction::Open) => self.open_dialog(),
            Some(AppAction::Save) => self.save_active(),
            Some(AppAction::SaveAs) => self.save_as_dialog(),
            Some(AppAction::SaveAll) => self.save_all(),
            Some(AppAction::CloseTab) => self.close_tab(self.active),
            Some(AppAction::NextTab) => self.next_tab(true),
            Some(AppAction::PrevTab) => self.next_tab(false),
            Some(AppAction::Find) | Some(AppAction::Replace) => self.search_open = true,
            Some(AppAction::Quit) => self.ask_quit(ctx),
            Some(AppAction::Cut) => self.cut_selection(),
            Some(AppAction::Copy) => self.copy_selection(),
            Some(AppAction::Paste) => self.paste_clipboard(),
            Some(AppAction::Undo) => send_key(ctx, egui::Key::Z, egui::Modifiers::CTRL),
            Some(AppAction::Redo) => send_key(ctx, egui::Key::Y, egui::Modifiers::CTRL),
            Some(AppAction::SelectAll) => send_key(ctx, egui::Key::A, egui::Modifiers::CTRL),
            Some(AppAction::ZoomIn) => {
                let z = (ctx.zoom_factor() * 1.1).min(3.0);
                ctx.set_zoom_factor(z);
            }
            Some(AppAction::ZoomOut) => {
                let z = (ctx.zoom_factor() / 1.1).max(0.5);
                ctx.set_zoom_factor(z);
            }
            Some(AppAction::ZoomReset) => ctx.set_zoom_factor(1.0),
            Some(AppAction::ThemeLight) => {
                self.config.theme = "light".into();
                self.save_config();
            }
            Some(AppAction::ThemeDark) => {
                self.config.theme = "dark".into();
                self.save_config();
            }
            Some(AppAction::About) => self.show_about = true,
            None => {}
        }

        // --- autosave périodique (persistance par défaut) ---
        let interval = Duration::from_secs(self.config.autosave_interval_secs.max(5));
        if self.last_autosave.elapsed() >= interval {
            self.autosave_dirty();
            self.last_autosave = Instant::now();
        }
        ctx.request_repaint_after(Duration::from_secs(1));

        // --- barre de menus ---
        egui::TopBottomPanel::top("menubar").show(ctx, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button(self.i18n.t("menu_file"), |ui| {
                    if ui
                        .button(format!("{}\tCtrl+N", self.i18n.t("file_new")))
                        .clicked()
                    {
                        self.new_tab();
                        ui.close();
                    }
                    if ui
                        .button(format!("{}\tCtrl+O", self.i18n.t("file_open")))
                        .clicked()
                    {
                        self.open_dialog();
                        ui.close();
                    }
                    let recents = self.config.recent_files.clone();
                    if !recents.is_empty() {
                        ui.separator();
                        ui.menu_button(self.i18n.t("recent_open"), |ui| {
                            for p in &recents {
                                if ui.button(p.display().to_string()).clicked() {
                                    let p = p.clone();
                                    self.open_path(p);
                                    ui.close();
                                }
                            }
                            ui.separator();
                            if ui.button(self.i18n.t("recent_clear")).clicked() {
                                self.config.recent_files.clear();
                                self.save_config();
                                ui.close();
                            }
                        });
                    }
                    if ui
                        .button(format!("{}\tCtrl+S", self.i18n.t("file_save")))
                        .clicked()
                    {
                        self.save_active();
                        ui.close();
                    }
                    if ui
                        .button(format!("{}\tCtrl+Maj+S", self.i18n.t("file_save_as")))
                        .clicked()
                    {
                        self.save_as_dialog();
                        ui.close();
                    }
                    if ui.button(self.i18n.t("file_save_all")).clicked() {
                        self.save_all();
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .button(format!("{}\tCtrl+Q", self.i18n.t("quit")))
                        .clicked()
                    {
                        self.ask_quit(ctx);
                        ui.close();
                    }
                });
                ui.menu_button(self.i18n.t("menu_edit"), |ui| {
                    if ui
                        .button(format!("{}\tCtrl+Z", self.i18n.t("edit_undo")))
                        .clicked()
                    {
                        send_key(ctx, egui::Key::Z, egui::Modifiers::CTRL);
                        ui.close();
                    }
                    if ui
                        .button(format!("{}\tCtrl+Y", self.i18n.t("edit_redo")))
                        .clicked()
                    {
                        send_key(ctx, egui::Key::Y, egui::Modifiers::CTRL);
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .button(format!("{}\tCtrl+X", self.i18n.t("edit_cut")))
                        .clicked()
                    {
                        self.cut_selection();
                        ui.close();
                    }
                    if ui
                        .button(format!("{}\tCtrl+C", self.i18n.t("edit_copy")))
                        .clicked()
                    {
                        self.copy_selection();
                        ui.close();
                    }
                    if ui
                        .button(format!("{}\tCtrl+V", self.i18n.t("edit_paste")))
                        .clicked()
                    {
                        self.paste_clipboard();
                        ui.close();
                    }
                    if ui
                        .button(format!("{}\tCtrl+A", self.i18n.t("edit_select_all")))
                        .clicked()
                    {
                        send_key(ctx, egui::Key::A, egui::Modifiers::CTRL);
                        ui.close();
                    }
                });
                ui.menu_button(self.i18n.t("menu_search"), |ui| {
                    if ui
                        .button(format!("{}\tCtrl+F", self.i18n.t("search_find")))
                        .clicked()
                    {
                        self.search_open = true;
                        ui.close();
                    }
                    if ui
                        .button(format!("{}\tCtrl+H", self.i18n.t("search_replace")))
                        .clicked()
                    {
                        self.search_open = true;
                        ui.close();
                    }
                });
                ui.menu_button(self.i18n.t("menu_view"), |ui| {
                    if ui
                        .button(format!("{}\tCtrl++", self.i18n.t("view_zoom_in")))
                        .clicked()
                    {
                        let z = (ctx.zoom_factor() * 1.1).min(3.0);
                        ctx.set_zoom_factor(z);
                        ui.close();
                    }
                    if ui
                        .button(format!("{}\tCtrl+-", self.i18n.t("view_zoom_out")))
                        .clicked()
                    {
                        let z = (ctx.zoom_factor() / 1.1).max(0.5);
                        ctx.set_zoom_factor(z);
                        ui.close();
                    }
                    if ui
                        .button(format!("{}\tCtrl+0", self.i18n.t("view_zoom_reset")))
                        .clicked()
                    {
                        ctx.set_zoom_factor(1.0);
                        ui.close();
                    }
                    ui.separator();
                    ui.label(self.i18n.t("view_theme"));
                    if ui
                        .selectable_label(
                            self.config.theme == "light",
                            self.i18n.t("view_theme_light"),
                        )
                        .clicked()
                    {
                        self.config.theme = "light".into();
                        self.save_config();
                        ui.close();
                    }
                    if ui
                        .selectable_label(
                            self.config.theme == "dark",
                            self.i18n.t("view_theme_dark"),
                        )
                        .clicked()
                    {
                        self.config.theme = "dark".into();
                        self.save_config();
                        ui.close();
                    }
                });
                ui.menu_button(self.i18n.t("menu_help"), |ui| {
                    if ui.button(self.i18n.t("about_title")).clicked() {
                        self.show_about = true;
                        ui.close();
                    }
                });
            });
        });

        // --- barre d'outils (icônes + infobulles, comme Notepad++) ---
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .button("🗎")
                    .on_hover_text(self.i18n.t("tt_new"))
                    .clicked()
                {
                    self.new_tab();
                }
                if ui
                    .button("📂")
                    .on_hover_text(self.i18n.t("tt_open"))
                    .clicked()
                {
                    self.open_dialog();
                }
                if ui
                    .button("💾")
                    .on_hover_text(self.i18n.t("tt_save"))
                    .clicked()
                {
                    self.save_active();
                }
                if ui
                    .button("🖪")
                    .on_hover_text(self.i18n.t("tt_save_all"))
                    .clicked()
                {
                    self.save_all();
                }
                ui.separator();
                if ui
                    .button("↶")
                    .on_hover_text(self.i18n.t("tt_undo"))
                    .clicked()
                {
                    send_key(ctx, egui::Key::Z, egui::Modifiers::CTRL);
                }
                if ui
                    .button("↷")
                    .on_hover_text(self.i18n.t("tt_redo"))
                    .clicked()
                {
                    send_key(ctx, egui::Key::Y, egui::Modifiers::CTRL);
                }
                ui.separator();
                if ui
                    .button("✂")
                    .on_hover_text(self.i18n.t("tt_cut"))
                    .clicked()
                {
                    self.cut_selection();
                }
                if ui
                    .button("📋")
                    .on_hover_text(self.i18n.t("tt_copy"))
                    .clicked()
                {
                    self.copy_selection();
                }
                if ui
                    .button("📄")
                    .on_hover_text(self.i18n.t("tt_paste"))
                    .clicked()
                {
                    self.paste_clipboard();
                }
                ui.separator();
                if ui
                    .button("🔍")
                    .on_hover_text(self.i18n.t("tt_find"))
                    .clicked()
                {
                    self.search_open = true;
                }
            });
        });

        // --- barre d'onglets ---
        egui::TopBottomPanel::top("tabsbar").show(ctx, |ui| {
            egui::ScrollArea::horizontal()
                .max_height(36.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let names: Vec<String> = self
                            .tabs
                            .iter()
                            .map(|t| {
                                let mut n = t.doc.display_name();
                                if t.doc.recovered {
                                    n.push_str(" ⟳");
                                }
                                if t.doc.modified {
                                    n.push_str(" ●");
                                }
                                n
                            })
                            .collect();
                        let mut to_close: Option<usize> = None;
                        for (i, name) in names.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let resp = ui
                                    .selectable_label(i == self.active, name.as_str())
                                    .on_hover_text(self.i18n.t("close_tab"));
                                if resp.clicked() {
                                    self.active = i;
                                    self.save_session();
                                }
                                // clic milieu ou bouton × : fermer
                                if resp.middle_clicked() || ui.small_button("×").clicked() {
                                    to_close = Some(i);
                                }
                            });
                        }
                        if let Some(i) = to_close {
                            self.close_tab(i);
                        }
                        if ui
                            .button("+")
                            .on_hover_text(self.i18n.t("tt_new"))
                            .clicked()
                        {
                            self.new_tab();
                        }
                    });
                });
        });

        // --- panneau de recherche / remplacement ---
        egui::SidePanel::right("search")
            .resizable(true)
            .default_width(280.0)
            .show_animated(ctx, self.search_open, |ui| {
                ui.heading(self.i18n.t("menu_search"));
                ui.label(self.i18n.t("search_find"));
                ui.text_edit_singleline(&mut self.search_query);
                ui.label(self.i18n.t("replace_with"));
                ui.text_edit_singleline(&mut self.replace_with);
                ui.horizontal(|ui| {
                    let r1 = ui.checkbox(
                        &mut self.config.case_sensitive_search,
                        self.i18n.t("opt_case_sensitive"),
                    );
                    let r2 = ui.checkbox(&mut self.config.use_regex, self.i18n.t("opt_regex"));
                    if r1.changed() || r2.changed() {
                        self.save_config();
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button(self.i18n.t("replace_all")).clicked() {
                        let query = self.search_query.clone();
                        let repl = self.replace_with.clone();
                        if let Some(tab) = self.tabs.get_mut(self.active) {
                            let n = replace_all(
                                &mut tab.doc.text,
                                &query,
                                &repl,
                                self.config.case_sensitive_search,
                                self.config.use_regex,
                            );
                            tab.doc.modified = true;
                            self.status_msg = format!("{} {}", n, self.i18n.t("occurrences"));
                        }
                        self.save_session();
                    }
                    if ui.button(self.i18n.t("search_in_all_tabs")).clicked() {
                        let query = self.search_query.clone();
                        self.all_tabs_counts = self
                            .tabs
                            .iter()
                            .map(|t| {
                                find_all(
                                    &t.doc.text,
                                    &query,
                                    self.config.case_sensitive_search,
                                    self.config.use_regex,
                                )
                                .len()
                            })
                            .collect();
                    }
                });
                if self.search_query != self.last_counted_query {
                    self.last_counted_query = self.search_query.clone();
                    let query = self.search_query.clone();
                    self.search_count = self
                        .tabs
                        .get(self.active)
                        .map(|t| {
                            find_all(
                                &t.doc.text,
                                &query,
                                self.config.case_sensitive_search,
                                self.config.use_regex,
                            )
                            .len()
                        })
                        .unwrap_or(0);
                }
                ui.label(format!(
                    "{} : {}",
                    self.i18n.t("occurrences"),
                    self.search_count
                ));
                if !self.all_tabs_counts.is_empty() {
                    ui.separator();
                    let names: Vec<String> =
                        self.tabs.iter().map(|t| t.doc.display_name()).collect();
                    for (i, c) in self.all_tabs_counts.iter().enumerate() {
                        ui.label(format!(
                            "{} : {c}",
                            names.get(i).cloned().unwrap_or_default()
                        ));
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("✕").clicked() {
                        self.search_open = false;
                    }
                });
            });

        // --- zone d'édition ---
        egui::CentralPanel::default().show(ctx, |ui| {
            let mut changed = false;
            let mut sel_bytes = None;
            if let Some(tab) = self.tabs.get_mut(self.active) {
                if tab.doc.read_only {
                    ui.label(format!("⚠ {}", self.i18n.t("readonly_large_file")));
                }
                if tab.doc.recovered {
                    ui.label(format!("⚠ {}", self.i18n.t("status_recovered")));
                }
                let read_only = tab.doc.read_only;
                // Occuper toute la hauteur disponible : estimer le nombre de lignes.
                let line_height = egui::TextStyle::Monospace.resolve(ui.style()).size + 4.0;
                let rows = ((ui.available_height() / line_height).floor() as usize).max(10);
                // Coloration syntaxique (syntect via egui_extras) selon le type du fichier.
                let syntax = tab
                    .doc
                    .path
                    .as_deref()
                    .and_then(syntax_name_for_path)
                    .unwrap_or("Plain Text");
                let use_highlight = tab.doc.text.len() <= HIGHLIGHT_MAX_BYTES;
                let font_size = egui::TextStyle::Monospace.resolve(ui.style()).size;
                let code_theme = if self.config.theme == "dark" {
                    egui_extras::syntax_highlighting::CodeTheme::dark(font_size)
                } else {
                    egui_extras::syntax_highlighting::CodeTheme::light(font_size)
                };
                let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
                    let mut job = egui_extras::syntax_highlighting::highlight(
                        ui.ctx(),
                        ui.style(),
                        &code_theme,
                        buf.as_str(),
                        syntax,
                    );
                    job.wrap.max_width = wrap;
                    ui.fonts_mut(|f| f.layout_job(job))
                };
                let mut edit = egui::TextEdit::multiline(&mut tab.doc.text)
                    .font(egui::TextStyle::Monospace)
                    .code_editor()
                    .desired_width(f32::INFINITY)
                    .desired_rows(rows)
                    .lock_focus(true)
                    .interactive(!read_only);
                if use_highlight {
                    edit = edit.layouter(&mut layouter);
                }
                let output = edit.show(ui);
                if output.response.changed() {
                    tab.doc.modified = true;
                    changed = true;
                }
                if let Some(cr) = output.state.cursor.char_range() {
                    let lo = cr.primary.index.min(cr.secondary.index);
                    let hi = cr.primary.index.max(cr.secondary.index);
                    tab.cursor = Some(line_col_of(&tab.doc.text, cr.primary.index));
                    sel_bytes = Some((
                        char_to_byte(&tab.doc.text, lo),
                        char_to_byte(&tab.doc.text, hi),
                    ));
                } else {
                    tab.cursor = None;
                    sel_bytes = None;
                }
                // Restauration du curseur issu de la session (premier rendu).
                if let Some((line, col)) = tab.pending_cursor.take() {
                    let idx = char_index_of_line_col(&tab.doc.text, line, col);
                    let mut state = output.state.clone();
                    state
                        .cursor
                        .set_char_range(Some(egui::text::CCursorRange::one(
                            egui::text::CCursor::new(idx),
                        )));
                    ui.memory_mut(|m| m.data.insert_temp(output.response.id, state));
                }
            } else {
                ui.centered_and_justified(|ui| {
                    ui.label("BlocNote");
                });
            }
            self.last_selection = sel_bytes;
            if changed {
                self.save_session();
            }
        });

        // --- barre d'état (style Notepad++) ---
        egui::TopBottomPanel::bottom("statusbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let (cursor, enc, eol, read_only, modified, size, ftype) =
                    match self.tabs.get(self.active) {
                        Some(t) => {
                            let name = t
                                .doc
                                .path
                                .as_deref()
                                .map(file_type_name_for_path)
                                .unwrap_or("Texte");
                            let name = if name == "Texte" {
                                self.i18n.t("plain_text")
                            } else {
                                name.to_string()
                            };
                            (
                                t.cursor,
                                t.doc.encoding,
                                t.doc.eol,
                                t.doc.read_only,
                                t.doc.modified,
                                t.doc.text.len(),
                                name,
                            )
                        }
                        None => (
                            None,
                            TextEncoding::Utf8,
                            Eol::Lf,
                            false,
                            false,
                            0,
                            self.i18n.t("plain_text"),
                        ),
                    };
                if let Some((l, c)) = cursor {
                    ui.label(
                        self.i18n
                            .t("line_col")
                            .replace("{line}", &(l + 1).to_string())
                            .replace("{col}", &(c + 1).to_string()),
                    );
                }
                ui.separator();
                ui.label(format!("{} : {} o", self.i18n.t("file_size"), size));
                ui.separator();
                egui::ComboBox::from_id_salt("enc_sel")
                    .selected_text(format!("{} : {}", self.i18n.t("encoding"), enc.name()))
                    .show_ui(ui, |ui| {
                        for e in TextEncoding::all() {
                            if ui.selectable_label(enc == e, e.name()).clicked() {
                                if let Some(t) = self.tabs.get_mut(self.active) {
                                    t.doc.encoding = e;
                                    t.doc.modified = true;
                                }
                            }
                        }
                    });
                egui::ComboBox::from_id_salt("eol_sel")
                    .selected_text(eol.name())
                    .show_ui(ui, |ui| {
                        for e in Eol::all() {
                            if ui.selectable_label(eol == e, e.name()).clicked() {
                                if let Some(t) = self.tabs.get_mut(self.active) {
                                    t.doc.eol = e;
                                    t.doc.modified = true;
                                }
                            }
                        }
                    });
                ui.separator();
                ui.label(&ftype);
                ui.separator();
                ui.label(self.i18n.t("ins"));
                if read_only {
                    ui.label("🔒");
                }
                if modified {
                    ui.label("●");
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(&self.status_msg);
                });
            });
        });

        // --- fenêtre « À propos » ---
        if self.show_about {
            egui::Window::new(self.i18n.t("about_title"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(format!("BlocNote v{}", env!("CARGO_PKG_VERSION")));
                    ui.label(self.i18n.t("about_msg"));
                    ui.label("Licence GPL-3.0 — 100 % local, aucun appel réseau.");
                    if ui.button(self.i18n.t("ok")).clicked() {
                        self.show_about = false;
                    }
                });
        }

        // --- fenêtre modale de confirmation ---
        if self.confirm.is_some() {
            let mut open = true;
            egui::Window::new(self.i18n.t("unsaved_changes"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.label(self.i18n.t("unsaved_changes_msg"));
                    ui.horizontal(|ui| {
                        if ui.button(self.i18n.t("save_all")).clicked() {
                            self.save_all();
                            self.resolve_confirm(ctx);
                        }
                        if ui.button(self.i18n.t("dont_save")).clicked() {
                            self.resolve_confirm(ctx);
                        }
                        if ui.button(self.i18n.t("cancel")).clicked() {
                            self.confirm = None;
                        }
                    });
                });
            if !open {
                self.confirm = None;
            }
        }
    }
}
