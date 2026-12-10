---
name: grok-pi-rsi
description: Irreducible engineering judgment for pi-slim cuts, F2 settings architecture, scrollback reserve math, Pi RPC debugging, and Herdr lifecycle.
---
# grok-pi RSI — Engineering Judgment

## 1. `pi-slim` Feature-Gating
- **Sink pure data/wire types before gating a runtime crate**: move pure structs/traits/wire constants to `xai-grok-shared`, `xai-grok-sampling-types`, `xai-grok-workspace-types`, or `session/acp_types` first, verify green, then gate runtime edges.
- **Known dead end**: do not attempt a quick `cfg` cut of `xai-grok-login` — `PersistenceMsg` couples auth and protected capabilities at the type level.
- `stock-mcp` implies `stock-agent`, not vice versa; pure ACP merge helpers belong under `stock-agent`.

## 2. Settings Architecture Choice
- **Pi extension toggles** (`pi_herdr`, `pi_subagents`, etc.): use declarative `extensions/pi-grok-*/grok-pi.json` (`HostFeatureManifest`) + `xai-grok-shell/src/host_features.rs`; do not hand-wire `settings/layout.rs`.
- **Native Pager `[ui]` settings**: wire across `xai-grok-shared/src/ui_config.rs`, `xai-grok-shell/src/util/config/settings_writes.rs`, `xai-grok-pager-render/src/appearance/cache.rs` (including seeding in `prime(ui)`), `xai-grok-pager/src/settings/{defs,layout,registry}.rs` (plus default-drift test), `app/{actions,dispatch/router,dispatch/settings/{setters,ui},effects/helpers,dispatch/tests/settings}.rs`, `views/{settings_modal/state,pi_settings/actions}.rs`, and `extensions/pi-grok-web-config/web/{ui-config,i18n}.json`. Run `python3 scripts/check_agent_invariants.py` to verify all seams.

## 3. Scrollback & Streaming Thinking
- `ScrollbackState` layers `thinking_hold_pad` and `pin_reserve_pad` over raw `content_height`: incremental height updates (`scrollback/state/mod.rs`) must subtract **both** pads before adding `total_delta`, then recompute `thinking_hold_pad` first and `pin_reserve_pad` second.
- Single-line streaming tickers must use right-anchored display-width slicing (`tail_window_by_width`) + `clean_ticker_source`, never right-truncation.

## 4. Pi RPC Bootstrap & Herdr Authority
- When self-heal drops a bundled extension, read `{GROK_HOME}/logs/pi-rpc-stderr.log` and test `pi -ne --mode rpc --extension <bundle>/index.ts` before trusting bisected entry filenames (`-ne` separates bundle bugs from auto-discovered extension tool conflicts).
- Herdr lifecycle: withhold session identity until the absolute session file path is materialized, and preserve `session_start_source` across deferred `agent_start` and in-process session replacements.
