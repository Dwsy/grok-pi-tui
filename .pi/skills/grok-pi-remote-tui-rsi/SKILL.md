---
name: grok-pi-remote-tui-rsi
description: Irreducible engineering judgment for Remote TUI surfaces, bundled TS overlays, jiti startup latency, and CJK/search/diff behavior.
---
# grok-pi-remote-tui-rsi — Engineering Judgment

## 1. Remote TUI Host & Surface Isolation
- Render Remote TUI on both `ActiveView::Welcome` and `ActiveView::Agent` (`welcome_remote_tui_rect`; route `dispatch_show_session_picker` to `__pi_resume_session` when `external_agent` is active).
- Absorb unhandled mouse/trackpad scroll events while `remote_tui_id.is_some()`, and fill transparent overlay backgrounds with `theme.bg_base`.
- Mirror every new TS/asset file under `extensions/pi-grok-*/` via `include_str!` in its Rust injector under `grok_pi/` (enforced by `check_agent_invariants.py` and `invariants.test.ts`).

## 2. Startup Latency & Lazy Loading
- Keep `index.ts` lightweight on `session_start`; dynamically `await import("./*-tui.ts")` and lazily import `@earendil-works/pi-coding-agent` inside async command handlers rather than at module top level.
- Avoid synchronous `pi --version` subprocess probes on startup; read `~/.pi/agent/install/current-version` for managed installs.

## 3. TS Overlay Layout & UX Conventions
- Reserve `titleGap >= 2` inside `titleBudget` before `truncateToWidth` so right-aligned columns do not overflow by 1 column.
- In fullscreen search bars with `/ type to filter...`, treat the first `/` on an empty query as `searchFocused = true` rather than appending `"/"`.
- Flatten linear single-child chains in `/tree`; only fork points (`children.length > 1`) add `├─`/`└─` connectors.
- Reassemble diff hunks with context lines before calling `highlightCode` so multi-line strings/comments do not mis-color at hunk boundaries.
- Debounce expensive backends (`rg` / SQLite FTS5) in extension wiring while keeping TUI constructor defaults at `0` for synchronous unit tests.
- Inject resolved `@` mentions via `before_agent_start` `custom_message` (never mutating `systemPrompt`) so LLM prompt KV cache stays intact.
