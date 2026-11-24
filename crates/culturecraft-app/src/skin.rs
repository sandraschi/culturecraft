//! Skin tokens for the CultureCraft studio.
//!
//! All colours used by panels come from here (one palette per theme), so
//! every theme applies and the floor contrast check stays green. Accent
//! colours are chosen for 4.5:1 body contrast on their backgrounds.

use eframe::egui::Color32;

#[derive(Debug, Clone, Copy)]
pub struct Skin {
    /// Main window background.
    pub bg: Color32,
    /// Sidebar / top-menu fill.
    pub panel: Color32,
    /// Card / group fill for visits, works, quiz cards.
    pub card: Color32,
    /// Body text.
    pub ink: Color32,
    /// Secondary metadata text.
    pub muted: Color32,
    /// Headings, links, highlights.
    pub accent: Color32,
    /// Text drawn on top of the accent (badges, progress).
    pub accent_ink: Color32,
    /// Success / seen states.
    pub good: Color32,
    /// Warnings / due states.
    pub warn: Color32,
}

/// Museum-ledger dark skin: deep navy rooms, warm paper text, gallery gold.
pub fn dark() -> Skin {
    Skin {
        bg: Color32::from_rgb(9, 14, 26),
        panel: Color32::from_rgb(15, 23, 42),
        card: Color32::from_rgb(23, 33, 56),
        ink: Color32::from_rgb(241, 245, 249),
        muted: Color32::from_rgb(148, 163, 184),
        accent: Color32::from_rgb(232, 180, 74),
        accent_ink: Color32::from_rgb(15, 23, 42),
        good: Color32::from_rgb(52, 211, 153),
        warn: Color32::from_rgb(251, 146, 60),
    }
}

/// Museum-ledger light skin: gallery paper, ink text, burgundy accents.
pub fn light() -> Skin {
    Skin {
        bg: Color32::from_rgb(250, 247, 240),
        panel: Color32::from_rgb(241, 234, 217),
        card: Color32::from_rgb(255, 253, 248),
        ink: Color32::from_rgb(28, 25, 23),
        muted: Color32::from_rgb(87, 83, 78),
        accent: Color32::from_rgb(156, 42, 42),
        accent_ink: Color32::from_rgb(255, 253, 248),
        good: Color32::from_rgb(4, 120, 87),
        warn: Color32::from_rgb(194, 65, 12),
    }
}

/// Pick the active skin for the current theme toggle.
pub fn current(dark_mode: bool) -> Skin {
    if dark_mode {
        dark()
    } else {
        light()
    }
}

/// Font-safe rating label, e.g. 3 -> "rating 3/5".
/// (Uses plain ASCII: the headless test font has no star glyphs.)
pub fn rating_label(rating: u8) -> String {
    format!("rating {}/5", rating.min(5))
}
