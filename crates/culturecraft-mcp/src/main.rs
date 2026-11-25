//! CultureCraft L2 CLI and MCP `2026-07-28` stdio server.
//!
//! Automation entry point contract (rule 18): `culturecraft-mcp mcp` refuses
//! to start without `--automation-read-root <dir>` and
//! `--automation-write-root <dir>`. Every file path the server reads must lie
//! inside the read root; every path it writes must lie inside the write root.
#![forbid(unsafe_code)]

use clap::{ArgAction, Parser, Subcommand};
use culturecraft_core::{default_db_path, today_day, Command, CultureEngine, APP_VERSION};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Parser)]
#[command(
    name = "culturecraft-mcp",
    version,
    about = "CultureCraft personal museum, opera, exhibition, and reading grand ledger"
)]
pub struct Cli {
    /// Emit structured JSON output
    #[arg(long, global = true, default_value_t = false)]
    pub json: bool,

    /// Optional SQLite database file path override
    #[arg(long, global = true)]
    pub db: Option<PathBuf>,

    /// Launch MCP 2026-07-28 JSON-RPC server on stdio
    #[arg(long, global = true, default_value_t = false)]
    pub mcp: bool,

    /// Required for MCP mode: directory the server may read files from
    #[arg(long = "automation-read-root", global = true, action = ArgAction::Append)]
    pub automation_read_root: Vec<PathBuf>,

    /// Required for MCP mode: directory the server may write files to
    #[arg(long = "automation-write-root", global = true, action = ArgAction::Append)]
    pub automation_write_root: Vec<PathBuf>,

    #[command(subcommand)]
    pub subcommand: Option<CliSub>,
}

#[derive(Debug, Subcommand)]
pub enum CliSub {
    /// Run MCP 2026-07-28 JSON-RPC server on stdio
    Mcp,
    /// Show CultureCraft engine status
    Status,
    /// Show catalog statistics
    Stats,
    /// Log a venue visit with rating, notes, and tags
    LogVisit {
        #[arg(long)]
        venue: String,
        #[arg(long)]
        title: String,
        #[arg(long, default_value_t = 0)]
        rating: i32,
        #[arg(long, default_value = "")]
        notes: String,
        #[arg(long, value_delimiter = ',')]
        tags: Vec<String>,
        #[arg(long)]
        day: Option<i64>,
    },
    /// List visits, optionally filtered by venue id or tag
    ListVisits {
        #[arg(long)]
        venue: Option<String>,
        #[arg(long)]
        tag: Option<String>,
    },
    /// Rate a catalog work 0..=5
    RateWork {
        #[arg(long)]
        artwork: String,
        #[arg(long)]
        rating: i32,
    },
    /// Append a critique note to a visit
    AddNote {
        #[arg(long)]
        visit: String,
        #[arg(long)]
        text: String,
    },
    /// Show seen-vs-total checklist for an exhibition
    Checklist {
        #[arg(long)]
        exhibition: String,
    },
    /// Mark an exhibition item seen or unseen
    MarkSeen {
        #[arg(long)]
        exhibition: String,
        #[arg(long)]
        artwork: String,
        #[arg(long, default_value_t = true)]
        seen: bool,
    },
    /// Pick due review cards for the 2-minute daily quiz
    QuizDue {
        #[arg(long, default_value_t = 5)]
        count: usize,
        #[arg(long)]
        day: Option<i64>,
    },
    /// Record a grade 1..=4 for a review card
    GradeCard {
        #[arg(long)]
        card: String,
        #[arg(long)]
        grade: u8,
        #[arg(long)]
        day: Option<i64>,
    },
    /// Import a khm-visit-log.json shaped file
    ImportLens {
        #[arg(long)]
        path: PathBuf,
    },
    /// Move a floor-map pin (also used by panel drags)
    MovePin {
        #[arg(long)]
        artwork: String,
        #[arg(long)]
        x: f32,
        #[arg(long)]
        y: f32,
        #[arg(long)]
        map: Option<String>,
    },
    /// Search catalog works by title or creator
    Search {
        #[arg(long)]
        query: String,
    },
    /// List all known venues (museums, concert halls, opera houses)
    ListVenues,
    /// List all exhibitions with seen-vs-total progress
    ListExhibitions,
    /// Export the whole ledger (venues, works, exhibitions, visits, cards) as JSON
    Export,
    /// Ask the local Ollama model with ledger context
    Chat {
        #[arg(long)]
        message: String,
        #[arg(long)]
        model: Option<String>,
    },
    /// Probe the Ollama backend (reachable, version, resolved model)
    LlmStatus,
}

