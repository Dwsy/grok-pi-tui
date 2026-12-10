use serde::{Deserialize, Serialize};
use xai_grok_config::DisplayRefreshSettings;

fn default_true() -> bool {
    true
}

fn default_pi_eval() -> String {
    "v1".to_string()
}

fn default_pi_eval_v2_language() -> String {
    "js".to_string()
}

fn default_pi_eval_v2_display_mode() -> String {
    "effects".to_string()
}
use xai_grok_status_line::StatusLineConfig;

/// Streaming presentation mode for agent thinking blocks while a turn is active.
/// Persisted as `[ui].thinking_stream_mode`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ThinkingStreamMode {
    /// Multi-line truncated preview while streaming; shrinks when folded.
    Inline,
    /// Render live streaming thinking on a single row (`Thinking… <latest line>`).
    SingleLineTicker,
    /// Default: keep scrollback height locked after a thinking block collapses during an active turn
    /// so subsequent tool calls fill the reserved tail space without bouncing the viewport.
    #[default]
    HeightHold,
}

impl ThinkingStreamMode {
    pub fn from_canonical(value: &str) -> Option<Self> {
        match value {
            "inline" => Some(Self::Inline),
            "single_line" => Some(Self::SingleLineTicker),
            "height_hold" => Some(Self::HeightHold),
            _ => None,
        }
    }

    pub fn as_canonical(self) -> &'static str {
        match self {
            Self::Inline => "inline",
            Self::SingleLineTicker => "single_line",
            Self::HeightHold => "height_hold",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Inline => "Inline preview",
            Self::SingleLineTicker => "Single-line ticker",
            Self::HeightHold => "Height hold",
        }
    }
}

/// Mouse policy for native tool-call cards; Enter keeps its native viewer action.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ToolCardClickAction {
    #[default]
    Select,
    Toggle,
    OpenViewer,
}

impl ToolCardClickAction {
    pub fn from_canonical(value: &str) -> Option<Self> {
        match value {
            "select" => Some(Self::Select),
            "toggle" => Some(Self::Toggle),
            "open_viewer" => Some(Self::OpenViewer),
            _ => None,
        }
    }

    pub fn as_canonical(self) -> &'static str {
        match self {
            Self::Select => "select",
            Self::Toggle => "toggle",
            Self::OpenViewer => "open_viewer",
        }
    }
}

/// Trackpad feedback for pointer landings on timeline ticks (macOS only).
/// `Strong` is a historical setting with the same feedback as `Medium`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimelineHapticStrength {
    Off,
    Light,
    #[default]
    Medium,
    Strong,
}

impl TimelineHapticStrength {
    pub fn from_canonical(value: &str) -> Option<Self> {
        match value {
            "off" => Some(Self::Off),
            "light" => Some(Self::Light),
            "medium" => Some(Self::Medium),
            "strong" => Some(Self::Strong),
            _ => None,
        }
    }

    pub fn as_canonical(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Light => "light",
            Self::Medium => "medium",
            Self::Strong => "strong",
        }
    }
}

/// How much detail tool calls show in the scrollback.
///
/// One enum drives the three transcript behaviours that used to be separate
/// knobs (`collapsed_edit_blocks`, `group_tool_verbs`, and the shell output
/// preview): edit rendering, shell rendering, and which tool runs fold.
/// Persisted as `[ui] tool_call_density` and switched with `/density`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ToolCallDensity {
    /// Edits with diffs and shells with output.
    Detailed,
    /// Edits with diffs and compact shells.
    CompactShells,
    /// Compact edits and compact shells, not grouped.
    CompactUngrouped,
    /// Compact grouped edits and shells.
    CompactGrouped,
    /// Compact grouped tool calls (the default).
    #[default]
    CompactAllGrouped,
}

impl ToolCallDensity {
    /// Every level, most detailed first (the `/settings` and `/density` order).
    pub const ALL: [Self; 5] = [
        Self::Detailed,
        Self::CompactShells,
        Self::CompactUngrouped,
        Self::CompactGrouped,
        Self::CompactAllGrouped,
    ];

