# CultureCraft v0.1.0 (2026-11-24)

- 3-tier Pure-Rust workspace: SQLite ledger, CLI + MCP `2026-07-28` stdio server (20 tools, automation roots enforced), native `eframe`/`egui` studio.
- 6 workbenches: Visit Timeline, Collection Browser, Exhibition Checklists, Daily Quiz, Notes & Import, Assistant & Help (7-tab docs incl. Skills).
- 9 seeded venues (KHM, Albertina, Belvedere, Musikverein, Konzerthaus, Stadthalle, State Opera, Volksoper, Theater an der Wien); `ensure-venues` backfills older databases.
- Fresh databases ship with 3 clearly-marked sample visits (badge + Clear sample data button, `clear-samples`); quizzes derive from the catalog, not from anyone's diary.
- Local-first agentic chat: Ollama transport with resident-first model resolution, skill-based personalities (Curator, Quiz Master, Critic, Custom), tool-calling loop, persisted history, transcript export. No cloud, no API key.
- MCP workflow prompts (`plan-museum-day`, `daily-quiz-session`, `import-review`); `docs/TOOLS.md` and `docs/CONFIGURATION.md` cover tools and Ollama settings.
- Studio polish: full menu bar, command palette, dark/light skins, Ctrl+wheel zoom, keyboard shortcuts, licenses window.
