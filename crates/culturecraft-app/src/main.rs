#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! CultureCraft L3 native desktop entry point.
#![forbid(unsafe_code)]

mod app;
mod help_docs;
mod skin;
mod subapps;

use app::CultureCraftApp;
use culturecraft_core::{default_db_path, today_day, Command, CultureEngine, APP_VERSION};
use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!(
            "CultureCraft Desktop Studio v{APP_VERSION}\n\nUsage: culturecraft-app [OPTIONS]\n\nOptions:\n  --db <PATH>   Override SQLite database path\n  --smoke       Run non-interactive smoke verification and exit 0\n  -h, --help    Print help\n  -V, --version Print version"
        );
        return Ok(());
    }
    if args.iter().any(|a| a == "-V" || a == "--version") {
        println!("culturecraft-app {APP_VERSION}");
        return Ok(());
    }

    let mut db_path: Option<PathBuf> = None;
    let mut idx = 1;
    while idx < args.len() {
        if args[idx] == "--db" && idx + 1 < args.len() {
            db_path = Some(PathBuf::from(&args[idx + 1]));
            idx += 2;
        } else {
            idx += 1;
        }
    }
    let resolved_db = db_path.unwrap_or_else(default_db_path);

    if args.iter().any(|a| a == "--smoke" || a == "--smoke-test") {
        let mut eng = CultureEngine::open_or_seed(&resolved_db)
            .unwrap_or_else(|_| CultureEngine::seeded(today_day()));
        let status = Command::Status
            .dispatch(&mut eng)
            .map_err(|e| eframe::Error::AppCreation(Box::new(e)))?;
        let stats = Command::Stats
            .dispatch(&mut eng)
            .map_err(|e| eframe::Error::AppCreation(Box::new(e)))?;
        let quiz = Command::QuizDue {
            count: 2,
            today: None,
        }
        .dispatch(&mut eng)
        .map_err(|e| eframe::Error::AppCreation(Box::new(e)))?;
        let _ = (status, stats, quiz);
        let _app = CultureCraftApp::with_db_path(resolved_db);
        println!("[culturecraft] smoke ok");
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1240.0, 800.0])
            .with_title(format!("CultureCraft Studio v{APP_VERSION}")),
        ..Default::default()
    };

    eframe::run_native(
        "CultureCraft Studio",
        options,
        Box::new(move |_cc| Ok(Box::new(CultureCraftApp::with_db_path(resolved_db)))),
    )
}
