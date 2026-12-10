use super::mcp::Config;
use super::persist::update_config;
use anyhow::Result;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::time::UNIX_EPOCH;
use xai_grok_shared::ui_config::PiBuiltinTools;

// --------------------------------------------------------------------------- Settings helpers: typed disk-write wrappers for each setting
// All route through `update_config`, then `merge_section`, then `save_config` ---------------------------------------------------------------------------

// Process-wide cache for `[ui].follow_up_behavior == "steer"`. The shell agent is a separate process from the pager, so an in-process atomic updated in the pager never reaches the turn loop
// Key the cache on config.toml mtime instead A live settings write invalidates on the next safe-point drain (cheap stat; full parse only when the file changed) 0 = unknown, 1 = queue, 2 = steer.
const FOLLOW_UP_CACHE_UNKNOWN: u8 = 0;
const FOLLOW_UP_CACHE_QUEUE: u8 = 1;
const FOLLOW_UP_CACHE_STEER: u8 = 2;
static FOLLOW_UP_STEER_CACHE: AtomicU8 = AtomicU8::new(FOLLOW_UP_CACHE_UNKNOWN);
static FOLLOW_UP_STEER_MTIME_NS: AtomicU64 = AtomicU64::new(0);

/// Nanoseconds since epoch for the user `config.toml` mtime, or 0 if missing.
fn follow_up_config_mtime_ns() -> u64 {
    let path = crate::util::grok_home::grok_home().join("config.toml");
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0)
}

/// Update the hot-path Steer cache (same-process tests / after a local write).
pub fn set_follow_up_steer_cache(steer: bool) {
    FOLLOW_UP_STEER_CACHE.store(
        if steer {
            FOLLOW_UP_CACHE_STEER
        } else {
            FOLLOW_UP_CACHE_QUEUE
        },
        Ordering::Relaxed,
    );
    FOLLOW_UP_STEER_MTIME_NS.store(follow_up_config_mtime_ns(), Ordering::Relaxed);
}

/// Whether Steer is enabled in this process. Hits disk only when the cache is cold or the `config.toml` mtime has changed since the last resolve.
/// That lets the pager toggle Follow-up behavior live without restarting the shell agent. A failed effective-config load does not pin Queue: the previous cache is kept, or a cold failure returns false for this call only.
/// The cold failure writes neither QUEUE nor the mtime.
pub async fn follow_up_steer_enabled() -> bool {
    let mtime = follow_up_config_mtime_ns();
    let cached_mtime = FOLLOW_UP_STEER_MTIME_NS.load(Ordering::Relaxed);
    let cached = FOLLOW_UP_STEER_CACHE.load(Ordering::Relaxed);
    if cached != FOLLOW_UP_CACHE_UNKNOWN && mtime != 0 && mtime == cached_mtime {
        return cached == FOLLOW_UP_CACHE_STEER;
    }
    let root = match crate::config::load_effective_config() {
        Ok(root) => root,
        Err(_) => {
            // Transient load failure: do not cache Queue against this mtime.
            if cached != FOLLOW_UP_CACHE_UNKNOWN {
                return cached == FOLLOW_UP_CACHE_STEER;
            }
            return false;
        }
    };
    let enabled = super::load::load_config_from_toml(&root)
        .ui
        .follow_up_steer_enabled();
    FOLLOW_UP_STEER_CACHE.store(
        if enabled {
            FOLLOW_UP_CACHE_STEER
        } else {
            FOLLOW_UP_CACHE_QUEUE
        },
        Ordering::Relaxed,
    );
    FOLLOW_UP_STEER_MTIME_NS.store(mtime, Ordering::Relaxed);
    enabled
}

/// Persist `[ui].compact_mode` via `update_config`.
pub async fn set_compact_mode(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.compact_mode = value).await
}

/// Persist `[ui].show_timestamps` via `update_config`.
/// `UiConfig::show_timestamps` is `Option<bool>` (pager-side `None` means "use default"), so we wrap.
pub async fn set_show_timestamps(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.show_timestamps = Some(value)).await
}