    /// Canonical persisted value (`[ui] tool_call_density`).
    pub fn as_canonical(self) -> &'static str {
        match self {
            Self::Detailed => "detailed",
            Self::CompactShells => "compact-shells",
            Self::CompactUngrouped => "compact-ungrouped",
            Self::CompactGrouped => "compact-grouped",
            Self::CompactAllGrouped => "compact-all-grouped",
        }
    }

    /// Picker label shown in `/settings` and `/density`.
    pub fn label(self) -> &'static str {
        match self {
            Self::Detailed => "Detailed",
            Self::CompactShells => "Diff focus",
            Self::CompactUngrouped => "Balanced",
            Self::CompactGrouped => "Grouped",
            Self::CompactAllGrouped => "Compact",
        }
    }

    /// One-line description shown beside the label.
    pub fn choice_description(self) -> &'static str {
        match self {
            Self::Detailed => "Edits with diffs and shells with output",
            Self::CompactShells => "Edits with diffs and compact shells",
            Self::CompactUngrouped => "Compact edits and compact shells, not grouped",
            Self::CompactGrouped => "Compact grouped edits and shells",
            Self::CompactAllGrouped => "Compact grouped tool calls",
        }
    }

    /// Parse a label, canonical value, or legacy alias (`verbose`, `minimal`).
    /// Accepts any case, surrounding whitespace, and `_`/space separators.
    pub fn parse(value: &str) -> Option<Self> {
        let normalized = value.trim().to_ascii_lowercase().replace(['_', ' '], "-");
        match normalized.as_str() {
            "detailed" | "verbose" => Some(Self::Detailed),
            "compact-shells" | "diff-focus" => Some(Self::CompactShells),
            "compact-ungrouped" | "balanced" => Some(Self::CompactUngrouped),
            "compact-grouped" | "grouped" => Some(Self::CompactGrouped),
            "compact-all-grouped" | "compact" | "minimal" => Some(Self::CompactAllGrouped),
            _ => None,
        }
    }

    /// Edits render as a collapsed one-line `+N/-M` row (expand for the diff).
    pub fn edits_collapsed(self) -> bool {
        !matches!(self, Self::Detailed | Self::CompactShells)
    }

    /// Shell commands render as one-line rows without their output preview.
    pub fn shells_collapsed(self) -> bool {
        !matches!(self, Self::Detailed)
    }

    /// Edits and shell commands fold into their own runs (each family separately).
    pub fn groups_action_runs(self) -> bool {
        matches!(self, Self::CompactGrouped | Self::CompactAllGrouped)
    }

    /// Every run of tool calls folds into one row, regardless of family.
    pub fn groups_all_tool_runs(self) -> bool {
        matches!(self, Self::CompactAllGrouped)
    }

    /// Migrate a pre-density config to the closest level.
    ///
    /// Mirrors the upstream rule: a collapsed-edit config lands on Balanced;
    /// any other legacy value (`collapsed_edit_blocks = false`,
    /// `group_tool_verbs = false`) lands on Diff focus, which groups least.
    /// `None` everywhere means there was no legacy config at all, so the new
    /// default applies.
    pub fn from_legacy(
        collapsed_edit_blocks: Option<bool>,
        group_tool_verbs: Option<bool>,
    ) -> Self {
        if collapsed_edit_blocks == Some(true) {
            return Self::CompactUngrouped;
        }
        if collapsed_edit_blocks.is_some() || group_tool_verbs.is_some() {
            return Self::CompactShells;
        }
        Self::default()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub max_thoughts_width: u16,
    /// Pi built-in tool preferences for the grok-pi external profile. The
    /// default preserves Pi's own default tool set; F2 writes this as a group.
    #[serde(default, skip_serializing_if = "PiBuiltinTools::is_default")]
    pub pi_builtin_tools: PiBuiltinTools,
    /// Enable grok-pi's enhanced Bash bridge. This is separate from
    /// `pi_builtin_tools.bash`: disabling it restores stock Pi Bash behavior
    /// while leaving Eval runtime injection independent.
    /// Default on; takes effect for new grok-pi sessions only.
    #[serde(default = "default_true")]
    pub pi_bash: bool,
    /// Format Bash commands and Eval code for display in detail/popup views.
    /// Display-only; executed inputs remain unchanged.
    /// Default off; F2 can enable without restart.
    #[serde(default)]
    pub pi_bash_command_format: bool,
    /// Show hover popups with expanded Write/Edit details from collapsed tool rows.
    /// Default on; display-only and live-applied.
    #[serde(default = "default_true")]
    pub write_edit_hover_popups: bool,
    /// Select the Eval bridge generation independently of `pi_bash`.
    /// `v1` keeps the legacy Python + JavaScript runtime; `v2` uses the host-RPC runtime.
    /// Default v1; takes effect for new grok-pi sessions only.
    #[serde(default = "default_pi_eval")]
    pub pi_eval: String,
    /// Select Eval v2 languages: `js`, `py`, or `all`.
    /// Default `js` preserves the pre-selector v2 behavior.
    #[serde(default = "default_pi_eval_v2_language")]
    pub pi_eval_v2_language: String,
    /// Select Eval v2 presentation: `effects` hides orchestration source while
    /// `legacy` keeps the source/result card. Display-only and live-applied.
    #[serde(default = "default_pi_eval_v2_display_mode")]
    pub pi_eval_v2_display_mode: String,
    /// Force Eval Bridge v2 and allow only the Eval tool in the Pi registry.
    /// This is a restart-required grok-pi isolation mode; it does not mutate
    /// the stored `pi_eval` or per-tool preferences underneath it.
    #[serde(default)]
    pub pi_eval_v2_only: bool,
    /// Enable a private loopback MCP endpoint over the live Eval v2-only runtime.
    /// Takes effect at process start, and requires pi_eval_v2_only.
    #[serde(default)]
    pub pi_eval_mcp: bool,
    /// Run Pi Bash commands through the embedded OMP shell host (`grok-pi-shell-host`)
    /// with structured execution trace. Explicit `PI_GROK_BASH_BACKEND` env overrides.
    /// Takes effect on the next grok-pi session.
    #[serde(default)]
    pub pi_omp_shell: bool,
    /// Use Pi Session Manager for external Pi `/resume`: SQLite catalog,
    /// Ctrl+F full-text search, and message preview. Requires PSM running.
    /// Disabled by default; off → Pi JSONL list only (no PSM SQLite paths).
    #[serde(default)]
    pub psm_resume_index: bool,
    /// Track write/edit preimages and allow file-only rollback from SessionTree.
    /// Default off; takes effect for new grok-pi sessions only.
    #[serde(default)]
    pub pi_tree_file_rollback: bool,
    /// Skip the "Summarize branch?" prompt when navigating the session tree.
    /// When true, Enter navigates immediately without summarization.
    #[serde(default)]
    pub pi_tree_skip_summary_prompt: bool,
    /// Report authoritative Pi lifecycle and session state to Herdr.
    /// Default on; the bridge is inert outside Herdr. Takes effect for new sessions.
    #[serde(default = "default_true")]
    pub pi_herdr: bool,
    /// Render the text Pi extensions set via `ctx.ui.setWorkingMessage()` in the
    /// turn status row, replacing `Thinking` / `ToolRunning` / `WritingToolCall`
    /// / `Waiting` labels. Permission prompts, plan approval, cancellation, and
    /// `Responding` always keep their native labels.
    /// Display-only and live-applied; default off preserves native activity.
    #[serde(default)]
    pub pi_working_message: bool,
    /// Enable the built-in Pi child-session subagent bridge.
    /// Default on; takes effect for new grok-pi sessions only.
    #[serde(default = "default_true")]
    pub pi_subagents: bool,
    /// Enable optional Subagents V2 team tools (`spawn_team`, stable agent
    /// paths, peer messaging) on top of Pi subagents.
    /// Default on; takes effect for new grok-pi sessions only.
    #[serde(default = "default_true")]
    pub pi_subagents_v2: bool,
    /// Enable upstream-compatible Rhai workflows in grok-pi (xai-workflow + Pi spawn).
    /// Default off; takes effect for new grok-pi sessions only.
    #[serde(default)]
    pub pi_workflows: bool,
    /// Enable grok-pi's built-in structured `todo` tool and native TodoPane projection.
    /// Default on; takes effect for new grok-pi sessions only.
    #[serde(default = "default_true")]
    pub pi_todo: bool,
    /// Select the todo extension V2 runtime (cross-version migration from V1).
    /// Default off = V1; takes effect for new grok-pi sessions only.
    #[serde(default)]
    pub pi_todo_v2: bool,
    /// Enable Grok-style `/goal` loop for grok-pi (GoalHost + update_goal).
    /// Default off; takes effect for new grok-pi sessions only.
    #[serde(default)]
    pub pi_goal: bool,
    /// Enable Grok-style `/loop` scheduled recurring prompts for grok-pi.
    /// Default off; takes effect for new grok-pi sessions only.
    #[serde(default)]
    pub pi_loop: bool,
    /// Enable native Q&A (`ask_user_question` → Grok QuestionView) in grok-pi.
    /// Default off; takes effect for new grok-pi sessions only.
    #[serde(default)]
    pub pi_ask_user_question: bool,
    /// Notify the desktop when native Q&A arrives while grok-pi is unfocused.
    /// Default on; applies immediately.
    #[serde(default = "default_true")]
    pub pi_ask_user_question_notifications: bool,
    /// Enable native `/btw` side questions for grok-pi (Pi extension + x.ai/btw).
    /// Default off; takes effect for new grok-pi sessions only.
    #[serde(default)]
    pub pi_btw: bool,
    /// Teach the agent to write `[[Done]]` status pills, which the Pager draws as coloured chips.
    /// Default on; takes effect for new grok-pi sessions only.
    #[serde(default = "default_true")]
    pub pi_emphasis: bool,
    /// Show pi-cache-graph views (1/2/3/s/e) inside the Context modal.
    /// Default on for grok-pi; F2 can disable without restart.
    #[serde(default = "default_true")]
    pub pi_cache_graph: bool,
    /// Load the bundled grok-pi configuration skill so the agent can answer
    /// questions about grok-pi settings, F2 toggles, and config files.
    /// Default on; takes effect for new grok-pi sessions only.
    #[serde(default = "default_true")]
    pub pi_config_skill: bool,
    /// Render grok-pi user prompts with the agent markdown renderer (no
    /// collapse). Default on; F2 can disable to restore classic collapsible
    /// plain-text prompts. Applies immediately.
    #[serde(default = "default_true")]
    pub pi_user_markdown: bool,
    /// Include hidden (dotfile) entries in plain `@` file search by default,
    /// aligning with pi-main's fd `--hidden` behavior: dotfiles are listed while
    /// ignore rules stay active. `@!` additionally reveals gitignored project
    /// files, but dependency/package stores such as `.git` and `node_modules`
    /// remain hard-excluded. Default on; applies live to the current @ walker.
    #[serde(default = "default_true")]
    pub pi_at_search_hidden: bool,
    /// Keep previous agent tabs alive when `/new` starts a fresh session.
    /// Default off: `/new` fully replaces the current session (old agent tabs
    /// are dropped). When on, `/new` preserves old agents so the dashboard can
    /// switch back to them (Pi re-loads their session on demand). Applies
    /// immediately — no restart required.
    #[serde(default)]
    pub pi_keep_multi_agent: bool,
    /// Show `raw_input` args on Other/generic tool cards when expanded.
    /// Default off; F2 can enable without restart. Not fabric-only.
    #[serde(default)]
    pub show_other_tool_args: bool,
    /// Default file-list layout in `/review-*` modal: tree (cwd-relative,
    /// compact Java packages) vs flat basenames. Default off; `t` in modal
    /// toggles and persists via F2 `review_file_tree`.
    #[serde(default)]
    pub review_file_tree: bool,
    /// Include session `read` tool ops in `/review-*` file list. Default off;
    /// `r` in modal toggles and persists via F2 `review_include_reads`.
    #[serde(default)]
    pub review_include_reads: bool,
    /// Render custom Pi plugin tools using their Pi TUI `renderCall`/`renderResult`
    /// components on Enter instead of the generic JSON block viewer. Default off;
    /// built-in adapted tools (read, edit, write, bash, etc.) always keep our viewer.
    #[serde(default)]
    pub pi_custom_tool_renderer: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    /// Model ID to use for the secondary agent when forking.
    /// Defaults to the main default model (from default_models.json).
    pub fork_secondary_model: String,
    /// Optional model for display-only session recap (`/recap` + auto away recap).
    /// Empty string = fall through to slot 2/3 or the active session model.
    /// Written by F2 settings.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub recap_model: String,
    /// Recap fallback model slot 2 (tried after `recap_model`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub recap_model_2: String,
    /// Recap fallback model slot 3 (tried after `recap_model_2`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub recap_model_3: String,
    /// Optional model for native `/btw` side questions (slot 1).
    /// Empty = fall through to slot 2/3 or the active session model.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub btw_model: String,
    /// `/btw` fallback model slot 2.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub btw_model_2: String,
    /// `/btw` fallback model slot 3.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub btw_model_3: String,
    /// Auto session-recap when returning from away. `None` = on (default).
    /// Manual `/recap` still follows agent capability (`sessionRecap`); this only
    /// gates the automatic return-from-away path. Written by F2 settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_recap: Option<bool>,
    /// Allow recap generation to include an optional Markdown Mermaid diagram.
    /// `None` = off (default). Written by F2 settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recap_mermaid: Option<bool>,
    /// Show OSC 9;4 progress indicators in the terminal tab bar.
    /// `None` = off (default). Written by F2 settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress_bar: Option<bool>,
    /// Show the experimental Remote TUI footer below its projected frame.
    /// `None` = off (default). Written by F2 settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_tui_footer: Option<bool>,
    /// Read by `util::config`, declared here for `serde_ignored`.
    #[serde(default)]
    pub yolo: bool,
    /// UI theme alias. Read by `util::config`, declared here for `serde_ignored`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_theme: Option<String>,
    /// Read by pager, declared here for `serde_ignored`.
    #[serde(default)]
    pub compact_mode: bool,
    /// Read by pager, declared here for `serde_ignored`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub simple_mode: Option<bool>,
    /// Read by `load_permission_mode()`. Declared for `serde_ignored`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission_mode: Option<String>,
    /// Legacy name for `permission_mode`. Declared for `serde_ignored`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval_mode: Option<String>,
    /// Which permission option the cursor preselects on the first permission prompt of a session. One of `allow_once`,
    /// `allow_always`, or `reject`. After the first prompt, the cursor sticks to the user's last-used option kind. When
    /// unset, the first prompt preselects the "Always allow on all sessions" (enable-always-approve) row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_selected_permission: Option<String>,
    /// Written by the pager's appearance persist module.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_timestamps: Option<bool>,
    /// Timeline sidebar (per-turn tick rail in place of the scrollbar).
    /// `None` means off (client default; opt-in). Written by the pager's settings modal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_timeline: Option<bool>,
    /// Snap a just-sent prompt to the viewport top. `None` means on (default).
    /// Written by the pager's settings modal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_flip_on_send: Option<bool>,
    /// Ask before rewinding conversation history. `None` means on (default).
    /// Written by the pager's settings modal / rewind "Yes, and don't ask again".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirm_before_rewind: Option<bool>,
    /// Theme to use when the OS is in dark mode. Written by the pager's theme persist module.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_dark_theme: Option<String>,
    /// Theme to use when the OS is in light mode. Written by the pager's theme persist module.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_light_theme: Option<String>,
    /// Mouse-wheel and trackpad scroll speed multiplier (1 to 100).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll_speed: Option<u8>,
    /// Force scroll input classification (`auto` | `wheel` | `trackpad`).
    /// Written by the pager's settings modal; unset defaults to `auto`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll_mode: Option<String>,
    /// Invert vertical scroll direction ("natural" scrolling).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invert_scroll: Option<bool>,
    /// Lines per scroll tick, applied to BOTH wheel and trackpad pricing (1 to 10).
    /// Unset keeps the per-terminal scroll profile's values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll_lines: Option<u8>,
    /// Vim-style scrollback navigation (hjkl, gg/G, /).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vim_mode: Option<bool>,
    /// How ` ```mermaid ` code blocks are rendered (`auto` | `on` | `off`).
    /// Written by the pager's settings modal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub render_mermaid: Option<String>,
    /// Hunk-tracker mode the pager advertises to the agent (`agent_only` | `all_dirty` | `off`).
    /// Written by the pager's settings modal; read at connect time (CLI `--hunk-tracker-mode` / `GROK_HUNK_TRACKER` override it).
    /// Unset defaults to `off`, which disables hunk tracking entirely.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hunk_tracker_mode: Option<String>,
    /// Voice capture chord behavior: `toggle` or `hold` (hold-to-talk; needs a Kitty-protocol terminal, else falls back to toggle).
    /// Written by the settings modal; unset defaults to `hold`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_capture_mode: Option<String>,
    /// Speech-to-text language preference for voice dictation. A Grok STT catalog code (`en`, `es`, `ja`, …; see xAI STT
    /// supported languages) or `auto` (system locale, resolved at connect). Written by the settings modal; unset leaves
    /// `[voice].language` / default `en`. When set, overrides `[voice].language` for the session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_stt_language: Option<String>,
    /// Whether the Ctrl+Space / F8 voice-dictation shortcut is active.
    /// Written by the settings modal; unset defaults to `true` (shortcut on).
    /// When `false` the chord is ignored; `/voice` still starts dictation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_keybind_enabled: Option<bool>,
    /// When `true`, registers `Ctrl+R` (while scrollback is focused) to toggle terminal mouse reporting (mouse capture). That
    /// hands selection back to the terminal for native click-drag copy/paste. Opt-in only; unset/false leaves mouse reporting
    /// always on with no toggle shortcut. The prompt keeps `Ctrl+R` for history search; focus scrollback (Esc/Tab) first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mouse_reporting_toggle: Option<bool>,
    /// Key required to cancel a running turn: `esc` (default) or `ctrl_c`.
    /// Written by the F2 settings modal and applied live by the pager.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancel_turn_key: Option<String>,
    /// When cancelling a parent turn with running subagents: `always_stop` stops them without prompting, `always_continue` leaves them running.
    /// Unset/`ask` shows the cancel-turn picker.
    /// Written by the pager when the user picks "Always stop" / "Always continue".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancel_subagents_on_turn_cancel: Option<String>,
    /// User knob for the `remember_tool_approvals` gate: per-tool "Always allow …" prompt options (resolver default: on).
    /// Written by the settings modal; requirements/env/managed/remote settings also feed the gate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remember_tool_approvals: Option<bool>,
    /// In-app drag selection highlight: `flash` | `hold` (legacy bool accepted).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_keep_text_selection"
    )]
    pub keep_text_selection: Option<String>,
    /// Legacy TTL ms; only `Some(0)` counts when `keep_text_selection` is unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection_highlight_duration_ms: Option<u64>,
    /// Show agent thinking/reasoning blocks in the TUI scrollback.
    /// `None` means on (client default). Written by the pager's settings modal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_thinking_blocks: Option<bool>,
    /// Keep thinking blocks folded instead of streaming their body while the
    /// agent is still thinking. `None` means off (client default): thinking
    /// streams its last lines until the turn ends. Written by the pager's F2
    /// settings modal and applied live.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collapse_thinking_blocks: Option<bool>,
    /// Streaming presentation mode for thinking blocks (`inline` | `single_line` | `height_hold`).
    /// `None` defaults to `inline`. Written by the pager's F2 settings modal and applied live.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_stream_mode: Option<String>,
    /// Show tool calls normally hidden by dedicated task and status surfaces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_status_tool_calls: Option<bool>,
    /// Color the normal prompt border according to the selected thinking/
    /// reasoning effort. `None` = on (client default). Written by the pager's
    /// F2 settings modal and applied live.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_border_colors: Option<bool>,
    /// Tool-call detail level shared by edit rendering, shell rendering, and
    /// run folding: `detailed` | `compact-shells` | `compact-ungrouped` |
    /// `compact-grouped` | `compact-all-grouped`. Written by `/density` and the
    /// settings modal. Unset derives the level from the legacy
    /// [`Self::collapsed_edit_blocks`] / [`Self::group_tool_verbs`] keys.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_density: Option<String>,
    /// Legacy pre-density knob: fold runs of consecutive read/search/list tool calls.
    /// Read only as a [`ToolCallDensity`] migration input; no longer written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_tool_verbs: Option<bool>,
    /// Legacy pre-density knob: collapse Edit rows to a one-line `+N/-M` summary.
    /// Read only as a [`ToolCallDensity`] migration input; no longer written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collapsed_edit_blocks: Option<bool>,
    /// Show complete Code Mode scripts, nested calls, and output by default instead of the truncated preview.
    /// `None` means off (client default). Written by the pager's F2 settings modal and applied live.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codemode_expanded_by_default: Option<bool>,
    /// Scope toggled by Ctrl+O in a grok-pi session: `write_edit` (default)
    /// expands write and edit output; `all_tools` expands every tool output.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ctrl_o_tool_expansion: Option<String>,
    /// Tool-card click action: select (default), toggle, or open_viewer (same as Enter).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_card_click_action: Option<String>,
    /// Trackpad feedback when the pointer moves onto a new timeline tick:
    /// `off` | `light` | `medium` (default) | `strong`.
    /// macOS only; other platforms never pulse. Written by the pager's settings
    /// modal and applied live.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeline_haptics: Option<String>,
    /// Header content for grok-pi Bash/run tool cards:
    /// `command_only` | `task_name` (default) | `task_name_and_command`.
    /// Written by the pager's F2 settings modal and applied live.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pi_bash_run_display: Option<String>,
    /// Next-prompt suggestions (tab autocomplete ghost text) after each turn.
    /// `None` means on (client default).
    /// Written by the pager's settings modal; the `GROK_PROMPT_SUGGESTIONS` env var overrides at runtime.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_suggestions: Option<bool>,
    /// Startup cursor style: `None` (default) inherits the terminal's own style.
    /// `Some(true)` forces the legacy blinking block, `Some(false)` a steady block.
    /// Config-file-only knob (no /settings row).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor_blink: Option<bool>,
    /// `"fullscreen"` | `"minimal"`; unset uses the product default, fullscreen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_mode: Option<String>,
    /// Skip the startup welcome screen and open an empty session directly.
    /// `None` means off (client default; the welcome screen stays). Written by
    /// the pager's settings modal. Restart required: the landing view is picked
    /// once at startup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip_welcome: Option<bool>,
    /// Retired hidden opt-in for terminal-like double/triple-click word/line selection. Superseded by `keep_text_selection =
    /// "word_select"`. Still read only when `keep_text_selection` is unset; Settings clears this on write. `"word_select"` |
    /// unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub double_click_action: Option<String>,
    /// Per-tip contextual-hint opt-outs (`[ui.contextual_hints]`).
    /// Each `None` inherits the remote/default (on); `Some` is a user-explicit choice that beats the remote tier.
    /// Skipped on the wire when untouched so the section only appears once a user toggles a tip.
    #[serde(default, skip_serializing_if = "ContextualHints::is_default")]
    pub contextual_hints: ContextualHints,
    /// Combine consecutive queued follow-ups into one turn. `None` means off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub combine_queued_prompts: Option<bool>,
    /// Mid-turn follow-up routing: `"queue"` (default) or `"steer"`. `None` behaves as queue.
    /// Steer promotes server-queued follow-ups as interjections at the next tool or model safe point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_up_behavior: Option<String>,
    /// Display-refresh probe and auto-cadence (`[ui.display_refresh]`).
    /// Per-field `None` inherits remote/default; skipped when untouched.
    #[serde(default, skip_serializing_if = "DisplayRefreshSettings::is_default")]
    pub display_refresh: DisplayRefreshSettings,
    /// `[ui.status_line]`. Disabled by default.
    #[serde(default, skip_serializing_if = "status_line_should_not_be_saved")]
    pub status_line: StatusLineConfig,
}

