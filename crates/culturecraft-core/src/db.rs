//! Bundled SQLite persistence for CultureCraft (`rusqlite` 0.41).

use crate::error::CultureError;
use crate::model::{
    Artwork, Exhibition, ExhibitionItem, ReviewCard, Venue, VenueKind, Visit, WorkKind,
};
use crate::CultureEngine;
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};

pub fn default_db_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("culturecraft").join("culturecraft.db")
}

pub fn save_to_db(engine: &CultureEngine, path: &Path) -> Result<(), CultureError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| CultureError::Storage(format!("create_dir_all failed: {e}")))?;
        }
    }
    let mut conn = Connection::open(path)
        .map_err(|e| CultureError::Storage(format!("open db failed: {e}")))?;

    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS venues (
            id TEXT PRIMARY KEY, name TEXT NOT NULL, kind TEXT NOT NULL,
            city TEXT NOT NULL, district TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS artworks (
            id TEXT PRIMARY KEY, title TEXT NOT NULL, creator TEXT NOT NULL,
            kind TEXT NOT NULL, venue_id TEXT, qid TEXT, year INTEGER,
            map_id TEXT NOT NULL, pin_x REAL NOT NULL, pin_y REAL NOT NULL,
            rating INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS exhibitions (
            id TEXT PRIMARY KEY, title TEXT NOT NULL, venue_id TEXT NOT NULL,
            start_day INTEGER NOT NULL, end_day INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS exhibition_items (
            exhibition_id TEXT NOT NULL, artwork_id TEXT NOT NULL, seen INTEGER NOT NULL,
            PRIMARY KEY (exhibition_id, artwork_id)
        );
        CREATE TABLE IF NOT EXISTS visits (
            id TEXT PRIMARY KEY, venue_id TEXT NOT NULL, day INTEGER NOT NULL,
            title TEXT NOT NULL, rating INTEGER NOT NULL, notes TEXT NOT NULL,
            tags_json TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS cards (
            id TEXT PRIMARY KEY, artwork_id TEXT NOT NULL, front TEXT NOT NULL,
            back TEXT NOT NULL, stability REAL NOT NULL, difficulty REAL NOT NULL,
            due_day INTEGER NOT NULL, reps INTEGER NOT NULL, lapses INTEGER NOT NULL,
            last_grade INTEGER
        );
        CREATE TABLE IF NOT EXISTS meta (
            id INTEGER PRIMARY KEY CHECK (id = 1), next_id INTEGER NOT NULL, today_day INTEGER NOT NULL
        );",
    )
    .map_err(|e| CultureError::Storage(format!("schema init failed: {e}")))?;

    let tx = conn
        .transaction()
        .map_err(|e| CultureError::Storage(format!("tx start failed: {e}")))?;
    for table in [
        "venues",
        "artworks",
        "exhibitions",
        "exhibition_items",
        "visits",
        "cards",
        "meta",
    ] {
        tx.execute(&format!("DELETE FROM {table}"), [])
            .map_err(|e| CultureError::Storage(format!("clear {table}: {e}")))?;
    }

    for v in &engine.venues {
        tx.execute(
            "INSERT INTO venues (id, name, kind, city, district) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![v.id, v.name, v.kind.as_str(), v.city, v.district],
        )
        .map_err(|e| CultureError::Storage(format!("insert venue {}: {e}", v.id)))?;
    }
    for a in &engine.artworks {
        tx.execute(
            "INSERT INTO artworks (id, title, creator, kind, venue_id, qid, year, map_id, pin_x, pin_y, rating)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                a.id,
                a.title,
                a.creator,
                a.kind.as_str(),
                a.venue_id,
                a.qid,
                a.year,
                a.map_id,
                f64::from(a.pin_x),
                f64::from(a.pin_y),
                i64::from(a.rating)
            ],
        )
        .map_err(|e| CultureError::Storage(format!("insert artwork {}: {e}", a.id)))?;
    }
    for e in &engine.exhibitions {
        tx.execute(
            "INSERT INTO exhibitions (id, title, venue_id, start_day, end_day) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![e.id, e.title, e.venue_id, e.start_day, e.end_day],
        )
        .map_err(|e| CultureError::Storage(format!("insert exhibition: {e}")))?;
    }
    for i in &engine.items {
        tx.execute(
            "INSERT INTO exhibition_items (exhibition_id, artwork_id, seen) VALUES (?1, ?2, ?3)",
            params![i.exhibition_id, i.artwork_id, i64::from(i32::from(i.seen))],
        )
        .map_err(|e| CultureError::Storage(format!("insert item: {e}")))?;
    }
    for v in &engine.visits {
        let tags = serde_json::to_string(&v.tags)
            .map_err(|e| CultureError::Serialization(e.to_string()))?;
        tx.execute(
            "INSERT INTO visits (id, venue_id, day, title, rating, notes, tags_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![v.id, v.venue_id, v.day, v.title, i64::from(v.rating), v.notes, tags],
        )
        .map_err(|e| CultureError::Storage(format!("insert visit {}: {e}", v.id)))?;
    }
    for c in &engine.cards {
        tx.execute(
            "INSERT INTO cards (id, artwork_id, front, back, stability, difficulty, due_day, reps, lapses, last_grade)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                c.id,
                c.artwork_id,
                c.front,
                c.back,
                f64::from(c.stability),
                f64::from(c.difficulty),
                c.due_day,
                i64::from(c.reps),
                i64::from(c.lapses),
                c.last_grade.map(i64::from)
            ],
        )
        .map_err(|e| CultureError::Storage(format!("insert card {}: {e}", c.id)))?;
    }
    tx.execute(
        "INSERT INTO meta (id, next_id, today_day) VALUES (1, ?1, ?2)",
        params![engine.next_id as i64, engine.today_day],
    )
    .map_err(|e| CultureError::Storage(format!("insert meta: {e}")))?;

    tx.commit()
        .map_err(|e| CultureError::Storage(format!("tx commit: {e}")))?;
    Ok(())
}