/// Validated automation roots for one MCP server run.
#[derive(Debug, Clone)]
pub struct Roots {
    pub read_root: PathBuf,
    pub write_root: PathBuf,
}

/// Validate raw `--automation-*-root` flag values per the rule 18 contract.
pub fn parse_roots(read: &[PathBuf], write: &[PathBuf]) -> Result<Roots, String> {
    if read.len() != 1 || write.len() != 1 {
        return Err(format!(
            "refusing to start: --automation-read-root and --automation-write-root are each required exactly once (got {} read, {} write)",
            read.len(),
            write.len()
        ));
    }
    for (label, raw) in [("read", &read[0]), ("write", &write[0])] {
        if !raw.is_dir() {
            return Err(format!(
                "refusing to start: --automation-{label}-root '{}' is not an existing directory",
                raw.display()
            ));
        }
    }
    let read_root = std::fs::canonicalize(&read[0]).map_err(|e| {
        format!(
            "refusing to start: cannot resolve --automation-read-root '{}': {e}",
            read[0].display()
        )
    })?;
    let write_root = std::fs::canonicalize(&write[0]).map_err(|e| {
        format!(
            "refusing to start: cannot resolve --automation-write-root '{}': {e}",
            write[0].display()
        )
    })?;
    Ok(Roots {
        read_root,
        write_root,
    })
}

/// Resolve `raw` against the server working directory, following links of the
/// nearest existing ancestor, without requiring the full path to exist.
pub fn resolve_against_cwd(raw: &Path) -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let abs = normal_join(&cwd, raw);
    // Walk up to the nearest existing ancestor and canonicalize it so link
    // chains that lead out of a root are still detected.
    let mut ancestor = abs.as_path();
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    while !ancestor.exists() {
        match ancestor.file_name() {
            Some(name) => {
                tail.push(name.to_os_string());
                match ancestor.parent() {
                    Some(p) => ancestor = p,
                    None => break,
                }
            }
            None => break,
        }
    }
    let base = std::fs::canonicalize(ancestor).unwrap_or_else(|_| ancestor.to_path_buf());
    let mut out = base;
    for part in tail.iter().rev() {
        out.push(part);
    }
    normal_join(&PathBuf::from("/"), &out)
}

/// Join and normalize `.` / `..` lexically (no filesystem access).
fn normal_join(base: &Path, raw: &Path) -> PathBuf {
    let joined = if raw.is_absolute() {
        raw.to_path_buf()
    } else {
        base.join(raw)
    };
    let mut parts: Vec<Component<'_>> = Vec::new();
    for comp in joined.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(parts.last(), Some(Component::Normal(_))) {
                    parts.pop();
                }
            }
            other => parts.push(other),
        }
    }
    parts.iter().collect()
}

/// True when `path` lies inside `root` by whole folder names.
fn is_inside(root: &Path, path: &Path) -> bool {
    path.starts_with(root)
}

impl Roots {
    pub fn check_read(&self, raw: &Path) -> Result<PathBuf, String> {
        let resolved = resolve_against_cwd(raw);
        if is_inside(&self.read_root, &resolved) {
            Ok(resolved)
        } else {
            Err(format!(
                "refused: '{}' is outside the read root '{}'",
                resolved.display(),
                self.read_root.display()
            ))
        }
    }

    pub fn check_write(&self, raw: &Path) -> Result<PathBuf, String> {
        let resolved = resolve_against_cwd(raw);
        if is_inside(&self.write_root, &resolved) {
            Ok(resolved)
        } else {
            Err(format!(
                "refused: '{}' is outside the write root '{}'",
                resolved.display(),
                self.write_root.display()
            ))
        }
    }
}

