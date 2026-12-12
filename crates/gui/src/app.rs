//! Fenêtre principale de BlocNote (egui) : onglets, menus, recherche, barre d'état,
//! persistance de session et autosave branchées sur `blocnote-core`.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use blocnote_core::{
    find_all, replace_all, AutosaveManager, Config, ConfigManager, Document, Eol, Session,
    SessionManager, TabState, TextEncoding,
};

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

/// Action demandée par un raccourci clavier.
enum AppAction {
    New,
    Open,
    Save,
    Find,
    Quit,
}

/// Action en attente de confirmation (modifications non enregistrées).
enum Confirm {
    Quit,
    CloseTab(usize),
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
    status_msg: String,
    confirm: Option<Confirm>,
    i18n: I18n,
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
            status_msg: String::new(),
            confirm: None,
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
        let picked = rfd::FileDialog::new()
            .set_file_name("sans-titre.txt")
            .save_file();
        if let Some(path) = picked {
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
        // --- raccourcis globaux ---
        let mut action: Option<AppAction> = None;
        ctx.input_mut(|i| {
            let ctrl = egui::Modifiers::CTRL;
            if i.consume_shortcut(&egui::KeyboardShortcut::new(ctrl, egui::Key::N)) {
                action = Some(AppAction::New);
            }
            if i.consume_shortcut(&egui::KeyboardShortcut::new(ctrl, egui::Key::O)) {
                action = Some(AppAction::Open);
            }
            if i.consume_shortcut(&egui::KeyboardShortcut::new(ctrl, egui::Key::S)) {
                action = Some(AppAction::Save);
            }
            if i.consume_shortcut(&egui::KeyboardShortcut::new(ctrl, egui::Key::F)) {
                action = Some(AppAction::Find);
            }
            if i.consume_shortcut(&egui::KeyboardShortcut::new(ctrl, egui::Key::Q)) {
                action = Some(AppAction::Quit);
            }
        });
        match action {
            Some(AppAction::New) => self.new_tab(),
            Some(AppAction::Open) => self.open_dialog(),
            Some(AppAction::Save) => self.save_active(),
            Some(AppAction::Find) => self.search_open = true,
            Some(AppAction::Quit) => self.ask_quit(ctx),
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
                    if ui
                        .button(format!("{}\tCtrl+S", self.i18n.t("file_save")))
                        .clicked()
                    {
                        self.save_active();
                        ui.close();
                    }
                    if ui.button(self.i18n.t("file_save_as")).clicked() {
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
                ui.menu_button(self.i18n.t("menu_search"), |ui| {
                    if ui
                        .button(format!("{}\tCtrl+F", self.i18n.t("search_find")))
                        .clicked()
                    {
                        self.search_open = true;
                        ui.close();
                    }
                });
                ui.menu_button(self.i18n.t("menu_help"), |ui| {
                    if ui.button(self.i18n.t("about")).clicked() {
                        self.status_msg = format!(
                            "{} — v{}",
                            self.i18n.t("about_msg"),
                            env!("CARGO_PKG_VERSION")
                        );
                        ui.close();
                    }
                });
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
                                if ui
                                    .selectable_label(i == self.active, name.as_str())
                                    .clicked()
                                {
                                    self.active = i;
                                    self.save_session();
                                }
                                if ui.small_button("×").clicked() {
                                    to_close = Some(i);
                                }
                            });
                        }
                        if let Some(i) = to_close {
                            self.close_tab(i);
                        }
                        if ui.button("+").clicked() {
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
                let output = egui::TextEdit::multiline(&mut tab.doc.text)
                    .font(egui::TextStyle::Monospace)
                    .code_editor()
                    .desired_width(f32::INFINITY)
                    .desired_rows(rows)
                    .lock_focus(true)
                    .interactive(!read_only)
                    .show(ui);
                if output.response.changed() {
                    tab.doc.modified = true;
                    changed = true;
                }
                let cursor_lc = output
                    .state
                    .cursor
                    .char_range()
                    .map(|cr| line_col_of(&tab.doc.text, cr.primary.index));
                if let Some(lc) = cursor_lc {
                    tab.cursor = Some(lc);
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
            if changed {
                self.save_session();
            }
        });

        // --- barre d'état ---
        egui::TopBottomPanel::bottom("statusbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let (cursor, enc, eol, read_only, modified) = match self.tabs.get(self.active) {
                    Some(t) => (
                        t.cursor,
                        t.doc.encoding,
                        t.doc.eol,
                        t.doc.read_only,
                        t.doc.modified,
                    ),
                    None => (None, TextEncoding::Utf8, Eol::Lf, false, false),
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
