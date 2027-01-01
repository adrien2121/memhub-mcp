# memhub-mcp

Persistent memory for AI agents over MCP. Hybrid keyword + semantic search with a local
embedding model.

## Notes and search

Write one self-contained fact per note, including any caveat. The body can contain up to
150 Unicode code points, including whitespace and Markdown. The title has its own
200-character limit. Writes, overwrites and edits reject longer bodies without changing
the stored note. Markdown imports skip oversized bodies after removing frontmatter.

`search_notes` returns `note_id`, `rank`, `title`, `body` and `version` for each hit.
Clients that used `snippet` must switch to `body`. Existing long notes still appear in
full. Use `limit` to request fewer results (default 10).

## Install

macOS / Linux:

```sh
curl -LsSf https://github.com/adrien2121/memhub-mcp/releases/latest/download/memhub-mcp-installer.sh | sh
```

Windows (PowerShell):

```powershell
irm https://github.com/adrien2121/memhub-mcp/releases/latest/download/memhub-mcp-installer.ps1 | iex
```

Then, in a new terminal:

```sh
memhub-mcp setup
```

`setup` downloads the SHA-256-pinned BGE model and tokenizer, connects memhub-mcp to
Claude Code, Codex, Gemini CLI, Cursor, omp, Copilot CLI, Claude Desktop and VS Code, and can add a
"use your notes" rule to their instruction files. Safe to re-run; changed files are backed
up as `.bak`. Flags: `memhub-mcp setup --help`.

## Upgrade

Run `memhub-mcp upgrade` from version 0.2.1 onward. Older versions need the
installer above once. The command checks GitHub for a newer stable version,
verifies the archive SHA-256 against GitHub's release metadata, and checks the
binary version before stopping the daemon. macOS and Linux need tar with xz support.

The upgrade briefly disconnects clients. It snapshots the configured database,
replaces the executable and restarts the daemon. It removes its own backup only
after checking the daemon version, SQLite integrity and note count. If verification fails,
the backup path is printed for manual recovery. Existing backups are untouched.

## Manual setup

Any MCP client works: run `memhub-mcp` (stdio, no arguments). Add this entry to the
client's MCP config file, merging into `mcpServers` if it already exists:

```json
{ "mcpServers": { "memhub-mcp": { "command": "memhub-mcp" } } }
```

| Client | Config file |
|---|---|
| Cursor | `~/.cursor/mcp.json` |
| Gemini CLI | `~/.gemini/settings.json` |
| omp | `~/.omp/agent/mcp.json` |
| Copilot CLI | `~/.copilot/mcp-config.json`, add `"type": "local"`, `"tools": ["*"]` |
| Claude Desktop | `<app config>/Claude/claude_desktop_config.json` |
| VS Code | `<app config>/Code/User/mcp.json`, key `"servers"`, add `"type": "stdio"` |
| Claude Code | no file: `claude mcp add --scope user memhub-mcp -- memhub-mcp` |
| Codex | no file: `codex mcp add memhub-mcp -- memhub-mcp` |

`<app config>` is `~/Library/Application Support` on macOS, `%APPDATA%` on Windows and
`~/.config` on Linux. Claude Desktop needs the full path as `command`
(`which memhub-mcp`; Windows: `where.exe memhub-mcp`).

## Tools

`remember` saves: it appends to the note with that title or creates it, in one call, with no
prior read or version. Resending the same `request_key` does not save twice. `search_notes`,
`read_note` retrieve notes. `edit_note` rewrites a body or section or appends text.
`delete_note` deletes. Embedding runs in the background after the save returns.

## Commands

`setup` · `upgrade` · `import <dir>` · `backup <path>` · `reembed` · `daemon`

All clients share one background daemon and one database.

## Config

Optional `config.toml` in the config dir, overridden by `MEMHUB_MCP_*` env vars.

| | Data | Config |
|---|---|---|
| macOS, Linux | `~/.local/share/memhub-mcp` | `~/.config/memhub-mcp` |
| Windows | `%APPDATA%\memhub-mcp` | `%APPDATA%\memhub-mcp` |

The default BGE model with CLS pooling runs on the stock RTen CPU engine.
After upgrading from ONNX Runtime, stop the daemon and run `memhub-mcp reembed`
once to rebuild the vector index. Replace model files by rename, never by editing
mapped files in place. Custom models and mean pooling use ONNX Runtime 1.31
via `ort_dylib`. Setup can install that library on macOS arm64, Linux
x86_64/aarch64 and Windows x86_64.