/// Persist `[ui].show_timeline` via `update_config`.
/// The `Option<bool>` shape matches `show_timestamps`.
pub async fn set_show_timeline(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.show_timeline = Some(value)).await
}

pub async fn set_page_flip_on_send(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.page_flip_on_send = Some(value)).await
}

pub async fn set_confirm_before_rewind(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.confirm_before_rewind = Some(value)).await
}

/// Persist `[ui].combine_queued_prompts` via `update_config`.
pub async fn set_combine_queued_prompts(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.combine_queued_prompts = Some(value)).await
}

/// Persist `[ui].follow_up_behavior` (`"queue"` | `"steer"`).
pub async fn set_follow_up_behavior(value: String) -> Result<()> {
    // Keep the hot-path cache in sync before the disk write returns.
    set_follow_up_steer_cache(value == "steer");
    update_config(|cfg| cfg.ui.follow_up_behavior = Some(value)).await
}

/// Persist `[ui].cancel_turn_key` (`"esc"` | `"ctrl_c"`).
pub async fn set_cancel_turn_key(value: String) -> Result<()> {
    update_config(|cfg| cfg.ui.cancel_turn_key = Some(value)).await
}

/// Persist `[ui].simple_mode` via `update_config`.
/// The `Option<bool>` shape matches `show_timestamps`.
pub async fn set_simple_mode(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.simple_mode = Some(value)).await
}

/// Persist `[ui.contextual_hints].undo` via `update_config`.
/// The nested struct stays out of `config.toml` until a tip is toggled (`skip_serializing_if`).
pub async fn set_contextual_hint_undo(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.contextual_hints.undo = Some(value)).await
}

/// Persist `[ui.contextual_hints].plan_mode` via `update_config`.
pub async fn set_contextual_hint_plan_mode(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.contextual_hints.plan_mode = Some(value)).await
}

/// Persist `[ui.contextual_hints].image_input` via `update_config`.
pub async fn set_contextual_hint_image_input(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.contextual_hints.image_input = Some(value)).await
}

/// Persist `[ui.contextual_hints].send_now` via `update_config`.
pub async fn set_contextual_hint_send_now(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.contextual_hints.send_now = Some(value)).await
}

/// Persist `[ui.contextual_hints].small_screen` via `update_config`.
pub async fn set_contextual_hint_small_screen(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.contextual_hints.small_screen = Some(value)).await
}

/// Persist `[ui.contextual_hints].word_select` via `update_config`.
pub async fn set_contextual_hint_word_select(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.contextual_hints.word_select = Some(value)).await
}

/// Persist `[ui.contextual_hints].export_copy` via `update_config`.
pub async fn set_contextual_hint_export_copy(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.contextual_hints.export_copy = Some(value)).await
}

/// Persist `[ui.contextual_hints].ssh_wrap` via `update_config`.
pub async fn set_contextual_hint_ssh_wrap(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.contextual_hints.ssh_wrap = Some(value)).await
}

/// Persist `[ui].theme` via `update_config`.
/// Caller must pass the canonical theme name (`groknight`, `tokyonight`, `auto`, etc.).
pub async fn set_theme(value: String) -> Result<()> {
    update_config(|cfg| cfg.ui.theme = Some(value)).await
}

/// Persist `[ui].auto_dark_theme` via `update_config`.
/// `UiConfig::auto_dark_theme` is `Option<String>` holding a canonical theme name.
/// The pager's `load_auto_theme_config` filter rejects `auto` at read time to prevent a circular reference.
pub async fn set_auto_dark_theme(value: String) -> Result<()> {
    update_config(|cfg| cfg.ui.auto_dark_theme = Some(value)).await
}

