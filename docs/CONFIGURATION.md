# CultureCraft Configuration

## LLM backend (Ollama)

The Assistant chat, the `chat` tool, and the `llm_status` probe talk to a
local Ollama endpoint. No cloud account, no API key.

| Variable | Default | Meaning |
|----------|---------|---------|
| `CULTURECRAFT_OLLAMA_URL` | `http://127.0.0.1:11434` | Ollama endpoint |
| `CULTURECRAFT_MODEL` | `gemma4:12b` | Preferred chat model (wish, not promise) |

Model resolution is resident-first: if a model is already loaded
(`GET /api/ps`) it answers, even if it is not the configured one; otherwise
the highest-preference installed model is used (`gemma4:12b`, `gemma4:e4b`,
`qwen3.8:27b`, `llama3.1:8b`); if none is installed the call fails with a
typed error instead of a canned answer.

## Studio settings file

The Assistant page persists its settings next to the database:

- Windows: `%LOCALAPPDATA%\culturecraft\settings.json`
- Override the database (and therefore the settings location) with `--db <PATH>`

Stored: Ollama URL, model name, personality id (`curator`, `quiz`, `critic`,
`custom`), custom role text, and the last 100 chat messages. Delete the file
to reset the chat to defaults; the ledger database is untouched.

## Sanity check

```powershell
culturecraft-mcp llm-status
culturecraft-mcp chat --message "What venues do I have?"
```

`llm_status` returns `reachable`, the Ollama `version`, the resolved `model`,
and whether it was already `resident` (no cold load). If Ollama is down,
`reachable` is false and `detail` says how to start it.
