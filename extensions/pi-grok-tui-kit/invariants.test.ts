import fs from "node:fs";
import path from "node:path";
import { describe, expect, test } from "bun:test";
import { computeSplitGeometry } from "./index.ts";

const REPO_ROOT = path.resolve(import.meta.dir, "..", "..");
const INJECTOR_DIR = path.join(
  REPO_ROOT,
  "crates/codegen/xai-grok-pager-bin/src/bin/grok_pi",
);

const LAZY_STARTUP_EXTENSIONS = [
  "pi-grok-tui-kit",
  "pi-grok-mentions",
  "pi-grok-tree",
  "pi-grok-review",
  "pi-grok-config",
  "pi-grok-goal",
  "pi-grok-remote-tui",
  "pi-grok-shortcut-manager",
  "pi-grok-plan-mode",
  "pi-grok-herdr",
  "pi-grok-working-message",
];

function walkFiles(dir: string, predicate: (filePath: string) => boolean): string[] {
  const out: string[] = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (entry.name === "node_modules" || entry.name === "_archived") continue;
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      out.push(...walkFiles(full, predicate));
    } else if (predicate(full)) {
      out.push(full);
    }
  }
  return out;
}

describe("TS extension architectural invariants", () => {
  test("computeSplitGeometry defaults to 90vh without a 34-row cap", () => {
    const geom = computeSplitGeometry({ width: 120, rows: 60, hasSearchBar: true });
    // 60 * 0.9 = 54 rows total; with search bar chromeRows = 8 -> bodyHeight = 46 (> 34)
    expect(geom.bodyHeight).toBe(46);
  });

  test("every Rust include_str! injector embeds all transitive relative imports", () => {
    const rustFiles = fs
      .readdirSync(INJECTOR_DIR)
      .filter((f) => f.endsWith(".rs"))
      .map((f) => path.join(INJECTOR_DIR, f));

    const includePattern = /include_str!\(\s*"([^"]+)"\s*\)/g;
    const relImportPattern =
      /(?:from|import)\s*\(\s*["'](\.[^"']+)["']\s*\)|from\s+["'](\.[^"']+)["']|import\s+["'](\.[^"']+)["']/g;

    for (const rustFile of rustFiles) {
      const rustSrc = fs.readFileSync(rustFile, "utf8");
      const embedded = new Set<string>();
      for (const match of rustSrc.matchAll(includePattern)) {
        const target = path.resolve(path.dirname(rustFile), match[1]!);
        expect(fs.existsSync(target)).toBe(true);
        embedded.add(target);
      }
      if (embedded.size === 0) continue;

      const usesTuiKit = rustSrc.includes("materialize_cached_tui_bundle");
      const tuiKitEmbedded = new Set<string>();
      if (usesTuiKit) {
        const tuiKitSrc = fs.readFileSync(path.join(INJECTOR_DIR, "tui_kit.rs"), "utf8");
        for (const m of tuiKitSrc.matchAll(includePattern)) {
          tuiKitEmbedded.add(path.resolve(INJECTOR_DIR, m[1]!));
        }
      }

      for (const file of embedded) {
        if (!file.endsWith(".ts") && !file.endsWith(".js") && !file.endsWith(".mjs")) continue;
        const src = fs.readFileSync(file, "utf8");
        for (const m of src.matchAll(relImportPattern)) {
          const spec = m[1] ?? m[2] ?? m[3];
          if (!spec) continue;
          const resolved = path.resolve(path.dirname(file), spec);
          // Skip directory/test imports if not a file; check known extensions if extensionless
          const candidates = fs.existsSync(resolved) && fs.statSync(resolved).isFile()
            ? [resolved]
            : [".ts", ".js", ".json"].map((ext) => `${resolved}${ext}`).filter((c) => fs.existsSync(c));
          if (candidates.length === 0) continue;
          const target = candidates[0]!;
          const covered = embedded.has(target) || (usesTuiKit && tuiKitEmbedded.has(target));
          if (!covered) {
            throw new Error(
              `${path.basename(rustFile)} embeds ${path.relative(REPO_ROOT, file)}, which imports ${spec} (${path.relative(REPO_ROOT, target)}), but the target is not embedded.`,
            );
          }
        }
      }
    }
  });

  test("lazy-startup extensions never top-level value-import @earendil-works/pi-coding-agent", () => {
    const offending: string[] = [];
    for (const ext of LAZY_STARTUP_EXTENSIONS) {
      const extDir = path.join(REPO_ROOT, "extensions", ext);
      if (!fs.existsSync(extDir)) continue;
      for (const file of walkFiles(extDir, (p) => p.endsWith(".ts") && !p.endsWith(".test.ts"))) {
        const src = fs.readFileSync(file, "utf8");
        // Strip block comments for cleaner statement check
        const stripped = src.replace(/\/\*[\s\S]*?\*\//g, "");
        const importRe = /^\s*import\s+(?!type\b)[^;]*?from\s+["']@earendil-works\/pi-coding-agent["']/gm;
        if (importRe.test(stripped)) {
          offending.push(path.relative(REPO_ROOT, file));
        }
      }
    }
    expect(offending).toEqual([]);
  });

  test("createPiCodeHighlighter is defined only in pi-grok-tui-kit/frame.ts", () => {
    const extRoot = path.join(REPO_ROOT, "extensions");
    const defs: string[] = [];
    for (const file of walkFiles(extRoot, (p) => p.endsWith(".ts") && !p.endsWith(".test.ts"))) {
      const src = fs.readFileSync(file, "utf8");
      if (/export\s+function\s+createPiCodeHighlighter\b|function\s+createPiCodeHighlighter\b/.test(src)) {
        defs.push(path.relative(REPO_ROOT, file));
      }
    }
    expect(defs).toEqual(["extensions/pi-grok-tui-kit/frame.ts"]);
  });

  test("every RenderCoalescer consumer calls cancel() on close", () => {
    const extRoot = path.join(REPO_ROOT, "extensions");
    const missingCancel: string[] = [];
    for (const file of walkFiles(extRoot, (p) => p.endsWith(".ts") && !p.endsWith(".test.ts"))) {
      if (file.endsWith("pi-grok-tui-kit/frame.ts")) continue;
      const src = fs.readFileSync(file, "utf8");
      if (/new\s+RenderCoalescer\s*\(/.test(src) && !/\.cancel\s*\(/.test(src)) {
        missingCancel.push(path.relative(REPO_ROOT, file));
      }
    }
    expect(missingCancel).toEqual([]);
  });

  test("split overlays do not hardcode legacy maxRows: 34 cap", () => {
    const extRoot = path.join(REPO_ROOT, "extensions");
    const badCallers: string[] = [];
    for (const file of walkFiles(extRoot, (p) => p.endsWith(".ts") && !p.endsWith(".test.ts"))) {
      const src = fs.readFileSync(file, "utf8");
      if (/computeSplitGeometry\s*\(/.test(src) && /maxRows\s*:\s*34\b/.test(src)) {
        badCallers.push(path.relative(REPO_ROOT, file));
      }
    }
    expect(badCallers).toEqual([]);
  });
});
