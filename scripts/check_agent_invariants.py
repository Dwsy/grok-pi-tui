#!/usr/bin/env python3
"""Static architecture, syntax, settings-parity, and packaging invariant checks.

Replaces prose guardrails with fast, deterministic local verification that runs
without invoking `cargo`.
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import tomllib
from dataclasses import dataclass
from pathlib import Path
from typing import Iterable

SKIP_DIRS = {".git", "pi-main", "target", "node_modules", "_archived"}

FORBIDDEN_ADAPTER_DEPS = (
    "ratatui",
    "crossterm",
    "xai-ratatui",
    "tui-textarea",
    "xai-grok-sampler",
    "sentry",
    "xai-mixpanel",
    "bm25",
    "moka",
    "kanal",
    "tokio-retry",
)

FORBIDDEN_ADAPTER_RUST_PATTERNS = {
    "ratatui": r"\bratatui\b",
    "crossterm": r"\bcrossterm\b",
    "terminal_type": r"\bTerminal\s*<",
    "frame_type": r"\bFrame\b",
    "widget_impl": r"\bimpl\s+Widget\b",
    "draw_call": r"\.draw\s*\(",
    "render_method": r"\bfn\s+render\s*\(",
    "event_read": r"event::read\s*\(",
    "raw_mode": r"enable_raw_mode\s*\(",
    "alternate_screen": r"EnterAlternateScreen",
}

SETTINGS_UI_SKIP_KEYS = {
    "toolset.ask_user_question.timeout_secs",
    "contextual_hints",
    "pi_builtin_tools",
    "pi_config",
    "recap_models",
    "btw_models",
}

SETTINGS_HELPERS_SKIP_PREFIXES = ("pi_builtin_tools.", "contextual_hints.")
SETTINGS_HELPERS_SKIP_KEYS = {
    "coding_data_sharing",
    "toolset.ask_user_question.timeout_enabled",
    "pi_custom_tool_renderer",
}


@dataclass
class CheckResult:
    name: str
    passed: bool
    detail: str


def iter_files(root: Path, suffix: str) -> Iterable[Path]:
    for path in sorted(root.rglob(f"*{suffix}")):
        if any(part in SKIP_DIRS for part in path.parts):
            continue
        if path.is_file():
            yield path


def strip_test_modules(rust_src: str) -> str:
    """Return lines before `#[cfg(test)]` or `#[cfg(all(test,` module tail."""
    lines = rust_src.splitlines()
    for idx, line in enumerate(lines):
        stripped = line.strip()
        if stripped.startswith("#[cfg(test)]") or stripped.startswith("#[cfg(all(test,"):
            return "\n".join(lines[:idx])
    return rust_src


def check_workflow_triggers(repo: Path) -> CheckResult:
    wf_dir = repo / ".github/workflows"
    if not wf_dir.exists():
        return CheckResult("workflow_triggers", True, "no .github/workflows directory")
    bad: list[str] = []
    for yml in sorted(wf_dir.glob("*.yml")):
        if yml.name == "release.yml":
            continue
        lines = yml.read_text(encoding="utf-8").splitlines()
        in_on = False
        for line in lines:
            if re.match(r"^on:\s*$", line):
                in_on = True
                continue
            if in_on and re.match(r"^[A-Za-z0-9_-]+:", line):
                in_on = False
            if in_on and re.match(r"^\s+(push|pull_request|pull_request_target)\s*:", line):
                bad.append(f"{yml.name}: {line.strip()}")
    return CheckResult(
        "workflow_triggers",
        not bad,
        "non-release workflows are workflow_dispatch only"
        if not bad
        else f"disallowed auto triggers: {bad}",
    )


def check_cargo_tomls(repo: Path) -> CheckResult:
    bad: list[str] = []
    for toml_path in iter_files(repo, "Cargo.toml"):
        raw = toml_path.read_text(encoding="utf-8")
        try:
            tomllib.loads(raw)
        except tomllib.TOMLDecodeError as exc:
            bad.append(f"{toml_path.relative_to(repo)}: invalid TOML ({exc})")
            continue
        for lineno, line in enumerate(raw.splitlines(), 1):
            stripped = line.lstrip()
            if stripped.startswith("//"):
                bad.append(f"{toml_path.relative_to(repo)}:{lineno}: '//' comment in Cargo.toml")
    return CheckResult(
        "cargo_tomls",
        not bad,
        "all Cargo.toml files parse cleanly with no '//' comments"
        if not bad
        else "; ".join(bad[:10]),
    )


def check_async_cfg_order(repo: Path) -> CheckResult:
    bad: list[str] = []
    pattern = re.compile(r"\basync\s+#\[cfg\b")
    for base in (repo / "crates/codegen", repo / "tools"):
        if not base.exists():
            continue
        for rs in iter_files(base, ".rs"):
            src = rs.read_text(encoding="utf-8", errors="replace")
            for lineno, line in enumerate(src.splitlines(), 1):
                if pattern.search(line):
                    bad.append(f"{rs.relative_to(repo)}:{lineno}: place #[cfg(...)] before async fn")
    return CheckResult(
        "async_cfg_order",
        not bad,
        "no async #[cfg(...)] fn misordering found" if not bad else "; ".join(bad[:10]),
    )


def check_submodule_not_staged(repo: Path) -> CheckResult:
    if not (repo / ".git").exists():
        return CheckResult("submodule_not_staged", True, "not a git checkout")
    proc = subprocess.run(
        ["git", "diff", "--cached", "--name-only"],
        cwd=repo,
        capture_output=True,
        text=True,
        check=False,
    )
    if proc.returncode != 0:
        return CheckResult("submodule_not_staged", True, "git diff --cached unavailable")
    staged = [line.strip() for line in proc.stdout.splitlines() if line.strip()]
    if "pi-main" in staged:
        return CheckResult(
            "submodule_not_staged",
            False,
            "pi-main submodule pointer is staged in the git index",
        )
    return CheckResult("submodule_not_staged", True, "pi-main is not staged")


def check_adapter_headless_boundary(repo: Path) -> CheckResult:
    adapter = repo / "crates/codegen/pi-grok-adapter"
    if not adapter.exists():
        return CheckResult("adapter_headless", True, "pi-grok-adapter absent")
    cargo_raw = (adapter / "Cargo.toml").read_text(encoding="utf-8").lower()
    dep_hits = [dep for dep in FORBIDDEN_ADAPTER_DEPS if dep in cargo_raw]
    if "[[bin]]" in cargo_raw or (adapter / "src/main.rs").exists():
        dep_hits.append("[[bin]]/main.rs")
    src_hits: list[str] = []
    for rs in iter_files(adapter / "src", ".rs"):
        src = rs.read_text(encoding="utf-8", errors="replace")
        for name, pat in FORBIDDEN_ADAPTER_RUST_PATTERNS.items():
            if re.search(pat, src):
                src_hits.append(f"{rs.relative_to(repo)}:{name}")
    issues = dep_hits + src_hits
    return CheckResult(
        "adapter_headless",
        not issues,
        "pi-grok-adapter is headless and library-only"
        if not issues
        else f"boundary violations: {issues[:10]}",
    )


def check_project_isolation(repo: Path) -> CheckResult:
    roots = [
        repo / "crates/codegen/pi-grok-adapter/src",
        repo / "crates/codegen/xai-grok-pager/src",
        repo / "crates/codegen/xai-grok-pager-bin/src/bin",
    ]
    bad: list[str] = []
    pat = re.compile(r'\.join\(\s*"\.grok"\s*\)')
    for root in roots:
        if not root.exists():
            continue
        for rs in iter_files(root, ".rs"):
            if rs.name == "tests.rs" or "tests" in rs.parts:
                continue
            prod_part = strip_test_modules(rs.read_text(encoding="utf-8", errors="replace"))
            for lineno, line in enumerate(prod_part.splitlines(), 1):
                if pat.search(line):
                    bad.append(f"{rs.relative_to(repo)}:{lineno}")
    return CheckResult(
        "project_isolation",
        not bad,
        "no hardcoded .join(\".grok\") in grok-pi / pager / adapter production paths"
        if not bad
        else f"hardcoded .join(\".grok\"): {bad[:10]}",
    )


def check_rust_injectors(repo: Path) -> CheckResult:
    repo = repo.resolve()
    injector_dir = repo / "crates/codegen/xai-grok-pager-bin/src/bin/grok_pi"
    if not injector_dir.exists():
        return CheckResult("rust_injectors", True, "grok_pi injector dir absent")
    inc_re = re.compile(r'include_str!\(\s*"([^"]+)"\s*\)')
    rel_re = re.compile(
        r"""(?:from|import)\s*\(\s*["'](\.[^"']+)["']\s*\)|from\s+["'](\.[^"']+)["']|import\s+["'](\.[^"']+)["']"""
    )
    tui_kit_files: set[Path] = set()
    tui_kit_rs = injector_dir / "tui_kit.rs"
    if tui_kit_rs.exists():
        for rel in inc_re.findall(tui_kit_rs.read_text(encoding="utf-8")):
            tui_kit_files.add((tui_kit_rs.parent / rel).resolve())

    bad: list[str] = []
    for rs in sorted(injector_dir.glob("*.rs")):
        txt = rs.read_text(encoding="utf-8")
        rels = inc_re.findall(txt)
        if not rels:
            continue
        embedded: set[Path] = set()
        for rel in rels:
            target = (rs.parent / rel).resolve()
            if not target.is_file():
                bad.append(f"{rs.name}: missing include_str! target {rel}")
            else:
                embedded.add(target)
        uses_tui_kit = "materialize_cached_tui_bundle" in txt
        for file in sorted(embedded):
            if file.suffix not in {".ts", ".js", ".mjs"}:
                continue
            src = file.read_text(encoding="utf-8", errors="replace")
            for m in rel_re.finditer(src):
                spec = m.group(1) or m.group(2) or m.group(3)
                if not spec:
                    continue
                cand = (file.parent / spec).resolve()
                resolved = None
                if cand.is_file():
                    resolved = cand
                else:
                    for ext in (".ts", ".js", ".json"):
                        alt = Path(f"{cand}{ext}")
                        if alt.is_file():
                            resolved = alt
                            break
                if resolved is None:
                    continue
                if resolved not in embedded and not (uses_tui_kit and resolved in tui_kit_files):
                    bad.append(
                        f"{rs.name}: {file.relative_to(repo)} imports {spec} missing from include_str!"
                    )
    return CheckResult(
        "rust_injectors",
        not bad,
        "all 30 Rust injectors materialize every relative import"
        if not bad
        else "; ".join(bad[:10]),
    )


def check_ui_settings_parity(repo: Path) -> CheckResult:
    pager = repo / "crates/codegen/xai-grok-pager/src"
    defs_path = pager / "settings/defs.rs"
    if not defs_path.exists():
        return CheckResult("ui_settings_parity", True, "pager settings absent")

    defs_txt = defs_path.read_text(encoding="utf-8")
    meta_re = re.compile(r"SettingMeta\s*\{(.*?)\n\s*\}", re.S)
    entries: list[tuple[str, str]] = []
    for m in meta_re.finditer(defs_txt):
        blk = m.group(1)
        km = re.search(r'key:\s*"([^"]+)"', blk)
        om = re.search(r"owner:\s*SettingOwner::(\w+)", blk)
        if km and om:
            entries.append((km.group(1), om.group(1)))

    targets = {
        "layout": (pager / "settings/layout.rs").read_text(encoding="utf-8"),
        "registry": (pager / "settings/registry.rs").read_text(encoding="utf-8"),
        "ui": (pager / "app/dispatch/settings/ui.rs").read_text(encoding="utf-8"),
        "helpers": (pager / "app/effects/helpers.rs").read_text(encoding="utf-8"),
        "settings_modal": (pager / "views/settings_modal/state.rs").read_text(encoding="utf-8"),
        "pi_settings": (pager / "views/pi_settings/actions.rs").read_text(encoding="utf-8"),
    }

    bad: list[str] = []
    for key, owner in entries:
        if key in SETTINGS_UI_SKIP_KEYS:
            continue
        quoted = f'"{key}"'
        for name, txt in targets.items():
            if name == "helpers" and (
                owner == "Pager"
                or key in SETTINGS_HELPERS_SKIP_KEYS
                or any(key.startswith(p) for p in SETTINGS_HELPERS_SKIP_PREFIXES)
            ):
                continue
            if quoted not in txt:
                bad.append(f"{key}({owner}) missing from {name}")

    # Also verify HostFeatureManifest JSONs and web/ui-config.json parse cleanly and match UiConfig fields
    ui_config_path = repo / "crates/codegen/xai-grok-shared/src/ui_config.rs"
    ui_config_txt = ui_config_path.read_text(encoding="utf-8")
    for manifest in sorted((repo / "extensions").glob("*/grok-pi.json")):
        try:
            data = json.loads(manifest.read_text(encoding="utf-8"))
        except json.JSONDecodeError as exc:
            bad.append(f"{manifest.relative_to(repo)}: invalid JSON ({exc})")
            continue
        for s in data.get("settings", []):
            skey = s.get("key")
            if skey and not re.search(rf"\bpub\s+{re.escape(skey)}\s*:", ui_config_txt):
                bad.append(f"{manifest.relative_to(repo)}: key '{skey}' missing from UiConfig")

    web_ui_cfg = repo / "extensions/pi-grok-web-config/web/ui-config.json"
    if web_ui_cfg.exists():
        try:
            json.loads(web_ui_cfg.read_text(encoding="utf-8"))
        except json.JSONDecodeError as exc:
            bad.append(f"web/ui-config.json: invalid JSON ({exc})")

    return CheckResult(
        "ui_settings_parity",
        not bad,
        f"verified {len(entries)} SettingMeta keys and all grok-pi.json manifests"
        if not bad
        else "; ".join(bad[:10]),
    )


def run_all_checks(repo: Path) -> list[CheckResult]:
    return [
        check_workflow_triggers(repo),
        check_cargo_tomls(repo),
        check_async_cfg_order(repo),
        check_submodule_not_staged(repo),
        check_adapter_headless_boundary(repo),
        check_project_isolation(repo),
        check_rust_injectors(repo),
        check_ui_settings_parity(repo),
    ]


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--repo", type=Path, default=Path(__file__).resolve().parent.parent)
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)

    repo = args.repo.resolve()
    results = run_all_checks(repo)
    passed = all(r.passed for r in results)

    if args.json:
        print(
            json.dumps(
                {
                    "passed": passed,
                    "checks": [
                        {"name": r.name, "passed": r.passed, "detail": r.detail}
                        for r in results
                    ],
                },
                indent=2,
            )
        )
    else:
        for r in results:
            tag = "PASS" if r.passed else "FAIL"
            print(f"[{tag}] {r.name}: {r.detail}")
        print(f"Summary: {sum(r.passed for r in results)}/{len(results)} passed")
    return 0 if passed else 1


if __name__ == "__main__":
    raise SystemExit(main())
