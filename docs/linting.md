# Linting & the commit gate

Programmatic, no AI in the loop. `make gates ALL=1` runs every check below; the commit
hook runs the fast ones. `tools/lint` writes its result to `.lint/report.txt` so an
agent can read exactly what failed.

## The commit gate in brief
`make gates` runs the gates the branch's diff can break, fastest-failing first
(`make gates ALL=1` runs everything CI blocks on). **The long test list runs once, on
GitHub**: before readying, a coder runs `quick-gates`, `scripts` when it is planned, `clippy` and the tests of the
module folders it changed and those it wrote, pushes, and runs `make ci-wait` until it says
green. `make help` lists the verbs and `make check` is the fast edit loop.

- **The hooks** (activated once per clone by `make setup`): the commit hook runs
  formatting and the size gate only, so it stays under a second; the push hook runs
  rustfmt on both crates, `tools/lint` included. Neither runs clippy or the tests
  (*Where it runs*, below).
- **`make ci-wait`** (`.github/scripts/ci_wait.py`) dispatches `ci.yml` and `lint.yml` on the
  branch's pushed head, with the merge base as `base` so they run its plan, unless something
  built that head already. It waits nine minutes at most and then says what is still going:
  that is not green, so call it again. A finished run is green by `make mergeable`'s own
  judgement, or it names each red job and the failing lines of its log. It needs an open
  pull request (a draft), and can be called again from a restarted session.
- **The ready hook** (`.claude/hooks/ready-gate.sh`, a Claude Code `PreToolUse`
  hook in `.claude/settings.json`): a tool call that would ready a pull request is refused
  unless the checkout is clean, its `HEAD` is the PR's head, and the steps `make gates`
  plans for the diff (every gate, `make test` by its parts, when it cannot place one) are
  proved there. **A green CI run proves every step it ran** (`merging/verdict/head.py`, the
  code of `make mergeable`): one that really built, of this diff's plan, on the head or on a
  commit only clean merges of `main` followed. On a diff of Markdown alone CI skips most of
  `quick-gates`, so that stamp is still asked. A red run on the head refuses whatever is
  stamped, a runner outage aside, and so does a GitHub that does not answer. **Without a run,
  the stamps prove it**: each gate verb that passes stamps `target/gates/<gate>` with the
  commit it ran on (`.github/scripts/gate_stamp.py`). A stamp holds while the branch's own commits after it cannot break its
  gate; one they can runs again over them alone (`ARGS=--since=<sha>`, stamped
  `<gate>.since`, never enough without the full run at `<sha>`; the `dev` test
  parts only as a whole set since one commit, their shards being numbered after
  the filter). The refusal
  names each missing gate and its command; `RUSTY_READY_WITHOUT_GATES="<reason>"` in
  the command lets it through and puts the reason in the transcript
  (`.github/scripts/ready_gate.py`).
- **How CI proves a pull request.** Readying starts no run: `ready_for_review` is
  not among `ci.yml`'s and `lint.yml`'s triggers (`make scripts` holds it,
  `.github/scripts/tests/ruleset/test_reporting.py`), and the ready hook is the guard against a
  false "my gates pass". What merges is proved by a green `ci` and `lint` run of
  exactly its tree: the merge queue's push of a head it merged `main` into, its
  dispatch of both workflows on a head it takes without pushing that nothing built,
  at the take or once a draft's run in flight then ends unbuilt (with `base`, so only what the diff can break runs, as in a pull request's run;
  `merging/queue/proof.py`), or a train's `merge-train/*` dispatch (its `base` is
  the `main` it is built on, so its members' union). A proof
  dispatch (`gh workflow run ci.yml --ref <branch>`) on a head holding `main` is
  that run already. The required checks `ci-gate` and `lint-gate` report on every
  head from the run of the event that brought it, a draft's included (green,
  nothing built), so `make mergeable` is what tells a built head from one that
  is not.