/// Persist `[ui].auto_light_theme` via `update_config`.
/// The shape matches [`set_auto_dark_theme`].
pub async fn set_auto_light_theme(value: String) -> Result<()> {
    update_config(|cfg| cfg.ui.auto_light_theme = Some(value)).await
}

/// Maximum length (in bytes) accepted by [`set_default_model`].
/// It defends against callers bypassing catalog validation.
pub const MAX_DEFAULT_MODEL_LEN: usize = 256;

/// Persist `[models].default`. This is the only sanctioned writer of `models.default`. It routes through [`super::campaigns::persist_models_default`] so a user pick always dismisses an active campaign.
/// Do not persist `models.default` via raw `update_config`, or a campaign would keep overriding the user's choice. Caller must validate `value` against the model catalog first.
/// Empty string clears the field (falls back to remote/built-in default). Length over [`MAX_DEFAULT_MODEL_LEN`] returns `Err`.
pub async fn set_default_model(value: String) -> Result<()> {
    super::campaigns::persist_models_default(
        if value.is_empty() { None } else { Some(value) },
        None,
    )
    .await
}

/// Persist `[privacy].privacy_banner_acked` (RFC 3339 UTC dismiss time).
pub async fn set_privacy_banner_acked(acked_at_rfc3339: String) -> Result<()> {
    update_config(|cfg| {
        cfg.privacy.privacy_banner_acked = Some(acked_at_rfc3339);
    })
    .await
}

/// Persist `[telemetry].trace_upload`.
pub async fn set_trace_upload(value: bool) -> Result<()> {
    update_config(|cfg| {
        cfg.telemetry.trace_upload = Some(value);
    })
    .await
}

/// Persist `[features].feedback_trace_card`.
pub async fn set_feedback_trace_card(value: bool) -> Result<()> {
    update_config(|cfg| {
        cfg.features.feedback_trace_card = Some(value);
    })
    .await
}

/// Persist `[ui].fork_secondary_model` via `update_config`. Caller must validate against the model catalog. Empty string restores the built-in default. A length over [`MAX_DEFAULT_MODEL_LEN`] returns `Err`.
pub async fn set_fork_secondary_model(value: String) -> Result<()> {
    if value.len() > MAX_DEFAULT_MODEL_LEN {
        anyhow::bail!(
            "fork_secondary_model name too long ({} > {} bytes)",
            value.len(),
            MAX_DEFAULT_MODEL_LEN
        );
    }
    update_config(|cfg| {
        cfg.ui.fork_secondary_model = if value.is_empty() {
            crate::models::default_model().to_string()
        } else {
            value
        };
    })
    .await
}

/// Persist `[ui].recap_model` via `update_config`.
///
/// Empty string clears the override (use active session model).
pub async fn set_recap_model(value: String) -> Result<()> {
    set_named_model_override("recap_model", value, |cfg, v| cfg.ui.recap_model = v).await
}

pub async fn set_recap_model_2(value: String) -> Result<()> {
    set_named_model_override("recap_model_2", value, |cfg, v| cfg.ui.recap_model_2 = v).await
}

pub async fn set_recap_model_3(value: String) -> Result<()> {
    set_named_model_override("recap_model_3", value, |cfg, v| cfg.ui.recap_model_3 = v).await
}

pub async fn set_btw_model(value: String) -> Result<()> {
    set_named_model_override("btw_model", value, |cfg, v| cfg.ui.btw_model = v).await
}

pub async fn set_btw_model_2(value: String) -> Result<()> {
    set_named_model_override("btw_model_2", value, |cfg, v| cfg.ui.btw_model_2 = v).await
}

pub async fn set_btw_model_3(value: String) -> Result<()> {
    set_named_model_override("btw_model_3", value, |cfg, v| cfg.ui.btw_model_3 = v).await
}

async fn set_named_model_override(
    key: &str,
    value: String,
    assign: impl FnOnce(&mut Config, String),
) -> Result<()> {
    if value.len() > MAX_DEFAULT_MODEL_LEN {
        anyhow::bail!(
            "{key} name too long ({} > {} bytes)",
            value.len(),
            MAX_DEFAULT_MODEL_LEN
        );
    }
    update_config(|cfg| {
        assign(cfg, value);
    })
    .await
}

