/**
 * Bordered two-pane TS TUI overlay for `/tree` session branch navigation.
 *
 * Built on `../pi-grok-tui-kit/` (`renderSplitOverlayFrame`, `ListController`,
 * `hitRegion`, `fitWidth`, `wrapTextToWidth`, `highlightTerms`).
 */

import {
  matchesKey,
  type Component,
  type TuiMouseEvent,
  type TuiMouseEventResult,
} from "@earendil-works/pi-tui";
import {
  computeSplitGeometry,
  DividerDragController,
  fitWidth,
  highlightTerms,
  hitRegion,
  ListController,
  renderSplitOverlayFrame,
  RenderCoalescer,
  styleBold,
  wrapTextToWidth,
  type ClickRegion,
  type HeaderPillSpec,
  type TuiTheme,
} from "../pi-grok-tui-kit/index.ts";
import {
  filterTreeNodes,
  type FlattenedTreeNode,
  type TreeFilterMode,
} from "./tree-data.ts";

export type SessionTreeActionResult =
  | {
      action: "navigate";
      entryId: string;
      summarize: boolean;
    }
  | {
      action: "label";
      entryId: string;
      label: string;
    };

export interface SessionTreeTuiOptions {
  nodes: readonly FlattenedTreeNode[];
  initialFilter?: TreeFilterMode;
  initialQuery?: string;
  /** Optional clipboard copy callback (falls back to OSC 52 on stdout). */
  onCopy?: (text: string) => void;
  getRows?: () => number;
}

const FILTER_CYCLE: readonly TreeFilterMode[] = [
  "default",
  "no-tools",
  "user-only",
  "labeled",
  "all",
];

/** Extract the opening ANSI background sequence emitted by `theme.bg(key, ...)`. */
function probeBgSequence(th: TuiTheme, key: string): string {
  const bg = (th as { bg?: (k: string, t: string) => string }).bg;
  if (typeof bg !== "function") return "";
  const probed = bg(key, "\x00");
  const idx = probed.indexOf("\x00");
  return idx > 0 ? probed.slice(0, idx) : "";
}