- **What the gates hold:** files ≤ 300 lines and test/fixture files ≤ 150; rustfmt;
  clippy with `-D warnings` on the default, `dev` and no-editor player builds (the
  policy lives in `Cargo.toml`'s `[lints]`, not in flags); the layer table, equal to
  the crates' manifests, with no sim crate depending on the platform or a display
  crate (cargo then holds every edge: a crate names only what it depends on); the
  determinism guard (clippy's `disallowed-*` bans, and only a platform module's root
  may opt out).
- **Nothing is grandfathered.** A file over its cap is split, not excused; no gate
  reads a baseline file, and an exception a check needs is written inline with its
  reason. The one committed list of numbers, `coverage-baseline.txt`'s floors, is checked by no
  gate: the coverage run (`coverage.yml`, on request) reports a module below its floor as a signal.

## What's enforced
<!-- sorted: each check is one row, so two branches adding a rule land on different lines (#1409) -->
| Check | Tool | Rule |
|---|---|---|
| Active in the hierarchy | `tools/lint -- --rules` (`active-self`) | **hard gate**: outside `crates/ecs/src/`, no non-test line of `src/` calls `is_active_self(` — systems ask `World::is_active_in_hierarchy`, so an inactive parent hides its subtree; what shows or stores the own flag takes `// lint: allow(active-self) <why>` (#1363) |
| Agent docs keep their shape | `tools/lint` (the size gate: `claude-md`, `skill`, `agent`, `history`) | **hard gate**: every tracked `CLAUDE.md` is ≤ 300 lines, every tracked file of a skill folder (`.claude/skills/<folder>/`) ≤ 500 and every subagent definition (`.claude/agents/<name>.md`) ≤ 60, every line counted; a `SKILL.md` opens with the frontmatter Claude Code loads it by (`name` = its folder, ≤ 64 of `[a-z0-9-]`; `description` non-empty, ≤ 1024 characters), and a skill folder has one; a definition opens with `name` (= its file's stem), a non-empty `description` and a concrete `model` (never `inherit` or absent), only keys Claude Code documents, and the definitions the pin table names exist on their pinned model; no issue or PR number (`#123`, `owner/repo#123`, `…/issues/123`, `…/pull/123`) or `YYYY-MM-DD` date in them. Runs on Markdown-only PRs too; exceptions are `<!-- lint: allow(<rule>) <why> -->` (*Agent docs*, below) |
| Asset writes tell the caches | `tools/lint -- --rules` (`asset-write`) | **hard gate**: a non-test line of `src/` outside `crates/core/src/fs/` that calls `fs::write(`, `File::create(`, `.save(<arg>)` or any `write_atomic(` (#2005; a whole identifier, outside string literals) has a `note_written` later in its function, or `// lint: allow(asset-write) <why>` (a file no path-keyed cache reads) (#1220) |
| Bind groups are named, not numbered | `tools/lint -- --rules` (`bind-group-index`) | **hard gate**: a `set_bind_group` in a non-test line of `src/` whose first argument is a number literal fails; the solid path names `render::gpu::groups` (`GLOBAL`, `SCENE`, `MATERIAL`, `DRAW`), any other pass a `const` of its own beside it. A real exception takes `// lint: allow(bind-group-index) <why>` |
| `cfg!(test)` is no switch | `tools/lint -- --rules` (`cfg-test-switch`) | **hard gate**: no production line of a crate's `src/` holds a `cfg!(…)` naming `test` — it is true only in the crate's own unit tests, so every other crate's tests and `tests/` silently get the shipped behaviour; a switch another crate's tests need is a test hook armed at run time (`crates/CLAUDE.md`, *Test hooks*), and one only the crate's own tests need takes `// lint: allow(cfg-test-switch) <why>` |
| CI job headroom | `main-health.yml` (`.github/scripts/ci_headroom.py`) | **signal**, never a gate: after every `ci` run on `main`, a job that ran to an end in more than three quarters of its own `timeout-minutes` (read from `ci.yml` at the run's own commit; a matrix job by its slowest entry) files one `infrastructure` issue per job, and comments there when a later run's time moved by a minute or more; it never closes it, the PR that brings the job down does; a lost read files nothing, and no limit read fails its step (`continue-on-error`) (#2276) |
| Code smells | clippy (`clippy.toml`) | **hard gate**: `cargo clippy --all-targets -- -D warnings` (default, `--features dev`, and `--no-default-features` — the editor-free player build), plus `tools/lint` itself (#935) |
| Comment cap | `tools/lint` (the size gate: `comment-cap`) | **hard gate**: the comments of one `.rs` or `.lua` file hold at most 100 words, of a `.wgsl` file 200, over every such file in the repository; no allow excuses it. *Comments*, below |
| Comment echoes its module | `tools/lint` (the size gate: `comment-echo`) | **hard gate**: a `.rs` file's `//!` header of one line says more than the file's path and the names it declares, and is no bare pointer to a doc; an inline allow with a reason excuses it. *Comments*, below |
| Comment history | `tools/lint` (the size gate: `comment-history`) | **hard gate**: no comment in a `.rs`, `.lua` or `.wgsl` file, no comment line a Rust string carries for another file, and no line of a `.py`, `.md`, `.txt` or `.toml` file under `crates/`, `engine/` or `games/` names one of this repository's issues or pull requests (`#` and three or more digits, `issue #` or `PR #` and any number, or its issue URL); an inline allow with a reason excuses its line and the comment block it heads. *Comments*, below |
| Comment path | `tools/lint` (the size gate: `comment-path`) | **hard gate**: a `.rs`, `.lua` or `.wgsl` file's first comment does not open with the file's own path; an inline allow with a reason excuses it. *Comments*, below |
| Comment signals | `make comments-signal PATHS=…` (`tools/lint -- --comment-signals`) | **signal**, never a gate: under the paths named, a comment sentence said at two sites of one crate, one a page of `docs/` already says, and a block opening on a fragment. *Comments*, below |
| Comment width | `tools/lint` (the size gate: `comment-width`) | **hard gate**: no comment line in a `.rs`, `.lua` or `.wgsl` file is longer than `rustfmt.toml`'s `max_width`, but for a marker's line and a line whose excess is one token too long for a comment line of its own; it flags the line, it does not wrap it; an inline allow with a reason excuses its line and the comment block it heads. *Comments*, below |
| Comment-only diff | `make comment-only` (`tools/lint -- --comment-only`) | a tool mode, not a gate: fails when the branch changes more than comments since its merge base with `origin/main`. *Comments*, below |
| Component completeness | `tools/lint -- --components` | every first-class component has all 4 axes (field, Add Component entry, inspector card, API namespace), or a written waiver (`WAIVERS`) |
| Converters report, never log | `tools/lint -- --rules` (`converter-log`) | **hard gate**: no code line of a converter under `crates/asset/src/convert/` (every module, folder or single file, but the cache's own `mod`, `converter`, `depends`, `fingerprint`, `gate`, `lock`, `record`, `stage`, `stale`, `texture_ref` and `tests`) names `log::` or a bare logging macro — a converter returns what it skipped in `Converted` and fails on anything else, and `convert::refresh` alone warns; each converter's root carries `#![deny(clippy::let_underscore_must_use, clippy::unused_result_ok, clippy::print_stdout, clippy::print_stderr)]`, wrapped or not, so clippy refuses a dropped `Result` and a print there (#1172) |
| Dead `pub` items | `make dead-pub` (`tools/lint -- --dead-pub`) | **signal**, never a gate: a `pub` item across a crate boundary is never dead to rustc, and every module is a crate. On a copy under `target/dead-pub/` the fold rebuilds one crate for the check: each member crate is mounted as a `pub(crate)` module of the root's lib (its `rusty_<m>` names rewritten to `crate::<m>`, as a path or bare, its dependencies moved to the root), and every bin and the integration suite fold in too, so a use from another crate still counts. The report lists items nothing uses, items only tests use (a test seam may be fine), and unused imports apart (#940, #1003), by their real `crates/<m>/…` paths. It builds for the host only, so a finding in a file with a platform `cfg` (or in a module declared under one) is listed under *Platform-gated*: check it on that platform before narrowing (#1092). On GitHub it is `cargo-test.yml`'s `dead-pub` job, on request, the report in its job summary; the job goes red when no report came out, including when the fold found nothing to make crate-private (a layout it does not know), and `main-health` files that on `main` (#1205) |
| Dead-pub fold names | `tools/lint -- --rules` (`fold-names`) | **hard gate**: every file the dead-pub fold rewrites (each member's `src/`, each `[[bin]]`, `tests/`) names its sibling crates and the lib in a form the fold can rewrite, read with the fold's own tokenizer (`dead_pub::names`), so a pull request learns what the on-request job would only find later; it flags a whole crate re-exported by a `pub` item and the lib named alone (`use rusty;`, `use rusty::{self};`); a bare name outside a crate position is left alone; no allow (#2433) |
| Dependency locks | cargo-deny (`deny.toml`) | **hard gate**: every git dependency is pinned by `rev` (`required-git-spec`); `nalgebra` only through the physics stack and no `cgmath` — glam is the one math crate (#975) |
| Depth runs one way | `tools/lint -- --rules` (`depth-direction`) | **hard gate**: outside its two homes (`rusty_scene::camera::depth`, `render::gpu`'s `depth`), a non-test line of `src/` that spells a depth compare (`CompareFunction::Less…` / `Greater…`), a projection (`directx::perspective` / `orthographic`) or a depth clear (`LoadOp::Clear(` a number) fails; it names `gpu::depth::NEARER` / `NEARER_OR_EQUAL`, `camera::depth::perspective` / `orthographic` or `gpu::depth::CLEAR`. A shadow map's own ordinary depth takes `// lint: allow(depth-direction) <why>`. Shaders are not scanned (*Rules*, below) |
| Device threads are joined | `tools/lint -- --rules` (`device-thread`) | **hard gate**: a non-test line of `crates/render/src/` that starts a thread (`thread::Builder`, `thread::spawn`) outside `gpu/device_thread.rs` fails: a thread still in the driver when the process exits crashes it, so one that calls the device is a `DeviceThread`, stopped and joined on drop. One that never calls the device takes `// lint: allow(device-thread) <why>` (*Rules*, below) |
| Directory size | `tools/lint -- --rules` (`dir-size`) | **hard gate**: no directory under `src/` holds more than 12 source files directly in it (tests and its `mod.rs` aside); cluster by responsibility into subfolders, or a flat registry of one file per public unit says so with an inline `// lint: allow(dir-size) <why>` in its `mod.rs` (`crates/script/src/api/`). The ≲10 aim prints as a signal (#1367) |
| Docs point at what exists | `make size` (`doc-pointer`) | **hard gate**: in every tracked `.md` but `vendor/`'s, outside fenced code, a backticked path starting at a top-level folder is tracked or gitignored, every `` `make <verb>` `` is a root `Makefile` target, a backticked or linked `.md` file followed by an italic *Section* has a heading or bold lead by that name, and CLAUDE.md's API namespaces each have a `docs/api/` page; placeholders pass, anything else takes `<!-- lint: allow(doc-pointer) <why> -->` (*Doc pointers*, below) |
| Editor errors reach the developer | `tools/lint -- --rules` (`dropped-result`) | **hard gate**: no non-test line of `crates/editor/src/` or `crates/shell/src/editor/` drops a call's value with `let _ =` or ends a statement in a bare `.ok();` without `// lint: allow(dropped-result) <why>`: an editor action reports its failure through `editor::report::failed`, the console line the REPL prints for an API call's error (#2618) |
| Editor↔API parity per op | `tools/lint -- --rules` (`api-parity`) | **hard gate**: every `edit::authoring::<module>::set_*` op a non-test line of `crates/editor/src/` names is also named from the API side — a named setter's call in `crates/script/src/api/`, an `op!`/`with!`/`group!` row of the field table `Component.Set` writes through (`edit::authoring::fields`), or a post effect's own row or knob table (#1467) — so anything the inspector writes, Lua can; an editor-only op takes `// lint: allow(api-parity) <why>` at its `fn`, and an allow on an op Lua reaches or no inspector names is stale and fails (#1368) |
| Editor↔shared-op parity | `tools/lint -- --parity` | every first-class component's inspector card routes its mutations through a shared `edit::authoring` op (never direct field writes through the #344 accessor guard) |
| Entity ids from Lua | `tools/lint -- --rules` (`entity-arg`) | **hard gate**: in `crates/script/src/api/`, a Lua callback never takes an entity (`id`, `…_id`, `parent`, `child`, `target`, `entity`, `body`, `canvas`) as a bare `u32` or `Option<u32>`: it takes `api::entity_arg::EntityArg`, so a `nil` id reads as a missing entity and fails a write with the verb's name (#1383) |
| Every binary starts with `rusty::init()` | `tools/lint -- --rules` (`binary-init`) | **hard gate**: the first code line of `fn main` in `src/main.rs`, `src/bin/<name>.rs` and `src/bin/<name>/main.rs` is `rusty::init();`, which starts the logger and, in a `dev` build, warns when `engine/` is not the content the binary was built with (`core::project::engine_content`); a binary that calls `rusty::logging::init()` instead never warns and its run reports read as unstamped. A real exception takes `// lint: allow(binary-init) <why>` on its `fn main` line |
| Every ECS write is stamped | `tools/lint -- --rules` (`ecs-write`) | **hard gate**: a non-test line of `crates/ecs/src/` that borrows a hecs column mutably (`get::<&mut …>`, `query_one::<(&mut …)>`, `query_mut`) or reshapes the store through `inner.` (`spawn`, `despawn`, `insert`, `remove`, `clear`, …) fails, since a write that skips `World::touch` stamps no change and every change-log consumer misses it; each funnel line, and `World::derived_mut`, takes `// lint: allow(ecs-write) <why>` (#1705) |
| File length | `tools/lint` | <= 300 lines: every line of a `.rs` file, the lines of code of a `.py`, `.lua` or `.wgsl` one (docstrings, comments and blank lines free, #926, #1015); nothing grandfathered |
| Finite authoring floats | `tools/lint -- --rules` (`sanitize`) | **hard gate**: every `pub fn set_*` under `crates/edit/src/authoring/` that takes a float (an `f32`/`f64`, a glam vector, or a float struct such as `Curve`) passes it to a `scene::rules` function (a bare `pub fn`: a `rules::sanitize` helper or a bound such as `rules::lens::hold_fov`) at a position that rule holds, or a sibling setter of its file; a rule taking floats and holding none (a pass-through) fails too, so NaN and `±inf` from Lua or the editor take the field's fallback and never reach a field; a value checked another way takes `// lint: allow(sanitize) <why>` (#1361) |
| Fix proof | `make fix-proof PR=<n>` (`.github/scripts/fix_proof.py`; CI's `fix-proof` job) | **hard gate** on a pull request that closes an issue labelled `bug` (its `Closes #N` lines), passing at once on any other: the merge base with only the PR's test files laid over it (Rust `*_tests.rs`, `tests.rs`, `.rs` under a `tests/` folder, and a file of any name that only tests build, reached through a `#[cfg(test)] mod` alone, a new one's `mod` line copied from the fix; not an inline `mod tests { .. }`, which shares its file with the fix; Python under `.github/scripts/tests/` and `tools/launcher/tests/`; Lua under `tests/`, through the Rust tests naming it) runs only the tests those files add or change (Rust in the cargo workspace that builds the file: the engine's at the root with `--features dev`, `tools/lint`'s in `tools/lint/`), and at least one must fail there, or its file not compile or import (the test reaches the fix's code; a file that only its declaration makes a test file, holding no test `fn`, is a helper and proves nothing that way: one that does not build there is taken back out, to the merge base's copy or empty when new, and the tests still run; nor does a new module that holds no test). Fails "these tests pass without the fix, so they do not prove it", naming them: make one fail without the fix (assert the behaviour the bug broke, not a value that holds either way). A PR changing no test fails too, and one whose changed tests are inline in a source file is told to move them to a file of their own. `make gates` says it early on a branch named for a bug issue (`<N>-slug`) that has commits and no test to run, from git alone, without failing. The exception is a line of the description, `Fix proof: none: <why>` (a GPU-only or real-window bug a container cannot reproduce, a fix whose test is the existing suite), printed as it passes. A build broken outside the test files is no verdict (exit 2). Locally it builds in a worktree under `.claude/worktrees/` with its own `target/` |
| Folder grouping | `tools/lint -- --rules` | **hard gate** (`prefix-group`): no three sibling `.rs` files share a first word (`nav_agent.rs`, `nav_obstacle.rs`, …); make it a subfolder and drop the prefix (#934) |
| Full component literals in tests | `tools/lint -- --rules` (`full-literal`) | **hard gate**: test code builds a first-class component with `..rest` or a constructor, never a literal naming every field (#663, #976) |
| Function ("endpoint") length | clippy `too_many_lines` + `tools/lint -- --determinism` | **hard gate**: `too-many-lines-threshold = 50` (`clippy.toml`), denied crate-wide in `Cargo.toml`'s `[lints]`; its one exception, `Renderer::assemble`, is locked (`ESCAPE`, #961) |
| Fuzz target compiles | `make fuzz-check` (`.github/scripts/fuzz_gate.py check`: `cargo check --manifest-path fuzz/Cargo.toml --locked --target-dir target/fuzz`) | **hard gate**: `fuzz/` is its own workspace, so no other gate builds it; this checks it on the pinned stable toolchain, `--locked` to a `fuzz/Cargo.lock` it first derives from the root `Cargo.lock` (`make fuzz-lock`; gitignored, so nothing drifts), and fails if that derivation moves a shared package off the root's version. A second cold engine build, so CI's `fuzz-check` job and `make gates ALL=1` build only when the diff matches `ci.yml`'s `fuzz` filter (the one list both read; a dispatch without `base`, proof or scheduled, always; the merge queue's, with `base`, by the filter), and say they skipped otherwise; `make fuzz-check` by name always builds. The fuzz-only crates (`libfuzzer-sys`, `arbitrary`) are pinned exactly in `fuzz/Cargo.toml` |
| Import workers warn held | `tools/lint -- --rules` (`held-warn`) | **hard gate**: no code line of a module a `asset::cook::par::map` closure reaches (`held_warn::REACHED`: `crates/asset/src/` `clusters`, `cook/sub`, `flat_normals`, `gltf/anim`, `gltf/import`, `lightmap_uv/`, `obj_import`, `tangents`) names `log::` or a bare logging macro: it warns through `rusty_core::warn_held!`, which the caller says after the join, in item order, under its own quiet flag and log capture (#2332) |
| Lint exceptions carry a reason | clippy `allow_attributes` + `allow_attributes_without_reason` | **hard gate**: an exception is `#[expect(lint, reason = "…")]` (outer `#[allow]` is denied; a module-root `#![allow]` still needs its `reason`), and an expectation that no longer fires fails too (#961) |
| Lint gates and rules are wired | `make test-lint` (`gates_tests.rs`, `rules/wiring.rs`) | **hard gate**: every row of `gates::GATES` and of `rules::RULES` is run, through the entry point the tool dispatches, over a scratch repository it must flag, and must report the planted file; a row with no such case fails naming it, so a gate emptied to "no findings" or no longer reached cannot stay green |
| Local gate = CI gate | `unittest` (`make scripts`, `test_gate_mirror.py`) | **hard gate**: every command a `GATES` recipe runs appears in a step of `ci.yml`/`lint.yml`, and every clippy run passes nothing after `--` but `-D warnings` (#964); a suite CI splits with `--partition` across a matrix names every shard of the split once, each `--partition` reads `count:${{ matrix.shard }}` in a job whose one-line split it read, and every shard runs the GPU and OIDN canaries (`test_shards.py`, #2264) |
| Merge helpers | `unittest` (`make scripts`) | **hard gate**: `.github/scripts/tests` pass — `make mergeable` judges every merge, and the ruleset's required checks (`make ruleset`, #491) cannot tell a draft's run from a ready one (#486) |
| Mesh buffers are written through their accessors | `tools/lint -- --rules` (`mesh-buffer-write`) | **hard gate**: outside `crates/asset/src/` (the importer, on buffers it owns alone) and `crates/components/src/mesh/geometry.rs`, no line (tests too) calls `.vertices.edit(` or `.indices.edit(`: an edit in place goes through `MeshComponent::vertices_mut` / `indices_mut`, which renew the revision and give the mesh a GPU slot of its own (#2351) |
| Module layering | `tools/lint -- --layers` | **hard gate**: the declared table (`tools/lint/src/layers/table.rs`) equals the workspace's manifests (each row's `deps` and `uses` are its crate's `[dependencies]`), rows run bottom-up, no sim crate depends on a platform one or names a display crate (the `wgpu` and `egui` families: `wgpu`, `wgpu_*`, `egui`, `egui_*`), not even as a dev-dependency, no sim crate's dev-dependency is a platform sibling, no dev-dependency reaches up, `test-support` names no sibling and no display crate, and nothing declared is unused (#724, #938, #494) |
| No render code only without `dev` | `tools/lint -- --rules` (`gpu-default-only`) | **hard gate**: in `rusty-render`, every crate its `dev` turns on (transitively, from the manifests) and every crate with an in-crate `gpu_` test, no production line holds a `cfg!(…)` naming `feature = "dev"`, and no line, test code included, starts a `cfg`/`cfg_attr` attribute (wrapped or not) whose `not(…)` names it — the default suite leaves the GPU tests to the `dev` one, so such code would be drawn by none (#2352) |
| No schedule | `make scripts` (`test_workflow_hygiene.py`, `NoSchedule`; `health/test_watched.py`; `test_full_run.py`) | **hard gate**: no workflow has a `schedule:` trigger; what must run whole on `main` is `make full-run` (`.github/scripts/full_run.py`), a batch's last step, which dispatches `ci.yml` and `lint.yml` with no `base`, waits, and names each run not green with its failed jobs (#3288). `main-health.yml`'s `workflow_run.workflows` equals `main-health.sh`'s `WATCHED`; a dispatch on `main` made with a person's login reaches it, one a workflow's `GITHUB_TOKEN` made fires no `workflow_run` (#2778) |
| No shared process state | clippy `disallowed_methods` + `tools/lint -- --determinism` | **hard gate**: `std::env::{set_var, remove_var, set_current_dir}` are banned crate-wide in `clippy.toml`, tests included, since `cargo test` runs every in-crate test in one process; production opts out inline with a reason (`project::open`), and `--determinism` keeps the three on the list (#977) |
| No subprocesses | `tools/lint -- --rules` (`subprocess`) | **hard gate**: no line of `src/` names `std::process::Command` — the engine starts no other program but Blender, to convert a `.blend` while authoring, and `git`, which a debug build asks for its checkout's commit; a real need takes `// lint: allow(subprocess) <why>` (#975) |
| Nothing temporary | clippy `dbg_macro`/`todo`/`unimplemented` + `tools/lint -- --rules` (`markers`) | **hard gate**: the three are denied in `Cargo.toml`'s `[lints]` (and `tools/lint`'s); a marker word (`TODO`, `FIXME`, `XXX`, `HACK`) in a scanned `.rs` file fails — an unfinished thing is an issue (#935) |
| One atomic write | `tools/lint -- --rules` (`atomic-write`) | **hard gate**: no line of `src/` outside `crates/core/src/fs/` names `fs::rename` — a file a reader may open is written through `core::fs::write_atomic` (or its unsynced twin `write_cache`, for a cache the engine re-makes); a rename that moves rather than writes takes `// lint: allow(atomic-write) <why>` (#1129) |
| One counted GPU path | `tools/lint -- --rules` (`gpu-ops`) | **hard gate**: outside `crates/render/src/gpu/ops.rs` and test code, no line of `crates/render/src/` calls wgpu's `.begin_render_pass(`, `.begin_compute_pass(`, `.submit(`, `.create_bind_group(`, `.create_texture(`, `.write_buffer(`, `.write_texture(`, a copy (`.copy_buffer_to_buffer(`, `.copy_texture_to_texture(`, `.copy_texture_to_buffer(`) or `.clear_buffer(` — the renderer goes through `CountedEncoder` / `CountedQueue` / `CountedDevice`'s `counted_*` helpers, which feed the frame's `render_passes`, `compute_passes`, `submits`, `bind_groups_created`, `textures_created` and `buffer_writes` rows (#2341), a texture write's bytes to the staging bound, `Staging` (#2372), and every write's destination to the camera stages' write check. A pipeline goes through `gpu::pipelines::cache`'s `CachedDevice` the same way (`.cached_render_pipeline(`, `.cached_compute_pipeline(`), which passes the engine's pipeline cache |
| One dependency graph | `make feature-split` (`.github/scripts/feature_split.py`) | **hard gate**: no dev-dependency turns on a feature the normal build lacks, so `cargo test` never rebuilds a shared crate (#552, #979; `docs/testing.md`) |
| One drawn light mode | `tools/lint -- --rules` (`drawn-mode`) | **hard gate**: outside `crates/render/src/clusters/unbaked.rs` and test code, no line of `crates/render/src/` calls `light_mode(` or `effective_mode(` — a pass reads what a light is drawn as from `clusters::drawn_mode`, which previews a `Baked` light no bake holds yet; the bake crates read the light's own mode (#2522) |
| One fullscreen triangle | `tools/lint -- --rules` (`fullscreen-triangle`) | **hard gate**: no `.wgsl` under `engine/` but `fullscreen.wgsl` spells the triangle's `(i << 1u) & 2u`; `#import fullscreen` and call `fullscreen::triangle` / `uv` (#1370) |
| One logger a test binary | `tools/lint -- --rules` (`one-logger`) | **hard gate**: a package whose manifest names `rusty-logging` never names `rusty_test_support::logs`; its tests read warnings through `rusty_logging::init_for_tests` and `rusty_logging::forward` |
| One name table per enum | `tools/lint -- --rules` (`named-enum`) | **hard gate**: no file of `src/` hand-writes both a parse (`fn parse(_: &str) -> Option<Self>` in an `impl T`, or a free `fn parse_*(_: &str) -> Option<T>`) and a name (`fn name`/`fn as_str(self) -> &'static str`, or a free `fn *_name(_: T) -> &'static str`) for one type, nor a `const`/`static` table of `(T, &str)` pairs — a script-facing enum declares its names once with `core::named_enum!`, which writes `ALL`, `name`, a case-insensitive `parse`, `Display` and its serde (#1478); a parse that does more takes `// lint: allow(named-enum) <why>` (#1329) |
| One player tree | `make player-tree` (`.github/scripts/player_tree.py`) | **hard gate**: the shipped player's resolution (`cargo tree -p rusty --no-default-features -e normal`) reaches no `egui*`, no `rusty-editor`, and no `rusty-dev`; clippy on that feature set only proves the code never names them, while a manifest can still link one (a member's dependency without `optional`, `crates/CLAUDE.md`) |
| One world space | `tools/lint -- --rules` (`world-space`) | **hard gate**: outside `ecs::world_space` and `components::transform`, no engine code line decomposes a matrix (`to_scale_rotation_translation`), names the retired `compute_world_matrix` / `world_matrix(` / `parent_world_matrix`, or folds a Transform over `ancestors(` — world space is read from `ecs::World`'s world API; test code is not scanned, and converting file data takes `// lint: allow(world-space) <why>` (#1196) |
| Order-free lists stay sorted | `tools/lint -- --rules` (`sorted`) | **hard gate**: a list under a `// sorted: <why>` (or `<!-- sorted: <why> -->`) marker stays in order up to its first blank line, so two branches adding entries touch different lines (#911) |
| Patched crates are used | `tools/lint -- --rules` (`patch-unused`) | **hard gate**: `Cargo.lock` holds no `[[patch.unused]]` table, which cargo writes, silently, when the graph asks for a version a vendored crate is not and the registry's stock crate is built instead (for `vendor/lua-src`, Lua without its determinism patch); the message names the crate, the version asked for and the vendored one, and says to rebase `vendor/<crate>` as its `PATCH.md` says; no allow |
| Physics body changes are counted | `tools/lint -- --rules` (`body-table`) | **hard gate**: a non-test line of `crates/physics/src/` that calls `.set_body_type(`, or `.insert(` / `.remove(` on `bodies`, fails, since the character controller sweeps a cached copy of the body table remade only when its change counter moves; go through `PhysicsWorld::insert_body` / `remove_body` / `ControllerBodies::retype`, which bump it and carry `// lint: allow(body-table) <why>` (#2061) |
| Physics sync borrows only to write | `tools/lint -- --rules` (`physics-borrow`) | **hard gate**: a non-test line of `crates/physics/src/` that borrows a rapier body or collider mutably (`bodies`/`colliders` with `.get_mut(`, `.iter_mut(`, or an index under `&mut` or before a `.set_` call or an assignment) fails, since rapier marks whatever is borrowed modified, written or not, and the full and incremental syncs then step differently; borrow through `physics::writes::body_to_write` / `collider_to_write`, which compare first; the two helpers take `// lint: allow(physics-borrow) <why>` (#1798) |
| Post effect completeness | `cargo test` (`render::postfx::effects::completeness`, #1467) | **hard gate**: every effect in `render::postfx::effects::POST_EFFECTS` has its settings (a `PostProcessingComponent` field, or a `CameraComponent` field named after it for a camera effect), its authoring row, its `Graphics.*` registrar, its Inspector section, a `<!-- effect: <name> -->` section in `docs/api/Graphics.md` naming each knob's tween path, and, when player-facing, a `GraphicsOption` of its name with a row in the doc's *Player options*; each composite texture it declares is bound in the assembled composite, at its place (#1473); and no layer lists an effect the renderer lacks. A must-flag test removes each part in turn |
| Proptest seed | `make scripts` (`test_workflow_hygiene.py`, `ProptestSeed`) | **hard gate**: `ci.yml`'s gates pin `PROPTEST_RNG_SEED` and the full run of `main` (`make full-run`, `random_seed=true`) leaves it random (#1800), while a proof dispatch keeps the pin, and `make test` and `make test-one-process` run on that same number, read from `ci.yml`, never copied (#1852): a probe made a prerequisite of each verb reads the seed its recipe sees, and a Makefile that drops the export or copies another number must flag; `make test-explore` is the local **signal** that draws fresh seeds |
| Proptest seeds replay | `tools/lint -- --rules` (`orphan-seeds`) | **hard gate**: every `proptest-regressions/<path>.txt` under the root or a `crates/<name>/` has its `<path>.rs` in a sibling folder holding a `lib.rs` or `main.rs`, the only place proptest reads it from; a seed left behind by a module's move to its crate, or by a renamed or deleted test, fails and the message names where it goes; no allow |
| Pushed = built | `tools/lint -- --rules` (`ignored`) | **hard gate**: no scanned `.rs` file may match a `.gitignore` pattern, tracked or not; no allow (#935) |
| Ranged editor drags | `tools/lint -- --rules` (`drag-range`) | **hard gate**: a `DragValue` under `crates/editor/src` bounds its range with `.ranged(..)` (`editor::widgets::DragRange`), never egui's `.range(..)`, which also rewrites an out-of-range value just by selecting the entity (#1158); an editor slider is built by `editor::widgets::slider`, never a bare `egui::Slider::new(`, whose default clamping does the same (#1444); a real need takes `// lint: allow(drag-range) <why>` |
| Ray queries in one shader | `tools/lint -- --rules` (`ray-query`) | **hard gate**: no `.wgsl` under `engine/` but `rt/query.wgsl` calls a ray query builtin, since a release build runs them without wgpu's check; trace through `rt::trace`; no allow (#3278) |
| Root targets build no test harness | `tools/lint -- --rules` (`root-tests`) | **hard gate**: the root `Cargo.toml`'s `[lib]` and every `[[bin]]` say `test = false` and its `[package]` says `autobins = false` (a binary cargo found under `src/bin/` on its own would get a harness; undeclared, `orphan-module` names it), and no root `src/` file holds a test gate (`#[cfg(test)]`, `#[test]`), since no harness would build it; each harness was one more rustc run and link against the whole engine on every `cargo test`, running nothing; the root's tests are `tests/`; no allow (#2202) |
| Rust API reference | rustdoc | **hard gate**: `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps` (both feature sets) — no broken intra-doc links, no public docs linking private items; name a private item as plain `code`, not a link |
| Rust files are compiled | `tools/lint -- --rules` (`orphan-module`) | **hard gate**: every scanned `.rs` file is a crate root (a target's `src_path` in `cargo metadata` of the root, `fuzz/` and `tools/lint/` workspaces, so a `path =` target counts), is reached from one by `mod` as rustc resolves it (`name.rs` or `name/mod.rs`, under `a/` for a declaring `a.rs`, inline `mod a { mod b; }`, `#[path]`, a `mod` under `#[cfg]` included), or is named by `include!` / `include_str!`; rustc, clippy and rustfmt are silent about a file no `mod` names, and its tests stop running; a file built another way says why on its first line with `// lint: allow(orphan-module) <why>` |
| Self-naming headers | `tools/lint -- --rules` (`self-path`) | **hard gate**: a source file's first `//!` line (a shader's first `//` line) that opens with a path under `src/`, `crates/`, `tests/`, `tools/`, `fuzz/`, `engine/` or `.github/` (a bare word too, when it names a directory of scanned files) names the file itself; a `mod.rs` may name its directory (`crates/edit/src/prefab/`). No header, or one opening with prose, is fine (#1654) |
| Shared process | `make test-one-process` (`cargo test --features dev --tests`) | **signal**, never a gate: the `dev` suite with every test of a binary in one process, so a test leaking process-wide state (a moved working directory, a `static` left set), which nextest's process per test hides, is named; `test-static-write` (below) catches the commonest leak, a test writing a `static`, before the merge (it broke the mutation baseline four times while cargo-mutants ran `cargo test`, #1844). On GitHub on request, both feature sets: `gh workflow run cargo-test.yml --ref <branch>`, filed by `main-health` when red on `main` (#1338) |
| Shipped platforms only | `tools/lint -- --rules` (`platform-cfg`) | **hard gate**: the only platform a `cfg(…)` / `cfg!(…)` / `cfg_attr(…)` in a scanned `.rs` file, or a member manifest's `[target.…]` table, may name is Linux (`target_os = "linux"`, bare or under `not` / `all` / `any`) — rusty ships for Linux, so an arm for another platform is deleted and Linux-only code stays marked |
| Sim determinism | clippy `disallowed_methods`/`disallowed_types` + `tools/lint -- --determinism` | **hard gate**: clock reads, OS/unseeded RNG and `std`'s randomly seeded hash maps are banned crate-wide in `clippy.toml`; only a platform row's `mod.rs` may opt out, and the ban list must stay whole (#757, #764) |
| Sim panic-freedom | clippy `unwrap_used` + `tools/lint -- --rules` (`unwrap-deny`) | **hard gate**: every sim row of the layer table carries `#![deny(clippy::unwrap_used)]` at its `mod.rs`, and no sim file lifts it; bare `.unwrap()` banned in production (test code exempt via `allow-unwrap-in-tests`, which `--determinism` keeps set); no `allow`/`expect` of `unwrap_used` anywhere (`ESCAPE`, #961) (#195, #962) |
| Skipped tests | `tools/lint -- --rules` (`skip`) | **hard gate**: `#[ignore]` / `#[cfg_attr(…, ignore)]` needs `// lint: allow(skip) <why>` (#935) |
| Stored formats declare themselves | `tools/lint -- --rules` (`stored-format`) | **hard gate**: a non-test file of `src/` that reads or writes a file (`fs::write`/`read`/`read_to_string`, `File::open`/`create`, `OpenOptions`, `write_atomic`, `written::write`) and either calls `serde_json::to_*`/`from_*` (wherever the type is derived) or names `serde_json`/`serde::` in a directory whose code derives `Serialize`/`Deserialize` is covered by a `//! stored-format: <the file>` marker (its own, or a `mod.rs`/`<dir>.rs` above it), which `make review-level` reads to list the change among the paths where a miss costs most; each IO line of a file that touches disk for another reason takes `// lint: allow(stored-format) <why>` (#1966) |
| Style | rustfmt (`rustfmt.toml`) | `cargo fmt --check` |
| Supply chain | cargo-deny (`make deny`) | **hard gate**: advisories, bans, sources and licenses (`deny.toml`); the license allow-list is read for every dependency and for rusty's own crates, so a member without `license.workspace = true` fails as unlicensed |
| Tagged engine warnings | `tools/lint -- --rules` (`log-tag`) | **hard gate**: every engine warning or error in `src/` (`log::warn!` / `log::error!`, an imported bare `warn!` / `error!`, `log!` at `Level::Warn`/`Level::Error`) opens its message with its module, `[Asset] …`, since those records reach the console and the session/MCP replies (#1139); a message that is not a literal takes `// lint: allow(log-tag) <why>` |
| Test / fixture file length | `tools/lint` | <= 150 lines (every measured file under a `tests/` or `fixtures/` directory, whatever its language, a standalone `*_test.rs` or `test_*` file, and a `*_tests.rs` with no source beside it); a `<x>_tests.rs` **sibling** of `<x>.rs` (or of a `<x>/` module directory) shares the 300-line source cap |
| Test files named for behaviour | `tools/lint -- --rules` (`tool-named-test`) | **hard gate**: a test file whose name starts with `survivor`, `mutant` or `mutation` is renamed for what its tests prove; a module whose subject carries the word takes `// lint: allow(tool-named-test) <why>` on its first line |
| Test games use every UI part | `tools/lint -- --rules` (`ui-coverage`) | **hard gate**: every UI component (a `ui::` row of the `first_class!` registry) and every script in `engine/scripts/ui/` is named by a test game's recipe or scripts, so no part of the UI goes untested in every game unnoticed; an exception takes `lint: allow(ui-coverage) <why>` on its registry row or in its script |
| Test hook lines are true | `tools/lint -- --rules` (`test-hook-line`) | **hard gate**: an item or module a comment calls a test hook is called outside tests by no other crate, and the crates its line names after the phrase do name it, a call counted only when its path resolves into the hook's crate through the file's `use`s; *Rules*, below, says what it cannot see |
| Test source shape | `tools/lint -- --rules` (`test-inner-cfg`, `test-user-workspace`, `test-gpu-entry`) | **hard gate**: no inner `#![cfg]` in `tests/`, no user workspace in tests, a GPU only through `headless_or_skip` (#980) |
| Test temp dirs | `tools/lint -- --rules` | **hard gate** (`test-temp-dir`): test code writes under `rusty_test_support::temp::dir()` (in-crate) / `crate::temp::dir()` (`tests/`), never a bare `std::env::temp_dir()` (#999) |
| Tests write no process-wide static | `tools/lint -- --rules` (`test-static-write`) | **hard gate**: a test line, or a production line inside a `fn` documented as a test hook, never writes a `static` declared outside a `thread_local!` (`.store(`, `.swap(`, `.fetch_*(`, `.compare_exchange*(`, `.set(`, `.get_or_init(`, `.write()`, or a `.lock()` guard written through, a rustfmt-split chain included): the one-process run shares it between every test of the binary; keep the state on the value, in a `thread_local!` or in a child process, or take `// lint: allow(test-static-write) <why>` (#2422) |
| Tests | nextest + `cargo test --doc` (`make test`) | **hard gate**: the engine's tests and doctests, both feature sets; the GPU tests run on lavapipe, in the `dev` set (`docs/testing.md`, *Which suite runs the GPU tests*). In CI, `build-test` runs as seven parallel jobs, the default suite and the `dev` suite in six shards, each with the timeout to itself (#2264), over the tests the diff can break (*What the gates run*) |
| `tools/lint` stays std-only | `make test-lint` | its `Cargo.lock` names one package, itself (#935) |

## The `*_tests.rs` sibling rule
The tight test cap exists to discourage over-splitting a bundle of `#[test]`s. But a
`<x>_tests.rs` file sitting next to its `<x>.rs` source is the *opposite* — it is that
one source's dedicated, single test home. Forcing it under the 150-line cap pushes the
overflow back into an inline `#[cfg(test)] mod tests`, so the same source ends up tested
from *two* places. To keep cohesion, a `<x>_tests.rs` **sibling** shares its source's
300-line cap (source + sibling read as one logical unit); the standalone `*_test.rs`
(singular), `tests/`, and `fixtures/` forms keep the tight 150-line cap (#211).

The source has to be there (#960): the gate grants the 300 cap only when `<x>.rs` or a
`<x>/` module directory sits beside `<x>_tests.rs`. A `_tests.rs` with no source of
that name — a second test file mounted with `#[path]`, a `gpu_tests.rs` testing its
directory's `mod.rs` — is a standalone test file at 150. Past that, merge it into the
source's real sibling, give it a sibling (split the code it tests into `<x>.rs`), or
split it by responsibility.

## What the size gate scans
The full scan (`make size`, CI's `lint` job) reads the whole repository: every
`.rs`, `.py`, `.lua` and `.wgsl` file git can commit, the root `build.rs` and the test
games under `games/` included, so the size caps and the comment checks read one file
set. `assets/` is not read: it is gitignored, the open project's seeded and baked
copies. `vendor/` is not read either: it holds patched dependencies as their upstreams
wrote them (`size::VENDORED`; each folder's `PATCH.md`). Until #535 it walked only `src/`,
so oversized integration-test files passed unseen, and until #541 it skipped `tools/`,
so the lint crate itself could drift past the cap. Any `target/` directory (cargo
build output, e.g. `tools/lint/target/` or `fuzz/target/`) is never descended into.
It measures what can be committed (#1373): git lists the tracked files and the
untracked ones `.gitignore` doesn't exclude (`git ls-files --cached --others
--exclude-standard`), so what the engine seeds into a gitignored folder (the UI
kit's scripts and the default shader it copies into the fixture project's
`assets/`) never counts, and a new file is measured before it is added. Where git
can't list them (a tarball with no `.git`) it walks the disk from the root, past
`target/`, `__pycache__/`, every hidden folder but `.github/` and each root folder
the root `.gitignore` anchors whole (`/project/`, `/out/`: a `/<name>/` rule, read
from the file, not a list), and says so in its report, as it does when the agent docs go unchecked for the same reason. Each file
is judged and named by its path in the repository, so a checkout under a `tests/`
folder gives no source file the test cap.
The code gates (rules, layers, determinism, components, parity) keep
walking the disk: they check what cargo compiles, and an ignored `.rs` file is
compiled all the same, which is the file the `ignored` rule flags.
The commit hook checks whatever `.rs`, `.py`, `.lua`, `.wgsl` and `.md` files are staged, wherever they live (a `.md` only when it is an agent doc, below).

## Run it
```
make gates     # the gates the diff can break, fastest-failing first; ALL=1 runs everything
make quick-gates  # the seconds-long gates and self-checks (all but HEAVY_GATES)
make ci-wait   # the whole plan on GitHub, on the pushed head, waited for
make check     # the fast edit loop: formatting, size gate, dev-feature clippy
make help      # every verb, and each gate on its own (make size, make clippy, …)
```
`make gates` (by way of `quick-gates`) starts with two self-checks. **`target-dir`** asks cargo where it
builds and refuses to run when that is outside the worktree: a target dir shared
between worktrees lets one branch's artifacts stand in for another's, so a green
run would not prove *this* branch compiled. **`inventory`** fails when a Makefile
target documented `## [gate]` is missing from the `GATES` list, or the other way
round, so the gate list cannot silently lose a gate. `GATES` is `QUICK_GATES` plus
`HEAVY_GATES` (the Makefile lists them), defined as exactly that and held by
`make scripts`; a cold run passes a cloud tool call's limit, so there a step runs at a
time (`make gates STEP=<step>`), and the tests, which a coder leaves to CI, in `make test`'s parts
(`default<k>`, `dev<k>` and `doc`, as many of each as the Makefile's `DEFAULT_SPLIT`
and `DEV_SPLIT` say; they nest in CI's shards, held so by `make scripts`).

## What the gates run
Nobody runs a test for what already worked and the change does not touch, so
`make gates` plans from the branch's diff against `origin/main`
(`.github/scripts/gate_plan.py`, run by `gate_run.py`): `quick-gates` always; `scripts` when the diff touches the tooling or what
its tests read;
`clippy` and `doc` over the workspace when any `.rs` changed; the tests the changed files
can break, in `make test`'s parts; `fuzz-check` and `deny` when
their inputs changed. The root `.gitignore`
adds no step: `tools/lint`, in `quick-gates`, is the one gate that reads it. 

**A crate is not the unit; the module folder is** (`gate_modules.py`). A changed `.rs` runs:
- **its folder's tests**: `ibl/realtime/refresh.rs` runs `ibl::realtime::`. A folder's other
  subfolders are units of their own;
- **the tests of the files that name what it exports**, in any crate, one step out
  (`gate_names.py`): an item only it defines, a path through its module, a Lua function it
  registers called from a test's script, the binary it is. A name several files define is
  followed by its path, from other crates too (`rusty::dev::screenshot`). A test helper that
  names it runs the tests that use the helper. A dependent crate runs for a name,
  never because it depends on the change;
- **the smoke set in place of a name's users** when more than 30 files say the name
  (`Renderer`), or the file is a crate's root, or no test names the change or what names it
  elsewhere: a few whole-frame
  and whole-session tests, listed with a reason each in `gate_modules.SMOKE`;
- **the whole crate** where that takes under a minute: every crate but `rusty-render`,
  `rusty-dev` and the root package (`gate_modules.NARROWED`, with the times measured).

**A test that reaches a changed type only through Lua** (`gate_lua.py`) names no Rust item:
`Lighting.ApplySky(SKY)` decodes a `Sky`. So each `struct`, `enum` or `type` whose declaration
a changed `.rs` moves (a serde type holding it too) is followed to the functions of
`crates/script/src/api/` that say it, or call one of `crates/edit/src/authoring/` that does,
to the names those register, and to the tests whose string literals say one
(`Lighting.ApplySky`). A name built with `format!` runs its whole namespace's callers. A body
or comment edit moves no declaration and adds nothing. A side that is missing runs more: every
type of a new file counts as changed, and with no base commit every type of every changed source,
which the plan says. Not followed: a type only a macro puts in its holder (`catalog!`'s ops), a type more than 30 API
files reach (`Scene`), and a call that sits in a `.lua` file a test loads.

A folder with no test runs those of the nearest folder over it that has some. A file in
`rusty-render` that builds a pipeline also runs the test that counts them all, and a file of
any crate that derives or writes `Serialize` or `Deserialize` runs `scene_roundtrip`, which loads the
kept scenes and names no type. Both run beside the smoke set, never in its place.
**A shader** (`gate_shaders.py`) runs the tests of the modules that load it, through whatever
`#import`s it, `rusty-shadergen` whole and any test that reads the file; one past 10 loaders
(`common.wgsl`), or whose loaders no test stands for, runs the smoke set. **A test game** runs its own play test and the
tests that generate it, `games/shared/` and the generator every game's; the code that plays
them (`tests/gpu/test_games/mod.rs`, its budget) plays the heaviest, `grove`; **no other change
plays one** (`docs/testing.md`, *Test games*). A file of `tests/` runs its module and
the files that use it (`gate_suite.py`), or the smoke set when most of the suite does
(`tests/play.rs`). **A root test that holds a list or a serde shape of another crate's**
(the scene format's fingerprint, the Lua surface against `docs/api/`) names what it
checks in its own source, `//! guards: crates/components/src/, crates/scene/src/`
(folders or files, several lines add up): a changed `.rs` under one runs that test's
module, and `make scripts` refuses a path that does not exist (`gate_readers.py`). A
new test of that kind carries the line; no check can tell which tests are of that kind.
A `mod.rs` of only `mod` and `use` lines runs no test but the layout
guard, so keep helpers out of `tests/gpu/mod.rs`. **Markdown that code reads** (`docs/api/`, `docs/game-agent.md`,
`game_claude.md`) runs the tests that read it, found by the string literals naming
it (`gate_readers.py`): a test's module, a production reader as if it had changed and the
tests that name it, every gate for a shared test helper. A change it cannot place
(a manifest it cannot narrow, the lockfile, the toolchain, cargo's or nextest's config, the `Makefile`, a
workflow, a fixture, a new folder of `engine/`) runs every gate, and says which path and
why. **One change to `.config/nextest.toml` adds no test** (`gate_config.py`): to the filter
of an override whose only other key is `success-output` (the printed list a new GPU
tolerance test joins), or to its comments; the plan says so. A timeout, a test group, a
profile, an override added, moved or with another key, or a side that cannot be read or
parsed, still runs every gate.

**A `Cargo.toml`** (`gate_manifest.py`) is read the same way, both sides parsed and compared,
so a comment or a reordering adds no test. A member whose own `[dependencies]`,
`[dev-dependencies]` or `[features]` differ, with `Cargo.lock` unchanged, runs its tests and
those of the crates that depend on it, whole, with `clippy` (the default, `dev` and player
builds) and `doc`. In the root's manifest, a member's own `[profile.<any>.package.<member>]`
table added, removed or changed only in `opt-level` or `debug` runs that member's tests, whole,
with `clippy` and `doc`, and not its dependents': the two keys change how fast it runs and what
a backtrace shows, not what it computes. What those tables may say, `test_dev_profile.py`
holds in `scripts`. Everything else still runs every gate: the lock, any other change to the
root's manifest (`[workspace.dependencies]`, the root's features, the rest of `[profile.*]`: a
profile's own keys, `"*"`, an outside crate's table, a member's `debug-assertions`), another
table of a member, a member added or removed, a side that cannot be read, and a change to what
an outside crate is asked to build (`features`, `default-features`, a `crate/feature`), which
cargo unifies over crates that do not depend on the one edited. `fuzz-check` still follows
`ci.yml`'s `fuzz` filter, which names every manifest.

**The tooling's own tests** (`make scripts`: `.github/scripts/tests/`, `tools/launcher`,
`tools/breaker`) run when the diff can change their answer (`gate_scripts.py`), in `make
gates` and in `lint.yml` alike: a path under `.github/`, `.githooks/`, `.claude/` or `tools/`,
the `Makefile`, this page, a file a test says it reads (`# reads: engine/icon/, Cargo.toml`
in its source: files, or folders by their closing slash), an engine source that a test of
today's repository names, and a source whose `#[serde(default = "...")]` functions moved,
which `.cargo/mutants.toml` lists. The list is held: `run_tests.py`, which runs them a process
a core, watches the files they open and fails on one no rule places, saying what to write.
The plan's own sweeps over every source are let off (`gate_scripts.SWEEPS`, each with why),
and what only a sweep would see is the full run's. `lint-gate` prints the plan as its first
step's name, is green over a skipped step only when that plan skips it, and `make mergeable`
refuses a skip made for another diff or for one that changes the tooling.

**A source that does work a still scene's budget counts** (`gate_modules.BUDGETS`: it calls
`count_tick_work`, or records through `CountedEncoder` or `CountedQueue`) runs the
`tests/gpu/stills/` test that holds the count, beside its folder's.

**The plan's own scripts** (`ci_plan.py`, `gate_*.py`, `fuzz_gate.py`) decide what runs, so a
change to one's code runs every gate. Their two sides are compared as syntax trees
(`gate_code.py`): an edit to comments, docstrings (the first statement of a module, class or
function) or layout alone is placed as any other script under `.github/scripts/` is. A changed
list entry or string that is no docstring is code; a new or deleted script, or a side that does
not parse, runs every gate. CI asks no plan when one of these scripts changed, so there it
still runs everything.

**The engine's content** (`engine/textures/`, `materials/`, `models/`, `scripts/`, `fonts/`,
`icon/`; `gate_content.py`) is placed by who reads it, as a code-read page is, since no
such file can break a build: the sources whose string literals name the file, a folder
over it (not another file in it), or its own name beside a mention of its folder. A
folder of one word (`"textures"`, which every project has) counts with `engine/` before
it or in a source that asks for the engine's folder. A file that names the changed one
(a recipe that instances a part, a script that `require`s another) brings its readers
too. A test game runs only for a file its scripts name, in full or by a folder and the
file's name. A file that code embeds or keeps the path of is also followed from the
constant or function holding it (`gate_held.py`): the tests naming it run, and those naming
a function that uses the constant (what seeds a script into a project), one step and no
further. A script is also named by its stem where `Scene.GetScript` asks for its instance.
What hashes all of `engine/` (`core::project::engine`) always runs, and a
file nothing names runs the smoke set. A name no literal holds (built from parts at run
time) is missed until the full run. `tests/fixtures/project/scenarios/library/`, which
only `make library-previews` runs, adds no test.
`make gates ARGS=--plan` prints the steps, what each changed path runs and the `Gates on`
line; `make gates STEP=<step>` runs one; `make gates ALL=1` runs everything.

**Every caller asks the same plan**: a coder, CI (`.github/scripts/ci_plan.py`, in `ci.yml`'s
`changes` job), the merge queue and `make test-gpu PR=` (cut to the GPU group,
`bench/gpu_plan.py`). It reads names, so it misses what no name shows (a changed default, a
value read through a trait). **The full run of `main` is the net** (`make full-run`, at the end of a
batch; nothing runs on a clock): it runs everything, games too, on random proptest seeds, and
says which run and job failed, so no full run is added before a merge. A pull request, the queue's update or dispatch, a push to `main` and a
train are each planned from their own diff; a dispatch without `base` (a proof run, the
full run of `main`) runs everything. What the plan cannot place runs everything, and
so does a change to the plan's own code, a plan that failed, and, on CI, any edit to the
plan's scripts. A shard still builds the
whole workspace (a `-p` build unifies features differently) unless the diff can break no
engine test: then the `dev` shards end at once and the default one runs the lint
xtask's tests alone.

**A narrowed run says what it narrowed to.** `ci-gate` prints what runs in each crate and each
one skipped, with why, and its first step's name is the plan in one line
(`merging/verdict/planned.py`): `make mergeable` refuses a run whose plan was made for
another diff than the head's, one that printed none, and one that ran no test though a
crate changed; `ci-gate` is red when the plan names tests and no shard ran, and shard
`dev 1/6` when the plan's filter matches no test.

## Where it runs
- **Commit hook:** `.githooks/pre-commit` → `make pre-commit`: `cargo fmt --check`
  (and `tools/lint`'s, when a staged file is under it) and the size gate on the staged
  `.rs`, `.py`, `.lua`, `.wgsl` and `.md` files — nothing else, so it stays under a
  second. Activate it once per clone with `make setup` (cloud sessions do it in
  `.claude/hooks/session-start.sh`). `git commit --no-verify` skips it; CI doesn't.
  `make setup` also switches the worktrees' compile cache on when sccache is
  installed (`docs/testing.md`, *The compile cache*).
- **Push hook:** `.githooks/pre-push` → `.github/scripts/resolved.py --hook` (#1096):
  `cargo fmt --all --check` and `tools/lint`'s rustfmt check, the pair `lint.yml`
  runs, with no build (the commit hook's own rustfmt cost). It exists because
  `git rebase --continue` runs no commit hook (nor does a commit made with
  `--no-verify`), so a conflict resolved by hand would otherwise reach CI
  unformatted; a branch updated by merging `main` in (#1568) is checked the same
  way, its merge commit being the pushed `HEAD`. rustfmt reads the working tree, so the hook checks
  only when a pushed tip is `HEAD` and lets any other push through; `make resolved`
  runs the same two checks on the working tree unconditionally.
  `git push --no-verify` skips it.
- **Before readying a PR:** `make gates` (*What the gates run*, below). CI adds
  no more tests: it runs the same plan.
- **CI:** `.github/workflows/{ci,lint}.yml` — the durable layer; survives `--no-verify`.

## The lint policy lives in `Cargo.toml`
Crate-wide lint levels go in the root `Cargo.toml`'s `[workspace.lints]` table, never
in command-line flags: a plain `cargo clippy`, rust-analyzer and CI then all read the
same policy, so nothing is green locally and red in CI. Every package, the root's and
each member crate's, inherits it with `[lints] workspace = true` (defining
`[workspace.lints]` applies it to nobody), and `make determinism` fails one that doesn't
(`UNINHERITED`): its code would escape the clock ban and every deny. CI adds only `-D warnings`. Thresholds
stay in `clippy.toml`. Module-scoped rules stay module-scoped — the sim modules'
`#![deny(clippy::unwrap_used)]` below is deliberately not crate-wide (the
`unwrap-deny` rule derives its scope from the layer table). `tools/lint`
is held to the same policy (#935): `make clippy` and CI clippy it with `-D warnings`,
and its own `[lints]` carries the nothing-temporary denies.

## A module's files: its module path
Each module is a crate, `crates/<m>/src/`, with `lib.rs` as its root
(`crates/CLAUDE.md`). Every gate that scopes by module reads a file at its **module
path**, `src/<m>/…` with `lib.rs` read as `mod.rs` (`tools/lint/src/modules.rs`), so a
rule, row or scope below written as `src/<m>/…` is the crate's `crates/<m>/src/…`; a
finding names the real file. The root package's own `src/` (`lib.rs`, `main.rs`,
`bin/`) is no module's.

## What the size gate measures, and nothing grandfathered (#926)
The size gate reads the whole tree (*What the size gate scans*, above), and
measures four languages. A `.rs` file counts every line. A `.py` file counts its **lines of
code**: blank lines, `#` comments and docstrings are free, as scorsese's gate counts
them, because a Python file's prose grows with how carefully it explains itself and
the merge scripts do that on purpose. A string that is data (`X = """…"""`) is code.
A docstring is recognised as a triple-quoted string that opens a line; a
triple-quoted *argument* opening a line inside a call reads as free too, a limit
the scripts never hit. The violation line says `(lines of code)` so nobody compares
it with `wc -l`.

The merge path in `.github/scripts/` is why `.py` is measured: it is the most
agent-edited code outside `src/`, and `merge-queue.py` had reached 1,074 lines
before the gate could see it. It is now `.github/scripts/merging/`, one
responsibility per module.

`.lua` and `.wgsl` count lines of code the same way (#1015): Lua's `--` and
`--[[ … ]]` comments are free (a long string `[[ … ]]` is data, so code), and so are
WGSL's `//` and nested `/* … */` comments, which carry a shader's maths. The engine's
shaders and script components are edited by agents like any other code: before
#1015 `shader.wgsl` was 462 lines of code and `input_field.lua` 306.

A shader splits through **naga_oil modules**, since WGSL has no `#include`. A module
names itself with `#define_import_path` (`forward::bindings`, `forward::lighting`,
`sky::noise`) and is listed in `shadergen::compose::MODULES`, in dependency order,
so every engine shader, bake and preview composes against it. A debug view mode's file
and its dispatch come from `VIEW_MODES` instead (`compose::sources`). **A name leaves
`common` only when common alone calls it** (`sky_fbm`): a baked shader on disk
imports from it by name. One with its recipe beside it is re-baked against the
engine's current shaders at its next load (`shadergen::rebake`, #1638), but a
hand-written module, or one baked before #1638, has no recipe and would stop
composing. A shader split is proven pixel-identical against
the GPU test suite's readbacks before and after, never blessed.

**Nothing is grandfathered.** A file over its cap is split by responsibility, never
excused: there is no baseline file, for the size gate or any other. The size,
component and parity burn-down lists had all emptied, and an empty list is
machinery for an exception that no longer exists, so #926 retired them. An exception
a check does need is written inline beside what it excuses, with its reason (the
component `WAIVERS`, the rules gate's `lint: allow`), never in an unread list.

## Agent docs (the size gate)
The files an agent loads as instructions, every tracked `CLAUDE.md` (the root and the
nested ones), every tracked file of a skill under `.claude/skills/<folder>/` and every
tracked subagent definition `.claude/agents/<name>.md`, are held to their shape by the
size gate (`tools/lint/src/agent_docs/`), so a prune or a split stays true instead of
growing back. Four rules:

- **`claude-md`**: a `CLAUDE.md` is at most 300 lines, **every** line counted, blank
  ones too: the whole file is read into context on every load.
- **`skill`**: every file of a skill folder is at most 500 lines; its `SKILL.md`
  opens with `---`, a `name:` equal to the folder's name (≤ 64 characters, only
  `a-z`, `0-9` and `-`) and a non-empty `description:` of at most 1024 characters,
  and a closing `---`. Those are the limits Claude Code loads a skill by: one
  outside them is skipped without a word, so the gate says it at commit time. A
  skill folder without a `SKILL.md` fails, since it is never loaded.
- **`agent`**: a subagent definition is at most 60 lines (it is the helper's whole
  standing brief, paid on every dispatch); it opens with `---`, a `name:` equal to
  its file's stem, a non-empty `description:`, a `model:` that is `opus`, `sonnet` or
  `haiku` (never `inherit`, absent, a full `claude-…` id or `fable`), an `effort:` no
  higher than `high`, and a closing `---`. Every top-level key is one
  Claude Code documents for a subagent file (`agent_docs::agent::KEYS`), since the
  harness ignores an unknown or misspelt key without a word. `.claude/settings.json`'s
  `model` and `effortLevel` meet the same rule: Fable and efforts past `high` are not
  used in this project. The definitions the
  orchestration rule pins (`agent_docs::agent::PINS`: `shepherd` on `opus`, the three
  coders on `opus`, `sonnet` and `haiku`, the one `reviewer` on `opus`, `merge-fixer` on `haiku`, `sketcher`
  on `sonnet`) must exist and say that model, so changing who writes or judges code is an
  edit to that table, not one word in a Markdown file. The three `coder*` definitions share one body, which the gate compares
  (`agent_docs::agent::FAMILIES`); the `reviewer` has no twins. A pinned definition names
  the alias, not a full id, since the alias follows the latest
  model. A key is read as YAML reads it (`model:opus`, with no space, is no `model`
  key), and a trailing ` # comment` on an unquoted value is dropped.
- **`history`**: no `#123`, `owner/repo#123`, `…/issues/123`, `…/pull/123` or
  `YYYY-MM-DD` date. An agent doc states the rule; its story lives in the issue and
  PR, which `git log -S` finds. Placeholders (`#N`), hex colours (`#33ccff`, `#0f0`:
  no issue number opens with `0`), HTML entities (`&#123;`), version strings and
  digit runs that are no calendar date pass, and so does an in-page link
  (`[setup](#1-setup)`); a colour of only digits (`#333333`)
  reads as a number.

Only **tracked** files are read (`git ls-files`), so a scratch `CLAUDE.md` nobody
added is not judged, and `.claude/` is reached though it is a dot-directory. The
commit hook checks the staged agent docs (the folder-has-a-`SKILL.md` check and the
pinned definitions' presence need the whole tree, so they wait for `make size`). CI runs the size gate on Markdown-only
pull requests too. The merge queue lints the merged tree of a
branch that touches an agent doc, Markdown-only or not (`checks.needs_lint`), since
two such branches can each fit and overflow merged: when the merge moved its head,
and when `main` passed it only by Markdown, where the head is merged in a throwaway
worktree, linted and not pushed (`update.docs_merge_check`). A finding hands it
back before anything reaches `main`.

An exception is inline, with its reason: `<!-- lint: allow(<rule>) <why> -->` on the
flagged line or in the comment lines right above it (a Markdown file reads only that
form, and code only `//`, so neither counts the other's quoted in a string); a length cap belongs to no
line, so an allow anywhere in the file excuses it. An allow without a reason is
itself a finding (`[allow]`), as in Rust.

## Doc pointers (the size gate)
Agents drive rusty by its docs, so a pointer a move or a rename left behind sends the
next one searching. The `doc-pointer` pass (`tools/lint/src/doc_pointer/`) reads every
tracked `.md` but the vendored crates' (`docs/`, every `CLAUDE.md`, the skills and
agent definitions, `README.md`, the fixtures' notes), outside fenced code blocks:

- **A path**: an inline code span whose first word starts at a top-level folder of
  the tree (`crates/`, `.claude/`, `engine/`, …) names a tracked file, a folder
  holding one, or a path git ignores (`.claude/worktrees/`, `target/warm.log`: what a
  tool writes, which the tree never holds). A `:line` or `::symbol` suffix is
  dropped first; a span holding `<`, `*`, `{`, `[`, `…` or `$` is a pattern and passes.
- **A make verb**: `` `make <verb> …` `` names a target of the root `Makefile`
  (`VAR=value` words before the verb are skipped).
- **A section**: a backticked or linked `.md` file, an optional comma, then an
  italic *Section*, as in `` `docs/testing.md`, *Test games* ``, needs that file to
  have a heading or a bold lead (`**Teleports.**` opening a paragraph or a list
  item) by that name. The name may stop where a subtitle or note starts (*Teleports*
  for `Teleports: ResetHistory (#…)`); case, code ticks and a closing `.` or `:` do
  not count. A bare file name resolves beside the doc, then at the root. A pointer
  whose italic wraps onto the paragraph's next line is read across the break.
- **The namespace list**: each API namespace the root `CLAUDE.md` lists has its
  `docs/api/<Name>.md`.

Symbol pointers (`module::fn`) are not read: they need the compiler's view. A span
that only looks like a path (an MCP method name), or an example that is meant not to
exist, takes `<!-- lint: allow(doc-pointer) <why> -->` on its line or in the comment
lines right above. The commit hook checks the staged docs against the whole tree.

## Comments (the size gate)
Every agent that reads a file pays for its comments, so the comments in code are
held too (`tools/lint/src/comments/`), over the `.rs`, `.lua` and `.wgsl` files the
size gate measures. `comment-history` also reads, line by line, the `.py`, `.md`,
`.txt` and `.toml` files under `crates/`, `engine/` and `games/` (but `CLAUDE.md`,
the agent docs' own), where an allow is `# lint: allow(…)` (`<!-- … -->` in
Markdown); the workflows, the `Makefile` and the scripts elsewhere are not read.

- **What a comment is**: in Rust `//`, `///`, `//!`, `/* */` and the string of a
  `#[doc = …]` or `#![doc = …]` attribute; in WGSL `//` and `/* */`; in Lua `--` and
  `--[[ ]]`. One at a line's end counts, and so does a fenced example inside a doc
  comment. A marker inside a string literal is code.
- **`comment-cap`**: the comments of one file hold at most **100 words** (`.rs`,
  source and tests alike, and `.lua`) or **200** (`.wgsl`). A word is a
  whitespace-separated run holding a letter or digit, so one long line buys nothing
  and a comment's own markers are free. Free too: the line of a marker a tool reads
  (a comment opening with `lint: allow(`, `sorted:`, `stored-format:` or
  `comment-cut:`, the `MARKERS` table), and a `// SAFETY:` note directly above its
  `unsafe` block, impl or fn: the comment lines from `SAFETY:` on that share its
  opener (`//`, `///`), ending at a blank line or a comment of another opener. A
  file that needs more words needs a name, a type, a split, or a page in `docs/`.
  No allow excuses it, as the file-length cap takes none. The finding sits on the
  line of the first word past the cap.
- **`comment-history`**: no comment names one of this repository's issues or pull
  requests: `#` and three or more digits, `rusty#123`, `PR#123`, or this
  repository's issue or pull URL. The code says what it does; `git blame` finds the
  issue and the PR. A pointer into another repository passes (`wgpu#245`,
  `owner/repo#123`, its URL), since it says when a workaround can go, and so do the
  look-alikes the agent docs' `history` lets through (`#N`, a hex colour, `&#123;`,
  an in-page link) and a short number (`cascade #2`), unless `issue` or `PR` names
  it (`issue #3` fails). Dates and other phrases are not read. A Rust string's line
  that opens as a comment (`# `, `// `, `-- `: a table's header, a generated
  shader's or Lua chunk's comment) is read as one, since it becomes a comment of the
  file it is written to; an allow above the literal's first line reaches its later
  lines too. A `#` and six or eight digits is a colour (`#202020`), no issue, unless
  `issue` or `PR` names it; a three-digit one (`#333`) in a `.py`, `.toml` or `.md`
  data line reads as a reference, so it takes an allow with its reason. It shares that rule's reference scanner (`agent_docs::history::reference_as`).
  An inline allow with a reason excuses its own line and the comment block it heads,
  as every rule's allow does: `// lint: allow(comment-history) <why>` (`-- lint:
  allow(…)` in Lua). It reads every comment line, a marker's or
  a `SAFETY` note's too, though the cap counts them free.
- **`comment-width`**: no comment line is longer than rustfmt's `max_width`, read
  from `rustfmt.toml` (rustfmt's 100 without one; a value that is not a whole number
  is a finding on `rustfmt.toml`'s line), counted in characters over the whole line,
  code before a trailing comment included. rustfmt does not wrap comments and
  neither does this: it flags the long line, and its author wraps it at the width,
  the same words on more lines.
  It passes the line of a marker a tool reads (the `MARKERS` table) and a line whose
  excess is one token, a URL, a path or a long identifier, too long to fit even on
  a comment line of its own. An inline allow with a reason excuses its own line and
  the comment block it heads, as every rule's allow does: `//
  lint: allow(comment-width) <why>` (a marker of another tool that must share its
  line, such as `chain-size:`). A re-wrap changes no word, so `make comment-only`
  proves it.

- **`comment-path`**: a file's first comment does not open with the file's own path
  or a tail of it (`//! crates/a/src/b.rs — …`, `-- scenarios/x.lua: …`): the path
  is already the file's, so the line starts with what the file holds. A path named
  later in the line passes.
- **`comment-echo`**: a `.rs` file whose `//!` header is one line says something
  its path and its names do not. It fails when every word of the line but the
  fillers (`the`, `a`, `of`, …) is a word of the path or of a name the file
  declares (`fn`, `struct`, `mod` and the other items; a name of more than three
  words, a test's sentence, does not count), plurals folded (`The bake command's
  progress bar.` in `bake/progress.rs` beside a `Bar`), or when the line is only a
  pointer to a doc (`See `docs/api/X.md`.`). It is strict by design: a line stating
  an order, a unit or a rule passes on its first word not in the names, and a
  misfire takes the inline allow with its reason.

**All five are hard gates**: `make size` (and so `make gates`, the commit hook on the
staged files, and CI) fails on each as `path:line: [rule] message`. The lint tool
given files or folders (`cargo run --manifest-path tools/lint/Cargo.toml --
<paths>`, what the commit hook runs) checks only those, with the size caps and the
agent docs under them (a `CLAUDE.md` inside a named folder too). The full scan is
quick enough that no narrower `make` verb is kept.

**The comment-only proof**: `make comment-only` (`tools/lint -- --comment-only
[<rev>]`, `BASE=` for another base than `origin/main`) compares each file changed
between the merge base and `HEAD`, both versions with their comments cut by the same
split the cap counts with (a doc attribute is a comment there too), as code with
whitespace and blank lines laid aside (rustfmt may re-join a line once its trailing
comment goes); a literal's spaces still count, and a gap stays where closing it
would make another token (two word characters, two operator characters such as
`& &`, or a word before a quote or `#`). A `'` opening no char literal is a
lifetime, code. It fails naming each file that differs and the line of its first
differing token, and every file added, deleted, renamed or of
another language. It prints how many fenced doc examples the diff removes, so a
pull request can name them. A tool mode, not a gate.

**The comment signals**: `make comments-signal PATHS=<paths>` (`tools/lint --
--comment-signals <paths>`) prints, under `signal (not a failure)`, for the files git
lists under those paths: `comment-duplicate`, a sentence of six or more words whose
words are at least 80% another's of the same crate (one point at two sites, keep
one); `comment-doc`, one that alike a sentence of a page under `docs/` (point at
the page); `comment-fragment`, a comment block whose first word is *So*, *On*,
*In*, *Of*, *Not* or *Before* and whose first sentence has no verb (an auxiliary, a
common verb, or a word ending in `s` or `ed`). It never fails and runs in no gate.

## Rules, findings and inline allows (`--rules`)
`--rules` runs every check built on one shared shape (#934): a rule reports
`path:line: [rule] message`, and code that breaks a rule on purpose says why with an
inline comment, on the flagged line or in the comment/attribute lines right above it:

```
// lint: allow(prefix-group) the three mirror Unity's NavMesh* component names
```

The reason is required; an allow without one is itself a finding (`[allow]`). A new
rule is a module with its own `<rule>_tests.rs`, one line in the sorted `mod` list,
one row in the sorted `RULES` table of `tools/lint/src/rules/mod.rs` (#911) and its
must-flag case in `rules/wiring.rs`: no new flag, gate, CI step or baseline.

<!-- sorted: each rule is one section, so two branches adding a rule land on different lines (#1409) -->
- **`active-self`** (#1363) — every system read an entity's own `active` flag, so
  the children of an inactive pivot kept drawing and ticking. Unity's
  `activeInHierarchy` is `World::is_active_in_hierarchy`, and it is the one
  question a system asks; `World::is_active_self` (Unity's `activeSelf`) is for
  what shows or stores the flag itself: the inspector checkbox, `Scene.IsActive`,
  the snapshot, and the UI clip walk that folds one level at a time. A non-test
  line of `src/` outside `crates/ecs/src/` that calls `is_active_self(` fails; those
  callers carry an inline allow. The rule is lexical (`rules/active_self.rs`): it
  misses a read of the flag that does not go through that name, which the private
  `ecs::bundle::Core` keeps inside `crates/ecs/src/`.
- **`api-parity`** (#1368) — "anything the editor does, the API does"
  (`docs/game-agent.md`), field by field. `--parity` holds that the inspector writes
  through a shared `edit::authoring` op; this rule holds that Lua reaches the same
  op: every `authoring::<module>::set_*` op a non-test line of `crates/editor/src/` names
  must be named from the API side too, by a named setter in `crates/script/src/api/`
  (`Physics.SetMass`) or by the field table (`op!("mass", rb::set_mass)`, which
  `Component.Set` dispatches through), so editor and Lua share one validation. A post effect's
  field-table row and knob table sit beside its ops, in its own module under
  `edit::authoring::rendering::post_processing` (#1467), so there an op the module
  calls by its bare name (`set_intensity(c, v.intensity)`) counts as reached too.
  Ops are matched by
  path, from the root a file spells `edit::authoring` by: `crate::authoring` inside
  `rusty-edit`, `rusty_edit::authoring` in another member crate,
  `crate::edit::authoring` in the root package. Each file's `use` trees from that
  root give its aliases
  (`rigidbody as rb`, `{self as ops, …}`, `nav::{agent, …}`, a setter imported by
  name and called bare), so the finding names `nav::agent::set_speed` however a file
  spells it. An op only the inspector may write (a display toggle) takes
  `// lint: allow(api-parity) <why>` above its `fn` or trailing it; the rule reads its
  own allows (`Allow::Own`), matching each to the op defined below it (so one in a
  re-exported sub-file such as `particles/render.rs` counts), and one on an op Lua
  reaches, or that no inspector names, fails as stale. A line scan
  (`rules/api_parity.rs`) with two blind spots: a glob import (`use …::rigidbody::*`)
  and an op reached only through a helper in another module. On the API side that
  reads as unreached (call the op from the binding instead); on the **editor side
  the rule fails open**: an op the inspector writes that way is never asked about.
  The field table lives in `edit::authoring::fields`, below `api` in the layer
  table, since #1418 had scene and prefab loads hold their values through it, so
  that directory counts as the API side too.
- **`asset-write`** (#1220) — a file a path-keyed cache reads is written through
  `core::fs::written::write`, or its writer calls `note_written` after (#1207).
  A non-test line of `src/` outside `crates/core/src/fs/` calling `fs::write(`,
  `File::create(`, `.save(<arg>)` or any `write_atomic(` (#2005: a whole
  identifier, so `try_write_atomic(` is not one, and its definition,
  `fn write_atomic(`, is not a call; a string literal never counts) is a finding
  unless `note_written` follows in the same function (which ends at the next line
  starting a `fn`, whatever its visibility or qualifiers). A write nothing caches by path (scene, prefab, project,
  settings, ledger, harness, bench) takes `// lint: allow(asset-write) <why>`. A
  text heuristic: `.save(path)` also matches a project type's own saver, so its
  callers carry the allow too (`rules/asset_write.rs`).
- **`atomic-write`** (#1129) — a file another process (or thread) may read is
  written through `core::fs::write_atomic` (`write_atomic_with` for one made as it is
  written; `write_cache`, the same without the syncs, for a cache the engine re-makes): a temp name unique to the process and
  the call, renamed into place, the temp removed on any failure. Hand-rolled copies
  drifted (a fixed `.part` name, a pid-only one, litter on failure), so a line of
  `src/` outside `crates/core/src/fs/` whose code names `fs::rename` fails. A rename that
  moves rather than writes (the import cache's staging swap, the seed's staged
  files) carries an inline allow. Comment text never counts;
  `tests/` and `tools/` are not scanned (`rules/atomic_write.rs`).
- **`binary-init`** — a binary starts with `rusty::init()`, the logger plus, in a
  `dev` build, the engine-content check (`core::project::engine_content`: one
  warning when `engine/` is not what the binary was built with). `rusty::logging::init()`
  stays public for the library, so a new binary copying it would build, never
  warn and write unstamped run reports. The first code line inside `fn main` of
  each binary root (`src/main.rs`, `src/bin/<name>.rs`, `src/bin/<name>/main.rs`)
  must be `rusty::init();`; a comment or a string literal is no call, and a root
  without `fn main` is not judged (`rules/binary_init.rs`).
- **`bind-group-index`** — the solid path orders its bind groups by how often
  each changes (the per-draw group last), and the order is one table,
  `render::gpu::groups`. A `set_bind_group` whose first argument is a number
  literal (`0`, `1u32`, also on the next line of a wrapped call) would keep
  binding the old index after a reorder there, so it fails; a pass outside the
  solid path names its groups with a `const` beside it. Test code is not held
  (`rules/bind_group_index.rs`).
- **`body-table`** (#2061) — the character controller's sweeps read a copy of
  the physics world's body table with every kinematic body shown fixed
  (`physics::character::bodies`), cached and remade only when an exact change
  counter moves, so a move never walks every body. A body inserted, removed or
  retyped without bumping it leaves the controller sweeping a stale table. So a
  non-test line of `crates/physics/src/` that calls `.set_body_type(`, or `.insert(` /
  `.remove(` on `bodies` (also wrapped onto the line below its receiver), fails;
  the change goes through `PhysicsWorld::insert_body`, `remove_body` or
  `ControllerBodies::retype`, the three lines that carry
  `// lint: allow(body-table) <why>`, besides the copy's own retype of its
  kinematic bodies (`rules/body_table.rs`).
- **`cfg-test-switch`** — `cfg!(test)` is true only while a crate builds its own
  unit tests; another crate's tests, and the root's integration binary under
  `tests/`, link its normal build, where it is false. Split one crate per module,
  every such switch has callers in another crate that silently get the shipped
  behaviour (a logger drain that takes every thread's records, keys left live).
  So a `cfg!(…)` whose predicate names `test`, on a line `test_code.rs` does not
  call test code, of a file under `src/` or a crate's `src/`, fails. A switch
  another crate's tests rely on becomes a test hook, compiled in every build and
  off until a test arms it (`logging::init_for_tests`; `crates/CLAUDE.md`, *Test
  hooks*); one that only the crate's own tests need takes
  `// lint: allow(cfg-test-switch) <why>` saying so. A `#[cfg(test)]` gate is not
  a switch, and comment text never counts (`rules/cfg_test_switch.rs`).
- **`converter-log`** (#1172) — a converter that logs a failure and carries on
  returns `Ok`, and the import cache stamps a `.glb` missing a part as current
  (#1168); one that logs a skip is heard once, then never again from the cache. So
  every module under `crates/asset/src/convert/` but `mod`, `converter`, `depends`,
  `fingerprint`, `gate`, `lock`, `record` (the cache, the table of converters, what
  it depends on, the output fingerprints' test, the switch Play turns off, its lock
  and its stamp record, which report),
  `stage` (the swap), `stale` (whether a cache is current), `texture_ref` (resolving a texture reference) and `tests` is a converter's (a new module of the cache's own joins that list), a folder
  (`fbx/`, `blend/`) or a single file, and a code line there naming `log::` or a
  bare `log!` / `warn!` / `error!` / `info!` / `debug!` / `trace!` fails: the
  converter returns the skip in `Converted`, and `refresh` warns of it on the
  conversion and once per process from the cache. A `//` inside a string literal
  (`"file://…"`) does not hide the rest of the line. Each converter's root
  (`<name>/mod.rs` or `<name>.rs`) must carry one inner `deny` naming
  `clippy::let_underscore_must_use`, `clippy::unused_result_ok`,
  `clippy::print_stdout` and `clippy::print_stderr`, however rustfmt wraps it and
  with or without a trailing comment: clippy, not a text scan, then refuses
  `let _ =` on a `Result`, a discarded `.ok()` and a print anywhere in that
  converter. A `drop(result)` or a bare `_ = expr;` gets past both. The clippy
  lints are per converter, not in `Cargo.toml`, because the rest of the crate has
  some eighty best-effort `let _ =` (a cleanup, a send to a closed channel). A
  future converter is covered the day it is added (`rules/converter_log.rs`).
- **`depth-direction`** — a view's depth runs reversed (near 1, far 0), and
  which way is said once: in Rust by `rusty_scene::camera::depth` (the
  projections, `NEAR`, `FAR`) and `render::gpu`'s `depth` (`NEARER`,
  `NEARER_OR_EQUAL`, `CLEAR`), in WGSL by `engine/shaders/depth.wgsl`. A pass
  that spelled `CompareFunction::Less`, called `directx::perspective` or cleared
  depth to a number of its own would run the other way the day nothing else
  did, so a non-test line of `src/` outside those two Rust homes holding one
  fails (a `LoadOp::Clear(` only when a number follows: a colour clear names a
  `wgpu::Color`). A shadow map keeps ordinary depth and says so with
  `// lint: allow(depth-direction) <why>`. **The WGSL half is prose, not a
  check:** a shader's `>= 1.0`, `max(` or `0.0` is mostly not depth (a colour,
  a weight, a UV), so a text match would misfire on nearly every line it
  flagged; `depth.wgsl`'s constants are held equal to the Rust ones by
  `render::gpu`'s depth tests instead (`rules/depth_direction.rs`).
- **`device-thread`** — at exit the Vulkan driver unmaps itself, so a thread still
  compiling a pipeline in it dies with a SIGSEGV after the work passed. In
  `crates/render/src/` a thread therefore starts through
  `render::gpu::device_thread::DeviceThread`, whose drop drops the queue and joins,
  waiting for at most the build in progress; `thread::Builder` or `thread::spawn` on
  any other non-test line fails. A `thread::scope` joins by itself and passes. A
  thread that only reads files says so with `// lint: allow(device-thread) <why>`.
  A `DeviceThread` in a `static`, or leaked, is never dropped, and no check sees
  that (`rules/device_thread.rs`).
- **`dir-size`** (#1367) — CLAUDE.md's "aim for ≲10 source files per module
  directory", gated at **12**: a directory under `src/` with more than twelve
  source files directly in it fails, so ≲10 stays the aim and the gate leaves two
  of room. A source file is a `.rs` the size gate does not count as a test
  (`size::is_test_file`: under `tests/` or `fixtures/`, `tests.rs`, `*_test.rs`,
  `*_tests.rs`, `test_*`), the directory's `mod.rs` / `main.rs` / `lib.rs` aside.
  The fix is to cluster by responsibility into subfolders; a directory of
  first-class components clusters by Unity's *Add Component* categories
  (`audio/`, `nav/`, `physics/`, `rendering/`, `ui/layout/`), the same in
  `components/`, `edit/authoring/` and the inspector. The one exception is a flat
  registry, one file per public unit, which says so on a plain `//` comment line
  anywhere in its owner file (`mod.rs`, or the `<dir>.rs` beside it):
  `// lint: allow(dir-size) <why>`; a doc comment (`///`, `//!`) quoting that
  syntax is not an allow. `crates/script/src/api/` carries it (one file per Lua namespace). The
  rule reads that allow itself, so one left on a directory back under the cap is a
  finding too (`rules/dir_size.rs`). A directory with no owner file (`src/bin/`,
  one binary per file) has nowhere to write the allow, so it takes no exception
  and is reported as itself (`src/bin/:1`). **Where it misfires:** it counts files,
  not responsibilities, so a directory of twelve unrelated files passes and a
  thirteenth file that truly belongs beside the others fails; the fix is still a
  subfolder unless the directory is a flat registry.
- **`drag-range`** (#1158, #1444) — egui's `DragValue::range` also clamps the value
  a field *shows*, so selecting an entity whose value sits outside the range
  rewrites it; `egui::Slider` clamps the same way by default. Under `crates/editor/src/`,
  a code line with `.range(` in a file that names `DragValue` fails (a file that
  never names it is not scanned for `.range(`, so another type's is safe), and so
  does any `Slider::new(`: use `.ranged(..)` (`editor::widgets::DragRange`) and
  `editor::widgets::slider`, which clamp only what the user edits. The helpers
  themselves carry the inline allow; any other need takes
  `// lint: allow(drag-range) <why>` (`rules/drag_range.rs`).
- **`drawn-mode`** (#2522) — a `Baked` light no bake holds yet is previewed live
  in the editor and dev builds and drawn from its bake in a shipped player, and
  neither `Scene::light_mode` nor `LightComponent::effective_mode` knows it. A pass
  that read one would draw such a light dark (or unshadowed) where every other pass
  draws it lit, so a non-test line of `crates/render/src/` outside
  `clusters/unbaked.rs` that calls `light_mode(` or `effective_mode(` fails, naming
  `crate::clusters::drawn_mode` to read instead. The bake crates are out of scope:
  a bake decides from a light's own mode. The match is lexical
  (`rules/drawn_mode.rs`): a longer name ending in either passes, and a bare
  `.mode` read is not held, since exposure, depth of field and particle emitters
  share the field name; review holds that one.
- **`dropped-result`** (#2618) — an editor click whose `Result` is dropped fails
  without a word, while its API twin returns the error to the script. In
  `crates/editor/src/` and the shell's editor frontend (`crates/shell/src/editor/`),
  outside test code, a `let _ = <call>;` or a statement ending in a bare `.ok();`
  fails: the action passes its result to `editor::report::failed`, which says the
  failure in the console as an error under the editor's log target, or a best-effort
  call (a cleanup, a send to a receiver being dropped) says why with
  `// lint: allow(dropped-result) <why>`. The match is lexical
  (`rules/dropped_result.rs`): it cannot see types, so it flags any dropped call
  value (an egui `EventResponse` takes the allow saying it is no `Result`), and
  passes `let _ = (a, b);`, a value bound, assigned or returned, and a `Result`
  dropped some other way (`if let Ok(..)`, `.is_ok()`), which review holds. The sim
  crates return their errors already and are out of scope.
- **`ecs-write`** (#1705) — the change log (`ecs::changes`) reports a write only
  because the write funnel calls `World::touch` (or `touch_entity`) on its way in.
  `World::inner` is visible to all of `crates/ecs/src/`, so a raw `self.inner.get::<&mut T>`
  written beside the funnel compiles, and every consumer then misses that write. A
  non-test line of `crates/ecs/src/` that borrows a column mutably through a turbofish
  (`get::<`, `query::<` or `query_one::<` with `&mut` after it, or `query_mut` /
  `query_one_mut`) or reshapes the store through `inner.` (`spawn`, `despawn`,
  `insert`, `remove`, `exchange`, `clear` and their `_one` / `_at` forms) fails. The
  funnel's own lines (`ecs/funnel.rs`, `placement.rs`, `World::remove_rows` and
  `World::clear`) and `World::derived_mut`, the one write that stamps nothing on
  purpose, carry `// lint: allow(ecs-write) <why>`. The turbofish is matched without
  its receiver, so a call split as `self` / `.inner` / `.query_one::<(&mut …)>`
  still counts; a structural call must keep `inner.` on its own line
  (`rules/ecs_write.rs`).
- **`entity-arg`** (#1383) — a script passes `nil` for "no entity" (a failed
  `Scene.FindEntityByName`). Bindings that took `id: u32` threw `error converting
  Lua nil to u32` where their neighbours answered the missing-entity default, and
  the reads that took `Option<u32>` each decided what `nil` meant by hand.
  `api::entity_arg::EntityArg` decides it once: `read()` names no entity (id 0,
  which the allocator never hands out), `live(namespace, verb)` is the write's
  error, `get()` the `Option` where `nil` means "none" on purpose. In `crates/script/src/api/`, a
  closure whose first parameter is the Lua state (`_`, `lua`, `_: &Lua`) and whose
  arguments name an entity typed `u32` or `Option<u32>` fails. The rule reads one
  line and goes by the parameter's name (`rules/entity_arg.rs`): an id under
  another name, in a hand-parsed `MultiValue`, in a closure whose arguments are a
  type alias (`|_, (id, x): Args|`), or after a Lua state spelled `lua: &mlua::Lua`
  gets past it; so does any binding outside `crates/script/src/api/`.
- **`fold-names`** (#2433) — `make dead-pub` compiles a copy of the workspace
  folded into one crate, every name for a sibling crate or the lib rewritten to a
  `crate::` path: `rusty_<m>::…` as a path anywhere on a line (but after another
  path's `::`, as in `Self::rusty_<m>::X`), and a bare `rusty_<m>` only in code and
  only where a crate can stand: the head of a `use` item or of an entry in its top
  `{…}` group (over as many lines as it spans), the name of an `extern crate`, a
  whole attribute argument, and a whole macro argument (a member only). Anywhere
  else (`let rusty = 1;`, `f(rusty_font)`, `Foo { rusty }`, a field, a lifetime)
  a bare word is no crate, and the fold leaves it as written. Compiling the fold
  is a whole engine build, so it runs on request; this rule reads the files the fold
  rewrites (each member's `src/`, each `[[bin]]` and its module directory,
  `tests/`) with the fold's own tokenizer (`tools/lint/src/dead_pub/names.rs` and
  `scope.rs`) and flags what the rewrite cannot fold: a whole crate re-exported
  by a plain `pub` item (`pub use rusty_<m> [as x];`, in a `pub use {…}` group,
  `pub extern crate`, `pub use rusty_<m>::{self …}`: it would re-export a
  crate-private module; re-export its items instead), and the lib named alone
  (`use rusty;`, `use {rusty, …}`, `use rusty::{self};`, which fold to an import
  of a bare `crate`; write a path or an `as` alias). A workspace whose members
  cannot be read is a finding on `Cargo.toml`. No allow: it would not make the
  copy compile, so the fix is the line or a new form in `names.rs`.
  **Where it misfires, and what it cannot see** (it is a token scan, not a
  parser): a local variable spelled exactly like a member and passed whole to a
  macro (`m!(rusty_font)`) is folded as the crate; the lib's short name passed
  whole to a macro is never folded, so a macro that takes the crate itself
  (`m!(rusty)`) breaks the copy unseen; a whole-crate re-export spelled through a
  macro or a `cfg_attr` is not read; and a `use` entry split before its `;`,
  `,` or `}` (`use rusty\n;`) is not judged alone.
- **`full-literal`** (#976) — a test builds a first-class component (a `…Component`
  type `Entity` names, with three or more fields) through a constructor or a
  `..rest`, never a struct expression naming every field: such a literal breaks the
  day the component gains a field. When every field is the point, say so:
  `// lint: allow(full-literal) <why>` (`rules/full_literal.rs`).
- **`fullscreen-triangle`** (#1370) — the fullscreen triangle's vertex maths is
  written once, in `engine/shaders/fullscreen.wgsl`. Any other `.wgsl` under
  `engine/` whose code spells `(i << 1u) & 2u` is a finding (comments never count);
  `#import fullscreen` and call `fullscreen::triangle`, `triangle_down` or `uv`.
  The rule reads the shaders itself, since `Scan` holds only Rust, and applies the
  inline allow to them (a reasonless one is reported under `allow`). WGSL inside
  Rust strings is out of reach: `shadergen`'s postfx scaffold imports the module
  like any shader, and a test fixture that must stand alone (`tests/gpu/`) is not
  scanned. A shader that must stand alone says why with
  `// lint: allow(fullscreen-triangle) <why>`.
- **`gpu-default-only`** (#2352) — the default-feature suite runs every test but
  the `gpu` group, which the `dev` suite runs (`docs/testing.md`, *Which suite runs
  the GPU tests*). That rests on `dev` only *adding* code, so the rule checks the
  side where it would take some away: in a crate in scope (`rusty-render`, each crate
  its `dev` feature turns on, followed through every manifest, and each crate with an
  in-crate `gpu_` test, all computed, none listed), a production line holding a
  `cfg!(…)` that names `feature = "dev"` fails, and so does a `#[cfg(…)]` /
  `#[cfg_attr(…)]` whose `not(…)` names it on any line, test code included, its lines
  joined first when rustfmt wraps it: that code, or that GPU test, exists only without
  `dev`, and no GPU test draws it any more. A test's own `cfg!` passes: it reads the
  feature set, it hides nothing. A `#[cfg(feature = "dev")]` only adds and passes, and
  so does `any(feature = "dev", feature = "editor")`, true in both suites since
  `editor` is a default feature. **What it cannot see** is a `dev`-only *override*
  (`#[cfg(feature = "dev")] let samples = 1;`, `#[cfg_attr(feature = "dev", path =
  …)]`): it changes what the GPU tests draw without hiding anything, and is the
  reviewer's to catch. The fix is to keep the code the same under both feature sets,
  or to put that crate's GPU tests back in the default pass by widening the `-E` in
  `make test`'s `DEFAULT_SUITE` and ci.yml's "Test (engine, default)" together
  (`-E 'not group(gpu*) | (group(gpu*) & package(rusty-<m>))'`; `make scripts` holds
  the two equal). A switch no rendered path reads (the window device's GPU
  timestamps, the agent guide a project is written, the editor's and shell's ship
  stubs) takes `// lint: allow(gpu-default-only) <why>`, and so does a non-GPU test
  compiled only without `dev` (`rules/gpu_default_only.rs`).
- **`gpu-ops`** (#2341) — every render or compute pass the renderer begins, every
  queue submit, bind group made, buffer write and texture write goes through
  `crates/render/src/gpu/ops.rs` (`.counted_render_pass(`, `.counted_compute_pass(`,
  `.counted_submit(`, `.counted_bind_group(`, `.counted_write_buffer(`,
  `.counted_write_texture(`, from the `CountedEncoder`, `CountedQueue` and
  `CountedDevice` traits, imported `as _`), so the frame's GPU-call rows count them
  all, and a texture write's bytes feed the renderer's `Staging`, which submits
  once what wgpu holds of them in staging reaches `STAGING_BUDGET` (#2372). Copies
  and buffer clears go through it too (`.counted_copy_buffer_to_buffer(`,
  `.counted_copy_texture_to_texture(`, `.counted_copy_texture_to_buffer(`,
  `.counted_clear_buffer(`), which count nothing but report their destination to the
  camera stages' write check (`draw::graph::written`), as every counted write does. A
  pipeline is created through `gpu::pipelines::cache` (`.cached_render_pipeline(`,
  `.cached_compute_pipeline(`, from `CachedDevice`), which hands the driver the engine's own
  pipeline cache whatever the descriptor's `cache` says. A raw wgpu call of any of these anywhere
  else in `crates/render/src/` is a finding naming its helper. Test code is not
  scanned (it is no frame's work), nor is any other crate: the editor's egui paint
  passes in `crates/shell/src/editor/` draw outside the renderer's frame, so they are
  out of scope by design. A text match: a method of the renderer's own named
  `submit` (and so on) would be flagged, so such a method takes another name. A call
  that must stay raw says why with `// lint: allow(gpu-ops) <why>`.
- **`held-warn`** (#2332) — a model's import spreads each sub-mesh's work over
  threads (`asset::cook::par::map`), and a worker thread carries neither
  `core::quiet::quietly`'s flag nor a test's per-thread log capture, and logs in
  whatever order the threads ran. So each item runs `core::quiet::holding`, and the
  caller says what it held after the join, in item order: only
  `rusty_core::warn_held!` is held, so a module those closures reach
  (`REACHED` in `rules/held_warn.rs`, a folder or a file; a module a closure comes
  to reach joins it) names no `log::` and no bare logging macro. `warn_held!` logs
  as usual when nothing holds, so a whole module takes it at no cost. A real need
  says why with `// lint: allow(held-warn) <why>`.
- **`ignored`** — what you push must be what CI builds. A scanned `.rs` file that
  `git check-ignore --no-index` matches fails, tracked or not, because the next
  new file beside it is the one a push silently drops
  (MatthewLacerda2/scorsese#872). It takes **no allow**: anchor the pattern
  (`/out/`, not `out/`) or move the file. A failed `git` call is a finding too.
- **`log-tag`** (#1139) — engine warnings reach the console and the session and
  MCP replies (`crates/logging`), so a reader must see where each came from. In
  `src/`, a warning or error call whose message literal does not open with
  `[Module]` (`[Asset] …`, `[Render] …`) fails. The calls read are `log::warn!` and
  `log::error!` (a space before the parenthesis included), the bare `warn!` /
  `error!` of a file that has a `use log::…`, and `log!` whose level is
  `Level::Warn` or `Level::Error`; an optional `target: "…",` comes first, the
  arguments may spread over the next few lines, and the message may be a raw
  string. A message that is not a literal takes `// lint: allow(log-tag) <why>`
  (`rules/log_tag.rs`).
- **`markers`** — nothing in rusty is temporary. A marker word (`TODO`, `FIXME`,
  `XXX`, `HACK`) standing alone in a scanned `.rs` file fails, comment or not;
  part of a longer identifier (`TODOS`, `MY_HACK`) does not. File an issue instead.
- **`mesh-buffer-write`** (#2351) — a mesh's vertex and index buffers are
  `Shared`, held by the import cache and every instance of a sub-mesh, and only
  `MeshComponent::vertices_mut` / `indices_mut` renew the revision and give the
  edited mesh its own GPU slot (`own_geometry`), so the edit is drawn on it alone.
  A line calling `.vertices.edit(` or `.indices.edit(` outside the importer
  (`crates/asset/src/`) and the accessors' file is a finding, test code included.
  A text match: a call split across lines is not seen (`rules/mesh_buffer_write.rs`).
- **`named-enum`** — a script-facing enum's names are written once, by
  `core::named_enum!` (#1329), which writes `ALL`, `name()`, a case-insensitive
  `parse()` (aliases too), `names()` for an error's list, `Display` and its serde
  (a stored file holds `name()` and is read through `parse()`, #1478), and fails
  the build when two spellings match ignoring case. A hand-written table is the
  finding: a file of `src/` that has, for one type `T`, both a parse
  (`fn parse(_: &str) -> Option<Self | T>` in an `impl T`, or a free
  `fn parse_*(_: &str) -> Option<T>`) and a name (`fn name` / `fn as_str` on
  `self` returning `&'static str` in an `impl T`, or a free
  `fn *_name(_: T) -> &'static str`). The two may sit in different `impl T` blocks,
  and an `impl` may be indented or carry a comment after its `{`. It anchors on
  the parse. A `const` / `static` table of `(T, &str)` pairs (`[(T, &str); N]`,
  `&[(T, &'static str)]`) is the same table read both ways, and a finding at its
  declaration; a type `named_enum!` cannot declare (an external crate's enum, such
  as winit's `KeyCode`) takes the allow. A parse that does more than read one name per variant (separators
  ignored, a name built from parts, a `Result` with its own listing) is left alone
  or takes `// lint: allow(named-enum) <why>`. Test code is not scanned.
- **`one-logger`** — `log::set_logger` takes the first logger a process
  installs, so a test binary holding both `rusty_logging`'s and
  `rusty_test_support::logs`' captures nothing through whichever its tests
  install second, under plain `cargo test`; nextest runs a test a process and
  never sees it. A package whose `[dependencies]` or `[dev-dependencies]` name
  `rusty-logging` (read from each manifest, the root's and every member's) never
  names `rusty_test_support::logs` in the code under its `src/` or `tests/`: a
  path through the crate or an alias of it, or a `use` item bringing `logs` or a
  glob of the crate in, read whole however rustfmt splits it.
  `rusty_test_support::logs` stays for the crates below `rusty-logging`. The rule
  cannot see a path a macro builds, `logs` re-exported through another crate, or
  a crate that links `rusty-logging` only through a sibling; for those, each
  `init` also panics when the other's logger got there first, so the binary fails
  loudly under plain `cargo test` instead of capturing nothing.
- **`orphan-module`** — every scanned `.rs` file is one cargo compiles. rustc
  builds only what a crate root reaches through `mod`: a file no `mod` names gives
  no error, clippy and rustfmt skip it, and its tests stop running while a count of
  `#[test]` lines still finds them (a move that forgets one `mod` line). The roots
  are cargo's, not a list: every target's `src_path` in `cargo metadata --no-deps`
  of the root workspace and of each scanned folder whose `Cargo.toml` has its own
  `[workspace]` (`fuzz/`, `tools/lint/`). From each root the rule follows `mod`
  the way rustc does (`tools/lint/src/rules/module_tree.rs`): `mod b;` in a
  `mod.rs`, a crate root or a `#[path]`-loaded file is `b.rs` or `b/mod.rs` beside
  it, and in any other `a.rs` it is under `a/`; an inline `mod x { mod b; }` adds
  `x/`; `#[path = "p"]` is `p` from the declaring file's directory (plus any inline
  modules around it), and a `#[cfg_attr(…, path = "p")]` reaches both `p` and the
  default file. A `mod` under `#[cfg(...)]` counts, since some build compiles it,
  and a file named by `include!` or `include_str!` (an attribute's included) is
  reached; a `mod` or `include_str!` inside a string, char literal or comment is
  not, by the literal spans `crate::code::walk` reports. The finding is on the
  file's line 1 and names the `mod` to add (or, for a file under no crate root,
  says to make it a target or name it with `#[path]`), or says to delete a dead
  file; a file built another way (a script run with `rustc`) takes
  `// lint: allow(orphan-module) <why>` on its first line. A workspace cargo
  cannot read is a finding on its `Cargo.toml`, and nothing excuses it.
- **`orphan-seeds`** — a saved proptest seed must be one a test still reads.
  proptest keeps a failing case at `<root>/proptest-regressions/<path>.txt`, beside
  the folder that holds the test's nearest `lib.rs` or `main.rs` (`src/` or `tests/`
  at the root, `crates/<m>/src/` in a member crate), with `<path>` the source file's
  path inside it. A seed file whose `<path>.rs` is in no such sibling folder never
  replays, silently: a test moved to another crate without its seeds, or a test
  file renamed or deleted. It takes **no
  allow**: move the file (the message names the `git mv` when a root seed's module
  is now a crate) or
  delete it with its test. It reads the tree itself, as `Scan` holds only Rust.
- **`patch-unused`** — every `[patch.crates-io]` in the root `Cargo.toml` is one
  the graph takes. When a dependency starts asking for a version the vendored copy
  is not, cargo builds the registry's stock crate and only records the patch under
  `[[patch.unused]]` in `Cargo.lock`: the build stays green and the patch is gone
  (for `vendor/lua-src`, `pairs` walks by address again, which the determinism rule
  forbids; for `vendor/wgpu-core`, a submit that traces walks every instance). The rule
  fails each such table, on its line of `Cargo.lock`, naming the
  crate, the registry version the graph asked for and the vendored one. The fix is
  rebasing `vendor/<crate>` onto the version asked for, as its `PATCH.md` says, then
  `cargo update -p <crate>`. Nothing excuses it (`Allow::Never`; cargo rewrites the
  lockfile, so an allow there would not last; `rules/patch_unused.rs`).
- **`physics-borrow`** (#1798) — rapier's `RigidBodySet::get_mut`,
  `ColliderSet::get_mut` and `IndexMut` put the handle on rapier's modified list
  whether or not anything is then written, and that list's order is the order the
  next step meets new contact pairs, so the order the solver works them. A full
  sync that borrowed every body stepped differently from the incremental one that
  borrowed only what a change named. So a sync pass borrows through
  `physics::writes::body_to_write` / `collider_to_write`, which take a `differs`
  closure and borrow only when it finds a value to write. A non-test line of
  `crates/physics/src/` naming `bodies` or `colliders` with `.get_mut(` or `.iter_mut(`
  after it, or indexing one under `&mut`, before a `.set_` call or in an
  assignment, fails; a `.get_mut(` wrapped onto the line below its receiver still
  counts. The two helpers carry `// lint: allow(physics-borrow) <why>`; today no
  other line in `crates/physics/src/` borrows a body or collider mutably. Building and
  removing (`insert_with_parent`, `remove`) are not borrows and are not matched
  (`rules/physics_borrow.rs`).
- **`platform-cfg`** — rusty ships for Linux (CLAUDE.md), so a `cfg` naming
  another platform is code nobody ships. A `cfg(…)`, `cfg!(…)` or `cfg_attr(…)`
  whose predicate names `windows`, `unix` or `macos` bare, a `target_os` other
  than `"linux"`, or any `target_family` or `target_vendor` value fails, in every
  scanned root, on the line its `cfg` starts (a predicate wrapped over lines is
  read to its `)`); so does a member manifest's `[target.'cfg(…)'.…]` table by the
  same predicate, or a bare-triple table whose triple is not a Linux one.
  `target_os = "linux"` passes, bare or under `not(…)` / `all(…)` / `any(…)`, as
  do other keys (`feature = "windows"`, `target_env = "gnu"`, `doc = "…"`),
  `cfg_attr`'s attributes, and a `cfg` in a comment or a string literal. Delete an
  arm written for another platform, make a `not(<that platform>)` arm
  unconditional, and keep Linux-only code marked `target_os = "linux"`
  (`rules/platform_cfg.rs`).
- **`prefix-group`** — CLAUDE.md's "group by subfolder, not by filename prefix".
  Three or more sibling `.rs` files whose names start with the same word (up to the
  first `_` or `-`) fail. Files count by stem, so `x.rs` and `x_tests.rs` are one,
  and a bare `nav.rs` counts with the `nav_*` files beside it; `mod.rs`, `main.rs`
  and `lib.rs` never count. The finding anchors on the first `mod` line that
  declares the group, which is where its allow goes. The flat registry CLAUDE.md
  exempts (`crates/script/src/api/`, one file per Lua namespace) is listed in `rules/prefix.rs`
  with the reason, and the exemption covers that directory only, not its
  subfolders.
- **`ray-query`** (#3278) — a release build loads the shaders that ask ray queries
  without wgpu's check of each query (`rays::hardware::load_on`), so a misused one
  could hang or lose the GPU. The `unsafe` block that does it rests on one file
  keeping wgpu's rules, `engine/shaders/rt/query.wgsl`: any other `.wgsl` under
  `engine/` whose code names a `rayQuery…` builtin or a `…HitVertexPositions` one is
  a finding (comments never count). Trace through `rt::trace`, or add what it lacks
  to that file. WGSL inside Rust strings is out of reach, and is loaded with the
  check on. Nothing excuses it (`Allow::Never`: an allow would leave the `unsafe`
  block's reason false, `rules/ray_query.rs`).
- **`root-tests`** (#2202) — the root package (the binaries and the integration
  suite; its lib only re-exports the members) builds no unit-test harness of its
  own. Cargo would otherwise build one per target on every `cargo test` and
  `nextest run`: nine more rustc runs and links against the whole engine, running
  no test. So the rule fails a `[lib]` or `[[bin]]` section of the root
  `Cargo.toml` without `test = false` (a new binary's harness would come back), a
  `[package]` without `autobins = false` (cargo would build a binary it found under
  `src/bin/` with a harness; with discovery off, an undeclared one is not compiled
  and `orphan-module` names it), and the first test line (`rules/test_code.rs`) of any root `src/` file, a test no
  harness builds. A root test goes in `tests/`; a member's in its crate. Nothing
  excuses it (`Allow::Never`: the fix is the manifest line or a moved test,
  `rules/root_tests.rs`).
- **`sanitize`** — every authoring setter refuses a non-finite float (#1361).
  A `pub fn set_*` (any `pub` visibility) under `crates/edit/src/authoring/` (test code
  aside) that takes a float-carrying parameter fails unless each such parameter is
  passed whole to a rule at a position the rule holds: a bare `pub fn` a file under
  `crates/scene/src/rules/` defines outside its tests, the float helpers of
  `scene::rules::sanitize` (`finite`, `finite_or`, `at_least`, `non_negative`,
  `clamped`, `unit`, `unit_color`, `finite2`/`3`/`4` and their `_or` forms) or a
  bound the base holds too (`rules::lens::hold_fov`, `rules::joint::drive_value`;
  the rule reads the list from those files), or to another `set_*` of the same
  file, which it checks in turn. **A rule is not trusted by name**
  (`rules/sanitize_rules.rs`): it holds a float parameter when a statement or match
  arm of its body calls `is_finite()` on that parameter (on it, a field or a method
  chain of it, or a closure argument traced back to such a chain:
  `v.iter().all(|x| x.is_finite())`) or hands it whole to another rule at a position
  that one holds, found to a fixed point over every rule. So
  `finite_or(v, fallback)` holds `v` and not `fallback`, and a setter passing its
  value as the fallback fails. A test on another parameter holds only that one, and
  `is_nan` alone holds nothing: it lets `±inf` through. A rule taking floats and holding none (a
  pass-through) is itself a finding, on its `fn` line; one holding its value another
  way says so with `// lint: allow(sanitize) <why>` above it and then holds its
  first float (`rules::lens::hold_projection`, `optional_color_or`, `saturated`). A parameter
  carries a float when its type, under `&`, `Option<…>`, `Vec<…>` or `[…; N]`, is
  `f32`, `f64`, `Vec2`/`3`/`4`, `Quat` or one of the float structs the setters take
  (`Curve`, `Gradient`, `Range`, …: `FLOATS` in the rule; a new one joins it). `finite(v.x)`
  sanitizes one component, not `v`, and does not count. The finding anchors on the
  `fn` line; a value refused another way (a joint axis through `try_normalize`)
  says so with `// lint: allow(sanitize) <why>` above it.
- **`self-path`** (#1654) — a header that opens with a path is a promise about where
  the file is, and the directory regroupings `dir-size` drives leave it behind: the
  #1650 doc audit fixed about 35 by hand. When a file's first `//!` line (a `.wgsl`
  shader's first line, `// …`) opens with a path under a repository root, that path
  must be the file's own, or for a `mod.rs` its directory, `crates/edit/src/prefab/` or
  `crates/edit/src/prefab/mod.rs`. A path has an extension (a file) or a trailing `/` (a
  directory), or is a bare word naming a directory that holds scanned files, at its
  real path or its module path (`tools/lint`, or a crate's `src/<m>`),
  so a stale `//! src/<m> — …` in a crate's `lib.rs` is caught; a word naming no such
  directory is prose. A finding names the expected path; a header
  naming another file on purpose carries `// lint: allow(self-path) <why>`. The rule
  never asks for a header (`rules/self_path.rs`).
- **`skip`** — an ignored test reads as passing to anyone who reads only the
  summary. `#[ignore]` and `#[cfg_attr(…, ignore)]` fail unless an allow says why:
  `// lint: allow(skip) a timing measurement, run by hand` right above it.
- **`sorted`** (#911) — two branches appending to the end of one list always
  collide on its last line; entries inserted in order land on different lines. A
  list whose order means nothing carries `// sorted: <why order is free>` (Markdown:
  `<!-- sorted: <why> -->`) on the line above it, and fails when an entry sorts
  before the one above it. The list ends at the first blank line or the first line
  indented less than its first entry; an entry's key is the rest of its line from
  the first word that is not a Rust keyword (`pub`, `crate`, `mod`, …), compared
  ignoring case, so `pub(crate) mod a;` sorts as `a;`. Deeper lines continue an
  entry; comment and attribute lines and a Markdown table's header (right under the
  marker) are skipped. A marker with no reason, one wrapped over two lines, or one
  that governs no entries (a blank line under it, or a first entry indented deeper
  than it) is itself a finding. Rust files and the tracked Markdown under `docs/`,
  `.claude/skills/` and the repo root are scanned. A list
  whose order matters (`crates/app/src/registry.rs`'s `build()`, `docs/api/index.md`'s
  namespaces) gets a comment saying why instead of a marker
  (`rules/sorted.rs`).
- **`stored-format`** (#1966) — `make review-level` lists a change to an on-disk
  format, and its hand-kept path table missed a new format three times in
  one batch (#1946's hull sidecars, #1942's `.animgraph`, PR #1962's `.occlusion`).
  So the module that keeps a file declares it in its top doc comment,
  `//! stored-format: <the file>`: in `mod.rs` it covers the directory and all under
  it, in `x.rs` that file and `x/`. `.github/scripts/dispatch/sensitive.py` reads
  the markers from `origin/main`, and `dispatch/review_level.py` from the PR's own patches too; a marker may be
  indented, and both readers share their coverage cases through
  `tools/lint/src/rules/stored_format_cover.tsv`. The rule flags a serde document
  kept on disk with no marker covering it: a file's IO (`written::write`, the one
  engine asset write, included) beside a `serde_json::to_*`/`from_*` call, wherever
  the type is derived (`.physmat` derives its type in `components/`), or beside a
  mention of `serde_json`/`serde::` in a directory that derives one. Every IO line
  is reported, so an allow on an unrelated read excuses that read and nothing after
  it. A file that only peeks at a format another module owns (an inspector, the
  widget prefab seeding) takes the inline allow and names the owner. A format coded by hand (a binary `.occlusion` or
  `.navmesh`, a KTX2 cubemap) never trips it: mark its module by hand. A marker with
  nothing after the colon is a finding.
- **`subprocess`** (#975) — a shipped game runs on what it carries. A code line of
  `src/` that has `process::` and the word `Command` (so `use std::process::{Command,
  Stdio}` counts) fails. Two uses carry the inline allow: Blender, which converts a
  `.blend` while authoring (`asset::convert::blend`), and `git`, which a debug build
  asks for its checkout's commit (`core::project::engine`; a release build is
  stamped). A new one takes `// lint: allow(subprocess) <why>`. `tests/` and
  `tools/` are not scanned. It is a rule rather than clippy's `disallowed-methods`
  because the platform modules opt out of that lint wholesale for the clock ban
  (`rules/subprocess.rs`).
- **Test code**, for every rule in this list that says it and for the layering
  lint, is one definition (`rules/test_code.rs` over `layers/gate.rs`, #1068,
  #1122): all of `tests/`, every `tests.rs` / `*_tests.rs`, every file only a
  test-gated `mod x;` declares (with or without `#[path]`, and every file it declares
  in turn, #1120), and the item under each `#[cfg(test)]` or
  `#[cfg(all(…, test, …))]` (`test` anywhere among `all`'s arguments, the attribute
  wrapped or not). The rules scan only `src/` and `tests/` for it. `any(test, …)`
  is not test-only (it also compiles outside tests), so it stays production code,
  and its imports are checked against the layer table. A gate covers its own item
  and no more (#1113): a `mod tests { … }` or a `fn` to its closing brace, however
  its signature wraps, a `use` to its `;`, a gated field, variant or arm to its `,`
  (or to the line before its parent's `}`); production code below a gated `use`
  stays production code. Brackets and `//` inside a string or char literal don't
  count, a string that spans lines (a multi-line raw string) included; a `/* */`
  comment (nested ones too) is dropped, so neither its brackets nor its `//` count.
  Every text-scanning rule reads code through the one stripper, `tools/lint/src/code.rs` (#1199). A
  gated field or `let` whose generic type wraps over lines can end early, at a `,`
  inside its `<…>`. Clippy's test exemption (`allow-unwrap-in-tests`, set in
  `clippy.toml`) is Clippy's own and classifies its own way.
- **`test-hook-line`** — a comment calling an item a test hook (`crates/CLAUDE.md`,
  *Test hooks*) is true. The claim is a comment block saying the convention's own
  words, "test hook" or "test hooks" (not "the latest hook"), above an item; in a
  `//!` header, the module when that sentence opens on the phrase ("Test hook: the
  arena … reads its `PLAYER`"), whatever it backticks, and otherwise the items it
  names in backticks (``[`copies`] is a test hook``). A file named `test_*.rs` is not
  taken for a test file: it is claimed as a hook module when its header says so, and a
  call into it from another crate's live code is flagged. Test code is a `tests/`,
  `benches/` or `examples/` file, a `tests.rs` or `*_tests.rs`, or a `#[cfg(test)]`
  item. It fails when a crate other than the hook's, depending on it, calls it from a
  line that is not test code and not itself in a hook module; and when a crate the
  line names after the phrase (a backticked `app`, `rusty-dev`, `dev::bake`, or *the
  root's* / *root package* for `tests/`) never names a hook `fn`, `const`, `static`
  or macro. A call counts only when its path resolves into the hook's crate: each
  path's first segment is read through the file's `use`s (a `use` read whole, however
  rustfmt wrapped it, its braces and `as` expanded; `rusty::lighting` is
  `rusty_lighting`), and `crate::`, `self::` and `super::` paths are the caller's own.
  It then sees a module by its path, an associated item as `Type::name`, and a free
  one from its module or a module above it. It does not see a method called as
  `.name(` (one name, many types), a re-export (`pub use`), a glob import (`::*`), a
  type used without its name, or a `#[cfg(test)]` item (no other crate sees it); a
  backticked name that is also one of the hook crate's own modules (`ui` in `render`)
  is no crate. `rules/hook_line.rs`.
- **`test-inner-cfg`, `test-user-workspace`, `test-gpu-entry`** (#980) — three
  `docs/testing.md` locks on test code; comment lines never count. A `tests/` file never gates itself with an inner `#![cfg(…)]` (gate
  its `mod` line); test code never calls `in_user_workspace` or `scenario::run(`
  (use `scenario::run_isolated`); and test code reaches a GPU only through
  `render::test_gpu::headless_or_skip` (or its `headless_pair_or_skip`), never
  `new_headless` or `new_headless_with` directly
  (`rules/test_shape.rs`).
- **`test-static-write`** (#2422) — nextest gives each test a process of its own,
  but the one-process run (`make test-one-process`, and `cargo-test.yml` on request)
  shares one between every test of a binary, on many threads. A test that flips a
  `static` flag, resets a `static` counter or fills a `static` cache passes the
  gates, then fails there at random, or worse keeps passing while the other tests
  run with the flag flipped and test nothing. So a write to a `static` declared
  outside a `thread_local!` (an atomic's `.store(`, `.swap(`, `.fetch_*(`,
  `.compare_exchange*(`; a `OnceLock`'s `.set(` or `.get_or_init(`; an `RwLock`'s
  `.write()`; a `.lock()` whose guard, past one `.unwrap()`, `.unwrap_or_else(..)`
  or `.expect(..)`, is assigned (`*… =`), has a field or index assigned
  (`.count += 1`), or takes a mutating first call: `.push*(`, `.pop*(`,
  `.insert(`, `.clear(`, `.remove*(`, `.retain(`, `.extend*(`, `.append(`,
  `.sort*(`, `.dedup*(`, `.drain(`, `.entry(`, `.get_mut(`, a one-argument
  `.replace(`, …) fails on a test line (`test_code.rs`), and on a production line
  inside a `fn` whose doc calls it a test hook, or anywhere in a file whose `//!`
  header does (`crates/CLAUDE.md`, *Test hooks*), which every test that arms it
  inherits. A chain rustfmt split onto `.`-led lines is read as one. A read through
  a guard (`.len()`, `.iter()`, `str`'s two-argument `.replace(`) passes. A name a
  file declares is what that file says; another counts as process-wide unless a
  file in its directory or the one above declares it in a `thread_local!`.
  The sound shapes: state on the value under test (`lighting::lightmap::Rays::counted`),
  a `thread_local!` when the code under test runs on the test's own thread, a child
  process when the state is truly process-wide. A write that is sound anyway (a
  one-way idempotent switch every caller sets the same, a unique-name counter no
  test reads back) takes `// lint: allow(test-static-write) <why>`. A line scan:
  it does not see a guard bound on one line and written on the next, a guard call
  whose argument spans lines, a `LazyLock` filled by being read, a `static`
  reached through a function not marked as a test hook, process-wide state behind
  another crate's API (a registry a call appends to), or `crates/test-support/`,
  whose process-wide statics (`logs.rs`' `KEPT`, `ONCE`) the shared test-line
  definition does not count as test code; those stay the
  one-process run's to catch (`rules/static_write.rs`). Nor does it see a test that
  only *reads* process-wide state live code writes and asserts an exact value of
  it (`asset::convert::conversions` before and after a refresh, while the
  binary's other tests convert): such a test runs its body in
  `rusty_test_support::alone!`, and a "went up" compare (`core::wake::rings`)
  needs nothing. Telling those apart would mean resolving which accessor, often
  in another crate, reads a process-wide `static`, past what a line scan reads.
  A marker on the reader functions would not make it a rule either: a test
  reaches the state several calls down (the UI size reader's idle test went
  through its own `tick` helper, `TextureSizeReader::refresh`,
  `Freshness::poll_with` and `written_since` to the write log), so a marker on
  the accessor (`written_since`, `conversions`) flags none of those tests, and
  one on every public entry point that reaches it (`Renderer::render`,
  `GameWorld::tick`, `asset::imported`, …) flags dozens whose asserts hold
  (their keys are per-test temp paths, their counters `thread_local!`), each
  then owing an allow. What sets the broken ones apart is what they assert (an
  exact count, or an absence, of what another test can also drive), which a
  scan does not read. Holding the kind is the consumer's job instead: a reader
  of a process-wide log acts on the entries naming its own keys only
  (`docs/testing.md`, *What is process-wide by nature gets a process of its own*).
- **`test-temp-dir`** — a path under `std::env::temp_dir()` is shared by every test
  process, every worktree and (under `cargo test`) every test
  thread, so a fixed or process-keyed name races. Test code (the *Test code* bullet)
  calls `rusty_test_support::temp::dir()` (in-crate) or `crate::temp::dir()`
  (integration) instead: both key on the process *and* the running test (#709,
  #999). Comment lines never count. The
  helper itself and Unix socket paths (which must stay short) carry an inline
  allow. `tools/` is not scanned: the lint crate's own tests are not the engine's.
- **The ≲10-files-per-directory signal** prints after the findings: every scanned
  directory holding more than ten source files as `dir-size` counts them, most
  crowded first, leaving out what is past that rule's cap under `src/` (its
  finding or allow). It never fails the gate; it tells you where to cluster by
  responsibility when you next work in that directory, before `dir-size` makes you.
- **`tool-named-test`** — a test belongs beside the behaviour's other tests, under
  a name that says what it proves, so a file named for the tool that found the gap
  (`survivors.rs`, `survivor_tests.rs`, `mutants.rs`) fails on its first line: rename
  it for its tests' subject. Only the file name is checked: whether a test's own
  name and doc comment speak of behaviour rather than of a mutant or a line number
  is a judgement the independent review holds, since no pattern tells the two apart
  (`ci-merge`, *Triaging a survivor*).
- **`ui-coverage`** — the test games are where a UI part is seen working, so every
  UI component and widget script the engine ships is used by at least one of them.
  The components are the `first_class!` registry's rows whose type lives under `ui::`
  (`crates/components/src/registry.rs`); the widgets, the scripts in
  `engine/scripts/ui/`. A game uses a component when its code names it as a string
  (`"Mask"`, as `Scene.AddComponent` and `UI.Create` take it) or calls its namespace
  (`Mask.SetShowMaskGraphic`), and a widget when a string names it the way
  `UI.Create`, a prefab path or `Scene.GetScript` does (`"Scroll View"`,
  `"assets/prefabs/ui/Slider.prefab"`, `"scroll_view"`: compared without case,
  spaces or underscores). Only what a game runs is read: each game's `recipe.lua`
  and `scripts/`, and `games/shared/`, with comments cut; scenarios and shot lists
  are not the game. A part a game reaches only through another widget (a Dropdown's
  `dropdown_item.lua`, the `range_axis.lua` helper) carries
  `-- lint: allow(ui-coverage) <why>` in its script; a component no game can use yet,
  `// lint: allow(ui-coverage) <why>` on its registry row. The check is lexical: a
  part a game builds only inside another widget (the scroll bars of a Scroll View)
  counts once the game names it, as an owner reaching it with `GetScript` does. With
  `games/` present and no registry rows or widget scripts found, it fails rather than
  pass on nothing.
- **`unwrap-deny`** — the unwrap ban covers exactly the layer table's sim rows
  (#962). Each sim row's `crates/<module>/src/lib.rs` must carry
  `#![deny(clippy::unwrap_used)]`, and no file under a sim module may `allow`,
  `expect` or `warn` `clippy::unwrap_used` (or the `clippy::restriction` group).
  A new sim row is covered the day it is added. Platform files are not scanned.
- **`world-space`** (#1170, #1196) — fifteen bugs in two days came from systems
  working out where an entity is in the world and getting a hierarchy case wrong: a
  mirror, a zero scale, a turned child under a non-uniform parent. `ecs::World`'s
  world API (`local_to_world`, `world_pose`, `lossy_scale`, `inverse_transform_frame`, …) is
  the one answer, so a code line of `src/` outside `crates/ecs/src/world_space/` and
  `components::transform` fails when it decomposes a matrix
  (`to_scale_rotation_translation`), names `compute_world_matrix`,
  `parent_world_matrix` or a call `world_matrix(` (a variable of that name passes),
  or has `ancestors(` with a Transform read (`.transform(`, `to_matrix(`, `.pose()`)
  on it or the five lines after. A walk for membership or depth reads no Transform
  and passes. Test code is not scanned (a test may decompose a result to check it),
  which is why the FBX basis tests and the synthetic hitbox rig need no allow; code
  that converts file data rather than the scene hierarchy carries an inline allow.
  The rule is lexical (`rules/world_space.rs`), and its limits are known. It
  **misses** a parent walk not spelled `ancestors(`: `successors(..parent_id)`, a
  `while let Some(p) = parent_id` loop, a chain of `local_and_parent(` calls, and a
  fold whose Transform read sits more than five lines below its walk. It **falsely
  flags** a membership or depth walk that happens to have an unrelated Transform
  read within five lines; that line takes `// lint: allow(world-space) <why>`.

## Module layering (`--layers`)
Every module is a crate, so **cargo holds the edges**: a crate cannot name a crate
its `Cargo.toml` does not depend on, and a cycle of `[dependencies]` does not
resolve. `tools/lint/src/layers/table.rs` (#724) is the map of those edges, one row
per member crate, and `make layers` holds it **equal** to the manifests, so the map
is never a second copy that drifts. It adds what cargo cannot know.

- **One row per member, bottom-up.** Each of a row's `deps` sits **above** it
  (`CYCLE` otherwise), and every member crate but `NOT_MODULES` (`test-support`)
  has one row, every row a crate (`UNDECLARED_MODULE` / `MISSING_MODULE`). Two
  modules that must name each other are one crate (`script` holds `scripting` and
  `api`: the runtime installs the Lua surface, and the surface reads state the
  runtime owns). A layer above the sim that adds to the Lua surface does it through
  `api::extend`, as `dev` does for `Debug.*` and the bake verbs, so the edge runs
  down, not up.
- **Rows mark the sim.** A sim row depends only on sim rows (`SIM_LEAK`), so
  `scene → shadergen → render` style leaks fail, not only direct ones. The
  determinism gate lets only the other rows opt out of the clock ban
  (`layers::platform_roots`), and `test-lint` pins the sim set, so a module leaves
  the sim only through a reviewed edit.
- **The sim never reaches the display layer** (#494). The sim runs headless with no
  GPU and no UI: `render` and `editor` import sim types, never the reverse. A sim
  member's manifest names no display crate, as a dependency or a dev-dependency
  (`WRONG_DIRECTION`), so its tests stay runnable without a GPU or a window.
  `policy.display` lists crate families: an entry bans the crate of that name and
  every `<entry>_…` one, so `egui` bans `egui_wgpu` and `egui_extras`, `wgpu` bans
  `wgpu_types` (each entry must be a real dependency, `UNKNOWN_CRATE` otherwise).
  The engine's own display crates, `rusty-render` and `rusty-editor`, are platform
  rows: a sim row's `[dependencies]` can't name one (`SIM_LEAK`), and its
  `[dev-dependencies]` can't either, above its row (`STRAY_DEV_CRATE`) or below it
  (`PLATFORM_DEV_CRATE`), each line one finding. Plain
  data the renderer and the sim share lives sim-side: the mesh `Vertex` in
  `asset::mesh_data` (re-exported by `components::mesh`), the primitive builders in
  `components::mesh`, `Camera` and `Decal` in `scene`,
  `QualityPreset` in `core::settings::quality`; the renderer keeps only the GPU half
  (`render::gpu::mesh::vertex_layout`), and `shadergen::compose` holds the GPU-free
  `naga_oil` composition the renderer's `ShaderRegistry` calls.
- **Equal to the manifests.** A member's `[dependencies]` (per-target ones too) are
  exactly its row's `deps` (as `rusty-<dep>`) and `uses`, plus any `common` crate:
  `STRAY_CRATE` for one the row lacks, `MISSING_CRATE` for one the manifest lacks. Its
  `[dev-dependencies]` may name a sibling only below its row (`STRAY_DEV_CRATE`:
  cargo accepts a dev-dependency cycle, the table does not).
- **`test-support` reaches nothing.** A member in `NOT_MODULES` has no row, and any
  member may take it as a dev-dependency, so its manifest names no `rusty-*` sibling
  and no display crate, in either table (`SUPPORT_REACH`): otherwise a sim crate's
  tests could reach the GPU through a re-export, or close a dev-dependency cycle the
  table never sees.
- **Exact, not a ceiling.** Cargo builds an unused dependency without a word, so the
  lint reads every non-comment `rusty_<module>::` path outside test code and
  reports `STALE_DEP` for a row's dep nothing names (only tests naming it makes it a
  dev-dependency). Test code (`#[cfg(test)]` items and test-only module files) is
  exempt, by the same definition the rules that exempt test code use (*Test code*,
  below).

Read the table, not a file header, to answer "may X use Y?". A new dependency
between crates is one edit to the manifest and the row, in the same PR. If the edge
breaks the order or leaves the sim, move the code down a layer instead.

### External crates (#938)
Each row also names the external crates its manifest depends on (`.uses(&[…])`, the
crate name as code writes it: `egui_wgpu`, not `egui-wgpu`), so `wgpu` stays in
`render`, `winit` in `shell`, `kira` in `audio`, `mlua` in `script`/`dev`.
What is not one row's lives in `tools/lint/src/layers/externs/policy.rs`:

- **`common`** — the vocabulary any module may depend on unlisted: `glam`, `serde`,
  `serde_json`, `log`.
- **`unscoped`** — dependencies no module names, each with why it is in
  `Cargo.toml` (a feature pin that keeps a build and its tests on one dependency
  graph, never `use`d). None today.
- **`confined`** — crates only some subtrees may name, finer than a crate: the
  `egui` crates only under `crates/editor/src` and `crates/shell/src/editor` (the `editor`
  feature, #431).
- **`display`** — the crate families no sim member may take (above).

Beside the per-member equality, the lint reads the `[dependencies]` of the root
`Cargo.toml` and of every member, the workspace's own `rusty-*` crates aside, and
reports `UNCLAIMED_CRATE` (a dependency no row, `common` or `unscoped` accounts for,
so a **new dependency** needs a table decision in the same PR), `UNKNOWN_CRATE` (a
crate the policy names, `display` included, that nothing depends on), `REDUNDANT_CRATE` (a row listing a
common crate), `STALE_CRATE` (a row's crate, or a common one, no live code names)
and `CONFINED_CRATE`. It counts the first segment of a `use` path and any `name::`
path elsewhere, outside comments and test code. A file that declares `mod image;`
or imports a local `image` means its own module by `image::`, so that name is not
counted there; glob imports are not followed, the one place a local name could
pass for a crate.

## Sim determinism (clippy + `--determinism`)
The sim is a pure function of (seed, inputs, fixed dt), so a wall-clock read or an
unseeded RNG in it breaks replay for every harness run. Scripts run inside the sim
too: the gameplay Lua VM has no `os`/`io`, `math.random` routes to the seeded
`Random` resource (`core::random`), `pairs` and `next` walk a table in an order the
clock and the address space don't reach (the patched Lua in `vendor/lua-src/`,
`PATCH.md`), and a `require` / `dofile` / `loadfile` of a file
outside the project is allowed but warns once in the console, since it is an input
the seed doesn't cover. **Clippy holds the ban**
(#757): `clippy.toml` lists `Instant`, `SystemTime`, their `now`/`elapsed`,
`getrandom`'s entry points and `rand`'s global RNG under `disallowed-methods` /
`disallowed-types`, each with the reason clippy prints, and `Cargo.toml`'s `[lints]`
denies both. Clippy matches the **resolved** item, so `use std::time::Instant as
Clock; Clock::now()` fails too — the old substring scan let that through.

`std::collections::{HashMap, HashSet}` and `std::hash::RandomState` are on the same
list (#764): std seeds its hasher from OS entropy per process, so a map's iteration
order is an unseeded RNG that never shows up as a call. Sim code uses
`core::collections::{Map, Set}` (FxHash, no seed; build with `Map::default()`), and a
`BTreeMap` where the order is behaviour — what is stepped, spawned, emitted or
serialised first. `tests/busy_replay` replays a busy scene in one process and across
two, which is where a leaked order would show.

The ban is crate-wide. The platform modules that need real time (`dev`, `editor`,
`render`, `shell` today) opt out with
`#![allow(clippy::disallowed_methods, clippy::disallowed_types, reason = "…")]` at
their crate's `lib.rs`. `make determinism` keeps that escape hatch
honest: it fails (`OPT_OUT`) when any other file under `src/` or `crates/` names those lints or allows the groups
that hold them (`clippy::style`, `clippy::all`), so a sim module can't quietly gain
an `allow`; and it fails (`UNBANNED` / `UNDENIED`) when `clippy.toml` drops a banned
item or `Cargo.toml` stops denying the lints. Which rows are platform comes from the
layer table. The same `disallowed-methods` list bans process-wide state
(`std::env::{set_var, remove_var, set_current_dir}`, #977), which a sim module may
own for one statement: that statement's `#[expect(clippy::disallowed_methods, …)]`
sits under `// lint: allow(statement-opt-out) <why>` (`project::open`), and
`--determinism` accepts it there and nowhere else. The marker is for process-wide
state. A clock read may use it only where the operator allowed that one statement,
today `test_support::sweep`'s file-age read, which runs at a process's first
`temp::dir()`; the written reason is required either way. The gate does not check
which call is excused, so a new clock read is asked for first. Test code in a sim
module is not exempt: a sim test has no reason to read the clock either. The integration suite (`tests/`) is outside the gate's scan,
like test code in the other guards; a test that times a bake allows the lints on
its own module (`tests/navigation_layered/mod.rs`).

## Component completeness (`--components`)
A first-class component is only "done" when it appears on all four axes that
deliberately live in non-dependent layers: a row in the component registry
(`crates/components/src/registry.rs`'s `first_class!`, #2023, which generates its `Entity`
field), an Add Component entry (`inspector/components/add/`: a
`!world.has_<field>(id)` gate, or the menu generated from the registry, which
offers every row behind `authoring::has_kind`; there the `AddEntry` bound holds the
axis at compile time, and the text check only confirms the menu's code, not a
comment, expands `first_class!`), an inspector card (some `inspector/components/*.rs`), and an API
namespace (`crates/script/src/api/<x>.rs` registered in `api/mod.rs` and documented in
`docs/api/`, as the field or its Lua spelling: `layout_group` is `LayoutGroup`). The
gate discovers components from the registry's rows — so a new one can't slip
through — and fails on any missing axis. It *finds* `macro_rules! first_class`
under `crates/components/src/` rather than reading a fixed path, and fails loudly
(`NO_REGISTRY` / `NO_COMPONENTS`) when it can't or when it yields no rows (the
`full-literal` rule reads the same rows, with a real-tree test of its own): for weeks after `entity.rs` became `entity/mod.rs` both gates
checked zero components and printed ok (#959). A test-lint test runs discovery on
the real tree. Nothing is grandfathered: the burn-down list emptied under #82 (every
gap closed or waived) and was retired in #926, so a missing axis is closed or waived.

### Closed vs waived (#82)
An axis can be satisfied in two ways:

- **Closed** — the artifact exists (the field, Add Component entry, inspector card,
  or `crates/script/src/api/<x>.rs` namespace + doc). #82 closed `animator add_menu` (Animator got
  its own Add Component entry, added/removed independently) and `light api` (the new
  `crates/script/src/api/light/` `Light` namespace); #1657 closed `mesh add_menu` (a `Mesh`
  kind, so `Scene.RemoveComponent(id, "Mesh")` keeps a box's collider).
- **Waived** — a documented decision *not* to add a per-component artifact, because
  the axis is already served by a shared namespace or a content-driven workflow, and
  doing it standalone would fragment the one stable API surface. Waivers live in the
  `WAIVERS` table in `tools/lint/src/components/waivers.rs` as `(component, axis, rationale)`
  rows: `mesh api` (mesh is content-grid/glTF-driven),
  `collider api` + `rigidbody api` (→ `Physics`), `nav_agent api`
  (→ `NavMeshAgent`), `post_processing api` (→ `Graphics`).

**`WAIVERS`** is for axes we have decided not to implement standalone, never for an
axis not closed yet: that one fails until it is. A row that no longer waives anything
fails too (`STALE_WAIVER`): its component is no longer discovered, or the axis is
present after all (`material api` was, once `crates/script/src/api/material/` landed), so a
waiver can't outlive its reason and hide a later regression. A waiver is never a silent skip — its rationale lives in code and is reviewable in
`git`. To add one, add a row to `WAIVERS` with a clear justification; to revisit one,
delete the row and the gate will demand the artifact again. MBay, the particle system, is on
neither list — it is the gate's first fully-green component, satisfied on all axes.

## Editor↔shared-op parity (`--parity`)
A first-class component is authored from two places that must never drift: the
editor's inspector card and the Lua API namespace. The fix is to make them siblings
over **one shared `edit::authoring` op** — the card AND the Lua binding both call it,
so the field write and its validation live once and can't diverge. The `material`
card is the first migrated capability (#287): its widgets read fields immutably and
route every change through `edit::authoring::material::*`, the same ops the
`Material.*` Lua API calls.

This gate keeps migrated cards honest. It discovers components the same way
`--components` does — from the component registry's rows — and, for each one
that has an inspector card, classifies the card as:

- **routed** — reads a snapshot immutably and routes every write through an
  `authoring::…` op: the component's mutable accessor (`world.<field>_mut(id)`,
  #344) is only ever taken to hand `&mut c` into a shared op. Detaching on remove
  (`world.set_<field>(id, None)`) is *not* a field mutation, so a routed card may
  still do it; a read-only card (e.g. `mesh`) trivially qualifies.
- **direct** — takes the component's mutable accessor with no `edit::authoring`
  ops for that component in scope, and writes fields through egui widgets — the
  regression shape this gate exists to stop.

The detection signal is facade-shaped (#344) and judged per card file: a file that
takes `.<field>_mut(` and imports no `edit::authoring` ops marks a direct card,
whatever the ops module is called (`nav::agent` serves `nav_agent`, `backdrop`
serves `backdrop_filter`). Coarse substring scan, matching the other gates.

### Routed vs direct (#287)
Every card is routed: the burn-down list of direct cards emptied under #287 and was
retired in #926. Enforcement:

- A **direct** card → **violation** (drift: a direct mutation was added or kept).
- A **routed** card → ok. This is the gate's **teeth**: reverting `material` (or any
  card) to a direct mutation fails the build.

This is a **hard gate** (CI `--parity` step, in the lint workflow): correctness of the
no-drift invariant, green-to-merge. A new direct card is fresh drift to fix by routing
it through a shared op, never to grandfather.

## The function-length cap (`too_many_lines`)
The 50-line per-function cap is a **hard clippy gate** (`too_many_lines = "deny"` in
`Cargo.toml`'s `[workspace.lints.clippy]`, both feature sets) and is **on for the whole crate**
— the legacy functions that predated it were split (#124). The one remaining
exception is `Renderer::assemble` in `crates/render/src/setup/mod.rs`
(`#[expect(clippy::too_many_lines, reason = …)]`), a flat one-line-per-field
constructor whose length is the struct's width. If a function grows past 50 lines,
split it: `make determinism` fails (`ESCAPE`) on any other `allow`/`expect` of
`too_many_lines`, and on any of `unwrap_used` (`ESCAPES` in
`tools/lint/src/determinism/escapes.rs`, #961).

Every sim module (the layer table's `sim` rows) carries a module-level
`#![deny(clippy::unwrap_used)]` at its `mod.rs`, held there by the rules gate's
`unwrap-deny` (#962), so a bare `.unwrap()` in
their **production** code is a hard clippy error (caught by the same `-D warnings`
gate, both feature sets, `make gates` + CI). This is the **survivability**
sibling of the determinism guard's **reproducibility**: a `.unwrap()` that panics
mid-frame kills an unattended/overnight play-test just as surely as a wall-clock
read breaks replay — same rationale (#195). The ban began in five modules (`app`, `scripting`,
`physics`, `navigation`, `ui`) and widened to every sim row in #962, once the 10
unwraps it found (all in `scene`'s default scene and material authoring) handled
their missing case.

The rule is deliberately narrow:
- **`unwrap`, not `expect`.** `.expect("clear invariant")` is the sanctioned escape
  hatch — it documents *why* the value must be present at the call site. Use `?`
  where a `Result` should propagate, `.expect(...)` where the invariant is real and
  local; reach for the bare `.unwrap()` nowhere in the sim core.
- **Sim only.** The platform layer (the table's non-sim rows) is exempt —
  e.g. `render/gpu/shaders/mod.rs` panicking at boot on a bad shader is fail-fast-at-startup,
  not a mid-sim hazard. The determinism guard's exemption is the same platform layer.
- **Tests exempt.** `clippy.toml`'s `allow-unwrap-in-tests = true` lets test code
  unwrap freely, so no per-test `#[allow]` noise.

There is no baseline/burn-down: each widening fixed every site first, so the lint
went straight to `deny` with no grandfathered sites. Keep it that way — fix the call
site; an `allow`/`expect` of `unwrap_used` fails `make determinism`.

## Clippy: CI vs local
Clippy lints the whole crate (it can't be scoped to changed files), which is too
slow for a commit hook — so the hook doesn't run it. `make gates` and CI run the
same hard clippy gate (`-D warnings`, both feature sets); CI is the durable one that
gates the PR.
