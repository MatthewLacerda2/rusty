# MCP bridge — drive the engine from Claude Code

"Blender-MCP, but for game development" (#288). The `session-mcp` binary speaks the
[Model Context Protocol](https://modelcontextprotocol.io) over stdio, so an external
agent (Claude Code) attaches to the engine *natively* — listing tools, calling them,
and reading the API reference — instead of piping raw command lines.

## Two modes: embed vs attach

The same bin runs in either of two modes, both driving the *same* evaluator:

- **embed** (default) — boots its **own** headless edit-mode world in-process and
  evaluates against it. There is **no window**: ideal for an agent authoring or
  play-testing logic solo.
- **attach** (`--attach [<addr>]`, #307) — forwards every tool call to a **running
  window's** command socket (#282) instead, so the agent drives the **live, rendered**
  world you are watching on screen. This is the "open the engine yourself, then tell
  Claude to drive it" workflow.

Attach mode **holds no connection when idle** and reconnects on each call, so a window
you close and reopen is picked up transparently by the next tool call — no manual
reconnect. Claude Code does not auto-restart an stdio MCP server that exits, so the
bridge deliberately stays up and reports an in-band error (*"no rusty engine reachable
…"*) when the window is down, rather than exiting.

## It is the same one evaluator

There is no second engine API. The bridge is a **third framing** over the engine's
single evaluator, exactly parallel to the two that already exist:

- `session` — line-Lua-in / line-JSON-out over stdin/stdout.
- the windowed command channel — the same protocol over a socket.
- `session-mcp` — the same `Session::eval`, exposed as MCP stdio JSON-RPC.

Every tool call ultimately runs one line of the rusty Lua API against the live world,
so the MCP surface, the console, and the headless session can never drift apart. The
server is pure Rust (only `serde_json` + std), synchronous, single-threaded, and runs
the session in-process — no subprocess, no async runtime, no extra dependency.

## What it exposes

<!-- lint: allow(doc-pointer) MCP's JSON-RPC method names, not repo paths -->
**Tools** (`tools/list`, `tools/call`):

- `eval` — evaluate one line of the rusty Lua API against the live world, in edit
  mode or Play, and return the result. This is the full control surface:
  create/edit/inspect entities, author assets, save scenes, step the sim, etc.
  Argument: `line` (string).
- `snapshot` — return a JSON snapshot of the live world (entities, components,
  transforms, play state). A convenience wrapper for `Debug.Snapshot()`; no arguments.

**Scene backups.** The editor window backs up each scene with unsaved edits on entering
Play and every 120 s, into `cache/scene-backups/` under the project root, so a crash or a
power cut loses at most two minutes of edits. A headless session writes none. Opening a
project, in either mode, logs a warning for each scene whose newest backup is newer than
its last save, naming the backup; `Scene.Load(Editor.RestoreBackup(path))` restores it
and `Editor.DismissBackup(path)` turns it down
([`api/Editor.md`](api/Editor.md), *Scene backups*).

**A crash** (a panic, a lost GPU device) is on stderr and, in an editor or a `dev` player
with its frame log on, a `crash` record in the newest file of the project's `saved/logs/`,
which is where to look when the editor was opened from the launcher and has no stderr
(`Debug.FrameLog{ channel = "crash" }`, [`api/Debug.md`](api/Debug.md), *The frame log*).

**Importing a project** is an `eval` too: `Assets.Refresh()` in edit mode imports
audio, converts every model and compresses every image into the project's import cache
(`docs/api/Assets.md`; during Play the models and images wait for Stop). A headless
`play` or `bench-scenes` run never compresses a texture on its own, so on a project the
editor never opened, import it once before measuring memory or load there. `make import
PROJECT=<dir>` does the models and images from the command line (not the audio), saying
first that it writes into the project.

**rusty bench** (#942) — the editor's project picker (Unity Hub's Projects page) as
tools, so an agent manages projects without the window. They share the picker's code
(`core::project::bench`) and the user's recent list (README § Game projects):

- `bench_list` — the projects opened before, most recent first: `name`, `path`,
  `opened_at` (Unix seconds), `ago` ("3 days ago") and `missing` (the folder is gone).
- `bench_create` — make the project `name` under the folder `parent`, the editor's
  *New Project*: the same checks (a plain name, an empty or new folder) and the same
  skeleton and `project.rusty`. It goes to the top of the list but is not opened.
- `bench_open` — open the project at `path` (one holding `project.rusty` or
  `assets/`). One last opened by a newer engine, or by a branch build, is reported
  in-band instead of opened; call again with `confirm: true` to open it anyway (the
  picker's *Open anyway*). A project an older engine last opened opens at once: an
  engine upgrade, which the answer's `upgrade` reports (the line naming the `git log`
  of what changed; `null` otherwise, in both modes). In **embed** mode the bridge then drives that project: like Unity's *Open
  Project*, the current one closes (its unsaved scene edits are lost: a headless session
  keeps no backup) and a fresh session
  boots on the new root's boot scene (the editor's last scene, then the startup
  scene, then an empty one, #1618), exactly as `--project <path>` would. In
  **attach** mode the window can't change project from here, so the answer carries
  `relaunch`, the command that starts the editor on it.
- `bench_forget` — take `path` off the recent list. The folder is left alone.

Each answers with JSON text. Paths are best absolute: a relative one resolves against
the open project's root.

A tool whose Lua *fails* reports the error in-band (`isError: true` with the message
as text), per MCP convention — the agent sees it and recovers, the server stays up.

<!-- lint: allow(doc-pointer) MCP's JSON-RPC method names, not repo paths -->
**Long calls report progress** (#1999). A `tools/call` (or any request) whose
`params._meta.progressToken` is set, as the MCP spec's progress utility has it, gets
a `notifications/progress` for that token for each progress line a bake prints while
the call runs (`Lighting.Generate()`, `Lighting.Bake()`, `Probe.Bake()`, …: every 5 s
within a step, `docs/api/Lighting.md`), `progress` counting the lines and `message`
the line itself, then its response as always. Attached to a window, the server asks
the window for the lines over its socket only for such a request. A request without
a token gets none. Whether the notifications keep a call alive is the client's
choice: a client such as Claude Code aborts a tool call that has sent nothing for
30 minutes, and the MCP TypeScript SDK resets that clock on progress only when its
caller opts in (`resetTimeoutOnProgress`); whether Claude Code sends a token at all
is unverified. **The reliable path for a long bake** is attached to the editor:
`Lighting.GenerateAsync()` returns at once, `Lighting.IsRunning()` reads `false`
once it ended, and `Lighting.GetBakeStatus()` says how (done, failed with why,
refused), each a short call of its own. The bake runs to its end with the
screen locked or the window minimised: the editor steps it on the frames it does
not draw (on Linux not yet tried, `docs/api/Lighting.md`).

**Engine warnings come back in-band.** When the engine warned or errored while a
call ran (an asset it skipped, a mesh collider it dropped), the `eval` or `snapshot`
result carries a **second text block** after the answer, starting `engine warnings:`
with one warning per line; the first block stays the answer, so a snapshot's JSON
still parses. Headless, it holds everything raised since the previous call (the first
call also gets what the boot raised, `--project`'s engine upgrade line among it);
attached to a window, what was raised while that call's line was evaluated, the rest
showing in the window's console. A warning that repeated in a row is shown once with
its count, `… (×3)`.

**Resources** (`resources/list`, `resources/read`):

- `rusty://game-guide.md` — the game guide, `docs/game-agent.md` (#1313): the engine's rules
  for an agent building a game (the five kinds, determinism in scripts, the project layout,
  headless scenarios, how to file an engine finding) and a short manual for this MCP. A game
  project's `CLAUDE.md` points at it, so the engine's half of the instructions ships with the
  engine and never goes stale in a game. Read from the checkout on each request.
- `rusty://scripting-api.md` — the full Lua API reference (`docs/api/`, assembled into one
  document by `scripting::api_doc`), read from the engine checkout on each request so it is always
  the checkout's current doc (#931: an embedded doc rebuilt the crate on every doc edit). The agent
  reads it to learn the namespaces and functions available to `eval`.

**Server instructions.** The `initialize` answer carries a short `instructions` string
(MCP's server instructions) naming both resources and saying to read the game guide first.
It is a pointer only: Claude Code truncates long instructions, so the guide is never
inlined there.

The transport is MCP stdio: newline-delimited JSON-RPC 2.0. **stdout carries only
JSON-RPC** — engine logs go to stderr or the in-memory console, never stdout.

## The call log

`session-mcp` appends one JSON line per tool call it serves, in embed and in
`--attach` mode (an attached call is logged once, by the `session-mcp` that answered
the agent, not again by the window). Other requests (a ping, a tool listing) are not logged.

- **Where:** `saved/logs/mcp-<n>.jsonl` of the project the process works in, beside the
  frame log. An embedded (headless) `session-mcp` writes to the project it opened
  (`--project <dir>`, else `./project`). An `--attach` one never opens a project (the
  window exposes no project path), so it writes to the project in its own working
  directory, normally the game project the agent's client started it in. With no project
  there, both write to `$XDG_CACHE_HOME/rusty/logs/` (else `~/.cache/rusty/logs/`).
- **Rotation:** three files of up to 30 MB. When the newest would pass 30 MB the oldest
  is deleted and a new one starts, so the log holds about 90 MB. Two `session-mcp`
  processes on one project append whole lines under a per-write lock.
- **A record:** `t` (wall-clock ms since the epoch, when the call arrived), `ms` (how
  long it took), `tool`, `params` (the arguments, whole), `ok`, `error` (when `ok` is
  false: the engine's error text or the protocol error), `result` (the first 4 KiB of
  the text result) with `result_bytes` (its full size; a non-text block is named by
  kind and size, never inlined), `session` (one id per process) and `mode`
  (`headless` or `attach`).

```
jq -c 'select(.ok == false or .ms > 1000) | {t, tool, ms, error, params}' saved/logs/mcp-*.jsonl
```

The clock lives in this dev-only layer; nothing here reaches the sim.

## Running it

```
# embed (own headless world):
cargo run --bin session-mcp --features dev                 # boot the project's boot scene
cargo run --bin session-mcp --features dev -- --empty      # start from an empty scene
cargo run --bin session-mcp --features dev -- <scene>      # boot a specific scene
cargo run --bin session-mcp --features dev -- --project <dir> [<scene>|--empty]

# attach (drive a running window):
cargo run --bin session-mcp --features dev -- --attach          # default socket
cargo run --bin session-mcp --features dev -- --attach <addr>   # explicit socket
```

`--project <dir>` (embed mode) opens that game project (README § Game projects): its
folder becomes the working directory, so the engine's project-relative asset and scene
paths resolve against it. Without it the bridge opens `./project`. It may sit before
or after the scene argument, and a scene path is relative to the project root.

`--attach` resolves the **same** socket address the window binds (so they always agree):
`$RUSTY_CMD_SOCK`, else `$XDG_RUNTIME_DIR/rusty.sock`, else `/tmp/rusty.sock`. Pass `--attach <addr>` to override.
The window must be built with `--features dev` for its socket to exist.

## Registering it with Claude Code

A game project needs no registering: a `dev` build's edit-open writes the project's
`.mcp.json` (README § Game projects), which Claude Code offers the first time it starts
in the folder. It registers two servers, both a built `session-mcp` of the checkout
(`<checkout>/target/<profile>/session-mcp`): `rusty` in attach mode (`--attach`, the editor
window) and `rusty-headless` in embed mode (`--project <root>`). They run the binary,
not `cargo run`: from a game folder cargo would ignore the checkout's
`rust-toolchain.toml` and `.cargo/config.toml` and cold-build the engine past Claude
Code's server startup timeout, so build it once (`cargo build --features dev --bin
session-mcp --bin rusty`, the editor beside it so the window `rusty` attaches to is as
new as the server). Use one at a time: two worlds saving the same scene overwrite each
other. The engine owns only those two entries under `mcpServers`, keeping any other
server and key in the file; the paths are absolute, so each edit-open rewrites them to
this machine's checkout. An entry whose `command` already names a `session-mcp` under
this checkout's `target/` (say `target/release/session-mcp`, set by hand for faster
bakes) keeps that `command`, and only its `args` are refreshed. Any other entry gets the
`session-mcp` beside the binary doing the open (a release `rusty` writes
`target/release/`), or, when that profile has none, the first of `target/debug/` and
`target/release/` that does, else `target/debug/` (#2024).

To register it by hand instead, build a dev binary once, then point Claude Code at it:

```
cargo build --bin session-mcp --features dev
claude mcp add rusty -- /path/to/rusty/target/debug/session-mcp --project /path/to/project
```

Or run it straight from source (no separate build step):

```
claude mcp add rusty -- cargo run --quiet --bin session-mcp --features dev -- --project /path/to/project
```

Either way, Claude Code launches the bridge as an MCP server and gains the `eval`,
`snapshot` and `bench_*` tools plus both resources — the same engine an editor user
would drive, minus the window.

### Attaching to a window you can watch

To have the agent drive the engine **in front of you**, open the window yourself and
register the bridge in **attach** mode:

```
# 1. open the editor window on a project (its command socket binds once a
#    project is open; without --project, pick one in the project picker first):
cargo run --bin rusty --features dev -- --project /path/to/project

# 2. register the bridge in attach mode (build once, or run from source):
claude mcp add rusty -- /path/to/rusty/target/debug/session-mcp --attach
```

Now `eval`/`snapshot` mutate the **live, rendered** world: create an entity and it
appears in the viewport; `Lighting.Bake()`, the inspector-equivalent setters, and
Play/Step all drive the world on screen: `Editor.EnterPlay()` presses Play,
`Editor.ExitPlay()` presses Stop. A play-test pauses first and resumes last:
`Time.Pause()`, `Editor.EnterPlay()`, `Time.Step(n)` / `Input.*` / `eval` /
`snapshot`, `Editor.ExitPlay()`, `Time.Resume()` ([`api/Editor.md`](api/Editor.md)). Close and reopen the window freely — the next
tool call reconnects, and you never have to `/mcp reconnect`.

Outside Play the window draws **on demand** and sleeps otherwise, as Unity's Scene and
Game views do. Each command wakes it, so an `eval` that moves an entity shows without
touching the mouse, and its reply never waits on input. Game time doesn't run while it
sleeps: outside Play, `Time.frameCount` counts the frames drawn, not the time passed.