fn main() {
    let cli = Cli::parse();
    let wants_mcp = cli.mcp || matches!(cli.subcommand, Some(CliSub::Mcp));
    if wants_mcp {
        match parse_roots(&cli.automation_read_root, &cli.automation_write_root) {
            Ok(roots) => {
                let db_path = match cli.db {
                    Some(p) => match roots.check_write(&p) {
                        Ok(resolved) => resolved,
                        Err(e) => {
                            eprintln!("error: {e}");
                            std::process::exit(2);
                        }
                    },
                    None => roots.write_root.join("culturecraft.db"),
                };
                let mut engine = CultureEngine::open_or_seed(&db_path)
                    .unwrap_or_else(|_| CultureEngine::seeded(today_day()));
                run_mcp_stdio(&mut engine, &db_path, &roots);
            }
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(2);
            }
        }
        return;
    }

    let db_path = cli.db.unwrap_or_else(default_db_path);
    let mut engine = CultureEngine::open_or_seed(&db_path)
        .unwrap_or_else(|_| CultureEngine::seeded(today_day()));

    let cmd = match cli.subcommand.unwrap_or(CliSub::Status) {
        CliSub::Mcp | CliSub::Status => Command::Status,
        CliSub::Stats => Command::Stats,
        CliSub::LogVisit {
            venue,
            title,
            rating,
            notes,
            tags,
            day,
        } => Command::LogVisit {
            venue_id: venue,
            day,
            title,
            rating,
            notes,
            tags,
        },
        CliSub::ListVisits { venue, tag } => Command::ListVisits { venue, tag },
        CliSub::RateWork { artwork, rating } => Command::RateWork {
            artwork_id: artwork,
            rating,
        },
        CliSub::AddNote { visit, text } => Command::AddNote {
            visit_id: visit,
            text,
        },
        CliSub::Checklist { exhibition } => Command::ChecklistStatus {
            exhibition_id: exhibition,
        },
        CliSub::MarkSeen {
            exhibition,
            artwork,
            seen,
        } => Command::MarkSeen {
            exhibition_id: exhibition,
            artwork_id: artwork,
            seen,
        },
        CliSub::QuizDue { count, day } => Command::QuizDue { count, today: day },
        CliSub::GradeCard { card, grade, day } => Command::GradeCard {
            card_id: card,
            grade,
            today: day,
        },
        CliSub::ImportLens { path } => match std::fs::read_to_string(&path) {
            Ok(raw) => Command::ImportLensJson { json: raw },
            Err(e) => {
                eprintln!("error: cannot read '{}': {e}", path.display());
                std::process::exit(1);
            }
        },
        CliSub::MovePin { artwork, x, y, map } => Command::MovePin {
            artwork_id: artwork,
            map_id: map,
            x,
            y,
        },
        CliSub::Search { query } => Command::SearchWorks { query },
        CliSub::ListVenues => Command::ListVenues,
        CliSub::ListExhibitions => Command::ListExhibitions,
        CliSub::Export => Command::ExportLedger,
        CliSub::Chat { message, model } => Command::Chat { message, model },
        CliSub::LlmStatus => Command::LlmStatus,
    };

    match cmd.dispatch(&mut engine) {
        Ok(val) => {
            let _ = engine.save_db(&db_path);
            let out = serde_json::to_string_pretty(&val).unwrap_or_else(|_| "{}".to_string());
            println!("{out}");
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

pub fn handle_mcp_request(
    req: &Value,
    engine: &mut CultureEngine,
    db_path: &Path,
    roots: &Roots,
) -> Option<Value> {
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let id = req.get("id").cloned()?;

    if method.starts_with("notifications/") {
        return None;
    }

    match method {
        "initialize" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": "2026-07-28",
                "capabilities": { "tools": { "listChanged": false }, "prompts": { "listChanged": false } },
                "serverInfo": { "name": "culturecraft-mcp", "version": APP_VERSION }
            }
        })),
        "tools/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": { "tools": mcp_tools_schema() }
        })),
        "tools/call" => {
            let params = req.get("params").cloned().unwrap_or_else(|| json!({}));
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));

            let cmd_res: Result<Command, String> = match name {
                "culture_status" => Ok(Command::Status),
                "culture_stats" => Ok(Command::Stats),
                "log_visit" => Ok(Command::LogVisit {
                    venue_id: str_arg(&args, "venue_id"),
                    day: args.get("day").and_then(Value::as_i64),
                    title: str_arg(&args, "title"),
                    rating: args.get("rating").and_then(Value::as_i64).unwrap_or(0) as i32,
                    notes: str_arg(&args, "notes"),
                    tags: args
                        .get("tags")
                        .and_then(Value::as_array)
                        .map(|arr| {
                            arr.iter()
                                .filter_map(Value::as_str)
                                .map(str::to_string)
                                .collect()
                        })
                        .unwrap_or_default(),
                }),
                "list_visits" => Ok(Command::ListVisits {
                    venue: opt_str_arg(&args, "venue"),
                    tag: opt_str_arg(&args, "tag"),
                }),
                "rate_work" => Ok(Command::RateWork {
                    artwork_id: str_arg(&args, "artwork_id"),
                    rating: args.get("rating").and_then(Value::as_i64).unwrap_or(0) as i32,
                }),
                "add_note" => Ok(Command::AddNote {
                    visit_id: str_arg(&args, "visit_id"),
                    text: str_arg(&args, "text"),
                }),
                "checklist_status" => Ok(Command::ChecklistStatus {
                    exhibition_id: str_arg(&args, "exhibition_id"),
                }),
                "mark_seen" => Ok(Command::MarkSeen {
                    exhibition_id: str_arg(&args, "exhibition_id"),
                    artwork_id: str_arg(&args, "artwork_id"),
                    seen: args.get("seen").and_then(Value::as_bool).unwrap_or(true),
                }),
                "quiz_due" => Ok(Command::QuizDue {
                    count: args.get("count").and_then(Value::as_u64).unwrap_or(5) as usize,
                    today: args.get("today").and_then(Value::as_i64),
                }),
                "grade_card" => Ok(Command::GradeCard {
                    card_id: str_arg(&args, "card_id"),
                    grade: args.get("grade").and_then(Value::as_u64).unwrap_or(0) as u8,
                    today: args.get("today").and_then(Value::as_i64),
                }),
                "import_lenscraft_json" => {
                    let path = str_arg(&args, "path");
                    match roots.check_read(Path::new(&path)) {
                        Ok(resolved) => match std::fs::read_to_string(&resolved) {
                            Ok(raw) => Ok(Command::ImportLensJson { json: raw }),
                            Err(e) => Err(format!("cannot read '{}': {e}", resolved.display())),
                        },
                        Err(e) => Err(e),
                    }
                }
                "move_pin" => Ok(Command::MovePin {
                    artwork_id: str_arg(&args, "artwork_id"),
                    map_id: opt_str_arg(&args, "map_id"),
                    x: args.get("x").and_then(Value::as_f64).unwrap_or(0.0) as f32,
                    y: args.get("y").and_then(Value::as_f64).unwrap_or(0.0) as f32,
                }),
                "search_works" => Ok(Command::SearchWorks {
                    query: str_arg(&args, "query"),
                }),
                "list_venues" => Ok(Command::ListVenues),
                "list_exhibitions" => Ok(Command::ListExhibitions),
                "export_ledger" => Ok(Command::ExportLedger),
                "chat" => Ok(Command::Chat {
                    message: str_arg(&args, "message"),
                    model: opt_str_arg(&args, "model"),
                }),
                "llm_status" => Ok(Command::LlmStatus),
                other => Err(format!("Unknown tool '{other}'")),
            };

            let result_text = match cmd_res {
                Ok(cmd) => match cmd.dispatch(engine) {
                    Ok(val) => {
                        let _ = engine.save_db(db_path);
                        let text = serde_json::to_string_pretty(&val).unwrap_or_default();
                        (text, false)
                    }
                    Err(e) => (e.to_string(), true),
                },
                Err(e) => (e, true),
            };
            Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "content": [{ "type": "text", "text": result_text.0 }],
                    "isError": result_text.1
                }
            }))
        }
        "prompts/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": { "prompts": mcp_prompts_schema() }
        })),
        "prompts/get" => {
            let params = req.get("params").cloned().unwrap_or_else(|| json!({}));
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match mcp_prompt_text(name, &args) {
                Ok(text) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "messages": [
                            { "role": "user", "content": { "type": "text", "text": text } }
                        ]
                    }
                })),
                Err(e) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": { "code": -32602, "message": e }
                })),
            }
        }
        _ => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("Method not found: {method}") }
        })),
    }
}

