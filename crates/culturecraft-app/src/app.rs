//! CultureCraft L3 native desktop studio (`eframe` / `egui` 0.37).

use crate::help_docs::{HELP_TABS_DE, HELP_TABS_EN};
use crate::skin;
use crate::subapps;
use culturecraft_core::{
    default_db_path, format_day,
    llm::{self, LlmConfig},
    today_day, Command, CultureEngine, ReviewCard, APP_VERSION,
};
use eframe::egui::{self, RichText};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self as std_mpsc, Receiver};

const HELP_MD: &str = include_str!("../../../HELP.md");
const ATTRIBUTION_MD: &str = include_str!("../../../ATTRIBUTION.md");

/// Chat and LLM settings persisted next to the database.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ChatSettings {
    url: String,
    model: String,
    personality: String,
    custom_prompt: String,
    history: Vec<(String, String)>,
}

fn settings_path(db_path: &Path) -> PathBuf {
    db_path.parent().map_or_else(
        || PathBuf::from("culturecraft-settings.json"),
        |p| p.join("settings.json"),
    )
}

fn load_settings(db_path: &Path) -> ChatSettings {
    let cfg = LlmConfig::from_env();
    let fallback = ChatSettings {
        url: cfg.url,
        model: cfg.model,
        personality: "curator".to_string(),
        custom_prompt: String::new(),
        history: vec![(
            "CultureCraft".to_string(),
            "Log visits, track checklists, and quiz yourself on your own collection.".to_string(),
        )],
    };
    std::fs::read_to_string(settings_path(db_path))
        .ok()
        .and_then(|raw| serde_json::from_str::<ChatSettings>(&raw).ok())
        .map(|mut s| {
            s.history.truncate(100);
            s
        })
        .unwrap_or(fallback)
}
/// Chat personalities. The default pins the `culture-ledger` skill as the
/// system prompt base; the role text is layered on top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Personality {
    Curator,
    QuizMaster,
    Critic,
    Custom,
}

impl Personality {
    pub fn label(self) -> &'static str {
        match self {
            Self::Curator => "Ledger Curator",
            Self::QuizMaster => "Quiz Master",
            Self::Critic => "Visit Critic",
            Self::Custom => "Custom",
        }
    }

    pub fn role(self, custom: &str) -> String {
        match self {
            Self::Curator => "You are CultureCraft's ledger curator. Answer concisely using the ledger context. Quote venue and artwork ids exactly. Never invent visits, ratings, or grades.".to_string(),
            Self::QuizMaster => "You are CultureCraft's quiz master. Ask one review question at a time from the ledger context and wait for the answer. Never grade on the human's behalf.".to_string(),
            Self::Critic => "You are CultureCraft's visit critic. Give short, honest critique notes on the visits in the ledger context: what to revisit, what to skip, what to rate.".to_string(),
            Self::Custom => {
                if custom.trim().is_empty() {
                    "You are CultureCraft's assistant. Answer concisely.".to_string()
                } else {
                    custom.to_string()
                }
            }
        }
    }

    pub fn from_id(id: &str) -> Self {
        match id {
            "quiz" => Self::QuizMaster,
            "critic" => Self::Critic,
            "custom" => Self::Custom,
            _ => Self::Curator,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Curator => "curator",
            Self::QuizMaster => "quiz",
            Self::Critic => "critic",
            Self::Custom => "custom",
        }
    }
}

/// Outcome of one background LLM call (chat answer or backend probe).
pub enum ChatOutcome {
    Answer { model: String, text: String },
    Status(String),
    Error(String),
}

