/**
 * Session JSONL tree parser and DFS flattener for the TS `/tree` overlay.
 */

import fs from "node:fs";

/** Matches Rust `SessionTreeFilter` (`views/session_tree.rs`). */
export type TreeFilterMode = "default" | "no-tools" | "user-only" | "labeled" | "all";

export interface ToolCallInfo {
  name: string;
  detail?: string;
  /** Short list-friendly summary (e.g. task_name or stripped cd prefix). */
  label?: string;
}

export interface SessionTreeEntry {
  id: string;
  parentId: string | null;
  kind: "user" | "assistant" | "tool" | "branch" | "system";
  roleLabel: string;
  timestamp: string;
  summary: string;
  fullText: string;
  label?: string;
  /** Tool names invoked in an assistant turn (empty/undefined for other entries). */
  toolCalls?: string[];
  /** Structured tool calls with extracted command/path/pattern details. */
  toolCallDetails?: ToolCallInfo[];
  /** True when an assistant entry contains only tool calls and no prose text. */
  isToolOnly?: boolean;
  /** True when a toolResult entry represents a failed tool call. */
  isError?: boolean;
  /** Line count for tool result output previews. */
  lineCount?: number;
}

export interface FlattenedTreeNode {
  entry: SessionTreeEntry;
  depth: number;
  prefix: string;
  isOnActivePath: boolean;
  isLeaf: boolean;
  /** True when this node forks into 2+ children or is itself a sibling of a fork. */
  isBranchPoint: boolean;
  /** Number of direct child entries in the tree. */
  childCount: number;
  /** 1-based user turn number for `kind === "user"` entries. */
  turnIndex?: number;
  searchText: string;
}

function compactPath(p: string): string {
  const homeCompact = p.replace(/^\/Users\/[^/]+/, "~");
  const parts = homeCompact.split("/").filter(Boolean);
  if (parts.length <= 3) return homeCompact;
  return `…/${parts.slice(-2).join("/")}`;
}

