# Changelog

## [0.1.0] - 2026-11-24

### Added
- Built 3-tier Pure-Rust ArtCraft workspace (`culturecraft-core`, `culturecraft-mcp`, `culturecraft-app`).
- Added 6 workbenches (Visit Timeline, Collection Browser, Exhibition Checklists, Daily Quiz, Notes & Import, Assistant & Help).
- Added SQLite cultural catalog (venues, works with QID links, exhibitions, visits, tags), exhibition checklists, floor-map pins, deterministic spaced-repetition scheduler, daily quiz picker, visit-log JSON import, and stats.
- Added 13 MCP `2026-07-28` tools and 13 CLI subcommands sharing `Command::dispatch`, with rule 18 automation roots enforced.
