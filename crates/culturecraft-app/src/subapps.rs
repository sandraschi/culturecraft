//! Hierarchical `SubApp` sidebar registry for CultureCraft's 6 workbenches.

use crate::app::{AppLocale, Page};

#[derive(Debug, Clone, Copy)]
pub struct SubPage {
    pub page: Page,
    pub sub: usize,
    pub en: &'static str,
    pub de: &'static str,
}

impl SubPage {
    pub fn label(self, locale: AppLocale) -> &'static str {
        match locale {
            AppLocale::En => self.en,
            AppLocale::De => self.de,
        }
    }
}

pub trait SubApp: Sync {
    fn id(&self) -> &'static str;
    fn title(&self, locale: AppLocale) -> &'static str;
    fn subpages(&self) -> &'static [SubPage];
}

struct CraftWorkbench {
    id: &'static str,
    en: &'static str,
    de: &'static str,
    subpages: &'static [SubPage],
}

impl SubApp for CraftWorkbench {
    fn id(&self) -> &'static str {
        self.id
    }

    fn title(&self, locale: AppLocale) -> &'static str {
        match locale {
            AppLocale::En => self.en,
            AppLocale::De => self.de,
        }
    }

    fn subpages(&self) -> &'static [SubPage] {
        self.subpages
    }
}

const TIMELINE_SUBS: &[SubPage] = &[
    SubPage {
        page: Page::Timeline,
        sub: 0,
        en: "Visit Timeline",
        de: "Besuchs-Chronik",
    },
    SubPage {
        page: Page::Timeline,
        sub: 1,
        en: "Log a Visit",
        de: "Besuch eintragen",
    },
];

const COLLECTION_SUBS: &[SubPage] = &[
    SubPage {
        page: Page::Collection,
        sub: 0,
        en: "Catalog Search",
        de: "Katalogsuche",
    },
    SubPage {
        page: Page::Collection,
        sub: 1,
        en: "Floor-Map Pins",
        de: "Saalplan-Pins",
    },
];

const CHECKLIST_SUBS: &[SubPage] = &[
    SubPage {
        page: Page::Checklists,
        sub: 0,
        en: "Exhibition Checklists",
        de: "Ausstellungs-Checklisten",
    },
    SubPage {
        page: Page::Checklists,
        sub: 1,
        en: "Seen Overview",
        de: "Gesehen-Ueberblick",
    },
];

const QUIZ_SUBS: &[SubPage] = &[
    SubPage {
        page: Page::Quiz,
        sub: 0,
        en: "2-Minute Daily Quiz",
        de: "2-Minuten-Tagesquiz",
    },
    SubPage {
        page: Page::Quiz,
        sub: 1,
        en: "Review Grades",
        de: "Wiederholungs-Noten",
    },
];

const NOTES_SUBS: &[SubPage] = &[
    SubPage {
        page: Page::Notes,
        sub: 0,
        en: "Critique Notes",
        de: "Kritik-Notizen",
    },
    SubPage {
        page: Page::Notes,
        sub: 1,
        en: "Import Visit Log",
        de: "Besuchsprotokoll importieren",
    },
];

const ASSISTANT_SUBS: &[SubPage] = &[
    SubPage {
        page: Page::Chat,
        sub: 0,
        en: "Chat",
        de: "Chat",
    },
    SubPage {
        page: Page::Help,
        sub: 0,
        en: "Help (F1)",
        de: "Hilfe (F1)",
    },
];

static WORKBENCHES: [CraftWorkbench; 6] = [
    CraftWorkbench {
        id: "timeline",
        en: "1. Visit Timeline",
        de: "1. Besuchs-Chronik",
        subpages: TIMELINE_SUBS,
    },
    CraftWorkbench {
        id: "collection",
        en: "2. Collection Browser",
        de: "2. Sammlungs-Browser",
        subpages: COLLECTION_SUBS,
    },
    CraftWorkbench {
        id: "checklists",
        en: "3. Exhibition Checklists",
        de: "3. Ausstellungs-Checklisten",
        subpages: CHECKLIST_SUBS,
    },
    CraftWorkbench {
        id: "quiz",
        en: "4. Daily Quiz",
        de: "4. Tagesquiz",
        subpages: QUIZ_SUBS,
    },
    CraftWorkbench {
        id: "notes",
        en: "5. Notes & Import",
        de: "5. Notizen & Import",
        subpages: NOTES_SUBS,
    },
    CraftWorkbench {
        id: "assistant",
        en: "6. Assistant & Help",
        de: "6. Assistent & Hilfe",
        subpages: ASSISTANT_SUBS,
    },
];

pub fn registry() -> Vec<&'static dyn SubApp> {
    WORKBENCHES.iter().map(|w| w as &dyn SubApp).collect()
}
