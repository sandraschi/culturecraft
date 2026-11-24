//! Domain models for the CultureCraft personal museum ledger.
//!
//! A day is stored as a count of days since the civil epoch used by
//! `chrono::NaiveDate::num_days_from_ce` (Gregorian proleptic). All date
//! parsing goes through `chrono`; no hand-rolled calendar math.

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::error::CultureError;

pub const THIS_YEAR: i32 = 2026;

/// Parse a `YYYY-MM-DD` date string into a day count.
pub fn parse_day(raw: &str) -> Result<i64, CultureError> {
    let trimmed = raw.trim();
    NaiveDate::parse_from_str(trimmed, "%Y-%m-%d").map_or_else(
        |_| {
            Err(CultureError::Validation(format!(
                "Expected a YYYY-MM-DD date, got '{trimmed}'"
            )))
        },
        |d| Ok(i64::from(d.num_days_from_ce())),
    )
}

/// Format a day count back into `YYYY-MM-DD` for display.
pub fn format_day(day: i64) -> String {
    NaiveDate::from_num_days_from_ce_opt(day.clamp(1, 9_999_999) as i32).map_or_else(
        || format!("day:{day}"),
        |d| d.format("%Y-%m-%d").to_string(),
    )
}

/// A venue kind. Describes the building in our own plain words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VenueKind {
    Museum,
    ConcertHall,
    OperaHouse,
    Gallery,
    Other,
}

impl VenueKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Museum => "museum",
            Self::ConcertHall => "concert_hall",
            Self::OperaHouse => "opera_house",
            Self::Gallery => "gallery",
            Self::Other => "other",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "museum" => Some(Self::Museum),
            "concert_hall" | "concerthall" | "hall" => Some(Self::ConcertHall),
            "opera_house" | "operahouse" | "opera" => Some(Self::OperaHouse),
            "gallery" => Some(Self::Gallery),
            "other" | "" => Some(Self::Other),
            _ => None,
        }
    }
}

/// What sort of catalog entry an artwork is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkKind {
    Painting,
    Sculpture,
    Print,
    Composition,
    Performance,
    Other,
}

impl WorkKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Painting => "painting",
            Self::Sculpture => "sculpture",
            Self::Print => "print",
            Self::Composition => "composition",
            Self::Performance => "performance",
            Self::Other => "other",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "painting" | "paint" => Some(Self::Painting),
            "sculpture" => Some(Self::Sculpture),
            "print" | "drawing" => Some(Self::Print),
            "composition" | "music" | "symphony" | "opera_work" => Some(Self::Composition),
            "performance" | "concert" | "staging" => Some(Self::Performance),
            "other" | "" => Some(Self::Other),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Venue {
    pub id: String,
    pub name: String,
    pub kind: VenueKind,
    pub city: String,
    pub district: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Artwork {
    pub id: String,
    pub title: String,
    pub creator: String,
    pub kind: WorkKind,
    pub venue_id: Option<String>,
    /// External knowledge-base link id (for example a Wikidata `Q...` id).
    pub qid: Option<String>,
    pub year: Option<i32>,
    /// Floor-map identifier inside the venue (for example `khm:floor1`).
    pub map_id: String,
    pub pin_x: f32,
    pub pin_y: f32,
    /// Personal rating, `0` means unrated, otherwise 1..=5.
    pub rating: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Exhibition {
    pub id: String,
    pub title: String,
    pub venue_id: String,
    pub start_day: i64,
    pub end_day: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExhibitionItem {
    pub exhibition_id: String,
    pub artwork_id: String,
    pub seen: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Visit {
    pub id: String,
    pub venue_id: String,
    pub day: i64,
    pub title: String,
    /// Personal rating 0..=5 (`0` means unrated).
    pub rating: u8,
    pub notes: String,
    pub tags: Vec<String>,
}

/// A spaced-repetition prompt generated from one catalog entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewCard {
    pub id: String,
    pub artwork_id: String,
    pub front: String,
    pub back: String,
    pub stability: f32,
    pub difficulty: f32,
    pub due_day: i64,
    pub reps: u32,
    pub lapses: u32,
    pub last_grade: Option<u8>,
}

/// True when `qid` looks like a `Q` + digits external link id.
pub fn is_valid_qid(qid: &str) -> bool {
    let t = qid.trim();
    t.len() > 1 && t.starts_with('Q') && t[1..].chars().all(|c| c.is_ascii_digit())
}

/// Clamp a personal rating into 0..=5.
pub fn clamp_rating(rating: i32) -> u8 {
    rating.clamp(0, 5) as u8
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChecklistStatus {
    pub exhibition_id: String,
    pub exhibition_title: String,
    pub total: usize,
    pub seen: usize,
    pub remaining: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CultureStats {
    pub venue_count: usize,
    pub artwork_count: usize,
    pub visit_count: usize,
    pub exhibition_count: usize,
    pub seen_exhibition_items: usize,
    pub total_exhibition_items: usize,
    pub venues_per_kind: Vec<(String, usize)>,
    pub artworks_per_kind: Vec<(String, usize)>,
    pub visits_per_venue: Vec<(String, usize)>,
    pub average_rating: Option<f32>,
    pub cards_due_today: usize,
}
