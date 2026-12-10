//! Thread-local caches for the pager's UI settings.
//!
//! Every render frame reads these, so they must be cheaper than re-loading `config.toml`.
//! Call [`prime`] at startup so the first frame never hits disk; as a safety net, the first read lazily seeds from `load_effective_config()`.
//!
//! Disk writes live in `xai_grok_shell::util::config::set_<field>()`; this module only caches in memory.
//!
//! The default consts are hardcoded because `Cell::new` needs a `const` value; tests assert they match `UiConfig::default()`.
//!
//! Thread-local `Cell<bool>` is safe because the TUI renders and dispatches on a single thread; multi-thread use would need `AtomicBool`. The grok-pi-only side-by-side preference uses an `AtomicBool` so external settings dispatch and render reads share one value.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};

pub use xai_grok_shared::ui_config::ThinkingStreamMode;
pub use xai_grok_shared::ui_config::TimelineHapticStrength;
pub use xai_grok_shared::ui_config::ToolCallDensity;
pub use xai_grok_shared::ui_config::ToolCardClickAction;
use xai_grok_shared::ui_config::UiConfig;

use super::execute_header_content::ExecuteHeaderContent;
use super::follow_up_behavior::FollowUpBehavior;
use super::render_mermaid::RenderMermaid;
use super::scroll_mode::ScrollMode;
use super::text_selection::TextSelection;

// -- Defaults (asserted in tests to match UiConfig::default()) --------------

const COMPACT_DEFAULT: bool = false;
const TIMESTAMPS_DEFAULT: bool = true;
/// Aliased rather than hardcoded so [`UiConfig::SHOW_TIMELINE_DEFAULT`] stays the single source of truth.
const TIMELINE_DEFAULT: bool = UiConfig::SHOW_TIMELINE_DEFAULT;
const PAGE_FLIP_ON_SEND_DEFAULT: bool = UiConfig::PAGE_FLIP_ON_SEND_DEFAULT;
const SKIP_WELCOME_DEFAULT: bool = UiConfig::SKIP_WELCOME_DEFAULT;
/// Rollout flag.
const COMBINE_QUEUED_PROMPTS_DEFAULT: bool = false;
const FOLLOW_UP_BEHAVIOR_DEFAULT: FollowUpBehavior = FollowUpBehavior::Queue;
const SIMPLE_MODE_DEFAULT: bool = true;
/// This matches the previous on-disk default.
const VIM_MODE_DEFAULT: bool = false;
/// Eval v2 defaults to effects-first presentation.
const PI_EVAL_V2_EFFECTS_FIRST_DEFAULT: bool = true;
/// PSM resume index + full-text/preview (defaults OFF; opt-in).
const PSM_RESUME_INDEX_DEFAULT: bool = false;
const SHOW_THINKING_BLOCKS_DEFAULT: bool = true;
/// Thinking blocks keep streaming their body until the turn ends (client default).
const COLLAPSE_THINKING_BLOCKS_DEFAULT: bool = false;
/// Prompt border follows the selected thinking/reasoning effort by default.
const THINKING_BORDER_COLORS_DEFAULT: bool = true;
const GROUP_TOOL_VERBS_DEFAULT: bool = true;
/// Hover popups for collapsed Write/Edit details default ON.
const WRITE_EDIT_HOVER_POPUPS_DEFAULT: bool = true;
/// Rollout flag; while it is off, edit blocks render as the legacy expanded diffs.
const COLLAPSED_EDIT_BLOCKS_DEFAULT: bool = false;
/// Code Mode cards keep their truncated preview unless the user opts into full expansion.
const CODEMODE_EXPANDED_BY_DEFAULT_DEFAULT: bool = false;
/// grok-pi user prompts use the agent markdown renderer by default.
const PI_USER_MARKDOWN_DEFAULT: bool = true;
/// "Prompt suggestions" is the ghost text Tab autocompletes.
const PROMPT_SUGGESTIONS_DEFAULT: bool = true;
const KEEP_TEXT_SELECTION_DEFAULT: TextSelection = TextSelection::Flash;
/// This matches the legacy `[ui].scroll_speed` default.
const SCROLL_SPEED_DEFAULT: u8 = 50;
const SCROLL_SPEED_MIN: u8 = 1;
const SCROLL_SPEED_MAX: u8 = 100;
const SCROLL_MODE_DEFAULT: ScrollMode = ScrollMode::Auto;
const INVERT_SCROLL_DEFAULT: bool = false;
/// Sentinel for "never configured": the per-terminal profile keeps its own lines-per-tick.
const SCROLL_LINES_UNSET: u8 = 0;
const SCROLL_LINES_MIN: u8 = 1;
const SCROLL_LINES_MAX: u8 = 10;

// -- Compact mode ------------------------------------------------------------

