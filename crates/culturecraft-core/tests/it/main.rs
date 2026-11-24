//! Integration suite for CultureCraft L1 core (single test binary).

use culturecraft_core::{format_day, is_valid_qid, parse_day, pick_due, Command, CultureEngine};

const TODAY: i64 = 20_000;

#[test]
fn scheduler_orders_overdue_first() {
    let eng = CultureEngine::seeded(TODAY);
    let due = pick_due(&eng.cards, TODAY, 10);
    assert!(!due.is_empty());
    assert!(due.iter().all(|c| c.due_day <= TODAY));
    let mut last = i64::MIN;
    for c in &due {
        assert!(c.due_day >= last);
        last = c.due_day;
    }
}

#[test]
fn grade_updates_move_due_day_forward() {
    let mut eng = CultureEngine::seeded(TODAY);
    let before = eng
        .cards
        .iter()
        .find(|c| c.id == "card_art_bruegel_hunters")
        .map_or(TODAY, |c| c.due_day);
    let graded = eng.grade_card("card_art_bruegel_hunters", 4, TODAY);
    assert!(graded.is_ok());
    if let Ok(card) = graded {
        assert!(card.due_day > before);
        assert_eq!(card.last_grade, Some(4));
    }
}

#[test]
fn quiz_picker_returns_only_due_cards() {
    let eng = CultureEngine::seeded(TODAY);
    let due = eng.quiz_due(2, TODAY);
    assert_eq!(due.len(), 2);
    assert!(due.iter().all(|c| c.due_day <= TODAY));
    let future = eng.quiz_due(10, TODAY - 100);
    assert!(future.is_empty());
}

#[test]
fn import_parses_sample_lenscraft_json() {
    let mut eng = CultureEngine::seeded(TODAY);
    let raw = r#"{
        "visits": [
            {"title": "Hunters in the Snow", "artist": "Pieter Bruegel the Elder",
             "venue": "Kunsthistorisches Museum", "date": "2026-03-14",
             "rating": 5, "notes": "Winter light study.", "tags": ["paintings"]},
            {"title": "Symphony No. 5", "composer": "Ludwig van Beethoven",
             "venue": "Musikverein", "date": "2026-03-20", "rating": 4}
        ]
    }"#;
    let imported = eng.import_lens_json(raw);
    assert!(imported.is_ok());
    if let Ok(out) = imported {
        assert_eq!(out["visits_added"], 2);
    }
    assert_eq!(eng.visits.len(), 5);
}

#[test]
fn import_rejects_garbage_shape() {
    let mut eng = CultureEngine::seeded(TODAY);
    assert!(eng.import_lens_json(r#"{"hello": 1}"#).is_err());
    assert!(eng.import_lens_json("not json").is_err());
}

#[test]
fn checklist_counts_seen_vs_total() {
    let eng = CultureEngine::seeded(TODAY);
    let status = eng.checklist("ex_winter_gallery");
    assert!(status.is_ok());
    if let Ok(found) = status {
        assert_eq!(found.total, 2);
        assert_eq!(found.seen, 1);
        assert_eq!(found.remaining.len(), 1);
    }
}

#[test]
fn qid_format_and_day_roundtrip() {
    assert!(is_valid_qid("Q125380"));
    assert!(!is_valid_qid("125380"));
    assert!(!is_valid_qid("Q"));
    let parsed = parse_day("2026-03-14");
    assert!(parsed.is_ok());
    if let Ok(day) = parsed {
        assert_eq!(format_day(day), "2026-03-14");
    }
    assert!(parse_day("14.03.2026").is_err());
}

#[test]
fn log_visit_and_rate_work_commands() {
    let mut eng = CultureEngine::seeded(TODAY);
    let visit = Command::LogVisit {
        venue_id: "khm".into(),
        day: Some(TODAY),
        title: "Study morning".into(),
        rating: 5,
        notes: "Quiet galleries.".into(),
        tags: vec!["study".into()],
    }
    .dispatch(&mut eng);
    assert!(visit.is_ok());
    if let Ok(val) = visit {
        assert_eq!(val["title"], "Study morning");
    }
    let rated = Command::RateWork {
        artwork_id: "art_klimt_kiss".into(),
        rating: 5,
    }
    .dispatch(&mut eng);
    assert!(rated.is_ok());
    if let Ok(val) = rated {
        assert_eq!(val["rating"], 5);
    }
}
