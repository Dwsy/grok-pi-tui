# Changelog

All notable changes to **grok-pi** (Pi agent core in Grok Build's production TUI) are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.1.18-beta.2] - 2026-12-30

### Added

- **Session tree opens on a turn-centric view** — the default filter (renamed `[Turns]`) hides raw tool results and linear tool-only assistant stubs while keeping conversation turns, labeled nodes, leaves and forks; `[All]` still shows every entry. Assistant entries carry structured `toolCallDetails` (command, path, pattern, todo/progress text) so both list summaries and the detail pane show what each tool call actually did, tool results count output lines (`12L`), and `custom_message` records render as system entries.

### Changed

- **Session tree rows are visually stable** — the selection marker is a fixed two-column accent bar so text never shifts, the selected row keeps its background color across inner SGR resets, badges are trimmed, non-active path text dims, and the filter pill reads `[Turns]`.

### Fixed

- **Pi-lane sessions can no longer enable YOLO or Auto** — with an external agent active, launch ignores `--yolo`, `--permission-mode` and persisted always-approve/auto values, runtime permission switches are no-ops that reset to `default` without persisting, the settings registry reports `default`, and the `permission_mode` row is hidden in both the settings modal and Pi settings.

### Verification

- `python3 scripts/check_agent_invariants.py` → **8/8 pass**.
- `bun test --timeout 15000 extensions/pi-grok-tui-kit/ extensions/pi-grok-tree/` → **25 pass, 0 fail** across 3 files (333 `expect()` calls).
- `rustfmt --edition 2024 --emit stdout` on all 7 changed Rust files and `git diff --check` are clean.
- No local Cargo command was run — per `AGENTS.md`, Rust verification is delegated to this tag's `release.yml` macOS ARM64 build.

## [0.1.18-beta.1] - 2026-12-21

### Added

- **Model and thinking-level pickers save defaults with Ctrl+S** — Pi's model selector persists the highlighted model and the thinking selector persists the level (`app.models.save` / `app.thinking.save` parity). On the Pi lane the choice is written to Pi `settings.json` (`defaultProvider` + `defaultModel`, `defaultThinkingLevel`) with a read-modify-write that preserves every other key; on the Grok lane the model still persists through `PersistSetting`. Both pickers badge the persisted default row with `· default`, and on the Pi lane Enter is session-only while Ctrl+S makes it the default. The selector reloads Pi defaults whenever it opens so badges stay current across edits.

- **Non-blocking file and session pickers** — `@file` and the session picker no longer freeze while indexing. File listing (`fd`) and grep (`rg`) run asynchronously with `AbortSignal` cancellation and timeouts, previews load after a 60 ms debounce with LRU caches, directory listings use a 2 s TTL cache, and session search keeps the local list live while debouncing the SQLite FTS query. SQLite connections are pooled (up to four, 10 s idle close, fingerprint-checked) instead of opened and closed per keystroke, FTS queries apply scope/name filters in SQL, and the substring LIKE fallback runs only for CJK/punctuation or when FTS misses.

### Changed

- **Session tree labels and footer are trimmed** — tool nodes now show `result` or `error` instead of the first line of tool output (the full text stays in `fullText`), and the footer keeps only the primary shortcuts: move, branch, jump, filter, label, close.

- **`/pi-model` points at `/model`** — Pi's native `ModelSelectorComponent` needs an internal `ModelRuntime` the extension context does not expose, so the command now notifies that it is unavailable and directs to the pager-native `/model` (Ctrl+L), including Ctrl+S save-as-default.

### Fixed

- **Multi-character input is no longer dropped** — config TUI, MCP picker and session tree removed the `parseKey(data)` gate that discarded pasted or IME-delivered multi-character chunks; printable characters are appended to the query as before.

### Verification

- `python3 scripts/check_agent_invariants.py` → **8/8** and `python3 scripts/test_check_agent_invariants.py` → **7 tests pass**.
- `bun test --timeout 15000 extensions/pi-grok-tui-kit/ extensions/pi-grok-mentions/ extensions/pi-grok-tree/ extensions/pi-grok-config/` → **79 pass, 0 fail** across 10 files (921 `expect()` calls).
- `python3 scripts/extract-changelog-section.py --self-test` and strict extraction for `0.1.18-beta.1` pass; `git diff --check` is clean.
- No local Cargo command was run — per `AGENTS.md`, Rust verification is delegated to this tag's `release.yml` macOS ARM64 build.

## [0.1.17] - 2026-12-10

### Added

- **`[ui].skip_welcome` turns off the startup welcome screen** — a plain `grok-pi` start always opened on the welcome view, so anyone who just wants the prompt had to press Enter first. Set `skip_welcome = true` (or toggle **Skip welcome screen** in F2 → Advanced → Updates) and startup opens an empty session instead, exactly like the minimal renderer already did. `/new` and every other welcome entry point keep working, and the paywall, ZDR, sign-in, and folder-trust gates still run first because they must be answered before a session can exist. Restart required; the landing view is chosen once at startup.

### Changed

- **Plan mode keeps read-only `bash` for exploration** — The `tool_call` gate in `extensions/pi-grok-plan-mode` rejected every `bash` call, and both reminders plus the adapter's enter/re-entry strings said bash was blocked. Native Grok's `plan_mode_edit_gate` only rejects writes outside the plan file, so plan mode could not run `git log`, `rg`, or `cargo metadata` — the commands needed to read the real repository before proposing a plan. The bash branch is gone: edits, writes and mutating subagents still stay blocked, and the templates now say read-only shell remains available without being a mutation channel.

- **Split overlays use 90% of the terminal height instead of a 34-row cap** — `computeSplitGeometry` defaulted to `heightRatio: 0.84` with `maxRows: 34`, so on a 60-row terminal the review, trace, goal and picker frames stopped at 34 rows and left the bottom of the screen empty. The default is now 90% with `maxRows` derived from the terminal (floored at 16): every size gains a row or two and a 60-row terminal goes from 34 to 54 rows.

- **Repository guardrails are executable instead of prose** — `scripts/check_agent_invariants.py` runs eight deterministic checks with no Cargo invocation (workflow triggers, Cargo TOML syntax, async `#[cfg]` order, submodule staging, headless adapter, project isolation, 30 Rust injectors, 109 `[ui]` settings parity) plus a unit-test suite, and `pi-slim-linux-checks.yml` now runs both before the compile-boundary job. The documents it subsumes (`docs/VERIFICATION.md`, `FEATURE_MATRIX`, `NATIVE_GROK_TUI_ALIGNMENT`, `rust-tui-design`, the `upstream-changelog` skill) are deleted, and `AGENTS.md` keeps only the rules something actually enforces.

### Verification

- `v0.1.17-beta.1` shipped from this same tree: its `release.yml` macOS ARM64 job compiled, packaged and published cleanly, and the published archive installs locally and reports `grok-pi 0.1.17-beta.1 [beta]` through `grok-pi`, `pig` and `pi-grok`.
- `python3 scripts/check_agent_invariants.py` → **8/8**; `python3 scripts/test_check_agent_invariants.py` → **7 tests pass**.
- `bun test --timeout 15000 extensions/pi-grok-tui-kit/` → **19 pass, 0 fail** across 2 files (262 `expect()` calls).
- `node extensions/pi-grok-plan-mode/index.test.mjs` → **6 pass, 0 fail**. The file uses `node:test` with `node:module.registerHooks`, so `bun test` cannot load it.
- Changelog self-test and strict extraction for `0.1.17` with `--with-prereleases` pass; `git diff --check` is clean.
- No local Cargo command was run — per `AGENTS.md`, Rust verification is delegated to GitHub Actions Linux (`pi-slim-linux-checks.yml`) and this tag's six-platform `release.yml` build.

## [0.1.17-beta.1] - 2026-12-10

### Added

- **`[ui].skip_welcome` turns off the startup welcome screen** — a plain `grok-pi` start always opened on the welcome view, so anyone who just wants the prompt had to press Enter first. Set `skip_welcome = true` (or toggle **Skip welcome screen** in F2 → Advanced → Updates) and startup opens an empty session instead, exactly like the minimal renderer already did. `/new` and every other welcome entry point keep working, and the paywall, ZDR, sign-in, and folder-trust gates still run first because they must be answered before a session can exist. Restart required; the landing view is chosen once at startup.

### Changed

- **Plan mode keeps read-only `bash` for exploration** — The `tool_call` gate in `extensions/pi-grok-plan-mode` rejected every `bash` call, and both reminders plus the adapter's enter/re-entry strings said bash was blocked. Native Grok's `plan_mode_edit_gate` only rejects writes outside the plan file, so plan mode could not run `git log`, `rg`, or `cargo metadata` — the commands needed to read the real repository before proposing a plan. The bash branch is gone: edits, writes and mutating subagents still stay blocked, and the templates now say read-only shell remains available without being a mutation channel.

- **Split overlays use 90% of the terminal height instead of a 34-row cap** — `computeSplitGeometry` defaulted to `heightRatio: 0.84` with `maxRows: 34`, so on a 60-row terminal the review, trace, goal and picker frames stopped at 34 rows and left the bottom of the screen empty. The default is now 90% with `maxRows` derived from the terminal (floored at 16): every size gains a row or two and a 60-row terminal goes from 34 to 54 rows.

### Verification

- `python3 scripts/check_agent_invariants.py` → **8/8** (workflow triggers, Cargo TOML syntax, async `#[cfg]` order, submodule staging, headless adapter, project isolation, 30 Rust injectors, 109 `[ui]` settings parity) and `python3 scripts/test_check_agent_invariants.py` → **7 tests pass**. The script replaces the deleted prose guardrails (`docs/VERIFICATION.md`, `FEATURE_MATRIX`, `NATIVE_GROK_TUI_ALIGNMENT`, the `upstream-changelog` skill) and now runs in `pi-slim-linux-checks.yml` before the compile-boundary job; `AGENTS.md` shrinks around it to the rules that are still enforced.
- `bun test --timeout 15000 extensions/pi-grok-tui-kit/` → **19 pass, 0 fail** across 2 files (262 `expect()` calls).
- `node extensions/pi-grok-plan-mode/index.test.mjs` → **6 pass, 0 fail**. The file uses `node:test` with `node:module.registerHooks`, so `bun test` cannot load it.
- Changelog self-test reports 67 sections; `git diff --check` is clean.
- No local Cargo command was run — per `AGENTS.md`, Rust verification is delegated to GitHub Actions Linux (`pi-slim-linux-checks.yml`) and this tag's `release.yml` macOS ARM64 build.

## [0.1.16] - 2026-12-03

### Added

- **`/review` now syntax-highlights its diff and file panes** — Pi already exports `highlightCode` and `getLanguageFromPath` for custom tools and extensions, but only `@file`'s preview used them, so the review overlay rendered every code block as plain text. `createPiCodeHighlighter` moved into `pi-grok-tui-kit` so every overlay shares one loader (still lazily required, so `jiti` startup and standalone `bun test` are unaffected). The file pane highlights the whole buffer; the diff pane re-assembles the changed hunks **with their context lines** before highlighting, so a multi-line string or a block comment still colors correctly instead of being cut at the hunk boundary. The `+`/`-` markers keep their own colors while the code carries the syntax colors, and results are cached by source text so re-rendering the same diff stays free.

- **Program resume through OSC 7577** — Grok Pager now tells terminals that support the Program Resume Protocol which command brings the session back after the terminal restarts. Pi's own reporter only runs in its interactive mode, which the RPC-driven grok-pi never enters, so this is a Pager reporter: `grok-pi [--session-dir <dir>] --session <id>` run in the session's directory, authenticated with the `OSC7577_TOKEN` the terminal sets. The token is taken out of the environment before any child process can inherit it and then read once per process; the report is replaced when the active session changes, cleared on a deliberate quit, and left in place when the terminal ends grok-pi on `SIGHUP`/`SIGTERM`, because that is exactly when the terminal resumes it.

- **Remote TUI follows the live PTY size and owns a private transport** — Pager samples the terminal on startup, on resize/focus and on a 100 ms probe while a component is open, then publishes one `pi/ui/remote_tui/resize` notification with the current size. `pi-grok-adapter` atomically replaces `<meta>.viewport.json` instead of appending resize records to the keyfile, so overlays opened after a resize and overlays already on screen see the same snapshot. Each grok-pi process now writes its meta, viewport and keyfile into a private temp directory that is removed on exit, while the extension source stays in the shared content-addressed cache; nested invocations no longer inherit the parent's transport path. The host watches the directory, keeps the 50 ms drain as a fallback, and re-layouts on viewport replacement without needing a key event.

### Changed

- **Program status reports `blocked:kind=question`, not only `permission`** — `BlockedKind` had a single `Permission` variant, so every dialog the user must answer was reported to the terminal as `working`. Pi's `question` kind covers the same surface, and grok-pi routes every `ctx.ui.select/confirm/input`, `ask_user_question`, MCP elicitation, and `exit_plan_mode` review through the native QuestionView with an empty permission queue, so the gap hid the most frequent blockers. `TitleState::has_pending_permissions: bool` became `blocked_kind: Option<BlockedKind>`, letting one field answer both "is it blocked" and "on what", and the new `AgentView::blocked_kind()` derives it from the permission queue plus the three question-owned overlays. Pi's `auth` kind is deliberately not added: it is emitted by interactive mode's `/login` block only, which the RPC-driven grok-pi has no surface for.

- **Large Remote TUI overlays dim the surrounding frame** — `render_remote_tui_overlay_surface` now calls the same `dim_area(buf, area, theme.bg_base, 0.5)` native pickers use when the frame spans more than half the drawable width and height. The frame rectangle is reset and repainted afterwards, so only the background is flattened; small overlays and inline frames leave surrounding scrollback untouched. Four unit tests cover the threshold and repaint order.

- **Pi extension errors name their source** — `extension_error` notifications now prefix the message with the extension directory/name and, when present, the event name, so a failure from a bundled overlay is identifiable without opening logs.

### Fixed

- **The web config page offered install telemetry that Pi no longer has** — Pi 1.7.0 removed `enableInstallTelemetry` and `PI_TELEMETRY` outright, and `showCacheMissNotices` was split into `notices.{cacheMisses,cacheWarming,compactionCosts,reasoningDrops}` back in 1.6.1. `ui-config.json` still rendered `enableInstallTelemetry` in its quick toggles, so the switch wrote a key that Pi silently dropped. Removed it and its two `i18n.json` strings; every remaining key now resolves in both languages.

- **Edit cards kept the right line numbers and a stable gutter** — When `oldText` was longer than the patch's ±context window, `pi-grok-adapter` could not find it in the hunk and fell back to line 1, rendering a region that started at line 329 as `6..16`. It now anchors on the longest shared line run and carries the skipped prefix into the old→new mapping. Pager computes gutter width across every hunk of one edit card, so a second region at line 201 no longer shifts the first region's content column.

- **Session path lookup no longer probes PSM unconditionally** — `resolve_session_path` checks that the database file exists before querying it, so environments without PSM skip the port probe and still fall back to the disk scan.

- **Stale UI contexts no longer throw after session replacement** — mentions and tree defer reading `ctx.ui` until inside their try blocks, and shortcut-manager clears its cached context on `session_shutdown`.

### Verification

- `bun test --timeout 15000 extensions/pi-grok-tui-kit/ extensions/pi-grok-mentions/ extensions/pi-grok-tree/ extensions/pi-grok-review/ extensions/pi-grok-remote-tui/ extensions/pi-grok-config/ extensions/pi-grok-goal/` → **128 pass, 0 fail, 1,271 expect() calls** across 16 files.
- `git diff --check` is clean; changelog self-test (66 sections) and strict extraction for `0.1.16` with `--with-prereleases` pass.
- No local Cargo command was run — per `AGENTS.md`, Rust verification is delegated to GitHub Actions Linux (`pi-slim-linux-checks.yml`, `scope=all`) and the six-platform `release.yml` build for this tag.

## [0.1.15-beta.5] - 2026-11-27

### Fixed

- **`xai-grok-pager-render` did not compile** — `queue_synchronized_clear` queued `crossterm::terminal::ClearType::AfterCursor`, but that name belongs to `ratatui::backend::ClearType`; crossterm spells the same CSI 0J `FromCursorDown` (E0599). `v0.1.15-beta.4` never produced a release: its `release.yml` macOS ARM64 build and the Linux source checks both failed here, so this tag carries the fix.

### Verification

- `node extensions/pi-grok-bash/test-v2.1.mjs` → **PASS 1 – PASS 21** (36 assertions); `test-eval-pi-mcp.mjs`, `test-env-tool.mjs`, and `test-shell-backend.mjs` also pass. esbuild parses the three changed extension files; `git diff --check` is clean; changelog self-test (66 sections) and strict extraction for this tag both pass.
- No local Cargo command was run — per `AGENTS.md`, Rust verification is delegated to GitHub Actions Linux (`pi-slim-linux-checks.yml`) and the `v0.1.15-beta.5` release build.

## [0.1.15-beta.4] - 2026-11-27

### Added

- **Image `[Open]` and Enter now open the TUI popup preview instead of the OS viewer** — Inline-image clicks, image tool cards' `[Open]` buttons, and Enter on an image block all route through the new `AgentView::open_image_preview_modal` / `BlockViewerPane::for_image_path`, which renders the pixels in the centered Kitty/iTerm2 overlay modal used by `read` previews and falls back to the OS-native viewer on terminals without a graphics protocol. Video `[Open]` buttons and posters still open/play natively, and image-producing generic tool cards (`generate_image`, MCP image tools) gain the same popup body.
- **`searchTools` / `tools.search` / `skills.search` accept precompiled patterns** — Eval v2's JS workers take a `RegExp` (with `g`/`y` flags stripped so a stateful `lastIndex` cannot skip matches) and the Python workers take a `re.Pattern`, alongside the existing string form, which is still compiled case-insensitively and still rejects invalid regexes.

### Fixed

- **`xai-grok-pager` did not compile** — `ScrollbackImageRef::from_path(&path.to_string_lossy())` passed `&Cow<'_, str>` to a parameter declared `impl Into<PathBuf>`; `Cow<'_, str>` does not implement `AsRef<OsStr>`, so the call was E0277. It now passes `&PathBuf` directly.
- **iTerm2 flashed black on every full clear** — `terminal.clear()` wrote the clear escape and flushed it before the next frame's diff, so TUI clears (scroll, modal open/close, resize) painted an intermediate blank screen. The new `render::draw::queue_synchronized_clear()` buffers the clear inside `BeginSynchronizedUpdate`, resets the back buffer, and lets the following `draw_frame()` repaint every cell and emit `EndSynchronizedUpdate` in one atomic PTY write.
- **`mcp_servers` prompt rewrite lost the race with `builtin:mcp`** — Pi's `DefaultResourceLoader` always appends `builtin:*` after filesystem `--extension` paths, so `builtin:mcp`'s `before_agent_start` ran after ours and overwrote `sections.mcp_servers` with the unmodified codemode wording. The section now carries a configurable getter/setter accessor that rewrites on every read and write, so both pre- and post-`builtin:mcp` mutations render the Eval v2 instructions.
- **`McpManagerView` opened without the Eval v2 notify bridge** — `patchMcpEvalV2Notify` ran after `original.call(...)`, but `wrapUIPromptContext` shallow-copies the UI context, so the copy captured the raw unpatched `notify`. The patch is applied before the wrapped call now, on both the facade and the capture hook.
- **`builtin:mcp` warned about unreachable tools under `--eval-v2-only`** — When Eval v2 bridges codemode MCP tools without loading Pi's built-in `codemode` tool, `builtin:mcp` emitted "MCP tools are only reachable from the codemode or tool_search tool, but neither is active". `pi-grok-adapter` now drops that specific warning when `eval_v2_only` is set.

### Verification

- `node extensions/pi-grok-bash/test-v2.1.mjs` → **PASS 1 – PASS 21** (36 assertions). `test-eval-pi-mcp.mjs`, `test-env-tool.mjs` (8 assertions) and `test-shell-backend.mjs` also pass.
- esbuild parses `extensions/pi-grok-bash/{index,eval}.ts` and `extensions/pi-grok-rpc-compat/index.ts` cleanly; `git diff --check` is clean.
- Rust changes were reviewed statically only: `viewport_area`/`reset_back_buffer` exist on `xai_ratatui_inline::Terminal`, `for_image_path`/`install_block_viewer`/`EntryId::new`/`ViewerKind::PlainText` resolve, `RenderBlock::image_references` reaches `OtherToolCallBlock` through the delegate macro, and `PiAgent::eval_v2_only` exists. No local Cargo command was run — per `AGENTS.md`, Rust verification is delegated to GitHub Actions Linux and the release build for this tag.

## [0.1.15-beta.3] - 2026-11-26

### Added

- **Native Pi MCP bridge (`builtin:mcp` + `grok-pi mcp`)** — `grok-pi` now loads Pi's built-in `builtin:mcp` extension by default (disable with `--no-mcp`) without starting `builtin:codemode`, reusing Pi's native `mcp.json`, `mcp-auth.json` OAuth store, and `/mcp` commands (`/mcp`, `/mcp login`, `/mcp logout`, `/mcp reconnect`). Added `grok-pi mcp <args...>` CLI passthrough directly to `pi mcp` (list, add, remove, login, logout), wired `pi-grok-rpc-compat` to re-bind Remote TUI on every `setUIContext` so Pi's original `McpManagerView` opens reliably in Grok Pager, and registered `app.message.copy` (`Ctrl+X`) in Remote TUI for copying OAuth authorization URLs.
- **Pi 1.0–1.6 CLI, keybinding, and tool-timing parity** — Added `grok-pi auth <args...>` passthrough to Pi 1.5.1's `pi auth login`/`logout` CLI; updated `tools_extension` to handle Pi 1.0.4/1.1.0 `--tools +name,-name` delta syntax and `*` glob patterns (preventing `-t +codemode` from disabling the Bash bridge); aligned Remote TUI `app.message.copy` default to Pi 1.0.1's `Ctrl+X`; and forwarded Pi 1.1.0's `tool_execution_end.durationMs` through `pi-grok-adapter` into `xai-grok-pager` tool cards.
- **Eval v2 × Pi Codemode MCP parity (without `builtin:codemode`)** — `EvalSessionToolBridge` now honors Pi's `exposure` (`codemode`/`deferred` tools are discoverable and callable inside Eval v2 while `hidden`/`model-only`/`codemode`/`tool_search` fail closed), forwards `structuredContent`, `namespace`, `outputSchema`, and `annotations`, and incrementally syncs `runner.getAllRegisteredTools()` so `/mcp login`, `/mcp reconnect`, and `tools/list_changed` immediately bind the new connection. Eval v2 declares `reachesTools` so `builtin:mcp` waits for referenced servers before executing a cell, rewrites `sections.mcp_servers` from `codemode` scripts to `eval` scripts, and exposes `ALL_TOOLS`, `searchTools(query, { namespace, limit })`, `describeTool`, `describeNamespace`, `tools.namespaces()`, and `tools.describeNamespace()` in both JS and Python workers.

### Changed

- **Steering, follow-up, and Pi keybinding alignment** — Live steering messages render immediately in the transcript, `clear_queue` backs steering undo/edit parity with `pi-main`, `Alt+Enter` and `Alt+Up` align with `pi-main` queue/steer shortcuts, and double-Enter key-repeat guards prevent accidental duplicate submissions.
- **Direct `!bash` / `!!bash` execution without queuing** — `!bash`, `!!bash`, and `!!!bash` run immediately via Pi's `bash` RPC (`excludeFromContext: true` for `!!`) without creating queue echo rows, stream live `bash_execution_update` deltas into the Execute card with a 128 KB UTF-8-safe tail cap, and dispatch queued follow-ups after completion.

### Fixed

- **Every `console.*` write inside an Eval v2 JS cell was discarded** — The REPL started with `output: replOutput`, a `PassThrough`, but only the Node 26+ branch (where REPL domains are gone) forwarded those bytes to `process.stdout`; on Node ≤24, which does create a REPL domain, `console.log` output never reached the kernel protocol, so cells that logged instead of returning a value reported `(no output)`. The forwarder is now unconditional, and the `Uncaught ...` salvage only runs on the domain-less branch.
- **Model switch and metadata updates triggered phantom `Thinking…`** — `PiAgent::send_update` now stamps `turnStartMs`/`streamStartMs`/`promptId` only on real agent output updates (excluding `AvailableCommandsUpdate`, `SessionInfoUpdate`, `ConfigOptionUpdate`, `CurrentModeUpdate`, `UserMessageChunk`, and empty `totalTokens` placeholder chunks), and `xai-grok-pager`'s tracker gates `pre_create_thinking` on non-empty agent output.
- **`Esc` during concurrent `!bash` orphaned the running LLM turn** — `PiAgent::cancel` now sends both `abort_bash` and `abort` whenever a direct `!bash` command runs alongside an active agent turn, preventing background LLM streams from continuing after cancellation.
- **Pi RPC session refresh, `agent_settled.aborted`, and `disposition` parity** — `replace_bootstrap()` preserves running/queue state on same-session refreshes, `agent_settled.aborted` and `prompt` `data.disposition` (`handled`/`started`/`queued`) settle cleanly, and `summarization_retry_*` status updates surface in the status line.
- **Node 26 top-level `await` rejection timeout in Eval v2** — Added a `replOutput` fallback when `server._domain` is absent (Node 26+) so rejected top-level `await` host calls settle immediately instead of timing out.
- **Upstream `pi-main` parity for MCP `isError` results, `/login` unresolved `!command` keys, and `!bash` `fullOutputError`** — Eval v2 now resolves MCP `isError: true` results that carry `structuredContent` instead of throwing (`pi-main` `1acc72acd`); `/login` maps `{ configured: false, source: "stored" }` to `{ kind: "unresolved" }` so `OAuthSelectorComponent` displays `stored key did not resolve` (`pi-main` `585648aaf`); and `format_bash_result()` surfaces `fullOutputError` when truncated `!bash` output cannot be written to a temp file (`pi-main` `943a99e3c` / `8209929fb`).

### Verification

- `node extensions/pi-grok-bash/test-v2.1.mjs` → **PASS 1 – PASS 21** (including PASS 3 for the host tool envelope, PASS 20 for Eval v2 × Pi Codemode MCP parity, and PASS 21 for MCP reconnect/login tool handler refresh). PASS 3 is what caught the dropped `console.*` output above; it failed with `(no output)` against `v0.1.15`, so this beta carries a real fix, not only a test repair.
- Static checks (`git diff --check`, esbuild syntax checks, and Rust delimiter balance) pass; `pi-main` remains untouched. No local Cargo commands were run.

## [0.1.15] - 2026-11-26

### Added

- **`/trace` plus Pi custom tool renderers** — `/trace` and the Left-arrow `__pi_trace` path inspect full JSONL entries in a bordered two-pane overlay with clickable kind-filter pills, live multi-term search, and `Pretty → Pi Element → Raw JSON` cycling. Custom Pi plugin tools open their own `renderCall`/`renderResult` popup (`__pi_tool_render`) behind a new F2 setting, `Pi custom tool renderer` (`pi_custom_tool_renderer`, default **off** — off keeps the generic JSON viewer). Built-in adapted tools (`read`, `edit`, `write`, `bash`) always keep their native viewers, and each session remembers its per-tool view mode.
- **`/resume` session management shortcuts** — `Ctrl+S` cycles sort, `Ctrl+N` filters named-only sessions, `Ctrl+D` deletes behind a confirmation (the current session is protected), `Ctrl+P` toggles the path column, and `Ctrl+R` renames. Delete goes through `trash` with an `unlink` fallback; rename appends a `session_info` entry to the session JSONL and never writes PSM's SQLite index.
- **Cross-platform `sessions-lite.db` fallback index** — For users without PSM (`sessions.db`), a lazily maintained `sessions-lite.db` (WAL, incremental `(path, mtimeMs, size)` sync, bounded 16 KB head + 32 KB tail probe, lazy detail hydration, corrupt-DB self-recovery, in-memory fallback when no SQLite binding exists) keeps `/resume`, `@session`, search, and ID resolution working. It is activated only when `sessions.db` is absent and never writes to PSM's database.
- **TS `extensions_modal` and `goal_detail` overlays** — Heavyweight Rust modals moved to `extensions/pi-grok-config/extensions-modal-tui.ts` (`__pi_extensions_modal`) and `extensions/pi-grok-goal/goal-detail-tui.ts` (`__pi_goal_detail` / `/goal-detail`), joining the shared split-pane surface with `DividerDragController`, `RenderCoalescer`, and bounded preview caching.

### Changed

- **`/resume` rebuilt for Pi parity and 10k+ session scale** — Session titles are truncated without `…`; local filtering and SQLite FTS share one debounce with a `searching…` indicator, an `Enter` flush, and cancel on `Esc`/close; session details render through Pi's `Markdown` component with an overlay-theme mapping. The 300-session cap is gone: rows load without joining details, sorting happens in JS over ISO timestamps, a DB/WAL `(ino, size, mtimeMs)` fingerprint caches the catalog, right-pane details hydrate by primary-key lookup, and an O(1) row map keeps fullscreen scrolling flat. `/resume` now defaults to project scope, the fullscreen divider drags (ratio kept in memory only), and `/review` collapses every 3 path levels into one tree node.
- **Fast point lookup for session paths** — `PiAgent::resolve_session_path` issues an O(1) indexed SQLite point lookup before falling back to a disk scan, instead of loading and hashing the entire catalog for one ID.
- **Cheaper Pi RPC stdout handling** — The child stdout reader uses a 64 KB `BufReader`, and response routing matches `type`/`id` without allocating an owned ID for every streaming event.
- **Read-only PSM probing** — The `psm_session_catalog` port probe caches its answer for 3 s and honors `PI_CODING_AGENT_DIR`, so repeated catalog reads stop re-probing the PSM server.

### Fixed

- **`/resume` and `@session` were empty without PSM** — `openReadOnlySqlite` opened our own `sessions-lite.db` read-only, but SQLite needs to create the `-shm`/`-wal` sidecars for a WAL database, so the connection opened successfully and then every query failed with `unable to open database file`, yielding an empty list. The lite index now opens writable (all writes still confined to `session-lite-db.ts`) while PSM's `sessions.db` stays strictly read-only.
- **`xai-grok-pager` did not compile** — `custom_tool_render_call_id` called `crate::app::dispatch::get_active_agent`, but `dispatch` only re-exports `SwitchCause` and `switch_to_agent` from `ctx`, so the name never resolved (E0425). The dispatcher now imports `get_active_agent` from `super::ctx`, matching every other caller.
- **`xai-grok-pager-bin` did not compile** — `write_rollback_extension` kept its `.context("create rollback control dir")` call after the injector rewrite dropped `anyhow::Context` from its imports (E0599). The import is restored.

### Verification

- `bun test --timeout 15000 extensions/pi-grok-tui-kit/ extensions/pi-grok-mentions/ extensions/pi-grok-tree/ extensions/pi-grok-review/ extensions/pi-grok-config/ extensions/pi-grok-remote-tui/ extensions/pi-grok-goal/` → **122 pass, 0 fail, 1,254 expect() calls** across 16 files. The WAL read-only defect above was found by that suite and fixed before this release.
- Changelog self-check (`python3 scripts/extract-changelog-section.py --self-test`) and strict section extraction with `--with-prereleases` both pass; `git diff --check` is clean.
- No local Cargo build, `check`, or test was run — per `AGENTS.md`, Rust verification is delegated to GitHub Actions Linux (`pi-slim-linux-checks.yml`) and the six-platform `release.yml` build for this tag.

## [0.1.15-beta.2] - 2026-11-25

### Fixed

- **`xai-grok-pager` did not compile** — `custom_tool_render_call_id` called `crate::app::dispatch::get_active_agent`, but `dispatch` only re-exports `SwitchCause` and `switch_to_agent` from `ctx`, so the name never resolved (E0425). The dispatcher now imports `get_active_agent` from `super::ctx`, matching every other caller.
- **`xai-grok-pager-bin` did not compile** — `write_rollback_extension` kept its `.context("create rollback control dir")` call after the injector rewrite dropped `anyhow::Context` from its imports (E0599). The import is restored.

### Verification

- `v0.1.15-beta.1` never produced a release: its `release.yml` macOS ARM64 job failed on the E0425 above, and the Linux source checks found the E0599 after that was fixed. Both are compile-time defects in code that had never been pushed before this release, not behaviour changes.

## [0.1.15-beta.1] - 2026-11-25

### Changed

- **Content-addressed cache for embedded TS extensions (`grok-pi-ext-cache`)** — Every bundled TypeScript extension is now materialized into a deterministic FNV-1a content-hashed directory under `<temp_dir>/grok-pi-ext-cache/<name>-<hash>/` instead of a fresh random `TempDir` with per-file `fsync` on each launch, so `jiti`'s on-disk `fsCache` hits across runs and built-in extensions are transpiled once rather than every startup (30-extension load: `6,604.8 ms` cold → `337.6 ms` warm, `-94.9%`). Writes go to a sibling temp path and are renamed into place, and a file whose byte length already matches is left untouched, so concurrent `grok-pi` launches never observe half-written `.ts` modules. `tui_kit.rs` now owns the shared primitives (`write_cached_file`, `materialize_cached_bundle`, `materialize_cached_file`, `materialize_cached_tui_bundle`, `TUI_KIT_FILES`) plus the `CachedExtensionFile` handle, and the 22 injectors that previously owned per-launch sources delegate to them. Process-private control files (`control.json`, control tempfiles) deliberately stay on `TempDir`/`NamedTempFile`.
- **Timeline rail ticks mark decisions, not polling** — Added a `plan` family (`P`) for `exit_plan_mode` and trimmed the subagent/team families to key moments: `spawn_subagent`, `send_message_to_subagent`, `kill_command_or_subagent`; `spawn_team_agent`, `spawn_team`, `team_send_message`, `team_followup_task`, `team_interrupt`. `list_subagents`, `get_command_or_subagent_output`, `team_wait`, `team_list`, and `team_report` no longer claim a rail slot (the transcript still shows them inline), and tests pin the exact per-family membership.

### Verification

- `bun test` in `extensions/pi-grok-remote-tui/` (7 pass) and `extensions/pi-grok-tui-kit/` (11 pass, including the Rust-injector embedding parity test) both pass; `git diff --check` is clean.
- No local Cargo build, `check`, or test was run — per `AGENTS.md`, Rust verification is delegated to GitHub Actions Linux (`pi-slim-linux-checks.yml`) and the `v0.1.15-beta.1` prerelease build.

## [0.1.14] - 2026-11-25

### Added

- **Pi-native `@` object mentions (`@session`, `@skill`, `@file`, `@folder`, `@mcp`)** — Resolved `@` references are injected as `custom_message` XML blocks (`<referenced_objects>` with structured `<session>`, `<skill>`, `<file>`, `<folder>`, `<mcp>` tags) instead of mutating `systemPrompt`, preserving LLM prompt KV caching while persisting resolved references visibly in session JSONL across turns. Pickers are TS-pluginized on a shared `extensions/pi-grok-tui-kit/` base, sized `90vw × 90vh` with short model names, debounced `rg` grep (`180ms`) and SQLite FTS5 session search (`150ms`), Pi syntax-highlighted code previews, and HD image previews (Herdr / Kitty / iTerm2 native overlays with Half-Block fallback).
- **Fullscreen Codex-style `/resume` session command center** — Edge-to-edge split workspace with a `Sessions · Group: Project` bar, `All` / `Project` filter tabs, inline `/` search, project-grouped left table, and right `Session details` pane. Rows carry deterministic FNV-1a per-session identity colors (modeled on Codex's `thread_color.rs`), trimmed model names (`magpie/auto/deepseek-v4.1-flash` → `deepseek-v4.1-flash`), and `Msgs` / `Created` / `Updated` columns. Search spans the entire session archive (not just the top 300 in memory) via PSM's SQLite `message_fts` (FTS5) plus `sessions` metadata/body matching, with highlighted `Match` snippets.
- **Standalone TS overlays: `/tree`, `/review`, `/review-session`, `/review-message`, `/pi-config`** — `/tree` renders flat linear chains (only fork points add `├─`/`└─`), sized `90vw × 90vh`, with native `TuiMouseEvent` support (click pills/close/rows, double-click jump, wheel scroll) and `pi-main` shortcuts (`Alt+←/→` branch jump, `Home/End`, `Ctrl+X` copy, `Shift+L` label editor, `Shift+T` timestamps, `Ctrl+D/T/U/L/A`, `Ctrl+O`/`Shift+Ctrl+O` filters). `/review` and `/pi-config` render over the Rust `PiResourceCatalog` API; `/pi-config` becomes the TS resource manager.
- **Live Remote TUI** — Resize support via `Effect::RemoteTuiResize` (`pi/ui/remote_tui/resize`) threaded from `xai-grok-pager` through `pi-grok-adapter` into `extensions/pi-grok-remote-tui/`, updating both active overlays and persisting `<meta>.viewport.json` so later overlays open at live dimensions. Larger Timeline hover cards (width `36–72` cols, up to 14 rows) with wrapped prompts, section dividers, and `+`/`-` colored file summaries.
- **Pi model catalog cache & pre-ready model switching** — Hydrates from `${GROK_HOME:-~/.grok-pi}/pi-models-cache.json` (falling back to `~/.pi/agent/models.json` and `settings.json`) and refreshes atomically when Pi finishes loading, so `/model` (`Ctrl+M`), `NextModel`, and `CycleThinkingLevel` work before Pi finishes booting; pre-ready choices are stashed in `deferred_model_switch` and queued prompts are held by `model_switch_pending` until `SwitchModelComplete`.
- **Standalone OMP Shell with on-demand download TUI** — `grok-pi-shell-host` is decoupled from main release tarballs into its own `omp-shell-host-latest` release with a stable `grok-pi-shell-host-macos-arm64.tar.gz` alias. `[ui].pi_omp_shell` stays off by default; enabling it in F2 Settings checks `PI_GROK_OMP_SHELL_HOST`, `${GROK_HOME:-~/.grok-pi}/bin/grok-pi-shell-host`, and `PATH`, then opens a live progress modal (resolve → streaming download bar → extract → `--handshake` verify → atomic install) when missing.
- **Timeline trackpad haptics (macOS)** — Driven through the private macOS trackpad actuator, with a configurable hover strength and materially stronger tick feedback.

### Changed

- **Pi runtime bumped to upstream Pi `v1.6.0+80`** — The pinned `pi-main` submodule advanced from `v1.5.2+100` (`a40abecaa`) to `v1.6.0+80` (`8209929fb`), 348 upstream commits. Rust toolchain bumped to `1.97.0`; extension dev folder loading and the `bash_env_tool` environment tool are wired through.
- **Faster `grok-pi` startup** — Added a `<1ms` fast-path in `pi_version.rs` (`read_managed_pi_version`) that reads `~/.pi/agent/install/current-version` instead of spawning `pi --version` (~1.9s), and converted heavy TUI/data imports in `pi-grok-mentions`, `pi-grok-review`, `pi-grok-tree`, and `pi-grok-config` to lazy `await import(...)` so startup skips synchronous `jiti` transpilation of unused overlays.
- **`pi-slim` becomes the default feature set and default-run binary** — `xai-grok-pager-bin` now defaults to `default-run = "grok-pi"` with `default = ["sandbox-enforce"]`; the stock `xai-grok-pager` binary moved behind `required-features = ["stock-agent"]` and the previous fat default list was preserved as `stock-full`. Release builds stay on `--bin grok-pi --no-default-features --features release-dist,sandbox-enforce`.
- **Default `Thinking stream mode` set to `Height hold`** — Collapsing thinking blocks during an active turn holds scrollback height without viewport bounce. The mode remains configurable; Pi working-message projection sits behind an F2 toggle (default off).
- **Single-platform / dynamic release matrix** — Beta tags build macOS ARM64 only as a prerelease and never move `releases/latest`; stable tags build all six platforms. `scripts/release-targets.json` is the single source of truth, `prepare-matrix` resolves it dynamically, and release CI is pinned to `ubuntu-24.04`.
- **Reply emphasis pills, tool-call density, and a fresh-session context bar** — Visual density is now tuned per surface instead of globally.

### Fixed

- **`/resume` correctness** — Pressing `/` on an empty search bar focuses search instead of inserting a duplicate literal `/`; a reserved 2-column gap keeps truncated titles from clipping `Msgs`/`Model`/`Created`/`Updated`; the dark-terminal identity palette was upgraded to Codex-style soft pastels with an automatic light-terminal fallback; and `Pi session <id> is not in the local catalog` is fixed by lazily hydrating `session_paths` from PSM's global SQLite catalog in `PiAgent::resolve_session_path`.
- **Remote TUI input bleed** — Unhandled mouse events (including macOS trackpad `ScrollLeft`/`ScrollRight`) are absorbed and `dispatch_scroll` / `tick_scroll` are blocked while an overlay is active; covered cells and transparent span backgrounds reset to `theme.bg_base` in `render_remote_tui_overlay_surface`.
- **`@` mentions empty after startup or new sessions** — The latest `pi/ui/mentions_catalog` payload is persisted on `AppView` and seeded into `file_search.mention_catalog` for the welcome prompt, dashboard composers, and every newly created, loaded, or forked `AgentView`.
- **Welcome screen routing** — Remote TUI overlays render on `ActiveView::Welcome` (`welcome_remote_tui_rect`), and `dispatch_show_session_picker` routes straight to `__pi_resume_session` when an external agent is active, so `Ctrl+R` / `F3` open the TS overlay instead of the Rust picker.
- **Herdr lifecycle authority takeover** — Full-lifecycle delivery is fixed so Header state is no longer dropped on takeover.
- **Tool `details` preserved during session replay** — `toolResult` `message_end` todos survive replay, and the top `TodoPane` auto-shows on `todo` tool updates.

### Verification

- Changelog self-check (`python3 scripts/extract-changelog-section.py --self-test`) and strict section extraction with `--with-prereleases` both pass; `git diff --check` is clean.
- No local Cargo build, `check`, or test was run — per `AGENTS.md`, Rust verification is delegated to GitHub Actions Linux (`pi-slim-linux-checks.yml`) and the six-platform `release.yml` build for the `v0.1.14` tag. The `v0.1.14-beta.14` prerelease build failed before compiling ("The job was not acquired by Runner of type hosted"), so this stable tag is the first full six-platform build of the beta.14 feature set.

## [0.1.14-beta.14] - 2026-11-24

### Changed

- **Inject `@` mentions as Pi-native `custom_message` XML blocks instead of mutating `systemPrompt`** — Switched `extensions/pi-grok-mentions/index.ts` `before_agent_start` from `systemPromptOptions.sections.referenced_objects` to returning `{ message: { customType: "pi-grok-mentions/v1", display: false, content: "<referenced_objects>...</referenced_objects>" } }` with structured `<session>`, `<skill>`, `<file>`, `<folder>`, and `<mcp>` XML tags, preserving LLM prompt KV caching and persisting resolved references visibly in session JSONL across turns.
- **Enlarged `@session`/`@skill`/`@file`/`@mcp` overlays to `90% × 90%`, short model names, debounced search, and Pi syntax-highlighted file previews** — Updated all four `@` mention pickers to `90vw × 90vh` (removing the `34`-row `computeSplitGeometry` cap), reused `shortModelName` in bordered `@session` left/right panes, added debounced `rg` grep (`180ms` with `searching…` indicator and Enter flush) + debounced SQLite FTS5 session search (`150ms`), and wired Pi's built-in `highlightCode` + `getLanguageFromPath` into `@file` right-pane code previews with per-file caching.
- **`/review` TS TUI enlarged to `90% × 90%`** — Updated `extensions/pi-grok-review` `overlayOptions` to `width: "90%"`, `maxHeight: "90%"` and removed the `34`-row ceiling in `ReviewTui::render` so tall terminals use the full 90% viewport height.
- **Colorful Codex-style `/resume` rows with short model names, Created/Updated, and message counts** — Added deterministic FNV-1a per-session identity colors (modeled on Codex's `thread_color.rs`), trimmed model names to the trailing segment after `/` (`magpie/auto/deepseek-v4.1-flash` → `deepseek-v4.1-flash`), and displayed `Msgs`, `Created`, and `Updated` in both the fullscreen left table and right `Session details` panel.
- **TS `/resume` full-text search across all historical sessions** — Added `searchSessionPickerRecords` in `extensions/pi-grok-mentions/session-data.ts` querying PSM's SQLite `message_fts` (FTS5) + `sessions` metadata/body `LIKE` across the entire session archive (not just the top 300 loaded in memory) and displaying highlighted `Match` snippets in the fullscreen right details pane.
- **`/tree` flat linear-chain rendering, `90% × 90%` sizing, mouse support, and `pi-main` shortcuts** — Fixed `buildFlattenedSessionTree` so linear single-child chains stay flat instead of indenting diagonally on every turn (only fork points add `├─`/`└─` and increase depth); enlarged `/tree` to `90vw × 90vh` (`computeSplitGeometry` `heightRatio`/`maxRows` override); added native `TuiMouseEvent` handling (click pills/close/rows, double-click jump, left/right wheel scroll); and aligned `pi-main` shortcuts (`Alt+←/→` branch jump, `Home/End`, `Ctrl+X` copy, `Shift+L` inline label editor, `Shift+T` timestamps toggle, `Ctrl+D/T/U/L/A` & `Ctrl+O`/`Shift+Ctrl+O` filters).

### Fixed

- **Live Remote TUI terminal resize support** — Added `Effect::RemoteTuiResize` (`pi/ui/remote_tui/resize`) from `xai-grok-pager` through `pi-grok-adapter` into `extensions/pi-grok-remote-tui/` (`host.ts`, `transport.ts`, `layout.ts`), updating both active Remote TUI overlays on `Event::Resize` and persisting `<meta>.viewport.json` so subsequently opened overlays immediately use live terminal dimensions.
- **Fixed `/resume` duplicate `/` on search focus, right-column misalignment on truncated titles, and dark-terminal pastel colors** — Pressing `/` on an empty `/resume` search bar now focuses search without inserting a duplicate literal `/`, reserved a 2-column gap between truncated session titles and `Msgs`/`Model`/`Created`/`Updated` so columns stay strictly aligned without right-edge `…` clipping, and upgraded the dark-terminal session identity palette to Codex-style soft pastels (with automatic light-terminal fallback).
- **Welcome screen `/resume` & shortcuts now open the fullscreen TS TUI** — Rendered Remote TUI overlays on `ActiveView::Welcome` (`welcome_remote_tui_rect`) and routed `dispatch_show_session_picker` directly to `__pi_resume_session` whenever `external_agent` is active.
- **Stopped trackpad scroll & background tint bleed through Remote TUI overlays** — Absorbed unhandled mouse events (including macOS trackpad `ScrollLeft`/`ScrollRight`) and blocked `dispatch_scroll` / `tick_scroll` while a Remote TUI overlay is active, and reset covered cells + filled transparent span backgrounds with `theme.bg_base` in `render_remote_tui_overlay_surface`.

## [0.1.14-beta.13] - 2026-11-24

### Changed

- **Pi runtime bumped to upstream Pi `v1.6.0+80`** — Advanced the pinned `pi-main` submodule from `v1.5.2+100` (`a40abecaa`) to `v1.6.0+80` (`8209929fb`), 348 upstream commits across the v1.6.0 release.
- **Faster `grok-pi` startup (managed Pi version fast-path + lazy TS TUI imports)** — Added a `<1ms` fast-path in `pi_version.rs` (`read_managed_pi_version`) to read `~/.pi/agent/install/current-version` directly instead of spawning `pi --version` (~1.9s) before starting Pi RPC, and converted heavy TUI/data imports in `pi-grok-mentions`, `pi-grok-review`, `pi-grok-tree`, and `pi-grok-config` to lazy `await import(...)` inside command handlers so startup skips synchronous `jiti` transpilation of unused overlays.
- **Larger, richer Timeline hover card** — Expanded the Timeline tick hover popup width (`36–72` cols at 60% of scrollback, up from `24–48`) and height (up to 14 rows, up from 6–7), wrapped user prompts to 2 lines, added subtle `─` section dividers between user prompt / assistant reply / file changes, raised captured file summaries from 2 to 6 (showing up to 5 file rows + overflow count), and colored `+added` green / `-deleted` red in both `extensions/pi-grok-remote-tui/timeline-format.ts` and the native Rust fallback.
## [0.1.14-beta.12] - 2026-11-24

### Changed

- **Fullscreen Codex-style `/resume` TS TUI** — Upgraded `/resume` (`__pi_resume_session`) in `extensions/pi-grok-mentions` to an edge-to-edge full-screen (`width: "100%"`, `maxHeight: "100%"`, `anchor: "top-left"`) split workspace modeled on Codex's Agent Command Center: top `Sessions · Group: Project` bar with `All` / `Project` filter tabs and inline `/` search, left project-grouped session table (`Title`, `Model`, `Updated`) with high-contrast inverted selection, right `Session details` panel (`Model`, `Updated`, `Project`, scrollable `Last messages` preview), and full keyboard + mouse support.

### Fixed

- **Aligned all `/resume` shortcuts to the TS TUI** — Routed `AgentView::open_session_picker()` (`Ctrl+R` / `ActionId::OpenSessions`) and Welcome `F3` through `Action::ShowSessionPicker` so external Pi sessions consistently open the TS `/resume` overlay instead of the Rust session picker.
- **Fixed `Pi session <id> is not in the local catalog` on `/resume`** — Added `PiAgent::resolve_session_path` in `pi-grok-adapter` to lazily hydrate `session_paths` from PSM's global SQLite catalog (with local session directory scan fallback) on cache misses across `load_session`, `prompt`, `x.ai/session/rebind`, and `x.ai/session/delete`.
- **Fixed `@` mentions showing empty after startup or new sessions** — Persisted the latest `pi/ui/mentions_catalog` payload on `AppView` and seeded `file_search.mention_catalog` for `welcome_prompt`, dashboard composers, and every newly created, loaded, or forked `AgentView`.

## [0.1.14-beta.11] - 2026-11-24

### Added

- **Pi model catalog cache & instant pre-ready model switching** — Hydrates external Pi sessions at startup from `${GROK_HOME:-~/.grok-pi}/pi-models-cache.json` (falling back on cold launch to Pi's existing `~/.pi/agent/models.json` and `~/.pi/agent/settings.json`) and refreshes the cache atomically whenever Pi finishes loading (`SessionCreated`, `WorktreeSessionCreated`, `SessionLoaded`). Users can open `/model` (`Ctrl+M`), cycle models (`NextModel`), or adjust thinking level (`CycleThinkingLevel`) before Pi finishes booting; pre-ready selections are stashed in `deferred_model_switch`, dispatched ahead of background fetches on session ready, and strictly hold queued user prompts via `model_switch_pending` (also fixed in `handle_session_loaded`) until `SwitchModelComplete`.
- **Standalone OMP Shell on-demand download TUI** — Decoupled `grok-pi-shell-host` from main `grok-pi` release tarballs in `.github/workflows/release.yml` and published a stable alias (`grok-pi-shell-host-macos-arm64.tar.gz`) alongside content-addressed archives on `omp-shell-host-latest`. `[ui].pi_omp_shell` stays off by default; toggling it on in F2 Settings now checks local paths (`PI_GROK_OMP_SHELL_HOST`, `${GROK_HOME:-~/.grok-pi}/bin/grok-pi-shell-host`, `PATH`) and, when missing, opens a live progress TUI modal (resolving → streaming download bar → `tar` extract → `--handshake` verification → atomic install) before enabling and persisting `pi_omp_shell = true`.
- **Timeline trackpad haptics (macOS)** — Drive timeline haptic feedback via the private macOS trackpad actuator (`f5dd07a4`).

### Changed

- **Default `Thinking stream mode` set to `Height hold`** — Switched `[ui].thinking_stream_mode` default from `inline` to `height_hold` so collapsing thinking blocks during an active turn hold scrollback height without viewport bounce.
- **Pi-only build slimming (S12)** — Gated 10 stock-only dependencies behind `stock-agent` without touching `Cargo.lock`: `tokio-retry`, `backon`, `webbrowser`, `nucleo`, and `xai-computer-hub-sdk` in `xai-grok-shell`, plus `signal-hook`, `portable-pty`, `backon`, `flate2`, and `tar` in `xai-grok-pager` (gating `pty_wrap`/`wrap_cmd` and `trace_cmd` archive/upload runtime while preserving `TraceArgs` CLI parsing). Added CI closure guards asserting `tokio-retry` and `signal-hook` stay out of the `grok-pi` compile closure.
- **CI workflow cleanup** — Dropped unused verification workflows and the redundant `main`-push CI trigger (`2e0eb846`).

### Fixed

- **OMP Shell Host dependency lock** — Locked `grep-searcher` in `tools/grok-pi-shell-host` to the vendored fork to prevent resolution drift in CI builds (`e96fcbaf`).

### 中文说明

- **Pi 模型目录本地缓存与启动前切换模型**：启动时立即从 `~/.grok-pi/pi-models-cache.json` 预热模型列表（首次冷启动自动读取 Pi 已有 `~/.pi/agent/models.json` 与 `settings.json`），每次 Pi 加载完成后后台原子覆写最新缓存；在 Pi 加载完成前即可通过 `/model`、`Ctrl+M`、`NextModel`、`CycleThinkingLevel` 切换模型并暂存，待 Pi 就绪后优先下发切换并严格等待 `SwitchModelComplete` 后再发送排队的用户消息（同步修复 `handle_session_loaded` 中 `model_switch_pending` 置位偏晚的竞态）。
- **OMP Shell 独立构建与 F2 按需下载 TUI**：从 `release.yml` 主发布包中解耦 `grok-pi-shell-host`（避免主二进制/压缩包体积膨胀），在 `omp-shell-host-latest` 独立发布并同步提供稳定别名资产；F2 `OMP Shell backend` 默认关闭，开启时若本地未安装则弹出实时下载进度 TUI（查询发布 → 流式进度条 → 解压 → `--handshake` 校验 → 安装到 `~/.grok-pi/bin/grok-pi-shell-host`），全部成功后才开启并持久化，失败或取消保持关闭。
- **思考流模式默认切换为 `Height hold`**：将 `[ui].thinking_stream_mode` 默认值改为 `height_hold`，减少思考块折叠时的滚动跳动。
- **S12 架构瘦身**：将 `xai-grok-shell`（`tokio-retry`、`backon`、`webbrowser`、`nucleo`、`xai-computer-hub-sdk`）与 `xai-grok-pager`（`signal-hook`、`portable-pty`、`backon`、`flate2`、`tar`）共 10 个 Stock-only 依赖及 `wrap`/`trace` CLI 运行时门控至 `stock-agent`（零 `Cargo.lock` 改动），并在 CI 中新增 `tokio-retry` 与 `signal-hook` 的 Pi 负向闭包断言。
- **Timeline 触控板震动反馈**：macOS 下通过私有触控板驱动为 Timeline 交互提供触觉反馈。
- **OMP Shell Host 与 CI 修复**：锁定 `grok-pi-shell-host` 的 `grep-searcher` 至 vendored fork，并清理冗余验证工作流与 `main` push 触发器。

## [0.1.14-beta.10] - 2026-11-23

### Added / Changed

- **OMP Shell (`grok-pi-shell-host`) F2 toggle, `oh-my-pi`-style trace rendering, and Enter `BlockViewer` trace preview**:
  - Added persisted `[ui].pi_omp_shell` (`OMP Shell backend`) toggle under F2 Settings (`Agent → Pi features`); when enabled and `PI_GROK_BASH_BACKEND` is not explicitly overridden in the environment, `grok-pi` injects `PI_GROK_BASH_BACKEND=omp` on launch.
  - Refactored inline Bash execution trace rendering in `xai-grok-pager` (`execute.rs`) after `oh-my-pi`'s shell visualizer: unwraps redundant AST wrapper nodes (`and_or`, single/multi-stage `pipeline` containers, empty/`word` nodes), renders multi-stage pipelines cleanly with `| ` continuation prefixes, suppresses duplicate trace blocks on single-command runs in scrollback, and uses compact 1-char status gutters (`×` / `▶` / `⊘` / space), lightweight shell syntax highlighting, and clean dim metadata (omitting noisy `0ms`).
  - Wired full structured OMP execution trace into the Enter fullscreen preview modal (`BlockViewerPane::for_execute`), displayed above `Output` with late-trace change detection (`execute_generation`) and theme-switch refresh.
- **Auto-show top `TodoPane` on `todo` tool updates** — `TodoPane::update_todos` now automatically displays the pinned top todo panel (without stealing focus) when non-empty todos arrive from `SessionUpdate::Plan`, while respecting explicit user dismissal (`Ctrl+T` / `Esc` / `[close]`) until cleared or reopened; `todo_bridge` also falls back to `details.todos` (`content` field) when `details.tasks` is absent.
- **Preserve tool `details` during session replay and project `toolResult` `message_end` todos** — Fixed `pi-grok-adapter` `replay.rs` overwriting `raw_output` (`details`) with text-only `content` when folding history tool blocks (which wiped `todo` snapshots and OMP `shell_trace` on `/resume`), and added a `message_end` (`role: "toolResult"`) fallback projection for `todo` plans.

## [0.1.14-beta.9] - 2026-11-23

### Added

- **Dynamic `@` mention shortcuts & TS pluginized pickers (`@session`, `@skill`, `@file`, `@mcp`)** — Rust owns the generic `MentionProviderAction` protocol (`key`, `label`, `command`), dynamic pinned bottom-bar shortcut hints, `pi/ui/mention_action` RPC dispatch, and atomic `pi/ui/mention_insert` chip insertion, while TypeScript extensions own the interactive bordered overlays:
  - **`@session` (`Ctrl+O`)**: Full bordered left/right split TUI over PSM SQLite (`sessions.db` + `session_details_cache`) with Global/Project toggle (default Global), full metadata (created/updated timestamps, message counts, project, ID, tokens in `M` units, model), user/agent-only search and preview (strictly hiding tool calls and thinking blocks), and full mouse support.
  - **`@skill` (`Ctrl+O`)**: Bordered left/right split TUI over Pi's live skill registry with Global/Project scope toggle, ranked multi-term search, metadata card (scope, path, updated, size, companion `scripts`/`references`/`assets` counts), lazy `SKILL.md` preview, and mouse support.
  - **`@file` (`Ctrl+O`)**: NvChad-inspired (`nvim-tree` + `nvim-web-devicons` + `telescope`) three-mode file explorer (`Tree` lazy directory tree with indent markers, `Files·fd` smart fuzzy search, `Grep·rg` full-text search with auto-centered line preview and `@path:line` insertion), Nerd Font icons with automatic terminal detection and ASCII fallback, hidden-file toggle, and mouse support.
  - **`@mcp` (`Ctrl+O`)**: Bordered left/right split TUI over Pi's live MCP server and tool registries (`pi.getMcpServers()` + `pi.getAllTools()`) with `All` / `With Tools` filter pills, transport/endpoint metadata, scrollable tool & description preview, and mouse support.
- **Shared TS TUI Kit (`extensions/pi-grok-tui-kit/`) & TS `/resume` offload** — Extracted bordered split-frame geometry, header pills, search/footer rows, CJK-safe width wrapping, highlight matching, mouse hit-testing, and Nerd/ASCII icons into a shared kit consumed by all TS overlays, and routed active-agent `/resume` in `grok-pi` to the shared TS `SessionPickerTui` (`__pi_resume_session` → `Action::LoadSession`).
- **HD image direct preview in TS `@file` explorer (Herdr / Kitty / iTerm2 + Half-Block fallback)** — Added `__pi_grok_remote_tui_image__` overlay support in `xai-grok-pager` reusing the bounded 64 MB `inline_media_cache` and `static_centered_read_viewer` (zero steady-state retransmission, automatic cleanup on switch/close), enabled Herdr Kitty graphics in `scrollback_inline_overlay_active`, and added fast header-only image probing + LRU-cached Truecolor `▀` half-block fallback in `extensions/pi-grok-tui-kit/image.ts`.
- **Standalone TS `/tree` session branch explorer (`extensions/pi-grok-tree/`) & `/review` HD image preview** — Offloaded the `/tree` modal UI in `grok-pi` to a bordered two-pane TS plugin built on `pi-grok-tui-kit` + `ListController` (`Messages`/`All`/`Labeled` filters, active-branch & leaf indicators, live search, `Enter`/`Ctrl+S` jump via Rust `Action::NavigateSessionTree`), deduplicated Rust `pi-grok-tui-kit` bundling into `grok_pi::tui_kit`, and enabled HD image preview in `/review-session` and `/review-message`.
- **TS `/pi-config` resource manager renderer (`extensions/pi-grok-config/`) over Rust `PiResourceCatalog` API** — Rust (`pi_resource_config.rs`) remains the single source of truth for discovery, project trust checks, and `settings.json` persistence (`to_ui_snapshot_json` / `write_ui_snapshot_file` / `apply_ui_mutation`), while TS renders the bordered two-pane UI (`All`/`Extensions`/`Skills`/`Prompts`/`Themes`, `Global`/`Project` scope toggle, source preview, and instant toggle/override callbacks via `pi_config_mutate`).
- **Standalone TS `/review-session` & `/review-message` plugin (`pi-grok-review`)** — Migrated session and message code review in `grok-pi` to a lean TS extension sharing `file-data.ts` Nerd icons and previews, replacing the sprawling Rust review keymap with 5 intuitive actions (`↑`/`↓`, `Tab` Diff/File, `t` Tree/List, `Enter`/`c` inline note, `Ctrl+S` send feedback) plus full mouse support.
- **Inline image previews for `read` tool results & iTerm2 graphics overlay** — `pi-grok-adapter` projects `image` blocks from Pi `read` tool outputs into `ReadFile.ImageContent`, and `xai-grok-pager` / `xai-grok-pager-render` extend scrollback inline image overlays to support both Kitty and iTerm2 graphics protocols.
- **Folder references in the `@` dropdown** — `@` can now reference a whole folder, not just files, and the model actually learns what is inside it.
  - **Directories are visible as directories.** Every directory row ends with `/`, so a folder is distinguishable from a file before you accept it. Previously the only way to tell was to accept and watch where the dropdown went.
  - **Tab/Enter takes the folder itself.** Dir mode used to drill down on accept, which made it impossible to reference a directory: accepting `crates/` always descended to `crates/<child>/`. Tab/Enter now close an atomic `@crates/common` chip on the folder, while **Right Arrow** keeps its drill-down role — explore with Right, take what you see with Tab.
  - **Folder contents reach the model.** The Pager inserts `@path` as literal text and Pi core does not expand it, so a folder reference used to arrive as a bare path. `pi-grok-mentions` now resolves bare `@path` at prompt time and, when it points at a directory, injects a `referenced_objects` outline: one level, sorted, dotfiles skipped, capped at 200 entries with an explicit "N more" note. File paths and missing paths are left untouched, and `@kind:id`, `@!`, and `@path:10` forms keep their existing handling.

### 中文发布说明

- **`@` 动态快捷键基座与 TS 插件化选择器（`@session`、`@skill`、`@file`）** — Rust 仅提供通用协议（`MentionProviderAction`、底部快捷键栏动态置顶、`pi/ui/mention_action` 分发与 `pi/ui/mention_insert` 原子 chip 插入），交互式带边框左右分栏 TUI 全部由 TypeScript 扩展承接：
  - **`@session`（`Ctrl+O`）**：基于 PSM SQLite 的完整左右分栏会话选择器，默认全局并支持一键切换项目作用域，展示起止时间、消息数、项目、ID、Token（`M` 单位）与模型，搜索与预览严格隐藏工具调用与思考块，支持完整鼠标操作。
  - **`@skill`（`Ctrl+O`）**：基于 Pi 实时技能注册表的左右分栏技能选择器，支持全局/项目切换、多词排序、元数据卡片（含附属 `scripts`/`references`/`assets` 目录统计）与 `SKILL.md` 懒加载预览。
  - **`@file`（`Ctrl+O`）**：参考 NvChad（`nvim-tree` + `nvim-web-devicons` + `telescope`）的三模式文件浏览器（`Tree` 懒展开目录树、`Files·fd` 智能搜索、`Grep·rg` 全文检索并自动居中定位命中行与插入 `@path:line`），支持 Nerd Font 图标自动探测/降级与全鼠标操作。
  - **`@mcp`（`Ctrl+O`）**：基于 Pi 实时 MCP 服务与工具注册表的左右分栏选择器，支持 `All` / `With Tools` 过滤、传输协议与端点元数据展示、可滚动工具列表与描述高亮预览，以及完整鼠标操作。
- **共享 TS TUI 基础库（`extensions/pi-grok-tui-kit/`）与 TS 版 `/resume` 会话恢复** — 抽离圆角边框左右分栏布局、Header PillBar、搜索栏/Footer、CJK 安全宽度截断与换行、搜索高亮、鼠标区域命中测试及 Nerd/ASCII 图标库供所有 TS 弹窗复用；在 `grok-pi` 活跃会话下将 `/resume` 路由至共享 TS `SessionPickerTui`（`__pi_resume_session` → `Action::LoadSession`）。
- **TS `@file` 浏览器高清图片直接预览（支持 Herdr / Kitty / iTerm2 原生叠加层与半块降级）** — 在 `xai-grok-pager` 新增 `__pi_grok_remote_tui_image__` 高清叠加层通道，复用 64 MB 有界图片缓存与 `static_centered_read_viewer`（稳态零重传、切图/关闭自动清理），同步在 `scrollback_inline_overlay_active` 放行 Herdr Kitty 图形协议，并在 `extensions/pi-grok-tui-kit/image.ts` 提供毫秒级图片头部分辨率探测与 LRU 缓存的 Truecolor `▀` 半块降级渲染。
- **独立 TS `/tree` 会话树插件（`extensions/pi-grok-tree/`）与 `/review` 高清图预览** — 将 `grok-pi` 下的 `/tree` 弹窗迁移为基于 `pi-grok-tui-kit` + `ListController` 的双栏 TS 插件（支持 `Messages`/`All`/`Labeled` 过滤、当前分支/叶节点标识、多词搜索与 `Enter`/`Ctrl+S` 经 Rust `Action::NavigateSessionTree` 跳转），抽离 Rust 侧共享 `grok_pi::tui_kit` 挂载，并为 `/review-session` / `/review-message` 接入高清图片预览。
- **TS `/pi-config` 资源管理渲染器（`extensions/pi-grok-config/`）+ Rust `PiResourceCatalog` 权威 API** — 严格保持“Rust 提供权威目录发现、信任校验与持久化 API（`to_ui_snapshot_json` / `write_ui_snapshot_file` / `apply_ui_mutation`），TS 仅负责渲染与交互”的边界，提供 `All`/`Extensions`/`Skills`/`Prompts`/`Themes` 分类、`Global`/`Project` 作用域切换、源文件预览与一键切换回写。
- **独立精简 TS `/review-session` 与 `/review-message` 插件（`pi-grok-review`）** — 将 `grok-pi` 下的代码评审迁移为独立 TS 扩展并共享文件图标与预览库，彻底精简冗余快捷键（`↑`/`↓`、`Tab` 切 Diff/File、`t` 切 Tree/List、`Enter`/`c` 写批注、`Ctrl+S` 一键发给 Agent）并支持完整鼠标操作。
- **`read` 工具图片内联预览与 iTerm2 图形协议支持** — `pi-grok-adapter` 支持透传 Pi `read` 工具返回的图片内容，`xai-grok-pager` / `xai-grok-pager-render` 扩展支持 Kitty 与 iTerm2 滚动区图片内联叠加渲染。
- **`@` 下拉支持文件夹引用** — `@` 现在能引用整个文件夹，并且模型真的能知道里面有什么。
  - **目录一眼可辨**：目录行统一以 `/` 结尾，接受之前就能分清文件夹和文件；以前只能接受后看下拉跳到哪才知道。
  - **Tab/Enter 直接取整个文件夹**：目录模式过去在接受时下钻，导致无法引用目录本身（选中 `crates/` 一定进入 `crates/<子目录>/`）。现在 Tab/Enter 会在文件夹上闭合一枚 `@crates/common` chip，**右方向键**保留逐层下钻——用右方向键探索，用 Tab 取当前所见。
  - **文件夹内容真正传给模型**：Pager 只是把 `@path` 当字面量插入，Pi 核心不展开，所以文件夹引用过去只是一个裸路径。`pi-grok-mentions` 现在在提示词阶段解析裸 `@path`，指向目录时注入 `referenced_objects` 大纲：单层、已排序、跳过点文件、最多 200 条并注明「还有 N 条」。文件路径与不存在的路径不受影响，`@kind:id`、`@!`、`@path:10` 等形式保持原有处理。

## [0.1.14-beta.8] - 2026-11-21

### Fixed

- **Mention chips failed to compile** — `accept_mention_entry` passed a `String` where `replace_range_with_element` expects `Option<Line<'static>>`, so `xai-grok-pager` did not build and `v0.1.14-beta.7` published no assets. Accepted `@kind:` chips now render through `mention_ref_display`: `@` and the `kind:` separator in the dim accent, the kind in the path accent, the title in primary text — the same family as file chips. A plain `.into()` would have compiled but dropped the chip styling. The chip also falls back to the object id when a provider omits a title, so it never renders empty.

### 中文发布说明

- **修复 `@` 引用 chip 无法编译** — `accept_mention_entry` 传给 `replace_range_with_element` 的是 `String`，而该参数要 `Option<Line<'static>>`，导致 `xai-grok-pager` 编译失败、`v0.1.14-beta.7` 没有产出任何资产。现在通过新增的 `mention_ref_display` 渲染带样式的 `Line`：`@` 与 `kind:` 分隔符用暗色强调，kind 用路径色，标题用主文本色，与文件 chip 同一风格（单纯加 `.into()` 虽能过编译，但会丢掉 chip 配色）。提供方缺标题时回退到对象 id，chip 不会渲染成空。

## [0.1.14-beta.7] - 2026-11-21

### Added

- **Extensible `@` object mentions** — the `@` completion dropdown now serves structured objects, not just files. Rust owns the generic capability (catalog state, prefix/alias matching, dropdown rendering, atomic chip insertion); TypeScript extensions own the concrete providers, so a new object type is an extension registration rather than a Pager change. Built-in providers are `@skill`, `@session`, `@mcp`, plus the existing file search, with ASCII and Chinese aliases (`@技能:`, `@会话:`, `@工具服务:`, `@文件:`).
  - Typing bare `@` or a partial word lists matching provider headers above the usual fuzzy file rows; accepting a header drills into that provider (`@skill:`), and accepting an item inserts one atomic `@kind:title` chip that is undoable as a single edit.
  - An explicit `@<kind>:<query>` scopes the dropdown to that provider only. `@file:`, `@f:`, `@path:` and `@文件:` stay pure file search, and `@src/main.rs:10` is still a file reference — a prefix containing `/`, `\` or `.` is never treated as a provider.
  - `@session` reads the read-only PSM SQLite index (`~/.pi/agent/sessions/sessions.db`) instead of scanning JSONL transcripts. When the host Node runtime has no built-in `node:sqlite`, `pi-grok-adapter` hydrates the list from its compiled `rusqlite` reader, so the provider works either way.
  - Mention resolution happens at prompt time: the `pi-grok-mentions` extension rewrites `@kind:id` into a `referenced_objects` system-prompt section, resolving skills to their file path and sessions to a bounded recent excerpt.

### Fixed

- **Stable release notes dropped the beta train** — `scripts/extract-changelog-section.py` split a version at `-` and discarded the prerelease part, so every `0.1.14-beta.N` collapsed to the same `(0, 1, 14)` key. Betas could not be ordered against each other, which is why a final release could not summarize the betas before it. Ordering is now full SemVer (`0.1.13 < 0.1.14-beta.1 < 0.1.14-beta.6 < 0.1.14`), and a stable tag folds every `X.Y.Z-beta.N` section of its own core version into the release notes via `--with-prereleases`. The final release's own section still leads, a beta tag still emits exactly one section, and a missing stable section still fails `--strict` instead of quietly shipping betas as the body.

### Changed

- **Release runbook** — `docs/usage/release.md` documents `--with-prereleases`, the SemVer ordering guarantee, and the requirement that a stable tag have its own changelog section.

### 中文发布说明

- **可扩展的 `@` 对象引用** — `@` 补全不再只有文件：Rust 侧提供通用能力（目录状态、前缀/别名匹配、下拉渲染、原子 chip 插入），具体对象类型由 TypeScript 扩展注册，新增一类对象无需改 Pager。内置 `@skill`、`@session`、`@mcp` 与原文件搜索，并支持中文别名（`@技能:`、`@会话:`、`@工具服务:`、`@文件:`）。
  - 裸 `@` 或部分词会在文件结果上方列出匹配的提供方分类行；回车分类行进入该提供方（`@skill:`），回车具体条目则插入一枚 `@kind:标题` chip，整次插入是一个撤销步。
  - `@<kind>:<query>` 把下拉收敛到该提供方。`@file:`、`@f:`、`@path:`、`@文件:` 仍是纯文件搜索；`@src/main.rs:10` 仍是文件引用——前缀含 `/`、`\` 或 `.` 时不会被当成提供方。
  - `@session` 直接只读 PSM 的 SQLite 索引（`~/.pi/agent/sessions/sessions.db`），不扫 JSONL 原文；宿主 Node 没有内置 `node:sqlite` 时，`pi-grok-adapter` 用编译进来的 `rusqlite` 补全列表，两种运行时都可用。
  - 引用在提示词阶段解析：`pi-grok-mentions` 把 `@kind:id` 改写成 `referenced_objects` 系统提示段，技能解析到文件路径，会话附带一段有长度上限的近期摘要。
- **修复正式版说明丢失 beta 段落** — 提取脚本原先在 `-` 处截断版本号，把 `0.1.14-beta.N` 全部压成同一个 `(0, 1, 14)`，导致 beta 之间无法排序，正式版也就无法汇总此前的 beta。现在按完整 SemVer 排序（`0.1.13 < 0.1.14-beta.1 < 0.1.14-beta.6 < 0.1.14`），非 beta tag 会通过 `--with-prereleases` 把同核心版本的所有 `X.Y.Z-beta.N` 段落并入 release notes；正式版自己的段落仍在最前，beta tag 仍只输出一段，正式版段落缺失时 `--strict` 依旧失败，不会拿 beta 段落顶替。
- **发布手册** — `docs/usage/release.md` 补充 `--with-prereleases`、SemVer 排序保证，以及「正式版必须有自身段落」的要求。

## [0.1.14-beta.6] - 2026-11-21

### Added

- **Configurable thinking stream mode** — F2 → Appearance → Thinking → **Thinking stream mode** (`[ui].thinking_stream_mode`) offers three live-switchable modes to eliminate scrollback bounce during multi-tool turns:
  - `inline` (**Inline preview**, default): existing multi-line truncated preview.
  - `single_line` (**Single-line ticker**): renders live thinking on one fixed row (`Thinking… · <rolling tail>`) with right-anchored horizontal scrolling (Unicode/CJK width-aware, left-edge `…` + dim fade cue, and `<signature>` / `**` sanitization).
  - `height_hold` (**Height hold**): locks scrollback high-water height as virtual bottom reserve when a thinking block collapses or folds into a verb group mid-turn so the scrollbar and upper transcript stay stationary while subsequent tool calls fill the reserved space; releases cleanly when the turn finishes.

### Changed

- **Pi-slim feature gating & CI cleanup** — gated `sentry`, `mixpanel`, `bm25`, `moka`, and `kanal` behind optional stock features, removed redundant test/lab workflows, and added a manual-only Linux workflow for pi-slim boundary checks.

### 中文发布说明

- **可配置的思考流展示模式（Thinking stream mode）** — F2 → Appearance → Thinking → **Thinking stream mode**（`[ui].thinking_stream_mode`）支持三种模式实时切换，解决多轮工具调用期间思考块反复展开/折叠导致的视口闪烁：
  - `inline`（默认）：保持原有流式多行截断预览。
  - `single_line`（**Single-line ticker**）：单行固定高度展示 `Thinking… · <流式尾部>`，超宽时右锚定水平滚动（兼容中文双宽字符、左边缘 `…` 与暗色渐隐提示，并自动清洗 `<signature>` 与 `**` 标记）。
  - `height_hold`（**Height hold**）：思考块在 Turn 内顶高后折叠或被工具聚合行吸收时，将回缩高度保留为底部虚拟留白，保持滚动条与上方历史位置完全不动，后续新增工具调用自然填充留白，Turn 结束时统一释放。
- **Pi-slim 特性拆分与 CI 精简** — 将 `sentry`、`mixpanel`、`bm25`、`moka`、`kanal` 收口到可选 stock 特性下，移除冗余测试工作流并补充手动触发的 Linux 边界检查工作流。

## [0.1.14-beta.5] - 2026-11-21

### Added

- **Reply emphasis pills** — F2 → Agent → Pi features → **Pi reply emphasis** (`[ui].pi_emphasis`, default on). The agent writes `[[Done]]`, `[[Failed]]` and `[[Needs you]]` beside the things they describe, and the Pager draws each as a chip whose colour and icon come from the word. Seven tones: green settled, red wrong, yellow look-here, solid red consequences, cyan kind-of-work, blue ownership, soft blue context. Display only — stored messages, copied text and exports keep the original `[[Word]]` Markdown. A host bridge extension (`pi-grok-emphasis`) adds the `reply_style` system-prompt section, since Pi runs in `rpc` mode and its own markdown transformers never fire here.
- **Tool call density** — F2 → Appearance → Tool calls → **Tool call density** (`[ui].tool_call_density`) and `/density` mirror the native Grok tool-call density: five levels (Detailed, Diff focus, Balanced, Grouped, Compact) decide whether edits render a diff or a one-line `+N/-M` row, whether shell commands keep their output preview, and which tool runs fold into a single summary row. Switching a level re-materializes the current transcript. The retired `collapsed_edit_blocks` and `group_tool_verbs` settings migrate to the closest level on first read.

### Changed

- **Apple Silicon-only standalone macOS builds** — new beta tags, the macOS release-cache warmer, and the independent macOS compile lab default to ARM64 only. Stable releases retain all six platform targets; explicitly requested manual release targets remain supported.
- **Pi-slim decoupling progress** — moved the sampler runtime outside the Pi compile closure and sank pure auth configuration below shell and login.

### Fixed

- **Herdr full-lifecycle authority takeover** — withholds session identity until the absolute session file path is materialized (avoiding ID-locked fallback), preserves `session_start_source` across deferred `agent_start` and in-process session replacements (`new` / `resume` / `fork`), and preserves fast lifecycle transitions across bounded socket backlogs.
- **Fresh-session context bar** — preserves the context status bar on fresh sessions and tolerates compact context status rendering.

### 中文发布说明

- **回复强调标签（Reply emphasis pills）** — F2 → Agent → Pi features → **Pi reply emphasis**（`[ui].pi_emphasis`，默认开启），支持在回复中将 `[[Done]]`、`[[Failed]]`、`[[Needs you]]` 等标记渲染为带颜色与图标的胶囊标签（仅展示层，复制与导出保留原 Markdown）。
- **工具调用密度（Tool call density）** — F2 → Appearance → Tool calls → **Tool call density**（`[ui].tool_call_density`）与 `/density` 对齐原生五档密度（Detailed / Diff focus / Balanced / Grouped / Compact），切换后实时重绘当前对话，并自动迁移旧的 `collapsed_edit_blocks` 与 `group_tool_verbs` 配置。
- **Beta 默认仅构建 Apple Silicon ARM64** — 新 beta tag、macOS 缓存预热及独立编译实验默认仅构建 ARM64；正式版仍构建全部六平台。
- **修复 Herdr 生命周期权威接管** — 等 session 文件落盘后再上报绝对路径，并在延迟的 `agent_start` 与会话切换上报中保留合法的 `session_start_source`（`startup` / `new` / `resume` / `fork`），同时在有界队列下保留快速状态跃迁，避免 pane 永久回退到 `default_known_agent_idle_fallback`。
- **修复新会话上下文状态栏** — 保留新会话的 context bar 显示并兼容紧凑上下文渲染。

## [0.1.14-beta.4] - 2026-11-15

### Added

- **Timeline hover haptics strength setting** — F2 → Mouse → Scrolling → **Timeline hover haptics** (`[ui].timeline_haptics`) offers `off`, `light`, `medium` (default), and `strong`. macOS only. `Light` keeps AppKit's soft guide-snap pulse; `medium` and `strong` use `NSHapticFeedbackPatternLevelChange`, the only simulated detent the system provides, with `strong` repeating it.

### Changed

- **Herdr integration enabled by default** — the built-in Pi lifecycle bridge now starts automatically in Herdr (and is inert outside it), with an explicit `[ui].pi_herdr = false` opt-out in F2.
- **macOS-only beta releases** — pushing a `-beta.N` tag now builds only macOS ARM64 and Intel archives by default. Stable tags still build all six platforms; manual dispatch can override the matrix explicitly.
- **Timeline tick haptics are materially stronger** — the rate cap drops from 50 ms to 30 ms so a normal flick is not collapsed into a single pulse, and one pointer event that skips several ticks now pulses once per crossed tick (capped at four) instead of firing once. Default strength also moves from `alignment` to `levelChange`.

### Fixed

- **Herdr Header lifecycle delivery** — serializes session identity and state events, parses socket API replies and retries bounded failures with stderr diagnostics. Adds regression coverage for delayed replies, session replacement and errors; real Header authority still requires fresh-pane validation.
- **Release notes listed archives the run never built** — the install footer now enumerates the assets resolved by `prepare-matrix` (passed to `extract-changelog-section.py` as repeated `--asset`), so a single-platform beta advertises only the one archive it publishes instead of the full six-platform list.
- **Release CI pinned to `ubuntu-24.04`** — the `ubuntu-latest` label migrates to Ubuntu 26 (announced deadline 2026-10-19), so the three Ubuntu jobs and the `linux-x86_64` matrix runner are pinned to an explicit image.
- **Actions runtime deprecations** — `checkout@v4` → `v7`, `upload-artifact@v4` → `v7`, `download-artifact@v4` → `v8`, `action-gh-release@v2` → `v3`; all four now run on Node 24 instead of the deprecated Node 20.

### 中文发布说明

- **Herdr 默认开启** — 内置 Pi 生命周期桥接在 Herdr 内自动工作，环境外静默不运行；仍可通过 F2 或 `[ui].pi_herdr = false` 显式关闭。
- **beta 仅构建 macOS** — 推送 `-beta.N` tag 默认只构建 Apple Silicon 和 Intel 两个 macOS 归档，正式版仍构建六个平台；手动 Dispatch 可覆盖目标。
- **Herdr Header 状态上报修复** — Session 和 State 使用同一有序队列，解析 Socket API 成功与错误响应，失败有有限重试与日志；实际 Header authority 尚待发行版独立验收。
- **时间线 hover 触感强度可调** — F2 → Mouse → Scrolling → **Timeline hover haptics**（`[ui].timeline_haptics`）可选 `off`、`light`、`medium`（默认）、`strong`，仅 macOS 生效。`light` 保留 AppKit 的柔性对齐脉冲；`medium` 与 `strong` 使用 `NSHapticFeedbackPatternLevelChange`（系统唯一提供的模拟段落感），`strong` 会重复两次。
- **时间线 tick 触感明显增强** — 节流上限从 50ms 降到 30ms，正常划动不再被压成单次脉冲；一次指针事件跨过多格时按跨过的格数各触发一次（上限四格）。默认强度也从 `alignment` 改为 `levelChange`。
- **发布说明会列出本次并未构建的包** — 安装页脚改为按 `prepare-matrix` 解析出的实际 asset 列表生成（以重复的 `--asset` 传给 `extract-changelog-section.py`），单平台 beta 只会列出真正发布的那一个包，不再虚假宣传六个平台。
- **发布 CI 固定到 `ubuntu-24.04`** — `ubuntu-latest` 标签将迁移到 Ubuntu 26（公告期限 2026-10-19），因此三个 Ubuntu job 与 `linux-x86_64` 矩阵 runner 改为显式镜像。
- **Actions 运行时弃用** — `checkout@v4` → `v7`、`upload-artifact@v4` → `v7`、`download-artifact@v4` → `v8`、`action-gh-release@v2` → `v3`，均改用 Node 24。

## [0.1.14-beta.3] - 2026-11-13

### Added

- **Pi working-message projection (F2, default off)** — Extensions that call `ctx.ui.setWorkingMessage()` now reach grok-pi's turn status row. Pi's RPC mode implements that call as a no-op, so a new always-on `pi-grok-working-message` extension mirrors it through `setStatus`; the adapter forwards it as `pi/ui/working_message` and the Pager may substitute it for `Thinking`, `ToolRunning`, `WritingToolCall`, and `Waiting` labels. Enable via F2 → Agent → Pi features → **Pi working message**. Permission prompts, plan approval, cancellation, `Responding`, `Compacting`, and retries always keep their native labels. Spinner cadence, phase timer, `[stop]`, turn timer, and token count are unchanged.
- **Single-platform beta releases** — `workflow_dispatch` on the release workflow accepts a `targets` input (comma-separated keys). Pass `macos-arm64` to build only the macOS ARM64 asset for a local beta; leaving it empty builds all six as before. Tag pushes are unaffected. The platform catalog now lives in `scripts/release-targets.json`.

### Changed

- **Release matrix is resolved dynamically** — a `prepare-matrix` job reads `scripts/release-targets.json` and emits the build matrix, with validation of requested keys. The six platform definitions moved out of `release.yml` into that single source of truth.

### Fixed

- **`/whimsical` disappearing under grok-pi** — the extension no longer returns early in RPC mode, so its command registers while only the component panel stays TUI-only. Its quote/timer loop also stays active so the new working-message mirror can forward it to the Pager.

### 中文发布说明

- **Pi working message 投影（F2 开关，默认关闭）** — 扩展调用 `ctx.ui.setWorkingMessage()` 设置的文本现在能显示在 grok-pi 的 turn status 行。Pi 在 RPC 模式下把该调用实现为空操作，因此新增常驻扩展 `pi-grok-working-message` 把文本镜像到 `setStatus`，adapter 转发为 `pi/ui/working_message`，Pager 用它替换 `Thinking`、`ToolRunning`、`WritingToolCall`、`Waiting` 四种标签。开关位于 F2 → Agent → Pi features → **Pi working message**。权限提示、计划审批、取消、`Responding`、`Compacting`、重试始终保持原生标签；spinner、相位计时、`[stop]`、轮次计时和 token 计数不变。
- **Beta 版可只构建单平台** — 发布工作流的 `workflow_dispatch` 新增 `targets` 输入（逗号分隔的 key）。填 `macos-arm64` 即只构建 macOS ARM64 一个包，适合本地单人测试；留空仍构建全部六个平台，tag push 行为不变。平台清单统一放在 `scripts/release-targets.json`。
- **发布矩阵改为动态生成** — 新增 `prepare-matrix` job 读取平台清单并输出 matrix，同时校验输入的 key；六个平台定义从 `release.yml` 移到该单一数据源。
- **修复 grok-pi 下 `/whimsical` 命令消失** — 扩展不再在 RPC 模式下整体提前返回，命令照常注册，仅组件面板限 TUI；语录与计时循环保持运行，以便新镜像扩展把文本转发给 Pager。

## [0.1.14-beta.2] - 2026-11-12

### Added

- **Status tool call visibility** — F2 → Appearance → Tool output → Show status tool calls now defaults on for calls also represented by task, todo, goal, scheduler, or workflow status. Turn it off to restore compact suppression for subsequent calls and history replay; task status and waits remain active. A call's visibility stays fixed while it is running.
- **Timeline tick haptics on macOS** — moving the pointer across timeline ticks requests native alignment feedback, throttled to at most one pulse per 50 ms. Other platforms perform no haptic action.

### Changed

- **Release build toolchain** — release CI reads the Rust channel from `rust-toolchain.toml` and verifies that the matrix target is installed, instead of using a separately pinned toolchain.

### 中文发布说明

- **状态工具调用显示** — F2 → Appearance → Tool output → Show status tool calls 默认开启，显示同时由 task、todo、goal、scheduler 或 workflow 状态界面表示的工具调用。关闭后，后续调用和历史回放恢复精简隐藏；任务状态和等待机制仍然有效。运行中的调用保持开始时的显示状态。
- **macOS 时间线刻度触觉反馈** — 指针经过时间线刻度时请求系统对齐触觉反馈，最多每 50 毫秒触发一次；其他平台不执行触觉操作。
- **发布构建工具链** — 发布 CI 从 `rust-toolchain.toml` 读取 Rust 版本，并检查矩阵目标是否已安装，不再单独固定工具链版本。

## [0.1.14-beta.1] - 2026-11-12

### Added

- **Incremental tree projection for plain-text histories** — text-only Pi tree navigation outside minimal mode reuses unchanged conversation prefixes via `text_tree_projection`; stateful, custom or tool entries keep the existing full replay. Tree navigation gets an in-progress guard and projection fallback is covered by dispatch tests.
- **`/fork-to-dashboard` message fork command** — fork a selected message and land on the Agent Dashboard. The fork picker carries a dashboard target and routes through the new `Action::ForkToDashboard`; the command registers next to `/fork`.
- **Native Goal workspace** — Goal detail becomes a full workspace overlay with Overview / Timeline / Diagnostics tabs (keyboard `1`/`2`/`3`, Tab/hjkl navigation and mouse tab clicks). Goal state is tagged per session: a late clear cannot drop a newer goal, GoalUpdated is suppressed before the TUI attach, and bootstrap session switches reset stale host state.
- **Ondine Mermaid rendering with Open SVG action** — pinned Ondine compiles Mermaid to PNG with vendored RobotoMono; Open Image produces a PNG and Open SVG opens the separately cached vector version through the same isolated render worker. Terminal ASCII diagrams remain independent.
- **`bash_env_tool` environment tool** — manage project and session env layers with set/delete/list; .env entries stay read-only as `$ENV_FOO` while tool-set keys are injected verbatim (`$FOO`).
- **Extension dev folder loading** — bundled Pi extensions can load from a dev folder, swapping the source origin without changing the enabled set.

### Changed

- **Team V2 message delivery and model-error terminal status** — team messages merge into 25 ms batches with automatic flush and duplicate coalescing; FINAL_ANSWER steers an active parent instead of waiting out its tool loop; per-target delivery failures are isolated. Capability modes collapse to read-only and all. 98/98 extension tests pass against installed Pi 1.5.0.
- **Subagent config UI rewritten as full-screen pi-tui** — runtime settings and UI primitives split into dedicated modules with keyboard and mouse interaction; the embedded subagent extension bundles the new files.
- **Rust toolchain bumped to 1.97.0** — required by the pinned Ondine compiler.

### Fixed

- **iTerm2 Read image viewer** — OSC 1337 image dimensions use bare cell counts; the Read viewer hides during resize, overlay-owned cells repaint on updates, and the block viewer loads Read images for iTerm2 with a text fallback when no graphics protocol exists.
- **Goal lifecycle races** — a late old-session bridge notification cannot enter the new session's Pager state (including a stale `goal_cleared` tombstone), and an in-flight clear from an older execution generation cannot remove a newer goal created or restored with a different ID.

### Dependencies

- **pi-main submodule** advances to upstream v1.5.2+100 (`a40abecaa`), 834 upstream commits across v1.4.0-v1.5.2.


## [0.1.13] - 2026-11-06

### Added

- **Subagents V2 team surface replaces V1 single-agent tools** — under team mode only the team tools register: `spawn_team` gains call-level members/model/thinking_level/max_turns/capability_mode/instructions/timeout_ms overrides, `spawn_team_agent` gains description and capability mode, and the five V1 single-agent tools stay unregistered while V1 commands and Rust bridge commands remain. New `team_report` routes ready/blocked/failed/dropped results (blocked maps to `WAITING_DECISION`); consecutive `team_send_message` calls merge per sender/target with a flush before the next team action or turn end; `team_list` shows quiet gaps and pending questions; queued recipients get priority on `team_followup_task`.
- **Single-click folding for tool/summary cards** — foldable tool and summary cards toggle on the first click in every selection mode regardless of `keep_text_selection`; conversation messages keep their double-click fold/word-select behavior, and viewer, inline-edit, and plan-preview double-click actions stay intact. Clearing a pending click after drag-end stops stale clicks from re-folding.

### Changed

- **Process-level slash catalog seeding** — deferred fresh-start attach publishes the bootstrap model catalog, then a host-level `x.ai/commands/update`, before routing queued `session/new` requests, so Welcome autocomplete no longer waits for a session-scoped `AvailableCommandsUpdate`. Welcome, dashboard, and the active pre-session agent are seeded while inactive sessions keep their own catalogs; a serialization or acknowledgement failure now fails the attach.
- **Live native diffs from streamed tool-call arguments** — `toolcall_start/delta/end` project independently of execution: Bash arguments stay hidden until canonical execution start, while file arguments render provisional native diffs (oldText before newText) with path-only prefixes that do not reflow cards; Edit blocks carry a content generation so the open viewer rebuilds in place with live +/- counts. Fold/Enter state survives argument streaming.

## [0.1.12-beta.1] - 2026-10-30

### Added

- **Goal mode: the agent can set its own goal** — the injected goal extension now registers `create_goal({ objective, token_budget? })` alongside `update_goal`, mirroring codex's `create_goal`/`get_goal`/`update_goal` tool family. The tool only fires on an explicit user request, rejects empty or >4000-character objectives and non-positive budgets, and refuses to shadow an already-active goal so `/goal` stays the replace path. Adapter and Pager treat both goal tools as goal-surface tools, so a model-created goal refreshes the native `GoalUpdated` status bar without adding a second UI.
- **Remote TUI mouse input** — inline and overlay components now receive normalized Pi mouse events, including pointer capture, drag/release, click counts, modifier keys and accelerated wheel scrolling. Events outside the component continue through Pager's normal input path.
- **Pi background Bash context injection** — completed background tasks are appended as native `custom_message` entries at Pi turn boundaries, so the next model request sees their result without waiting behind the follow-up queue. Pager task status remains on its immediate out-of-band channel.
- **Per-agent subagent model settings** — configure each Pi subagent's model and thinking level independently, with an explicit Bash capability floor for the explore profile.

### Changed

- **Live Pi tool arguments** — partial JSON arguments stream into the existing tool card and update in place when the final call arrives.
- **Pager session replay** — rebuild the Pi session tree from the flat append log, preserving the active parent chain and replayed tool-call updates.
- **Plan mode exit** — the running turn now receives an explicit reminder when Plan mode is switched off.
- **Faster first paint** — render the native Pager before attaching the Pi RPC backend, reducing the startup black screen.
- **Code review and settings** — side-by-side edit diffs support word-level highlights; F2 search remains visible even before a query is entered.
- **Codemode cards open with the script and results** — a new Codemode card now shows the script, the nested-call list and the output preview by default instead of the title alone, and the blank line between the title and the script is gone. Left-arrow folding still returns to the title-only row.
- **Pi fake-cursor rendering** — Remote TUI frame projection converts Pi's fake-cursor APC markers to ANSI reverse-video spans and removes hardware-cursor markers before Pager renders the frame.

### Verification

- Remote TUI host, transport and Rust bridge: `bun test extensions/pi-grok-remote-tui/index.test.ts extensions/pi-grok-remote-tui/transport.test.ts extensions/pi-grok-rust-tui-bridge/index.test.ts` — 15 passed.
- Background Bash / Eval v2 production regression: `node extensions/pi-grok-bash/test-v2.1.mjs` — PASS.
- Pi adapter: `./scripts/cargo-shared.sh test -p pi-grok-adapter` — 198 passed.
- grok-pi binary: `./scripts/cargo-shared.sh test -p xai-grok-pager-bin --bin grok-pi` — 96 passed.
- Focused Pager tests: Remote TUI 23, Codemode 17, always-active search 4, feedback search bar 1, side-by-side diff 7 — 52 passed.
- Rust formatting for every modified Rust source and `git diff --check` — PASS.

## [0.1.11] - 2026-10-21

### Changed

- Promote the tested 0.1.11 beta series to the new **0.1.11 stable release**, with six freshly built platform binaries and installers. The shipped `grok-pi --version` is stamped `0.1.11` (without `-beta`).
- Carry forward the beta.2 theme and session code-review improvements, including current Pi maximum-reasoning colors and dark/light language icons.
- Preserve the beta.3 release-build optimizations: faster cross-platform Rust code generation, smaller stripped Linux archives, removal of wasteful per-tag target-cache uploads, and separate CI timing diagnostics.

### Verification

- The immediately preceding `v0.1.11-beta.3` release passed all six GitHub Actions builds and completed release publication; measured end-to-end release time dropped from about 64 to 42 minutes and six downloadable archives from about 337 MB to 155 MB.
- Stable `v0.1.11` will be built and published exclusively by GitHub Actions. No local Rust build is run; any uncommitted development features remain excluded.

## [0.1.11-beta.3] - 2026-10-21

### Changed

- Speed up six-platform GitHub release builds: use 16 Rust codegen units, disable Thin LTO and emitted DWARF, and keep Cargo incremental compilation off in CI. Retain existing panic, linker hardening, sandbox and product features.
- Strip symbols from Linux distribution binaries to shrink the unusually large Linux download archives. macOS and Windows retain their previous symbol-stripping behavior.
- Stop uploading multi-gigabyte Rust build caches from tag releases: a new release tag cannot reuse caches scoped to a different release tag, so the old uploads added substantial churn without cross-release reuse.
- Collect per-platform Cargo timing reports, elapsed build times and post-build disk usage in GitHub Actions. Keep diagnostic artifacts separate from downloadable release binaries.

### Verification

- Static GitHub Actions configuration and changelog checks only on the development machine. No local Rust build, check, or tests; the six-platform beta build is delegated exclusively to GitHub Actions.
- Release performance and artifact-size outcomes are pending actual CI measurements against the 0.1.11-beta.2 baseline.

## [0.1.11-beta.2] - 2026-10-20

### Changed

- Align the max-reasoning prompt border with Pi's current built-in palette: dark `#FE5462`, light `#FE7479`.
- Update the optional `pi-main` source submodule to upstream commit `26293e74f`.
- Include colored language icons with dark/light theme support in session code review.

### Verification

- Compared max colors with Pi's own color parser; checked the prompt mapping, change scope, Rust formatting, and diff whitespace. No local Cargo build or Rust test suite was run; platform builds are delegated to release CI.

## [0.1.11-beta.1] - 2026-10-14

### Added

- **Resident mcpeval daemon** — the Eval MCP bridge now runs as a resident daemon (`mcpeval-mcp-facade`, OAuth, protocol, registry, and web modules) with daemon/OAuth regression coverage, instead of spawning per-request handlers.
- **Provider-qualified model labels** — the adapter includes the provider in Pi model labels so same-named models from different providers are distinguishable in the picker.

### Changed

- Statically integrated upstream Grok `2bdd1d6a` (seven monorepo syncs: daemon/Remote Control runtime, structured MCP, permission-rule extraction, memory/workflow APIs, plan/queue/subagent UX), replaying fork seams and upstream API moves across the fused Pager layer and restoring the `xai-grok-shell` workspace dependency dropped by the upstream merge.
- Windows builds bump `find-msvc-tools` to 0.14 for the `FILE_ATTRIBUTE_TEMPORARY` type.

### Fixed

- Restored the subagent-catalog pane chain and `ActivePane::Catalog` arms lost in the upstream merge.

### Verification

- Test build only: no six-platform release publication; mcpeval daemon/OAuth suites and adapter model-label tests were added alongside. Platform binaries are delegated to later beta tags.

## [0.1.10] - 2026-10-06

### Added

- **Tool trace shortcut hint** — the scrollback shortcuts bar now advertises `← trace` (vim mode: `h trace`) whenever the selected collapsed entry carries tool-call traces, matching the existing behavior where ← opens the tool-trace modal instead of folding. Entries without traces show no hint.

### Changed

- Promotes the 0.1.10 beta line (beta.1 through beta.10) to stable: the first stable 0.1.10 release ships the same six platform assets and installer scripts the beta tags used.

### Fixed

- **Codemode cards now open the fullscreen viewer on Enter** — codemode tool cards were excluded from the block-viewer gate, so Enter (plus the selection ↗ button and the viewer's ←/→ card navigation) silently did nothing even though the card's own preview reads "press Enter to view". A dedicated viewer now shows the full script, every nested call with untruncated arguments and errors, and the complete script output.
- **Resumed sessions showed 0ms on tool cards** — during session replay each tool call's start and completion arrive in one batch, so the wall-clock timer measured only the batching latency and every tool card displayed 0ms. Replayed completions now take their duration from the agent-stamped start/end timestamps (the same values the Tool trace viewer reports); live completions keep the monotonic timer.
- **Codemode nested call durations were silently dropped** — Pi reports fractional `performance.now()` milliseconds (`durationMs: 12.94…`), which the integer-only parse discarded; nested call rows now round to the nearest millisecond.
- **Quiet Eval cells always render** — an Eval v2 cell that never called a host tool now renders as a normal Eval card (source + output) regardless of the effects-first setting, and stays visible under Eval-v2-only instead of vanishing behind its absent effect rows. The extension records the per-cell host tool-call count in the result details; payloads from older extensions keep the previous behavior.

## [0.1.10-beta.10] - 2026-09-30

### Added

- **Pi Codemode native rendering** — Pi `codemode` tool calls now render as a dedicated Grok Pager card (Pi-style): the syntax-highlighted script, the nested tool-call list with live status/duration/cost (including `models.*` classifier costs that produce no tool rows), and the header-stripped script output with a spilled full-output hint. The adapter suppresses the nested calls' separate native rows so live sessions and `/resume` replay show the same card.

### Fixed

- **`pi_eval_v2_display_mode = "legacy"` was a no-op under `pi_eval_v2_only`** — the adapter dropped the top-level `eval` card before the Pager ever saw it, so the legacy source/result renderer had nothing to render. The adapter now reads the same `[ui]` key as the Pager and keeps the card whenever `legacy` is selected; `effects` still hides it and shows only the nested effects. Live turns and `/resume` replay share one predicate, so a resumed session no longer disagrees with the live one.

- **eval-pi-mcp URL was never surfaced** — the binding/URL notification fires during Pi's `session_start`, which races the host bootstrap window; the Pager silently dropped `info` notifications that arrived before any agent view existed, so the MCP ran (a binding ID was issued every launch) while the URL never appeared. The Pager now queues info notifications that land before the first agent view and flushes them into its scrollback as persistent system blocks; the extension additionally persists the live binding to `~/.grok-pi/eval-pi-mcp/binding.json` (0600, removed on close) and the notification points at that recovery path.

### Verification

- Release verification passed the 96-test `grok-pi` bin suite, the 189-test `pi-grok-adapter` suite, `cargo check` for the `grok-pi` bin, rustfmt on both touched crates, the changelog self-test with strict beta.10 section extraction, and `git diff --check`. Release-prep compile fixes were required first: the codemode commits landed without building — mismatched `Eval`/`Codemode` match-arm bindings in `tool_usage.rs` and `verb_group.rs`, a missing `CodemodeToolCallBlock::with_error`, and an `Option<&str>` destructure in the adapter's codemode header stripper.

## [0.1.10-beta.9] - 2026-09-30

### Added

- **Web Config workbench** — reworked `/pi-config web` and `/pi-models web` as a responsive bilingual configuration workspace with global search, session/default-model context, light/dark themes, provider/model duplication, advanced headers and compatibility fields, editable resource paths, translated Grok/F2 settings, grouped Pi settings, and explicit staged saving with conflict feedback. The existing loopback/authentication and product-isolated configuration boundaries remain in place.
- **PR #10: Remote TUI input ownership** (kyrosle) — correctly deliver Shift/Ctrl/Alt/Super key presses, protect interactive component input from the chat composer and unrelated global shortcuts, preserve component focus/lifecycle, and serialize keyboard transport with instance-scoped identity. Include tests for modified keys and transport ordering.
- **Selectable Pi Codemode** — F2 Built-in tools now includes an opt-in `codemode` switch. When selected, grok-pi explicitly loads Pi's `builtin:codemode` extension for the next session; it remains off by default and normal CLI tool exclusions stay authoritative.

### Changed

- **Pi baseline** — grok-pi now requires Pi `0.99.0+`, matching the built-in Codemode/MCP baseline; Pi `0.84.3` is no longer supported.
- Carries forward the `v0.1.10-beta.8` Eval v2 MCP integration (official TypeScript SDK, binding ID + URL secret, bounded image resources, optional npm `tokenizers` accounting). The `beta.8` build was cancelled before binaries were published; use this combined `beta.9` prerelease for all three changes.

### Fixed

- **Manual release publishing** — publishing an already-existing tag no longer passes `target_commitish` to the Releases API, avoiding GitHub's workflow-write permission rejection during `workflow_dispatch` rebuilds.

### Verification

- The combined Grok-Pi Cargo check, 18 Web Config/Remote TUI Bun tests, 34 synthetic-browser workbench checks, and Eval/MCP regression checks passed.
- Release refresh verification passed the 96-test `grok-pi` bin suite, production `xai-grok-pager --lib` check, direct Pi `0.99.1` `builtin:codemode` RPC smoke test, locked `grok-pi` Cargo build, changelog self-test, shell syntax checks, rustfmt, and `git diff --check`. The broad Pager lib-test remains blocked by pre-existing stale test fixtures unrelated to this release; local `build.sh` also stops in the optional `pi-main` 0.82.1 TypeScript checkout before reaching Cargo, while the release-equivalent Rust build succeeds.

## [0.1.10-beta.8] - 2026-09-29

### Added

- **Eval v2-only MCP (opt-in)** — enable `[ui].pi_eval_v2_only = true` and `[ui].pi_eval_mcp = true` (F2, restart required) to expose the *existing live Pi Eval v2 runtime* through the official TypeScript MCP SDK's authenticated, loopback-only Streamable HTTP endpoint. The session notification prints a unique binding ID and a separate secret URL; each `get_context`, `get_desc`, or `execute_eval` call requires that binding ID. Session switching and shutdown invalidate the endpoint.
- **Binding and image safety** — issued IDs are persistently reserved with a local exclusive file lock and are never recycled. Eval v2 results and nested Pi `read` images are exposed as bounded binding-scoped MCP `resource_link` entries via `resources/list` and `resources/read`, rather than printing image base64 into tool output.
- **Optional `tokenizers` accounting** — count MCP text-input and text-output payload tokens with a matching `tokenizer.json` using the npm `tokenizers` package. If the optional package or tokenizer file is unavailable, return explicit `unavailable`/null token counts rather than approximate or claim provider-billed usage.

### Verification

- Extended native F2 configuration and Rust extension injection, plus official MCP SDK end-to-end tests for resource reads, authentication, session rotation and thirty in-process/cross-process binding reservations. Existing Eval v2.1 production regression and grok-pi Cargo check passed.
- **Beta setup**: to use MCP, install `@modelcontextprotocol/sdk` and `zod` into the Pi npm tree if missing; for token counts additionally install `tokenizers` and set `PI_GROK_EVAL_MCP_TOKENIZER_FILE` to a model-compatible `tokenizer.json`. See `extensions/pi-grok-bash/README.md` for the full setup and security guidance.

## [0.1.10-beta.7] - 2026-09-25

### Fixed

- Hardened release CI after the beta.6 build cancellation by capping platform builds at 90 minutes and disabling multi-GiB Rust cache uploads from failed builds, avoiding stale failed-build cache entries and unbounded runner time.

## [0.1.10-beta.6] - 2026-09-25

### Changed

- Release CI now keeps persistent Rust build caches only for the slower macOS and Windows builders, preventing six roughly 2 GiB target caches from competing for GitHub's per-repository Actions cache quota.

### Fixed

- Corrected ordinary tool-call argument rendering and subagent stdout handling in the Pager, including the related ACP session-routing behavior and regression coverage.

## [0.1.10-beta.5] - 2026-09-23

### Changed

- Completed the recent Pi session follow-up work across notification delivery, task-pane status rendering, ACP session handling, settings, and related Pager/Shell integration paths.
- Added the scheduler command usage and intelligent ordering configuration design note captured during the follow-up audit.

### Fixed

- Hardened background task completion notification admission, queuing, suppression, persistence, and replay behavior, with expanded regression coverage for deferred and duplicate wake scenarios.
- Refined task-pane and session-notification rendering/state handling so background completion updates remain consistent across active, deferred, and resumed sessions.

## [0.1.10-beta.4] - 2026-09-12

### Changed

- Synced grok-pi with upstream Grok `37949780`, including the latest Pager, Shell, sampler, workspace, protocol, auth/login, and terminal architecture updates while preserving grok-pi external-agent integration seams.
- Preserved grok-pi workflow backends, External/Pi session routing, `.grok-pi` project isolation, compact instruction/context forwarding, nested subagent routing, and compaction timeline behavior across the upstream merge.

### Fixed

- Restored the grok-pi tool-hook rendering module that was incorrectly removed during the upstream merge, including hook status data, inline summaries, expanded details, stop-hook summaries, and tests.
- Fixed Settings row merge regressions from the upstream `RowStyle` refactor and restored the expected restart/chevron styles.
- Preserved hook-count suffixes on narrow collapsed tool-group rows after the upstream renderer refactor.

## [0.1.10-beta.3] - 2026-09-11

### Fixed

- Release changelog self-validation now handles consecutive prerelease sections that share the same core semver (for example `0.1.10-beta.2` / `0.1.10-beta.1`), so beta tag validation no longer fails before the build matrix.

## [0.1.10-beta.2] - 2026-09-11

### Changed

- **Browser config UI modularization** — the injected Pi web-config console now assembles its HTML from separate CSS, app, i18n, UI-config, models, resources, host-settings, and settings modules instead of one monolithic page, while preserving the loopback/token security boundary and native host catalog wiring.
- Web-config host injection and server validation now explicitly bundle and validate the modular UI assets, including JSON shape checks and script/style marker safety checks; related implementation and design notes are included in the release.

## [0.1.10-beta.1] - 2026-09-11

### Added

- **Stable / beta update channels** — `grok-pi update --channel beta|stable` now persists the product-local channel in `~/.grok-pi/config.toml` under `[update].channel`; stable remains the default, and `grok-pi --version` shows the active channel.
- `grok-pi update --check --json` now reports the resolved `channel`, and beta users can follow valid `-beta.N` GitHub prereleases while still advancing to a newer final release when semver makes it the newer target.

### Changed

- Release tags containing `-beta.` are published by the existing six-platform GitHub Actions release workflow as GitHub prereleases; stable tags keep the existing non-prerelease behavior.
- Channel-aware installs fetch `install.sh` / `install.ps1` from the exact target release tag, and the installers accept pinned prerelease versions such as `GROK_PI_VERSION=v1.2.0-beta.1`. Stable update discovery never selects prereleases.

## [0.1.9] - 2026-09-08

### Added

- **Browser config console** — `/pi-config web` and `/pi-models web` serve the resource manager, provider/model editor, and F2 settings in a browser via the injected `pi-grok-web-config` Pi extension: random loopback port, per-start one-time token, `Host` validation, schema-checked atomic writes, and a zh/en UI that follows the browser locale. Without the `web` argument both commands still open the native Pager modals.
- User prompt blocks in the transcript can now be opened in the markdown block viewer.

### Fixed

- Tasks-pane view-button handling now releases its hit-test borrow before opening descendant subagents, fixing the remaining release-build borrow-check failure in Subagents V2.
- The raw Tool Trace viewer now decodes `Vec<u8>` tool payloads (`BashOutput.output`, `GrepSearchOutput.stdout`/`stderr`) back to text, so command output no longer renders as a list of ASCII byte values.
- Remote TUI keyboard repeat/release handling now mirrors Pi's focused-component dispatch semantics, fixing repeated key input over the bridge.

## [0.1.8] - 2026-09-05

### Fixed

- Release builds now import the nested subagent metadata type used by descendant Tasks-pane resolvers, fixing the cross-platform compile failure that prevented `v0.1.7` from publishing.

## [0.1.7] - 2026-09-04

### Added

- Subagents V2 now persists stable hierarchical agent identities and parent/team metadata in per-session sidecars, allowing nested teams to survive session reloads and be reconstructed outside the live Pager process.
- The root Pager Tasks pane now renders the complete recursive subagent hierarchy while child AgentViews preserve their existing focused direct-child presentation.
- Pi Session Manager integration can reconstruct persisted Grok Pi teams recursively from child session sidecars.

### Changed

- Nested subagent routing now follows the direct parent AgentView/session boundary for live updates, navigation, cancellation, and reconciliation instead of assuming every subagent belongs directly to the root.
- Pager deep-tree rows now support the same status overlays, open/view actions, keyboard/mouse navigation, and kill behavior as direct children.

### Fixed

- Cancelling a deeply nested subagent now sends the RPC through its actual parent session and clears pending-kill state recursively, including the `NothingLive` reconciliation path.

## [0.1.6] - 2026-09-03

### Added

- `/subagent-history` now opens a Pager-native searchable history picker with persisted subagent status, type, turn/tool counts, foreground/background mode, and model metadata while preserving extension-owned transcript loading.

### Changed

- Subagent `maxTurns` is now a soft wrap-up threshold: reaching it sends one reminder to summarize when practical but no longer forbids additional tool calls needed to complete or verify the task.
- Release builds cache local workspace crates per target and retain failed-build cache state, reducing repeated compilation work across release tags.

### Fixed

- Closing or cancelling the native subagent-history picker now resolves the pending Pi extension UI request explicitly, preventing orphaned reverse requests.

## [0.1.5] - 2026-09-01

### Fixed

- Terminal-native cursor coloring again follows the active theme's `accent_user` via OSC 12, preserving stock Grok behavior while software prompt cursors keep their readability-aware light-theme color.
- Release tags now validate their matching changelog section before starting the build matrix, so malformed release notes fail before expensive distribution builds begin.

## [0.1.4] - 2026-09-01

### Fixed

- Enter no longer opens the raw Tool Trace viewer; use the Left Arrow/Collapse action to inspect collapsed tool traces.

## [0.1.3] - 2026-08-31

### Added

- `pig` is now installed as a short alias for `grok-pi` on Unix and Windows, alongside the existing `pi-grok` alias.
- Windows now exposes the built-in PowerShell tool through grok-pi's native tool/settings surfaces.
- Plan mode command and related native Pager affordances are available on Windows.
- F2 settings can choose whether `Esc` or `Ctrl+C` is required to cancel a running turn, with the setting applied live and persisted as `[ui].cancel_turn_key`.
- `Opt+Shift+V` on macOS forces clipboard text into a temporary-file attachment, and image files opened from Read tool calls render directly in the block viewer on supported Kitty/iTerm2 terminals.
- **Subagents V2 `team_wait` idle semantics**: root never blocks on `team_wait`; children return immediately when no other V2 agent is active, allowing the child turn to finish and enter IDLE for later `team_followup_task` reactivation.
- ACP-backed tool entries always open the raw tool trace viewer on block interaction, independent of the rendered block's viewer capability (failed Read/Search calls often have no successful output, but their raw input/output/error is still valuable).
- `pi-grok-subagents` exposes a bundled `multi-agent-proactive` skill via `resources_discover` when `PI_GROK_SUBAGENTS=1`, providing parent-level proactive orchestration for both V1 `spawn_subagent` and V2 `spawn_team_agent` tools.
- Bash `kill_task` no longer injects a completion context message after explicit cancellation; the kill result is returned directly.

### Fixed

- Pi RPC extension dialogs now preserve Pi's native cancellation contract: `Esc` directly cancels blocking dialogs, and `Ctrl+C` also cancels active input/editor dialogs without parking them in Pager scrollback.
- Cancelling a running turn now interrupts foreground Bash and Eval work instead of leaving the active tool process running behind the Pager state.
- Light themes now use the theme text color for both native and software prompt cursors, avoiding stale high-contrast accent colors after a dark-to-light theme switch.
- Timeline rail navigation now treats persisted compaction summaries as first-class markers, including previews and direct jumps to the compaction boundary.
- Model usage associated with tool-emitting assistant segments is preserved on live and replayed ACP tool calls instead of being dropped before tool execution.

### Changed

- grok-pi enters the native Pager surface before Pi RPC and extension bootstrap finishes, keeping compatibility checks and extension self-heal semantics behind the first paint rather than blocking terminal entry.
- Completed Plan-mode documents now live under the session `plans/` directory and are normalized before approval with deterministic YAML metadata for session, model, cwd, and overview.
- Large-paste confirmation now defaults to saving the paste as a temporary attachment while retaining an explicit “Paste normally” choice.
- Collapsed grouped tool rows can expose member details in the existing hover popup without expanding the transcript group.

## [0.1.2] - 2026-08-25

### Highlights

- **Pi 0.84.3 compatibility** — grok-pi now supports a system `pi` reporting `pi --version` as `0.84.3`, including bundled CLI host-module resolution for built-in and third-party extensions.

### Added

- Opt-in **Subagents V2 team collaboration** with configurable agent definitions, built-in implementation/research/review teams, team-aware runtime and transport, configuration UI, compatibility tests, and bilingual usage/architecture documentation.
- Eval Bridge v2 language selector: `[ui].pi_eval_v2_language = "js" | "py" | "all"` (default `js`, restart required), with Python and JavaScript sharing the same host-RPC, skills, completion, store/load, and task contracts.
- Eval v2 background-task parity with Bash: explicit background mode, automatic foreground-to-background promotion at the shared max-wait cap, `get_task_output` / `wait_tasks` / `kill_task`, bounded model output, and full-output spill files.
- Live Eval v2 display-mode controls, wired through settings and a native slash-command path so presentation changes can take effect without rebuilding the extension runtime.
- Stable message timestamps in the timeline, with full dates exposed on hover while preserving consistent timestamps as rows are re-rendered.
- Configurable Todo V1/V2 runtimes with cross-version migration and compatibility coverage, allowing the host to evolve Todo behavior without discarding existing task state.
- Manifest-backed extension UI registration: bundled Pi extensions can declare their F2 category/section/order metadata in `grok-pi.json`, and the host imports those registrations into the native settings surface.
- CLI leader-management commands for controlling the grok-pi leader lifecycle from the command line.

### Fixed

- Pi 0.84.3 bundled CLI startup now resolves grok-pi's private host modules from the package `dist/` root, while native and third-party selector extensions use the bundled runtime exports instead of `dist/bundle/<module>` paths.
- Subagent UI lifecycle and child-update traffic now use one ordered process-private socket; recovery snapshots use a separate parent-session sidecar, replay waits for the session/load barrier, and UI-only bridge data no longer pollutes the parent Pi JSONL.
- Subagent fullscreen `Esc`/`q` now closes the parent takeover without cancelling or editing the child; `Ctrl+C`/Stop remain explicit cancellation actions.
- Markdown code blocks now receive a wrapped one-column visual inset without adding synthetic padding to copied text.
- Eval v2 host-tool projection now discovers managed tools registered after the initial catalog observation instead of falling back to a native core implementation.
- Update discovery now tries the official GitHub API and scoped npm metadata before the JSP proxy; interactive extension self-healing offers a grok-pi upgrade before disabling extensions.
- Recap and `/btw` bridge traffic no longer leaks into the agent loop context: both extensions deliver summaries, deltas, and answers as `appendEntry` custom entries (never custom messages), the adapter parses the resulting `entry_appended` events, and a `context` hook strips legacy sendMessage-era entries from LLM context in old sessions.
- `tools.describe(name)` now renders nested tool schemas deeply instead of collapsing `properties` to `[Object]` in the JavaScript REPL.
- Bash `timeout: 0` now consistently means “no timeout”, matching the Eval v2 escape-hatch semantics and avoiding task validation failures from nested `tool.bash(...)` calls.
- Eval v2 background promotion immediately replaces the foreground kernel so subsequent cells are not blocked by the promoted task; task waits and timeout defaults are also hardened against foreground/background races.
- Eval v2 host-tool projection and palette startup now preserve the injected tool catalog correctly, including input-only tool arguments needed by native Pager rendering.
- The Pi Bash extension no longer registers `F2` for the Eval v2 injected-tool editor, so the extension cannot steal the host-reserved native Settings shortcut.
- PSM session database discovery, resume, and search paths now resolve correctly across supported platforms instead of assuming one platform-specific layout.
- Steering rows are held until a safe-point dispatch, preventing queued steering input from crossing adapter turn boundaries at an unsafe time.
- Model provider IDs containing `/` are resolved correctly rather than being misparsed as provider/model separators.
- Large-paste confirmation is rendered as the native prompt dropdown, and blocking question cards are cancelled with their owning turns instead of surviving teardown.
- Write/Edit hover popups remain open while the pointer is inside them and support scrolling, avoiding accidental dismissal while inspecting long tool details.
- Response streams are closed before turn teardown, preventing late stream state from racing completion; session review navigation was expanded around the same Pager lifecycle work.
- Local builds no longer require an already installed Pi runtime, removing an unnecessary bootstrap dependency from clean development environments.

### Changed

- Eval v2 `agent()` is explicitly a blocking leaf; `background=true` fails fast and concurrent leaf agents use `parallel([...])`.
- Eval v2 task status uses the same Pager-native task channel and shared wait/output limits as enhanced Bash.
- Bundled high-value Pi bridges (auth, BTW, loop, recap, Remote TUI, rollback, shortcuts, subagents, and related runtime code) were split into focused TypeScript modules with dedicated host wrappers, reducing monolithic extension entrypoints while preserving behavior.
- grok-pi startup and native settings are now driven by host/extension manifests, with runtime configuration, extension self-healing, host-feature registration, and Pi subagent transport separated from the main binary wiring.
- Subagent reactivation preserves the underlying Pi child session while rotating the Pager run identity and bounding replay by start/end leaf markers; Bash and Eval background task IDs are now compact session-scoped ordinals.
- Session review navigation, block viewing, timeline interaction, and tool-detail inspection were refined for longer interactive sessions.
- Local Cargo development builds use faster incremental settings and shared-target maintenance; the default shared target cap is 128 GiB so the real incremental working set is not repeatedly evicted, while repository reference material is consolidated under `docs/` with links updated to the new layout.

## [0.1.0] - 2026-08-21

Range: `v0.0.18` → `v0.1.0` (2026-08-18 → 2026-08-21). Tag `v0.1` points to the same release commit.

> **中文版本：** [CHANGELOG.zh-CN.md](docs/CHANGELOG.zh-CN.md)

### Highlights

- **Pi built-in tool orchestration** — F2 and resource policy now coordinate Bash, Eval, Eval v2, Todo, and related injected tool surfaces instead of relying on ad-hoc extension admission.
- **Eval Bridge v2 foundation** — landed the host-RPC design, bundle verification harness, managed Bash/Eval task runtime, and native Eval display improvements.
- **Interactive subagents** — Pager subagent rows gained richer lifecycle projection and interactive session behavior while preserving Pi-owned execution.
- **Sharper file and skill workflows** — file search/preview, inline `SKILL.md` viewing, prompt/paste handling, and related Pi file interactions were expanded.

### Added

- Eval Bridge v2 design record, bundled runtime modules, demo/verification harness, host-tool bridge, task management, prompt helpers, and documentation.
- F2 controls and startup wiring for Pi built-in Bash/Eval/Todo/tool policies.
- Native Todo extension and grok-pi config skill support.
- Interactive subagent session surfaces, lifecycle metadata, and background/idle-barrier handling.
- Inline `SKILL.md` preview via Ctrl-L and additional file-search/paste interaction paths.

### Fixed

- Pi Bash extension injection now materializes the complete module dependency closure, preventing startup failures such as missing `./eval-tasks.ts`.
- Remote-TUI navigation no longer repeats held navigation keys over the bridge.
- Session/subagent projection, prompt dispatch, and tool rendering were hardened for the expanded Pi-owned runtime surfaces.

### Changed

- Bash and Eval cards use clearer native Pager formatting and status presentation.
- Session-info usage presentation and several settings/modal surfaces were polished alongside the new tool runtime controls.
- Repository guidance documents the authoritative Pi RPC bootstrap/extension-failure diagnosis flow.

## [0.0.18] - 2026-08-18

Range: `v0.0.17` → `v0.0.18` (2026-08-16 → 2026-08-18).

> **中文版本：** [CHANGELOG.zh-CN.md](docs/CHANGELOG.zh-CN.md)

### Added

- Richer adapter cache metrics and session information used by the Context/Usage surfaces.
- Goal-host state and notification handling needed for more complete native goal/status projection.
- Release automation support for tag monitoring.

### Fixed

- Context/Usage modal rendering, cache-graph interaction, and session-event presentation were hardened across Pager and adapter boundaries.
- User/session event blocks and scrollback state handling were refined for the newer session metadata projections.

### Changed

- Context cache graph, usage modal, ACP session metadata, and goal/status plumbing were expanded together to keep native Pager surfaces aligned with Pi-owned session state.

## [0.0.17] - 2026-08-16

Range: `v0.0.16` → `v0.0.17` (2026-08-15 → 2026-08-16).

> **中文版本：** [CHANGELOG.zh-CN.md](docs/CHANGELOG.zh-CN.md)

### Fixed

- The Linux ARM64 release build is now compiled natively on an arm64-hosted
  runner instead of cross-compiling from a shared 16 GB x64 runner. Cross
  compiling the large `release-dist` profile (`codegen-units=1` + thin LTO)
  there OOM-killed the job (exit 143), leaving release `v0.0.16` without a
  Linux ARM64 asset.

## [0.0.16] - 2026-08-15

Range: `v0.0.15` → `v0.0.16` (2026-08-09 → 2026-08-15).

> **中文版本：** [CHANGELOG.zh-CN.md](docs/CHANGELOG.zh-CN.md)

### Highlights

- **Resilient Pi runtime** — grok-pi can recover an unexpectedly exited or wedged Pi RPC child, reattach the active session, and settle background Bash rows that would otherwise remain orphaned.
- **Native grok-pi settings** — F2 now opens a tabbed, searchable grok-pi settings panel backed by the same settings registry and actions as the upstream modal.
- **Safer upstream integration** — Grok Build is synchronized through `e5fd481` while restoring Pi-Grok test adaptations, Edit coalescing, and the `/fork` picker input seam that were lost during merge resolution.

### Added

- Tabbed F2 settings grouped by category and section, with cross-tab search and pinned setting descriptions.
- A substantially expanded bundled Pi theme catalog with refreshed theme assets.

### Fixed

- Unexpected Pi RPC exits and heartbeat stalls now enter bounded automatic recovery; intentional teardowns still bypass recovery.
- Background Bash terminal state is projected out of band and de-duplicated so completed/orphaned tasks do not animate forever after RPC loss.
- Cancellation idle probes re-check ownership after `await`, preventing a stale cancel snapshot from clearing a newly started Goal successor turn.
- `/fork` picker keyboard and mouse routing is restored, including Enter/Esc, `j`/`k`, Ctrl+C cancellation escape, and Ctrl+Q pass-through.
- Upstream-extracted Pager tests retain grok-pi adaptations, and Edit coalescing call sites are restored.
- Build seams are updated for the upstream theme, event-loop, settings, and workflow API changes introduced by the sync.

### Changed

- Integrated Grok Build updates through `e5fd481` while preserving the documented Pi-Grok seams and product isolation rules.

## [0.0.15] - 2026-08-09

Range: `v0.0.14` → `v0.0.15` (2026-07-31 → 2026-08-09).

> **中文版本：** [CHANGELOG.zh-CN.md](docs/CHANGELOG.zh-CN.md)

### Highlights

- **Durable BTW history** — successful `/btw` answers persist as Pi-owned custom entries and `/btw-history` projects the active branch into native Pager scrollback without another model call.
- **Readable user prompts** — grok-pi user messages render as Markdown by default, with an immediate F2 toggle and persistent prompt-cursor settings.
- **Safer development builds** — shared Cargo output now has bounded parallelism, stale incremental-cache maintenance, and a configurable free-space guard.

### Added

- Active-branch BTW history replay with question/answer de-duplication, timestamps, request identity, and the selected model metadata.
- External-only `[ui].pi_user_markdown` setting, default on, preserving classic collapsible plain text when disabled.
- Persistent prompt cursor presets or a validated single-column custom character.
- Cargo disk-guard and maintenance scripts used by build, verification, generated bindings, and stop-hook checks.

### Fixed

- Cancellation now suppresses residual queued continuation events and waits for stable idle confirmation before settling the Pager state.
- BTW and recap requests retain configured model chains and extension parameters across the ACP boundary.
- Session preview scrolling persists its clamped bottom offset instead of snapping back after wheel input.
- Pi skill discovery remains Pi-owned, so skill settings and `/reload` work without restarting grok-pi.

### Changed

- Integrated Grok Build `a422116` while preserving the documented Pi-Grok seams.
- Project documentation and verification commands now consistently use the guarded shared-Cargo wrapper.

### Fixed (2026-08-09)

- Pi RPC child is now owned by a dedicated exit-coordinator channel, so `kill()` never blocks behind `Child::wait()` (previously a mutex could stall shutdown).
- Every Pi bootstrap is bounded by a 60 s deadline, so a stuck extension startup no longer hangs grok-pi; startup recovery is documented in `--help`.
- CLI tool parsing accepts `--tools=/--exclude-tools=`, and the tools extension is only injected when no explicit tool override is present.
- Review modal key/mouse/paste routing is restored (an upstream merge dropped `handle_review_key`), so Esc/q dismiss and click-to-focus work again.

### Changed (2026-08-09)

- Incremental compilation is disabled by default and the shared Cargo target is hard-capped at 64 GiB (`CARGO_TARGET_MAX_GIB`); maintenance clears legacy incremental caches first, then falls back to `cargo clean`. The disk guard enforces the cap live so a single Cargo call cannot overflow the shared target.

## [0.0.14] - 2026-07-31

Range: `v0.0.13` → `v0.0.14` (2026-07-30 → 2026-07-31).

> **中文版本：** [CHANGELOG.zh-CN.md](docs/CHANGELOG.zh-CN.md)

### Highlights

- **Native Pi interaction polish** — runtime model mapping, hardened ask-user responses, session cost context, workflow catalog stability, configurable thinking borders, and prompt cursor controls.
- **Remote TUI parity** — `ctx.ui.custom()` remains inline by default and now supports native Pager overlays, sizing/position metadata, and Kitty repeat/release key sequences.
- **EditTool review** — an external-only F2 opt-in renders wide EditTool diffs side by side with unified fallback on narrow terminals; code review keeps its unified dual-gutter layout.

### Added

- Side-by-side EditTool rendering with old/new columns, `-`/`+` markers, fullscreen viewer support, patch-copy preservation, and a default-off **Side-by-side edit diffs** setting.
- Remote TUI overlay placement, width/height constraints, anchors, offsets, and repeat/release input forwarding.
- Configurable thinking border colors and prompt cursor appearance.
- Session cost in context information and runtime Pi model mappings.

### Fixed

- Pi `ask_user` response handling and stale/duplicate session handlers.
- Workflow visibility during catalog reload and accidental `pi-open-tui` renderer admission.
- Native verifier accounting for the declared EditTool renderer seams.

### Changed

- Synced Grok Build through `dd04f39` while retaining the Pi-Grok native Pager seams.

### Notes

- Side-by-side EditTool diffs are Pager-owned, external-only, process-local, and default off; narrow terminals and code-review surfaces use the native unified renderer.

## [0.0.13] - 2026-07-30

Range: `v0.0.12` → `v0.0.13` (2026-07-28 → 2026-07-30).

> **中文版本：** [CHANGELOG.zh-CN.md](docs/CHANGELOG.zh-CN.md)

### Added

- **Q&A desktop notifications** — when an enabled native `ask_user_question` request arrives while grok-pi is unfocused, Pager sends a best-effort native desktop notification. F2 → Agent → **Q&A desktop notifications** controls it immediately; it defaults on and does not affect the Q&A tool admission setting.

### Fixed

- **External ACP startup noise** — the Pager-owned auth manager no longer logs expected missing Grok auth-file diagnostics for grok-pi's product-isolated external profile.

---

## [0.0.12] - 2026-07-28

Range: `v0.0.11` → `v0.0.12` (2026-07-25 → 2026-07-28).

> **中文版本：** [CHANGELOG.zh-CN.md](docs/CHANGELOG.zh-CN.md)

### Highlights

- **Native Pi model manager** — manage `models.json` in a Pager modal, then hot-reload Pi without restarting the session.
- **Product onboarding and Herdr** — a grok-pi-specific 18-part tutorial plus an opt-in native Herdr lifecycle bridge.
- **Safer product boundaries** — recap capability is advertised only when its bridge is loaded; missing bridge commands now fail explicitly.

### Added

- **`/pi-models`** (also `/model-config`, `/models-config`): native Provider → Model → Detail management for Pi `models.json`, with search, create/clone/edit/delete, validation, external-change detection, backups and restore. Saving uses Pi's official reload path; activating a model continues to use typed ACP `session/set_model`.
- **grok-pi tutorial profile**: `/tutorial`, `/tour`, and `/onboarding` now present 18 product-specific chapters covering native Pager surfaces, Pi capabilities, optional bridges, and their boundaries rather than reusing stock Grok copy.
- **Herdr lifecycle integration**: an F2-controlled, restart-required **Pi Herdr integration** injects a host-owned extension to report root Pi session identity and working/blocked/idle state. It is inert outside Herdr and can be disabled with `[ui].pi_herdr = false`.
- **Subagent session isolation**: subagent session files are created below the parent session directory's `subagent/` tree.

### Fixed

- **Recap and bridge commands** — only advertise session recap when its injected extension is present; reject requests for unloaded bridge commands and prevent concurrent recap requests.
- **Thinking stream rendering** — strip complete ANSI control sequences while retaining incomplete sequences across chunks, so terminal escapes do not leak into thinking text or Rust code fences.
- **Startup noise** — no longer print a successful Pi host version check to stderr.

### Changed

- Integrated Grok Build `47348d1` through the documented changelog-first, isolated sync workflow; retained the narrow Pi-Grok seams and shared Cargo-target setup for linked worktrees.
- README, feature matrix, architecture notes, and bilingual Herdr usage guides now document the new product surfaces and opt-in policy.

### Notes

- The model manager deliberately does not introduce a synthetic enabled/disabled model state: model availability and authentication remain Pi-owned.
- Herdr and recap bridges require a full restart after their extension admission settings change.

---

## [0.0.11] - 2026-07-25

Range: `v0.0.10` → `v0.0.11` (2026-07-25).

> **中文版本：** [CHANGELOG.zh-CN.md](docs/CHANGELOG.zh-CN.md)

### Fixed

- **Release completeness** — include the local Pager appearance, settings, router, and renderer sources required by the bash run-display integration so all release targets compile from the tagged checkout.

## [0.0.10] - 2026-07-25

Range: `v0.0.9` → `v0.0.10` (2026-07-24 → 2026-07-25).

> **中文版本：** [CHANGELOG.zh-CN.md](docs/CHANGELOG.zh-CN.md)

### Fixed

- **Session replacement crash** — shortcut-manager no longer retains a stale Pi extension context in delayed callbacks after a session reload, fork, or switch.
- **Pi RPC diagnostics** — complete child stderr is appended to `$GROK_HOME/logs/pi-rpc-stderr.log`, preserving uncropped Node stack traces when terminal error surfaces are narrow.

## [0.0.9] - 2026-07-24

Range: `v0.0.8` → `v0.0.9` (2026-07-22 → 2026-07-24).

> **中文版本：** [CHANGELOG.zh-CN.md](docs/CHANGELOG.zh-CN.md)

### Highlights

- **Transparent-theme wave accent works again** — running tool / thinking `┃` breathing animation no longer freezes on `pi:transparent` / terminal-native canvas
- **Session surfaces** — cache graph in Context, `/review-session` / `/review-message`, session tree map
- **Native bridges (F2, mostly off by default)** — ask-user QuestionView, `/btw`, `/loop` scheduler
- **Adapter fidelity** — live `promptId` on every ACP notification; bash/Execute mid-command `output_delta` streaming
- **Upstream** — Grok Build `a5727c5` integrated with Pi-Grok seams preserved + post-merge loss restore
- **Windows / multi-arch install** — reliable Pi host shim resolution; installers and release matrix cover x86_64 + aarch64 on macOS / Linux / Windows

### Added

#### Context, review, and tree

- Context modal **cache graph** (`F2` `[ui].pi_cache_graph`, default **on**): adapter projects `cacheMetrics` from Pi `get_entries`; views `0/1/2/3`, `s` sort, `e` export, `r` refresh — no `ctx.ui.custom`
- **`/review-session`** and **`/review-message`**: native Pager review modal (file list + BlockViewer diff preview); F2 `review_file_tree` default **off**; `t` toggles tree in-modal
- Session **tree map** surface for branch orientation (alongside existing Session Tree navigation)

#### Extension bridges (opt-in F2 / inject)

- **Native Q&A** — F2 `[ui].pi_ask_user_question` (default **off**, restart): `ask_user_question` tool → multi-question `x.ai/ask_user_question` → native QuestionView; control-dir completes the tool. Host conflict list in `assets/native_feature_conflicts.toml` (+ `$GROK_HOME` / project overlays)
- **`/btw`** — F2 `pi_btw` (default **off**): side-question path via adapter `x.ai/btw` + `pi-grok-btw` (not juicesharp overlay remapping)
- **`/loop` scheduler** — F2 `[ui].pi_loop` (default **off**, restart): `scheduler_create` / `delete` / `list` → native `ScheduledTask*` / tasks pane; session-only (no durable loop subagent)
- Slash **`getArgumentCompletions`** bridge so extension commands (e.g. `/gapp`) populate the Grok argument dropdown; `/model` completion tokens aligned with Pi `provider/id`
- Experimental **rust-tui bridge** path (comment hygiene only in this tag); shortcut-manager / remote-tui snapshots archived under `extensions/_archived/`

#### Adapter / queue / tool streaming

- Stamp client **`promptId` on every live ACP `SessionNotification._meta`** so Pager prompt-id gate and turn chrome match stock Grok shell
- **Pin `runningPromptId`** via `QueueMirror::set_running` on primary `session/prompt` (idle primary never only in Pi steering/follow-up arrays); rebroadcast before first Pi event so queue adoption sees a server-side running id
- Convert Pi growing full-text **`partialResult` → `BashOutput.output_delta`** so Run/bash cards stream mid-command instead of jumping only at tool end

#### Resources, telemetry, website

- Project **resource policy** + self-heal crash report path
- **`tools/ext-crash-telemetry`**: CLI + Cloudflare Worker + dashboard for extension crash reports (optional ops tooling)
- Website: **static export** deploy path for GitHub Pages; basePath-aware `/docs` links; EN/ZH docs dictionaries expanded (features, migration, extensions, configuration)

#### Platform

- Windows: resolve bare `pi` / `pi.cmd` to absolute host shims (PATH + pi-node/npm); spawn `.cmd` via `cmd.exe`; rewrite `args.pi_bin` after version probe
- Release / install matrix: macOS, Linux, Windows × x86_64 + aarch64 assets documented and built

#### Upstream

- Integrate Grok Build **`a5727c5`** (`Synced from monorepo`); record in `docs/upstream/UPSTREAM_CHANGELOG.md`; AGENTS `base` updated after verified merge
- Post-merge **auto-merge loss restore** on narrow Pi-Grok seams (render/effects/shortcuts/shell ops)

### Fixed

#### Wave accent on transparent themes (user-visible regression)

- **Root cause:** transparent / terminal-native themes set `Theme.bg_base = Color::Reset`. Running accent waves call `blend_color(bg, accent, wave_brightness)`. `blend_color` previously returned `None` for `Reset`, and callers used `unwrap_or(accent)` → **static bar every frame** (looked like “no breathing”)
- **Fix:** `xai-grok-pager-render` `blend_color` maps `Color::Reset` to a synthetic dark canvas `(0x12, 0x12, 0x18)` for lerp only (page stays transparent; no forced opaque fill). Named ANSI colors remain non-blendable
- **Regression test:** `test_blend_color_reset_base_keeps_wave`
- **Also:** `EntryRenderer` always applies animated `accent_running` when `entry.is_running` even if block `accent()` returns `None` (Collapsed defaults for Read/Search/Edit/Thinking)

#### Other

- Resume picker: full-text search, fork tree, preview mode, key hints polish
- Sync seam restore after `a5727c5` integration (dashboard render, shortcuts help, shell mvp ops)
- Website docs links under GH Pages `basePath`
- rust-tui-bridge comment: drop accidental keyfile-substring noise

### Changed

- FEATURE_MATRIX / README (EN + ZH) aligned with session tree, review, queue, Q&A, btw, loop, cache graph, notify→scrollback-only for multi-line info
- Info notifications: prefer **scrollback `SystemMessage`** for multi-line / Pi `showStatus` style (avoid toast-only loss)
- Docs start path simplified to **`grok-pi` / `pi-grok`** only
- `.gitignore`: local fabric mesh runtime state
- Upstream workflow docs: changelog-first, then isolated merge + seam reapply

### Notes

- F2 features that inject extensions (**ask-user**, **btw**, **loop**, **workflows**, **goal**) need **full quit + restart** after toggle
- Transparent themes: wave uses synthetic blend canvas for motion only; UI chrome stays host-transparent
- Investigation notes (optional): `docs/investigation/breathing-animation-debug.md`
- Upgrading from **0.0.8**: no migration step; transparent-theme users should see breathing again without switching theme
- GitHub Release notes for 0.0.9 still default to cumulative sections since **0.0.6** via `scripts/extract-changelog-section.py`

---

## [0.0.8] - 2026-07-22

Range: `v0.0.7` → `v0.0.8` (2026-07-21 → 2026-07-22).

### Added

#### Product state isolation

- Default user home is now **`~/.grok-pi`** (`$GROK_HOME`) instead of sharing stock Grok’s `~/.grok`
- Default project config tree is **`<repo>/.grok-pi`** (`$GROK_PROJECT_DIR`); paths resolve via `xai_grok_config::project_config_dirname()` / `project_config_dir`
- Startup injects home + project dirname before any library pins `grok_home()` via `OnceLock`
- **`grok-pi migrate-home`**: copy allowlisted files from legacy `~/.grok` (or `$GROK_LEGACY_HOME`) with `--status` / `--dry-run` / `--force` / `--from` / `--into` / optional `--include-auth`
- Safe **auto-migrate once** when target home is empty and legacy has data; writes `.migrated-from-legacy` marker
- **Not** dual-scanned: stock `~/.grok` / `<repo>/.grok` are not auto-read for discovery (true isolation)
- Unit tests without env keep stock `.grok` default so upstream-style tests stay green

#### Pi workflows (Rhai, F2 off by default)

- Reuse upstream **`xai-workflow`** engine + shell orchestration; **SpawnBackend** pluggable (`Grok` default / `Pi` bridge for grok-pi)
- Adapter: `WorkflowHost`, `pi_workflow_backend`, ACP `x.ai/workflow/{launch,pause,stop}`, `x.ai/workflows/list`, `workflow_updated` notifications
- Injected extension + slash: `/workflow`, `/workflows`, `/create-workflow` (+ named scripts); bridge cmds `__pi_workflow_*` filtered from catalog
- F2 **`[ui].pi_workflows`** default **off**, restart required to inject extension
- Project scripts live under `<repo>/.grok-pi/workflows` (and user `~/.grok-pi/workflows`)
- `/create-workflow` is Pager PassThrough user prompt (not a Pi skill)

#### Goal mode (F2 off by default)

- F2 **`[ui].pi_goal`** default **off**, restart required
- Injected extension: `/goal` + `update_goal` tool + control file
- Adapter **`GoalHost`**: state machine → native `GoalUpdated` (`goal_detail` / status bar)
- Active goal continues via `agent_settled` follow-up (not full shell multi-agent classifier/planner/strategist stack)

#### Export / share

- Default-on **`pi-grok-export`**: `/export-html` (Pi HTML or `.jsonl` path) and `/pi-share` (private gh gist + pi.dev viewer)
- Grok `/export` remains Markdown transcript; no second TUI

#### Website & CI

- Marketing + docs site under **`website/`** (Next.js 15, EN/ZH, landing + docs)
- GitHub Actions **`Website`** workflow: `workflow_dispatch` only; `npm ci` + `npm run build`; uploads standalone / static / public artifacts
- Release workflow: **Swatinem/rust-cache** for faster multi-platform builds

#### Session picker & theming

- Session picker **full-text search** (`Ctrl+F`) for external Pi sessions; dedicated search page on the external catalog, state reset on each toggle
- Transparent themes (`pi:transparent` / `pi:transparent-light`): code blocks use terminal default background (`Color::Reset`); user messages get a **left accent bar** when canvas bg is Reset
- Transparent theme JSON assets + Pi theme map (`theme/pi/map.rs`) updates for code/user surfaces
- Pager app/view/dispatch wiring for session load, jump, modals, welcome, and overlay list polish that landed with the picker/search work

#### Adapter / queue (pre-isolation wave)

- `pi-grok-adapter` model / RPC / session / queue bridge updates: richer session catalog fields, queue mirror alignment with Pager optimistic dequeue, RPC client/session path hardening for workflow/goal hosts that follow

#### Upstream & tooling

- Sync Grok Build **`3af4d5d`** (`SOURCE_REV` `0f4d7c91`): monorepo pull including new **`xai-workflow`** crate, workspace permission/security overhaul (exec-risk, auto-mode, hardened shell), shell working-directory relocation, doctor/terminal-setup surfaces, prompt-queue batching knobs — full list in `docs/upstream/UPSTREAM_CHANGELOG.md`
- **`upstream-changelog`** skill (`.pi/skills/upstream-changelog/`) + first structured entry for 3af4d5d; AGENTS.md documents two-phase sync (changelog first, merge second)
- `pi-main` submodule advanced to latest **earendil-works/pi** `main` (`a5afc3f1`); **local dirty RPC edits in the submodule are rejected** — pin only
- Release CI: **Swatinem/rust-cache**; release notes body built from `CHANGELOG.MD` via `scripts/extract-changelog-section.py` (strict, optional cumulative `--since 0.0.6`, install footer) then GitHub auto commit list

#### Docs / legal

- Queue architecture redesign research: `docs/issues/queue-architecture-redesign.md`, `queue-redesign-feasibility.md` (Pager-owned queue / eliminate multi-layer reconcile — research only, not shipped)
- Isolation / workflow / goal Issues under `docs/issues/架构/` and `docs/issues/adapter/`
- LICENSE: retain SpaceXAI upstream Apache-2.0; note Dwsy fork copyright for modifications
- README / FEATURE_MATRIX / AGENTS bilingual updates for product isolation, workflows, goal, export

### Changed

- Adapter model / RPC / session / queue bridge updates for upstream + workflow/goal hosts
- Pager app logic, jump/session picker views, dispatch, effects, and `grok-pi` bin wiring for new F2 gates (`pi_workflows`, `pi_goal`) and extension injection order
- `install.sh` / path helpers respect product-isolated homes where applicable
- Slash command registration: external-profile gating consistency across Pager-local commands; `/doctor` treated as pager-native terminal diagnostics

### Fixed

- `pi-grok-bash` extension updates aligned with background-task kill control path (`x.ai/task/kill`)

### Notes

- Local dirty edits to **`pi-main`** source are **not** allowed; submodule is a clean pin only
- F2 **Pi workflows** / **Pi goal** require full quit + restart (extension inject at process start)
- Uncommitted WIP (e.g. `/review-session` polish) is **not** part of this tag unless landed before cut
- Upgrading from **0.0.6**: read **[0.0.7]** as well (plan mode, `/jump`, `/fork`/`/clone`/`/reload`, resource policy, Remote TUI, tree rollback, update proxy) — GitHub Release notes for 0.0.8 embed both sections by default

---

## [0.0.7] - 2026-07-21

Range: `v0.0.6` → `v0.0.7`. (Previously omitted from this file; reconstructed from git history.)

### Added

#### Plan mode (native Pager ↔ Pi)

- Pager-native Plan toggle bridged to adapter-owned state machine: `Inactive` / `Pending` / `Active` / `ExitPending`
- Session-private `.plan.md` sidecar + `.plan-mode.json` persistence
- Injected tool gate blocks `edit` / `write` / `bash` except the plan file while active
- Pi `exit_plan_mode` → native `x.ai/exit_plan_mode` approval surface
- Full/sparse system-reminder prefixes depending on mode phase
- Keyboard chord **Ctrl+Shift+T** toggles plan mode; plan file path published for `/view-plan`

#### Session navigation & tree

- **`/jump`**: native turn picker with timeline previews, compact wall-clock time (`HH:MM`), viewport restore
- External profile: empty **double-Esc** and **`/rewind`** open **SessionTree** (Pi tree navigation, not Grok destructive rewind)
- SessionTree selected-row highlight aligned with Pi selection semantics
- **Tree file rollback** (F2 `pi_tree_file_rollback`, external-only, restart required): SessionTree `r` = preview, `R` = execute; checkpoint preimages for write/edit via `pi-grok-rollback` + adapter `pi/session/rollback_preview|execute`

#### Pi session branch ops

- **`/fork`** (external): jump-style `ListOverlay` from RPC `get_fork_messages`; `fork` creates branched session file; same agent rebinds `sessionId` + `session/load` replay; selected text prefills prompt
- **`/clone`** (external): RPC `clone` duplicates current leaf; rebind + replay; prompt cleared (Pi parity)
- Grok peer-agent `/fork` unchanged for non-external profiles

#### Reload, hotkeys, session alias

- **`/reload`**: `__pi_reload` → `ctx.reload()`; blocks while **streaming or compacting**; adapter refreshes command/model catalogs; Pager rediscovers Pi themes and re-applies active `pi:*` theme; toast copy matches Pi interactive
- **`/hotkeys`** (aliases `shortcuts` / `keys`): opens native ShortcutsHelp modal (same as Ctrl+.)
- **`/session`** alias for `/session-info`; payload can include `session_file` + message/turn/tool-call counts

#### Resource policy & CLI

- **Pi resource admission policy** (`ResourcePolicy`): allow/block lists + heuristics (e.g. block `pi-tool-display`, custom header/footer); applied at `grok-pi` startup
- Startup disables Pi auto-discovery (`--no-extensions/skills/prompt-templates/themes` as needed) and injects only policy-approved resources via explicit flags
- Catalog discovery aligned with Pi package auto-entry rules; package dirs expand to declared entry only (not nested private modules)
- `/pi-config` modal: All/Enabled/Disabled filter, policy view (`a`), refresh (`r`), Tab scope, expanded shortcuts; F2 Enter on `pi_config` opens modal
- CLI tool flags: `--no-tools` / `-nt` / `--no-builtin-tools` / `-nbt`, `--exclude-tools` / `-xt`, env `PI_GROK_EXCLUDE_TOOLS`
- First-class Pi flags forwarded: model, session, prompts, resources, tools, trust/network; args after `--` still passthrough

#### Remote TUI, auth, recap

- Remote TUI host uses official Pi **`rpc-entry.js`** + extension mode facade (`ctx.mode` appears as `tui` to extensions while transport stays RPC) — **no Pi source fork**
- `pi-grok-remote-tui`: multi-select capability lab (header/footer widgets, status, title, editor text); overlay stacking with restore
- `pi-grok-auth`: fix nested `openCustom` tearing down LoginDialog; `showOverlay` / `showAuthPrompt` / `prompt.signal`
- `pi-grok-recap`: optional **Mermaid** via F2 `recap_mermaid`; markdown cleaner preserves inner mermaid fences; recap body rendered as Markdown

#### Settings (external-only gates)

- `SettingMeta.external_only`: rows hidden unless grok-pi / external profile active
- F2: `pi_tree_file_rollback` (restart-required), `recap_mermaid`, `remote_tui_footer`
- `EXTERNAL_AGENT_ACTIVE` atomic set once at startup from UI profile

#### Timeline / theme render

- Timeline rail glyphs (chevron, heavy/light horizontal, active/hover ticks) with ConHost fallbacks; horizontal strokes for Pi visual parity
- Pi theme registry **`rediscover()`** after `/reload`

#### Update channel

- GitHub release discovery via **JSP proxy** fallback (`jsp.dwsy.link`) to avoid unauthenticated API rate limits; fall back to `api.github.com`

### Fixed

- Expanded edit card: throttle redraw when in viewport; sticky-header cache + edit gutter height estimate
- Live-turn sticky suppress + Pi-aligned spinner
- Version compare: ignore dirty prerelease; use `+dirty` build metadata so local builds do not falsely report “update available”
- Package extension discovery: expand package dirs as Pi auto-entries (manifest entry only)
- Bash task kill: `x.ai/task/kill` reaches Pi Bash extension with `runningTaskIds` validation (`KillOutcome`)
- Widget rendering alignment + picker `label_color` polish

### Changed

- Adapter: Pi RPC stderr ring buffer diagnostics; rustfmt cleanup
- Bilingual README streamlining; Remote TUI docs / flow demo
- Upstream monorepo syncs absorbed during the window (see git `Synced from monorepo` commits)

### Docs

- FEATURE_MATRIX rows for `/fork` `/clone` `/reload` `/hotkeys` `/session`
- Resume preview & search alignment issue specs

---

## [0.0.6] - 2026-07-20

### Added

- PSM session catalog in the adapter with enriched metadata and tree editor text support
- Session picker sorting, expand-all, rich metadata display, and tree navigation

### Fixed

- Model picker height is now constrained to the available viewport
- Remote TUI paste events are forwarded correctly
- Subagents live traffic uses `appendEntry` with simplified recap emit

## [0.0.5] - 2026-07-18

### Added

- Native Pi resource manager for extensions, skills, prompts, and themes
- Context visualisation bridge with native Pager rendering
- Session recap, timeline, and Pi model-selection integration improvements

### Changed

- Welcome hero card now uses the `grok-pi` name, product version, and Pi description
- Release builds, update checks, and update installs use only `GROK_PI_VERSION`

### Fixed

- Upstream Grok `GROK_VERSION` and workspace version no longer affect `grok-pi` version display or update comparison

## [0.0.4] - 2026-07-17

### Added

- Context click / `/context`: adapter implements `x.ai/session/info` from Pi `get_session_stats` + message estimate → native `ContextInfoBlock`
- Queue pane bridge: Pi `queue_update` full arrays → `x.ai/queue/changed` so optimistic dequeue works
- Product version stamp via `GROK_PI_VERSION` / git describe (no more upstream `0.1.220-alpha.*` on `--version`)

### Fixed

- Context breakdown no longer dumps the whole window into Reasoning/overhead when message estimate is empty (fallback → Messages)
- Session-info payload omits null Option fields for safer pager deserial
- Welcome / dashboard / session load paths for Pi catalog continuity

## [0.0.3] - 2026-07-17

### Changed

- Update check/install is **GitHub-only** (`Dwsy/grok-pi` releases JSON + install.sh/ps1)
- Removed npm registry fallback (unscoped `grok-pi` is a foreign package; scoped package not published yet)

## [0.0.2] - 2026-07-17

### Added

- Native Welcome screen with Pi π block logo (default start; `-c/--continue` resumes)
- Agent Dashboard adaptation: `/dashboard` · Ctrl+\ · Pi session catalog → dormant roster
- Update check & install:
  - Sources: GitHub `Dwsy/grok-pi` releases JSON (npm fallback removed in 0.0.3)
  - CLI: `grok-pi update`, `grok-pi update --check`, `grok-pi update --to 0.0.2`
  - Welcome **Ctrl+U** runs the same installer after quit-for-update
- Welcome **Changelog** opens this file on GitHub
- Welcome **Resume session** via native SessionPicker (Pi catalog)

### Changed

- Welcome **New worktree** hidden for Pi (no Grok worktree product path)
- Canonical GitHub repo: `Dwsy/grok-pi`
- Release workflow stamps `GROK_VERSION` from the git tag

## [0.0.1] - 2026-07-17

### Added

- Initial `grok-pi` composition: Pi JSONL RPC ↔ ACP adapter + Grok Pager TUI
- Install scripts and multi-platform GitHub release packaging