fn status_line_should_not_be_saved(status_line: &StatusLineConfig) -> bool {
    status_line.is_default() || status_line.problem().is_some()
}

/// User-config opt-outs for the per-tip contextual hints, serialized as `[ui.contextual_hints]`.
/// Per-field `None` means "inherit remote/default"; `Some(bool)` is a user-explicit choice (needed so the resolver can let it beat the remote tier).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextualHints {
    /// Undo tip (Ctrl+Z after a substantial draft wipe).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undo: Option<bool>,
    /// Plan-mode nudge (typing a planning keyword).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_mode: Option<bool>,
    /// Clipboard-image input tip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_input: Option<bool>,
    /// Send-now tip after queuing a mid-turn follow-up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_now: Option<bool>,
    /// Small-screen tip (`/compact-mode` hint on smallish terminals).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub small_screen: Option<bool>,
    /// Word-select tip after double-clicking scrollback while Text selection is still fold/nav (`flash` / `hold`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub word_select: Option<bool>,
    /// Export/copy tip after three nearby drag-copies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export_copy: Option<bool>,
    /// SSH wrap session-load tip (recommend `grok wrap ssh` when the session runs over SSH without an OSC 52 sink).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ssh_wrap: Option<bool>,
}

impl ContextualHints {
    /// True when no tip has a user-explicit value (all inherit).
    /// Lets the section stay absent from `config.toml` until the user toggles a tip.
    pub fn is_default(&self) -> bool {
        self.undo.is_none()
            && self.plan_mode.is_none()
            && self.image_input.is_none()
            && self.send_now.is_none()
            && self.small_screen.is_none()
            && self.word_select.is_none()
            && self.export_copy.is_none()
            && self.ssh_wrap.is_none()
    }
}