/// Clickable example prompts, grouped by topic. Click fills the input;
/// nothing is sent until the human presses Send.
pub const EXAMPLE_PROMPTS: &[(&str, &[&str])] = &[
    (
        "Visits",
        &[
            "What did I visit at the KHM?",
            "Show my recent visits and what to revisit",
        ],
    ),
    (
        "Collection",
        &[
            "Find works by Klimt in my catalog",
            "Which exhibitions still have unseen works?",
        ],
    ),
    (
        "Quiz",
        &[
            "Quiz me on 5 cards, one at a time",
            "What review cards are due today?",
        ],
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppLocale {
    En,
    De,
}

impl AppLocale {
    pub fn label(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::De => "Deutsch",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Timeline,
    Collection,
    Checklists,
    Quiz,
    Notes,
    Chat,
    Help,
}

pub struct CultureCraftApp {
    pub engine: CultureEngine,
    pub db_path: PathBuf,
    pub page: Page,
    pub subpage: usize,
    pub locale: AppLocale,
    pub dark_mode: bool,
    pub status_line: String,
    // Timeline
    pub visit_venue: String,
    pub visit_title: String,
    pub visit_rating: i32,
    pub visit_notes: String,
    pub visit_tags: String,
    pub visit_day: String,
    pub filter_venue: String,
    pub filter_tag: String,
    // Collection
    pub search_query: String,
    pub rate_artwork: String,
    pub rate_value: i32,
    pub pin_artwork: String,
    pub pin_map: String,
    pub pin_x: String,
    pub pin_y: String,
    // Checklists
    pub checklist_exhibition: String,
    // Quiz
    pub quiz_count: usize,
    pub quiz_cards: Vec<ReviewCard>,
    pub quiz_reveal: bool,
    // Notes / import
    pub note_visit: String,
    pub note_text: String,
    pub import_path: String,
    pub import_result: String,
    // Assistant (skill-first chat over the local LLM backend)
    pub chat_input: String,
    pub chat_history: Vec<(String, String)>,
    pub llm_url: String,
    pub llm_model: String,
    pub llm_line: String,
    pub personality: Personality,
    pub custom_prompt: String,
    pub thinking: bool,
    pub chat_rx: Option<Receiver<ChatOutcome>>,
    pub help_tab: usize,
    pub show_about: bool,
    pub show_palette: bool,
    pub palette_query: String,
    pub show_shortcuts: bool,
    pub show_licenses: bool,
    pub zoom_factor: f32,
}

impl Default for CultureCraftApp {
    fn default() -> Self {
        Self::with_db_path(default_db_path())
    }
}

fn tr<'a>(locale: AppLocale, en: &'a str, de: &'a str) -> &'a str {
    match locale {
        AppLocale::En => en,
        AppLocale::De => de,
    }
}

impl CultureCraftApp {
    pub fn with_db_path(db_path: PathBuf) -> Self {
        let engine = CultureEngine::open_or_seed(&db_path)
            .unwrap_or_else(|_| CultureEngine::seeded(today_day()));
        let chat_settings = load_settings(&db_path);
        let first_exhibition = engine
            .exhibitions
            .first()
            .map_or_else(|| "ex_winter_gallery".to_string(), |e| e.id.clone());
        let first_visit = engine
            .visits
            .first()
            .map_or_else(String::new, |v| v.id.clone());
        let first_art = engine
            .artworks
            .first()
            .map_or_else(String::new, |a| a.id.clone());
        Self {
            engine,
            db_path,
            page: Page::Timeline,
            subpage: 0,
            locale: AppLocale::En,
            dark_mode: true,
            status_line: format!("CultureCraft v{APP_VERSION} ready"),
            visit_venue: "khm".into(),
            visit_title: String::new(),
            visit_rating: 5,
            visit_notes: String::new(),
            visit_tags: String::new(),
            visit_day: String::new(),
            filter_venue: String::new(),
            filter_tag: String::new(),
            search_query: "klimt".into(),
            rate_artwork: first_art.clone(),
            rate_value: 5,
            pin_artwork: first_art,
            pin_map: String::new(),
            pin_x: "200".into(),
            pin_y: "120".into(),
            checklist_exhibition: first_exhibition,
            quiz_count: 5,
            quiz_cards: Vec::new(),
            quiz_reveal: false,
            note_visit: first_visit,
            note_text: String::new(),
            import_path: String::new(),
            import_result: String::new(),
            chat_input: String::new(),
            chat_history: chat_settings.history.clone(),
            llm_url: chat_settings.url.clone(),
            llm_model: chat_settings.model.clone(),
            llm_line: "Backend not checked yet. Press Check.".to_string(),
            personality: Personality::from_id(&chat_settings.personality),
            custom_prompt: chat_settings.custom_prompt.clone(),
            thinking: false,
            chat_rx: None,
            help_tab: 0,
            show_about: false,
            show_palette: false,
            palette_query: String::new(),
            show_shortcuts: false,
            show_licenses: false,
            zoom_factor: 1.0,
        }
    }

    pub fn goto(&mut self, page: Page, sub: usize) {
        self.page = page;
        self.subpage = sub;
    }

    pub fn run(&mut self, cmd: Command) {
        match cmd.dispatch(&mut self.engine) {
            Ok(val) => {
                let _ = self.engine.save_db(&self.db_path);
                let summary = val.to_string();
                let short: String = summary.chars().take(120).collect();
                self.status_line = format!("ok: {short}");
            }
            Err(e) => {
                self.status_line = format!("error: {e}");
            }
        }
    }

    fn save_settings(&self) {
        let settings = ChatSettings {
            url: self.llm_url.clone(),
            model: self.llm_model.clone(),
            personality: self.personality.id().to_string(),
            custom_prompt: self.custom_prompt.clone(),
            history: self.chat_history.clone(),
        };
        if let Ok(raw) = serde_json::to_string_pretty(&settings) {
            let _ = std::fs::write(settings_path(&self.db_path), raw);
        }
    }

    fn push_chat(&mut self, who: &str, text: &str) {
        self.chat_history.push((who.to_string(), text.to_string()));
        if self.chat_history.len() > 100 {
            let drop = self.chat_history.len() - 100;
            self.chat_history.drain(..drop);
        }
        self.save_settings();
    }

    fn system_prompt(&self) -> String {
        format!(
            "{}\n\n---\n\n## Role\n{}",
            llm::SKILL_MD,
            self.personality.role(&self.custom_prompt)
        )
    }

    /// Send the input to the local model on a worker thread. The UI stays
    /// responsive; `poll_chat` collects the answer on the next frames.
    fn send_chat(&mut self) {
        let user = self.chat_input.trim().to_string();
        if user.is_empty() || self.thinking {
            return;
        }
        self.chat_input.clear();
        self.push_chat("You", &user);
        let url = self.llm_url.trim().to_string();
        let wanted = self.llm_model.trim().to_string();
        let system = self.system_prompt();
        let history = self.chat_history.clone();
        let db_path = self.db_path.clone();
        let (tx, rx) = std_mpsc::channel();
        self.chat_rx = Some(rx);
        self.thinking = true;
        std::thread::spawn(move || {
            let outcome = match llm::OllamaHttp::new(&url) {
                Ok(t) => match llm::detect_model(&t, &wanted) {
                    Ok(model) => {
                        // Worker-thread engine loaded from the saved database:
                        // read-only tools answer from real data, mutations stay
                        // in the CLI/MCP where the human confirmed them.
                        let mut eng = CultureEngine::open_or_seed(&db_path)
                            .unwrap_or_else(|_| CultureEngine::seeded(today_day()));
                        let mut exec = |name: &str,
                                        args: &serde_json::Value|
                         -> Result<String, String> {
                            match Command::from_tool_call(name, args) {
                                Ok(cmd) => match cmd {
                                    Command::Status
                                    | Command::Stats
                                    | Command::ListVisits { .. }
                                    | Command::ChecklistStatus { .. }
                                    | Command::QuizDue { .. }
                                    | Command::SearchWorks { .. }
                                    | Command::ListVenues
                                    | Command::ListExhibitions
                                    | Command::ExportLedger
                                    | Command::LlmStatus => {
                                        match cmd.dispatch(&mut eng) {
                                            Ok(val) => Ok(serde_json::to_string_pretty(
                                                &val,
                                            )
                                            .unwrap_or_else(|_| "{}".to_string())),
                                            Err(e) => Err(e.to_string()),
                                        }
                                    }
                                    _ => Err("that change needs the CLI or MCP tools; the studio chat is read-only".to_string()),
                                },
                                Err(e) => Err(e),
                            }
                        };
                        match llm::chat_with_tools(
                            &t, &model, &system, &history, &user, &mut exec, 8,
                        ) {
                            Ok((text, _)) => ChatOutcome::Answer { model, text },
                            Err(e) => ChatOutcome::Error(format!("chat failed: {e}")),
                        }
                    }
                    Err(e) => ChatOutcome::Error(format!("no model: {e}")),
                },
                Err(e) => ChatOutcome::Error(format!("backend offline: {e}")),
            };
            let _ = tx.send(outcome);
        });
    }

    /// Probe the backend on a worker thread; never blocks the UI.
    fn check_backend(&mut self) {
        if self.thinking {
            return;
        }
        let url = self.llm_url.trim().to_string();
        let wanted = self.llm_model.trim().to_string();
        let (tx, rx) = std_mpsc::channel();
        self.chat_rx = Some(rx);
        self.thinking = true;
        self.llm_line = "Checking...".to_string();
        std::thread::spawn(move || {
            let line = match llm::OllamaHttp::new(&url) {
                Ok(t) => {
                    let st = llm::status(&t, &wanted);
                    if st.reachable {
                        format!(
                            "Ollama {} | model {} ({}) | {}",
                            st.version.unwrap_or_else(|| "?".to_string()),
                            st.model,
                            if st.resident { "resident" } else { "cold" },
                            st.detail
                        )
                    } else {
                        format!("Not detected: {}", st.detail)
                    }
                }
                Err(e) => format!("Not detected: {e}"),
            };
            let _ = tx.send(ChatOutcome::Status(line));
        });
    }

    /// Collect a finished background call. Call every frame from the chat page.
    fn poll_chat(&mut self) {
        let done = self
            .chat_rx
            .as_ref()
            .map(|rx| rx.try_recv().ok())
            .unwrap_or(None);
        if let Some(outcome) = done {
            self.chat_rx = None;
            self.thinking = false;
            match outcome {
                ChatOutcome::Answer { model, text } => {
                    self.push_chat("CultureCraft", &format!("[{model}] {text}"));
                    self.status_line = format!("chat answered with {model}");
                }
                ChatOutcome::Status(line) => {
                    self.llm_line = line;
                    self.save_settings();
                }
                ChatOutcome::Error(text) => {
                    self.push_chat("CultureCraft", &text);
                }
            }
        }
    }

    fn export_chat(&mut self) {
        let dir = self
            .db_path
            .parent()
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let path = dir.join(format!("culturecraft-chat-{stamp}.txt"));
        let mut out = String::new();
        for (who, msg) in &self.chat_history {
            out.push_str(&format!("[{stamp}] {who}: {msg}\n"));
        }
        match std::fs::write(&path, out) {
            Ok(()) => self.status_line = format!("chat exported to {}", path.display()),
            Err(e) => self.status_line = format!("error: export failed: {e}"),
        }
    }

    pub fn apply_theme(&self, ctx: &egui::Context) {
        let theme = if self.dark_mode {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        ctx.set_theme(theme);
        let skin = skin::current(self.dark_mode);
        let mut style = (*ctx.style_of(theme)).clone();
        style.visuals.override_text_color = Some(skin.ink);
        style.visuals.panel_fill = skin.panel;
        style.visuals.window_fill = skin.bg;
        style.visuals.extreme_bg_color = skin.bg;
        style.visuals.hyperlink_color = skin.accent;
        style.visuals.selection.bg_fill = skin.accent;
        style.visuals.selection.stroke.color = skin.accent_ink;
        style.visuals.widgets.noninteractive.bg_fill = skin.card;
        ctx.set_style_of(theme, style);
        ctx.set_zoom_factor(self.zoom_factor);
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            self.goto(Page::Help, 0);
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::K)) {
            self.show_palette = !self.show_palette;
        }
        let zoom_delta = ctx.input(|i| {
            if i.modifiers.ctrl {
                i.smooth_scroll_delta.y
            } else {
                0.0
            }
        });
        if zoom_delta.abs() > 0.1 {
            let step = if zoom_delta > 0.0 { 0.1 } else { -0.1 };
            self.zoom_factor = (self.zoom_factor + step).clamp(0.75, 1.75);
            ctx.set_zoom_factor(self.zoom_factor);
        }
    }

    pub fn render_menu_bar(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui.button("Save Ledger to SQLite").clicked() {
                    let _ = self.engine.save_db(&self.db_path);
                    self.status_line = format!("saved to {}", self.db_path.display());
                    ui.close();
                }
                if ui.button("Import Visit Log...").clicked() {
                    self.goto(Page::Notes, 1);
                    ui.close();
                }
            });
            ui.menu_button("Edit", |ui| {
                if ui.button("Log a Visit...").clicked() {
                    self.goto(Page::Timeline, 1);
                    ui.close();
                }
                if ui.button("Clear Filters").clicked() {
                    self.filter_venue.clear();
                    self.filter_tag.clear();
                    self.search_query.clear();
                    self.status_line = "filters cleared".to_string();
                    ui.close();
                }
            });
            ui.menu_button("View", |ui| {
                if ui.button("Dark").clicked() {
                    self.dark_mode = true;
                    ui.close();
                }
                if ui.button("Light").clicked() {
                    self.dark_mode = false;
                    ui.close();
                }
                ui.separator();
                if ui.button("English").clicked() {
                    self.locale = AppLocale::En;
                    ui.close();
                }
                if ui.button("Deutsch").clicked() {
                    self.locale = AppLocale::De;
                    ui.close();
                }
                ui.separator();
                if ui.button("Zoom In (Ctrl+Wheel)").clicked() {
                    self.zoom_factor = (self.zoom_factor + 0.1).clamp(0.75, 1.75);
                    ui.close();
                }
                if ui.button("Zoom Out (Ctrl+Wheel)").clicked() {
                    self.zoom_factor = (self.zoom_factor - 0.1).clamp(0.75, 1.75);
                    ui.close();
                }
                if ui
                    .button(format!("Reset Zoom ({:.0}%)", self.zoom_factor * 100.0))
                    .clicked()
                {
                    self.zoom_factor = 1.0;
                    ui.close();
                }
            });
            ui.menu_button("Insert", |ui| {
                if ui.button("Preset: KHM Sunday Visit").clicked() {
                    self.run(Command::LogVisit {
                        venue_id: "khm".to_string(),
                        day: None,
                        title: "Sunday at the KHM".to_string(),
                        rating: 5,
                        notes: "Seeded from the Insert menu.".to_string(),
                        tags: vec!["paintings".to_string()],
                    });
                    self.goto(Page::Timeline, 0);
                    ui.close();
                }
                if ui.button("Preset: Deal 5 Due Cards").clicked() {
                    let count = 5;
                    self.run(Command::QuizDue { count, today: None });
                    self.quiz_count = count;
                    self.quiz_cards = self.engine.quiz_due(count, self.engine.today_day);
                    self.quiz_reveal = false;
                    self.goto(Page::Quiz, 0);
                    ui.close();
                }
            });
            ui.menu_button("Modify", |ui| {
                if ui.button("Reset Search & Filters").clicked() {
                    self.filter_venue.clear();
                    self.filter_tag.clear();
                    self.search_query = "klimt".to_string();
                    self.status_line = "search reset".to_string();
                    ui.close();
                }
                if ui.button("Reveal Quiz Answers").clicked() {
                    self.quiz_reveal = true;
                    self.goto(Page::Quiz, 0);
                    ui.close();
                }
            });
            ui.menu_button("Commands", |ui| {
                for (label, page, sub) in [
                    ("Run Status Summary", Page::Timeline, 0),
                    ("Search Collection", Page::Collection, 0),
                    ("Tick Exhibition Checklist", Page::Checklists, 0),
                    ("Deal Due Quiz Cards", Page::Quiz, 0),
                    ("Append Critique Note", Page::Notes, 0),
                ] {
                    if ui.button(label).clicked() {
                        let _ = Command::Status.dispatch(&mut self.engine);
                        self.goto(page, sub);
                        ui.close();
                    }
                }
            });
            ui.menu_button("Window", |ui| {
                for (label, page, sub) in [
                    ("Visit Timeline", Page::Timeline, 0),
                    ("Collection Browser", Page::Collection, 0),
                    ("Exhibition Checklists", Page::Checklists, 0),
                    ("Daily Quiz", Page::Quiz, 0),
                    ("Notes & Import", Page::Notes, 0),
                    ("Chat", Page::Chat, 0),
                    ("Help (F1)", Page::Help, 0),
                ] {
                    if ui.button(label).clicked() {
                        self.goto(page, sub);
                        ui.close();
                    }
                }
            });
            ui.menu_button("Help", |ui| {
                if ui.button("Command Palette (Ctrl+K)").clicked() {
                    self.show_palette = true;
                    ui.close();
                }
                if ui.button("Keyboard Shortcuts").clicked() {
                    self.show_shortcuts = true;
                    ui.close();
                }
                if ui.button("Documentation (F1)").clicked() {
                    self.goto(Page::Help, 0);
                    ui.close();
                }
                if ui.button("Licenses").clicked() {
                    self.show_licenses = true;
                    ui.close();
                }
                if ui.button("About CultureCraft").clicked() {
                    self.show_about = true;
                    ui.close();
                }
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let theme_lbl = if self.dark_mode { "Light" } else { "Dark" };
                if ui.button(theme_lbl).clicked() {
                    self.dark_mode = !self.dark_mode;
                }
                let loc_lbl = self.locale.label();
                if ui.button(loc_lbl).clicked() {
                    self.locale = match self.locale {
                        AppLocale::En => AppLocale::De,
                        AppLocale::De => AppLocale::En,
                    };
                }
                ui.label(format!(
                    "Visits: {} | Works: {} | Due: {}",
                    self.engine.visits.len(),
                    self.engine.artworks.len(),
                    self.engine.quiz_due(100, self.engine.today_day).len()
                ));
            });
        });
        let _ = ctx;
    }

    fn render_modals(&mut self, ctx: &egui::Context) {
        if self.show_palette {
            let mut open = self.show_palette;
            let mut nav_target: Option<(Page, usize)> = None;
            egui::Window::new("Command Palette")
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.palette_query)
                            .hint_text("Filter commands..."),
                    );
                    for (label, page, sub) in [
                        ("Timeline: Recent Visits", Page::Timeline, 0),
                        ("Timeline: Log a Visit", Page::Timeline, 1),
                        ("Collection: Search & Rate", Page::Collection, 0),
                        ("Collection: Floor-Map Pins", Page::Collection, 1),
                        ("Checklists: Progress", Page::Checklists, 0),
                        ("Quiz: Due Cards", Page::Quiz, 0),
                        ("Notes: Critique & Import", Page::Notes, 0),
                        ("Notes: Import File Shape", Page::Notes, 1),
                        ("Assistant Chat", Page::Chat, 0),
                        ("Help Documentation (F1)", Page::Help, 0),
                    ] {
                        if (self.palette_query.is_empty()
                            || label
                                .to_ascii_lowercase()
                                .contains(&self.palette_query.to_ascii_lowercase()))
                            && ui.button(label).clicked()
                        {
                            nav_target = Some((page, sub));
                        }
                    }
                });
            self.show_palette = open;
            if let Some((page, sub)) = nav_target {
                self.goto(page, sub);
                self.show_palette = false;
            }
        }
        if self.show_shortcuts {
            egui::Window::new("Keyboard Shortcuts")
                .open(&mut self.show_shortcuts)
                .show(ctx, |ui| {
                    ui.label("F1: Open Help");
                    ui.label("Ctrl+K: Toggle Command Palette");
                    ui.label("Ctrl+MouseWheel: Zoom UI (75% .. 175%)");
                    ui.label("View menu: Zoom In / Out / Reset shows the current zoom");
                });
        }
        if self.show_licenses {
            egui::Window::new("Licenses & Attribution")
                .open(&mut self.show_licenses)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.label(ATTRIBUTION_MD);
                    });
                });
        }
    }

    pub fn render_sidebar(&mut self, ui: &mut egui::Ui) {
        let skin = skin::current(self.dark_mode);
        ui.heading(RichText::new("CultureCraft").color(skin.accent));
        ui.label(RichText::new(format!("v{APP_VERSION}")).color(skin.muted));
        ui.separator();
        for bench in subapps::registry() {
            egui::CollapsingHeader::new(bench.title(self.locale))
                .id_salt(bench.id())
                .show(ui, |ui| {
                    for sub in bench.subpages() {
                        let selected = self.page == sub.page && self.subpage == sub.sub;
                        if ui
                            .selectable_label(selected, sub.label(self.locale))
                            .clicked()
                        {
                            self.goto(sub.page, sub.sub);
                        }
                    }
                });
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button(AppLocale::En.label()).clicked() {
                self.locale = AppLocale::En;
            }
            if ui.button(AppLocale::De.label()).clicked() {
                self.locale = AppLocale::De;
            }
        });
        if ui
            .button(tr(self.locale, "Toggle light/dark", "Hell/dunkel wechseln"))
            .clicked()
        {
            self.dark_mode = !self.dark_mode;
        }
        if ui.button(tr(self.locale, "About", "Ueber")).clicked() {
            self.show_about = true;
        }
    }

    pub fn render_page(&mut self, ui: &mut egui::Ui) {
        match self.page {
            Page::Timeline => self.show_timeline(ui),
            Page::Collection => self.show_collection(ui),
            Page::Checklists => self.show_checklists(ui),
            Page::Quiz => self.show_quiz(ui),
            Page::Notes => self.show_notes(ui),
            Page::Chat => self.show_chat(ui),
            Page::Help => self.show_help(ui),
        }
    }
}

