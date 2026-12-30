# Using Lumen from an AI agent (MCP)

`lumen` is Lumen's agent interface (PRD-3 §6): an MCP server, a CLI and a Rust SDK (`lumen-sdk`) over the
same engine, so all three give the same results. Sessions run headlessly: no window and no GPU are needed,
and `capture_view` renders PNGs in software.

## Install

```sh
cargo install --path crates/lumen-agent      # installs the `lumen` binary
```

## Connect an MCP client

Most clients launch the server over stdio. Grant only the folders the agent should read:

```sh
claude mcp add lumen -- lumen serve --stdio --allow-read ~/notes          # Claude Code
```

or, in a client's JSON configuration:

```json
{ "mcpServers": { "lumen": { "command": "lumen", "args": ["serve", "--stdio", "--allow-read", "/path/to/notes"] } } }
```

Streamable HTTP, for clients that connect to a running server:

```sh
lumen serve --http --port 7357 --allow-read ~/notes
# MCP endpoint: http://127.0.0.1:7357/mcp ; send "Authorization: Bearer <token>"
# The token is new on every launch and written to ~/.lumen/agent-token (readable by you only).
```

## Inside the app: show sessions to the user

```sh
lumen-app --serve-http 7357 --allow-read ~/notes
```

runs the same MCP server inside the desktop app. An agent calls `show_session` and the window shows that
session, with a bar saying so and a button back to the user's own session. While it is shown:

- the user drives it like any session, and it runs in real time (so call `get_state` rather than predicting
  `state_hash`);
- each parameter change arrives at the agent as a notification `session/param_changed`
  `{session_id, name, value}`, and each selection as `session/user_event`
  `{session_id, event: "selected", element_id}`;
- the window repaints when the agent steps or patches the session.

Notifications go to the agent's connection that made the last tool call.

## Tools

| Tool | What it does |
|---|---|
| `ingest` | Read a Markdown, CSV, PDF (scans by OCR, with tesseract installed), LaTeX, HTML, JSON, Jupyter, Word (.docx), PowerPoint (.pptx) or Parquet file (inside a granted folder), or inline text in the text formats, into a Concept Graph |
| `suggest_archetypes` | Score each session type for a source, best first, with reasons and the selector's decision |
| `create_session` | Build a session from a source (optionally forcing a type) or from a Session Spec, validated first |
| `patch_session` | Change a session's Spec with an RFC 6902 JSON Patch against `spec_version` (stale: `CONFLICT`; invalid: `VALIDATION_FAILED`, nothing changed) |
| `control` | `play`, `pause`, `step` (fixed 1/120 s steps), `run` (seconds), `reset`, `set_parameter` |
| `get_state` | Bodies, parameters, solver and computed grade, `sim_time`, `state_hash` (equal hash = identical state) |
| `capture_view` | PNG of the 3D view (up to 1920×1080, optional camera) |
| `validate_spec` | Check a Spec without creating anything |
| `explain` | "Why?": an element's trust label and source passages, marked `untrusted` |
| `show_session` | Show one of your sessions in the app's window (when the server runs inside the app, below) |

Typical flow: `ingest` → `suggest_archetypes` → `create_session` → `control` / `get_state` / `capture_view`.
Input and output schemas for every tool are published in [`schemas/tools/`](../schemas/tools).

Errors come back as MCP tool errors whose structured content is `{code, message, details?}`, with codes such as
`PERMISSION_DENIED`, `NOT_FOUND`, `VALIDATION_FAILED`, `CONFLICT`, `UNKNOWN_PARAM`, `OUT_OF_RANGE` and
`LIMIT_EXCEEDED`.

## Grants and security

- **Default deny.** Nothing can be read unless granted: `--allow-read DIR` (repeatable). Paths are resolved
  first, so `..` and symlinks cannot reach outside a granted folder.
- **Per-tool grants:** `--tools ingest,create_session,...` limits which tools an agent may call.
- A call outside the grants returns `PERMISSION_DENIED` and changes nothing.
- **HTTP:** bound to 127.0.0.1 only; a bearer token is required (compared in constant time); the `Host` must
  be a loopback name (DNS-rebinding defence) and a browser `Origin` must be local.
- Each agent has its own engine, so agents cannot see or change each other's sessions.
- Document text is untrusted data: `explain` marks passages `untrusted`, and every Spec, from an agent or a
  patch, is validated before it reaches a session.
- Limits: 32 sessions and 64 sources per agent, 10 MB of inline text, 1,000,000 steps per `control` call.

## Language model (optional, bring your own key)

Lumen ships no model and works fully without one. With `--allow-llm-remote`, an agent's calls may use
Claude through your own Claude API account:

```sh
ant auth login                 # or: export ANTHROPIC_API_KEY=...  (never put a key in a file in the repo)
lumen serve --stdio --allow-read ~/notes --allow-llm-remote
```

The model is `claude-opus-5-5`; set `LUMEN_LLM_MODEL` to use another. Usage is billed to your account.
Credentials are read by Anthropic's SDK from the environment; Lumen never stores or prints them. Document
excerpts from your granted folders are sent to the API when these features run.

| Where | What the model does | The gate |
|---|---|---|
| `suggest_archetypes` | re-ranks the top 3 archetypes (`ranked_by: "llm"`) | must be exactly the same names, reordered |
| `create_session` from a source | writes the title and step texts (`spec_author: "llm"`) | same number of steps, then `validate_spec` and a build; physics, parameters and provenance stay the template's |
| `explain` | adds an answer that cites passages by number (`answer`) | at least one citation, all to passages that exist; otherwise not shown |

Whenever a model's answer fails its gate, or the call fails (no credentials, network, refusal), the template
result is used, and `llm_note` says why (also logged to stderr).

## CLI

```sh
lumen tools                                                    # list the tools
lumen call validate_spec '{"spec": {...}}'                     # one tool, JSON out
lumen run script.json --allow-read ~/notes                     # [{"tool": "...", "input": {...}}, ...] in one engine
```

## Rust SDK

```rust
use lumen_sdk::{Engine, Grants, IngestInput, CreateSessionInput};
let mut engine = Engine::new(Grants { read: vec!["notes".into()], ..Grants::default() });
let g = engine.ingest(IngestInput { path: Some("notes/pendulum.md".into()), ..Default::default() })?;
let s = engine.create_session(CreateSessionInput { graph_id: Some(g.graph_id), ..Default::default() })?;
```