const DEFAULT_MAX_THOUGHTS_WIDTH: u16 = 120;

/// Per-tool grok-pi preferences. These are applied by the bundled Pi
/// extension at session startup, not by the Pager itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PiBuiltinTools {
    pub read: bool,
    pub bash: bool,
    pub powershell: bool,
    pub edit: bool,
    pub write: bool,
    pub grep: bool,
    pub find: bool,
    pub ls: bool,
    pub eval: bool,
    /// Pi's `codemode` tool. Registered by a built-in *extension* rather than
    /// the built-in tool registry, so grok-pi must also pass
    /// `--extension builtin:codemode` before this name can be activated.
    pub codemode: bool,
}

impl PiBuiltinTools {
    pub fn is_default(&self) -> bool {
        self.read
            && self.bash
            && self.powershell == cfg!(windows)
            && self.edit
            && self.write
            && !self.grep
            && !self.find
            && !self.ls
            && !self.eval
            && !self.codemode
    }
}

impl Default for PiBuiltinTools {
    fn default() -> Self {
        Self {
            read: true,
            bash: true,
            powershell: cfg!(windows),
            edit: true,
            write: true,
            grep: false,
            find: false,
            ls: false,
            eval: false,
            codemode: false,
        }
    }
}

fn deserialize_keep_text_selection<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Bool(bool),
        Str(String),
    }

    Ok(
        Option::<Raw>::deserialize(deserializer)?.map(|raw| match raw {
            Raw::Bool(true) => "hold".to_string(),
            Raw::Bool(false) => "flash".to_string(),
            Raw::Str(s) => s,
        }),
    )
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            max_thoughts_width: DEFAULT_MAX_THOUGHTS_WIDTH,
            pi_builtin_tools: PiBuiltinTools::default(),
            pi_bash: true,
            pi_bash_command_format: false,
            write_edit_hover_popups: true,
            pi_eval: default_pi_eval(),
            pi_eval_v2_language: default_pi_eval_v2_language(),
            pi_eval_v2_display_mode: default_pi_eval_v2_display_mode(),
            pi_eval_v2_only: false,
            pi_eval_mcp: false,
            pi_omp_shell: false,
            psm_resume_index: false,
            pi_tree_file_rollback: false,
            pi_tree_skip_summary_prompt: false,
            pi_herdr: true,
            pi_working_message: false,
            pi_subagents: true,
            pi_subagents_v2: true,
            pi_workflows: false,
            pi_todo: true,
            pi_todo_v2: false,
            pi_goal: false,
            pi_loop: false,
            pi_ask_user_question: false,
            pi_ask_user_question_notifications: true,
            pi_btw: false,
            pi_emphasis: true,
            pi_cache_graph: true,
            pi_config_skill: true,
            pi_user_markdown: true,
            pi_at_search_hidden: true,
            pi_keep_multi_agent: false,
            show_other_tool_args: true,
            review_file_tree: false,
            review_include_reads: false,
            pi_custom_tool_renderer: false,
            theme: None,
            fork_secondary_model: xai_grok_models::default_model().to_string(),
            recap_model: String::new(),
            recap_model_2: String::new(),
            recap_model_3: String::new(),
            btw_model: String::new(),
            btw_model_2: String::new(),
            btw_model_3: String::new(),
            session_recap: None,
            recap_mermaid: None,
            progress_bar: None,
            remote_tui_footer: None,
            yolo: false,
            ui_theme: None,
            compact_mode: false,
            simple_mode: None,
            permission_mode: None,
            approval_mode: None,
            default_selected_permission: None,
            show_timestamps: None,
            show_timeline: None,
            page_flip_on_send: None,
            confirm_before_rewind: None,
            auto_dark_theme: None,
            auto_light_theme: None,
            scroll_speed: None,
            scroll_mode: None,
            invert_scroll: None,
            scroll_lines: None,
            vim_mode: None,
            render_mermaid: None,
            hunk_tracker_mode: None,
            voice_capture_mode: None,
            voice_stt_language: None,
            voice_keybind_enabled: None,
            mouse_reporting_toggle: None,
            remember_tool_approvals: None,
            cancel_turn_key: None,
            cancel_subagents_on_turn_cancel: None,
            keep_text_selection: None,
            selection_highlight_duration_ms: None,
            show_thinking_blocks: None,
            collapse_thinking_blocks: None,
            thinking_stream_mode: None,
            show_status_tool_calls: None,
            thinking_border_colors: None,
            tool_call_density: None,
            group_tool_verbs: None,
            collapsed_edit_blocks: None,
            codemode_expanded_by_default: None,
            ctrl_o_tool_expansion: None,
            tool_card_click_action: None,
            timeline_haptics: None,
            pi_bash_run_display: None,
            prompt_suggestions: None,
            cursor_blink: None,
            screen_mode: None,
            skip_welcome: None,
            double_click_action: None,
            contextual_hints: ContextualHints::default(),
            combine_queued_prompts: None,
            follow_up_behavior: None,
            display_refresh: DisplayRefreshSettings::default(),
            status_line: StatusLineConfig::default(),
        }
    }
}