function compactBashCommand(cmd: string): string {
  const stripped = cmd.replace(/^cd\s+(?:'[^']*'|"[^"]*"|\S+)\s*(?:&&|;)\s*/, "").trim();
  return (stripped || cmd).replace(/\/Users\/[^/\s]+/g, "~");
}

function summarizeToolArgs(name: string, args: unknown): { detail?: string; label?: string } {
  if (!args || typeof args !== "object") return {};
  const rec = args as Record<string, unknown>;
  const pick = (...keys: string[]): string | undefined => {
    for (const k of keys) {
      const v = rec[k];
      if (typeof v === "string" && v.trim()) {
        return v.replace(/\s+/g, " ").trim();
      }
    }
    return undefined;
  };
  const lower = name.toLowerCase();
  if (lower === "bash" || lower === "shell" || lower === "exec" || lower === "run_command") {
    const cmd = pick("command", "cmd", "script");
    const taskName = pick("task_name", "description", "intent");
    if (!cmd && !taskName) return {};
    return {
      detail: cmd ?? taskName,
      label: taskName ?? (cmd ? compactBashCommand(cmd) : undefined),
    };
  }
  if (lower === "read" || lower === "write" || lower === "edit" || lower === "file_edit") {
    const p = pick("path", "file_path", "filePath", "target");
    return p ? { detail: p, label: compactPath(p) } : {};
  }
  if (lower === "grep" || lower === "search" || lower === "search_text" || lower === "rg") {
    const q = pick("pattern", "query", "text");
    return q ? { detail: q, label: q } : {};
  }
  if (lower === "glob" || lower === "find" || lower === "tree_dir") {
    const g = pick("glob", "pattern", "path");
    return g ? { detail: g, label: g } : {};
  }
  if (lower === "todo" && Array.isArray(rec.todos)) {
    const items = rec.todos.filter((t): t is { content?: string; status?: string } => Boolean(t && typeof t === "object"));
    const active = items.find((t) => t.status === "in_progress") ?? items[0];
    const text = active?.content?.replace(/\s+/g, " ").trim();
    const summary = text ? `${items.length} todos · ${text}` : `${items.length} todos`;
    return { detail: summary, label: summary };
  }
  if (lower === "get_task_output" && Array.isArray(rec.task_ids)) {
    const ids = rec.task_ids.filter((id): id is string => typeof id === "string" && id.trim().length > 0);
    if (ids.length > 0) {
      const summary = ids.join(", ");
      return { detail: summary, label: summary };
    }
  }
  if (lower === "ask_user_question" && Array.isArray(rec.questions)) {
    const first = rec.questions.find((q): q is { header?: string; question?: string } => Boolean(q && typeof q === "object"));
    const qText = (first?.header || first?.question || "").replace(/\s+/g, " ").trim();
    if (qText) return { detail: qText, label: qText };
  }
  if (lower === "session_rename") {
    const nm = pick("name", "title");
    return nm ? { detail: nm, label: nm } : {};
  }
  const fallback = pick("command", "cmd", "path", "file_path", "query", "pattern", "url", "title", "name");
  return fallback ? { detail: fallback, label: fallback } : {};
}

function formatToolCallLine(call: ToolCallInfo): string {
  if (!call.detail) return `[tool: ${call.name}]`;
  const lower = call.name.toLowerCase();
  if (lower === "bash" || lower === "shell" || lower === "exec" || lower === "run_command") {
    return `$ ${call.detail}`;
  }
  return `${call.name}: ${call.detail}`;
}

function extractMessageParts(content: unknown): {
  prose: string;
  toolCalls: string[];
  toolCallDetails: ToolCallInfo[];
  fullText: string;
} {
  if (typeof content === "string") {
    const trimmed = content.trim();
    return { prose: trimmed, toolCalls: [], toolCallDetails: [], fullText: trimmed };
  }
  if (!Array.isArray(content)) {
    return { prose: "", toolCalls: [], toolCallDetails: [], fullText: "" };
  }
  const proseParts: string[] = [];
  const toolCalls: string[] = [];
  const toolCallDetails: ToolCallInfo[] = [];
  const allParts: string[] = [];
  for (const block of content) {
    if (!block || typeof block !== "object") continue;
    const rec = block as { type?: string; text?: string; name?: string; arguments?: unknown; input?: unknown };
    if (rec.type === "text" && typeof rec.text === "string" && rec.text.trim()) {
      const t = rec.text.trim();
      proseParts.push(t);
      allParts.push(t);
    } else if (rec.type === "toolCall" && rec.name) {
      const { detail, label } = summarizeToolArgs(rec.name, rec.arguments ?? rec.input);
      const info: ToolCallInfo = {
        name: rec.name,
        ...(detail ? { detail } : {}),
        ...(label ? { label } : {}),
      };
      toolCalls.push(rec.name);
      toolCallDetails.push(info);
      allParts.push(formatToolCallLine(info));
    }
  }
  return {
    prose: proseParts.join("\n").trim(),
    toolCalls,
    toolCallDetails,
    fullText: allParts.join("\n").trim(),
  };
}

function formatTimeShort(ts?: string): string {
  if (!ts) return "";
  const d = new Date(ts);
  if (Number.isNaN(d.getTime())) return ts.slice(0, 16);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

const treeParseCache = new Map<
  string,
  { mtimeMs: number; size: number; result: { entries: SessionTreeEntry[]; leafId: string | null } }
>();

/** Parse a Pi session JSONL file into structured entries + labels + active leaf ID. */
export function parseSessionTreeJsonl(
  jsonlPath: string,
  explicitLeafId?: string,
): { entries: SessionTreeEntry[]; leafId: string | null } {
  if (!jsonlPath || !fs.existsSync(jsonlPath)) {
    return { entries: [], leafId: null };
  }
  const cacheKey = `${jsonlPath}\0${explicitLeafId ?? ""}`;
  let stat: fs.Stats | undefined;
  try {
    stat = fs.statSync(jsonlPath);
    const cached = treeParseCache.get(cacheKey);
    if (cached && cached.mtimeMs === stat.mtimeMs && cached.size === stat.size) {
      return cached.result;
    }
  } catch {
    return { entries: [], leafId: null };
  }

  let raw = "";
  try {
    raw = fs.readFileSync(jsonlPath, "utf8");
  } catch {
    return { entries: [], leafId: null };
  }

  const labels = new Map<string, string>();
  const entries: SessionTreeEntry[] = [];
  let lastEntryId: string | null = null;

  for (const line of raw.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (!trimmed) continue;
    let obj: Record<string, unknown>;
    try {
      obj = JSON.parse(trimmed) as Record<string, unknown>;
    } catch {
      continue;
    }

    const type = String(obj.type ?? "");
    if (type === "session") continue;

    if (type === "label") {
      const targetId = typeof obj.targetId === "string" ? obj.targetId : "";
      const label = typeof obj.label === "string" ? obj.label.trim() : "";
      if (targetId) {
        if (label) labels.set(targetId, label);
        else labels.delete(targetId);
      }
      continue;
    }

    const id = typeof obj.id === "string" ? obj.id : "";
    if (!id) continue;
    lastEntryId = id;
    const parentId = typeof obj.parentId === "string" ? obj.parentId : null;
    const timestamp = formatTimeShort(typeof obj.timestamp === "string" ? obj.timestamp : "");

    if (type === "message" && obj.message && typeof obj.message === "object") {
      const msg = obj.message as { role?: string; content?: unknown; toolName?: string; isError?: boolean };
      const role = String(msg.role ?? "");
      const parts = extractMessageParts(msg.content);
      const fullText = parts.fullText;
      const firstLine = (parts.prose || fullText).replace(/\s+/g, " ").trim();

      if (role === "user") {
        entries.push({
          id,
          parentId,
          kind: "user",
          roleLabel: "You",
          timestamp,
          summary: firstLine || "(empty user message)",
          fullText: fullText || "(empty user message)",
        });
      } else if (role === "assistant") {
        const isToolOnly = !parts.prose && parts.toolCalls.length > 0;
        const toolList = parts.toolCalls.length > 0 ? parts.toolCalls : undefined;
        const toolCallDetails = parts.toolCallDetails.length > 0 ? parts.toolCallDetails : undefined;
        const firstTool = toolCallDetails?.[0];
        const toolLabel = firstTool?.label ?? firstTool?.detail;
        const summary = parts.prose
          ? parts.prose.replace(/\s+/g, " ").trim()
          : isToolOnly
            ? toolLabel
              ? `${firstTool!.name} · ${toolLabel}`
              : parts.toolCalls.join(" · ")
            : "(assistant turn)";
        entries.push({
          id,
          parentId,
          kind: "assistant",
          roleLabel: "Agent",
          timestamp,
          summary,
          fullText: fullText || "(assistant turn)",
          toolCalls: toolList,
          toolCallDetails,
          isToolOnly,
        });
      } else if (role === "toolResult" || role === "tool") {
        const toolName = msg.toolName || "tool";
        const isError = msg.isError === true;
        const resultText = fullText || `[${toolName}] result`;
        const lineCount = resultText.split(/\r?\n/).length;
        entries.push({
          id,
          parentId,
          kind: "tool",
          roleLabel: toolName,
          timestamp,
          // Tool output is full text (often code); keep the list label a short status.
          summary: isError ? "error" : "result",
          fullText: resultText,
          isError,
          lineCount,
        });
      } else {
        entries.push({
          id,
          parentId,
          kind: "system",
          roleLabel: role || "msg",
          timestamp,
          summary: firstLine || `(${role || "message"})`,
          fullText: fullText || `(${role || "message"})`,
        });
      }
    } else if (type === "branch_summary" || type === "compaction") {
      const summaryText = typeof obj.summary === "string" ? obj.summary.trim() : "";
      entries.push({
        id,
        parentId,
        kind: "branch",
        roleLabel: type === "compaction" ? "Compact" : "Branch",
        timestamp,
        summary: summaryText.replace(/\s+/g, " ") || `[${type}]`,
        fullText: summaryText || `[${type}]`,
      });
    } else if (type === "custom_message") {
      const customType = typeof obj.customType === "string" ? obj.customType.trim() : "notice";
      const content = typeof obj.content === "string" ? obj.content.trim() : "";
      entries.push({
        id,
        parentId,
        kind: "system",
        roleLabel: customType,
        timestamp,
        summary: content.replace(/\s+/g, " ") || `[${customType}]`,
        fullText: content || `[${customType}]`,
      });
    } else {
      entries.push({
        id,
        parentId,
        kind: "system",
        roleLabel: type || "entry",
        timestamp,
        summary: `[${type || "entry"}]`,
        fullText: JSON.stringify(obj, null, 2),
      });
    }
  }

  for (const e of entries) {
    const lbl = labels.get(e.id);
    if (lbl) e.label = lbl;
  }

  const result = { entries, leafId: explicitLeafId || lastEntryId };
  if (stat) {
    if (treeParseCache.size >= 2) treeParseCache.clear();
    treeParseCache.set(cacheKey, { mtimeMs: stat.mtimeMs, size: stat.size, result });
  }
  return result;
}

/** Build a DFS-ordered, box-drawn flattened tree ready for display & filtering. */
export function buildFlattenedSessionTree(
  entries: readonly SessionTreeEntry[],
  leafId: string | null,
): FlattenedTreeNode[] {
  const byId = new Map<string, SessionTreeEntry>();
  const children = new Map<string | null, SessionTreeEntry[]>();
  for (const e of entries) {
    byId.set(e.id, e);
  }
  for (const e of entries) {
    const pKey = e.parentId && byId.has(e.parentId) ? e.parentId : null;
    const list = children.get(pKey) ?? [];
    list.push(e);
    children.set(pKey, list);
  }

  // Trace active root -> leaf path.
  const activePath = new Set<string>();
  let cur = leafId;
  while (cur && byId.has(cur) && !activePath.has(cur)) {
    activePath.add(cur);
    cur = byId.get(cur)!.parentId;
  }

  const out: FlattenedTreeNode[] = [];
  let userTurnCounter = 0;
  const visit = (parentId: string | null, depth: number, ancestorGuides: string[]) => {
    const kids = children.get(parentId) ?? [];
    const isFork = parentId !== null && kids.length > 1;
    for (let i = 0; i < kids.length; i++) {
      const entry = kids[i]!;
      const isLast = i === kids.length - 1;
      const entryKids = children.get(entry.id) ?? [];
      // Linear single-child chains stay at the same indent level instead of
      // forming a diagonal staircase; only fork points add branch connectors
      // and increase depth (matching upstream pi-main Session Tree).
      const branch = isFork ? (isLast ? "└─ " : "├─ ") : "";
      const prefix = `${ancestorGuides.join("")}${branch}`;
      const isOnActivePath = activePath.has(entry.id);
      const isLeaf = entry.id === leafId;
      const isBranchPoint = isFork || entryKids.length > 1;
      const turnIndex = entry.kind === "user" ? ++userTurnCounter : undefined;
      out.push({
        entry,
        depth,
        prefix,
        isOnActivePath,
        isLeaf,
        isBranchPoint,
        childCount: entryKids.length,
        turnIndex,
        searchText: `${entry.id} ${entry.roleLabel} ${entry.label ?? ""} ${entry.summary} ${entry.fullText}`.toLowerCase(),
      });
      const nextDepth = isFork ? depth + 1 : depth;
      const nextGuides = isFork
        ? [...ancestorGuides, isLast ? "   " : "│  "]
        : ancestorGuides;
      visit(entry.id, nextDepth, nextGuides);
    }
  };

  visit(null, 0, []);
  return out;
}

export function filterTreeNodes(
  nodes: readonly FlattenedTreeNode[],
  mode: TreeFilterMode,
  query: string,
): FlattenedTreeNode[] {
  const scoped = nodes.filter((n) => {
    if (mode === "all") return true;
    if (mode === "labeled") return Boolean(n.entry.label);
    if (mode === "user-only") return n.entry.kind === "user";
    if (mode === "no-tools") {
      return n.entry.kind !== "tool" && n.entry.kind !== "system";
    }
    // "default": turn-centric branch view (hide raw tool results and unlabeled
    // linear tool-only assistant stubs so conversation turns stay readable).
    if (n.entry.kind === "system" || n.entry.kind === "tool") return false;
    if (n.entry.kind === "assistant" && n.entry.isToolOnly) {
      return Boolean(n.entry.label) || n.isLeaf || n.childCount > 1;
    }
    return true;
  });

  const terms = query
    .trim()
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean);
  if (terms.length === 0) return scoped;
  return scoped.filter((n) => terms.every((t) => n.searchText.includes(t)));
}
