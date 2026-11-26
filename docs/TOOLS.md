# CultureCraft Tools Reference

All 20 tools exist in three places with the same semantics: the `Command`
command bus (L1 core), the CLI (`culturecraft-mcp <command>`), and the MCP
2026-07-28 stdio server (`tools/call`). Every panel in the studio calls the
same bus via `Command::dispatch`, so the automation interface can do
everything the GUI can.

A fresh database ships with 3 sample visits and 2 checklist ticks as demo
content, badged in the studio Timeline. `clear-samples` (or the Clear sample
data button) deletes them and resets the ticks.

Database: `%LOCALAPPDATA%\culturecraft\culturecraft.db` by default,
`--db <PATH>` overrides it. In MCP mode the database lives under
`--automation-write-root` and every file read must lie inside
`--automation-read-root` (the server refuses to start without exactly one of
each).

## Read-only

| CLI | MCP tool | What it returns |
|-----|----------|-----------------|
| `status` | `culture_status` | Engine status, catalog counts, current ledger day |
| `stats` | `culture_stats` | Counts per venue and work kind, seen exhibition totals, average rating |
| `list-visits [--venue ID] [--tag TAG]` | `list_visits` | Visits newest-first, optionally filtered |
| `checklist --exhibition ID` | `checklist_status` | Seen-vs-total progress plus the remaining work titles |
| `quiz-due [--count N] [--day D]` | `quiz_due` | Due review cards, most overdue first |
| `search --query TEXT` | `search_works` | Catalog works matching title or creator |
| `list-venues` | `list_venues` | All venues (museums, concert halls, opera houses) |
| `list-exhibitions` | `list_exhibitions` | All exhibitions with seen-vs-total progress |
| `export` | `export_ledger` | Whole ledger (venues, works, exhibitions, visits, cards) as one JSON document |
| `llm-status` | `llm_status` | Ollama probe: reachable, version, resolved model, resident or cold |

## Mutations (all persist to SQLite and return the updated object)

| CLI | MCP tool | Notes |
|-----|----------|-------|
| `log-visit --venue ID --title T [--day D] [--rating 0-5] [--notes N] [--tags a,b]` | `log_visit` | Rating `0` = unrated/planned |
| `rate-work --artwork ID --rating 0-5` | `rate_work` | `0` clears the rating |
| `add-note --visit ID --text T` | `add_note` | Appends a critique note to a visit |
| `mark-seen --exhibition ID --artwork ID [--seen true/false]` | `mark_seen` | Ticks an exhibition checklist item |
| `grade-card --card ID --grade 1-4 [--day D]` | `grade_card` | `1` forgotten … `4` instant; reschedules the card |
| `import-lens --path FILE` | `import_lenscraft_json` | Imports `khm-visit-log.json` shaped files (array, or object with `visits`/`entries`/`items`/`log`/`works`); MCP path must be inside the read root |
| `move-pin --artwork ID --x F --y F [--map ID]` | `move_pin` | Moves a floor-map pin; x/y within 0-2000 |
| `chat --message T [--model M]` | `chat` | Asks the local Ollama model with ledger context; resolves the model resident-first and reports which model and how many tool rounds it used |
| `clear-samples` | `clear_samples` | Deletes the seeded sample visits and resets checklist `seen` flags (idempotent) |
| `ensure-venues` | `ensure_venues` | Backfills seeded venues missing from an older database (idempotent) |

## Skill

`crates/culturecraft-core/skills/culture-ledger/SKILL.md` is the skill-first
system prompt base: tool categories, methodology, configuration. The studio
Assistant loads it under every personality; MCP clients get the same
workflows as `prompts/list` entries (`plan-museum-day`, `daily-quiz-session`,
`import-review`). See `docs/CONFIGURATION.md` for the Ollama settings.

## Examples

```powershell
culturecraft-mcp status
culturecraft-mcp list-venues
culturecraft-mcp list-exhibitions
culturecraft-mcp log-visit --venue khm --title "Sunday at the KHM" --rating 5 --notes "..." --tags paintings,bruegel
culturecraft-mcp list-visits --tag paintings
culturecraft-mcp rate-work --artwork art_klimt_kiss --rating 5
culturecraft-mcp add-note --visit visit_khm_sunday --text "Revisited the gold-ground room."
culturecraft-mcp checklist --exhibition ex_winter_gallery
culturecraft-mcp mark-seen --exhibition ex_winter_gallery --artwork art_vermeer_studio --seen true
culturecraft-mcp quiz-due --count 5
culturecraft-mcp grade-card --card card_art_klimt_kiss --grade 4
culturecraft-mcp import-lens --path C:\data\in\khm-visit-log.json
culturecraft-mcp move-pin --artwork art_klimt_kiss --x 210 --y 110 --map belvedere:upper
culturecraft-mcp search --query klimt
culturecraft-mcp export
culturecraft-mcp llm-status
culturecraft-mcp chat --message "What venues do I have?"
culturecraft-mcp clear-samples
culturecraft-mcp ensure-venues
```

MCP server (both flags required):

```powershell
culturecraft-mcp mcp --automation-read-root C:\data\in --automation-write-root C:\data\out
```

## AI workflows (MCP prompts)

`prompts/list` exposes three guided workflows; `prompts/get` renders one
into a step-by-step tool-use plan. The agent proposes, the human disposes
(grades, confirms, edits) — the agent never grades a quiz card or logs a
visit without confirmation.

| Prompt | Arguments | Flow |
|--------|-----------|------|
| `plan-museum-day` | `venue?`, `tags?` | `list_venues`/`list_exhibitions` → `checklist_status` → `list_visits` → present itinerary → confirm → `log_visit` with rating 0 |
| `daily-quiz-session` | `count?` (default 5) | `quiz_due` → one card at a time: front, wait, back, grade → `grade_card` → summary |
| `import-review` | `path` (required) | `import_lenscraft_json` → `list_visits` + `quiz_due` → summary + one follow-up suggestion |

The studio Assistant and the `chat` tool run the same agentic loop against
the local Ollama backend: the model may call any of the 20 tools (except file
import, which needs MCP read roots) and answers from the results, up to 8
tool rounds. The studio dock is read-only; mutations stay in the CLI/MCP
where the human confirmed them. All agent reasoning happens locally; no
cloud account, no API key (see `docs/CONFIGURATION.md`).
