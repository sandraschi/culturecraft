//! Built-in documentation pages for the CultureCraft studio.

pub const HELP_TABS_EN: &[(&str, &str)] = &[
    (
        "Get Started",
        "CultureCraft is your personal museum, opera, exhibition, and reading grand ledger for Vienna. \
        Log visits with ratings and critique notes, track exhibition checklists, pin works on floor maps, \
        and run a 2-minute daily quiz drawn from your own visits. Data lives in a local SQLite file.",
    ),
    (
        "Timeline",
        "The timeline lists every logged visit, newest first, with venue, day, rating, notes, and tags. \
        Filter by venue or tag. The log form records a new visit; rating 0 means unrated.",
    ),
    (
        "Collection",
        "Search the catalog by title or creator. Rate works 0 to 5. Floor-map pins live on named maps \
        such as khm:floor1; every pin move goes through the MovePin command so the automation interface \
        can do everything the panel does.",
    ),
    (
        "Checklists & Quiz",
        "Each exhibition tracks seen works against its total. The daily quiz picks due review cards, \
        most overdue first. Grade 1 (forgotten) to 4 (instant); good grades push the next review forward, \
        poor grades bring it back soon.",
    ),
    (
        "CLI & MCP",
        "The companion binary culturecraft-mcp offers the same operations as a CLI and as an MCP \
        2026-07-28 stdio server. The MCP server only starts with --automation-read-root and \
        --automation-write-root, and refuses file access outside those roots.",
    ),
    (
        "Technical Info",
        "Three tiers: L1 culturecraft-core (SQLite catalog, scheduler), L2 culturecraft-mcp (CLI plus \
        MCP server), L3 this studio. All panel changes run through Command::dispatch.",
    ),
    (
        "Skills",
        "The culture-ledger skill teaches assistants the tool surface: 10 read-only tools, 8 mutations, \
        plus the plan-museum-day, daily-quiz-session, and import-review workflows. The Assistant chat loads \
        it as the system prompt base; pick a personality (Curator, Quiz Master, Critic, Custom) to layer a \
        role on top. Source: crates/culturecraft-core/skills/culture-ledger/SKILL.md.",
    ),
];

pub const HELP_TABS_DE: &[(&str, &str)] = &[
    (
        "Start",
        "CultureCraft ist Ihr persoenliches Museums-, Opern- und Ausstellungs-Journal fuer Wien. \
        Besuche mit Wertung und Notizen erfassen, Checklisten pflegen, Werke auf Saalplaenen markieren \
        und ein 2-Minuten-Tagesquiz aus den eigenen Besuchen starten. Alle Daten liegen lokal in SQLite.",
    ),
    (
        "Chronik",
        "Die Chronik listet alle Besuche, neueste zuerst, mit Haus, Datum, Wertung, Notizen und Tags. \
        Nach Haus oder Tag filtern. Wertung 0 bedeutet unbewertet.",
    ),
    (
        "Sammlung",
        "Katalog nach Titel oder Urheber durchsuchen, Werke 0 bis 5 bewerten. Saalplan-Pins liegen auf \
        benannten Plaenen wie khm:floor1; jede Verschiebung laeuft ueber das MovePin-Kommando.",
    ),
    (
        "Checklisten & Quiz",
        "Jede Ausstellung zaehlt gesehene Werke gegen die Gesamtzahl. Das Tagesquiz waehlt faellige \
        Karten, ueberfaelligste zuerst. Noten 1 (vergessen) bis 4 (sofort gewusst).",
    ),
    (
        "CLI & MCP",
        "Das Begleitprogramm culturecraft-mcp bietet dieselben Funktionen als CLI und als \
        MCP-2026-07-28-Stdio-Server. Der Server startet nur mit --automation-read-root und \
        --automation-write-root.",
    ),
    (
        "Technik",
        "Drei Ebenen: L1 culturecraft-core (SQLite-Katalog, Lernplaner), L2 culturecraft-mcp \
        (CLI plus MCP-Server), L3 dieses Studio. Alle Aenderungen laufen ueber Command::dispatch.",
    ),
    (
        "Fertigkeiten",
        "Der culture-ledger-Skill erklaert Assistenten die Werkzeugoberflaeche: 10 Lese-Werkzeuge, \
        8 Aenderungen plus die Ablaeufe Museums-Tag planen, Tagesquiz und Import-Pruefung. Der Assistent-Chat \
        laedt ihn als Systemprompt; eine Rolle (Kurator, Quizmaster, Kritiker, Eigene) legt den Ton fest. \
        Quelle: crates/culturecraft-core/skills/culture-ledger/SKILL.md.",
    ),
];
