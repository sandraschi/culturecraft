# Installing CultureCraft

Personal museum, opera, exhibition, and reading grand ledger for Vienna: native studio, CLI, and MCP server. No Python, no Node, no Docker needed for the app itself.

---

## Prerequisites

Install these if you don't have them already. Windows commands use
[winget](https://learn.microsoft.com/en-us/windows/package-manager/winget/)
(built into Windows 10 1809+ / Windows 11):

| Tool | Required for | Windows |
|------|-------------|---------|
| **Claude Desktop** | MCP options (A2, B, C) | [claude.ai/download](https://claude.ai/download) |
| **Ollama** | Chat answers only (optional) | `winget install Ollama.Ollama` |
| **Git** | Options C and D only | `winget install Git.Git` |
| **Rust toolchain** | Options C and D only | `winget install Rustlang.Rustup` |
| **Node.js** | Option B only | `winget install OpenJS.NodeJS` |

> **Windows:** After any winget install, **close and reopen PowerShell** so PATH updates apply.

Ollama and its models are never bundled -- install separately (see "LLM for chat" below). The ledger, quiz, checklists, and all 20 tools work without Ollama; only chat answers need it.

---

## Option A - Windows installer (Recommended)

Installs the desktop studio and the MCP server. Per-user install, no admin prompt.

1. Go to [Releases](https://github.com/sandraschi/culturecraft/releases/latest)
2. Download `culturecraft-0.1.0-setup.exe` and run it (unsigned: SmartScreen "More info > Run anyway")
3. Open **CultureCraft** from the Start menu

---

## Option A2 - Claude Desktop bundle (.mcpb)

1. Download `culturecraft-v0.1.0.mcpb` from the same release
2. Open Claude Desktop
3. Drag the `.mcpb` file onto the Claude Desktop window and accept the install prompt

Registers the MCP server in Claude Desktop only. It does **not** install the studio. The server still needs read/write roots; set them in the server config (`--automation-read-root` / `--automation-write-root` must be existing directories).

---

## Option B - mcpb CLI

`mcpb` is **not** on PyPI - `uvx mcpb` will fail. Requires Node.js:

```powershell
winget install OpenJS.NodeJS --accept-source-agreements --accept-package-agreements
# Close and reopen terminal, then:
npx @anthropic-ai/mcpb install https://github.com/sandraschi/culturecraft
```

Restart Claude Desktop after install completes.

---

## Option C - Manual Configuration

```powershell
winget install Git.Git Rustlang.Rustup --accept-source-agreements --accept-package-agreements
# Close and reopen terminal, then:
git clone https://github.com/sandraschi/culturecraft
cd culturecraft
cargo build --release -p culturecraft-mcp
```

Add to Claude Desktop config (`%APPDATA%\Claude\claude_desktop_config.json` on Windows):

```json
{
  "mcpServers": {
    "culturecraft": {
      "command": "cargo",
      "args": ["run", "--quiet", "--manifest-path", "C:\\path\\to\\culturecraft\\Cargo.toml", "-p", "culturecraft-mcp", "--", "mcp", "--automation-read-root", "C:\\data\\in", "--automation-write-root", "C:\\data\\out"],
      "env": { "CULTURECRAFT_MODEL": "gemma4:12b" }
    }
  }
}
```

Create `C:\data\in` and `C:\data\out` first -- the server refuses to start without exactly one existing read root and one existing write root. Restart Claude Desktop.

---

## Option D - Developer Mode

```powershell
.\start.ps1          # debug build + studio
.\start.ps1 -Smoke   # headless check, no window
cargo xtask ci      # fmt, clippy, tests, assets, layers, wasm, deny
```

Release artifacts: `scripts\release.ps1 -AllowDirty` builds and stages `dist\` (exes, NSIS installer, `.mcpb`, SHA256SUMS); re-run with `-Publish` to tag and upload.

---

## LLM for chat (local Ollama)

Chat answers need a local model. There is no cloud/API-key path -- inference stays on your machine.

```powershell
winget install Ollama.Ollama --accept-source-agreements --accept-package-agreements
ollama pull gemma4:12b
culturecraft-mcp llm-status
```

`llm-status` should report `"reachable": true`. knobs: `CULTURECRAFT_OLLAMA_URL` (default `http://127.0.0.1:11434`), `CULTURECRAFT_MODEL` (default `gemma4:12b`; the backend resolves resident-first and reports what it used). A LAN Ollama URL also works.

---

## Verify Installation

After installing, open Claude Desktop and type:

> "Which venues do I track?"

You should see all 9 venues (`khm`, `albertina`, `belvedere`, `musikverein`, `konzerthaus`, `stadthalle`, `staatsoper`, `volksoper`, `theater_an_der_wien`).

Studio check: open CultureCraft -- the Timeline shows your visits (a fresh database ships with 3 marked sample visits; press Clear sample data to start empty).

---

## Troubleshooting

See [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md) for the full list. Common cases:

- **Server refuses to start / exit code 2**: both `--automation-read-root` and `--automation-write-root` are required, exactly once each, and both must be existing directories.
- **Chat says "backend offline"**: start Ollama and pull a model (`ollama pull gemma4:12b`), then press Check in the Assistant page.
- **First chat answer is slow**: the model cold-loads once, then stays resident; later answers are fast.
- **SmartScreen warning on the installer**: unsigned build -- More info > Run anyway.