/// Persist `[ui].session_recap` (auto return-from-away recap toggle).
pub async fn set_session_recap(value: bool) -> Result<()> {
    update_config(|cfg| {
        cfg.ui.session_recap = Some(value);
    })
    .await
}

/// Persist `[ui].recap_mermaid` (optional Markdown Mermaid in recap output).
pub async fn set_recap_mermaid(value: bool) -> Result<()> {
    update_config(|cfg| {
        cfg.ui.recap_mermaid = Some(value);
    })
    .await
}

/// Persist `[ui].progress_bar` (OSC 9;4 terminal-tab progress indicators).
pub async fn set_progress_bar(value: bool) -> Result<()> {
    update_config(|cfg| {
        cfg.ui.progress_bar = Some(value);
    })
    .await
}

/// Persist `[ui].remote_tui_footer` (experimental Remote TUI footer).
pub async fn set_remote_tui_footer(value: bool) -> Result<()> {
    update_config(|cfg| {
        cfg.ui.remote_tui_footer = Some(value);
    })
    .await
}

/// Persist the `grok-pi` F2 selection of Pi built-in tools. Pi applies this
/// only in its external profile, so normal Grok sessions are unaffected.
pub async fn set_pi_builtin_tools(value: PiBuiltinTools) -> Result<()> {
    update_config(|cfg| cfg.ui.pi_builtin_tools = value).await
}

/// Persist the grok-pi Bash/Eval bridge master switch.
pub async fn set_pi_bash(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.pi_bash = value).await
}

/// Persist the grok-pi Eval bridge generation (`v1` or `v2`).
pub async fn set_pi_eval(value: String) -> Result<()> {
    update_config(|cfg| cfg.ui.pi_eval = value).await
}

/// Persist the Eval v2 language selector (`js`, `py`, or `all`).
pub async fn set_pi_eval_v2_language(value: String) -> Result<()> {
    update_config(|cfg| cfg.ui.pi_eval_v2_language = value).await
}

/// Persist the Eval v2 presentation mode (`effects` or `legacy`).
pub async fn set_pi_eval_v2_display_mode(value: String) -> Result<()> {
    update_config(|cfg| cfg.ui.pi_eval_v2_display_mode = value).await
}

/// Persist the grok-pi Eval v2 isolation mode.
pub async fn set_pi_eval_v2_only(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.pi_eval_v2_only = value).await
}

/// Persist the opt-in Eval v2-only MCP facade.
pub async fn set_pi_eval_mcp(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.pi_eval_mcp = value).await
}

/// Persist the opt-in OMP shell backend (`PI_GROK_BASH_BACKEND=omp`) for grok-pi.
pub async fn set_pi_omp_shell(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.pi_omp_shell = value).await
}

/// Persist the optional PSM SQLite session-index preference for grok-pi.
pub async fn set_psm_resume_index(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.psm_resume_index = value).await
}

/// Persist `[ui].pi_tree_file_rollback` via `update_config`.
pub async fn set_pi_tree_file_rollback(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.pi_tree_file_rollback = value).await
}

/// Persist `[ui].pi_tree_skip_summary_prompt` via `update_config`.
pub async fn set_pi_tree_skip_summary_prompt(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.pi_tree_skip_summary_prompt = value).await
}

/// Persist a registered host-feature bool through its typed UiConfig binding.
pub async fn set_host_feature_bool(
    key: crate::host_features::HostFeatureKey,
    value: bool,
) -> Result<()> {
    let spec = crate::host_features::feature_spec(key)
        .ok_or_else(|| anyhow::anyhow!("unknown host feature: {}", key.as_str()))?;
    update_config(move |cfg| spec.set_bool(&mut cfg.ui, value)).await
}