/** Paint a row with a continuous background, re-applying after any SGR reset. */
function applyContinuousBg(line: string, bgOpen: string): string {
  if (!bgOpen) return line;
  const patched = line
    .replace(/\x1b\[0m/g, `\x1b[0m${bgOpen}`)
    .replace(/\x1b\[49m/g, bgOpen);
  return `${bgOpen}${patched}\x1b[49m`;
}

const SGR_MOUSE_RE = /^\x1b\[<(\d+);(\d+);(\d+)([mM])$/;

class SessionTreeComponent implements Component {
  private readonly tui: { requestRender: () => void };
  private readonly theme: TuiTheme;
  private readonly allNodes: readonly FlattenedTreeNode[];
  private readonly onCopy?: (text: string) => void;
  private readonly getRows: () => number;
  private readonly done: (result: SessionTreeActionResult | undefined) => void;

  private filter: TreeFilterMode;
  private query: string;
  private showTimestamps = false;
  private labelEditing = false;
  private labelDraft = "";
  private statusNotice = "";
  private filtered: FlattenedTreeNode[] = [];
  private readonly list = new ListController({ rowsPerItem: 1 });
  private previewScroll = 0;
  private readonly previewLinesCache = new Map<string, string[]>();
  private previewTargetId: string | undefined;
  private readonly renderCoalescer: RenderCoalescer;
  private readonly dividerDrag = new DividerDragController(0.5);

  private lastTotalWidth = 100;
  private lastBodyHeight = 14;
  private lastBodyStartY = 5;
  private lastDividerX = 44;
  private lastPillRects = new Map<string, ClickRegion>();
  private lastCloseRect: ClickRegion | undefined;

  constructor(
    tui: { requestRender: () => void },
    theme: TuiTheme,
    options: SessionTreeTuiOptions,
    done: (result: SessionTreeActionResult | undefined) => void,
  ) {
    this.tui = tui;
    this.renderCoalescer = new RenderCoalescer(() => this.tui.requestRender());
    this.theme = theme;
    this.allNodes = options.nodes;
    this.filter = options.initialFilter ?? "default";
    this.query = options.initialQuery ?? "";
    this.onCopy = options.onCopy;
    this.getRows = options.getRows ?? (() => 28);
    this.done = done;

    this.recomputeFilter(false);
    // Focus the active leaf entry on initial open when visible.
    const leafIdx = this.filtered.findIndex((n) => n.isLeaf);
    if (leafIdx >= 0) {
      this.list.select(leafIdx, this.filtered.length, this.lastBodyHeight);
    }
  }

  invalidate(): void {
    // Recomputed on render().
  }

  private recomputeFilter(resetPreview = true): void {
    const prevId = this.filtered[this.list.selected]?.entry.id;
    this.filtered = filterTreeNodes(this.allNodes, this.filter, this.query);
    if (this.filtered.length === 0) {
      this.list.reset();
      this.previewScroll = 0;
      return;
    }
    const kept = prevId ? this.filtered.findIndex((n) => n.entry.id === prevId) : -1;
    if (kept >= 0) {
      this.list.select(kept, this.filtered.length, this.lastBodyHeight);
    } else {
      this.list.clamp(this.filtered.length, this.lastBodyHeight);
      if (resetPreview) this.previewScroll = 0;
    }
  }

  private finish(result: SessionTreeActionResult | undefined): void {
    this.renderCoalescer.cancel();
    this.done(result);
  }

  private confirmSelected(summarize: boolean): void {
    const node = this.filtered[this.list.selected];
    if (!node) return;
    this.finish({ action: "navigate", entryId: node.entry.id, summarize });
  }

  private jumpToBranch(direction: -1 | 1): void {
    const len = this.filtered.length;
    if (len === 0) return;
    let idx = this.list.selected + direction;
    while (idx >= 0 && idx < len) {
      if (this.filtered[idx]!.isBranchPoint) {
        this.list.select(idx, len, this.lastBodyHeight);
        this.previewScroll = 0;
        return;
      }
      idx += direction;
    }
  }

  private copySelected(): void {
    const node = this.filtered[this.list.selected];
    if (!node) return;
    const text = node.entry.fullText || node.entry.summary || node.entry.id;
    if (this.onCopy) {
      this.onCopy(text);
    } else if (process.stdout?.isTTY) {
      const b64 = Buffer.from(text, "utf8").toString("base64");
      process.stdout.write(`\x1b]52;c;${b64}\x07`);
    }
    this.statusNotice = `Copied ${node.entry.id.slice(0, 8)}`;
  }

  private buildLeftLines(leftWidth: number, bodyHeight: number): string[] {
    const th = this.theme;
    const pad = (s: string) => fitWidth(s, leftWidth);
    const innerW = Math.max(1, leftWidth - 1);
    const selectedBgOpen = probeBgSequence(th, "selectedBg");
    if (this.filtered.length === 0) {
      return [pad(""), pad(th.fg("muted", "  No matching tree entries"))];
    }

    const highlightMatch = (m: string) => styleBold(th, th.fg("warning", m));
    const end = Math.min(this.filtered.length, this.list.scroll + bodyHeight);
    const lines: string[] = [];

    for (let i = this.list.scroll; i < end; i++) {
      const node = this.filtered[i]!;
      const e = node.entry;
      const selected = i === this.list.selected;
      // Fixed 2-column left accent bar: never shifts content between states.
      const pointer = selected ? styleBold(th, th.fg("accent", "▌ ")) : "  ";
      const rail = node.isLeaf
        ? th.fg("warning", "★")
        : node.isOnActivePath
          ? th.fg(e.kind === "user" ? "accent" : "muted", "┃")
          : th.fg("borderMuted", "│");
      const branchGuide = node.prefix ? th.fg("dim", node.prefix) : "";
      const forkTag = node.childCount > 1 ? `${th.fg("warning", `⎇${node.childCount}`)} ` : "";
      const labelTag = e.label ? `${th.fg("warning", `[${e.label}]`)} ` : "";
      const timeTag =
        this.showTimestamps && e.timestamp ? `${th.fg("dim", e.timestamp)} ` : "";

      let body = "";
      if (e.kind === "user") {
        const turnTag = node.turnIndex ? th.fg("dim", `#${node.turnIndex} `) : "";
        const badge = selected ? styleBold(th, th.fg("accent", "◆")) : th.fg("accent", "◆");
        const msg = highlightTerms(e.summary, this.query, highlightMatch);
        body = `${badge} ${turnTag}${selected ? styleBold(th, th.fg("text", msg)) : th.fg("text", msg)}`;
      } else if (e.kind === "assistant" && e.isToolOnly) {
        const toolNames = highlightTerms(e.summary, this.query, highlightMatch);
        const badge = th.fg("dim", "  ↳");
        body = `${badge} ${selected ? styleBold(th, th.fg("text", toolNames)) : th.fg("dim", toolNames)}`;
      } else if (e.kind === "assistant") {
        const badge = selected ? styleBold(th, th.fg("success", "◇")) : th.fg("success", "◇");
        const msg = highlightTerms(e.summary, this.query, highlightMatch);
        const toolCount =
          e.toolCalls && e.toolCalls.length > 0
            ? ` ${th.fg("dim", `· ${e.toolCalls.length} tool${e.toolCalls.length > 1 ? "s" : ""}`)}`
            : "";
        const msgStyled = selected
          ? styleBold(th, th.fg("text", msg))
          : node.isOnActivePath
            ? th.fg("text", msg)
            : th.fg("muted", msg);
        body = `${badge} ${msgStyled}${toolCount}`;
      } else if (e.kind === "tool") {
        const icon = e.isError ? th.fg("error", "✗") : th.fg("dim", "·");
        const toolBadge = th.fg(e.isError ? "error" : "muted", e.roleLabel);
        const lineHint = e.lineCount && e.lineCount > 1 ? ` · ${e.lineCount}L` : "";
        const statusText = e.isError ? `${e.summary}${lineHint}` : lineHint ? `${e.lineCount}L` : e.summary;
        const snippet = highlightTerms(statusText, this.query, highlightMatch);
        body = `  ${icon} ${toolBadge} ${selected ? th.fg("text", snippet) : th.fg("dim", snippet)}`;
      } else if (e.kind === "branch") {
        const icon = e.roleLabel === "Compact" ? "⟳" : "⎇";
        const badge = styleBold(th, th.fg("warning", `${icon} ${e.roleLabel}`));
        const msg = highlightTerms(e.summary, this.query, highlightMatch);
        body = `${badge} ${selected ? styleBold(th, th.fg("text", msg)) : th.fg("muted", msg)}`;
      } else {
        const msg = highlightTerms(`${e.roleLabel}: ${e.summary}`, this.query, highlightMatch);
        body = `  ${th.fg("dim", msg)}`;
      }

      const row = `${pointer}${rail} ${branchGuide}${timeTag}${forkTag}${labelTag}${body}`;
      const fitted = `${fitWidth(row, innerW)} `;
      lines.push(selected ? applyContinuousBg(fitted, selectedBgOpen) : fitted);
    }
    return lines;
  }

  private stylePreviewLine(raw: string, isError?: boolean): string {
    const th = this.theme;
    const trimmed = raw.trimStart();
    if (isError) return th.fg("error", raw);
    if (trimmed.startsWith("$ ")) return styleBold(th, th.fg("accent", raw));
    if (trimmed.startsWith("#")) return styleBold(th, th.fg("accent", raw));
    if (trimmed.startsWith("```")) return th.fg("dim", raw);
    if (trimmed.startsWith("[tool:") && trimmed.endsWith("]")) {
      return th.fg("muted", raw);
    }
    if (trimmed.startsWith("- ") || trimmed.startsWith("* ")) {
      return th.fg("text", raw);
    }
    return th.fg("text", raw);
  }

  private buildPreviewParts(
    node: FlattenedTreeNode | undefined,
    rightWidth: number,
  ): { header: string[]; body: string[] } {
    const th = this.theme;
    const pad = (s: string) => fitWidth(s, rightWidth);
    if (!node) {
      return {
        header: [pad(""), pad(th.fg("muted", "  Select a node to preview its content."))],
        body: [],
      };
    }

    const e = node.entry;
    const roleIcon =
      e.kind === "user"
        ? "◆"
        : e.kind === "assistant"
          ? "◇"
          : e.kind === "tool"
            ? e.isError
              ? "✗"
              : "⚙"
            : e.kind === "branch"
              ? "⎇"
              : "•";
    const roleColor =
      e.kind === "user"
        ? "accent"
        : e.kind === "assistant"
          ? "success"
          : e.kind === "tool" && e.isError
            ? "error"
            : e.kind === "branch"
              ? "warning"
              : "muted";
    const status = node.isLeaf
      ? th.fg("warning", "★ Current Leaf")
      : node.isOnActivePath
        ? th.fg("success", "┃ Active Branch")
        : th.fg("dim", "┆ Alternate Branch");
    const forkMeta =
      node.childCount > 1 ? `  ${th.fg("warning", `⎇ ${node.childCount} branches`)}` : "";

    const cacheKey = `${e.id}:${rightWidth}`;
    let body = this.previewLinesCache.get(cacheKey);
    if (!body) {
      const bodyW = Math.max(12, rightWidth - 4);
      body = [];
      for (const rawLine of e.fullText.split(/\r?\n/)) {
        for (const seg of wrapTextToWidth(rawLine, bodyW)) {
          body.push(pad(`  ${this.stylePreviewLine(seg, e.isError)}`));
        }
      }
      this.previewLinesCache.set(cacheKey, body);
    }

    const metaParts: string[] = [
      `${th.fg("dim", "ID")} ${th.fg("text", e.id.slice(0, 8))}`,
    ];
    if (e.parentId) {
      metaParts.push(`${th.fg("dim", "Parent")} ${th.fg("muted", e.parentId.slice(0, 8))}`);
    }
    if (node.turnIndex) {
      metaParts.push(`${th.fg("dim", "Turn")} ${th.fg("accent", `#${node.turnIndex}`)}`);
    } else if (node.depth > 0) {
      metaParts.push(`${th.fg("dim", "Depth")} ${th.fg("muted", String(node.depth))}`);
    }
    metaParts.push(`${th.fg("dim", `${body.length} line${body.length === 1 ? "" : "s"}`)}`);
    if (e.label) {
      metaParts.push(`${th.fg("warning", `[${e.label}]`)}`);
    }

    const header: string[] = [
      pad(
        `  ${styleBold(th, th.fg(roleColor, `${roleIcon} ${e.roleLabel}`))}  ${status}${forkMeta}${e.timestamp ? `  ${th.fg("dim", e.timestamp)}` : ""}`,
      ),
      pad(`  ${metaParts.join(th.fg("borderMuted", " · "))}`),
    ];
    if (e.toolCalls && e.toolCalls.length > 0) {
      header.push(
        pad(
          `  ${th.fg("dim", "Tools")} ${th.fg("muted", e.toolCalls.join(" · "))}`,
        ),
      );
    }
    if (e.toolCallDetails && e.toolCallDetails.length > 0 && !e.isToolOnly) {
      for (const tc of e.toolCallDetails.slice(0, 4)) {
        const text = tc.label ?? tc.detail;
        const detail = text ? ` ${text}` : "";
        header.push(pad(`    ${th.fg("dim", "·")} ${th.fg("accent", tc.name)}${th.fg("muted", detail)}`));
      }
      if (e.toolCallDetails.length > 4) {
        header.push(pad(`    ${th.fg("dim", `+${e.toolCallDetails.length - 4} more`)}`));
      }
    }
    header.push(pad(th.fg("borderMuted", `  ${"─".repeat(Math.max(8, rightWidth - 4))}`)));

    return { header, body };
  }

  render(width: number): string[] {
    const termRows = this.getRows();
    const targetRows = Math.max(16, Math.floor(termRows * 0.9));
    const geom = computeSplitGeometry({
      width,
      rows: termRows,
      leftRatio: this.dividerDrag.leftRatio,
      hasSearchBar: true,
      minLeftWidth: 28,
      heightRatio: 0.9,
      maxRows: targetRows,
    });
    this.lastTotalWidth = geom.totalWidth;
    this.lastBodyHeight = geom.bodyHeight;
    this.lastBodyStartY = geom.bodyStartY;
    this.lastDividerX = geom.dividerX;
    this.list.clamp(this.filtered.length, geom.bodyHeight);

    const pills: HeaderPillSpec[] = [
      { id: "default", label: "[Turns]", active: this.filter === "default" },
      { id: "no-tools", label: "[NoTools]", active: this.filter === "no-tools" },
      { id: "user-only", label: "[User]", active: this.filter === "user-only" },
      { id: "labeled", label: "[Labeled]", active: this.filter === "labeled" },
      { id: "all", label: "[All]", active: this.filter === "all" },
    ];

    const leftLines = this.buildLeftLines(geom.leftWidth, geom.bodyHeight);
    const active = this.filtered[this.list.selected];
    const targetId = active?.entry.id;
    if (targetId !== this.previewTargetId) {
      this.previewLinesCache.clear();
      this.previewTargetId = targetId;
    }
    const preview = this.buildPreviewParts(active, geom.rightWidth);
    const maxPreviewScroll = Math.max(
      0,
      preview.header.length + preview.body.length - geom.bodyHeight,
    );
    this.previewScroll = Math.max(0, Math.min(this.previewScroll, maxPreviewScroll));
    const highlightMatch = (m: string) => styleBold(this.theme, this.theme.fg("warning", m));
    const rightLines = [
      ...preview.header.slice(this.previewScroll, this.previewScroll + geom.bodyHeight),
      ...preview.body
        .slice(
          Math.max(0, this.previewScroll - preview.header.length),
          this.previewScroll + geom.bodyHeight - preview.header.length,
        )
        .map((line) => highlightTerms(line, this.query, highlightMatch)),
    ];

    const searchBar = this.labelEditing
      ? {
          promptPrefix: ` ${this.theme.fg("warning", "Label:")} `,
          query: this.labelDraft,
          placeholder: "enter label text (Enter save, Esc cancel)...",
          rightLabel: "editing label",
        }
      : {
          promptPrefix: ` ${this.theme.fg("accent", "/")} `,
          query: this.query,
          placeholder: "search tree nodes, messages, or labels...",
          rightLabel: this.statusNotice
            ? `${this.statusNotice} · (${this.filtered.length}/${this.allNodes.length}) `
            : `(${this.filtered.length}/${this.allNodes.length}) `,
        };

    const frame = renderSplitOverlayFrame({
      geometry: geom,
      titlePrefix: ` ${styleBold(this.theme, this.theme.fg("accent", "/tree"))} `,
      pills,
      search: searchBar,
      leftLines,
      rightLines,
      footerHints: [
        { key: "↑/↓", label: "move" },
        { key: "Alt+←/→", label: "branch" },
        { key: "Enter", label: "jump" },
        { key: "Ctrl+O", label: "filter" },
        { key: "Shift+L", label: "label" },
        { key: "Esc", label: "close" },
      ],
      theme: this.theme,
    });
    this.lastPillRects = frame.pillRects;
    this.lastCloseRect = frame.closeRect;
    return frame.lines;
  }

  /** Native Pi TUI mouse handler (dispatched by `pi-grok-remote-tui`). */
  handleMouse(event: TuiMouseEvent): TuiMouseEventResult | undefined {
    const { x, y, type } = event;
    const dragRes = this.dividerDrag.handleMouse(event, {
      totalWidth: this.lastTotalWidth,
      dividerX: this.lastDividerX,
      bodyStartY: this.lastBodyStartY,
      bodyHeight: this.lastBodyHeight,
      minLeft: 28,
    });
    if (dragRes) return dragRes;
    if (type === "wheel") {
      const delta = (event.wheelDelta ?? 0) > 0 ? 1 : -1;
      if (y >= this.lastBodyStartY && y < this.lastBodyStartY + this.lastBodyHeight) {
        if (x > this.lastDividerX) {
          this.previewScroll = Math.max(0, this.previewScroll + delta * 3);
          this.renderCoalescer.schedule();
          return { handled: true, render: false };
        }
        if (this.list.move(delta, this.filtered.length, this.lastBodyHeight)) {
          this.previewScroll = 0;
        }
        return { handled: true, render: true };
      }
      return { handled: true, render: false };
    }

    if (type === "press" && event.button === "left") {
      if (this.lastCloseRect && hitRegion(this.lastCloseRect, x, y)) {
        this.finish(undefined);
        return { handled: true, render: false };
      }
      for (const [id, rect] of this.lastPillRects) {
        if (hitRegion(rect, x, y)) {
          const next = id as TreeFilterMode;
          if (next !== this.filter) {
            this.filter = next;
            this.recomputeFilter(true);
          }
          return { handled: true, render: true };
        }
      }
      if (
        y >= this.lastBodyStartY &&
        y < this.lastBodyStartY + this.lastBodyHeight &&
        x >= 1 &&
        x < this.lastDividerX
      ) {
        const idx = this.list.indexAtBodyRow(y - this.lastBodyStartY, this.filtered.length);
        if (idx >= 0 && idx < this.filtered.length) {
          this.list.select(idx, this.filtered.length, this.lastBodyHeight);
          this.previewScroll = 0;
          return { handled: true, render: true };
        }
      }
      return { handled: true, render: false };
    }

    if (type === "click" && event.button === "left" && (event.clickCount ?? 1) >= 2) {
      if (
        y >= this.lastBodyStartY &&
        y < this.lastBodyStartY + this.lastBodyHeight &&
        x >= 1 &&
        x < this.lastDividerX
      ) {
        const idx = this.list.indexAtBodyRow(y - this.lastBodyStartY, this.filtered.length);
        if (idx >= 0 && idx < this.filtered.length) {
          this.list.select(idx, this.filtered.length, this.lastBodyHeight);
          this.confirmSelected(false);
          return { handled: true, render: false };
        }
      }
    }

    return { handled: true, render: false };
  }

  private handleSgrMouse(data: string): boolean {
    const m = SGR_MOUSE_RE.exec(data);
    if (!m) return false;
    const btn = Number(m[1]);
    const col = Number(m[2]) - 1;
    const row = Number(m[3]) - 1;
    const isPress = m[4] === "M";

    if (btn === 64 || btn === 65) {
      const delta = btn === 64 ? -1 : 1;
      if (col > this.lastDividerX) {
        this.previewScroll = Math.max(0, this.previewScroll + delta * 3);
        this.renderCoalescer.schedule();
      } else {
        if (this.list.move(delta, this.filtered.length, this.lastBodyHeight)) {
          this.previewScroll = 0;
        }
        this.tui.requestRender();
      }
      return true;
    }

    if (!isPress || (btn & 3) !== 0) return true;

    if (this.lastCloseRect && hitRegion(this.lastCloseRect, col, row)) {
      this.finish(undefined);
      return true;
    }

    for (const [id, rect] of this.lastPillRects) {
      if (hitRegion(rect, col, row)) {
        const next = id as TreeFilterMode;
        if (next !== this.filter) {
          this.filter = next;
          this.recomputeFilter(true);
          this.tui.requestRender();
        }
        return true;
      }
    }

    if (
      row >= this.lastBodyStartY &&
      row < this.lastBodyStartY + this.lastBodyHeight &&
      col >= 1 &&
      col < this.lastDividerX
    ) {
      const idx = this.list.indexAtBodyRow(row - this.lastBodyStartY, this.filtered.length);
      const outcome = this.list.handleClick(idx, this.filtered.length, this.lastBodyHeight);
      if (outcome === "confirm") {
        this.confirmSelected(false);
        return true;
      }
      if (outcome === "select") {
        this.previewScroll = 0;
        this.tui.requestRender();
      }
      return true;
    }

    return true;
  }

  handleInput(data: string): void {
    if (this.handleSgrMouse(data)) return;
    this.statusNotice = "";

    if (matchesKey(data, "ctrl+c")) {
      this.finish(undefined);
      return;
    }
    if (this.labelEditing) {
      if (matchesKey(data, "escape")) {
        this.labelEditing = false;
        this.labelDraft = "";
        this.tui.requestRender();
        return;
      }
      if (matchesKey(data, "enter") || matchesKey(data, "return")) {
        const node = this.filtered[this.list.selected];
        const label = this.labelDraft.trim();
        this.labelEditing = false;
        this.labelDraft = "";
        if (node) {
          this.finish({ action: "label", entryId: node.entry.id, label });
        }
        return;
      }
      if (matchesKey(data, "backspace")) {
        this.labelDraft = this.labelDraft.slice(0, -1);
        this.tui.requestRender();
        return;
      }
      if (data.length > 0 && !data.startsWith("\x1b")) {
        const printable = [...data].filter((ch) => ch >= " " && ch !== "\x7f").join("");
        if (printable) {
          this.labelDraft += printable;
          this.tui.requestRender();
        }
      }
      return;
    }
    if (matchesKey(data, "escape")) {
      if (this.query.length > 0) {
        this.query = "";
        this.recomputeFilter(true);
        this.tui.requestRender();
        return;
      }
      this.finish(undefined);
      return;
    }
    if (matchesKey(data, "enter") || matchesKey(data, "return")) {
      this.confirmSelected(false);
      return;
    }
    if (matchesKey(data, "ctrl+s")) {
      this.confirmSelected(true);
      return;
    }
    if (matchesKey(data, "ctrl+x")) {
      this.copySelected();
      this.tui.requestRender();
      return;
    }
    // Upstream pi-main Session Tree shortcuts: Shift+L (label) & Shift+T (timestamps)
    // when search query is empty so normal uppercase typing in search still works.
    if (this.query.length === 0 && (data === "L" || matchesKey(data, "alt+l"))) {
      const node = this.filtered[this.list.selected];
      if (node) {
        this.labelEditing = true;
        this.labelDraft = node.entry.label ?? "";
        this.tui.requestRender();
      }
      return;
    }
    if (this.query.length === 0 && (data === "T" || matchesKey(data, "alt+t"))) {
      this.showTimestamps = !this.showTimestamps;
      this.tui.requestRender();
      return;
    }
    // Option+←/→ (Alt+Left/Right): jump between branch points.
    if (matchesKey(data, "alt+left")) {
      this.jumpToBranch(-1);
      this.tui.requestRender();
      return;
    }
    if (matchesKey(data, "alt+right")) {
      this.jumpToBranch(1);
      this.tui.requestRender();
      return;
    }
    if (matchesKey(data, "home")) {
      if (this.filtered.length > 0) {
        this.list.select(0, this.filtered.length, this.lastBodyHeight);
        this.previewScroll = 0;
        this.tui.requestRender();
      }
      return;
    }
    if (matchesKey(data, "end")) {
      if (this.filtered.length > 0) {
        this.list.select(this.filtered.length - 1, this.filtered.length, this.lastBodyHeight);
        this.previewScroll = 0;
        this.tui.requestRender();
      }
      return;
    }
    // Direct filter chords matching Rust SessionTree (Ctrl+D/T/U/L/A & Ctrl+O cycle).
    if (matchesKey(data, "ctrl+shift+o") || matchesKey(data, "shift+tab")) {
      const idx = (FILTER_CYCLE.indexOf(this.filter) - 1 + FILTER_CYCLE.length) % FILTER_CYCLE.length;
      this.filter = FILTER_CYCLE[idx]!;
      this.recomputeFilter(true);
      this.tui.requestRender();
      return;
    }
    if (matchesKey(data, "ctrl+o") || matchesKey(data, "tab")) {
      const idx = (FILTER_CYCLE.indexOf(this.filter) + 1) % FILTER_CYCLE.length;
      this.filter = FILTER_CYCLE[idx]!;
      this.recomputeFilter(true);
      this.tui.requestRender();
      return;
    }
    if (matchesKey(data, "ctrl+d")) {
      this.filter = "default";
      this.recomputeFilter(true);
      this.tui.requestRender();
      return;
    }
    if (matchesKey(data, "ctrl+t")) {
      this.filter = "no-tools";
      this.recomputeFilter(true);
      this.tui.requestRender();
      return;
    }
    if (matchesKey(data, "ctrl+u")) {
      this.filter = "user-only";
      this.recomputeFilter(true);
      this.tui.requestRender();
      return;
    }
    if (matchesKey(data, "ctrl+l")) {
      this.filter = "labeled";
      this.recomputeFilter(true);
      this.tui.requestRender();
      return;
    }
    if (matchesKey(data, "ctrl+a")) {
      this.filter = "all";
      this.recomputeFilter(true);
      this.tui.requestRender();
      return;
    }
    if (matchesKey(data, "up") || matchesKey(data, "ctrl+p")) {
      if (this.list.move(-1, this.filtered.length, this.lastBodyHeight)) this.previewScroll = 0;
      this.tui.requestRender();
      return;
    }
    if (matchesKey(data, "down") || matchesKey(data, "ctrl+n")) {
      if (this.list.move(1, this.filtered.length, this.lastBodyHeight)) this.previewScroll = 0;
      this.tui.requestRender();
      return;
    }
    if (matchesKey(data, "pageUp") || matchesKey(data, "left")) {
      if (this.list.page(-1, this.filtered.length, this.lastBodyHeight)) this.previewScroll = 0;
      this.tui.requestRender();
      return;
    }
    if (matchesKey(data, "pageDown") || matchesKey(data, "right")) {
      if (this.list.page(1, this.filtered.length, this.lastBodyHeight)) this.previewScroll = 0;
      this.tui.requestRender();
      return;
    }
    if (matchesKey(data, "backspace")) {
      if (this.query.length > 0) {
        this.query = this.query.slice(0, -1);
        this.recomputeFilter(true);
        this.tui.requestRender();
      }
      return;
    }
    if (matchesKey(data, "ctrl+w")) {
      this.query = "";
      this.recomputeFilter(true);
      this.tui.requestRender();
      return;
    }

    if (data.length > 0 && !data.startsWith("\x1b")) {
      const printable = [...data].filter((ch) => ch >= " " && ch !== "\x7f").join("");
      if (printable) {
        this.query += printable;
        this.recomputeFilter(true);
        this.tui.requestRender();
      }
    }
  }
}

export function createSessionTreeTui(
  tui: { requestRender: () => void },
  theme: TuiTheme,
  options: SessionTreeTuiOptions,
  done: (result: SessionTreeActionResult | undefined) => void,
): Component {
  return new SessionTreeComponent(tui, theme, options, done);
}
