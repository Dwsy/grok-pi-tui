#!/usr/bin/env python3
"""Unit tests for scripts/check_agent_invariants.py."""
from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_agent_invariants as inv


class InvariantChecksTest(unittest.TestCase):
    def test_workflow_triggers_reject_push_on_non_release(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            wf = repo / ".github/workflows"
            wf.mkdir(parents=True)
            (wf / "release.yml").write_text("on:\n  push:\n    tags: ['v*']\n", encoding="utf-8")
            (wf / "extra.yml").write_text("on:\n  push:\n    branches: [main]\n", encoding="utf-8")
            res = inv.check_workflow_triggers(repo)
            self.assertFalse(res.passed)
            self.assertIn("extra.yml", res.detail)

    def test_cargo_toml_rejects_slash_comments(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            (repo / "Cargo.toml").write_text(
                '[package]\nname = "demo"\n// bad comment\n', encoding="utf-8"
            )
            res = inv.check_cargo_tomls(repo)
            self.assertFalse(res.passed)

    def test_async_cfg_order_flags_misplaced_cfg(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            src_dir = repo / "crates/codegen/demo/src"
            src_dir.mkdir(parents=True)
            (src_dir / "lib.rs").write_text(
                'pub async #[cfg(feature = "x")] fn bad() {}\n', encoding="utf-8"
            )
            res = inv.check_async_cfg_order(repo)
            self.assertFalse(res.passed)
            self.assertIn("lib.rs", res.detail)

    def test_adapter_headless_catches_nested_ratatui(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            nested = repo / "crates/codegen/pi-grok-adapter/src/sub"
            nested.mkdir(parents=True)
            (repo / "crates/codegen/pi-grok-adapter/Cargo.toml").write_text(
                '[package]\nname = "pi-grok-adapter"\n[lib]\n', encoding="utf-8"
            )
            (nested / "ui.rs").write_text("use ratatui::Frame;\n", encoding="utf-8")
            res = inv.check_adapter_headless_boundary(repo)
            self.assertFalse(res.passed)
            self.assertIn("ratatui", res.detail)

    def test_project_isolation_ignores_cfg_test_but_flags_prod(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            src_dir = repo / "crates/codegen/xai-grok-pager/src"
            src_dir.mkdir(parents=True)
            (src_dir / "ok.rs").write_text(
                'fn ok() {}\n#[cfg(test)]\nmod tests { fn t() { let _ = p.join(".grok"); } }\n',
                encoding="utf-8",
            )
            self.assertTrue(inv.check_project_isolation(repo).passed)

            (src_dir / "bad.rs").write_text(
                'pub fn bad(p: &Path) -> PathBuf { p.join(".grok") }\n',
                encoding="utf-8",
            )
            res = inv.check_project_isolation(repo)
            self.assertFalse(res.passed)
            self.assertIn("bad.rs", res.detail)

    def test_rust_injectors_catches_missing_relative_import(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            inj = repo / "crates/codegen/xai-grok-pager-bin/src/bin/grok_pi"
            ext = repo / "extensions/pi-grok-demo"
            inj.mkdir(parents=True)
            ext.mkdir(parents=True)
            (ext / "index.ts").write_text('import { x } from "./helper.ts";\n', encoding="utf-8")
            (ext / "helper.ts").write_text("export const x = 1;\n", encoding="utf-8")
            (inj / "demo_extension.rs").write_text(
                'const X: &str = include_str!("../../../../../../extensions/pi-grok-demo/index.ts");\n',
                encoding="utf-8",
            )
            res = inv.check_rust_injectors(repo)
            self.assertFalse(res.passed)
            self.assertIn("./helper.ts", res.detail)

    def test_ui_settings_parity_catches_missing_dispatch_or_manifest_key(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            pager = repo / "crates/codegen/xai-grok-pager/src"
            (pager / "settings").mkdir(parents=True)
            (pager / "app/dispatch/settings").mkdir(parents=True)
            (pager / "app/effects").mkdir(parents=True)
            (pager / "views/settings_modal").mkdir(parents=True)
            (pager / "views/pi_settings").mkdir(parents=True)
            (repo / "crates/codegen/xai-grok-shared/src").mkdir(parents=True)
            (repo / "extensions/pi-grok-demo").mkdir(parents=True)

            (pager / "settings/defs.rs").write_text(
                'SettingMeta {\n    key: "my_flag",\n    owner: SettingOwner::Shell,\n}\n',
                encoding="utf-8",
            )
            for rel in (
                "settings/layout.rs",
                "settings/registry.rs",
                "app/dispatch/settings/ui.rs",
                "app/effects/helpers.rs",
                "views/settings_modal/state.rs",
                "views/pi_settings/actions.rs",
            ):
                (pager / rel).write_text("// empty\n", encoding="utf-8")
            (repo / "crates/codegen/xai-grok-shared/src/ui_config.rs").write_text(
                "pub struct UiConfig {}\n", encoding="utf-8"
            )
            (repo / "extensions/pi-grok-demo/grok-pi.json").write_text(
                json.dumps({"settings": [{"key": "missing_in_uiconfig"}]}),
                encoding="utf-8",
            )
            res = inv.check_ui_settings_parity(repo)
            self.assertFalse(res.passed)
            self.assertIn("my_flag", res.detail)
            self.assertIn("missing_in_uiconfig", res.detail)


if __name__ == "__main__":
    unittest.main()