/// Persist `[ui].pi_ask_user_question_notifications` via `update_config`.
pub async fn set_pi_ask_user_question_notifications(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.pi_ask_user_question_notifications = value).await
}

/// Persist `[ui].pi_keep_multi_agent` via `update_config`.
pub async fn set_pi_keep_multi_agent(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.pi_keep_multi_agent = value).await
}

/// Persist `[ui].pi_cache_graph` via `update_config`.
pub async fn set_pi_cache_graph(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.pi_cache_graph = value).await
}

/// Persist `[ui].pi_config_skill` via `update_config`.
pub async fn set_pi_config_skill(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.pi_config_skill = value).await
}

/// Persist `[ui].pi_user_markdown` via `update_config`.
pub async fn set_pi_user_markdown(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.pi_user_markdown = value).await
}

/// Persist `[ui].pi_at_search_hidden` via `update_config`.
pub async fn set_pi_at_search_hidden(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.pi_at_search_hidden = value).await
}

/// Persist `[ui].show_other_tool_args` via `update_config`.
pub async fn set_show_other_tool_args(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.show_other_tool_args = value).await
}

/// Persist `[ui].review_file_tree` via `update_config`.
pub async fn set_review_file_tree(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.review_file_tree = value).await
}

/// Persist `[ui].review_include_reads` via `update_config`.
pub async fn set_review_include_reads(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.review_include_reads = value).await
}

/// Persist `[ui].pi_custom_tool_renderer` via `update_config`.
pub async fn set_pi_custom_tool_renderer(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.pi_custom_tool_renderer = value).await
}

/// Bounds for [`set_max_thoughts_width`].
/// They mirror the pager's registry consts; a CI test pins the agreement.
const MAX_THOUGHTS_WIDTH_SHELL_MIN: i64 = 40;
const MAX_THOUGHTS_WIDTH_SHELL_MAX: i64 = 500;

/// Persist `[ui].max_thoughts_width` via `update_config`.
/// Defensively clamps to `[40, 500]` at the shell boundary.
pub async fn set_max_thoughts_width(value: i64) -> Result<()> {
    let clamped = value.clamp(MAX_THOUGHTS_WIDTH_SHELL_MIN, MAX_THOUGHTS_WIDTH_SHELL_MAX) as u16;
    update_config(|cfg| cfg.ui.max_thoughts_width = clamped).await
}

/// Persist `[ui].scroll_speed` via `update_config`.
/// Defensively clamps to `[1, 100]` at the shell boundary.
pub async fn set_scroll_speed(value: i64) -> Result<()> {
    let clamped = value.clamp(1, 100) as u8;
    update_config(|cfg| cfg.ui.scroll_speed = Some(clamped)).await
}

/// Persist `[ui].scroll_mode` (`auto` | `wheel` | `trackpad`) via `update_config`.
pub async fn set_scroll_mode(value: String) -> Result<()> {
    update_config(|cfg| cfg.ui.scroll_mode = Some(value)).await
}

/// Persist `[ui].invert_scroll` via `update_config`.
pub async fn set_invert_scroll(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.invert_scroll = Some(value)).await
}

/// Persist `[ui.display_refresh].auto_cadence_enabled` via `update_config`.
/// It writes only the nested field and does not replace the whole `display_refresh` object.
pub async fn set_display_refresh_auto_cadence(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.display_refresh.auto_cadence_enabled = Some(value)).await
}

/// Persist `[ui].scroll_lines` via `update_config`.
/// Defensively clamps to `[1, 10]` at the shell boundary.
pub async fn set_scroll_lines(value: i64) -> Result<()> {
    let clamped = value.clamp(1, 10) as u8;
    update_config(|cfg| cfg.ui.scroll_lines = Some(clamped)).await
}

/// Persist `[ui].vim_mode` via `update_config`.
pub async fn set_vim_mode(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.vim_mode = Some(value)).await
}