impl eframe::App for CultureCraftApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.apply_theme(&ctx);
        self.handle_shortcuts(&ctx);

        egui::Panel::top("culturecraft_top_menu").show(ui, |ui| {
            self.render_menu_bar(&ctx, ui);
        });
        egui::Panel::bottom("culturecraft_status_bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status_line);
            });
        });
        egui::Panel::left("culturecraft_sidebar")
            .default_size(225.0)
            .show(ui, |ui| {
                self.render_sidebar(ui);
            });
        egui::CentralPanel::default().show(ui, |ui| {
            self.render_page(ui);
        });

        self.render_modals(&ctx);
        if self.show_about {
            egui::Window::new("About CultureCraft").show(&ctx, |ui| {
                ui.label(format!("CultureCraft v{APP_VERSION}"));
                ui.label("Personal museum, opera, exhibition, and reading ledger for Vienna.");
                ui.label("License: MIT OR Apache-2.0");
                if ui.button("Close").clicked() {
                    self.show_about = false;
                }
            });
        }
    }
}

impl CultureCraftApp {
    fn show_timeline(&mut self, ui: &mut egui::Ui) {
        let locale = self.locale;
        let skin = skin::current(self.dark_mode);
        ui.heading(
            RichText::new(tr(locale, "Visit Timeline", "Besuchs-Chronik"))
                .size(20.0)
                .color(skin.accent),
        );
        if self.engine.has_sample_visits() {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr(
                        locale,
                        "Sample data: these 3 visits are demo content.",
                        "Beispieldaten: diese 3 Besuche sind Demo-Inhalte.",
                    ))
                    .color(skin.warn),
                );
                if ui
                    .button(tr(locale, "Clear sample data", "Beispieldaten loeschen"))
                    .clicked()
                {
                    self.run(Command::ClearSamples);
                }
            });
            ui.separator();
        }
        ui.horizontal(|ui| {
            ui.label(tr(locale, "Venue filter:", "Hausfilter:"));
            ui.add(egui::TextEdit::singleline(&mut self.filter_venue).hint_text("Venue filter"));
            ui.label(tr(locale, "Tag filter:", "Tagfilter:"));
            ui.add(egui::TextEdit::singleline(&mut self.filter_tag).hint_text("Tag filter"));
        });
        ui.separator();
        let venue = if self.filter_venue.trim().is_empty() {
            None
        } else {
            Some(self.filter_venue.trim().to_string())
        };
        let tag = if self.filter_tag.trim().is_empty() {
            None
        } else {
            Some(self.filter_tag.trim().to_string())
        };
        let visits = self.engine.list_visits(venue.as_deref(), tag.as_deref());
        egui::ScrollArea::vertical().show(ui, |ui| {
            for v in &visits {
                ui.group(|ui| {
                    ui.label(RichText::new(&v.title).strong().size(15.0));
                    ui.label(RichText::new(skin::rating_label(v.rating)).color(skin.accent));
                    ui.label(
                        RichText::new(format!(
                            "{} | {} | tags: {}",
                            v.venue_id,
                            format_day(v.day),
                            v.tags.join(", ")
                        ))
                        .color(skin.muted),
                    );
                    if !v.notes.is_empty() {
                        ui.label(&v.notes);
                    }
                    ui.label(
                        RichText::new(format!("id: {}", v.id))
                            .small()
                            .color(skin.muted),
                    );
                });
            }
            if visits.is_empty() {
                ui.label(tr(
                    locale,
                    "No visits match the filters.",
                    "Keine Besuche fuer diese Filter.",
                ));
            }
        });
        if self.subpage == 1 {
            ui.separator();
            ui.heading(tr(locale, "Log a Visit", "Besuch eintragen"));
            ui.horizontal(|ui| {
                ui.label(tr(locale, "Venue id:", "Haus-Id:"));
                ui.add(egui::TextEdit::singleline(&mut self.visit_venue).hint_text("Venue id"));
                ui.label(tr(
                    locale,
                    "Day (YYYY-MM-DD, empty = today):",
                    "Tag (JJJJ-MM-TT, leer = heute):",
                ));
                ui.add(
                    egui::TextEdit::singleline(&mut self.visit_day)
                        .hint_text("Day YYYY-MM-DD, empty is today"),
                );
            });
            ui.horizontal(|ui| {
                ui.label(tr(locale, "Title:", "Titel:"));
                ui.add(egui::TextEdit::singleline(&mut self.visit_title).hint_text("Visit title"));
            });
            ui.horizontal(|ui| {
                ui.label(tr(locale, "Rating 0-5:", "Wertung 0-5:"));
                ui.add(egui::Slider::new(&mut self.visit_rating, 0..=5).text("Rating 0-5"));
                ui.label(tr(
                    locale,
                    "Tags (comma separated):",
                    "Tags (Komma-getrennt):",
                ));
                ui.add(
                    egui::TextEdit::singleline(&mut self.visit_tags)
                        .hint_text("Tags, comma separated"),
                );
            });
            ui.label(tr(locale, "Notes:", "Notizen:"));
            ui.add(egui::TextEdit::multiline(&mut self.visit_notes).hint_text("Visit notes"));
            if ui
                .button(tr(locale, "Save visit", "Besuch speichern"))
                .clicked()
            {
                let day_text = self.visit_day.trim().to_string();
                let day = if day_text.is_empty() {
                    None
                } else {
                    match culturecraft_core::parse_day(&day_text) {
                        Ok(d) => Some(d),
                        Err(e) => {
                            self.status_line = format!("error: {e}");
                            None
                        }
                    }
                };
                let date_ok = day_text.is_empty() || day.is_some();
                if date_ok {
                    let tags: Vec<String> = self
                        .visit_tags
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    let cmd = Command::LogVisit {
                        venue_id: self.visit_venue.trim().to_string(),
                        day,
                        title: self.visit_title.trim().to_string(),
                        rating: self.visit_rating,
                        notes: self.visit_notes.trim().to_string(),
                        tags,
                    };
                    self.run(cmd);
                    self.visit_title.clear();
                    self.visit_notes.clear();
                }
            }
        }
    }

    fn show_collection(&mut self, ui: &mut egui::Ui) {
        let locale = self.locale;
        let skin = skin::current(self.dark_mode);
        ui.heading(
            RichText::new(tr(locale, "Collection Browser", "Sammlungs-Browser"))
                .size(20.0)
                .color(skin.accent),
        );
        ui.horizontal(|ui| {
            ui.label(tr(
                locale,
                "Search title or creator:",
                "Titel oder Urheber suchen:",
            ));
            ui.add(
                egui::TextEdit::singleline(&mut self.search_query)
                    .hint_text("Search title or creator"),
            );
        });
        let hits = self.engine.search_works(&self.search_query.clone());
        egui::ScrollArea::vertical()
            .max_height(300.0)
            .show(ui, |ui| {
                for a in &hits {
                    ui.group(|ui| {
                        ui.label(RichText::new(&a.title).strong().size(15.0));
                        ui.label(
                            RichText::new(format!(
                                "{} by {} [{}]",
                                skin::rating_label(a.rating),
                                a.creator,
                                a.kind.as_str()
                            ))
                            .color(skin.accent),
                        );
                        ui.label(
                            RichText::new(format!(
                                "@ {} pin ({:.0}, {:.0}) id:{}",
                                a.map_id, a.pin_x, a.pin_y, a.id
                            ))
                            .small()
                            .color(skin.muted),
                        );
                    });
                }
                if hits.is_empty() {
                    ui.label(tr(locale, "No works found.", "Keine Werke gefunden."));
                }
            });
        ui.separator();
        ui.heading(tr(locale, "Rate a Work", "Werk bewerten"));
        ui.horizontal(|ui| {
            ui.label(tr(locale, "Artwork id:", "Werk-Id:"));
            ui.add(egui::TextEdit::singleline(&mut self.rate_artwork).hint_text("Artwork id"));
            ui.add(egui::Slider::new(&mut self.rate_value, 0..=5).text("Rating 0-5"));
            if ui.button(tr(locale, "Rate", "Bewerten")).clicked() {
                let cmd = Command::RateWork {
                    artwork_id: self.rate_artwork.trim().to_string(),
                    rating: self.rate_value,
                };
                self.run(cmd);
            }
        });
        if self.subpage == 1 {
            ui.separator();
            ui.heading(tr(locale, "Floor-Map Pins", "Saalplan-Pins"));
            ui.label(tr(
                locale,
                "Pin moves are commands, so a future canvas drag view will call the same MovePin path.",
                "Pin-Verschiebungen sind Kommandos, damit eine spaetere Canvas-Ansicht denselben Pfad nutzt.",
            ));
            ui.horizontal(|ui| {
                ui.label(tr(locale, "Artwork id:", "Werk-Id:"));
                ui.add(egui::TextEdit::singleline(&mut self.pin_artwork).hint_text("Artwork id"));
                ui.label(tr(locale, "Map id (optional):", "Plan-Id (optional):"));
                ui.add(egui::TextEdit::singleline(&mut self.pin_map).hint_text("Map id, optional"));
            });
            ui.horizontal(|ui| {
                ui.label("x:");
                ui.add(egui::TextEdit::singleline(&mut self.pin_x).hint_text("Pin x coordinate"));
                ui.label("y:");
                ui.add(egui::TextEdit::singleline(&mut self.pin_y).hint_text("Pin y coordinate"));
                if ui
                    .button(tr(locale, "Move pin", "Pin verschieben"))
                    .clicked()
                {
                    let parsed_x = self.pin_x.trim().parse::<f32>();
                    let parsed_y = self.pin_y.trim().parse::<f32>();
                    match (parsed_x, parsed_y) {
                        (Ok(x), Ok(y)) => {
                            let map = if self.pin_map.trim().is_empty() {
                                None
                            } else {
                                Some(self.pin_map.trim().to_string())
                            };
                            let cmd = Command::MovePin {
                                artwork_id: self.pin_artwork.trim().to_string(),
                                map_id: map,
                                x,
                                y,
                            };
                            self.run(cmd);
                        }
                        _ => {
                            self.status_line = "error: x and y must be numbers".to_string();
                        }
                    }
                }
            });
        }
    }

    fn show_checklists(&mut self, ui: &mut egui::Ui) {
        let locale = self.locale;
        let skin = skin::current(self.dark_mode);
        ui.heading(
            RichText::new(tr(
                locale,
                "Exhibition Checklists",
                "Ausstellungs-Checklisten",
            ))
            .size(20.0)
            .color(skin.accent),
        );
        let exhibitions = self.engine.exhibitions.clone();
        ui.horizontal(|ui| {
            ui.label(tr(locale, "Exhibition:", "Ausstellung:"));
            for ex in &exhibitions {
                if ui
                    .selectable_label(self.checklist_exhibition == ex.id, &ex.title)
                    .clicked()
                {
                    self.checklist_exhibition = ex.id.clone();
                }
            }
        });
        ui.separator();
        let current = self.checklist_exhibition.clone();
        let status = self.engine.checklist(&current);
        match status {
            Ok(found) => {
                ui.label(format!(
                    "{}: {}/{} seen",
                    found.exhibition_title, found.seen, found.total
                ));
                let bar = if found.total == 0 {
                    0.0
                } else {
                    found.seen as f32 / found.total as f32
                };
                ui.add(egui::ProgressBar::new(bar).show_percentage());
                let rows: Vec<(String, String, bool, String)> = self
                    .engine
                    .items
                    .iter()
                    .filter(|i| i.exhibition_id == current)
                    .map(|i| {
                        let title = self
                            .engine
                            .artworks
                            .iter()
                            .find(|a| a.id == i.artwork_id)
                            .map_or_else(
                                || i.artwork_id.clone(),
                                |a| format!("{} by {}", a.title, a.creator),
                            );
                        (i.exhibition_id.clone(), i.artwork_id.clone(), i.seen, title)
                    })
                    .collect();
                let mut toggles: Vec<(String, String, bool)> = Vec::new();
                for (ex_id, art_id, seen, title) in rows {
                    let mut checked = seen;
                    if ui.checkbox(&mut checked, title).changed() {
                        toggles.push((ex_id, art_id, checked));
                    }
                }
                for (ex_id, art_id, seen) in toggles {
                    self.run(Command::MarkSeen {
                        exhibition_id: ex_id,
                        artwork_id: art_id,
                        seen,
                    });
                }
                if self.subpage == 1 {
                    ui.separator();
                    ui.label(tr(locale, "Still to see:", "Noch zu sehen:"));
                    for r in &found.remaining {
                        ui.label(format!("- {r}"));
                    }
                }
            }
            Err(e) => {
                ui.label(format!("error: {e}"));
            }
        }
    }

    fn show_quiz(&mut self, ui: &mut egui::Ui) {
        let locale = self.locale;
        let skin = skin::current(self.dark_mode);
        ui.heading(
            RichText::new(tr(locale, "2-Minute Daily Quiz", "2-Minuten-Tagesquiz"))
                .size(20.0)
                .color(skin.accent),
        );
        ui.horizontal(|ui| {
            ui.label(tr(locale, "Cards:", "Karten:"));
            ui.add(egui::Slider::new(&mut self.quiz_count, 1..=20).text("Cards"));
            if ui
                .button(tr(locale, "Deal due cards", "Faellige Karten geben"))
                .clicked()
            {
                let count = self.quiz_count;
                self.run(Command::QuizDue { count, today: None });
                self.quiz_cards = self.engine.quiz_due(count, self.engine.today_day);
                self.quiz_reveal = false;
            }
        });
        ui.separator();
        if self.quiz_cards.is_empty() {
            ui.label(tr(
                locale,
                "No cards dealt yet. Press the button above; only due cards appear.",
                "Noch keine Karten. Nur faellige Karten erscheinen.",
            ));
        }
        let cards = self.quiz_cards.clone();
        let mut graded: Option<(String, u8)> = None;
        for card in &cards {
            ui.group(|ui| {
                ui.label(RichText::new(&card.front).strong().size(15.0));
                if self.quiz_reveal {
                    ui.label(RichText::new(format!("Answer: {}", card.back)).color(skin.good));
                }
                ui.label(
                    RichText::new(format!(
                        "due {} | stability {:.1}",
                        format_day(card.due_day),
                        card.stability
                    ))
                    .small()
                    .color(skin.muted),
                );
                ui.horizontal(|ui| {
                    for grade in [1u8, 2, 3, 4] {
                        if ui.button(format!("{grade}")).clicked() {
                            graded = Some((card.id.clone(), grade));
                        }
                    }
                });
            });
        }
        if let Some((id, grade)) = graded {
            self.run(Command::GradeCard {
                card_id: id,
                grade,
                today: None,
            });
            let count = self.quiz_count;
            self.quiz_cards = self.engine.quiz_due(count, self.engine.today_day);
            self.quiz_reveal = false;
        }
        ui.horizontal(|ui| {
            if ui
                .button(tr(locale, "Reveal answers", "Antworten zeigen"))
                .clicked()
            {
                self.quiz_reveal = true;
            }
            if self.subpage == 1 {
                let due = self.engine.quiz_due(100, self.engine.today_day).len();
                ui.label(
                    RichText::new(format!(
                        "due now: {due} / total cards: {}",
                        self.engine.cards.len()
                    ))
                    .color(if due > 0 { skin.warn } else { skin.good }),
                );
            }
        });
    }

    fn show_notes(&mut self, ui: &mut egui::Ui) {
        let locale = self.locale;
        let skin = skin::current(self.dark_mode);
        ui.heading(
            RichText::new(tr(locale, "Critique Notes", "Kritik-Notizen"))
                .size(20.0)
                .color(skin.accent),
        );
        ui.horizontal(|ui| {
            ui.label(tr(locale, "Visit id:", "Besuchs-Id:"));
            ui.add(egui::TextEdit::singleline(&mut self.note_visit).hint_text("Visit id"));
        });
        ui.add(egui::TextEdit::multiline(&mut self.note_text).hint_text("Critique note"));
        if ui
            .button(tr(locale, "Append note", "Notiz anhaengen"))
            .clicked()
        {
            let cmd = Command::AddNote {
                visit_id: self.note_visit.trim().to_string(),
                text: self.note_text.trim().to_string(),
            };
            self.run(cmd);
            self.note_text.clear();
        }
        if self.subpage == 1 {
            ui.separator();
            ui.heading(tr(
                locale,
                "Import Visit Log",
                "Besuchsprotokoll importieren",
            ));
            ui.horizontal(|ui| {
                ui.label(tr(locale, "JSON file path:", "JSON-Dateipfad:"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.import_path).hint_text("JSON file path"),
                );
                if ui.button(tr(locale, "Import", "Importieren")).clicked() {
                    match std::fs::read_to_string(self.import_path.trim()) {
                        Ok(raw) => {
                            self.run(Command::ImportLensJson { json: raw });
                            self.import_result = self.status_line.clone();
                        }
                        Err(e) => {
                            self.status_line = format!("error: cannot read file: {e}");
                            self.import_result = self.status_line.clone();
                        }
                    }
                }
            });
            if !self.import_result.is_empty() {
                ui.label(&self.import_result);
            }
            ui.label(tr(
                locale,
                "Accepted shape: a JSON array, or an object with visits/entries/items/log/works. Fields: title, artist/creator/composer, venue, date YYYY-MM-DD, rating, notes, tags.",
                "Format: JSON-Liste oder Objekt mit visits/entries/items/log/works. Felder: title, artist/creator/composer, venue, date JJJJ-MM-TT, rating, notes, tags.",
            ));
        }
    }

    fn show_chat(&mut self, ui: &mut egui::Ui) {
        let locale = self.locale;
        let skin = skin::current(self.dark_mode);
        self.poll_chat();
        ui.heading(
            RichText::new(tr(locale, "Assistant", "Assistent"))
                .size(20.0)
                .color(skin.accent),
        );
        ui.label(
            RichText::new("skill: culture-ledger (system prompt base)")
                .small()
                .color(skin.muted),
        );
        // LLM settings row: endpoint, model, backend probe.
        ui.horizontal(|ui| {
            ui.label(tr(locale, "Ollama URL:", "Ollama-URL:"));
            let url_changed = ui
                .add(
                    egui::TextEdit::singleline(&mut self.llm_url)
                        .hint_text("http://127.0.0.1:11434")
                        .desired_width(200.0),
                )
                .changed();
            ui.label(tr(locale, "Model:", "Modell:"));
            let model_changed = ui
                .add(
                    egui::TextEdit::singleline(&mut self.llm_model)
                        .hint_text("gemma4:12b")
                        .desired_width(140.0),
                )
                .changed();
            if ui.button(tr(locale, "Check", "Pruefen")).clicked() {
                self.check_backend();
            }
            if url_changed || model_changed {
                self.save_settings();
            }
        });
        ui.label(RichText::new(&self.llm_line).small().color(skin.muted));
        if self.llm_line == "Backend not checked yet. Press Check." {
            ui.label(
                RichText::new("no model selected -- press Check, then Send. Without a backend the chat answers from the local catalog only.")
                    .small()
                    .color(skin.warn),
            );
        }
        // Personality selector.
        ui.horizontal(|ui| {
            ui.label(tr(locale, "Personality:", "Rolle:"));
            for p in [
                Personality::Curator,
                Personality::QuizMaster,
                Personality::Critic,
                Personality::Custom,
            ] {
                if ui
                    .selectable_label(self.personality == p, p.label())
                    .clicked()
                {
                    self.personality = p;
                    self.save_settings();
                }
            }
        });
        if self.personality == Personality::Custom {
            ui.add(
                egui::TextEdit::multiline(&mut self.custom_prompt)
                    .hint_text("Custom role instructions for the model")
                    .desired_rows(2),
            );
        }
        ui.separator();
        egui::ScrollArea::vertical()
            .max_height(300.0)
            .show(ui, |ui| {
                for (who, msg) in &self.chat_history.clone() {
                    ui.group(|ui| {
                        ui.label(RichText::new(who).strong().color(skin.accent));
                        ui.label(msg);
                    });
                }
                if self.thinking {
                    ui.label(RichText::new("Thinking...").color(skin.muted));
                }
            });
        // Example prompts: click fills the input, never auto-sends.
        for (topic, prompts) in EXAMPLE_PROMPTS {
            ui.horizontal(|ui| {
                ui.label(RichText::new(*topic).strong().small().color(skin.muted));
                for prompt in *prompts {
                    if ui.small_button(*prompt).clicked() {
                        self.chat_input = (*prompt).to_string();
                    }
                }
            });
        }
        ui.horizontal(|ui| {
            let send = ui.add(
                egui::TextEdit::singleline(&mut self.chat_input)
                    .hint_text("Ask about your visits and collection")
                    .desired_width(420.0),
            );
            let enter = send.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let go = ui.button(tr(locale, "Send", "Senden")).clicked() || enter;
            if go && !self.chat_input.trim().is_empty() && !self.thinking {
                self.send_chat();
            }
            if ui.button(tr(locale, "Export", "Export")).clicked() {
                self.export_chat();
            }
            if ui.button(tr(locale, "Clear", "Leeren")).clicked() {
                self.chat_history.clear();
                self.save_settings();
            }
        });
        if self.thinking {
            ui.ctx().request_repaint();
        }
    }

    fn show_help(&mut self, ui: &mut egui::Ui) {
        let locale = self.locale;
        let skin = skin::current(self.dark_mode);
        ui.heading(
            RichText::new(tr(locale, "Help", "Hilfe"))
                .size(20.0)
                .color(skin.accent),
        );
        let tabs = match locale {
            AppLocale::En => HELP_TABS_EN,
            AppLocale::De => HELP_TABS_DE,
        };
        ui.horizontal(|ui| {
            for (idx, (title, _)) in tabs.iter().enumerate() {
                if ui.selectable_label(self.help_tab == idx, *title).clicked() {
                    self.help_tab = idx;
                }
            }
        });
        ui.separator();
        if let Some((_, body)) = tabs.get(self.help_tab) {
            ui.label(*body);
        }
        ui.separator();
        ui.collapsing("HELP.md", |ui| {
            egui::ScrollArea::vertical()
                .max_height(240.0)
                .show(ui, |ui| {
                    ui.label(HELP_MD);
                });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;

    fn temp_app() -> CultureCraftApp {
        let mut p = std::env::temp_dir();
        p.push(format!("culturecraft_app_test_{}.db", std::process::id()));
        CultureCraftApp::with_db_path(p)
    }

    #[test]
    fn subapp_registry_exposes_all_six_workbenches() {
        let reg = subapps::registry();
        assert_eq!(reg.len(), 6);
        let total_subpages: usize = reg.iter().map(|w| w.subpages().len()).sum();
        assert_eq!(total_subpages, 12);
    }

    #[test]
    fn headless_egui_kittest_renders_all_twelve_workbench_subpages() {
        let mut app = temp_app();
        for wb in subapps::registry() {
            for sp in wb.subpages() {
                app.goto(sp.page, sp.sub);
                let mut harness = Harness::new_ui(|ui| {
                    app.render_sidebar(ui);
                    app.render_page(ui);
                });
                harness.run();
            }
        }
        let _ = std::fs::remove_file(&app.db_path);
    }

    #[test]
    fn headless_egui_kittest_renders_all_help_tabs_and_both_themes() {
        let mut app = temp_app();
        app.goto(Page::Help, 0);
        for tab in 0..HELP_TABS_EN.len() {
            app.help_tab = tab;
            app.dark_mode = !app.dark_mode;
            let mut harness = Harness::new_ui(|ui| {
                let ctx = ui.ctx().clone();
                app.apply_theme(&ctx);
                app.render_page(ui);
            });
            harness.run();
        }
        let _ = std::fs::remove_file(&app.db_path);
    }
}
