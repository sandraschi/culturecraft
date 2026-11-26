# CultureCraft

**Personal museum, opera, exhibition, and reading grand ledger for Vienna** (`L1 culturecraft-core` + `L2 culturecraft-mcp` + `L3 culturecraft-app`).

## Overview

CultureCraft keeps one local ledger of your cultural life: venues (KHM, Albertina, Belvedere, Musikverein, Konzerthaus, Stadthalle, Vienna State Opera, Volksoper, Theater an der Wien), catalog works with external QID links, exhibitions with seen-vs-total checklists, visits with ratings and critique notes, personal tags, floor-map pins, and a spaced-repetition daily quiz drawn from your own visits.

Six workbenches in one studio:

1. **Visit Timeline** -- every visit newest-first, filtered by venue or tag; log form with rating and notes.
2. **Collection Browser** -- catalog search by title or creator, work ratings, floor-map pin moves.
3. **Exhibition Checklists** -- seen-vs-total progress per exhibition, mark items seen.
4. **Daily Quiz** -- 2-minute quiz of due review cards, grade 1-4, deterministic rescheduling.
5. **Notes & Import** -- append critique notes, import `khm-visit-log.json` shaped files.
6. **Assistant & Help** -- agentic local-first chat (skill-based personalities, LLM settings, background answers) and 7-tab documentation.

## Feature Matrix

| Capability | Status | Crate / Module |
|---|---|---|
| SQLite cultural catalog (venues, works with QID links, exhibitions, visits, tags) | `Implemented` | `culturecraft-core` |
| Exhibition checklists (seen works vs total per exhibition) | `Implemented` | `culturecraft-core` |
| Floor-map pins (map id + x/y per work, moved via command) | `Implemented` | `culturecraft-core`, `culturecraft-app` |
| Spaced-repetition scheduler (stability/difficulty, grades 1-4, deterministic) | `Implemented` | `culturecraft-core::scheduler` |
| 2-minute daily quiz (due cards only, overdue first) | `Implemented` | `culturecraft-core`, `culturecraft-app` |
| Visit ratings + critique notes + personal tags | `Implemented` | `culturecraft-core` |
| Visit-log JSON import (`khm-visit-log.json` shaped files) | `Implemented` | `culturecraft-core` |
| Stats (counts per venue/work kind, seen totals) | `Implemented` | `culturecraft-core` |
| CLI + MCP `2026-07-28` stdio server (`20` tools, automation roots enforced) | `Implemented` | `culturecraft-mcp` |
| Local-first LLM backend (Ollama transport, resident-first model, typed errors) | `Implemented` | `culturecraft-core::llm` |
| Agentic chat (tool loop, 4 personalities, persisted history) + `culture-ledger` skill | `Implemented` | `culturecraft-core`, `culturecraft-app`, `culturecraft-mcp` |
| Sample-data declaration (badge, clear button, `clear-samples`) + `ensure-venues` backfill | `Implemented` | `culturecraft-core`, `culturecraft-app`, `culturecraft-mcp` |
| Native `eframe`/`egui` 0.37 studio (6 workbenches, dark/light, zoom, skins) | `Implemented` | `culturecraft-app` |

## Quick Start

```powershell
# Launch desktop studio
.\start.ps1

# Run headless smoke test
.\start.ps1 -Smoke

# Run CLI commands
cargo run -p culturecraft-mcp -- status
cargo run -p culturecraft-mcp -- stats
cargo run -p culturecraft-mcp -- quiz-due --count 5
cargo run -p culturecraft-mcp -- checklist --exhibition ex_winter_gallery

# Run MCP 2026-07-28 stdio server (both roots required)
cargo run -p culturecraft-mcp -- mcp --automation-read-root C:\data\in --automation-write-root C:\data\out
```

## License

Dual-licensed under `MIT OR Apache-2.0`.