impl UiConfig {
    /// The single source of truth for the timeline-sidebar default (opt-in). TODO: migrate the other boolean UI settings
    /// (show_timestamps, simple_mode, show_thinking_blocks, …) to the same const and resolver pattern. They currently
    /// duplicate their default literal across cache.rs / config.rs / defs.rs / setters.rs / registry.rs.
    pub const SHOW_TIMELINE_DEFAULT: bool = false;

    /// Resolved timeline-sidebar setting: the configured value, or [`Self::SHOW_TIMELINE_DEFAULT`] when unset.
    /// The one place the default is applied: every layer (cache, appearance config, settings modal) reads through here so they cannot drift.
    pub fn show_timeline_enabled(&self) -> bool {
        self.show_timeline.unwrap_or(Self::SHOW_TIMELINE_DEFAULT)
    }

    /// Default for [`Self::page_flip_on_send`] when unset.
    pub const PAGE_FLIP_ON_SEND_DEFAULT: bool = true;

    pub fn page_flip_on_send_enabled(&self) -> bool {
        self.page_flip_on_send
            .unwrap_or(Self::PAGE_FLIP_ON_SEND_DEFAULT)
    }

    /// Default for [`Self::confirm_before_rewind`] when unset.
    pub const CONFIRM_BEFORE_REWIND_DEFAULT: bool = true;

