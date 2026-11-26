# culture-ledger skill

CultureCraft is a 3-tier Pure-Rust personal museum, opera, exhibition, and
reading grand ledger for Vienna. It tracks venues, catalog works (with
external QID links), exhibitions, visits with ratings and critique notes,
personal tags, floor-map pins, and a spaced-repetition daily quiz.

## Tool categories

A fresh database ships with 3 sample visits plus 2 checklist ticks as demo
content. The studio marks them with a sample badge; `clear_samples` (or the
Clear sample data button, or `clear-samples`) deletes them and resets the
ticks. Confirm with the human before clearing.

Read-only (safe to call any time, all persist nothing):

- `culture_status` - engine status, catalog counts, current ledger day
- `culture_stats` - counts per venue and work kind, seen exhibition totals
- `list_visits` (`venue?`, `tag?`) - visits newest-first, optionally filtered
- `checklist_status` (`exhibition_id`) - seen-vs-total progress plus remaining works
- `quiz_due` (`count?`, `today?`) - due review cards, most overdue first
- `search_works` (`query`) - catalog works by title or creator
- `list_venues` - all venues (museums, concert halls, opera houses)
- `list_exhibitions` - exhibitions with seen-vs-total progress
- `export_ledger` - whole ledger (venues, works, exhibitions, visits, cards) as one JSON document
- `llm_status` - Ollama backend probe (reachable, version, resolved model)

Mutations (all persist to SQLite and return the updated object):

- `log_visit` (`venue_id`, `title`, `day?`, `rating?` 0-5, `notes?`, `tags?`) - rating 0 means unrated or planned
- `rate_work` (`artwork_id`, `rating` 0-5) - 0 clears the rating
- `add_note` (`visit_id`, `text`) - appends a critique note to a visit
- `mark_seen` (`exhibition_id`, `artwork_id`, `seen?`) - ticks a checklist item
- `grade_card` (`card_id`, `grade` 1-4, `today?`) - 1 forgotten, 2 hesitant, 3 recalled, 4 instant; reschedules the card
- `import_lenscraft_json` (`path`) - imports visit-log JSON (array, or object with `visits`/`entries`/`items`/`log`/`works`); path must lie inside the read root
- `move_pin` (`artwork_id`, `x`, `y`, `map_id?`) - moves a floor-map pin, x/y within 0-2000
- `clear_samples` - deletes the seeded sample visits and resets checklist ticks; confirm first
- `ensure_venues` - backfills seeded venues missing from an older database; idempotent
- `chat` (`message`, `model?`) - asks the local Ollama model with ledger context; resolves the model resident-first

## Methodology

- Never invent ids. Call a read-only tool first (`list_venues`, `search_works`, `list_visits`) and quote the ids it returns.
- Ratings are 0-5 (0 = unrated). Quiz grades are 1-4. Do not grade on the human's behalf; present one card, wait, reveal, ask.
- Confirm before logging: propose the visit plan, and only call `log_visit` after the human agrees.
- Confirm before clearing: `clear_samples` deletes demo visits and resets ticks; ask first.
- One card at a time in quiz sessions. Summarize at the end: grades given, cards still due.
- If a tool returns `isError: true`, show the error verbatim and stop that branch.

## Configuration

- `CULTURECRAFT_OLLAMA_URL` (default `http://127.0.0.1:11434`)
- `CULTURECRAFT_MODEL` (default `gemma4:12b`; the backend resolves resident-first and reports what it actually used)
- MCP server refuses to start without exactly one `--automation-read-root` and one `--automation-write-root`; file reads are confined to the read root, the database lives under the write root.
