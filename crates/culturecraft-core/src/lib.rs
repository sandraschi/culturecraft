//! CultureCraft L1 core engine and universal command bus.
//!
//! A personal museum, opera, exhibition, and reading grand ledger for Vienna:
//! SQLite catalog of venues, artworks, exhibitions, visits, personal tags,
//! floor-map pins, and a deterministic spaced-repetition quiz scheduler.
#![forbid(unsafe_code)]

pub mod db;
pub mod error;
pub mod llm;
pub mod model;
pub mod scheduler;

pub use db::{default_db_path, load_from_db, save_to_db};
pub use error::CultureError;
pub use model::{
    clamp_rating, format_day, is_valid_qid, parse_day, Artwork, ChecklistStatus, CultureStats,
    Exhibition, ExhibitionItem, ReviewCard, Venue, VenueKind, Visit, WorkKind,
};
pub use scheduler::{initial_card, is_due, pick_due};

use chrono::{Datelike, Local};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::path::Path;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Today as a day count, from the local calendar via `chrono`.
pub fn today_day() -> i64 {
    i64::from(Local::now().date_naive().num_days_from_ce())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CultureEngine {
    pub venues: Vec<Venue>,
    pub artworks: Vec<Artwork>,
    pub exhibitions: Vec<Exhibition>,
    pub items: Vec<ExhibitionItem>,
    pub visits: Vec<Visit>,
    pub cards: Vec<ReviewCard>,
    pub next_id: u64,
    pub today_day: i64,
}

impl CultureEngine {
    pub fn open_or_seed(path: &Path) -> Result<Self, CultureError> {
        if let Some(loaded) = load_from_db(path)? {
            return Ok(loaded);
        }
        let seeded = Self::seeded(today_day());
        save_to_db(&seeded, path)?;
        Ok(seeded)
    }

    pub fn save_db(&self, path: &Path) -> Result<(), CultureError> {
        save_to_db(self, path)
    }

    pub fn seeded(today: i64) -> Self {
        let mut eng = Self {
            venues: Vec::new(),
            artworks: Vec::new(),
            exhibitions: Vec::new(),
            items: Vec::new(),
            visits: Vec::new(),
            cards: Vec::new(),
            next_id: 100,
            today_day: today,
        };
        eng.seed(today);
        eng.sort_all();
        eng
    }

    fn fresh_id(&mut self, prefix: &str) -> String {
        self.next_id += 1;
        format!("{prefix}{}", self.next_id)
    }

    /// The seeded venue catalog. Used for fresh databases and by
    /// `ensure_venues` to backfill older ones.
    fn seed_venues() -> Vec<Venue> {
        vec![
            Venue {
                id: "khm".into(),
                name: "Kunsthistorisches Museum".into(),
                kind: VenueKind::Museum,
                city: "Vienna".into(),
                district: "Innere Stadt".into(),
            },
            Venue {
                id: "albertina".into(),
                name: "Albertina".into(),
                kind: VenueKind::Museum,
                city: "Vienna".into(),
                district: "Innere Stadt".into(),
            },
            Venue {
                id: "belvedere".into(),
                name: "Belvedere".into(),
                kind: VenueKind::Museum,
                city: "Vienna".into(),
                district: "Landstrasse".into(),
            },
            Venue {
                id: "musikverein".into(),
                name: "Musikverein".into(),
                kind: VenueKind::ConcertHall,
                city: "Vienna".into(),
                district: "Innere Stadt".into(),
            },
            Venue {
                id: "staatsoper".into(),
                name: "Vienna State Opera".into(),
                kind: VenueKind::OperaHouse,
                city: "Vienna".into(),
                district: "Innere Stadt".into(),
            },
            Venue {
                id: "konzerthaus".into(),
                name: "Wiener Konzerthaus".into(),
                kind: VenueKind::ConcertHall,
                city: "Vienna".into(),
                district: "Landstrasse".into(),
            },
            Venue {
                id: "stadthalle".into(),
                name: "Wiener Stadthalle".into(),
                kind: VenueKind::Other,
                city: "Vienna".into(),
                district: "Rudolfsheim-Fuenfhaus".into(),
            },
            Venue {
                id: "volksoper".into(),
                name: "Volksoper Wien".into(),
                kind: VenueKind::OperaHouse,
                city: "Vienna".into(),
                district: "Alsergrund".into(),
            },
            Venue {
                id: "theater_an_der_wien".into(),
                name: "Theater an der Wien".into(),
                kind: VenueKind::OperaHouse,
                city: "Vienna".into(),
                district: "Mariahilf".into(),
            },
        ]
    }

    fn seed(&mut self, today: i64) {
        self.venues = Self::seed_venues();
        let works = vec![
            (
                "art_bruegel_hunters",
                "Hunters in the Snow",
                "Pieter Bruegel the Elder",
                WorkKind::Painting,
                Some("khm"),
                Some(1565),
                "khm:floor1",
                120.0,
                80.0,
            ),
            (
                "art_vermeer_studio",
                "The Art of Painting",
                "Johannes Vermeer",
                WorkKind::Painting,
                Some("khm"),
                Some(1666),
                "khm:floor2",
                300.0,
                140.0,
            ),
            (
                "art_klimt_kiss",
                "The Kiss",
                "Gustav Klimt",
                WorkKind::Painting,
                Some("belvedere"),
                Some(1908),
                "belvedere:upper",
                200.0,
                100.0,
            ),
            (
                "art_klimt_judith",
                "Judith",
                "Gustav Klimt",
                WorkKind::Painting,
                Some("belvedere"),
                Some(1901),
                "belvedere:upper",
                340.0,
                120.0,
            ),
            (
                "art_beethoven_fifth",
                "Symphony No. 5",
                "Ludwig van Beethoven",
                WorkKind::Composition,
                Some("musikverein"),
                Some(1808),
                "musikverein:golden",
                160.0,
                200.0,
            ),
            (
                "art_mozart_flute",
                "Die Zauberfloete",
                "Wolfgang Amadeus Mozart",
                WorkKind::Performance,
                Some("staatsoper"),
                Some(1791),
                "staatsoper:main",
                220.0,
                180.0,
            ),
        ];
        for (id, title, creator, kind, venue, year, map, x, y) in works {
            self.artworks.push(Artwork {
                id: id.to_string(),
                title: title.to_string(),
                creator: creator.to_string(),
                kind,
                venue_id: venue.map(str::to_string),
                qid: None,
                year,
                map_id: map.to_string(),
                pin_x: x,
                pin_y: y,
                rating: 0,
            });
        }
        self.exhibitions = vec![
            Exhibition {
                id: "ex_winter_gallery".into(),
                title: "Winter at the Picture Gallery".into(),
                venue_id: "khm".into(),
                start_day: today - 30,
                end_day: today + 30,
            },
            Exhibition {
                id: "ex_gold_ornament".into(),
                title: "Gold and Ornament".into(),
                venue_id: "belvedere".into(),
                start_day: today - 10,
                end_day: today + 60,
            },
        ];
        self.items = vec![
            ExhibitionItem {
                exhibition_id: "ex_winter_gallery".into(),
                artwork_id: "art_bruegel_hunters".into(),
                seen: true,
            },
            ExhibitionItem {
                exhibition_id: "ex_winter_gallery".into(),
                artwork_id: "art_vermeer_studio".into(),
                seen: false,
            },
            ExhibitionItem {
                exhibition_id: "ex_gold_ornament".into(),
                artwork_id: "art_klimt_kiss".into(),
                seen: true,
            },
            ExhibitionItem {
                exhibition_id: "ex_gold_ornament".into(),
                artwork_id: "art_klimt_judith".into(),
                seen: false,
            },
        ];
        self.visits = vec![
            Visit {
                id: "visit_khm_sunday".into(),
                venue_id: "khm".into(),
                day: today - 12,
                title: "Sunday at the KHM".into(),
                rating: 5,
                notes: "Long look at the Bruegel room, then coffee under the dome.".into(),
                tags: vec!["paintings".into(), "bruegel".into()],
            },
            Visit {
                id: "visit_beethoven_evening".into(),
                venue_id: "musikverein".into(),
                day: today - 40,
                title: "Beethoven evening".into(),
                rating: 4,
                notes: "Fifth symphony, brisk tempi, balcony seat.".into(),
                tags: vec!["concert".into(), "beethoven".into()],
            },
            Visit {
                id: "visit_klimt_morning".into(),
                venue_id: "belvedere".into(),
                day: today - 5,
                title: "Klimt morning".into(),
                rating: 5,
                notes: "Early slot, quiet rooms, notes on gold-ground technique.".into(),
                tags: vec!["paintings".into(), "klimt".into()],
            },
        ];
        let dues = [today - 3, today - 1, today, today + 2, today + 5, today - 2];
        for (art, due) in self.artworks.clone().iter().zip(dues.iter()) {
            let mut card = initial_card(
                &format!("card_{}", art.id),
                &art.id,
                &format!("Name the creator of '{}'.", art.title),
                &art.creator,
                *due,
            );
            card.due_day = *due;
            self.cards.push(card);
        }
    }

    pub fn sort_all(&mut self) {
        self.venues.sort_by(|a, b| a.name.cmp(&b.name));
        self.artworks.sort_by(|a, b| a.title.cmp(&b.title));
        self.exhibitions.sort_by(|a, b| a.title.cmp(&b.title));
        self.visits.sort_by_key(|v| Reverse(v.day));
        self.cards.sort_by_key(|c| c.due_day);
    }

    pub fn venue(&self, id: &str) -> Result<&Venue, CultureError> {
        self.venues
            .iter()
            .find(|v| v.id == id)
            .ok_or_else(|| CultureError::NotFound(format!("venue '{id}'")))
    }

    pub fn artwork(&self, id: &str) -> Result<&Artwork, CultureError> {
        self.artworks
            .iter()
            .find(|a| a.id == id)
            .ok_or_else(|| CultureError::NotFound(format!("artwork '{id}'")))
    }

    pub fn exhibition(&self, id: &str) -> Result<&Exhibition, CultureError> {
        self.exhibitions
            .iter()
            .find(|e| e.id == id)
            .ok_or_else(|| CultureError::NotFound(format!("exhibition '{id}'")))
    }

    /// Find a venue by name (case-insensitive) or create it.
    pub fn ensure_venue(&mut self, name: &str) -> String {
        let clean = name.trim();
        if clean.is_empty() {
            return "imported".to_string();
        }
        if let Some(v) = self
            .venues
            .iter()
            .find(|v| v.name.eq_ignore_ascii_case(clean))
        {
            return v.id.clone();
        }
        let id = format!("venue_{}", self.next_id + 1);
        self.next_id += 1;
        self.venues.push(Venue {
            id: id.clone(),
            name: clean.to_string(),
            kind: VenueKind::Other,
            city: "Vienna".into(),
            district: String::new(),
        });
        id
    }

    /// Find an artwork by title and creator or create it with a review card.
    pub fn ensure_artwork(
        &mut self,
        title: &str,
        creator: &str,
        venue_id: Option<&str>,
        today: i64,
    ) -> String {
        let t = title.trim();
        let c = creator.trim();
        if let Some(a) = self
            .artworks
            .iter()
            .find(|a| a.title.eq_ignore_ascii_case(t) && a.creator.eq_ignore_ascii_case(c))
        {
            return a.id.clone();
        }
        let id = self.fresh_id("art");
        self.artworks.push(Artwork {
            id: id.clone(),
            title: if t.is_empty() {
                "Untitled".into()
            } else {
                t.to_string()
            },
            creator: if c.is_empty() {
                "Unknown".into()
            } else {
                c.to_string()
            },
            kind: WorkKind::Other,
            venue_id: venue_id.map(str::to_string),
            qid: None,
            year: None,
            map_id: "imported:general".into(),
            pin_x: 100.0,
            pin_y: 100.0,
            rating: 0,
        });
        let card_id = format!("card_{id}");
        if !self.cards.iter().any(|k| k.id == card_id) {
            let front = format!("Name the creator of '{t}'.");
            self.cards.push(initial_card(
                &card_id,
                &id,
                &front,
                if c.is_empty() { "Unknown" } else { c },
                today,
            ));
        }
        id
    }

    pub fn log_visit(
        &mut self,
        venue_id: &str,
        day: Option<i64>,
        title: &str,
        rating: i32,
        notes: &str,
        tags: Vec<String>,
    ) -> Result<Visit, CultureError> {
        self.venue(venue_id)?;
        let clean_title = title.trim();
        if clean_title.is_empty() {
            return Err(CultureError::Validation(
                "Visit title cannot be empty".into(),
            ));
        }
        let mut seen_tags: Vec<String> = Vec::new();
        for t in tags {
            let clean = t.trim().to_ascii_lowercase();
            if !clean.is_empty() && !seen_tags.contains(&clean) {
                seen_tags.push(clean);
            }
        }
        let visit = Visit {
            id: self.fresh_id("visit"),
            venue_id: venue_id.to_string(),
            day: day.unwrap_or(self.today_day),
            title: clean_title.to_string(),
            rating: clamp_rating(rating),
            notes: notes.trim().to_string(),
            tags: seen_tags,
        };
        self.visits.push(visit.clone());
        self.sort_all();
        Ok(visit)
    }

    pub fn list_visits(&self, venue: Option<&str>, tag: Option<&str>) -> Vec<Visit> {
        self.visits
            .iter()
            .filter(|v| venue.is_none_or(|id| v.venue_id == id))
            .filter(|v| tag.is_none_or(|t| v.tags.iter().any(|x| x.eq_ignore_ascii_case(t.trim()))))
            .cloned()
            .collect()
    }

    pub fn rate_work(&mut self, artwork_id: &str, rating: i32) -> Result<Artwork, CultureError> {
        if !(0..=5).contains(&rating) {
            return Err(CultureError::Validation(format!(
                "Rating must be 0..=5, got {rating}"
            )));
        }
        let art = self
            .artworks
            .iter_mut()
            .find(|a| a.id == artwork_id)
            .ok_or_else(|| CultureError::NotFound(format!("artwork '{artwork_id}'")))?;
        art.rating = rating as u8;
        Ok(art.clone())
    }

    pub fn add_note(&mut self, visit_id: &str, text: &str) -> Result<Visit, CultureError> {
        let clean = text.trim();
        if clean.is_empty() {
            return Err(CultureError::Validation("Note text cannot be empty".into()));
        }
        let visit = self
            .visits
            .iter_mut()
            .find(|v| v.id == visit_id)
            .ok_or_else(|| CultureError::NotFound(format!("visit '{visit_id}'")))?;
        if visit.notes.is_empty() {
            visit.notes = clean.to_string();
        } else {
            visit.notes = format!("{}\n\n{clean}", visit.notes);
        }
        Ok(visit.clone())
    }

    pub fn checklist(&self, exhibition_id: &str) -> Result<ChecklistStatus, CultureError> {
        let ex = self.exhibition(exhibition_id)?;
        let mut total = 0;
        let mut seen = 0;
        let mut remaining = Vec::new();
        for item in self
            .items
            .iter()
            .filter(|i| i.exhibition_id == exhibition_id)
        {
            total += 1;
            if item.seen {
                seen += 1;
            } else if let Ok(a) = self.artwork(&item.artwork_id) {
                remaining.push(format!("{} by {}", a.title, a.creator));
            } else {
                remaining.push(item.artwork_id.clone());
            }
        }
        Ok(ChecklistStatus {
            exhibition_id: ex.id.clone(),
            exhibition_title: ex.title.clone(),
            total,
            seen,
            remaining,
        })
    }

    pub fn mark_seen(
        &mut self,
        exhibition_id: &str,
        artwork_id: &str,
        seen: bool,
    ) -> Result<ChecklistStatus, CultureError> {
        self.exhibition(exhibition_id)?;
        self.artwork(artwork_id)?;
        match self
            .items
            .iter_mut()
            .find(|i| i.exhibition_id == exhibition_id && i.artwork_id == artwork_id)
        {
            Some(item) => item.seen = seen,
            None => self.items.push(ExhibitionItem {
                exhibition_id: exhibition_id.to_string(),
                artwork_id: artwork_id.to_string(),
                seen,
            }),
        }
        self.checklist(exhibition_id)
    }

    pub fn quiz_due(&self, count: usize, today: i64) -> Vec<ReviewCard> {
        pick_due(&self.cards, today, count.max(1))
            .into_iter()
            .cloned()
            .collect()
    }

    pub fn grade_card(
        &mut self,
        card_id: &str,
        grade: u8,
        today: i64,
    ) -> Result<ReviewCard, CultureError> {
        let card = self
            .cards
            .iter_mut()
            .find(|c| c.id == card_id)
            .ok_or_else(|| CultureError::NotFound(format!("card '{card_id}'")))?;
        scheduler::review(card, grade, today)?;
        Ok(card.clone())
    }

    /// Move a floor-map pin. All panel drags go through this command (rule 14).
    pub fn move_pin(
        &mut self,
        artwork_id: &str,
        map_id: Option<&str>,
        x: f32,
        y: f32,
    ) -> Result<Artwork, CultureError> {
        if !x.is_finite() || !y.is_finite() {
            return Err(CultureError::Validation(
                "Pin coordinates must be finite numbers".into(),
            ));
        }
        if !(0.0..=2000.0).contains(&x) || !(0.0..=2000.0).contains(&y) {
            return Err(CultureError::Validation(format!(
                "Pin coordinates must be within 0..=2000, got ({x}, {y})"
            )));
        }
        let art = self
            .artworks
            .iter_mut()
            .find(|a| a.id == artwork_id)
            .ok_or_else(|| CultureError::NotFound(format!("artwork '{artwork_id}'")))?;
        if let Some(m) = map_id {
            let clean = m.trim();
            if !clean.is_empty() {
                art.map_id = clean.to_string();
            }
        }
        art.pin_x = x;
        art.pin_y = y;
        Ok(art.clone())
    }

    pub fn search_works(&self, query: &str) -> Vec<Artwork> {
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        self.artworks
            .iter()
            .filter(|a| {
                a.title.to_ascii_lowercase().contains(&q)
                    || a.creator.to_ascii_lowercase().contains(&q)
            })
            .cloned()
            .collect()
    }

    pub fn stats(&self) -> CultureStats {
        let mut venues_per_kind: BTreeMap<String, usize> = BTreeMap::new();
        for v in &self.venues {
            *venues_per_kind
                .entry(v.kind.as_str().to_string())
                .or_default() += 1;
        }
        let mut artworks_per_kind: BTreeMap<String, usize> = BTreeMap::new();
        for a in &self.artworks {
            *artworks_per_kind
                .entry(a.kind.as_str().to_string())
                .or_default() += 1;
        }
        let mut visits_per_venue: BTreeMap<String, usize> = BTreeMap::new();
        for v in &self.visits {
            let name = self
                .venues
                .iter()
                .find(|x| x.id == v.venue_id)
                .map_or_else(|| v.venue_id.clone(), |x| x.name.clone());
            *visits_per_venue.entry(name).or_default() += 1;
        }
        let rated: Vec<u8> = self
            .visits
            .iter()
            .map(|v| v.rating)
            .filter(|r| *r > 0)
            .collect();
        let average_rating = if rated.is_empty() {
            None
        } else {
            let sum: u32 = rated.iter().map(|r| u32::from(*r)).sum();
            Some(sum as f32 / rated.len() as f32)
        };
        let total_items = self.items.len();
        let seen_items = self.items.iter().filter(|i| i.seen).count();
        let due = self
            .cards
            .iter()
            .filter(|c| is_due(c, self.today_day))
            .count();
        CultureStats {
            venue_count: self.venues.len(),
            artwork_count: self.artworks.len(),
            visit_count: self.visits.len(),
            exhibition_count: self.exhibitions.len(),
            seen_exhibition_items: seen_items,
            total_exhibition_items: total_items,
            venues_per_kind: venues_per_kind.into_iter().collect(),
            artworks_per_kind: artworks_per_kind.into_iter().collect(),
            visits_per_venue: visits_per_venue.into_iter().collect(),
            average_rating,
            cards_due_today: due,
        }
    }

    /// True while any seeded sample visit is still in the ledger.
    pub fn has_sample_visits(&self) -> bool {
        self.visits
            .iter()
            .any(|v| SAMPLE_VISIT_IDS.contains(&v.id.as_str()))
    }

    /// Delete the seeded sample visits and reset all checklist `seen` flags.
    /// Returns `(removed_visits, reset_seen_items)`. Idempotent: a second
    /// call removes nothing.
    pub fn clear_sample_visits(&mut self) -> (usize, usize) {
        let before = self.visits.len();
        self.visits
            .retain(|v| !SAMPLE_VISIT_IDS.contains(&v.id.as_str()));
        let removed = before - self.visits.len();
        let mut reset = 0;
        for item in &mut self.items {
            if item.seen {
                item.seen = false;
                reset += 1;
            }
        }
        (removed, reset)
    }

    /// Backfill seeded venues missing from an older database. Adds nothing
    /// already present; returns the ids that were added.
    pub fn ensure_venues(&mut self) -> Vec<String> {
        let mut added = Vec::new();
        for venue in Self::seed_venues() {
            if !self.venues.iter().any(|v| v.id == venue.id) {
                added.push(venue.id.clone());
                self.venues.push(venue);
            }
        }
        self.sort_all();
        added
    }

    /// Import a `khm-visit-log.json` shaped document (tolerant field names).
    pub fn import_lens_json(&mut self, raw: &str) -> Result<Value, CultureError> {
        let value: Value = serde_json::from_str(raw)
            .map_err(|e| CultureError::Validation(format!("Invalid JSON: {e}")))?;
        let entries: &Vec<Value> = if let Some(arr) = value.as_array() {
            arr
        } else if let Some(obj) = value.as_object() {
            ["visits", "entries", "items", "log", "works"]
                .iter()
                .find_map(|k| obj.get(*k).and_then(Value::as_array))
                .ok_or_else(|| {
                    CultureError::Validation(
                        "Expected a JSON array or an object with one of: visits, entries, items, log, works"
                            .to_string(),
                    )
                })?
        } else {
            return Err(CultureError::Validation(
                "Expected a JSON array or object at the top level".to_string(),
            ));
        };
        let mut venues_added = 0;
        let mut artworks_added = 0;
        let mut visits_added = 0;
        let today = self.today_day;
        for entry in entries {
            let Some(obj) = entry.as_object() else {
                continue;
            };
            let get_str = |keys: &[&str]| -> Option<String> {
                keys.iter().find_map(|k| {
                    obj.get(*k).and_then(|v| {
                        v.as_str()
                            .map(str::to_string)
                            .or_else(|| v.as_i64().map(|n| n.to_string()))
                    })
                })
            };
            let title = get_str(&["title", "artwork", "work", "name", "piece"])
                .unwrap_or_else(|| "Imported visit".to_string());
            let creator = get_str(&["creator", "artist", "composer", "author"]).unwrap_or_default();
            let venue_name = get_str(&["venue", "museum", "hall", "location"])
                .unwrap_or_else(|| "Imported".to_string());
            let notes = get_str(&["notes", "critique", "comment", "remarks"]).unwrap_or_default();
            let rating: i32 = obj
                .get("rating")
                .and_then(Value::as_i64)
                .unwrap_or(0)
                .clamp(0, 5) as i32;
            let day: Option<i64> = obj
                .get("day")
                .and_then(Value::as_i64)
                .or_else(|| get_str(&["date", "day_str"]).and_then(|s| parse_day(&s).ok()));
            let tags: Vec<String> = obj
                .get("tags")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(|s| s.trim().to_ascii_lowercase())
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default();

            let venues_before = self.venues.len();
            let venue_id = self.ensure_venue(&venue_name);
            if self.venues.len() > venues_before {
                venues_added += 1;
            }
            let has_work_title = get_str(&["title", "artwork", "work", "piece"]).is_some();
            let mut artwork_id: Option<String> = None;
            if has_work_title {
                let arts_before = self.artworks.len();
                artwork_id = Some(self.ensure_artwork(&title, &creator, Some(&venue_id), today));
                if self.artworks.len() > arts_before {
                    artworks_added += 1;
                }
            }
            let visit_title = if has_work_title {
                format!("Visit: {title}")
            } else {
                title.clone()
            };
            let mut visit = self.log_visit(&venue_id, day, &visit_title, rating, &notes, tags)?;
            if let Some(aid) = artwork_id {
                if !visit.notes.contains(&aid) {
                    visit.notes = visit.notes.clone();
                }
                let _ = aid;
            }
            let _ = visit;
            visits_added += 1;
        }
        self.sort_all();
        Ok(json!({
            "venues_added": venues_added,
            "artworks_added": artworks_added,
            "visits_added": visits_added,
        }))
    }
}

/// Ids of the visits shipped with a fresh database. They are demo content;
/// the studio marks them with a sample badge until they are cleared.
pub const SAMPLE_VISIT_IDS: &[&str] = &[
    "visit_khm_sunday",
    "visit_beethoven_evening",
    "visit_klimt_morning",
];

/// Compact ledger snapshot prepended to chat system prompts so the model
/// answers from real data. Capped so prompts stay small.
fn ledger_context(engine: &CultureEngine) -> String {
    let mut out = format!(
        "Venues: {} | Works: {} | Visits: {} | Review cards: {} | Today: {}\n",
        engine.venues.len(),
        engine.artworks.len(),
        engine.visits.len(),
        engine.cards.len(),
        format_day(engine.today_day)
    );
    let due = engine.quiz_due(5, engine.today_day);
    if !due.is_empty() {
        let fronts: Vec<String> = due.iter().take(5).map(|c| c.front.clone()).collect();
        out.push_str(&format!("Due quiz cards: {}\n", fronts.join(" | ")));
    }
    let recent: Vec<String> = engine
        .list_visits(None, None)
        .into_iter()
        .take(5)
        .map(|v| format!("{} @ {} ({}/5)", v.title, v.venue_id, v.rating))
        .collect();
    if !recent.is_empty() {
        out.push_str("Recent visits: ");
        out.push_str(&recent.join(" | "));
        out.push('\n');
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "command", content = "params", rename_all = "snake_case")]
pub enum Command {
    Status,
    Stats,
    ListVisits {
        venue: Option<String>,
        tag: Option<String>,
    },
    LogVisit {
        venue_id: String,
        day: Option<i64>,
        title: String,
        rating: i32,
        notes: String,
        tags: Vec<String>,
    },
    RateWork {
        artwork_id: String,
        rating: i32,
    },
    AddNote {
        visit_id: String,
        text: String,
    },
    ChecklistStatus {
        exhibition_id: String,
    },
    MarkSeen {
        exhibition_id: String,
        artwork_id: String,
        seen: bool,
    },
    QuizDue {
        count: usize,
        today: Option<i64>,
    },
    GradeCard {
        card_id: String,
        grade: u8,
        today: Option<i64>,
    },
    ImportLensJson {
        json: String,
    },
    MovePin {
        artwork_id: String,
        map_id: Option<String>,
        x: f32,
        y: f32,
    },
    SearchWorks {
        query: String,
    },
    ListVenues,
    ListExhibitions,
    ExportLedger,
    Chat {
        message: String,
        model: Option<String>,
    },
    LlmStatus,
    ClearSamples,
    EnsureVenues,
}

fn tool_str(args: &Value, key: &str) -> String {
    args.get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn tool_opt_str(args: &Value, key: &str) -> Option<String> {
    args.get(key).and_then(Value::as_str).map(str::to_string)
}

fn tool_i64(args: &Value, key: &str, default: i64) -> i64 {
    args.get(key).and_then(Value::as_i64).unwrap_or(default)
}

impl Command {
    /// Build a command from an MCP tool call or a model tool call. Every
    /// name matches `tools/list`. File imports stay out: they need MCP read
    /// roots, which core never sees.
    pub fn from_tool_call(name: &str, args: &Value) -> Result<Self, String> {
        match name {
            "culture_status" => Ok(Self::Status),
            "culture_stats" => Ok(Self::Stats),
            "list_visits" => Ok(Self::ListVisits {
                venue: tool_opt_str(args, "venue"),
                tag: tool_opt_str(args, "tag"),
            }),
            "log_visit" => Ok(Self::LogVisit {
                venue_id: tool_str(args, "venue_id"),
                day: args.get("day").and_then(Value::as_i64),
                title: tool_str(args, "title"),
                rating: tool_i64(args, "rating", 0) as i32,
                notes: tool_str(args, "notes"),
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
            "rate_work" => Ok(Self::RateWork {
                artwork_id: tool_str(args, "artwork_id"),
                rating: tool_i64(args, "rating", 0) as i32,
            }),
            "add_note" => Ok(Self::AddNote {
                visit_id: tool_str(args, "visit_id"),
                text: tool_str(args, "text"),
            }),
            "checklist_status" => Ok(Self::ChecklistStatus {
                exhibition_id: tool_str(args, "exhibition_id"),
            }),
            "mark_seen" => Ok(Self::MarkSeen {
                exhibition_id: tool_str(args, "exhibition_id"),
                artwork_id: tool_str(args, "artwork_id"),
                seen: args.get("seen").and_then(Value::as_bool).unwrap_or(true),
            }),
            "quiz_due" => Ok(Self::QuizDue {
                count: args.get("count").and_then(Value::as_u64).unwrap_or(5) as usize,
                today: args.get("today").and_then(Value::as_i64),
            }),
            "grade_card" => Ok(Self::GradeCard {
                card_id: tool_str(args, "card_id"),
                grade: args.get("grade").and_then(Value::as_u64).unwrap_or(0) as u8,
                today: args.get("today").and_then(Value::as_i64),
            }),
            "move_pin" => Ok(Self::MovePin {
                artwork_id: tool_str(args, "artwork_id"),
                map_id: tool_opt_str(args, "map_id"),
                x: args.get("x").and_then(Value::as_f64).unwrap_or(0.0) as f32,
                y: args.get("y").and_then(Value::as_f64).unwrap_or(0.0) as f32,
            }),
            "search_works" => Ok(Self::SearchWorks {
                query: tool_str(args, "query"),
            }),
            "list_venues" => Ok(Self::ListVenues),
            "list_exhibitions" => Ok(Self::ListExhibitions),
            "export_ledger" => Ok(Self::ExportLedger),
            "chat" => Ok(Self::Chat {
                message: tool_str(args, "message"),
                model: tool_opt_str(args, "model"),
            }),
            "llm_status" => Ok(Self::LlmStatus),
            "clear_samples" => Ok(Self::ClearSamples),
            "ensure_venues" => Ok(Self::EnsureVenues),
            "import_lenscraft_json" => Err(
                "imports need an MCP read root; ask the human for the file path instead"
                    .to_string(),
            ),
            other => Err(format!("Unknown tool '{other}'")),
        }
    }
    pub fn dispatch(&self, engine: &mut CultureEngine) -> Result<Value, CultureError> {
        match self {
            Self::Status => Ok(json!({
                "app": "culturecraft",
                "version": APP_VERSION,
                "status": "ready",
                "venue_count": engine.venues.len(),
                "artwork_count": engine.artworks.len(),
                "visit_count": engine.visits.len(),
                "today": format_day(engine.today_day),
            })),
            Self::Stats => serde_json::to_value(engine.stats())
                .map_err(|e| CultureError::Serialization(e.to_string())),
            Self::ListVisits { venue, tag } => {
                let visits = engine.list_visits(venue.as_deref(), tag.as_deref());
                serde_json::to_value(visits).map_err(|e| CultureError::Serialization(e.to_string()))
            }
            Self::LogVisit {
                venue_id,
                day,
                title,
                rating,
                notes,
                tags,
            } => {
                let visit =
                    engine.log_visit(venue_id, *day, title, *rating, notes, tags.clone())?;
                serde_json::to_value(visit).map_err(|e| CultureError::Serialization(e.to_string()))
            }
            Self::RateWork { artwork_id, rating } => {
                let art = engine.rate_work(artwork_id, *rating)?;
                serde_json::to_value(art).map_err(|e| CultureError::Serialization(e.to_string()))
            }
            Self::AddNote { visit_id, text } => {
                let visit = engine.add_note(visit_id, text)?;
                serde_json::to_value(visit).map_err(|e| CultureError::Serialization(e.to_string()))
            }
            Self::ChecklistStatus { exhibition_id } => {
                let status = engine.checklist(exhibition_id)?;
                serde_json::to_value(status).map_err(|e| CultureError::Serialization(e.to_string()))
            }
            Self::MarkSeen {
                exhibition_id,
                artwork_id,
                seen,
            } => {
                let status = engine.mark_seen(exhibition_id, artwork_id, *seen)?;
                serde_json::to_value(status).map_err(|e| CultureError::Serialization(e.to_string()))
            }
            Self::QuizDue { count, today } => {
                let day = today.unwrap_or(engine.today_day);
                let cards = engine.quiz_due(*count, day);
                serde_json::to_value(cards).map_err(|e| CultureError::Serialization(e.to_string()))
            }
            Self::GradeCard {
                card_id,
                grade,
                today,
            } => {
                let day = today.unwrap_or(engine.today_day);
                let card = engine.grade_card(card_id, *grade, day)?;
                serde_json::to_value(card).map_err(|e| CultureError::Serialization(e.to_string()))
            }
            Self::ImportLensJson { json } => engine.import_lens_json(json),
            Self::MovePin {
                artwork_id,
                map_id,
                x,
                y,
            } => {
                let art = engine.move_pin(artwork_id, map_id.as_deref(), *x, *y)?;
                serde_json::to_value(art).map_err(|e| CultureError::Serialization(e.to_string()))
            }
            Self::SearchWorks { query } => {
                let works = engine.search_works(query);
                serde_json::to_value(works).map_err(|e| CultureError::Serialization(e.to_string()))
            }
            Self::ListVenues => serde_json::to_value(&engine.venues)
                .map_err(|e| CultureError::Serialization(e.to_string())),
            Self::ListExhibitions => {
                let mut rows = Vec::new();
                for ex in &engine.exhibitions {
                    match engine.checklist(&ex.id) {
                        Ok(status) => rows.push(json!({
                            "exhibition_id": ex.id,
                            "title": ex.title,
                            "venue_id": ex.venue_id,
                            "seen": status.seen,
                            "total": status.total,
                        })),
                        Err(_) => rows.push(json!({
                            "exhibition_id": ex.id,
                            "title": ex.title,
                            "venue_id": ex.venue_id,
                        })),
                    }
                }
                Ok(Value::Array(rows))
            }
            Self::ExportLedger => Ok(json!({
                "app": "culturecraft",
                "version": APP_VERSION,
                "exported_today": format_day(engine.today_day),
                "venues": engine.venues,
                "artworks": engine.artworks,
                "exhibitions": engine.exhibitions,
                "items": engine.items,
                "visits": engine.visits,
                "cards": engine.cards,
            })),
            Self::Chat { message, model } => {
                let cfg = crate::llm::LlmConfig::from_env();
                let wanted = model.as_deref().unwrap_or(&cfg.model).to_string();
                let transport = crate::llm::OllamaHttp::new(&cfg.url)?;
                let resolved = crate::llm::detect_model(&transport, &wanted)?;
                let system = format!(
                    "{}\n\n---\n\n## Role\nYou are CultureCraft's ledger curator. Answer concisely using tools for every fact. Quote venue and artwork ids exactly. Never invent visits, ratings, or grades.\n\n## Ledger context\n{}",
                    crate::llm::SKILL_MD,
                    ledger_context(engine)
                );
                let engine_ref = engine;
                let mut exec = |name: &str, args: &Value| -> Result<String, String> {
                    if name == "chat" {
                        return Err(
                            "nested chat is not allowed; answer from the tool results so far"
                                .to_string(),
                        );
                    }
                    match Self::from_tool_call(name, args) {
                        Ok(cmd) => match cmd.dispatch(&mut *engine_ref) {
                            Ok(val) => Ok(serde_json::to_string_pretty(&val)
                                .unwrap_or_else(|_| "{}".to_string())),
                            Err(e) => Err(e.to_string()),
                        },
                        Err(e) => Err(e),
                    }
                };
                let (answer, rounds) = crate::llm::chat_with_tools(
                    &transport,
                    &resolved,
                    &system,
                    &[],
                    message,
                    &mut exec,
                    8,
                )?;
                Ok(json!({ "model": resolved, "tool_rounds": rounds, "answer": answer }))
            }
            Self::LlmStatus => {
                let cfg = crate::llm::LlmConfig::from_env();
                match crate::llm::OllamaHttp::new(&cfg.url) {
                    Ok(transport) => {
                        let st = crate::llm::status(&transport, &cfg.model);
                        serde_json::to_value(st)
                            .map_err(|e| CultureError::Serialization(e.to_string()))
                    }
                    Err(e) => Ok(json!({
                        "url": cfg.url,
                        "model": cfg.model,
                        "reachable": false,
                        "resident": false,
                        "detail": e.to_string(),
                    })),
                }
            }
            Self::ClearSamples => {
                let (removed_visits, reset_seen_items) = engine.clear_sample_visits();
                Ok(json!({
                    "removed_visits": removed_visits,
                    "reset_seen_items": reset_seen_items,
                    "has_sample_visits": engine.has_sample_visits(),
                }))
            }
            Self::EnsureVenues => {
                let added = engine.ensure_venues();
                Ok(json!({
                    "added_venues": added,
                    "added_count": added.len(),
                    "venue_count": engine.venues.len(),
                }))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeded_engine_holds_nine_venues_and_six_cards() {
        let eng = CultureEngine::seeded(20_000);
        assert_eq!(eng.venues.len(), 9);
        assert_eq!(eng.artworks.len(), 6);
        assert_eq!(eng.cards.len(), 6);
        assert_eq!(eng.visits.len(), 3);
    }

    #[test]
    fn quiz_returns_only_due_cards_overdue_first() {
        let eng = CultureEngine::seeded(20_000);
        let due = eng.quiz_due(10, 20_000);
        assert!(due.iter().all(|c| c.due_day <= 20_000));
        assert_eq!(due.len(), 4);
        let mut last = i64::MIN;
        for c in &due {
            assert!(c.due_day >= last);
            last = c.due_day;
        }
    }

    #[test]
    fn good_grade_moves_due_day_forward() {
        let mut eng = CultureEngine::seeded(20_000);
        let before = eng
            .cards
            .iter()
            .find(|c| c.id == "card_art_bruegel_hunters")
            .map_or(20_000, |c| c.due_day);
        let card = eng
            .grade_card("card_art_bruegel_hunters", 4, 20_000)
            .unwrap_or_else(|_| initial_card("x", "y", "f", "b", 20_000));
        assert!(card.due_day > before);
        assert_eq!(card.last_grade, Some(4));
    }

    #[test]
    fn bad_grade_keeps_card_due() {
        let mut eng = CultureEngine::seeded(20_000);
        let card = eng
            .grade_card("card_art_klimt_kiss", 1, 20_000)
            .unwrap_or_else(|_| initial_card("x", "y", "f", "b", 20_000));
        assert_eq!(card.due_day, 20_000);
        assert_eq!(card.lapses, 1);
    }

    #[test]
    fn invalid_grade_is_rejected() {
        let mut eng = CultureEngine::seeded(20_000);
        assert!(eng.grade_card("card_art_klimt_kiss", 9, 20_000).is_err());
    }

    #[test]
    fn list_exhibitions_reports_seen_progress() {
        let mut eng = CultureEngine::seeded(20_000);
        let val = Command::ListExhibitions
            .dispatch(&mut eng)
            .unwrap_or(Value::Null);
        let rows = val.as_array().map(Vec::len).unwrap_or(0);
        assert!(rows >= 1);
        assert!(val
            .as_array()
            .map(|arr| arr.iter().all(|r| r.get("seen").is_some()))
            .unwrap_or(false));
    }

    #[test]
    fn export_ledger_contains_all_collections() {
        let mut eng = CultureEngine::seeded(20_000);
        let val = Command::ExportLedger
            .dispatch(&mut eng)
            .unwrap_or(Value::Null);
        for key in [
            "venues",
            "artworks",
            "exhibitions",
            "items",
            "visits",
            "cards",
        ] {
            assert!(
                val.get(key).and_then(Value::as_array).is_some(),
                "missing {key}"
            );
        }
    }

    #[test]
    fn from_tool_call_maps_reads_and_rejects_unknown() {
        assert!(matches!(
            Command::from_tool_call("list_venues", &Value::Null),
            Ok(Command::ListVenues)
        ));
        assert!(matches!(
            Command::from_tool_call("quiz_due", &json!({ "count": 3 })),
            Ok(Command::QuizDue { .. })
        ));
        assert!(Command::from_tool_call("nope", &Value::Null).is_err());
        assert!(Command::from_tool_call("import_lenscraft_json", &Value::Null).is_err());
    }

    #[test]
    fn ensure_venues_backfills_old_database_once() {
        let mut eng = CultureEngine::seeded(20_000);
        eng.venues.retain(|v| {
            ["khm", "albertina", "belvedere", "musikverein", "staatsoper"].contains(&v.id.as_str())
        });
        assert_eq!(eng.venues.len(), 5);
        let val = Command::EnsureVenues
            .dispatch(&mut eng)
            .unwrap_or(Value::Null);
        assert_eq!(val.get("added_count").and_then(Value::as_u64), Some(4));
        assert_eq!(eng.venues.len(), 9);
        let again = Command::EnsureVenues
            .dispatch(&mut eng)
            .unwrap_or(Value::Null);
        assert_eq!(again.get("added_count").and_then(Value::as_u64), Some(0));
    }

    #[test]
    fn clear_samples_removes_seed_visits_once() {
        let mut eng = CultureEngine::seeded(20_000);
        assert!(eng.has_sample_visits());
        let val = Command::ClearSamples
            .dispatch(&mut eng)
            .unwrap_or(Value::Null);
        assert_eq!(val.get("removed_visits").and_then(Value::as_u64), Some(3));
        assert!(!eng.has_sample_visits());
        assert!(eng.items.iter().all(|i| !i.seen));
        let again = Command::ClearSamples
            .dispatch(&mut eng)
            .unwrap_or(Value::Null);
        assert_eq!(again.get("removed_visits").and_then(Value::as_u64), Some(0));
    }

    #[test]
    fn sqlite_roundtrip_persists_visits_and_cards() {
        let mut path = std::env::temp_dir();
        path.push(format!("culturecraft_test_{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);

        let mut eng = CultureEngine::seeded(20_000);
        assert!(Command::LogVisit {
            venue_id: "khm".into(),
            day: Some(20_001),
            title: "Evening lecture".into(),
            rating: 4,
            notes: "Notes on restoration.".into(),
            tags: vec!["lecture".into()],
        }
        .dispatch(&mut eng)
        .is_ok());
        assert!(eng.save_db(&path).is_ok());

        let loaded = load_from_db(&path).ok().flatten();
        let _ = std::fs::remove_file(&path);
        assert!(loaded.is_some());
        if let Some(found) = loaded {
            assert_eq!(found.visits.len(), 4);
            assert_eq!(found.cards.len(), 6);
        }
    }
}