thread_local! {
    static COMPACT_CURRENT: Cell<bool> = const { Cell::new(COMPACT_DEFAULT) };
    static COMPACT_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read cached `compact_mode`, seeding from disk on first call.
pub fn load() -> bool {
    COMPACT_LOADED.with(|loaded| {
        if !loaded.get() {
            COMPACT_CURRENT.with(|c| {
                c.set(load_bool_from_effective_config(
                    "compact_mode",
                    COMPACT_DEFAULT,
                ))
            });
            loaded.set(true);
        }
    });
    COMPACT_CURRENT.with(|c| c.get())
}

/// Replace cached `compact_mode` (optimistic update or rollback).
pub fn set(enabled: bool) {
    COMPACT_CURRENT.with(|c| c.set(enabled));
    COMPACT_LOADED.with(|l| l.set(true));
}

// -- Timestamps --------------------------------------------------------------

thread_local! {
    static TIMESTAMPS_CURRENT: Cell<bool> = const { Cell::new(TIMESTAMPS_DEFAULT) };
    static TIMESTAMPS_LOADED: Cell<bool> = const { Cell::new(false) };
}

pub fn load_timestamps() -> bool {
    TIMESTAMPS_LOADED.with(|loaded| {
        if !loaded.get() {
            TIMESTAMPS_CURRENT.with(|c| {
                c.set(load_bool_from_effective_config(
                    "show_timestamps",
                    TIMESTAMPS_DEFAULT,
                ))
            });
            loaded.set(true);
        }
    });
    TIMESTAMPS_CURRENT.with(|c| c.get())
}

pub fn set_timestamps(enabled: bool) {
    TIMESTAMPS_CURRENT.with(|c| c.set(enabled));
    TIMESTAMPS_LOADED.with(|l| l.set(true));
}

// -- Timeline sidebar ----------------------------------------------------------

thread_local! {
    static TIMELINE_CURRENT: Cell<bool> = const { Cell::new(TIMELINE_DEFAULT) };
    static TIMELINE_LOADED: Cell<bool> = const { Cell::new(false) };
}

pub fn load_show_timeline() -> bool {
    TIMELINE_LOADED.with(|loaded| {
        if !loaded.get() {
            TIMELINE_CURRENT.with(|c| {
                c.set(load_bool_from_effective_config(
                    "show_timeline",
                    TIMELINE_DEFAULT,
                ))
            });
            loaded.set(true);
        }
    });
    TIMELINE_CURRENT.with(|c| c.get())
}

pub fn set_show_timeline(enabled: bool) {
    TIMELINE_CURRENT.with(|c| c.set(enabled));
    TIMELINE_LOADED.with(|l| l.set(true));
}

// -- Page-flip on send ---------------------------------------------------------

thread_local! {
    static PAGE_FLIP_ON_SEND_CURRENT: Cell<bool> = const { Cell::new(PAGE_FLIP_ON_SEND_DEFAULT) };
    static PAGE_FLIP_ON_SEND_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Cached `page_flip_on_send`, seeding from `[ui]` on first call.
pub fn load_page_flip_on_send() -> bool {
    PAGE_FLIP_ON_SEND_LOADED.with(|loaded| {
        if !loaded.get() {
            PAGE_FLIP_ON_SEND_CURRENT.with(|c| {
                c.set(load_bool_from_effective_config(
                    "page_flip_on_send",
                    PAGE_FLIP_ON_SEND_DEFAULT,
                ))
            });
            loaded.set(true);
        }
    });
    PAGE_FLIP_ON_SEND_CURRENT.with(|c| c.get())
}

pub fn set_page_flip_on_send(enabled: bool) {
    PAGE_FLIP_ON_SEND_CURRENT.with(|c| c.set(enabled));
    PAGE_FLIP_ON_SEND_LOADED.with(|l| l.set(true));
}

// -- Skip welcome --------------------------------------------------------------

thread_local! {
    static SKIP_WELCOME_CURRENT: Cell<bool> = const { Cell::new(SKIP_WELCOME_DEFAULT) };
    static SKIP_WELCOME_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Cached `skip_welcome`, seeding from `[ui]` on first call.
pub fn load_skip_welcome() -> bool {
    SKIP_WELCOME_LOADED.with(|loaded| {
        if !loaded.get() {
            SKIP_WELCOME_CURRENT.with(|c| {
                c.set(load_bool_from_effective_config(
                    "skip_welcome",
                    SKIP_WELCOME_DEFAULT,
                ))
            });
            loaded.set(true);
        }
    });
    SKIP_WELCOME_CURRENT.with(|c| c.get())
}

pub fn set_skip_welcome(enabled: bool) {
    SKIP_WELCOME_CURRENT.with(|c| c.set(enabled));
    SKIP_WELCOME_LOADED.with(|l| l.set(true));
}

// -- Combine queued prompts ---------------------------------------------------

thread_local! {
    static COMBINE_QUEUED_PROMPTS_CURRENT: Cell<bool> =
        const { Cell::new(COMBINE_QUEUED_PROMPTS_DEFAULT) };
    static COMBINE_QUEUED_PROMPTS_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Cached `combine_queued_prompts`, seeding from `[ui]` on first call.
pub fn load_combine_queued_prompts() -> bool {
    COMBINE_QUEUED_PROMPTS_LOADED.with(|loaded| {
        if !loaded.get() {
            COMBINE_QUEUED_PROMPTS_CURRENT.with(|c| {
                c.set(load_bool_from_effective_config(
                    "combine_queued_prompts",
                    COMBINE_QUEUED_PROMPTS_DEFAULT,
                ))
            });
            loaded.set(true);
        }
    });
    COMBINE_QUEUED_PROMPTS_CURRENT.with(|c| c.get())
}

pub fn set_combine_queued_prompts(enabled: bool) {
    COMBINE_QUEUED_PROMPTS_CURRENT.with(|c| c.set(enabled));
    COMBINE_QUEUED_PROMPTS_LOADED.with(|l| l.set(true));
}

thread_local! {
    static FOLLOW_UP_BEHAVIOR_CURRENT: Cell<FollowUpBehavior> =
        const { Cell::new(FOLLOW_UP_BEHAVIOR_DEFAULT) };
    static FOLLOW_UP_BEHAVIOR_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read cached `follow_up_behavior`, seeding from disk on first call.
pub fn load_follow_up_behavior() -> FollowUpBehavior {
    FOLLOW_UP_BEHAVIOR_LOADED.with(|loaded| {
        if !loaded.get() {
            let value = load_str_from_effective_config("follow_up_behavior")
                .as_deref()
                .and_then(FollowUpBehavior::from_canonical)
                .unwrap_or(FOLLOW_UP_BEHAVIOR_DEFAULT);
            FOLLOW_UP_BEHAVIOR_CURRENT.with(|c| c.set(value));
            loaded.set(true);
        }
    });
    FOLLOW_UP_BEHAVIOR_CURRENT.with(|c| c.get())
}

/// True when follow-ups interject into the running turn (`Steer`) instead of queueing.
pub fn load_follow_up_steer() -> bool {
    load_follow_up_behavior().is_steer()
}

/// Replace cached `follow_up_behavior`.
pub fn set_follow_up_behavior(value: FollowUpBehavior) {
    FOLLOW_UP_BEHAVIOR_CURRENT.with(|c| c.set(value));
    FOLLOW_UP_BEHAVIOR_LOADED.with(|l| l.set(true));
}

// -- Simple mode --------------------------------------------------------------

thread_local! {
    static SIMPLE_MODE_CURRENT: Cell<bool> = const { Cell::new(SIMPLE_MODE_DEFAULT) };
    static SIMPLE_MODE_LOADED: Cell<bool> = const { Cell::new(false) };
}

pub fn load_simple_mode() -> bool {
    SIMPLE_MODE_LOADED.with(|loaded| {
        if !loaded.get() {
            SIMPLE_MODE_CURRENT.with(|c| {
                c.set(load_bool_from_effective_config(
                    "simple_mode",
                    SIMPLE_MODE_DEFAULT,
                ))
            });
            loaded.set(true);
        }
    });
    SIMPLE_MODE_CURRENT.with(|c| c.get())
}

pub fn set_simple_mode(enabled: bool) {
    SIMPLE_MODE_CURRENT.with(|c| c.set(enabled));
    SIMPLE_MODE_LOADED.with(|l| l.set(true));
}

// -- Vim mode (scrollback) ---------------------------------------------------

thread_local! {
    static VIM_MODE_CURRENT: Cell<bool> = const { Cell::new(VIM_MODE_DEFAULT) };
    static VIM_MODE_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Ephemeral process-wide source of truth; no Effect writes it back. First read seeds from `[ui].vim_mode`.
pub fn load_vim_mode() -> bool {
    VIM_MODE_LOADED.with(|loaded| {
        if !loaded.get() {
            VIM_MODE_CURRENT.with(|c| {
                c.set(load_bool_from_effective_config(
                    "vim_mode",
                    VIM_MODE_DEFAULT,
                ))
            });
            loaded.set(true);
        }
    });
    VIM_MODE_CURRENT.with(|c| c.get())
}

/// Replace cached `vim_mode`.
pub fn set_vim_mode(enabled: bool) {
    VIM_MODE_CURRENT.with(|c| c.set(enabled));
    VIM_MODE_LOADED.with(|l| l.set(true));
}

// -- Eval v2 presentation ----------------------------------------------------

thread_local! {
    static PI_EVAL_V2_EFFECTS_FIRST_CURRENT: Cell<bool> =
        const { Cell::new(PI_EVAL_V2_EFFECTS_FIRST_DEFAULT) };
    static PI_EVAL_V2_EFFECTS_FIRST_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Whether Eval v2 should hide orchestration source and foreground nested effects.
pub fn load_pi_eval_v2_effects_first() -> bool {
    PI_EVAL_V2_EFFECTS_FIRST_LOADED.with(|loaded| {
        if !loaded.get() {
            let effects_first = load_str_from_effective_config("pi_eval_v2_display_mode")
                .as_deref()
                != Some("legacy");
            PI_EVAL_V2_EFFECTS_FIRST_CURRENT.with(|c| c.set(effects_first));
            loaded.set(true);
        }
    });
    PI_EVAL_V2_EFFECTS_FIRST_CURRENT.with(|c| c.get())
}

pub fn set_pi_eval_v2_effects_first(enabled: bool) {
    PI_EVAL_V2_EFFECTS_FIRST_CURRENT.with(|c| c.set(enabled));
    PI_EVAL_V2_EFFECTS_FIRST_LOADED.with(|l| l.set(true));
}

// -- PSM resume index (catalog + full-text + preview) -------------------------

thread_local! {
    static PSM_RESUME_INDEX_CURRENT: Cell<bool> =
        const { Cell::new(PSM_RESUME_INDEX_DEFAULT) };
    static PSM_RESUME_INDEX_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read cached `[ui].psm_resume_index` (default OFF).
///
/// Gates PSM SQLite catalog, Ctrl+F full-text search, and session preview.
pub fn load_psm_resume_index() -> bool {
    PSM_RESUME_INDEX_LOADED.with(|loaded| {
        if !loaded.get() {
            PSM_RESUME_INDEX_CURRENT.with(|c| {
                c.set(load_bool_from_effective_config(
                    "psm_resume_index",
                    PSM_RESUME_INDEX_DEFAULT,
                ))
            });
            loaded.set(true);
        }
    });
    PSM_RESUME_INDEX_CURRENT.with(|c| c.get())
}

/// Replace cached `psm_resume_index`.
pub fn set_psm_resume_index(enabled: bool) {
    PSM_RESUME_INDEX_CURRENT.with(|c| c.set(enabled));
    PSM_RESUME_INDEX_LOADED.with(|l| l.set(true));
}

thread_local! {
    static SHOW_STATUS_TOOLS: Cell<bool> = const { Cell::new(true) };
    static SHOW_STATUS_TOOLS_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read the visibility policy for tools with dedicated status surfaces.
pub fn load_show_status_tool_calls() -> bool {
    SHOW_STATUS_TOOLS_LOADED.with(|loaded| {
        if !loaded.get() {
            SHOW_STATUS_TOOLS.with(|value| {
                value.set(load_bool_from_effective_config(
                    "show_status_tool_calls",
                    true,
                ))
            });
            loaded.set(true);
        }
    });
    SHOW_STATUS_TOOLS.with(|value| value.get())
}

/// Apply the policy for subsequently received calls and history replay.
pub fn set_show_status_tool_calls(enabled: bool) {
    SHOW_STATUS_TOOLS.with(|value| value.set(enabled));
    SHOW_STATUS_TOOLS_LOADED.with(|loaded| loaded.set(true));
}

// -- Show thinking blocks ----------------------------------------------------

thread_local! {
    static SHOW_THINKING_BLOCKS_CURRENT: Cell<bool> =
        const { Cell::new(SHOW_THINKING_BLOCKS_DEFAULT) };
    static SHOW_THINKING_BLOCKS_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read cached `show_thinking_blocks`, seeding from `[ui]` on first call.
/// Settings resolution at startup may override the seeded value.
pub fn load_show_thinking_blocks() -> bool {
    SHOW_THINKING_BLOCKS_LOADED.with(|loaded| {
        if !loaded.get() {
            SHOW_THINKING_BLOCKS_CURRENT.with(|c| {
                c.set(load_bool_from_effective_config(
                    "show_thinking_blocks",
                    SHOW_THINKING_BLOCKS_DEFAULT,
                ))
            });
            loaded.set(true);
        }
    });
    SHOW_THINKING_BLOCKS_CURRENT.with(|c| c.get())
}

/// Replace cached `show_thinking_blocks`.
pub fn set_show_thinking_blocks(enabled: bool) {
    SHOW_THINKING_BLOCKS_CURRENT.with(|c| c.set(enabled));
    SHOW_THINKING_BLOCKS_LOADED.with(|l| l.set(true));
}

// -- Collapse thinking blocks ------------------------------------------------

thread_local! {
    static COLLAPSE_THINKING_BLOCKS_CURRENT: Cell<bool> =
        const { Cell::new(COLLAPSE_THINKING_BLOCKS_DEFAULT) };
    static COLLAPSE_THINKING_BLOCKS_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read cached `collapse_thinking_blocks`, seeding from `[ui]` on first call.
/// Settings resolution at startup may override the seeded value.
pub fn load_collapse_thinking_blocks() -> bool {
    COLLAPSE_THINKING_BLOCKS_LOADED.with(|loaded| {
        if !loaded.get() {
            COLLAPSE_THINKING_BLOCKS_CURRENT.with(|c| {
                c.set(load_bool_from_effective_config(
                    "collapse_thinking_blocks",
                    COLLAPSE_THINKING_BLOCKS_DEFAULT,
                ))
            });
            loaded.set(true);
        }
    });
    COLLAPSE_THINKING_BLOCKS_CURRENT.with(|c| c.get())
}

/// Replace cached `collapse_thinking_blocks`.
pub fn set_collapse_thinking_blocks(enabled: bool) {
    COLLAPSE_THINKING_BLOCKS_CURRENT.with(|c| c.set(enabled));
    COLLAPSE_THINKING_BLOCKS_LOADED.with(|l| l.set(true));
}

// -- Thinking-level prompt border colors -------------------------------------

thread_local! {
    static THINKING_BORDER_COLORS_CURRENT: Cell<bool> =
        const { Cell::new(THINKING_BORDER_COLORS_DEFAULT) };
    static THINKING_BORDER_COLORS_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read cached `thinking_border_colors`, seeding from `[ui]` on first call.
/// Default ON when unset. The render path reads this once per frame.
pub fn load_thinking_border_colors() -> bool {
    THINKING_BORDER_COLORS_LOADED.with(|loaded| {
        if !loaded.get() {
            THINKING_BORDER_COLORS_CURRENT.with(|c| {
                c.set(load_bool_from_effective_config(
                    "thinking_border_colors",
                    THINKING_BORDER_COLORS_DEFAULT,
                ))
            });
            loaded.set(true);
        }
    });
    THINKING_BORDER_COLORS_CURRENT.with(|c| c.get())
}

/// Replace cached `thinking_border_colors`.
pub fn set_thinking_border_colors(enabled: bool) {
    THINKING_BORDER_COLORS_CURRENT.with(|c| c.set(enabled));
    THINKING_BORDER_COLORS_LOADED.with(|l| l.set(true));
}

// -- Group tool verbs ---------------------------------------------------------

thread_local! {
    static GROUP_TOOL_VERBS_CURRENT: Cell<bool> =
        const { Cell::new(GROUP_TOOL_VERBS_DEFAULT) };
    static GROUP_TOOL_VERBS_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read cached `group_tool_verbs`, seeding from `[ui]` on first call.
/// Settings resolution at startup may override the seeded value.
pub fn load_group_tool_verbs() -> bool {
    GROUP_TOOL_VERBS_LOADED.with(|loaded| {
        if !loaded.get() {
            GROUP_TOOL_VERBS_CURRENT.with(|c| {
                c.set(load_bool_from_effective_config(
                    "group_tool_verbs",
                    GROUP_TOOL_VERBS_DEFAULT,
                ))
            });
            loaded.set(true);
        }
    });
    GROUP_TOOL_VERBS_CURRENT.with(|c| c.get())
}

/// Replace cached `group_tool_verbs`.
pub fn set_group_tool_verbs(enabled: bool) {
    GROUP_TOOL_VERBS_CURRENT.with(|c| c.set(enabled));
    GROUP_TOOL_VERBS_LOADED.with(|l| l.set(true));
}

// -- Collapsed edit blocks -----------------------------------------------------

thread_local! {
    static COLLAPSED_EDIT_BLOCKS_CURRENT: Cell<bool> =
        const { Cell::new(COLLAPSED_EDIT_BLOCKS_DEFAULT) };
    static COLLAPSED_EDIT_BLOCKS_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Seeds from `[ui]`; consulted only when `[scrollback.blocks.edit]` shape keys are unset. Startup settings may override.
pub fn load_collapsed_edit_blocks() -> bool {
    COLLAPSED_EDIT_BLOCKS_LOADED.with(|loaded| {
        if !loaded.get() {
            COLLAPSED_EDIT_BLOCKS_CURRENT.with(|c| {
                c.set(load_bool_from_effective_config(
                    "collapsed_edit_blocks",
                    COLLAPSED_EDIT_BLOCKS_DEFAULT,
                ))
            });
            loaded.set(true);
        }
    });
    COLLAPSED_EDIT_BLOCKS_CURRENT.with(|c| c.get())
}

/// Replace cached `collapsed_edit_blocks`.
pub fn set_collapsed_edit_blocks(enabled: bool) {
    COLLAPSED_EDIT_BLOCKS_CURRENT.with(|c| c.set(enabled));
    COLLAPSED_EDIT_BLOCKS_LOADED.with(|l| l.set(true));
}

// -- Tool call density --------------------------------------------------------

thread_local! {
    static TOOL_CALL_DENSITY_CURRENT: Cell<ToolCallDensity> =
        const { Cell::new(ToolCallDensity::CompactAllGrouped) };
    static TOOL_CALL_DENSITY_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read the cached tool-call density, seeding from `[ui] tool_call_density` on first call.
///
/// A config written before this setting existed maps to the closest level through
/// [`ToolCallDensity::from_legacy`]; `GROK_COLLAPSED_EDIT_BLOCKS` and
/// `GROK_GROUP_TOOL_VERBS` map the same way and win over the file, mirroring the
/// other `GROK_*` UI overrides.
pub fn load_tool_call_density() -> ToolCallDensity {
    TOOL_CALL_DENSITY_LOADED.with(|loaded| {
        if !loaded.get() {
            TOOL_CALL_DENSITY_CURRENT.with(|c| c.set(seed_tool_call_density()));
            loaded.set(true);
        }
    });
    TOOL_CALL_DENSITY_CURRENT.with(|c| c.get())
}

/// Replace cached `tool_call_density`.
pub fn set_tool_call_density(level: ToolCallDensity) {
    TOOL_CALL_DENSITY_CURRENT.with(|c| c.set(level));
    TOOL_CALL_DENSITY_LOADED.with(|l| l.set(true));
}

fn seed_tool_call_density() -> ToolCallDensity {
    let root = xai_grok_config::load_effective_config_disk_only().ok();
    let ui = root.as_ref().and_then(|root| root.get("ui"));
    let configured = ui
        .and_then(|ui| ui.get("tool_call_density"))
        .and_then(|v| v.as_str())
        .and_then(ToolCallDensity::parse);
    if let Some(level) = configured {
        return level;
    }
    let legacy_bool = |env: &str, key: &str| {
        env_flag(env).or_else(|| ui.and_then(|ui| ui.get(key)).and_then(|v| v.as_bool()))
    };
    ToolCallDensity::from_legacy(
        legacy_bool("GROK_COLLAPSED_EDIT_BLOCKS", "collapsed_edit_blocks"),
        legacy_bool("GROK_GROUP_TOOL_VERBS", "group_tool_verbs"),
    )
}

fn env_flag(name: &str) -> Option<bool> {
    std::env::var(name).ok().and_then(|v| match v.trim() {
        "1" | "true" => Some(true),
        "0" | "false" => Some(false),
        _ => None,
    })
}

// -- Code Mode card expansion -------------------------------------------------

thread_local! {
    static CODEMODE_EXPANDED_BY_DEFAULT_CURRENT: Cell<bool> =
        const { Cell::new(CODEMODE_EXPANDED_BY_DEFAULT_DEFAULT) };
    static CODEMODE_EXPANDED_BY_DEFAULT_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read cached `[ui].codemode_expanded_by_default`, defaulting to the existing truncated preview.
pub fn load_codemode_expanded_by_default() -> bool {
    CODEMODE_EXPANDED_BY_DEFAULT_LOADED.with(|loaded| {
        if !loaded.get() {
            CODEMODE_EXPANDED_BY_DEFAULT_CURRENT.with(|c| {
                c.set(load_bool_from_effective_config(
                    "codemode_expanded_by_default",
                    CODEMODE_EXPANDED_BY_DEFAULT_DEFAULT,
                ))
            });
            loaded.set(true);
        }
    });
    CODEMODE_EXPANDED_BY_DEFAULT_CURRENT.with(|c| c.get())
}

/// Replace cached `codemode_expanded_by_default`.
pub fn set_codemode_expanded_by_default(enabled: bool) {
    CODEMODE_EXPANDED_BY_DEFAULT_CURRENT.with(|c| c.set(enabled));
    CODEMODE_EXPANDED_BY_DEFAULT_LOADED.with(|l| l.set(true));
}

// -- Pi user markdown (agent-style user prompts) ------------------------------

thread_local! {
    static PI_USER_MARKDOWN_CURRENT: Cell<bool> =
        const { Cell::new(PI_USER_MARKDOWN_DEFAULT) };
    static PI_USER_MARKDOWN_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read cached `pi_user_markdown`, seeding from `[ui]` on first call.
/// Default ON when unset. Render path also requires the external-agent
/// (grok-pi) profile; stock Grok ignores this flag.
pub fn load_pi_user_markdown() -> bool {
    PI_USER_MARKDOWN_LOADED.with(|loaded| {
        if !loaded.get() {
            PI_USER_MARKDOWN_CURRENT.with(|c| {
                c.set(load_bool_from_effective_config(
                    "pi_user_markdown",
                    PI_USER_MARKDOWN_DEFAULT,
                ))
            });
            loaded.set(true);
        }
    });
    PI_USER_MARKDOWN_CURRENT.with(|c| c.get())
}

/// Replace cached `pi_user_markdown`.
pub fn set_pi_user_markdown(enabled: bool) {
    PI_USER_MARKDOWN_CURRENT.with(|c| c.set(enabled));
    PI_USER_MARKDOWN_LOADED.with(|l| l.set(true));
}

// -- Side-by-side edit diffs --------------------------------------------------

/// Default for the grok-pi-only F2 side-by-side edit preference.
pub const SIDE_BY_SIDE_EDIT_DEFAULT: bool = false;

/// grok-pi-only F2 preference. This is intentionally process-local: it is an
/// optional renderer choice, not part of the shared shell config contract.
static SIDE_BY_SIDE_EDIT_CURRENT: AtomicBool = AtomicBool::new(SIDE_BY_SIDE_EDIT_DEFAULT);

pub fn load_side_by_side_edit() -> bool {
    SIDE_BY_SIDE_EDIT_CURRENT.load(Ordering::Relaxed)
}

pub fn set_side_by_side_edit(enabled: bool) {
    SIDE_BY_SIDE_EDIT_CURRENT.store(enabled, Ordering::Relaxed);
}

/// Default to word-only background in side-by-side diffs.
pub const SIDE_BY_SIDE_WORD_HIGHLIGHT_DEFAULT: bool = true;
static SIDE_BY_SIDE_WORD_HIGHLIGHT_CURRENT: AtomicBool =
    AtomicBool::new(SIDE_BY_SIDE_WORD_HIGHLIGHT_DEFAULT);

pub fn load_side_by_side_word_highlight() -> bool {
    SIDE_BY_SIDE_WORD_HIGHLIGHT_CURRENT.load(Ordering::Relaxed)
}

pub fn set_side_by_side_word_highlight(enabled: bool) {
    SIDE_BY_SIDE_WORD_HIGHLIGHT_CURRENT.store(enabled, Ordering::Relaxed);
}

// -- Prompt suggestions (tab autocomplete) -----------------------------------

thread_local! {
    static PROMPT_SUGGESTIONS_CURRENT: Cell<Option<bool>> = const { Cell::new(None) };
    static PROMPT_SUGGESTIONS_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Reads the cached raw `[ui].prompt_suggestions` value.
pub fn load_prompt_suggestions_config() -> Option<bool> {
    PROMPT_SUGGESTIONS_LOADED.with(|loaded| {
        if !loaded.get() {
            PROMPT_SUGGESTIONS_CURRENT
                .with(|c| c.set(load_bool_option_from_effective_config("prompt_suggestions")));
            loaded.set(true);
        }
    });
    PROMPT_SUGGESTIONS_CURRENT.with(|c| c.get())
}

/// Reads `prompt_suggestions`, defaulting to enabled.
pub fn load_prompt_suggestions() -> bool {
    load_prompt_suggestions_config().unwrap_or(PROMPT_SUGGESTIONS_DEFAULT)
}

/// Replaces the cached `prompt_suggestions` setting.
pub fn set_prompt_suggestions(enabled: bool) {
    PROMPT_SUGGESTIONS_CURRENT.with(|c| c.set(Some(enabled)));
    PROMPT_SUGGESTIONS_LOADED.with(|l| l.set(true));
}

// -- keep_text_selection (`flash` | `hold`) ----------------------------------

thread_local! {
    static KEEP_TEXT_SELECTION_CURRENT: Cell<TextSelection> =
        const { Cell::new(KEEP_TEXT_SELECTION_DEFAULT) };
    static KEEP_TEXT_SELECTION_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read cached `keep_text_selection`, seeding from disk on first call.
pub fn load_keep_text_selection() -> TextSelection {
    KEEP_TEXT_SELECTION_LOADED.with(|loaded| {
        if !loaded.get() {
            KEEP_TEXT_SELECTION_CURRENT
                .with(|c| c.set(load_keep_text_selection_from_effective_config()));
            loaded.set(true);
        }
    });
    KEEP_TEXT_SELECTION_CURRENT.with(|c| c.get())
}

/// Replace cached `keep_text_selection`.
pub fn set_keep_text_selection(value: TextSelection) {
    KEEP_TEXT_SELECTION_CURRENT.with(|c| c.set(value));
    KEEP_TEXT_SELECTION_LOADED.with(|l| l.set(true));
}

/// Apply the server's soft default for `keep_text_selection`, called once at startup after [`prime`].
///
/// A recognized remote value becomes the default only when the user never picked a text-selection setting; any explicit local choice wins.
pub fn apply_remote_keep_text_selection_default(remote_default: Option<&str>, ui: &UiConfig) {
    let Some(value) = remote_default.and_then(TextSelection::from_canonical) else {
        return;
    };
    let user_expressed_preference = ui.keep_text_selection.is_some()
        || ui.selection_highlight_duration_ms.is_some()
        || ui.double_click_action.as_deref() == Some("word_select");
    if user_expressed_preference {
        return;
    }
    set_keep_text_selection(value);
}

// -- Scroll speed ------------------------------------------------------------

thread_local! {
    static SCROLL_SPEED_CURRENT: Cell<u8> = const { Cell::new(SCROLL_SPEED_DEFAULT) };
    static SCROLL_SPEED_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read cached scroll speed (1..=100), seeding from disk and the env var on first call.
/// `GROK_SCROLL_SPEED` overrides config.toml.
pub fn load_scroll_speed() -> u8 {
    SCROLL_SPEED_LOADED.with(|loaded| {
        if !loaded.get() {
            let from_env = std::env::var("GROK_SCROLL_SPEED")
                .ok()
                .and_then(|v| v.parse::<u8>().ok());
            let raw = from_env.unwrap_or_else(|| {
                load_u8_from_effective_config("scroll_speed", SCROLL_SPEED_DEFAULT)
            });
            SCROLL_SPEED_CURRENT.with(|c| c.set(raw.clamp(SCROLL_SPEED_MIN, SCROLL_SPEED_MAX)));
            loaded.set(true);
        }
    });
    SCROLL_SPEED_CURRENT.with(|c| c.get())
}

/// Replace cached scroll speed, clamped to `[1, 100]` to match the registry's `Int { min: 1, max: 100 }` bounds.
pub fn set_scroll_speed(speed: u8) {
    SCROLL_SPEED_CURRENT.with(|c| c.set(speed.clamp(SCROLL_SPEED_MIN, SCROLL_SPEED_MAX)));
    SCROLL_SPEED_LOADED.with(|l| l.set(true));
}

// -- Scroll mode (auto | wheel | trackpad) -----------------------------------

thread_local! {
    static SCROLL_MODE_CURRENT: Cell<ScrollMode> = const { Cell::new(SCROLL_MODE_DEFAULT) };
    static SCROLL_MODE_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read cached `scroll_mode`, seeding from disk and the env var on first call.
/// `GROK_SCROLL_MODE` overrides `[ui].scroll_mode`, like `GROK_SCROLL_SPEED` does for speed; unrecognized values fall back to `auto`.
pub fn load_scroll_mode() -> ScrollMode {
    SCROLL_MODE_LOADED.with(|loaded| {
        if !loaded.get() {
            let from_env = std::env::var("GROK_SCROLL_MODE")
                .ok()
                .and_then(|v| ScrollMode::from_canonical(v.trim()));
            let value = from_env.unwrap_or_else(|| {
                load_str_from_effective_config("scroll_mode")
                    .as_deref()
                    .and_then(ScrollMode::from_canonical)
                    .unwrap_or(SCROLL_MODE_DEFAULT)
            });
            SCROLL_MODE_CURRENT.with(|c| c.set(value));
            loaded.set(true);
        }
    });
    SCROLL_MODE_CURRENT.with(|c| c.get())
}

/// Replace cached `scroll_mode`.
pub fn set_scroll_mode(value: ScrollMode) {
    SCROLL_MODE_CURRENT.with(|c| c.set(value));
    SCROLL_MODE_LOADED.with(|l| l.set(true));
}

// -- Invert scroll ------------------------------------------------------------

thread_local! {
    static INVERT_SCROLL_CURRENT: Cell<bool> = const { Cell::new(INVERT_SCROLL_DEFAULT) };
    static INVERT_SCROLL_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read cached `invert_scroll`, seeding from disk and the env var on first call.
/// `GROK_INVERT_SCROLL` (`1`/`true`/`0`/`false`) overrides `[ui].invert_scroll`.
pub fn load_invert_scroll() -> bool {
    INVERT_SCROLL_LOADED.with(|loaded| {
        if !loaded.get() {
            let from_env = std::env::var("GROK_INVERT_SCROLL")
                .ok()
                .and_then(|v| match v.trim() {
                    "1" | "true" => Some(true),
                    "0" | "false" => Some(false),
                    _ => None,
                });
            let value = from_env.unwrap_or_else(|| {
                load_bool_from_effective_config("invert_scroll", INVERT_SCROLL_DEFAULT)
            });
            INVERT_SCROLL_CURRENT.with(|c| c.set(value));
            loaded.set(true);
        }
    });
    INVERT_SCROLL_CURRENT.with(|c| c.get())
}

/// Replace cached `invert_scroll`.
pub fn set_invert_scroll(enabled: bool) {
    INVERT_SCROLL_CURRENT.with(|c| c.set(enabled));
    INVERT_SCROLL_LOADED.with(|l| l.set(true));
}

// -- Scroll lines ------------------------------------------------------------

thread_local! {
    static SCROLL_LINES_CURRENT: Cell<u8> = const { Cell::new(SCROLL_LINES_UNSET) };
    static SCROLL_LINES_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read cached `scroll_lines` (1..=10), seeding from disk and the env var on first call.
/// `None` means the user never configured it, so the per-terminal scroll profile keeps its own lines-per-tick.
/// `GROK_SCROLL_LINES` overrides `[ui].scroll_lines`.
pub fn load_scroll_lines() -> Option<u8> {
    SCROLL_LINES_LOADED.with(|loaded| {
        if !loaded.get() {
            let from_env = std::env::var("GROK_SCROLL_LINES")
                .ok()
                .and_then(|v| v.trim().parse::<u8>().ok());
            let raw = from_env.unwrap_or_else(|| {
                load_u8_from_effective_config("scroll_lines", SCROLL_LINES_UNSET)
            });
            let value = if raw == SCROLL_LINES_UNSET {
                SCROLL_LINES_UNSET
            } else {
                raw.clamp(SCROLL_LINES_MIN, SCROLL_LINES_MAX)
            };
            SCROLL_LINES_CURRENT.with(|c| c.set(value));
            loaded.set(true);
        }
    });
    SCROLL_LINES_CURRENT.with(|c| match c.get() {
        SCROLL_LINES_UNSET => None,
        lines => Some(lines),
    })
}

/// Replace cached `scroll_lines`, clamped to `[1, 10]` to match the registry's `Int { min: 1, max: 10 }` bounds.
pub fn set_scroll_lines(lines: u8) {
    SCROLL_LINES_CURRENT.with(|c| c.set(lines.clamp(SCROLL_LINES_MIN, SCROLL_LINES_MAX)));
    SCROLL_LINES_LOADED.with(|l| l.set(true));
}

// -- Execute/Bash header content ---------------------------------------------

thread_local! {
    static EXECUTE_HEADER_CONTENT_CURRENT: Cell<ExecuteHeaderContent> =
        const { Cell::new(ExecuteHeaderContent::TaskNameAndCommand) };
    static EXECUTE_HEADER_CONTENT_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read the cached grok-pi Bash/run header preference, seeding from
/// `[ui].pi_bash_run_display` on first call.
pub fn load_execute_header_content() -> ExecuteHeaderContent {
    EXECUTE_HEADER_CONTENT_LOADED.with(|loaded| {
        if !loaded.get() {
            let value = load_str_from_effective_config("pi_bash_run_display")
                .as_deref()
                .and_then(ExecuteHeaderContent::from_canonical)
                .unwrap_or_default();
            EXECUTE_HEADER_CONTENT_CURRENT.with(|c| c.set(value));
            loaded.set(true);
        }
    });
    EXECUTE_HEADER_CONTENT_CURRENT.with(|c| c.get())
}

/// Replace the cached Bash/run header preference (optimistic modal update or rollback).
pub fn set_execute_header_content(value: ExecuteHeaderContent) {
    EXECUTE_HEADER_CONTENT_CURRENT.with(|c| c.set(value));
    EXECUTE_HEADER_CONTENT_LOADED.with(|l| l.set(true));
}

// -- Bash command display formatting ----------------------------------------

thread_local! {
    static PI_BASH_COMMAND_FORMAT_CURRENT: Cell<bool> = const { Cell::new(false) };
    static PI_BASH_COMMAND_FORMAT_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read the cached grok-pi Bash display-format preference.
pub fn load_pi_bash_command_format() -> bool {
    PI_BASH_COMMAND_FORMAT_LOADED.with(|loaded| {
        if !loaded.get() {
            let value = load_bool_from_effective_config("pi_bash_command_format", false);
            PI_BASH_COMMAND_FORMAT_CURRENT.with(|c| c.set(value));
            loaded.set(true);
        }
    });
    PI_BASH_COMMAND_FORMAT_CURRENT.with(|c| c.get())
}

/// Replace the cached Bash display-format preference.
pub fn set_pi_bash_command_format(value: bool) {
    PI_BASH_COMMAND_FORMAT_CURRENT.with(|c| c.set(value));
    PI_BASH_COMMAND_FORMAT_LOADED.with(|l| l.set(true));
}

// -- Pi working message -----------------------------------------------------

thread_local! {
    static PI_WORKING_MESSAGE_CURRENT: Cell<bool> = const { Cell::new(false) };
    static PI_WORKING_MESSAGE_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read the F2 `pi_working_message` toggle (default off).
///
/// When on, Pi's `ctx.ui.setWorkingMessage()` text may replace selected turn
/// status activity labels. The Pager reads this every frame so an F2 change is
/// live without restarting the session.
pub fn load_pi_working_message() -> bool {
    PI_WORKING_MESSAGE_LOADED.with(|loaded| {
        if !loaded.get() {
            let value = load_bool_from_effective_config("pi_working_message", false);
            PI_WORKING_MESSAGE_CURRENT.with(|c| c.set(value));
            loaded.set(true);
        }
    });
    PI_WORKING_MESSAGE_CURRENT.with(|c| c.get())
}

/// Replace the cached working-message toggle (optimistic modal update or rollback).
pub fn set_pi_working_message(value: bool) {
    PI_WORKING_MESSAGE_CURRENT.with(|c| c.set(value));
    PI_WORKING_MESSAGE_LOADED.with(|l| l.set(true));
}

// -- Tool-card click action -------------------------------------------------

thread_local! {
    static TOOL_CARD_CLICK_ACTION_CURRENT: Cell<ToolCardClickAction> = const { Cell::new(ToolCardClickAction::Select) };
    static TOOL_CARD_CLICK_ACTION_LOADED: Cell<bool> = const { Cell::new(false) };
}

pub fn load_tool_card_click_action() -> ToolCardClickAction {
    TOOL_CARD_CLICK_ACTION_LOADED.with(|loaded| {
        if !loaded.get() {
            let value = load_str_from_effective_config("tool_card_click_action")
                .as_deref()
                .and_then(ToolCardClickAction::from_canonical)
                .unwrap_or_default();
            TOOL_CARD_CLICK_ACTION_CURRENT.with(|c| c.set(value));
            loaded.set(true);
        }
    });
    TOOL_CARD_CLICK_ACTION_CURRENT.with(|c| c.get())
}

pub fn set_tool_card_click_action(value: ToolCardClickAction) {
    TOOL_CARD_CLICK_ACTION_CURRENT.with(|c| c.set(value));
    TOOL_CARD_CLICK_ACTION_LOADED.with(|l| l.set(true));
}

// -- Thinking stream mode ----------------------------------------------------

thread_local! {
    static THINKING_STREAM_MODE_CURRENT: Cell<ThinkingStreamMode> =
        const { Cell::new(ThinkingStreamMode::HeightHold) };
    static THINKING_STREAM_MODE_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read the cached thinking stream mode (`inline` | `single_line` | `height_hold`).
pub fn load_thinking_stream_mode() -> ThinkingStreamMode {
    THINKING_STREAM_MODE_LOADED.with(|loaded| {
        if !loaded.get() {
            let value = load_str_from_effective_config("thinking_stream_mode")
                .as_deref()
                .and_then(ThinkingStreamMode::from_canonical)
                .unwrap_or_default();
            THINKING_STREAM_MODE_CURRENT.with(|c| c.set(value));
            loaded.set(true);
        }
    });
    THINKING_STREAM_MODE_CURRENT.with(|c| c.get())
}

/// Replace cached `thinking_stream_mode`.
pub fn set_thinking_stream_mode(value: ThinkingStreamMode) {
    THINKING_STREAM_MODE_CURRENT.with(|c| c.set(value));
    THINKING_STREAM_MODE_LOADED.with(|l| l.set(true));
}

// -- Timeline tick haptics ---------------------------------------------------

thread_local! {
    static TIMELINE_HAPTICS_CURRENT: Cell<TimelineHapticStrength> =
        const { Cell::new(TimelineHapticStrength::Medium) };
    static TIMELINE_HAPTICS_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read the cached timeline-haptic strength.
pub fn load_timeline_haptics() -> TimelineHapticStrength {
    TIMELINE_HAPTICS_LOADED.with(|loaded| {
        if !loaded.get() {
            let value = load_str_from_effective_config("timeline_haptics")
                .as_deref()
                .and_then(TimelineHapticStrength::from_canonical)
                .unwrap_or_default();
            TIMELINE_HAPTICS_CURRENT.with(|c| c.set(value));
            loaded.set(true);
        }
    });
    TIMELINE_HAPTICS_CURRENT.with(|c| c.get())
}

pub fn set_timeline_haptics(value: TimelineHapticStrength) {
    TIMELINE_HAPTICS_CURRENT.with(|c| c.set(value));
    TIMELINE_HAPTICS_LOADED.with(|l| l.set(true));
}

// -- Write/Edit hover popups ------------------------------------------------

thread_local! {
    static WRITE_EDIT_HOVER_POPUPS_CURRENT: Cell<bool> = const { Cell::new(WRITE_EDIT_HOVER_POPUPS_DEFAULT) };
    static WRITE_EDIT_HOVER_POPUPS_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Read the cached Write/Edit hover-popup preference.
pub fn load_write_edit_hover_popups() -> bool {
    WRITE_EDIT_HOVER_POPUPS_LOADED.with(|loaded| {
        if !loaded.get() {
            let value = load_bool_from_effective_config(
                "write_edit_hover_popups",
                WRITE_EDIT_HOVER_POPUPS_DEFAULT,
            );
            WRITE_EDIT_HOVER_POPUPS_CURRENT.with(|c| c.set(value));
            loaded.set(true);
        }
    });
    WRITE_EDIT_HOVER_POPUPS_CURRENT.with(|c| c.get())
}

/// Replace the cached Write/Edit hover-popup preference.
pub fn set_write_edit_hover_popups(value: bool) {
    WRITE_EDIT_HOVER_POPUPS_CURRENT.with(|c| c.set(value));
    WRITE_EDIT_HOVER_POPUPS_LOADED.with(|l| l.set(true));
}

// -- Render mermaid (auto | on | off) ---------------------------------------

thread_local! {
    static RENDER_MERMAID_CURRENT: Cell<RenderMermaid> = const { Cell::new(RenderMermaid::Auto) };
    static RENDER_MERMAID_LOADED: Cell<bool> = const { Cell::new(false) };
}

/// Render-path source of truth: the modal updates it optimistically, `PersistSetting` writes disk.
/// Must stay on the main thread; another thread would seed from disk and miss modal overrides.
pub fn load_render_mermaid() -> RenderMermaid {
    RENDER_MERMAID_LOADED.with(|loaded| {
        if !loaded.get() {
            let value = render_mermaid_from_config_str(
                load_str_from_effective_config("render_mermaid").as_deref(),
            );
            RENDER_MERMAID_CURRENT.with(|c| c.set(value));
            loaded.set(true);
        }
    });
    RENDER_MERMAID_CURRENT.with(|c| c.get())
}

/// An absent or unrecognized config value falls back to `Auto`.
fn render_mermaid_from_config_str(value: Option<&str>) -> RenderMermaid {
    value
        .and_then(RenderMermaid::from_canonical)
        .unwrap_or_default()
}

/// Replace cached `render_mermaid` (optimistic update from the settings modal).
pub fn set_render_mermaid(value: RenderMermaid) {
    RENDER_MERMAID_CURRENT.with(|c| c.set(value));
    RENDER_MERMAID_LOADED.with(|l| l.set(true));
}

// -- Prime + read path ------------------------------------------------------

/// Seed all caches from the live `UiConfig` at startup so subsequent `load*()` calls never hit disk on the render hot path.
pub fn prime(ui: &UiConfig) {
    set(ui.compact_mode);
    set_timestamps(ui.show_timestamps.unwrap_or(TIMESTAMPS_DEFAULT));
    set_show_timeline(ui.show_timeline_enabled());
    set_page_flip_on_send(ui.page_flip_on_send_enabled());
    set_skip_welcome(ui.skip_welcome_enabled());
    set_combine_queued_prompts(
        ui.combine_queued_prompts
            .unwrap_or(COMBINE_QUEUED_PROMPTS_DEFAULT),
    );
    set_follow_up_behavior(
        ui.follow_up_behavior
            .as_deref()
            .and_then(FollowUpBehavior::from_canonical)
            .unwrap_or(FOLLOW_UP_BEHAVIOR_DEFAULT),
    );
    set_simple_mode(ui.simple_mode.unwrap_or(SIMPLE_MODE_DEFAULT));
    set_pi_eval_v2_effects_first(ui.pi_eval_v2_display_mode != "legacy");
    set_psm_resume_index(ui.psm_resume_index);
    set_keep_text_selection(text_selection_from_ui(ui));
    // These keys live in the layered config, not the `UiConfig` arg; seed them so the first frame skips disk
    // `load_*` is a no-op when already set (e.g. by the startup resolve).
    let _ = load_vim_mode();
    let _ = load_scroll_speed();
    let _ = load_scroll_mode();
    let _ = load_invert_scroll();
    let _ = load_scroll_lines();
    set_execute_header_content(
        ui.pi_bash_run_display
            .as_deref()
            .and_then(ExecuteHeaderContent::from_canonical)
            .unwrap_or_default(),
    );
    set_pi_bash_command_format(ui.pi_bash_command_format);
    set_pi_working_message(ui.pi_working_message);
    set_write_edit_hover_popups(ui.write_edit_hover_popups);
    set_tool_card_click_action(
        ui.tool_card_click_action
            .as_deref()
            .and_then(ToolCardClickAction::from_canonical)
            .unwrap_or_default(),
    );
    set_thinking_stream_mode(
        ui.thinking_stream_mode
            .as_deref()
            .and_then(ThinkingStreamMode::from_canonical)
            .unwrap_or_default(),
    );
    set_timeline_haptics(
        ui.timeline_haptics
            .as_deref()
            .and_then(TimelineHapticStrength::from_canonical)
            .unwrap_or_default(),
    );
    let _ = load_render_mermaid();
    let _ = load_show_thinking_blocks();
    let _ = load_thinking_border_colors();
    let _ = load_collapse_thinking_blocks();
    let _ = load_group_tool_verbs();
    let _ = load_collapsed_edit_blocks();
    set_codemode_expanded_by_default(
        ui.codemode_expanded_by_default
            .unwrap_or(CODEMODE_EXPANDED_BY_DEFAULT_DEFAULT),
    );
    set_pi_user_markdown(ui.pi_user_markdown);
    let _ = load_prompt_suggestions();
    // `default_selected_permission` owns its own cache in `permission_cursor`.
    crate::appearance::permission_cursor::prime();
}

/// Read a `[ui].<key>` boolean from the shell's layered effective config (managed, then user, then defaults).
fn load_bool_from_effective_config(key: &str, default: bool) -> bool {
    load_bool_option_from_effective_config(key).unwrap_or(default)
}

fn load_bool_option_from_effective_config(key: &str) -> Option<bool> {
    let root = xai_grok_config::load_effective_config_disk_only().ok()?;
    root.get("ui")
        .and_then(|ui| ui.get(key))
        .and_then(|v| v.as_bool())
}

/// Explicit `keep_text_selection` wins over a retired on-disk `double_click_action`.
/// The remote soft default is applied at startup and does not change this resolution.
fn text_selection_from_ui(ui: &UiConfig) -> TextSelection {
    if let Some(kind) = ui
        .keep_text_selection
        .as_deref()
        .and_then(TextSelection::from_canonical)
    {
        return kind;
    }
    // The legacy keys apply only when keep_text_selection is unset or non-canonical
    if ui.double_click_action.as_deref() == Some("word_select") {
        return TextSelection::WordSelect;
    }
    match ui.selection_highlight_duration_ms {
        Some(0) => TextSelection::Hold,
        Some(_) => TextSelection::Flash,
        None => KEEP_TEXT_SELECTION_DEFAULT,
    }
}

fn load_keep_text_selection_from_effective_config() -> TextSelection {
    let root = match xai_grok_config::load_effective_config_disk_only() {
        Ok(r) => r,
        Err(_) => return KEEP_TEXT_SELECTION_DEFAULT,
    };
    let Some(ui_val) = root.get("ui") else {
        return KEEP_TEXT_SELECTION_DEFAULT;
    };
    match ui_val.clone().try_into::<UiConfig>() {
        Ok(ui) => text_selection_from_ui(&ui),
        Err(_) => KEEP_TEXT_SELECTION_DEFAULT,
    }
}

/// Read a `[ui].<key>` u8 from the shell's layered effective config.
fn load_u8_from_effective_config(key: &str, default: u8) -> u8 {
    let root = match xai_grok_config::load_effective_config_disk_only() {
        Ok(r) => r,
        Err(_) => return default,
    };
    root.get("ui")
        .and_then(|ui| ui.get(key))
        .and_then(|v| v.as_integer())
        .and_then(|v| u8::try_from(v).ok())
        .unwrap_or(default)
}

/// Read a `[ui].<key>` string from the shell's layered effective config.
fn load_str_from_effective_config(key: &str) -> Option<String> {
    let root = xai_grok_config::load_effective_config_disk_only().ok()?;
    root.get("ui")
        .and_then(|ui| ui.get(key))
        .and_then(|v| v.as_str())
        .map(str::to_string)
}

// -- Tests -------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// Hardcoded `Cell::new` defaults must match `UiConfig::default()`.
    #[test]
    fn cache_initial_defaults_match_ui_config_default() {
        let ui = UiConfig::default();
        assert_eq!(
            PI_EVAL_V2_EFFECTS_FIRST_DEFAULT,
            ui.pi_eval_v2_display_mode != "legacy"
        );
        assert_eq!(PSM_RESUME_INDEX_DEFAULT, ui.psm_resume_index);
        assert_eq!(COMPACT_DEFAULT, ui.compact_mode);
        assert_eq!(TIMESTAMPS_DEFAULT, ui.show_timestamps.unwrap_or(true));
        assert_eq!(TIMELINE_DEFAULT, ui.show_timeline_enabled());
        assert_eq!(PAGE_FLIP_ON_SEND_DEFAULT, ui.page_flip_on_send_enabled());
        assert_eq!(
            COMBINE_QUEUED_PROMPTS_DEFAULT,
            ui.combine_queued_prompts
                .unwrap_or(COMBINE_QUEUED_PROMPTS_DEFAULT)
        );
        assert_eq!(
            FOLLOW_UP_BEHAVIOR_DEFAULT.as_canonical(),
            ui.follow_up_behavior()
        );
        assert_eq!(SIMPLE_MODE_DEFAULT, ui.simple_mode.unwrap_or(true));
        assert_eq!(VIM_MODE_DEFAULT, ui.vim_mode.unwrap_or(false));
        assert_eq!(
            SHOW_THINKING_BLOCKS_DEFAULT,
            ui.show_thinking_blocks
                .unwrap_or(SHOW_THINKING_BLOCKS_DEFAULT)
        );
        assert_eq!(
            COLLAPSE_THINKING_BLOCKS_DEFAULT,
            ui.collapse_thinking_blocks
                .unwrap_or(COLLAPSE_THINKING_BLOCKS_DEFAULT)
        );
        assert_eq!(
            THINKING_BORDER_COLORS_DEFAULT,
            ui.thinking_border_colors
                .unwrap_or(THINKING_BORDER_COLORS_DEFAULT)
        );
        assert_eq!(
            GROUP_TOOL_VERBS_DEFAULT,
            ui.group_tool_verbs.unwrap_or(GROUP_TOOL_VERBS_DEFAULT)
        );
        assert_eq!(
            COLLAPSED_EDIT_BLOCKS_DEFAULT,
            ui.collapsed_edit_blocks
                .unwrap_or(COLLAPSED_EDIT_BLOCKS_DEFAULT)
        );
        assert_eq!(
            CODEMODE_EXPANDED_BY_DEFAULT_DEFAULT,
            ui.codemode_expanded_by_default
                .unwrap_or(CODEMODE_EXPANDED_BY_DEFAULT_DEFAULT)
        );
        assert_eq!(
            SKIP_WELCOME_DEFAULT,
            ui.skip_welcome.unwrap_or(SKIP_WELCOME_DEFAULT)
        );
        assert_eq!(PI_USER_MARKDOWN_DEFAULT, ui.pi_user_markdown);
        // Deliberately asserting on a constant: the rollout contract pins the default off
        #[allow(clippy::assertions_on_constants)]
        {
            assert!(
                !COLLAPSED_EDIT_BLOCKS_DEFAULT,
                "collapsed_edit_blocks must default OFF (rollout flag)"
            );
            assert!(
                !CODEMODE_EXPANDED_BY_DEFAULT_DEFAULT,
                "codemode_expanded_by_default must default OFF"
            );
            assert!(
                PI_USER_MARKDOWN_DEFAULT,
                "pi_user_markdown must default ON for grok-pi"
            );
        }
        assert_eq!(
            PROMPT_SUGGESTIONS_DEFAULT,
            ui.prompt_suggestions.unwrap_or(PROMPT_SUGGESTIONS_DEFAULT)
        );
        assert_eq!(KEEP_TEXT_SELECTION_DEFAULT, text_selection_from_ui(&ui));
        assert_eq!(
            SCROLL_MODE_DEFAULT,
            ui.scroll_mode
                .as_deref()
                .and_then(ScrollMode::from_canonical)
                .unwrap_or_default()
        );
        assert_eq!(INVERT_SCROLL_DEFAULT, ui.invert_scroll.unwrap_or(false));
        // None on disk means the SCROLL_LINES_UNSET sentinel (profile default)
        assert_eq!(
            SCROLL_LINES_UNSET,
            ui.scroll_lines.unwrap_or(SCROLL_LINES_UNSET)
        );
    }

    /// Runs in a fresh thread because `Cell<bool>` thread-locals are sticky across `#[test]`s.
    #[test]
    fn set_then_load_round_trips_compact() {
        std::thread::spawn(|| {
            set(true);
            assert!(load(), "set(true) → load() must return true");
            set(false);
            assert!(!load(), "set(false) → load() must return false");
        })
        .join()
        .unwrap();
    }

    #[test]
    fn set_then_load_round_trips_timestamps() {
        std::thread::spawn(|| {
            set_timestamps(false);
            assert!(!load_timestamps());
            set_timestamps(true);
            assert!(load_timestamps());
        })
        .join()
        .unwrap();
    }

    #[test]
    fn set_then_load_round_trips_page_flip_on_send() {
        std::thread::spawn(|| {
            set_page_flip_on_send(true);
            assert!(load_page_flip_on_send());
            set_page_flip_on_send(false);
            assert!(!load_page_flip_on_send());
        })
        .join()
        .unwrap();
    }

    #[test]
    fn set_then_load_round_trips_skip_welcome() {
        std::thread::spawn(|| {
            set_skip_welcome(true);
            assert!(load_skip_welcome());
            set_skip_welcome(false);
            assert!(!load_skip_welcome());
        })
        .join()
        .unwrap();
    }

    #[test]
    fn prime_seeds_skip_welcome_from_ui_config() {
        std::thread::spawn(|| {
            let ui = UiConfig {
                skip_welcome: Some(true),
                ..UiConfig::default()
            };
            prime(&ui);
            assert!(load_skip_welcome());
            // Unset must fall back to the welcome screen.
            prime(&UiConfig::default());
            assert!(!load_skip_welcome());
        })
        .join()
        .unwrap();
    }

    #[test]
    fn set_then_load_round_trips_combine_queued_prompts() {
        std::thread::spawn(|| {
            set_combine_queued_prompts(true);
            assert!(load_combine_queued_prompts());
            set_combine_queued_prompts(false);
            assert!(!load_combine_queued_prompts());
        })
        .join()
        .unwrap();
    }

    #[test]
    fn set_then_load_round_trips_simple_mode() {
        std::thread::spawn(|| {
            set_simple_mode(false);
            assert!(!load_simple_mode());
            set_simple_mode(true);
            assert!(load_simple_mode());
        })
        .join()
        .unwrap();
    }

    #[test]
    fn set_then_load_round_trips_vim_mode() {
        std::thread::spawn(|| {
            set_vim_mode(true);
            assert!(load_vim_mode());
            set_vim_mode(false);
            assert!(!load_vim_mode());
        })
        .join()
        .unwrap();
    }

    #[test]
    fn set_then_load_round_trips_show_thinking_blocks() {
        std::thread::spawn(|| {
            set_show_thinking_blocks(false);
            assert!(!load_show_thinking_blocks());
            set_show_thinking_blocks(true);
            assert!(load_show_thinking_blocks());
        })
        .join()
        .unwrap();
    }

    #[test]
    fn set_then_load_round_trips_thinking_border_colors() {
        std::thread::spawn(|| {
            set_thinking_border_colors(false);
            assert!(!load_thinking_border_colors());
            set_thinking_border_colors(true);
            assert!(load_thinking_border_colors());
        })
        .join()
        .unwrap();
    }

    #[test]
    fn set_then_load_round_trips_group_tool_verbs() {
        std::thread::spawn(|| {
            set_group_tool_verbs(false);
            assert!(!load_group_tool_verbs());
            set_group_tool_verbs(true);
            assert!(load_group_tool_verbs());
        })
        .join()
        .unwrap();
    }

    #[test]
    fn set_then_load_round_trips_collapsed_edit_blocks() {
        std::thread::spawn(|| {
            set_collapsed_edit_blocks(true);
            assert!(load_collapsed_edit_blocks());
            set_collapsed_edit_blocks(false);
            assert!(!load_collapsed_edit_blocks());
        })
        .join()
        .unwrap();
    }

    #[test]
    fn set_then_load_round_trips_codemode_expanded_by_default() {
        std::thread::spawn(|| {
            set_codemode_expanded_by_default(true);
            assert!(load_codemode_expanded_by_default());
            set_codemode_expanded_by_default(false);
            assert!(!load_codemode_expanded_by_default());
        })
        .join()
        .unwrap();
    }

    #[test]
    fn set_then_load_round_trips_prompt_suggestions() {
        std::thread::spawn(|| {
            set_prompt_suggestions(false);
            assert!(!load_prompt_suggestions());
            set_prompt_suggestions(true);
            assert!(load_prompt_suggestions());
        })
        .join()
        .unwrap();
    }

    #[test]
    fn set_then_load_round_trips_scroll_speed() {
        std::thread::spawn(|| {
            set_scroll_speed(25);
            assert_eq!(load_scroll_speed(), 25);
            set_scroll_speed(75);
            assert_eq!(load_scroll_speed(), 75);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn set_then_load_round_trips_scroll_mode() {
        std::thread::spawn(|| {
            set_scroll_mode(ScrollMode::Wheel);
            assert_eq!(load_scroll_mode(), ScrollMode::Wheel);
            set_scroll_mode(ScrollMode::Trackpad);
            assert_eq!(load_scroll_mode(), ScrollMode::Trackpad);
            set_scroll_mode(ScrollMode::Auto);
            assert_eq!(load_scroll_mode(), ScrollMode::Auto);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn set_then_load_round_trips_invert_scroll() {
        std::thread::spawn(|| {
            set_invert_scroll(true);
            assert!(load_invert_scroll());
            set_invert_scroll(false);
            assert!(!load_invert_scroll());
        })
        .join()
        .unwrap();
    }

    /// A set value always reads back as `Some`; only the never-configured seed path yields `None`.
    #[test]
    fn set_scroll_lines_round_trips_and_clamps_to_bounds() {
        std::thread::spawn(|| {
            set_scroll_lines(4);
            assert_eq!(load_scroll_lines(), Some(4));
            set_scroll_lines(0);
            assert_eq!(load_scroll_lines(), Some(SCROLL_LINES_MIN));
            set_scroll_lines(200);
            assert_eq!(load_scroll_lines(), Some(SCROLL_LINES_MAX));
        })
        .join()
        .unwrap();
    }

    #[test]
    fn set_then_load_round_trips_render_mermaid() {
        std::thread::spawn(|| {
            set_render_mermaid(RenderMermaid::Off);
            assert_eq!(load_render_mermaid(), RenderMermaid::Off);
            set_render_mermaid(RenderMermaid::On);
            assert_eq!(load_render_mermaid(), RenderMermaid::On);
            set_render_mermaid(RenderMermaid::Auto);
            assert_eq!(load_render_mermaid(), RenderMermaid::Auto);
        })
        .join()
        .unwrap();
    }

    /// Exercises the parse path `load_render_mermaid` runs on its disk seed; the disk read itself is covered by integration use.
    #[test]
    fn render_mermaid_config_seed_parse() {
        assert_eq!(
            render_mermaid_from_config_str(Some("off")),
            RenderMermaid::Off
        );
        assert_eq!(
            render_mermaid_from_config_str(Some("on")),
            RenderMermaid::On
        );
        assert_eq!(
            render_mermaid_from_config_str(Some("auto")),
            RenderMermaid::Auto
        );
        // Invalid or absent input falls back to Auto
        assert_eq!(
            render_mermaid_from_config_str(Some("garbage")),
            RenderMermaid::Auto
        );
        assert_eq!(
            render_mermaid_from_config_str(Some("")),
            RenderMermaid::Auto
        );
        assert_eq!(render_mermaid_from_config_str(None), RenderMermaid::Auto);
    }

    /// `set_scroll_speed` clamps to `[1, 100]` to match the registry bounds.
    #[test]
    fn set_scroll_speed_clamps_to_bounds() {
        std::thread::spawn(|| {
            set_scroll_speed(0);
            assert_eq!(load_scroll_speed(), SCROLL_SPEED_MIN);
            set_scroll_speed(250);
            assert_eq!(load_scroll_speed(), SCROLL_SPEED_MAX);
        })
        .join()
        .unwrap();
    }

    /// Toggling one cache must not affect the others.
    #[test]
    fn caches_are_independent() {
        std::thread::spawn(|| {
            // ── compact independent (the other two stay true) ──
            set(false);
            set_timestamps(true);
            set_simple_mode(true);
            assert!(!load(), "compact toggled");
            assert!(
                load_timestamps(),
                "timestamps must NOT toggle when compact changed"
            );
            assert!(
                load_simple_mode(),
                "simple_mode must NOT toggle when compact changed"
            );

            // ── timestamps independent ──
            set(true);
            set_timestamps(false);
            set_simple_mode(true);
            assert!(load(), "compact must NOT toggle when timestamps changed");
            assert!(!load_timestamps(), "timestamps toggled");
            assert!(
                load_simple_mode(),
                "simple_mode must NOT toggle when timestamps changed"
            );

            // ── simple_mode independent ──
            set(true);
            set_timestamps(true);
            set_simple_mode(false);
            assert!(load(), "compact must NOT toggle when simple_mode changed");
            assert!(
                load_timestamps(),
                "timestamps must NOT toggle when simple_mode changed"
            );
            assert!(!load_simple_mode(), "simple_mode toggled");
        })
        .join()
        .unwrap();
    }

    /// The first `load()` seeds from disk and subsequent calls return the same value.
    /// A fresh thread starts with un-seeded thread-locals.
    #[test]
    fn first_load_seeds_then_subsequent_loads_are_stable() {
        std::thread::spawn(|| {
            // First reads exercise the lazy-seed branch
            let c1 = load();
            let t1 = load_timestamps();
            let s1 = load_simple_mode();

            // Second reads must be stable.
            assert_eq!(load(), c1, "load() must be stable after first seed");
            assert_eq!(
                load_timestamps(),
                t1,
                "load_timestamps() must be stable after first seed"
            );
            assert_eq!(
                load_simple_mode(),
                s1,
                "load_simple_mode() must be stable after first seed"
            );

            let _ = (c1, t1, s1);
        })
        .join()
        .unwrap();
    }

    /// `prime` populates all caches so `load*` calls skip disk.
    #[test]
    fn prime_seeds_all_caches() {
        std::thread::spawn(|| {
            let ui = UiConfig {
                compact_mode: true,
                show_timestamps: Some(false),
                simple_mode: Some(false),
                keep_text_selection: Some("hold".into()),
                codemode_expanded_by_default: Some(true),
                ..UiConfig::default()
            };
            prime(&ui);
            assert!(load());
            assert!(!load_timestamps());
            assert!(!load_simple_mode());
            assert_eq!(load_keep_text_selection(), TextSelection::Hold);
            assert!(load_codemode_expanded_by_default());
        })
        .join()
        .unwrap();
    }

    #[test]
    fn set_then_load_round_trips_keep_text_selection() {
        std::thread::spawn(|| {
            set_keep_text_selection(TextSelection::Hold);
            assert_eq!(load_keep_text_selection(), TextSelection::Hold);
            set_keep_text_selection(TextSelection::Flash);
            assert_eq!(load_keep_text_selection(), TextSelection::Flash);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn prime_honors_legacy_duration_zero_via_ui_config() {
        std::thread::spawn(|| {
            let ui = UiConfig {
                selection_highlight_duration_ms: Some(0),
                ..UiConfig::default()
            };
            prime(&ui);
            assert_eq!(load_keep_text_selection(), TextSelection::Hold);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn prime_resolves_word_select_from_keep_text_selection() {
        std::thread::spawn(|| {
            let ui = UiConfig {
                keep_text_selection: Some("word_select".into()),
                ..UiConfig::default()
            };
            prime(&ui);
            let ts = load_keep_text_selection();
            assert_eq!(ts, TextSelection::WordSelect);
            assert!(ts.holds(), "word_select must hold the highlight");
            assert!(ts.selects_word(), "word_select must enable word selection");
        })
        .join()
        .unwrap();
    }

    /// The retired hidden `double_click_action = "word_select"` flag migrates onto the unified `word_select` mode.
    /// It applies only when `keep_text_selection` is unset.
    #[test]
    fn prime_migrates_legacy_double_click_action_flag() {
        std::thread::spawn(|| {
            let ui = UiConfig {
                double_click_action: Some("word_select".into()),
                ..UiConfig::default()
            };
            prime(&ui);
            assert_eq!(load_keep_text_selection(), TextSelection::WordSelect);
        })
        .join()
        .unwrap();
    }

    /// An explicit `keep_text_selection` must beat a leftover `double_click_action = "word_select"`.
    /// Otherwise the legacy key would re-override Settings and hand-edits on every prime or load.
    #[test]
    fn explicit_keep_text_selection_wins_over_legacy_double_click() {
        std::thread::spawn(|| {
            for (paired, want) in [
                ("flash", TextSelection::Flash),
                ("hold", TextSelection::Hold),
                ("word_select", TextSelection::WordSelect),
            ] {
                let ui = UiConfig {
                    keep_text_selection: Some(paired.into()),
                    double_click_action: Some("word_select".into()),
                    ..UiConfig::default()
                };
                prime(&ui);
                assert_eq!(
                    load_keep_text_selection(),
                    want,
                    "explicit keep_text_selection={paired} must win over double_click_action"
                );
            }
        })
        .join()
        .unwrap();
    }

    /// The remote `keep_text_selection_default` sets only the untouched default.
    /// It never overrides an explicit local choice and ignores unknown values.
    #[test]
    fn remote_keep_text_selection_default_sets_only_untouched_default() {
        std::thread::spawn(|| {
            // Absent or unrecognized: the compile-time default (flash) stands.
            set_keep_text_selection(TextSelection::Flash);
            apply_remote_keep_text_selection_default(None, &UiConfig::default());
            assert_eq!(load_keep_text_selection(), TextSelection::Flash);
            apply_remote_keep_text_selection_default(Some("nonsense"), &UiConfig::default());
            assert_eq!(load_keep_text_selection(), TextSelection::Flash);

            // With no user preference, a recognized value is adopted (word_select and hold)
            set_keep_text_selection(TextSelection::Flash);
            apply_remote_keep_text_selection_default(Some("word_select"), &UiConfig::default());
            assert_eq!(load_keep_text_selection(), TextSelection::WordSelect);
            set_keep_text_selection(TextSelection::Flash);
            apply_remote_keep_text_selection_default(Some("hold"), &UiConfig::default());
            assert_eq!(load_keep_text_selection(), TextSelection::Hold);

            // The user explicitly chose flash: the user wins over a remote value.
            set_keep_text_selection(TextSelection::Flash);
            let ui = UiConfig {
                keep_text_selection: Some("flash".into()),
                ..UiConfig::default()
            };
            apply_remote_keep_text_selection_default(Some("word_select"), &ui);
            assert_eq!(load_keep_text_selection(), TextSelection::Flash);
        })
        .join()
        .unwrap();
    }
}
