# Changelog

## [0.1.1] - 2026-12-31

- Fixed: The programs start on a Windows without the Visual C++ runtime. Before, they needed `VCRUNTIME140.dll` and did not start on a fresh Windows.
- Fixed: No black console window beside the app.
- MCP server: works with clients on an older protocol version.

### Added
- Added local-first LLM backend (`culturecraft-core::llm`, Ollama transport with resident-first model resolution, typed offline/model/protocol errors) and the `culture-ledger` skill (`crates/culturecraft-core/skills/culture-ledger/SKILL.md`) as the skill-first system prompt base.
- Added `chat` and `llm-status` across `Command`, CLI, and MCP tools (18 tools total), plus `docs/CONFIGURATION.md` for `CULTURECRAFT_OLLAMA_URL` / `CULTURECRAFT_MODEL` and the studio settings file.
- Rebuilt the studio Assistant: LLM settings row with backend probe, 4 personalities (Curator, Quiz Master, Critic, Custom), 6 grouped example prompts, background answers with Thinking indicator, persisted history (100 max), transcript export, and Clear.
- Declared the seeded demo content: the Timeline shows a sample-data badge with a Clear sample data button; `ClearSamples` command, `clear-samples` CLI subcommand, and `clear_samples` MCP tool delete the 3 sample visits and reset checklist ticks (19 tools total).
- Added Konzerthaus, Stadthalle, Volksoper, and Theater an der Wien to the seeded venues (9 total); Stadthalle is kind `other` (multi-purpose arena).
- Added `ensure_venues` backfill (`EnsureVenues` command, `ensure-venues` CLI, `ensure_venues` MCP tool, 20 tools total) for older databases.

## [0.1.0] - 2026-11-24

### Added
- Built 3-tier Pure-Rust ArtCraft workspace (`culturecraft-core`, `culturecraft-mcp`, `culturecraft-app`).
- Added 6 workbenches (Visit Timeline, Collection Browser, Exhibition Checklists, Daily Quiz, Notes & Import, Assistant & Help).
- Added SQLite cultural catalog (venues, works with QID links, exhibitions, visits, tags), exhibition checklists, floor-map pins, deterministic spaced-repetition scheduler, daily quiz picker, visit-log JSON import, and stats.
- Added 13 MCP `2026-07-28` tools and 13 CLI subcommands sharing `Command::dispatch`, with rule 18 automation roots enforced.
