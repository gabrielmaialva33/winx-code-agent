<div align="center">
  <img src=".github/assets/fairy.png" alt="Winx Logo" width="150" />

  # 🪄 Winx
  ### *Your environment. Any agent.*

  **Persistent execution • Efficient context • Safe file operations • Session control & recovery**

  <p align="center">
    <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/language-Rust_2021-orange?style=flat&logo=rust" alt="Rust 2021" /></a>
    <a href="https://modelcontextprotocol.io/"><img src="https://img.shields.io/badge/MCP-2026--07--28-purple?style=flat" alt="MCP Spec" /></a>
    <a href="docs/streamable-http.md"><img src="https://img.shields.io/badge/transport-Streamable_HTTP-2563eb?style=flat" alt="Streamable HTTP" /></a>
    <a href="SECURITY.md"><img src="https://img.shields.io/badge/auth-multi--principal-7c3aed?style=flat" alt="Multi-principal authentication" /></a>
    <a href="#choose-your-transport"><img src="https://img.shields.io/badge/transport-stdio-2f855a?style=flat" alt="stdio transport" /></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue?style=flat" alt="License MIT" /></a>
  </p>

  <p align="center">
    <em>An MCP runtime that connects remote AI agents to the development environments they cannot reach on their own.</em>
  </p>

  <p align="center">
    <a href="#remote-mcp-in-60-seconds">⚡ <b>Quickstart</b></a> &nbsp;•&nbsp;
    <a href="#where-winx-fits">🧭 <b>Where it fits</b></a> &nbsp;•&nbsp;
    <a href="#what-you-get">✨ <b>Features</b></a> &nbsp;•&nbsp;
    <a href="#remote-architecture">🏗️ <b>Architecture</b></a> &nbsp;•&nbsp;
    <a href="docs/streamable-http.md">🌐 <b>HTTP Guide</b></a> &nbsp;•&nbsp;
    <a href="SECURITY.md">🛡️ <b>Security</b></a>
  </p>

  <p align="center">
    <b>English</b> • <a href="README.pt.md">Português</a> • <a href="README.zh.md">中文</a>
  </p>
</div>

Winx is an **MCP runtime that connects remote AI agents** (ChatGPT and other MCP clients) to local or remote
development environments they cannot reach directly. It gives them persistent execution, context-efficient reads and
command output, guarded file operations, and sessions that survive dropped connections. The primary deployment path is
a hardened **Streamable HTTP** endpoint; stdio remains fully supported for local MCP clients.

