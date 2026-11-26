# Troubleshooting

Problem → Cause → Fix, flat list.

## MCP server exits immediately with code 2

**Cause**: `--automation-read-root` and `--automation-write-root` are each required exactly once, and both must be existing directories.
**Fix**: Create both directories, then pass existing paths. `culturecraft-mcp mcp --automation-read-root C:\data\in --automation-write-root C:\data\out`.

## Chat answers "backend offline" or "no model"

**Cause**: Ollama is not running, or no chat model is installed.
**Fix**: `winget install Ollama.Ollama`, then `ollama pull gemma4:12b`. Check with `culturecraft-mcp llm-status` (`"reachable": true`). Set `CULTURECRAFT_OLLAMA_URL` if Ollama runs elsewhere.

## First chat answer takes a minute, later ones are fast

**Cause**: Cold model load. The backend reports the model as cold (`"resident": false`) until it is loaded.
**Fix**: None needed. Keep Ollama running to stay resident.

## start.bat closes immediately with "craft floor failed"

**Cause**: The workstation floor gate found missing menu sections, Help entries, or theme wiring, and refused to start the window instead of running a broken build.
**Fix**: Read the listed gaps (e.g. `menu missing: File`), fix the studio source, re-run. Bypass only for a quick check: set `Floor = $false` in `scripts\craft.config.psd1` and set it back before committing.

## Timeline shows visits you never logged

**Cause**: A fresh database ships with 3 sample visits as demo content, badged in the studio.
**Fix**: Press Clear sample data on the Timeline page, or run `culturecraft-mcp clear-samples`. Your own visits are never touched by this.

## Windows SmartScreen blocks the installer

**Cause**: The NSIS installer is unsigned.
**Fix**: More info > Run anyway. Per-user install, no admin prompt.
