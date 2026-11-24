//! Deterministic FSRS-inspired spaced-repetition scheduler.
//!
//! No wall clock and no network: every function takes the day explicitly, so
//! quizzes and reviews are fully reproducible in tests.

use crate::error::CultureError;
use crate::model::ReviewCard;

pub const MIN_DIFFICULTY: f32 = 1.0;
pub const MAX_DIFFICULTY: f32 = 10.0;

/// Build the first review card for a catalog entry.
pub fn initial_card(
    card_id: &str,
    artwork_id: &str,
    front: &str,
    back: &str,
    today: i64,
) -> ReviewCard {
    ReviewCard {
        id: card_id.to_string(),
        artwork_id: artwork_id.to_string(),
        front: front.to_string(),
        back: back.to_string(),
        stability: 1.0,
        difficulty: 5.0,
        due_day: today,
        reps: 0,
        lapses: 0,
        last_grade: None,
    }
}

/// Record a grade (`1..=4`: 1 blackout, 2 hesitant, 3 recalled, 4 instant)
/// and move the due day forward deterministically.
pub fn review(card: &mut ReviewCard, grade: u8, today: i64) -> Result<i64, CultureError> {
    if !(1..=4).contains(&grade) {
        return Err(CultureError::Validation(format!(
            "Grade must be 1, 2, 3, or 4, got {grade}"
        )));
    }
    let difficulty_delta: f32 = match grade {
        1 => 1.5,
        2 => 0.5,
        3 => -0.5,
        _ => -1.0,
    };
    card.difficulty = (card.difficulty + difficulty_delta).clamp(MIN_DIFFICULTY, MAX_DIFFICULTY);

    let interval: i64 = match grade {
        1 => {
            card.stability = (card.stability * 0.35).max(0.5);
            0
        }
        2 => {
            card.stability = (card.stability * 0.5).max(0.6);
            1
        }
        _ => {
            let ease = (11.0 - card.difficulty) / 10.0;
            let growth = 1.0 + 0.3 * f32::from(grade - 2) * ease + 0.2;
            card.stability = (card.stability * growth + 0.5).min(3650.0);
            card.stability.round() as i64
        }
    };
    card.reps += 1;
    if grade < 3 {
        card.lapses += 1;
    }
    card.last_grade = Some(grade);
    card.due_day = today + interval.max(0);
    Ok(card.due_day)
}

/// True when a card should be shown on `today`.
pub fn is_due(card: &ReviewCard, today: i64) -> bool {
    card.due_day <= today
}

/// Pick up to `count` due cards: most overdue first, then least stable.
pub fn pick_due(cards: &[ReviewCard], today: i64, count: usize) -> Vec<&ReviewCard> {
    let mut due: Vec<&ReviewCard> = cards.iter().filter(|c| is_due(c, today)).collect();
    due.sort_by(|a, b| {
        a.due_day.cmp(&b.due_day).then(
            a.stability
                .partial_cmp(&b.stability)
                .unwrap_or(core::cmp::Ordering::Equal),
        )
    });
    due.truncate(count);
    due
}