**Who it is for.** Winx is for the agent that is *not* already on your machine. If you work with Claude Code or Codex in
your own terminal, keep using them directly: Winx does not replace them. It lets a remote agent work in that same
environment, coordinate the agents running there, and use optional local tools, as described in
[where Winx fits](#where-winx-fits).

On Linux, macOS, and native Windows, Winx separates the MCP adapter from the processes that own each PTY. `winxd`
manages the control plane and one `winx-guardian` per logical session keeps the shell alive across HTTP disconnects,
client restarts, and adapter upgrades (Unix-domain sockets on Unix, named pipes plus job objects on Windows).
It started as a Rust port of [WCGW](https://github.com/rusiaaman/wcgw), but it is not a Python wrapper: `cd` persists,
`Ctrl+C` interrupts the real process, interactive TUIs work, and large terminal output is rendered and token-budgeted
before reaching the model.

> [!IMPORTANT]
> **Streamable HTTP is the main deployment path.** Winx binds it to loopback by default, requires a strong bearer token,
> supports independent authenticated principals, and defaults to one durable session per principal/workspace. Repeated
> stateless `Initialize` calls reattach instead of manufacturing a new guardian.

## Remote MCP in 60 seconds

```bash
cargo install winx-code-agent

mkdir -p ~/.config
install -m 600 /dev/null ~/.config/winx-http-token
openssl rand -hex 32 > ~/.config/winx-http-token

winx-code-agent serve --http \
  --bind 127.0.0.1:8000 \
  --token-file ~/.config/winx-http-token
```

Connect an MCP client to:

```text
http://127.0.0.1:8000/mcp
Authorization: Bearer <contents of ~/.config/winx-http-token>
```

Cloud clients need a reachable HTTPS endpoint. Keep Winx on loopback and use a private MCP tunnel, VPN, or authenticated
HTTPS reverse proxy in front. For OpenAI products, the
[Secure MCP Tunnel](https://developers.openai.com/api/docs/guides/secure-mcp-tunnels) keeps Winx private while exposing
an OpenAI-hosted MCP endpoint.

**Next:** [complete Streamable HTTP deployment guide](docs/streamable-http.md) ·
[security model](SECURITY.md) · [local stdio setup](#install)

## Where Winx fits

Winx integrates with the tools you already use instead of competing with them.

| Tool | How it relates to Winx |
|------|------------------------|
| **Claude Code, Codex, and other terminal agents** | Local agents with their own tools. Use them directly in your terminal. Winx exposes the environment to agents that cannot run there, and can serve one environment to several MCP clients. |
| **Herdr** | Terminal workspace manager for coding agents. The `Agent` tool's optional Herdr backend talks to Herdr's socket API, so a remote agent can list, read, wait for, and prompt the agents running in its workspace. Operator-configured. |
| **[Eulix](https://github.com/Nurysso/eulix)** | Local code-intelligence engine. Optional backend for `CodeMap` `callers`, `callees`, and `impact` when the operator sets `WINX_EULIX_PARSER`. |
| **[WCGW](https://github.com/rusiaaman/wcgw)** | Where Winx started: a Rust port of WCGW. Its modes and line-range syntax live on. |

## What Winx gives remote agents

### Persistent execution

- **Durable sessions:** HTTP is stateless from the client's point of view, but PTYs live in per-session guardians and
  can be resumed with the same `thread_id`.
- **Agent-native terminal semantics:** foreground and background commands, status polling, interactive input, stable TUI
  snapshots, turn detection, real exit codes, and bounded output.
- **Execution and agent workflows:** durable scoped history, non-consuming output pages, state explanations, wait-any,
  and receipt-bound native prompts; an optional Herdr socket-API backend reaches operator-configured targets or
  discovers the agents running inside the session's workspace. See the [workflow guide](docs/agent-workflows.md).

### Efficient context

- **Right-sized tool catalogs:** `full`, `coding`, `read-only`, and `terminal` profiles—or an exact per-principal
  allowlist—reduce discovery/schema payloads and reject calls without equivalent effective authority.
- **Bounded reads and output:** line ranges and `path#symbol` definition reads, rendered and losslessly collapsed
  terminal output, and per-call read budgets with exact continuations. For ChatGPT and Codex clients, a finished command
  whose output cites a few `path:line` locations (search hits, compiler errors, tracebacks) also carries those lines
  with edit-ready revisions, saving a read round trip.
- **Repository tools, not just a shell:** one guarded edit protocol, multi-file planning, undo, token-budgeted reads,
  image input, context handoff, and tree-sitter symbol navigation.

### Safe file operations

- **One mutation tool:** `EditFiles` creates, edits, batches, patches, verifies, and undoes through one typed
  plan/commit engine, removing overlapping choices while preserving read evidence, canonical path binding, atomic writes,
  receipts, and recovery.
- **Guarded by default:** secret redaction on all tool output, `architect` (read-only) and `code_writer` (allowlisted)
  modes, path policy enforced on every file tool, and an opt-in Landlock sandbox on Linux.

### Session control and recovery

- **Identity-aware isolation:** one token per principal; thread IDs and MCP Task IDs are scoped internally and translated
  back before the response leaves the server. Workspace affinity absorbs unstable model-generated thread IDs.
- **Fail-closed network defaults:** loopback-only binding, 32-byte minimum tokens, chmod-600 token files, DNS-rebinding
  host checks, body/time/concurrency limits, auth-first admission with per-IP failed-auth limiting, and delayed
  invalid-auth responses.
- **Recoverable by design:** every result carries an authoritative `status` and, when Winx can infer one safely, a
  concrete `nextAction`; persisted sessions are recovered after daemon or adapter restarts, and a shell that stops
  answering is reset in place at the same working directory and mode.

## Choose your transport

| Transport           | Best for                                                               | Endpoint / launch                                                        | Authentication                                     | Session model                                                                |
|---------------------|------------------------------------------------------------------------|--------------------------------------------------------------------------|----------------------------------------------------|------------------------------------------------------------------------------|
| **Streamable HTTP** | ChatGPT, hosted agents, remote automation, multiple MCP clients        | `https://host/mcp` through a tunnel/proxy, with Winx on `127.0.0.1:8000` | Strong bearer token; optional multi-principal TOML | Stateless requests mapped to durable principal/workspace sessions by default |
| **stdio**           | Claude Code, Codex CLI, Cursor, VS Code, desktop and local IDE clients | client launches `winx-code-agent`                                        | Local process boundary                             | One local client, using the same durable daemon runtime                      |

## Remote architecture

The detailed module boundaries, process contracts, and safety invariants are documented in
[Architecture and invariants](docs/architecture.md).

```text
Remote MCP client
       │  HTTPS + bearer token
       ▼
Secure MCP Tunnel / VPN / authenticated reverse proxy
       │  loopback HTTP
       ▼
127.0.0.1:8000/mcp
       │
       ├─ Host / body / timeout checks
       ├─ Per-IP rate limit + global concurrency cap
       ├─ Principal authentication
       └─ thread_id and MCP Task scoping
              │
              ▼
        shared WinxService
              │
              ├─ workspace coherence + file evidence
              │       └─ unified mutation engine ── workspace filesystem
              │
              └─ shell runtime
                      └─ winxd
                          └─ winx-guardian per session ── real PTY / shell / TUI
```

## What you get

- A stateful bash session per thread with proper PTY semantics - foreground, background, status checks, text input,
  Enter/Ctrl-C/Ctrl-D, raw ASCII. Multiline scripts and top-level `command` shorthand both work; NUL bytes are
  rejected before they reach the shell.
- Workspaces with three modes: `wcgw` (full access), `architect` (read-only), `code_writer` (allowlist of commands and
  write globs). The command allowlist is parsed with tree-sitter, so it checks **every** command on the line -
  pipelines, `&&`/`||`/`;`, command substitution, subshells - not just the first word, and can't be bypassed with
  `ls && curl … | sh` or `ls $(rm …)`.
- A resilient PTY: a shell that won't return to a prompt (even after Ctrl-C) is auto-reset at the same cwd/mode, child
  processes are reaped on drop, and prompt detection is robust to a custom `PS1`. Opt into `zsh` with `WINX_SHELL=zsh`,
  or into PowerShell 7 with `WINX_SHELL=pwsh` (same completion marker, exit codes and cwd tracking; one pipeline per
  call unless `allow_multi`).
- File reads with WCGW-style line ranges (`file.rs:10-40`, `file.rs:10-`, `file.rs:-40`). Active files are tracked
  and prioritized in the repository context across calls.
- One public `EditFiles` tool for replace, SEARCH/REPLACE, revision-bound line patch, atomic batches, verification, and
  undo. Every mode shares canonical-path preflight, read/freshness
  evidence, bounded planning, atomic per-file replacement, compact diffs, typed recovery, and receipt-bound
  verification. A planning failure writes nothing. A rare mid-commit I/O failure stops immediately and reports the
  committed prefix instead of pretending the whole batch rolled back.
- Tree-sitter code navigation via `CodeMap`: a token-budgeted symbol map of a file or the whole repo, or a
  definition/reference lookup by symbol name across 13 languages. It is syntax-aware name matching, not resolved
  symbol identity: two types with the same method name both match, so treat it as a fast map, not a rename oracle.
  Optional Eulix-backed `callers`, `callees`, and bounded `impact` add resolved static call edges on Linux.
  They report index freshness and fall back to `references` when unavailable; see [call graph navigation](docs/architecture.md#optional-eulix-call-graph-navigation).
- `ContextSave` for handing a task summary plus its files to the next session - including workspace context, active
  files, git status/diff, and terminal sharing for proper resumption. Resuming reopens the saved project root and
  token-caps the restored memory so it never overflows the context window.
- `ReadImage` so multimodal clients can pull validated JPEG/PNG/GIF/WebP content. Oversized images are resized and
  recompressed before base64 expansion, and unchanged repeats become compact references unless the caller explicitly
  requests a fresh delivery.
- Clean, token-aware shell output: cursor/ANSI noise from interactive programs (REPLs, progress
  bars) is rendered away through a terminal emulator, and mechanical repetition is collapsed
  losslessly (`line  [winx: ×N]`) so build/install logs don't blow your context budget. Toggle the
  collapsing with `WINX_NO_COMPRESS`. When output still overflows the cap, the dropped head is streamed
  to a scratch file under `.winx/scratch/` the agent can re-read, instead of being lost.
- `.winx/` is the reserved local home for workspace-local agent artifacts and should be ignored by version control.
  `Initialize` returns a bounded `.winx/tmp/session-…/` path for each session without creating it until needed. Derived
  representations, adapters, and helpers may live there when independently useful, but remain non-canonical and must keep
  source-path/line provenance. Agents reuse one stable helper per purpose, use `ReadFiles` for unsupported languages or
  exact source, and never transform source, command output, lint reports, or search results solely for `CodeMap`. Helper
  `CodeMap` calls accept one existing file, cap their navigation payload at 12 KiB, and are bounded per live session to 24 unique files / 64
  calls; canonical source maps remain unrestricted by that aggregate budget. File tools cap temporary storage at 256 MiB
  per workspace, 64 MiB and 128 files per session, and 32 MiB per helper; they also bound path depth/name length and prune
  inactive managed session directories after 24 hours. When an active session reaches 96 files or 48 MiB, Winx also
  removes only helpers inactive for the full 24-hour TTL until it has headroom (toward 64 files / 32 MiB); fresh helpers
  are never automatically deleted. Never encode payload in filesystem names or create
  `.winx-*`/`.winx_tmp` artifacts at the project root. Every `BashCommand` PTY exports the exact session path as `WINX_TEMP_DIR`;
  a preflight rejects statically visible shell writes to direct `.winx/tmp` children, another session, or root `.winx-*`
  artifacts. Winx also audits actual usage after every Bash action, including dynamic writes that static parsing cannot
  predict. Results expose counts, bytes, and any stale reclamation; an over-budget session blocks ordinary commands until
  the agent explicitly inspects and removes the remaining obsolete helpers. This targeted guard complements
  the separately selected command policy; it is not a general shell sandbox.
- Secret redaction on by default: provider API keys, JWTs, PEM private-key blocks and `user:pass@` URLs
  are scrubbed from **all** tool output and saved memory before they reach the model (disable with
  `WINX_NO_REDACT=1`). An opt-in Landlock sandbox (`WINX_SANDBOX=1`, Linux) adds a kernel-enforced second
  layer that confines writes to the workspace and hides the home directory.
- A hardened **Streamable HTTP** endpoint (`winx-code-agent serve --http`) for remote MCP clients, with stdio retained for
  local tools. HTTP binds to loopback by default, requires a strong bearer token, limits request size/rate/concurrency,
  and isolates sessions and MCP Tasks across authenticated principals - see the
  [deployment guide](docs/streamable-http.md).

## MCP Tools

Winx keeps the model-facing catalog intentionally small. `EditFiles` replaces five overlapping mutation choices with
one request and one explicit mode per file. Legacy edit names remain callable as hidden compatibility aliases for
cached or already-running clients, but new clients see and should use only `EditFiles`.

Choose the smallest catalog that covers the client. The policy is enforced at both discovery and dispatch; hidden
compatibility aliases cannot exceed the equivalent `EditFiles` authority granted by that policy. For a
typical coding agent, `coding` is the recommended starting point; use `full` only when the agent also needs image input
or context handoff.

| Profile     | Tool count | Capabilities                                                                   |
|-------------|-----------:|--------------------------------------------------------------------------------|
| `terminal`  |          4 | `Initialize`, `BashCommand`, `Execution`, and `Agent`                          |
| `read-only` |          5 | Initialization, exact file/image reads, `CodeMap`, and execution observation   |
| `coding`    |          7 | `Initialize`, `BashCommand`, `ReadFiles`, `CodeMap`, `EditFiles`, `Execution`, and `Agent` |
| `full`      |          9 | Default; adds `ContextSave` and `ReadImage` to the coding workflow              |

For a single-token HTTP server:

```bash
winx-code-agent serve --http \
  --token-file ~/.config/winx-http-token \
  --tool-profile coding
```

An exact `--allow-tool NAME` list replaces the selected profile. Catalog selection limits the MCP surface; it does not
weaken or strengthen the shell/file authority granted by the initialized Winx mode.

| Tool              | What it does                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
|-------------------|------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| `Initialize`      | Boots the workspace, picks the mode, hands you an inseparable `thread_id`/`workspace_root` pair plus a bounded `temporary_artifact_dir` for session-local derived helpers. Call it once unless a local MCP client exposes Roots, in which case Winx can bootstrap automatically. Repeated `first_call` requests reattach without rebuilding or resending unchanged workspace context. Use `reset_shell` only after `BashCommand` reports a shell-runtime failure: the first recovery reset is allowed, while another within five minutes and without new failure evidence returns `reset_skipped_healthy` and preserves the PTY. If adapter state disappears, `reset_shell` or `user_asked_mode_change` safely recovers the same intended project as a first call and reports `initialize_recovered_missing_session`. A request that tries to rebind an already-bound remote conversation is terminal: keep the current pair for allowed external targets or start a new conversation for another project. With no workspace path it creates a scratch playground; resuming a task (`task_id_to_resume`) reopens its saved project root. `type="status"` with the bound pair is a read-only probe: workspace, cwd, mode, runtime, guardian identity and whether a command is running, without touching the shell. |
| `BashCommand`     | Runs commands, polls long-running ones, sends Enter/Ctrl-C, and drives TUIs. Related finite fail-fast checks can be composed with `&&` in one call. `wait_policy` is generic: `adaptive` (default) keeps short calls inline and promotes an already-running foreground command when Tasks are available; `until_complete` is only for a finite foreground command; `return_early` always stays inline. An incompatible policy is a recoverable tool result with corrected retry arguments. Supports `is_background`, `status_check`, input actions, `screen`, and `wait_for_turn`. Foreground and background PTYs export `WINX_WORKSPACE_ROOT` and the managed helper directory as `WINX_TEMP_DIR`; structured results include post-action usage and stale-reclamation counters. Fresh over-budget sessions require explicit cleanup before ordinary commands continue. Use it for commands, formatters, and generators; ordinary source reads and edits belong to `ReadFiles`/`EditFiles`. When a foreground command finishes, its runtime-owned state reports the real exit code. |
| `ReadFiles`       | One or many files, with line numbers. Batched reads use a bounded parallel worker pool while preserving request order and read-before-edit coverage. Each file also returns an opaque revision and its exact visible ranges for the default existing-file `line_patch` flow. Append `:10-40` to a path for a range. Token truncation reports the exact continuation and never records unseen lines. Use `path#symbol`, `path#Type::method`, or `path#Class.method` for exact definition ranges with attached documentation/attributes/decorators. Existing literal `#` filenames win. Ambiguous/unsupported/missing symbols return bounded diagnostics and an explicit fallback. [Symbol reads](docs/streamable-http.md#readfiles-symbol-selectors). |
| `EditFiles`       | Creates, changes, or undoes one or many files. One edit call may contain up to 100 unique targets and validates the full batch before writing. Each entry selects an explicit mode: revision-bound `line_patch` is the default after `ReadFiles`, `search_replace` is reserved for intentional exact text anchoring, `replace` handles new files or deliberate whole-file rewrites, and `undo` uses the exact returned `undo_id`. Optional `verify_command` runs once after commit; a failed check never repeats the edit. |
| `ContextSave`     | Dumps task description + file globs into a single text file with workspace context, active files, and git status/diff for clean handoff and task resumption.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `ReadImage`       | Returns validated JPEG, PNG, GIF, or WebP as a native MCP image content block (not base64 text), so multimodal models actually see it. Sources are capped at 50 MiB and bounded by decoded dimensions/allocation; delivery is at most 2 MiB and 2560 px on the long edge, with oversized inputs converted to JPEG. A 32-entry per-session content cache returns compact metadata for unchanged repeats; use `force=true` only for an intentional resend. Path policy matches the other file tools. |
| `CodeMap`         | Code navigation with syntax operations and optional Eulix call graphs. `outline`: a symbol map (functions, types, methods, ...) - a file returns its definitions, a directory (or empty) a relevance-ranked, token-budgeted repo symbol map, in 13 languages including Python and Elixir. `references`: where a `name` is defined and used (called) across the repo, counting only real identifier occurrences (never inside strings/comments, unlike grep), definitions first. Unsupported single files return a structured `ReadFiles` fallback; for plain-text/regex search and file discovery, use `rg`/`fd`/`grep` via `BashCommand`. Optional `callers` / `callees` / `impact` use Eulix by name or ID; check `index_status`. [Setup and security](docs/architecture.md#optional-eulix-call-graph-navigation). |

`EditFiles` mode selection is deliberately mechanical:

| Mode             | Use it when                                      | Required payload                                      |
|------------------|--------------------------------------------------|-------------------------------------------------------|
| `line_patch`     | Default for an existing file after `ReadFiles`    | `expected_revision` and ordered visible `patches`     |
| `search_replace` | Intentional exact text anchoring is more suitable | `content` with SEARCH/REPLACE blocks                  |
| `replace`        | Creating a file or replacing most/all of it       | Complete `content`                                    |
| `undo`           | Reverting a prior Winx edit                       | One sole entry and the exact returned `undo_id`       |

Winx advertises MCP `2026-07-28`. Every tool publishes an `outputSchema` and returns a shared
`structuredContent` orchestration envelope while preserving its existing text or image content for older clients.
Some clients expose only the structured object to the model once a tool advertises an `outputSchema` (observed with
the ChatGPT MCP connector and Claude Code), so `structuredContent.output` carries the delivered text as well: the text
blocks joined in order after output limits and redaction. Image-only results omit it, and so does a `CodeMap` result
whose `files`/`hits` already carry symbols (its text is a rendering of them); `CodeMap` diagnostics without symbols
keep it. ChatGPT reads only the structured object, so for that client the text blocks shrink to a one-line pointer
instead of a second copy (`WINX_RESULT_TEXT_MIRROR=full` keeps both). The
`status` field is authoritative (`completed`, `running`, `awaiting_input`, `awaiting_approval`, `needs_read`,
`needs_initialize`, `conflict`, `recovery_exhausted`, `not_found`, `denied`, `invalid_input`, or `failed`). Recoverable failures are normal MCP
tool results with `isError: true`, `retrySameCall: false`, and (when Winx can infer one safely) a concrete `nextAction` plus
`requiredReads`. They are not opaque JSON-RPC errors, and agents should never repeat the rejected call unchanged.
`BashCommand` receives process state as a separate runtime-owned `BashCommandState`; rendered PTY output, child output,
and background-command metadata never feed orchestration decisions. Daemon protocol `1.6` transports that same typed
state and compact payload end to end while identifying the exact build and process role, so marker-looking text cannot
manufacture or suppress a polling loop and mixed binaries can be diagnosed explicitly. A `ReadFiles` batch with any
failed path is an honest `isError: true` result while retaining successfully read content; `EditFiles` preserves
unread, stale, and SEARCH conflict recovery instead of flattening planning failures into generic invalid input.
Successful edits receive a persisted, 30-minute mutation receipt. An identical concurrent or resumed call is compactly
replayed only when the target hashes still match; newer external changes produce a fail-closed conflict instead of an
overwrite. Three repeated SEARCH conflicts on one target escalate to `recovery_exhausted`. The normal recovery is the
exact `ReadFiles` next action followed by one revision-bound `line_patch`; shell, `sed`, and Python remain command
surfaces, not ordinary source-edit fallbacks.
Edit verification is bounded to 60 seconds and uses the same mode command policy as `BashCommand`. A non-zero check keeps
the edit call successful with `status: completed_with_issues`, `errorCode: verification_failed`, and
`data.edit_applied: true`; its receipt-bound `BashCommand` next action reruns only the check after corrective changes. If the
check is still running, the outer result supplies the normal `BashCommand` `status_check` next action.

MCP Tasks are optional on `BashCommand` and apply only to a foreground `command`; include an explicit `thread_id` and do
not combine the protocol-level `task` object with `is_background=true`. Routing is capability-driven: `adaptive` promotes
only after the inline runtime state is `running`, `until_complete` creates a Task immediately, and `return_early` never
does. Both client Task support and generation-bound runtime actions are required; protocol-1.4 guardians use the bounded
synchronous fallback. Task results retain the same structured envelope, are kept for the bounded TTL, and may be fetched repeatedly.
Daemon capability negotiation is bound to the effective guardian for that session and cached on an epoch-bound channel;
the control daemon's version or process name never enables Task promotion by itself.
Task cancellation is also generation-bound. If cancellation wins while a command is between reservation and launch,
Winx waits until that launch either publishes its exact execution identity or proves that no process started. A bounded
fail-closed fallback terminates the affected shell before acknowledging cancellation; Winx never sends an unscoped late
interrupt that could hit the following command.
Clients may explicitly advertise the `io.winx/compact-bash-output` extension to receive runtime-rendered Bash content
without the legacy textual status trailer; clients that omit it retain the existing text exactly.

On local stdio connections, a client that advertises MCP Roots can initialize Winx from its first usable
local `file://` root. Winx never changes an active workspace after a Roots update. Automatic Roots bootstrap
is disabled on the shared HTTP service so one remote client cannot silently select another client's workspace.

## Search/Replace editing

Standard block syntax:

```text
<<<<<<< SEARCH
old content
=======
new content
>>>>>>> REPLACE
```

Things the matcher forgives so you don't have to babysit the model:

- atomic: ambiguous or missing matches abort without touching the file
- adjusts replacement indentation when the LLM gets the leading whitespace wrong
- strips `ReadFiles` line numbers if they leak into a SEARCH block
- normalizes the usual "smart quote" / em-dash / ellipsis substitutions
- uses neighboring blocks to disambiguate when the same snippet appears twice
- single-line substring edits work - you don't need the whole line in SEARCH
- retries once with `\"` unescaped when the model over-escapes quotes in SEARCH
- refuses edits that only matched after too much fuzzy fixup, and rejects blocks
  that match in too many places - so you re-read instead of corrupting the file
- anchor a block to a line number to pin one of several identical snippets -
  `<<<<<<< SEARCH @42` (or a range `@42-50`); a stale anchor falls back to the
  normal search, so it never fails an otherwise-valid edit
- tells you on success which tolerances it had to apply (so you learn your
  SEARCH drifted), and on a miss how close the nearest match was, with `~`
  marking the lines that diverged

## Install

The remote-first quickstart is [at the top of this README](#remote-mcp-in-60-seconds). This section covers package
installation and local stdio client recipes.

```bash
cargo install winx-code-agent
```

On every platform this installs `winx-code-agent`, `winxd`, and `winx-guardian` together in `~/.cargo/bin`
(`%USERPROFILE%\.cargo\bin` on Windows). Keep the three binaries together: the adapter auto-starts `winxd`, which
starts one guardian per shell session. Every config snippet below assumes that directory is on `$PATH`; with a sterile
client environment, use the absolute path returned by `which winx-code-agent`.

Needs Rust 1.90+, bash, and a real terminal. The C#, C++, Ruby, PHP, Elixir, and Lua grammars are behind the
default-on `languages-extra` feature; `cargo install winx-code-agent --no-default-features` drops about 13 MB from
the adapter when `CodeMap` only needs the other languages. The durable daemon runtime runs on Linux, macOS, WSL2, and native
Windows 10/11 (named pipes under `%LOCALAPPDATA%\winx\run`, job objects for the shell tree, no WSL involved). On
native Windows the shell is the Git for Windows `bash.exe` (resolved from the standard install locations or `PATH`;
the WSL launcher in `System32` is never used). Without Git for Windows, Winx drives PowerShell instead (`pwsh`, else
Windows PowerShell 5.1) with the same completion contract; `WINX_SHELL=pwsh` selects it explicitly, and restricted
mode still requires bash. GitHub
Release downloads are `.tar.gz` bundles on Unix and a `.zip` bundle on Windows, each containing all three sibling
binaries.

<details>
<summary><b>Claude Code (CLI)</b></summary>

One-liner via the CLI (stdio is the default transport):

```bash
claude mcp add winx -- winx-code-agent
```

Or drop a `.mcp.json` in your project root:

```json
{
  "mcpServers": {
    "winx": {
      "command": "winx-code-agent",
      "env": { "RUST_LOG": "winx_code_agent=info" }
    }
  }
}
```
</details>

<details>
<summary><b>Claude Desktop</b></summary>

Add to your config file (`~/Library/Application Support/Claude/claude_desktop_config.json` on macOS, `%APPDATA%\Claude\claude_desktop_config.json` on Windows):

```json
{
  "mcpServers": {
    "winx": {
      "command": "winx-code-agent",
      "env": { "RUST_LOG": "winx_code_agent=info" }
    }
  }
}
```

Restart Claude Desktop after saving.
</details>

<details>
<summary><b>Codex (OpenAI CLI)</b></summary>

One-liner:

```bash
codex mcp add winx -- winx-code-agent
```

Or edit `~/.codex/config.toml`:

```toml
[mcp_servers.winx]
command = "winx-code-agent"
env = { RUST_LOG = "winx_code_agent=info" }
```
</details>

<details>
<summary><b>Cursor</b></summary>

Add to `~/.cursor/mcp.json` (or `.cursor/mcp.json` for project-local):

```json
{
  "mcpServers": {
    "winx": {
      "command": "winx-code-agent",
      "env": { "RUST_LOG": "winx_code_agent=info" }
    }
  }
}
```
</details>

<details>
<summary><b>VS Code (Copilot Chat / MCP)</b></summary>

Add to `.vscode/mcp.json`:

```json
{
  "servers": {
    "winx": {
      "type": "stdio",
      "command": "winx-code-agent"
    }
  }
}
```
</details>

<details>
<summary><b>Zed</b></summary>

Add to your Zed settings (`~/.config/zed/settings.json`):

```json
{
  "context_servers": {
    "winx": {
      "source": "custom",
      "command": "winx-code-agent",
      "args": [],
      "env": { "RUST_LOG": "winx_code_agent=info" }
    }
  }
}
```
</details>

<details>
<summary><b>Windsurf</b></summary>

Add to `~/.codeium/windsurf/mcp_config.json`:

```json
{
  "mcpServers": {
    "winx": {
      "command": "winx-code-agent",
      "env": { "RUST_LOG": "winx_code_agent=info" }
    }
  }
}
```
</details>

<details>
<summary><b>OpenCode</b></summary>

Add to `opencode.json`:

```json
{
  "mcp": {
    "winx": {
      "type": "local",
      "command": ["winx-code-agent"],
      "enabled": true,
      "environment": { "RUST_LOG": "winx_code_agent=info" }
    }
  }
}
```
</details>

<details>
<summary><b>Gemini CLI</b></summary>

Add to `~/.gemini/settings.json`:

```json
{
  "mcpServers": {
    "winx": {
      "command": "winx-code-agent",
      "args": [],
      "env": { "RUST_LOG": "winx_code_agent=info" }
    }
  }
}
```
</details>

<details>
<summary><b>agy (Google Antigravity CLI)</b></summary>

`agy` is Google's new Gemini-powered CLI (Go binary, usually at `~/.local/bin/agy`). No `mcp add` subcommand yet - it
reads MCP servers from JSON.

Edit `~/.gemini/config/mcp_config.json` (also `~/.gemini/antigravity/mcp_config.json` if you run the Antigravity IDE
alongside):

```json
{
  "mcpServers": {
    "winx": {
      "command": "winx-code-agent",
      "env": { "RUST_LOG": "winx_code_agent=info" }
    }
  }
}
```

If `winx-code-agent` is not on the agy process `$PATH`, swap `command` for the absolute path (`~/.cargo/bin/winx-code-agent` after `cargo install winx-code-agent`).
</details>

<details>
<summary><b>Continue.dev</b></summary>

Add to your `~/.continue/config.yaml`:

```yaml
mcpServers:
  - name: winx
    command: winx-code-agent
    env:
      RUST_LOG: winx_code_agent=info
```
</details>

<details>
<summary><b>Kiro</b></summary>

Add to `~/.kiro/settings/mcp.json`:

```json
{
  "mcpServers": {
    "winx": {
      "command": "winx-code-agent",
      "env": { "RUST_LOG": "winx_code_agent=info" }
    }
  }
}
```
</details>

<details>
<summary><b>Warp</b></summary>

**Settings → MCP Servers → Add MCP Server**:

```json
{
  "winx": {
    "command": "winx-code-agent",
    "env": { "RUST_LOG": "winx_code_agent=info" }
  }
}
```
</details>

<details>
<summary><b>Roo Code</b></summary>

Add to your Roo Code MCP config:

```json
{
  "mcpServers": {
    "winx": {
      "type": "stdio",
      "command": "winx-code-agent"
    }
  }
}
```
</details>

<details>
<summary><b>Other clients (generic stdio)</b></summary>

Any client that speaks stdio MCP works with this shape:

```json
{
  "mcpServers": {
    "winx": {
      "command": "winx-code-agent",
      "args": [],
      "env": { "RUST_LOG": "winx_code_agent=info" }
    }
  }
}
```

If your client launches Winx with an empty `$PATH`, swap `command` for the absolute path (
`~/.cargo/bin/winx-code-agent`).
</details>

<details>
<summary><b>Build from source</b></summary>

For unreleased changes or a custom build:

```bash
git clone https://github.com/gabrielmaialva33/winx-code-agent.git
cd winx-code-agent
cargo install --path .
```

Or build and run the complete Unix daemon bundle without installing:

```bash
cargo build --release --locked --bins
./target/release/winx-code-agent
```

For a quick in-process development run that deliberately skips `winxd` and `winx-guardian`:

```bash
WINX_EMBEDDED=1 cargo run --release
```
</details>

### Check it's wired up

List MCP tools in your client. You should see 7 entries with `full`, 5 with `coding`, 4 with `read-only`, or 2 with
`terminal`; an exact allowlist may be smaller. `EditFiles` should appear in `full` and `coding`; the five legacy edit
aliases should not. Start with `Initialize` unless a local client exposes MCP Roots and Winx bootstraps from them; preserve its
returned `thread_id`/`workspace_root` pair for every later call.

## Durable session lifecycle

The daemon runtime caps live guardians at 32 by default and uses tiered idle retention: a shell that has never run a
command expires after 30 minutes, while a used shell expires after 24 hours. A foreground command or live background
command is never removed. New guardians report their own creation, activity, and command clocks; the control-plane JSON
beside each socket is only a permission-protected cache. For protocol-1.2 guardians, Winx uses real request metadata and
the socket birth time instead of treating a recreated tmpfs metadata file as fresh activity.

```bash
# Inspect and attach
winx-code-agent list
winx-code-agent attach <thread_id> --follow

# Explicit cleanup
winx-code-agent kill <thread_id>
winx-code-agent kill --all

# Apply the tiered defaults (30 min never-used / 24 h used)
winx-code-agent prune

# Override both tiers; zero removes every idle session but preserves active commands
winx-code-agent prune --idle-seconds 0

# Reload winxd after changing lifecycle environment variables; guardians survive
winx-code-agent restart-daemon

# Print a redacted configuration/runtime report
winx-code-agent doctor

# Aggregate the latest privacy-safe tool/HTTP events and audit recovery invariants
winx-code-agent report --last 10000 --since-minutes 120

# Download the latest release bundle, verify SHA256SUMS, and swap the three binaries in place
winx-code-agent update            # --check only reports; --tag vX.Y.Z pins a release
```

`update` uses the system `curl` and `tar` (bsdtar on Windows also reads the zip bundle), installs next to the running
executable, and leaves running daemons on the old build until `restart-daemon` replaces `winxd`; guardians switch as
their sessions end. `doctor` reports `daemon_topology.last_exit`, the reason the control daemon last stopped on
purpose (a `winx.shutdown` request, a signal, or a listener failure), so a stale socket without a record means a
hard kill.

The quota and TTL are enforced by `winxd`, not just by one MCP adapter, so reconnecting clients and multiple adapters
share the same resource boundary. Under quota pressure, Winx first reclaims the oldest inactive guardian that has never
run a command; used or active shells are never sacrificed to admit a new session. If no disposable guardian exists, the
error points to the effective force-prune command: `winx-code-agent prune --idle-seconds 0`.

Adapter tool RPCs use disposable Unix connections while the negotiated channel remains an idle liveness probe. A
cancelled or timed-out framed read/write therefore cannot corrupt the next tool call, and a session reattach does not
wait behind an unrelated foreground command. Mode, workspace, and reset mutations keep bounded serialization.

A newly installed adapter upgrades an older control plane automatically when it advertises safe planned restarts; the
per-session guardians and their PTYs stay alive throughout. Protocol `1.3` introduced attach-or-create: repeating a first
call for the same key preserves the PTY, cwd, output journal, and running command. Protocol `1.4` adds
`typed_action_result`; protocol `1.5` adds optional `compact_action_output` and generation-bound actions; protocol `1.6`
adds cancellable reservations plus exact process-role/build identity. An older durable guardian remains inspectable, but `BashCommand` fails closed until that session is
removed and initialized again; Winx never reconstructs machine state from its terminal text.

## Streamable HTTP deployment

Streamable HTTP is Winx's primary interface for ChatGPT, hosted agents, remote automation, and any MCP client that cannot
launch a local stdio process. The endpoint is always `/mcp`; the default listener is `127.0.0.1:8000`.

`Initialize` returns a canonical `thread_id`/`workspace_root` pair. Every later remote stateful tool call must copy both
values unchanged. Winx validates the pair before selecting a PTY or touching a file, so a thread borrowed from another
chat/project fails closed. `workspace_root` is a session identity guard, not a containment boundary: with
`WINX_ALLOW_PATHS=/`, tools may still intentionally operate anywhere allowed by the active mode. A different project gets
its own pair through `Initialize(first_call)`; remote sessions are never silently repointed in place.

Remote first calls default to `--session-affinity workspace`: the internal key is `(principal, canonical workspace)`, so
reconnections and harmless variations such as `release_02333` versus `release_0_2_333` resolve to one guardian. Parallel
conversations from the same principal in the same repository therefore share one shell. Use `--session-affinity
conversation` to key by principal + conversation + workspace: Winx prefers `Mcp-Session-Id`, accepts a reviewed
`X-Winx-Conversation-Id` gateway header, and falls back to the supplied first-call `thread_id`. Use `thread` only when the
caller owns stable IDs and explicit cleanup.

Shared-workspace concurrency is fail-fast: while one foreground command is active, another foreground request receives a
structured `command_already_running` result instead of waiting in a hidden queue. Reattach and unrelated project sessions
remain responsive, and a rejected command is never launched later.

> [!TIP]
> The full guide covers request headers, multi-principal configuration, private tunnels, operational limits, status codes,
> durable sessions, troubleshooting, and the exact security boundary:
> **[docs/streamable-http.md](docs/streamable-http.md)**.

### Deployment profiles

| Profile                        | Credential model                               | Recommended exposure                                                                                                   |
|--------------------------------|------------------------------------------------|------------------------------------------------------------------------------------------------------------------------|
| Personal remote agent          | One chmod-600 `--token-file`                   | Loopback + private tunnel or VPN                                                                                       |
| Several clients or automations | `--principal-config` with one token per client | Loopback + authenticated HTTPS edge                                                                                    |
| ChatGPT / OpenAI products      | One dedicated principal per app                | [Secure MCP Tunnel](https://developers.openai.com/api/docs/guides/secure-mcp-tunnels) or a reviewed public HTTPS proxy |
| Local IDE or CLI               | No HTTP server; use stdio                      | Local process only                                                                                                     |

### Multi-principal configuration

```toml
# ~/.config/winx-principals.toml
[[principals]]
name = "chatgpt"
token_file = "/home/alice/.config/winx-chatgpt-token"
tool_profile = "coding"

[[principals]]
name = "automation"
token_env = "WINX_AUTOMATION_TOKEN"
allowed_tools = ["Initialize", "BashCommand", "ReadFiles"]
```

```bash
chmod 600 ~/.config/winx-principals.toml ~/.config/winx-chatgpt-token
winx-code-agent serve --http \
  --principal-config ~/.config/winx-principals.toml
```

Each authenticated principal receives its own internal namespace. The same external `thread_id` can therefore be reused
by different clients without sharing a workspace, shell, guardian, or MCP Task. Internal prefixes are translated back out
of normal results and errors before the response reaches the client. `tool_profile` defaults to `full`; an
`allowed_tools` array replaces the selected profile. The policy applies to discovery and execution, not only display.

### ChatGPT and OpenAI products

ChatGPT connects to remote MCP endpoints rather than directly launching a server on your machine. For private or local
Winx deployments, OpenAI documents the
[Secure MCP Tunnel](https://developers.openai.com/api/docs/guides/secure-mcp-tunnels) as an outbound-only path that avoids
opening inbound firewall ports. Developer Mode availability and workspace controls evolve, so use OpenAI's
[current Developer Mode guide](https://developers.openai.com/api/docs/guides/developer-mode) for the latest UI and plan
requirements.

### HTTP defaults

| Control                      | Default                                                        |
|------------------------------|----------------------------------------------------------------|
| Bind address                 | `127.0.0.1:8000`; non-loopback requires `--allow-non-loopback` |
| Authentication               | `Authorization: Bearer <token>`                                |
| Minimum token length         | 32 bytes, unless `--allow-weak-token` is explicitly set        |
| Request body                 | 16 MiB maximum                                                 |
| Request timeout              | 120 seconds                                                    |
| Concurrent requests          | 32 globally                                                    |
| Failed-auth rate limit       | 120 failed attempts/minute per source IP                       |
| Principal rate limit         | 120 requests/minute per authenticated principal                |
| Invalid authentication delay | 100 ms                                                         |
| Query token                  | Disabled; requires `--allow-query-token`                       |
| Session affinity             | `workspace`; optional `conversation` or caller-owned `thread`  |
| Never-used guardian TTL      | 1,800 seconds (30 minutes)                                     |
| Used guardian TTL            | 86,400 seconds (24 hours)                                      |

### Connector metadata

- **Name:** `Winx`
- **Title:** `Winx High-Performance MCP`
- **Description:**

> Remote-first Rust MCP runtime that gives agents durable, authenticated access to a real PTY, guarded file editing,
> token-budgeted reads, image input, and tree-sitter code navigation. Streamable HTTP supports multi-principal session and
> Task isolation; stdio remains available for local clients.

The server advertises its icon in the `initialize` handshake (`serverInfo.icons`, MCP `2026-07-28`). Source art lives in
[`.github/assets/icon.png`](.github/assets/icon.png).

> [!WARNING]
> A valid Winx principal is equivalent to shell and file access as the operating-system user. `wcgw` mode is intentionally
> powerful and `BashCommand` is not workspace-confined. Keep HTTP on loopback, prefer private connectivity, use
> `architect` or constrained `code_writer` sessions where possible, rotate leaked tokens, and stop the endpoint when it is
> no longer needed.

## Environment variables

All optional - Winx works out of the box without any of these. Boolean variables accept the same case-insensitive values:
`1/true/yes/on` and `0/false/no/off`.

| Variable                                                   | Effect                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
|------------------------------------------------------------|---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| `RUST_LOG`                                                 | Log verbosity, e.g. `winx_code_agent=info`. At `info` you get the per-call audit trail without command or file content.                                                                                                                                                                                                                                                                                                                                  |
| `WINX_LOG_FORMAT`                                          | Set to `json` for newline-delimited JSON operational logs on stderr. Leave unset for human-readable logs. This is separate from the privacy-safe usage-event sink.                                                                                                                                                                                                                                                                                         |
| `WINX_USAGE_LOG`                                           | Optional path for non-blocking JSONL `winx::usage` events. Contains tool/action, a fixed privacy-safe command category, exact build identity, principal, scoped thread, hashed request/session correlation, client, HTTP `User-Agent` product, protocol, outcome, result status, duration, and response size. Initialize events also identify created/reused transitions and context sizes. Command text, file contents, URLs, arguments, and credentials are never logged. Analyze rotated logs without modifying them with `winx-code-agent report`. On Unix files are `0600` (`O_NOFOLLOW`) and new log directories are `0700`. While set, usage events go only to this file, not stderr, unless `RUST_LOG` names `winx::usage`; without it they stay on stderr. Agent shells never inherit `WINX_USAGE_LOG*` or `WINX_HTTP_TOKEN`. |
| `WINX_USAGE_LOG_ROTATION`                                  | Usage-log rotation: `daily` (default), `hourly`, or `never`. Daily/hourly filenames receive UTC timestamps.                                                                                                                                                                                                                                                                                                                                              |
| `WINX_USAGE_LOG_KEEP_DAYS`                                 | Approximate retention window for daily/hourly usage logs. Defaults to `7`; `0` disables pruning. Ignored with `never`.                                                                                                                                                                                                                                                                                                                                    |
| `WINX_HTTP_TOKEN`                                          | Single-principal HTTP bearer token used when `--token`, `--token-file`, and `--principal-config` are absent. Prefer a token file for long-lived deployments; see the [Streamable HTTP guide](docs/streamable-http.md).                                                                                                                                                                                                                                  |
| `WINX_RUNTIME`                                             | Runtime selection: `daemon` (default) or `embedded`. Linux, macOS, WSL2, and native Windows all support `daemon`.                                                                                                                                                                                                                                                                                                                                                           |
| `WINX_EMBEDDED`                                            | Truthy value (`1`, `true`, `yes`, `on`) forcing the in-process runtime; useful as a fail-safe kill switch.                                                                                                                                                                                                                                                                                                                                              |
| `WINX_DATA_DIR`                                            | Absolute directory for all persisted data: bash state, execution history, saved contexts, and workspace stats. Unset keeps the per-store defaults under `~/.local/share`; relative values are ignored. Give `winxd` and every adapter the same value. Processes started by `cargo` in this repository default to `target/winx-data`.                                                                                                                    |
| `WINX_SOCKET`                                              | Override the Unix socket used to reach `winxd`.                                                                                                                                                                                                                                                                                                                                                                                                         |
| `WINXD_BIN` / `WINX_GUARDIAN_BIN`                          | Override daemon/guardian executable discovery. Normally unnecessary when the three release binaries remain together.                                                                                                                                                                                                                                                                                                                                    |
| `WINX_MAX_GUARDIANS`                                       | Maximum live daemon-owned sessions across all adapters. Defaults to `32`; accepted range is `1..=4096`. Read when `winxd` starts; use `restart-daemon` after changing it.                                                                                                                                                                                                                                                                               |
| `WINX_SESSION_IDLE_TTL_SECS`                               | Idle lifetime for sessions that have run a command. Defaults to `86400` (24 hours); `0` disables this tier. Active foreground/background commands are preserved. Read when `winxd` starts.                                                                                                                                                                                                                                                              |
| `WINX_UNUSED_SESSION_IDLE_TTL_SECS`                        | Idle lifetime for guardians that have never run a command. Defaults to `1800` (30 minutes); `0` disables this tier. Under hard quota pressure, the oldest inactive never-used guardian may still be reclaimed.                                                                                                                                                                                                                                          |
| `WINX_GUARDIAN_SWEEP_INTERVAL_SECS`                        | Interval between automatic guardian sweeps. Defaults to `60` seconds; accepted range is `1..=86400`. Read when `winxd` starts.                                                                                                                                                                                                                                                                                                                          |
| `WINX_NO_COMPRESS`                                         | Set to `1` to disable output compression and see raw, uncollapsed shell output (the `[winx: ×N]` collapsing is on by default).                                                                                                                                                                                                                                                                                                                          |
| `WINX_NO_REDACT`                                           | Set to `1` to disable secret redaction. By default winx scrubs high-confidence credentials (provider API keys, JWTs, PEM private keys, `user:pass@` URLs) from all tool output and saved memory, replacing each with `[REDACTED:<rule>]`. Turn this off only when you knowingly need a raw value.                                                                                                                                                       |
| `WINX_BASH_CITED_CODE`                                     | Unset: a completed `BashCommand` whose output cites a few `path:line` locations (search hits, compiler errors, tracebacks) carries those lines read through `ReadFiles`, ready for `EditFiles` `line_patch`, for ChatGPT and Codex clients; `on` enables it for every client, `off` disables it. |
| `WINX_RESULT_TEXT_MIRROR`                                  | `auto` (default) replaces text content with a one-line pointer for ChatGPT clients, whose model reads only `structuredContent` (which stays complete), roughly halving large results; `full` keeps the text in both places for every client. See the [Streamable HTTP guide](docs/streamable-http.md).                                                                                                                                                  |
| `WINX_ALLOW_PATHS`                                         | `:`-separated absolute paths the file tools (`ReadFiles`, `EditFiles`, `ReadImage`, `CodeMap`, plus hidden legacy aliases) may reach **outside** the workspace (e.g. `WINX_ALLOW_PATHS=/tmp`). Empty by default: everything stays workspace-confined. Read once at startup, so the policy is set by whoever launches the server and cannot be widened mid-session by a tool argument or a shell command. `WINX_ALLOW_PATHS=/` turns containment off entirely (every absolute path is under `/`) - the explicit way to run unconfined. Note `BashCommand` was never path-confined; this only governs the file tools. |
| `WINX_SANDBOX`                                             | Set to `1` to enable an opt-in Landlock filesystem sandbox (Linux 5.13+, EXPERIMENTAL). Confines winx and its shell to write only the workspace (the cwd at startup) plus `/tmp`, and makes the home directory unreadable, so a manipulated agent can't read `~/.ssh`/`~/.aws` or modify files outside the project. Landlock is applied before the usage-log worker, Tokio, or PTY threads are created, so they inherit the same domain. Coarse and best-effort: a command needing a path outside the allowlist fails. Degrades to a warning (unsandboxed) on older kernels. |
| `WINX_SANDBOX_RO_PATHS` / `WINX_SANDBOX_RW_PATHS`          | `:`-separated absolute paths to additionally allow read-only / read-write under `WINX_SANDBOX` (e.g. `WINX_SANDBOX_RO_PATHS=$HOME/.cargo:$HOME/.rustup` so cargo still works).                                                                                                                                                                                                                                                                          |
| `WINX_TURN_RECOGNIZER_CONFIG`                              | JSON `{"busy":[…],"awaiting_input":[…],"awaiting_approval":[…]}` of marker strings/regexes. With `recognizer:"configurable"`, lets `wait_for_turn` drive an arbitrary TUI without bespoke code.                                                                                                                                                                                                                                                         |
| `WINX_CODING_TOKEN_BUDGET` / `WINX_NONCODING_TOKEN_BUDGET` | Override the per-file token budget for `ReadFiles` (and saved memory) - raise it for large-context models. Defaults: `24000` / `8000`.                                                                                                                                                                                                                                                                                                                  |
| `WINX_READ_PARALLELISM`                                    | Blocking workers used by one batched `ReadFiles` call. Defaults to `4`; values above `32` are clamped. Results and guard-rail coverage always follow request order.                                                                                                                                                                                                                                                                                     |
| `WINX_KEEP_TAIL_PIPE`                                      | Set to `1` to keep a trailing `\| tail …` instead of stripping it. Winx truncates output server-side, so by default it drops a redundant trailing `tail` (wcgw parity).                                                                                                                                                                                                                                                                                 |
| `WINX_USE_SCREEN` / `WINX_ATTACH_TERMINAL`                 | Run the shell inside `screen`/`tmux` so you can attach to the live session. Set to `screen`, `tmux`, or any truthy value; Winx prints an attach hint on `Initialize`.                                                                                                                                                                                                                                                                                   |
| `WINX_OPEN_CONTEXT`                                        | Set to `1` to open the saved context file in your default app after `ContextSave`.                                                                                                                                                                                                                                                                                                                                                                      |
| `WINX_SHELL`                                               | Set to `zsh` to run the session under zsh instead of bash (opt-in; bash stays the default). Falls back to bash if zsh isn't on `PATH` or the mode is restricted. An absolute path selects that exact shell binary; `WINX_SHELL_ARGS` appends whitespace-separated arguments (for example `-i --login`). On native Windows the default is the Git for Windows `bash.exe`. `pwsh` or `powershell` selects PowerShell 7 (Windows PowerShell 5.1 as the Windows fallback); restricted mode always keeps bash. |
| `WINX_SERVER_INSTRUCTIONS`                                 | Extra operator instructions appended to the MCP handshake and every `Initialize` response, after Winx's built-in orchestration contract.                                                                                                                                                                                                                                                                                                                |

## Verifying releases

Each GitHub release contains the platform artifact, its `.sha256` file, an aggregate `SHA256SUMS`, and a CycloneDX JSON
SBOM. The workflow also publishes GitHub artifact attestations for the binaries and the SBOM relationship.

```bash
sha256sum --check winx-linux-amd64.tar.gz.sha256
sha256sum --check SHA256SUMS
```

## Hacking on it

```bash
cargo fmt --all -- --check
cargo check --all-features --locked
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --all-features --locked
cargo +1.90.0 check --all-features --locked
cargo package --locked
cargo bench --bench performance --locked --no-run
cargo deny --all-features check
cargo audit --deny warnings
cargo +nightly fuzz build
```

To compare the ordered `ReadFiles` batch path with one versus four blocking workers on the current machine:

```bash
cargo bench --bench performance --locked -- read_files_batch
```

Criterion reports throughput and latency for both `workers/1` and `workers/4`. Treat absolute numbers as machine-specific;
use the same host and power profile when comparing revisions. For production latency, enable `WINX_USAGE_LOG` and aggregate
the metadata-only `duration_ms`, `response_bytes`, `batch_items`, and `worker_limit` fields described in the HTTP guide.

CI runs these contracts in dedicated jobs, including the ignored real-PTY/TUI tests on Linux. If you touch PTY, terminal,
BashCommand, file editing, authentication, or persistence, run the focused regression suite before the full matrix.

Robustness is also fuzzed and model-checked:

- **proptest** feeds arbitrary/adversarial bytes into the live terminal emulator, the ANSI stripper, and the exit-code
  parser, asserting they never panic and stay within the viewport. (This is how we found - and worked around - a vt100
  underflow on tiny grids and a reflow panic on column shrink that would otherwise take a whole session down.)
- **loom** exhaustively model-checks the session pin counter (the lock-free guard that keeps an in-flight session from
  being LRU-evicted) across every thread interleaving. It's behind a feature so it doesn't perturb the normal build:

  ```bash
  cargo test --features loom --lib loom_
  ```

## Scope and principles

Winx is an enthusiast project built around problems observed in real use, not a feature checklist.

- **Integrate, don't replace.** Winx complements terminal agents, Herdr, and Eulix instead of reimplementing them.
  Integrations are optional and configured by the operator.
- **Evidence before features.** Changes come from friction measured in real sessions (privacy-safe usage telemetry and
  `winx-code-agent report`) and land with regression tests.
- **A small, stable surface.** Nine tools, profiles to trim them, and hidden compatibility aliases instead of breaking
  renames.
- **Safe by default.** Loopback binding, strong tokens, redaction, and guarded edits are defaults; widening access is an
  explicit operator choice.

Winx is not an agent, an IDE, a terminal multiplexer, or a code indexer.

## A note on security

Winx supports local stdio and remote Streamable HTTP. Anything connected to either transport can read files, edit files,
and run shell commands with the capability granted by the selected mode - the same blast radius as giving the client a
terminal. HTTP extends that reach beyond the local process boundary; read the
[Streamable HTTP deployment guide](docs/streamable-http.md) and [SECURITY.md](SECURITY.md) before exposing it.

Two things are on by default to reduce the blast radius: **secret redaction** scrubs high-confidence credentials
from all tool output and saved memory (`WINX_NO_REDACT=1` to disable), and the PTY shell's whole process group is
killed on teardown so background jobs it spawned don't leak.

If you want a tighter leash:

- `architect` mode disables writes and most commands;
- `code_writer` mode lets you allowlist commands and write globs;
- `WINX_SANDBOX=1` enables an opt-in Landlock filesystem sandbox (Linux): writes are confined to the workspace
  plus `/tmp`, and the home directory is unreadable, so a manipulated agent can't read `~/.ssh`/`~/.aws` or modify
  files outside the project.

[SECURITY.md](SECURITY.md) has the disclosure process and threat model.

## License

MIT – Gabriel Maia ([@gabrielmaialva33](https://github.com/gabrielmaialva33))