/// Persist `[ui].remember_tool_approvals` via `update_config`.
pub async fn set_remember_tool_approvals(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.remember_tool_approvals = Some(value)).await
}

/// Persist visibility of status tool calls.
pub async fn set_show_status_tool_calls(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.show_status_tool_calls = Some(value)).await
}

/// Persist `[ui].show_thinking_blocks` via `update_config`.
pub async fn set_show_thinking_blocks(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.show_thinking_blocks = Some(value)).await
}

/// Persist `[ui].collapse_thinking_blocks` via `update_config`.
pub async fn set_collapse_thinking_blocks(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.collapse_thinking_blocks = Some(value)).await
}

/// Persist `[ui].thinking_stream_mode` (`inline` | `single_line` | `height_hold`).
pub async fn set_thinking_stream_mode(value: String) -> Result<()> {
    anyhow::ensure!(
        xai_grok_shared::ui_config::ThinkingStreamMode::from_canonical(&value).is_some(),
        "invalid thinking stream mode"
    );
    update_config(|cfg| cfg.ui.thinking_stream_mode = Some(value)).await
}

/// Persist `[ui].thinking_border_colors` via `update_config`.
pub async fn set_thinking_border_colors(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.thinking_border_colors = Some(value)).await
}

/// Persist `[ui].prompt_suggestions` via `update_config`.
pub async fn set_prompt_suggestions(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.prompt_suggestions = Some(value)).await
}

/// Persist `[toolset.ask_user_question].timeout_enabled` via `update_config` (the user tier of the shell's tiered resolver).
/// The effective value is re-resolved at agent build.
pub async fn set_ask_user_question_timeout_enabled(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ask_user_question.timeout_enabled = Some(value)).await
}

/// Persist `[ui].tool_call_density` via `update_config`.
pub async fn set_tool_call_density(value: String) -> Result<()> {
    update_config(|cfg| cfg.ui.tool_call_density = Some(value)).await
}

/// Persist `[ui].codemode_expanded_by_default` via `update_config`.
pub async fn set_codemode_expanded_by_default(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.codemode_expanded_by_default = Some(value)).await
}

/// Persist `[ui].ctrl_o_tool_expansion` (`write_edit` | `all_tools`).
pub async fn set_ctrl_o_tool_expansion(value: String) -> Result<()> {
    update_config(|cfg| cfg.ui.ctrl_o_tool_expansion = Some(value)).await
}

/// Persist `[ui].tool_card_click_action`.
pub async fn set_tool_card_click_action(value: String) -> Result<()> {
    anyhow::ensure!(
        xai_grok_shared::ui_config::ToolCardClickAction::from_canonical(&value).is_some(),
        "invalid tool card click action"
    );
    update_config(|cfg| cfg.ui.tool_card_click_action = Some(value)).await
}

/// Persist `[ui].timeline_haptics` (`off` | `light` | `medium` | `strong`).
pub async fn set_timeline_haptics(value: String) -> Result<()> {
    anyhow::ensure!(
        xai_grok_shared::ui_config::TimelineHapticStrength::from_canonical(&value).is_some(),
        "invalid timeline haptic strength"
    );
    update_config(|cfg| cfg.ui.timeline_haptics = Some(value)).await
}

/// Persist `[ui].pi_bash_run_display`.
pub async fn set_pi_bash_run_display(value: String) -> Result<()> {
    update_config(|cfg| cfg.ui.pi_bash_run_display = Some(value)).await
}

/// Persist `[ui].pi_bash_command_format` via `update_config`.
pub async fn set_pi_bash_command_format(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.pi_bash_command_format = value).await
}

/// Persist `[ui].write_edit_hover_popups` via `update_config`.
pub async fn set_write_edit_hover_popups(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.write_edit_hover_popups = value).await
}