    /// Default for [`Self::skip_welcome`] when unset: the welcome screen stays.
    pub const SKIP_WELCOME_DEFAULT: bool = false;

    /// Whether a plain start skips the welcome screen and opens an empty session.
    /// The one place the default is applied, so the startup path and the settings
    /// modal cannot drift.
    pub fn skip_welcome_enabled(&self) -> bool {
        self.skip_welcome.unwrap_or(Self::SKIP_WELCOME_DEFAULT)
    }

    pub fn confirm_before_rewind_enabled(&self) -> bool {
        self.confirm_before_rewind
            .unwrap_or(Self::CONFIRM_BEFORE_REWIND_DEFAULT)
    }

    /// Canonical default for `[ui].follow_up_behavior`.
    pub const FOLLOW_UP_BEHAVIOR_DEFAULT: &'static str = "queue";

    /// Resolved follow-up behavior: `"queue"` or `"steer"`.
    /// Unknown values fall back to queue.
    pub fn follow_up_behavior(&self) -> &'static str {
        match self.follow_up_behavior.as_deref() {
            Some("steer") => "steer",
            _ => Self::FOLLOW_UP_BEHAVIOR_DEFAULT,
        }
    }

    /// True when mid-turn follow-ups should promote as interjections (Steer).
    pub fn follow_up_steer_enabled(&self) -> bool {
        self.follow_up_behavior() == "steer"
    }

    pub const CANCEL_TURN_KEY_DEFAULT: &'static str = "esc";

    /// Resolved running-turn cancellation key. Unknown values fall back to Esc.
    pub fn cancel_turn_key(&self) -> &'static str {
        match self.cancel_turn_key.as_deref() {
            Some("ctrl_c") => "ctrl_c",
            _ => Self::CANCEL_TURN_KEY_DEFAULT,
        }
    }

    /// True when the highlight should not dismiss on a timer (`hold` / `word_select`, or legacy duration 0).
    pub fn keep_text_selection_enabled(&self) -> bool {
        if let Some(ref s) = self.keep_text_selection {
            return s == "hold" || s == "word_select";
        }
        matches!(self.selection_highlight_duration_ms, Some(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The leniency lives in `StatusLineConfig`'s own `Deserialize`.
    /// This pins that the real `[ui]` table gets it, and that `skip_serializing_if` keeps a section we misread out of a save that merges per key.
    #[test]
    fn one_typo_in_the_status_line_cannot_fail_the_rest_of_the_ui_table() {
        let ui: UiConfig = serde_json::from_str(
            r#"{"theme": "kanagawa", "status_line": {"type": "builtin", "items": "cwd"}}"#,
        )
        .expect("[ui] must survive whatever the status line says");

        assert_eq!(ui.theme.as_deref(), Some("kanagawa"));
        assert!(ui.status_line.problem().is_some());

        let saved = serde_json::to_value(&ui).expect("[ui] serializes");
        assert_eq!(saved["theme"], "kanagawa");
        assert!(
            saved.get("status_line").is_none(),
            "a section we misread must not be written back over"
        );
    }

    /// A settings write merges per key, so a section the parse could not read in full must stay out of it.
    #[test]
    fn only_a_status_line_we_read_in_full_is_written_back() {
        for json in [
            r#"{"status_line": {"type": "enabled"}}"#,
            // A type this build removed reads like any other unknown one.
            r#"{"status_line": {"type": "static", "text": "hi"}}"#,
            r#"{"status_line": {"type": "builtin", "items": "cwd"}}"#,
            r#"{"status_line": "builtin"}"#,
            r#"{"status_line": {"padding": 2}}"#,
            "{}",
        ] {
            let ui: UiConfig = serde_json::from_str(json).expect("[ui] survives it");
            let saved = serde_json::to_value(&ui).expect("[ui] serializes");
            assert!(saved.get("status_line").is_none(), "{json}");
        }

        // An unknown key is preserved by the merge, so the section still persists
        // `off` is a spelling of `disabled`, so it is a choice that was read rather than a value that was not, and it saves as the canonical name
        for json in [
            r#"{"status_line": {"type": "command", "command": "x"}}"#,
            r#"{"status_line": {"type": "off"}}"#,
        ] {
            let ui: UiConfig = serde_json::from_str(json).expect("[ui] survives it");
            let saved = serde_json::to_value(&ui).expect("[ui] serializes");
            assert!(saved.get("status_line").is_some(), "{json}");
        }
    }

    #[test]
    fn herdr_integration_defaults_on_but_accepts_explicit_off() {
        assert!(UiConfig::default().pi_herdr);
        let missing: UiConfig = serde_json::from_str("{}").expect("missing setting");
        assert!(missing.pi_herdr);
        let disabled: UiConfig =
            serde_json::from_str(r#"{"pi_herdr":false}"#).expect("explicit opt-out");
        assert!(!disabled.pi_herdr);
    }

    #[test]
    fn page_flip_on_send_defaults_on() {
        assert!(UiConfig::default().page_flip_on_send_enabled());
        let off = UiConfig {
            page_flip_on_send: Some(false),
            ..Default::default()
        };
        assert!(!off.page_flip_on_send_enabled());
    }

    #[test]
    fn confirm_before_rewind_defaults_on() {
        assert!(UiConfig::default().confirm_before_rewind_enabled());
        let off = UiConfig {
            confirm_before_rewind: Some(false),
            ..Default::default()
        };
        assert!(!off.confirm_before_rewind_enabled());
    }

    #[test]
    fn cancel_turn_key_defaults_to_esc_and_accepts_ctrl_c() {
        let default = UiConfig::default();
        assert_eq!(default.cancel_turn_key(), "esc");

        let ctrl_c = UiConfig {
            cancel_turn_key: Some("ctrl_c".into()),
            ..Default::default()
        };
        assert_eq!(ctrl_c.cancel_turn_key(), "ctrl_c");

        let unknown = UiConfig {
            cancel_turn_key: Some("other".into()),
            ..Default::default()
        };
        assert_eq!(unknown.cancel_turn_key(), "esc");
    }

    #[test]
    fn keep_text_selection_enabled_precedence() {
        let mut ui = UiConfig::default();
        assert!(!ui.keep_text_selection_enabled());

        ui.selection_highlight_duration_ms = Some(0);
        assert!(ui.keep_text_selection_enabled());

        ui.selection_highlight_duration_ms = Some(150);
        assert!(!ui.keep_text_selection_enabled());

        ui.selection_highlight_duration_ms = Some(0);
        ui.keep_text_selection = Some("flash".into());
        assert!(!ui.keep_text_selection_enabled());

        ui.keep_text_selection = Some("hold".into());
        ui.selection_highlight_duration_ms = Some(999);
        assert!(ui.keep_text_selection_enabled());

        ui.keep_text_selection = Some("hold".into());
        ui.selection_highlight_duration_ms = None;
        assert!(ui.keep_text_selection_enabled());

        // `word_select` implies hold (persistent highlight).
        ui.keep_text_selection = Some("word_select".into());
        ui.selection_highlight_duration_ms = None;
        assert!(ui.keep_text_selection_enabled());
    }

    #[test]
    fn keep_text_selection_deserializes_legacy_bool_and_string() {
        let from_true: UiConfig = serde_json::from_str(r#"{"keep_text_selection": true}"#).unwrap();
        assert_eq!(from_true.keep_text_selection.as_deref(), Some("hold"));

        let from_false: UiConfig =
            serde_json::from_str(r#"{"keep_text_selection": false}"#).unwrap();
        assert_eq!(from_false.keep_text_selection.as_deref(), Some("flash"));

        let from_hold: UiConfig =
            serde_json::from_str(r#"{"keep_text_selection": "hold"}"#).unwrap();
        assert_eq!(from_hold.keep_text_selection.as_deref(), Some("hold"));

        let from_flash: UiConfig =
            serde_json::from_str(r#"{"keep_text_selection": "flash"}"#).unwrap();
        assert_eq!(from_flash.keep_text_selection.as_deref(), Some("flash"));
    }

    #[test]
    fn display_refresh_nested_deserialize() {
        let ui: UiConfig = serde_json::from_str(
            r#"{"display_refresh": {"auto_cadence_enabled": true, "floor_ms": 7, "probe_enabled": false}}"#,
        )
        .unwrap();
        assert_eq!(ui.display_refresh.auto_cadence_enabled, Some(true));
        assert_eq!(ui.display_refresh.floor_ms, Some(7));
        assert_eq!(ui.display_refresh.probe_enabled, Some(false));
        assert!(!ui.display_refresh.is_default());
    }

    #[test]
    fn display_refresh_default_is_skipped_shape() {
        assert!(DisplayRefreshSettings::default().is_default());
        let ui = UiConfig::default();
        assert!(ui.display_refresh.is_default());
    }
}
