# AGENTS.md — grok-pi (Pi-Grok Native TUI)

## Architecture & Product Isolation

- **Grok Pager (`xai-grok-pager`) is the sole terminal UI**; **Pi (`>= 0.99.0`) is the sole agent core**; **`pi-grok-adapter` is headless and library-only**. Never add a second TUI, ASCII fallback, or modify `pi-main/` to extend RPC (use `extensions/pi-grok-*`).
- **Product state isolation**: default roots are `~/.grok-pi` (`$GROK_HOME`) and `<repo>/.grok-pi` (`$GROK_PROJECT_DIR`), never stock `.grok`.
- **Upstream syncs**: never merge `upstream/main` directly into `main` without recording upstream changes first and planning seam reapplication in an isolated worktree.

## Verification

**Never run local `cargo` commands (`check`, `test`, `build`, `clippy`, `fmt`, `clean`) or wrapper scripts (`./build.sh`, `./verify.sh`, `./scripts/cargo-shared.sh`) unless the user explicitly requests a local Cargo run.**

- Run local non-Cargo checks after edits:
  - `python3 scripts/check_agent_invariants.py` (enforces headless adapter, Rust `include_str!` parity, `[ui]` settings seams, project isolation, TOML/cfg syntax, workflow triggers, and submodule staging)
  - `bun test --timeout 15000 extensions/pi-grok-tui-kit/ <edited-ext-dir>/`
  - `rustfmt --edition 2024 --emit stdout <file.rs> >/dev/null` and `git diff --check`
- Verify Rust compilation/tests via manual GitHub Actions dispatch: `gh workflow run pi-slim-linux-checks.yml --repo Dwsy/grok-pi-tui --ref <branch> -f scope=fast` (or `all`).

## Safety

- Never stage or commit `pi-main` submodule changes unless explicitly asked.
- Never run destructive Git commands (`reset --hard`, broad restore, force checkout) or push/tag without explicit authorization.
- Use `trash` instead of `rm` when removing source files.

## Domain Skills

- Rust seams, `pi-slim` cuts, F2 `[ui]` vs `HostFeatureManifest` choice, scrollback math, and Pi RPC/Herdr debugging: `.pi/skills/grok-pi-rsi/SKILL.md`
- Remote TUI overlays, `pi-grok-tui-kit`, startup `jiti` performance, and search/highlight conventions: `.pi/skills/grok-pi-remote-tui-rsi/SKILL.md`