/// Persist `[ui].keep_text_selection` (`flash` | `hold` | `word_select`).
/// Clears the legacy `selection_highlight_duration_ms` and the retired `double_click_action` keys it supersedes so the two can never drift.
/// This makes any Settings write a one-shot disk migration away from the legacy keys.
pub async fn set_keep_text_selection(value: String) -> Result<()> {
    update_config(|cfg| {
        cfg.ui.keep_text_selection = Some(value);
        cfg.ui.selection_highlight_duration_ms = None;
        cfg.ui.double_click_action = None;
    })
    .await
}

/// Persist `[ui].render_mermaid` via `update_config`.
/// Value is one of the canonical strings `auto` | `on` | `off`.
pub async fn set_render_mermaid(value: String) -> Result<()> {
    update_config(|cfg| cfg.ui.render_mermaid = Some(value)).await
}

/// Persist `[ui].hunk_tracker_mode` via `update_config`.
/// Value is one of the canonical strings `agent_only` | `all_dirty` | `off`.
/// Restart-required: the mode is read once at connect time.
pub async fn set_hunk_tracker_mode(value: String) -> Result<()> {
    update_config(|cfg| cfg.ui.hunk_tracker_mode = Some(value)).await
}

/// Persist `[ui].voice_capture_mode` via `update_config`.
/// Value is one of the canonical strings `toggle` | `hold`.
pub async fn set_voice_capture_mode(value: String) -> Result<()> {
    update_config(|cfg| cfg.ui.voice_capture_mode = Some(value)).await
}

/// Persist `[ui].voice_stt_language` via `update_config`.
/// Value is a canonical language code from the settings catalog (`en`, `es`, …) or `auto` (system locale, falling back to English).
pub async fn set_voice_stt_language(value: String) -> Result<()> {
    update_config(|cfg| cfg.ui.voice_stt_language = Some(value)).await
}

/// Persist `[ui].voice_keybind_enabled` via `update_config`.
/// When `false` the Ctrl+Space / F8 voice chord is ignored (`/voice` still works).
pub async fn set_voice_keybind_enabled(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.voice_keybind_enabled = Some(value)).await
}

/// Persist `[ui].default_selected_permission` via `update_config`.
/// Value is one of the canonical strings from `DEFAULT_SELECTED_PERMISSION_CHOICES` (`default` | `allow_once` | `allow_always` | `reject`).
/// `default` is the "no preselection" sentinel.
pub async fn set_default_selected_permission(value: String) -> Result<()> {
    update_config(|cfg| cfg.ui.default_selected_permission = Some(value)).await
}

/// Persist `[ui].cancel_subagents_on_turn_cancel` via `update_config`.
/// Canonical values: `ask` (clear / prompt each time), `always_stop`, `always_continue`.
pub async fn set_cancel_subagents_on_turn_cancel(value: String) -> Result<()> {
    update_config(|cfg| {
        cfg.ui.cancel_subagents_on_turn_cancel = if value == "ask" { None } else { Some(value) };
    })
    .await
}

/// Persist `[ui].skip_welcome`. Restart-required: startup picks the landing view once.
pub async fn set_skip_welcome(value: bool) -> Result<()> {
    update_config(|cfg| cfg.ui.skip_welcome = Some(value)).await
}

/// Persist `[ui].screen_mode` (`fullscreen` | `minimal`). Empty clears the key.
pub async fn set_screen_mode(value: String) -> Result<()> {
    update_config(|cfg| {
        cfg.ui.screen_mode = if value.is_empty() { None } else { Some(value) };
    })
    .await
}

/// Persist `[cli].show_tips` via `update_config`.
/// Restart-required: `resolve_tips` reads this once at startup.
pub async fn set_show_tips(value: bool) -> Result<()> {
    update_config(|cfg| cfg.cli.show_tips = Some(value)).await
}

/// Persist `[cli].auto_update` via `update_config`.
/// Restart-required: auto-update check fires once on startup.
pub async fn set_auto_update(value: bool) -> Result<()> {
    update_config(|cfg| cfg.cli.auto_update = Some(value)).await
}