#[allow(clippy::too_many_lines)]
pub fn load_from_db(path: &Path) -> Result<Option<CultureEngine>, CultureError> {
    if !path.exists() {
        return Ok(None);
    }
    let conn = Connection::open(path)
        .map_err(|e| CultureError::Storage(format!("open db failed: {e}")))?;
    let has_table: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='venues')",
            [],
            |row| row.get(0),
        )
        .map_err(|e| CultureError::Storage(format!("table check failed: {e}")))?;
    if !has_table {
        return Ok(None);
    }

    let mut venues = Vec::new();
    {
        let mut stmt = conn
            .prepare("SELECT id, name, kind, city, district FROM venues ORDER BY rowid ASC")
            .map_err(|e| CultureError::Storage(format!("prepare venues: {e}")))?;
        let rows = stmt
            .query_map([], |row| {
                let kind_str: String = row.get(2)?;
                Ok(Venue {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    kind: VenueKind::parse(&kind_str).unwrap_or(VenueKind::Other),
                    city: row.get(3)?,
                    district: row.get(4)?,
                })
            })
            .map_err(|e| CultureError::Storage(format!("query venues: {e}")))?;
        for v in rows {
            venues.push(v.map_err(|e| CultureError::Storage(format!("venue row: {e}")))?);
        }
    }
    if venues.is_empty() {
        return Ok(None);
    }

    let mut artworks = Vec::new();
    {
        let mut stmt = conn
            .prepare("SELECT id, title, creator, kind, venue_id, qid, year, map_id, pin_x, pin_y, rating FROM artworks ORDER BY rowid ASC")
            .map_err(|e| CultureError::Storage(format!("prepare artworks: {e}")))?;
        let rows = stmt
            .query_map([], |row| {
                let kind_str: String = row.get(3)?;
                let rating_i: i64 = row.get(10)?;
                let x_f: f64 = row.get(8)?;
                let y_f: f64 = row.get(9)?;
                Ok(Artwork {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    creator: row.get(2)?,
                    kind: WorkKind::parse(&kind_str).unwrap_or(WorkKind::Other),
                    venue_id: row.get(4)?,
                    qid: row.get(5)?,
                    year: row.get(6)?,
                    map_id: row.get(7)?,
                    pin_x: x_f as f32,
                    pin_y: y_f as f32,
                    rating: rating_i.clamp(0, 5) as u8,
                })
            })
            .map_err(|e| CultureError::Storage(format!("query artworks: {e}")))?;
        for a in rows {
            artworks.push(a.map_err(|e| CultureError::Storage(format!("artwork row: {e}")))?);
        }
    }

    let mut exhibitions = Vec::new();
    {
        let mut stmt = conn
            .prepare("SELECT id, title, venue_id, start_day, end_day FROM exhibitions ORDER BY rowid ASC")
            .map_err(|e| CultureError::Storage(format!("prepare exhibitions: {e}")))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(Exhibition {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    venue_id: row.get(2)?,
                    start_day: row.get(3)?,
                    end_day: row.get(4)?,
                })
            })
            .map_err(|e| CultureError::Storage(format!("query exhibitions: {e}")))?;
        for e in rows {
            exhibitions.push(e.map_err(|e| CultureError::Storage(format!("exhibition row: {e}")))?);
        }
    }

    let mut items = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT exhibition_id, artwork_id, seen FROM exhibition_items ORDER BY rowid ASC",
            )
            .map_err(|e| CultureError::Storage(format!("prepare items: {e}")))?;
        let rows = stmt
            .query_map([], |row| {
                let seen_i: i64 = row.get(2)?;
                Ok(ExhibitionItem {
                    exhibition_id: row.get(0)?,
                    artwork_id: row.get(1)?,
                    seen: seen_i != 0,
                })
            })
            .map_err(|e| CultureError::Storage(format!("query items: {e}")))?;
        for i in rows {
            items.push(i.map_err(|e| CultureError::Storage(format!("item row: {e}")))?);
        }
    }

    let mut visits = Vec::new();
    {
        let mut stmt = conn
            .prepare("SELECT id, venue_id, day, title, rating, notes, tags_json FROM visits ORDER BY rowid ASC")
            .map_err(|e| CultureError::Storage(format!("prepare visits: {e}")))?;
        let rows = stmt
            .query_map([], |row| {
                let rating_i: i64 = row.get(4)?;
                let tags_json: String = row.get(6)?;
                let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
                Ok(Visit {
                    id: row.get(0)?,
                    venue_id: row.get(1)?,
                    day: row.get(2)?,
                    title: row.get(3)?,
                    rating: rating_i.clamp(0, 5) as u8,
                    notes: row.get(5)?,
                    tags,
                })
            })
            .map_err(|e| CultureError::Storage(format!("query visits: {e}")))?;
        for v in rows {
            visits.push(v.map_err(|e| CultureError::Storage(format!("visit row: {e}")))?);
        }
    }

    let mut cards = Vec::new();
    {
        let mut stmt = conn
            .prepare("SELECT id, artwork_id, front, back, stability, difficulty, due_day, reps, lapses, last_grade FROM cards ORDER BY rowid ASC")
            .map_err(|e| CultureError::Storage(format!("prepare cards: {e}")))?;
        let rows = stmt
            .query_map([], |row| {
                let stab_f: f64 = row.get(4)?;
                let diff_f: f64 = row.get(5)?;
                let reps_i: i64 = row.get(7)?;
                let lapses_i: i64 = row.get(8)?;
                let grade_i: Option<i64> = row.get(9)?;
                Ok(ReviewCard {
                    id: row.get(0)?,
                    artwork_id: row.get(1)?,
                    front: row.get(2)?,
                    back: row.get(3)?,
                    stability: stab_f as f32,
                    difficulty: diff_f as f32,
                    due_day: row.get(6)?,
                    reps: reps_i.max(0) as u32,
                    lapses: lapses_i.max(0) as u32,
                    last_grade: grade_i.map(|g| g.clamp(1, 4) as u8),
                })
            })
            .map_err(|e| CultureError::Storage(format!("query cards: {e}")))?;
        for c in rows {
            cards.push(c.map_err(|e| CultureError::Storage(format!("card row: {e}")))?);
        }
    }

    let meta: Option<(i64, i64)> = conn
        .query_row(
            "SELECT next_id, today_day FROM meta WHERE id = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .ok();
    let (next_id, today_day) = meta.unwrap_or((1000, crate::today_day()));
    let mut engine = CultureEngine {
        venues,
        artworks,
        exhibitions,
        items,
        visits,
        cards,
        next_id: next_id.max(1) as u64,
        today_day,
    };
    engine.sort_all();
    Ok(Some(engine))
}