fn str_arg(args: &Value, key: &str) -> String {
    args.get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn opt_str_arg(args: &Value, key: &str) -> Option<String> {
    args.get(key).and_then(Value::as_str).map(str::to_string)
}

fn mcp_tools_schema() -> Value {
    json!([
        { "name": "culture_status", "description": "Get CultureCraft engine status, catalog counts, and current ledger day.", "inputSchema": { "type": "object", "properties": {} } },
        { "name": "culture_stats", "description": "Show catalog statistics: counts per venue and work kind, seen exhibition totals, average rating.", "inputSchema": { "type": "object", "properties": {} } },
        { "name": "log_visit", "description": "Log a venue visit with title, rating 0-5, notes, and tags.", "inputSchema": { "type": "object", "properties": { "venue_id": { "type": "string" }, "title": { "type": "string" }, "day": { "type": "integer" }, "rating": { "type": "integer" }, "notes": { "type": "string" }, "tags": { "type": "array", "items": { "type": "string" } } }, "required": ["venue_id", "title"] } },
        { "name": "list_visits", "description": "List recorded visits, optionally filtered by venue id or tag.", "inputSchema": { "type": "object", "properties": { "venue": { "type": "string" }, "tag": { "type": "string" } } } },
        { "name": "rate_work", "description": "Rate a catalog work 0 (unrated) to 5.", "inputSchema": { "type": "object", "properties": { "artwork_id": { "type": "string" }, "rating": { "type": "integer" } }, "required": ["artwork_id", "rating"] } },
        { "name": "add_note", "description": "Append a critique note to a recorded visit.", "inputSchema": { "type": "object", "properties": { "visit_id": { "type": "string" }, "text": { "type": "string" } }, "required": ["visit_id", "text"] } },
        { "name": "checklist_status", "description": "Show seen-vs-total checklist for an exhibition.", "inputSchema": { "type": "object", "properties": { "exhibition_id": { "type": "string" } }, "required": ["exhibition_id"] } },
        { "name": "mark_seen", "description": "Mark an exhibition item seen or unseen.", "inputSchema": { "type": "object", "properties": { "exhibition_id": { "type": "string" }, "artwork_id": { "type": "string" }, "seen": { "type": "boolean" } }, "required": ["exhibition_id", "artwork_id"] } },
        { "name": "quiz_due", "description": "Pick due review cards for the daily 2-minute quiz.", "inputSchema": { "type": "object", "properties": { "count": { "type": "integer" }, "today": { "type": "integer" } } } },
        { "name": "grade_card", "description": "Record a grade 1-4 for a review card and reschedule it.", "inputSchema": { "type": "object", "properties": { "card_id": { "type": "string" }, "grade": { "type": "integer" }, "today": { "type": "integer" } }, "required": ["card_id", "grade"] } },
        { "name": "import_lenscraft_json", "description": "Import a khm-visit-log.json shaped file from inside the read root.", "inputSchema": { "type": "object", "properties": { "path": { "type": "string" } }, "required": ["path"] } },
        { "name": "move_pin", "description": "Move a floor-map pin for an artwork (x/y within 0-2000, optional map id).", "inputSchema": { "type": "object", "properties": { "artwork_id": { "type": "string" }, "x": { "type": "number" }, "y": { "type": "number" }, "map_id": { "type": "string" } }, "required": ["artwork_id", "x", "y"] } },
        { "name": "search_works", "description": "Search catalog works by title or creator.", "inputSchema": { "type": "object", "properties": { "query": { "type": "string" } }, "required": ["query"] } },
        { "name": "list_venues", "description": "List all known venues (museums, concert halls, opera houses).", "inputSchema": { "type": "object", "properties": {} } },
        { "name": "list_exhibitions", "description": "List all exhibitions with seen-vs-total progress.", "inputSchema": { "type": "object", "properties": {} } },
        { "name": "export_ledger", "description": "Export the whole ledger (venues, works, exhibitions, visits, review cards) as one JSON document.", "inputSchema": { "type": "object", "properties": {} } },
        { "name": "chat", "description": "Ask the local Ollama model with ledger context. Resolves the model resident-first; reports which model answered.", "inputSchema": { "type": "object", "properties": { "message": { "type": "string" }, "model": { "type": "string" } }, "required": ["message"] } },
        { "name": "llm_status", "description": "Probe the Ollama backend: reachable, version, resolved model, resident or cold.", "inputSchema": { "type": "object", "properties": {} } }
    ])
}

fn mcp_prompts_schema() -> Value {
    json!([
        {
            "name": "plan-museum-day",
            "description": "AI workflow: propose a museum day itinerary from venues, open checklists, and past visits.",
            "arguments": [
                { "name": "venue", "description": "Venue id to focus on (optional, e.g. khm).", "required": false },
                { "name": "tags", "description": "Comma-separated interests to bias the plan (optional).", "required": false }
            ]
        },
        {
            "name": "daily-quiz-session",
            "description": "AI workflow: run a 2-minute spaced-repetition quiz, one card at a time, grading 1-4.",
            "arguments": [
                { "name": "count", "description": "How many due cards to quiz (default 5).", "required": false }
            ]
        },
        {
            "name": "import-review",
            "description": "AI workflow: import a visit-log JSON file, then summarize what arrived and what to quiz next.",
            "arguments": [
                { "name": "path", "description": "Path to the JSON file inside the read root.", "required": true }
            ]
        }
    ])
}

/// Render a workflow prompt: a step-by-step tool-use plan the agent executes
/// with the tools above. Keeps the human in the loop; the agent proposes,
/// the human disposes (grades, confirms, edits).
fn mcp_prompt_text(name: &str, args: &Value) -> Result<String, String> {
    let arg = |key: &str| {
        args.get(key)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    match name {
        "plan-museum-day" => {
            let venue = arg("venue");
            let tags = arg("tags");
            let focus = if venue.trim().is_empty() {
                "Pick the venue with the most unseen checklist items (list_exhibitions), biased to past taste (list_visits, search_works).".to_string()
            } else {
                format!("Focus on venue '{venue}'. Verify it with list_venues first.")
            };
            Ok(format!(
                "You are CultureCraft's day planner. Goal: propose ONE museum day itinerary.\n\
                \n\
                Steps (use the CultureCraft tools for each fact; never invent ids):\n\
                1. {focus}\n\
                2. Call checklist_status for that venue's exhibitions; list the unseen works (search_works for details).\n\
                3. Call list_visits (filter by venue, and by tags '{tags}' if given) to avoid repeating recent visits.\n\
                4. Present a short plan: morning/afternoon blocks, 5-8 works, why each fits.\n\
                5. Ask the human to confirm. Only after confirmation, log it with log_visit (rating 0, notes 'planned').\n\
                \n\
                Rules: ratings are 0-5 (0 = unrated/planned). Keep venue ids stable."
            ))
        }
        "daily-quiz-session" => {
            let count = arg("count");
            let count = if count.trim().is_empty() {
                "5".to_string()
            } else {
                count
            };
            Ok(format!(
                "You are CultureCraft's quiz master. Goal: a 2-minute spaced-repetition session of {count} cards.\n\
                \n\
                Steps:\n\
                1. Call quiz_due with count {count}.\n\
                2. Show the FRONT of the first due card only. Wait for the human's answer.\n\
                3. Reveal the back, ask for a grade 1 (forgotten) to 4 (instant), then call grade_card.\n\
                4. Repeat until the due cards are done, then summarize: grades given, cards still due.\n\
                \n\
                Rules: one card at a time. Never grade on the human's behalf."
            ))
        }
        "import-review" => {
            let path = arg("path");
            if path.trim().is_empty() {
                return Err(
                    "Unknown prompt argument: 'path' is required for import-review".to_string(),
                );
            }
            Ok(format!(
                "You are CultureCraft's import reviewer. Goal: ingest '{path}' and report what arrived.\n\
                \n\
                Steps:\n\
                1. Call import_lenscraft_json with path '{path}' (must lie inside the read root).\n\
                2. Call list_visits to show the newly added visits; call quiz_due with count 5.\n\
                3. Summarize: visits added, venues touched, and which new cards are due for the daily quiz.\n\
                4. Suggest one follow-up (e.g. rate an imported work with rate_work).\n\
                \n\
                Rules: if the import fails, show the error verbatim and stop."
            ))
        }
        other => Err(format!("Unknown prompt '{other}'")),
    }
}

fn run_mcp_stdio(engine: &mut CultureEngine, db_path: &Path, roots: &Roots) {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let Ok(raw) = line else { break };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        if let Some(resp) = handle_mcp_request(&req, engine, db_path, roots) {
            if let Ok(s) = serde_json::to_string(&resp) {
                let _ = writeln!(stdout, "{s}");
                let _ = stdout.flush();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir_named(tag: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("culturecraft_{tag}_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&p);
        p
    }

    fn test_roots() -> (Roots, PathBuf, PathBuf) {
        let read = temp_dir_named("read");
        let write = temp_dir_named("write");
        let parsed = parse_roots(std::slice::from_ref(&read), std::slice::from_ref(&write));
        assert!(parsed.is_ok());
        let roots = parsed.unwrap_or(Roots {
            read_root: read.clone(),
            write_root: write.clone(),
        });
        (roots, read, write)
    }

    #[test]
    fn start_without_flags_is_refused() {
        assert!(parse_roots(&[], &[]).is_err());
    }

    #[test]
    fn start_with_one_flag_is_refused() {
        let read = temp_dir_named("half");
        assert!(parse_roots(std::slice::from_ref(&read), &[]).is_err());
        assert!(parse_roots(&[], std::slice::from_ref(&read)).is_err());
    }

    #[test]
    fn start_with_missing_directory_is_refused() {
        let read = temp_dir_named("ok");
        let missing = read.join("does-not-exist");
        assert!(parse_roots(&[missing], &[read]).is_err());
    }

    #[test]
    fn start_with_repeated_flag_is_refused() {
        let read = temp_dir_named("dup");
        let two = vec![read.clone(), read.clone()];
        assert!(parse_roots(&two, &[read]).is_err());
    }

    #[test]
    fn read_outside_read_root_is_refused() {
        let (roots, _read, write) = test_roots();
        let outside = write.join("secret.txt");
        assert!(roots.check_read(&outside).is_err());
        assert!(roots.check_write(&outside).is_ok());
    }

    #[test]
    fn write_outside_write_root_is_refused() {
        let (roots, read, _write) = test_roots();
        let inside = read.join("log.json");
        assert!(roots.check_read(&inside).is_ok());
        assert!(roots.check_write(&inside).is_err());
    }

    #[test]
    fn dotdot_escape_is_refused() {
        let (roots, read, _write) = test_roots();
        let escape = read.join("..").join("escape.txt");
        assert!(roots.check_read(&escape).is_err());
    }

    #[test]
    fn mcp_initialize_and_tools_list_return_18_tools() {
        let (roots, _r, _w) = test_roots();
        let mut eng = CultureEngine::seeded(20_000);
        let db = std::env::temp_dir().join(format!("culture_mcp_{}.db", std::process::id()));
        let init = handle_mcp_request(
            &json!({"jsonrpc":"2.0","id":1,"method":"initialize"}),
            &mut eng,
            &db,
            &roots,
        );
        assert!(init.is_some());

        let list = handle_mcp_request(
            &json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
            &mut eng,
            &db,
            &roots,
        )
        .unwrap_or_default();
        let tools = list["result"]["tools"]
            .as_array()
            .map(Vec::len)
            .unwrap_or(0);
        assert_eq!(tools, 18);
        let _ = std::fs::remove_file(&db);
    }

    #[test]
    fn mcp_tools_call_runs_quiz_grade_and_checklist() {
        let (roots, _r, _w) = test_roots();
        let mut eng = CultureEngine::seeded(20_000);
        let db = std::env::temp_dir().join(format!("culture_mcp2_{}.db", std::process::id()));

        let quiz = handle_mcp_request(
            &json!({"jsonrpc":"2.0","id":3,"method":"tools/call",
                "params":{"name":"quiz_due","arguments":{"count":2,"today":20000}}}),
            &mut eng,
            &db,
            &roots,
        )
        .unwrap_or_default();
        assert_eq!(quiz["result"]["isError"], false);

        let grade = handle_mcp_request(
            &json!({"jsonrpc":"2.0","id":4,"method":"tools/call",
                "params":{"name":"grade_card","arguments":{"card_id":"card_art_bruegel_hunters","grade":4,"today":20000}}}),
            &mut eng,
            &db,
            &roots,
        )
        .unwrap_or_default();
        assert_eq!(grade["result"]["isError"], false);

        let list = handle_mcp_request(
            &json!({"jsonrpc":"2.0","id":5,"method":"tools/call",
                "params":{"name":"checklist_status","arguments":{"exhibition_id":"ex_winter_gallery"}}}),
            &mut eng,
            &db,
            &roots,
        )
        .unwrap_or_default();
        assert_eq!(list["result"]["isError"], false);
        let _ = std::fs::remove_file(&db);
    }

    #[test]
    fn mcp_list_venues_exhibitions_and_export() {
        let (roots, _r, _w) = test_roots();
        let mut eng = CultureEngine::seeded(20_000);
        let db = std::env::temp_dir().join(format!("culture_mcp4_{}.db", std::process::id()));

        let venues = handle_mcp_request(
            &json!({"jsonrpc":"2.0","id":7,"method":"tools/call",
                "params":{"name":"list_venues","arguments":{}}}),
            &mut eng,
            &db,
            &roots,
        )
        .unwrap_or_default();
        assert_eq!(venues["result"]["isError"], false);
        assert!(venues["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or("")
            .contains("khm"));

        let exhibitions = handle_mcp_request(
            &json!({"jsonrpc":"2.0","id":8,"method":"tools/call",
                "params":{"name":"list_exhibitions","arguments":{}}}),
            &mut eng,
            &db,
            &roots,
        )
        .unwrap_or_default();
        assert_eq!(exhibitions["result"]["isError"], false);
        assert!(exhibitions["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or("")
            .contains("ex_winter_gallery"));

        let export = handle_mcp_request(
            &json!({"jsonrpc":"2.0","id":9,"method":"tools/call",
                "params":{"name":"export_ledger","arguments":{}}}),
            &mut eng,
            &db,
            &roots,
        )
        .unwrap_or_default();
        assert_eq!(export["result"]["isError"], false);
        let text = export["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or("");
        assert!(text.contains("venues") && text.contains("cards"));
        let _ = std::fs::remove_file(&db);
    }

    #[test]
    fn mcp_llm_status_returns_probe_envelope() {
        let (roots, _r, _w) = test_roots();
        let mut eng = CultureEngine::seeded(20_000);
        let db = std::env::temp_dir().join(format!("culture_mcp6_{}.db", std::process::id()));
        let resp = handle_mcp_request(
            &json!({"jsonrpc":"2.0","id":15,"method":"tools/call",
                "params":{"name":"llm_status","arguments":{}}}),
            &mut eng,
            &db,
            &roots,
        )
        .unwrap_or_default();
        assert_eq!(resp["result"]["isError"], false);
        assert!(resp["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or("")
            .contains("reachable"));
        let _ = std::fs::remove_file(&db);
    }

    #[test]
    fn mcp_prompts_list_and_get_cover_three_workflows() {
        let (roots, _r, _w) = test_roots();
        let mut eng = CultureEngine::seeded(20_000);
        let db = std::env::temp_dir().join(format!("culture_mcp5_{}.db", std::process::id()));

        let list = handle_mcp_request(
            &json!({"jsonrpc":"2.0","id":10,"method":"prompts/list"}),
            &mut eng,
            &db,
            &roots,
        )
        .unwrap_or_default();
        assert_eq!(
            list["result"]["prompts"]
                .as_array()
                .map(Vec::len)
                .unwrap_or(0),
            3
        );

        for (id, name, arguments) in [
            (11, "plan-museum-day", json!({"venue": "khm"})),
            (12, "daily-quiz-session", json!({"count": "3"})),
            (13, "import-review", json!({"path": "khm-visit-log.json"})),
        ] {
            let got = handle_mcp_request(
                &json!({"jsonrpc":"2.0","id":id,"method":"prompts/get",
                    "params":{"name":name,"arguments":arguments}}),
                &mut eng,
                &db,
                &roots,
            )
            .unwrap_or_default();
            let text = got["result"]["messages"][0]["content"]["text"]
                .as_str()
                .unwrap_or("");
            assert!(text.contains("Steps"), "prompt {name} has no steps");
        }

        let unknown = handle_mcp_request(
            &json!({"jsonrpc":"2.0","id":14,"method":"prompts/get",
                "params":{"name":"nope","arguments":{}}}),
            &mut eng,
            &db,
            &roots,
        )
        .unwrap_or_default();
        assert_eq!(unknown["error"]["code"], -32602);
        let _ = std::fs::remove_file(&db);
    }

    #[test]
    fn mcp_import_outside_read_root_is_refused() {
        let (roots, _r, write) = test_roots();
        let mut eng = CultureEngine::seeded(20_000);
        let db = std::env::temp_dir().join(format!("culture_mcp3_{}.db", std::process::id()));
        let outside = write.join("log.json");
        let _ = std::fs::write(&outside, r#"{"visits": []}"#);
        let resp = handle_mcp_request(
            &json!({"jsonrpc":"2.0","id":6,"method":"tools/call",
                "params":{"name":"import_lenscraft_json","arguments":{"path": outside.to_string_lossy()}}}),
            &mut eng,
            &db,
            &roots,
        )
        .unwrap_or_default();
        assert_eq!(resp["result"]["isError"], true);
        let _ = std::fs::remove_file(&outside);
        let _ = std::fs::remove_file(&db);
    }
}
