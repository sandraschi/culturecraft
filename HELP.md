# CultureCraft Help & User Guide

## Get Started

**What is CultureCraft?**
CultureCraft is a 3-tier Pure-Rust personal museum, opera, exhibition, and reading grand ledger for Vienna. It tracks venues, catalog works (with external QID links), exhibitions, visits with ratings and critique notes, personal tags, floor-map pins, and a spaced-repetition daily quiz.

A fresh database ships with 3 sample visits (demo content, badged in the studio) so the Timeline, Checklists, and Quiz have something to show. Press Clear sample data on the Timeline page, or run `culturecraft-mcp clear-samples`, to start from an empty ledger.

It provides 6 integrated workbenches in the left sidebar:
1. **Visit Timeline** -- visits newest-first with venue, day, rating, notes, tags; filters by venue and tag; log form.
2. **Collection Browser** -- catalog search by title or creator; rate works 0-5; move floor-map pins.
3. **Exhibition Checklists** -- seen-vs-total progress bars; tick items seen; remaining list.
4. **Daily Quiz** -- due review cards only, most overdue first; reveal answers; grade 1-4.
5. **Notes & Import** -- append critique notes to visits; import `khm-visit-log.json` shaped files.
6. **Assistant & Help** -- local-first chat with skill-based personalities, and 7-tab documentation.

### First steps

1. **Start the app.** Double-click `start.bat` (or run `.\start.ps1`). The Visit Timeline shows
   three sample visits, badged as demo content.
2. **Log a real visit.** Use the log form on the Visit Timeline: venue, title, rating, notes and
   tags. It appears at the top of the timeline.
3. **Find a work.** In the Collection Browser, search by title or creator and rate the work.
4. **Do the daily quiz.** Open Daily Quiz, reveal each due card and grade it 1 to 4; the
   scheduler picks the next date.
5. **Clear the samples.** When you have your own entries, press Clear sample data on the Visit
   Timeline (or run `culturecraft-mcp clear-samples`).

## Functions

- **Venues**: `khm`, `albertina`, `belvedere`, `musikverein`, `konzerthaus`, `stadthalle`, `staatsoper`, `volksoper`, `theater_an_der_wien`.
- **SQLite Persistence**: Auto-saves to `%LOCALAPPDATA%\culturecraft\culturecraft.db` (or `--db <PATH>`). In MCP mode the database lives under the write root.
- **Scheduler**: grade 1 = forgotten (due today), 2 = hesitant (due tomorrow), 3 = recalled, 4 = instant. Good grades grow the interval; poor grades shrink stability and add a lapse.

## Usage

### In the window

Pick an exhibition in Exhibition Checklists and tick the works you have seen; the progress bar
shows seen against total, and the remaining list shows what is left for the next visit.

### CLI
```powershell
culturecraft-mcp status
culturecraft-mcp stats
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

### MCP (both flags required) + AI workflow prompts
```powershell
culturecraft-mcp mcp --automation-read-root C:\data\in --automation-write-root C:\data\out
```
`prompts/list` offers `plan-museum-day`, `daily-quiz-session`, and
`import-review` guided workflows (see `docs/TOOLS.md`).

### Assistant chat (Ollama, local-first)
```powershell
culturecraft-mcp llm-status
culturecraft-mcp chat --message "What venues do I have?"
```
The studio Assistant answers through your local Ollama (`CULTURECRAFT_OLLAMA_URL`,
`CULTURECRAFT_MODEL`; see `docs/CONFIGURATION.md`). Model resolution is
resident-first: a loaded model answers, otherwise the highest-preference
installed one. The chat loads the `culture-ledger` skill as its system prompt
base with Curator, Quiz Master, Critic, and Custom personalities.

### Import file shape
A JSON array, or an object with one of `visits`, `entries`, `items`, `log`, `works`. Each entry accepts `title`/`artwork`/`work`/`name`, `creator`/`artist`/`composer`, `venue`, `date` (`YYYY-MM-DD`) or `day`, `rating`, `notes`/`critique`, `tags`.

## Tips

- Press `Ctrl+K` for the Command Palette, `F1` for Help. The palette jumps to any of the six workbenches.
- Rating `0` means unrated; it keeps the work or visit in the list without affecting averages.
- Keep venue ids short and stable (`khm`, `albertina`, `musikverein`): filters, pins, and imports all match on them.
- Quiz grades: `1` forgotten (due today), `2` hesitant (due tomorrow), `3` recalled, `4` instant. Grade honestly; the scheduler adapts.
- Pin maps are named (`belvedere:upper`, `khm:floor1`). A move with an empty map keeps the current map.

## Other Crafts

CultureCraft is part of the `sandraschi` Pure-Rust ArtCraft ecosystem alongside
`chronocraft`, `graphcraft`, `buchcraft`, `smbcraft`, `lenscraft`, and `synthcraft`.

- **LensCraft** writes museum visit logs; CultureCraft imports them (`khm-visit-log.json`
  shaped files) with Notes & Import, `culturecraft-mcp import-lens --path <file>` or the MCP tool
  `import_lenscraft_json`.
- The other crafts listed exchange no data with CultureCraft yet (as of 2026-12-13).

## Common Pitfalls & Safety

- **Two databases.** The window uses `%LOCALAPPDATA%\culturecraft\culturecraft.db`; in MCP mode
  the database lives under the automation write root. An agent therefore sees a different
  ledger than the window unless both point at the same file (`--db`).
- **Sample visits look real.** A fresh database has three sample visits, badged in the studio.
  Clear them before you count or export your own.
- **Your ledger is personal data.** Visits, ratings and critique notes stay in the local
  database; back up `culturecraft.db` like any other personal file.
- **Assistant chat uses your local Ollama.** Nothing goes to a cloud service, but the model you
  choose sees your question and the ledger facts the assistant reads.
- **MCP needs both roots.** `mcp` refuses to start without `--automation-read-root` and
  `--automation-write-root`; imports are read only from the read root.

## Planned Extensions

No feature roadmap in this repo (as of 2026-12-13). The open items in
`mcp-central-docs/projects/culturecraft/README.md` are repo chores: a CI workflow and packaging.
