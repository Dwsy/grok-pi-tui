//! Individual setting setters with persistence effects and toasts.

use super::ui::{refresh_open_settings_modals, save_success_toast};
use crate::app::actions::{Effect, PiBuiltinTool};
use crate::app::app_view::{ActiveView, AppView};
use agent_client_protocol as acp;

/// Set multiline input mode: swap Enter and Shift+Enter behavior.
/// PAGER-OWNED: ephemeral, no `Effect::PersistSetting`.
/// On the agent view this is per-session (`AgentView::multiline_mode`); on the dashboard it lives on `DashboardState::multiline_mode`.
pub(in crate::app::dispatch) fn set_multiline_mode(app: &mut AppView, new: bool) -> Vec<Effect> {
    if matches!(app.active_view, ActiveView::AgentDashboard) {
        let Some(d) = app.dashboard.as_mut() else {
            return vec![];
        };
        if d.multiline_mode == new {
            return vec![];
        }
        d.multiline_mode = new;
        tracing::info!(
            target: "settings",
            key = "multiline_mode",
            value = new,
            surface = "dashboard",
            "setting changed",
        );
        app.show_toast(&save_success_toast("Multiline", new));
        return vec![];
    }

    let ActiveView::Agent(id) = app.active_view else {
        return vec![];
    };
    let Some(agent) = app.agents.get_mut(&id) else {
        return vec![];
    };
    if agent.multiline_mode == new {
        return vec![];
    }
    agent.multiline_mode = new;
    // Refresh modal snapshot so the indicator reflects the new value.
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "multiline_mode",
        value = new,
        "setting changed",
    );
    app.show_toast(&save_success_toast("Multiline", new));
    vec![]
}

/// State-only mutation for `render_mermaid`: update the process-wide cache so every block picks up the new value on the next frame.
/// Rendering reads only the cache; the disk write goes through `PersistSetting`.
pub(super) fn set_render_mermaid_inner(kind: crate::appearance::RenderMermaid) {
    crate::appearance::cache::set_render_mermaid(kind);
}

/// Set how ` ```mermaid ` code blocks render (auto/on/off).
/// SHELL-OWNED: persisted to `[ui].render_mermaid` via `Effect::PersistSetting` (parity with `vim_mode`).
/// The cache mirror is updated optimistically.
pub(in crate::app::dispatch) fn set_render_mermaid(
    app: &mut AppView,
    kind: crate::appearance::RenderMermaid,
) -> Vec<Effect> {
    let prev = crate::appearance::cache::load_render_mermaid();
    if prev == kind {
        return vec![];
    }
    set_render_mermaid_inner(kind);
    // Refresh modal snapshot so the picker reflects the new value.
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "render_mermaid",
        value = kind.as_canonical(),
        "setting changed",
    );
    app.show_toast(&format!("\u{2713} Mermaid: {}", kind.as_canonical()));
    vec![Effect::PersistSetting {
        key: "render_mermaid",
        value: crate::settings::SettingValue::Enum(kind.as_canonical()),
        rollback_value: crate::settings::SettingValue::Enum(prev.as_canonical()),
    }]
}

/// Mirror the canonical mode into `app.current_ui` so `current_value_for` stays in sync.
/// Called by the commit path AND by [`apply_setting_rollback`](super::ui::apply_setting_rollback).
pub(super) fn set_hunk_tracker_mode_inner(app: &mut AppView, canonical: &str) {
    app.current_ui.hunk_tracker_mode = Some(canonical.to_string());
}

pub(super) fn set_screen_mode_inner(app: &mut AppView, canonical: &str) {
    app.current_ui.screen_mode = Some(canonical.to_string());
}

/// Persist `[ui].screen_mode` (`fullscreen` | `minimal`). Restart-required.
/// Choosing Fullscreen when missing must still write.
/// Otherwise legacy pager.toml / leaky-terminal paths can keep applying after the user confirmed Fullscreen.
pub(in crate::app::dispatch) fn set_screen_mode(app: &mut AppView, value: String) -> Vec<Effect> {
    let canonical = crate::settings::canonical_screen_mode(Some(&value));
    let prev_raw = app.current_ui.screen_mode.as_deref();
    let prev = crate::settings::canonical_screen_mode(prev_raw);
    if screen_mode_raw_matches_canonical(prev_raw, canonical) {
        return vec![];
    }
    set_screen_mode_inner(app, canonical);
    refresh_open_settings_modals(app);
    tracing::info!(target: "settings", key = "screen_mode", value = canonical, "setting changed");
    app.show_toast(&format!(
        "\u{2713} Screen mode: {canonical} (restart to apply)"
    ));
    vec![Effect::PersistSetting {
        key: "screen_mode",
        value: crate::settings::SettingValue::Enum(canonical),
        rollback_value: crate::settings::SettingValue::Enum(prev),
    }]
}

fn screen_mode_raw_matches_canonical(raw: Option<&str>, canonical: &str) -> bool {
    let Some(raw) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    match canonical {
        "minimal" => raw.eq_ignore_ascii_case("minimal"),
        "fullscreen" => raw.eq_ignore_ascii_case("fullscreen") || raw.eq_ignore_ascii_case("full"),
        _ => false,
    }
}

/// Set the hunk-tracker mode (registry-driven path).
/// SHELL-owned, restart-required: persists to `[ui].hunk_tracker_mode` via `Effect::PersistSetting`.
/// The agent re-reads the mode only on the next session connect, so the toast cues a restart.
pub(in crate::app::dispatch) fn set_hunk_tracker_mode(
    app: &mut AppView,
    value: String,
) -> Vec<Effect> {
    let canonical = crate::settings::canonical_hunk_tracker_mode(Some(&value));
    let prev =
        crate::settings::canonical_hunk_tracker_mode(app.current_ui.hunk_tracker_mode.as_deref());
    if prev == canonical {
        return vec![];
    }
    set_hunk_tracker_mode_inner(app, canonical);
    refresh_open_settings_modals(app);
    tracing::info!(target: "settings", key = "hunk_tracker_mode", value = canonical, "setting changed");
    app.show_toast(&format!(
        "\u{2713} Hunk tracker: {canonical} (restart to apply)"
    ));
    vec![Effect::PersistSetting {
        key: "hunk_tracker_mode",
        value: crate::settings::SettingValue::Enum(canonical),
        rollback_value: crate::settings::SettingValue::Enum(prev),
    }]
}

/// Mirror the canonical voice-capture mode into `app.current_ui` so `current_value_for` stays in sync.
/// Called by the commit path AND by [`apply_setting_rollback`](super::ui::apply_setting_rollback).
pub(super) fn set_voice_capture_mode_inner(app: &mut AppView, canonical: &str) {
    app.current_ui.voice_capture_mode = Some(canonical.to_string());
}

/// Set the voice-capture mode (`toggle` | `hold`).
/// SHELL-owned; persists to `[ui].voice_capture_mode` via `Effect::PersistSetting`.
/// The event loop reads the live value, so it takes effect on the next Ctrl+Space press (no restart).
pub(in crate::app::dispatch) fn set_voice_capture_mode(
    app: &mut AppView,
    value: String,
) -> Vec<Effect> {
    let canonical = crate::settings::canonical_voice_capture_mode(Some(&value));
    let prev =
        crate::settings::canonical_voice_capture_mode(app.current_ui.voice_capture_mode.as_deref());
    if prev == canonical {
        return vec![];
    }
    set_voice_capture_mode_inner(app, canonical);
    refresh_open_settings_modals(app);
    tracing::info!(target: "settings", key = "voice_capture_mode", value = canonical, "setting changed");
    app.show_toast(&format!("\u{2713} Voice capture: {canonical}"));
    vec![Effect::PersistSetting {
        key: "voice_capture_mode",
        value: crate::settings::SettingValue::Enum(canonical),
        rollback_value: crate::settings::SettingValue::Enum(prev),
    }]
}

/// Mirror the voice-shortcut gate into `app.current_ui` and the process-global mirror.
/// The event-loop chord intercept reads the former live; key routing and view code without an `AppView` read the latter.
/// Called by the commit path AND by [`apply_setting_rollback`](super::ui::apply_setting_rollback).
pub(super) fn set_voice_keybind_enabled_inner(app: &mut AppView, new: bool) {
    app.current_ui.voice_keybind_enabled = Some(new);
    crate::app::VOICE_KEYBIND_ENABLED.store(new, std::sync::atomic::Ordering::Release);
}

/// Enable/disable the Ctrl+Space / F8 voice shortcut.
/// SHELL-owned; persists to `[ui].voice_keybind_enabled` via `Effect::PersistSetting`.
/// Only the chord is gated: `/voice`, Esc while listening, and the recording-row `[stop]` keep working.
pub(in crate::app::dispatch) fn set_voice_keybind_enabled(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    let prev_state = app.current_ui.voice_keybind_enabled;
    let prev_effective = prev_state.unwrap_or(true);
    if prev_effective == new && prev_state.is_some() {
        return vec![];
    }
    set_voice_keybind_enabled_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(target: "settings", key = "voice_keybind_enabled", value = new, "setting changed");
    app.show_toast(&save_success_toast("Voice shortcut", new));
    vec![Effect::PersistSetting {
        key: "voice_keybind_enabled",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev_effective),
    }]
}

/// Mirror the STT language preference into `app.current_ui` and `app.voice_config.language`.
/// The value may be the client-only `"auto"` sentinel; the voice crate resolves it at connect time.
/// Called by the commit path AND by [`apply_setting_rollback`].
pub(super) fn set_voice_stt_language_inner(app: &mut AppView, canonical: &str) {
    // Whether the effective language actually changes
    // Re-pinning an unset or non-canonical `[ui]` mirror to the language already in effect must not recycle the pipeline
    // That would cut off active dictation for nothing
    let language_changed =
        crate::settings::canonical_voice_stt_language(Some(&app.voice_config.language))
            != canonical;
    app.current_ui.voice_stt_language = Some(canonical.to_string());
    // Store the preference, not the resolved wire code, so `auto` re-resolves from the locale on each STT connect
    app.voice_config.language = canonical.to_string();
    // A running pipeline holds the VoiceConfig it was spawned with Shut it down so the next capture starts one with the new language (the event loop respawns lazily whenever `voice_cmd_tx` is None)
    // Shut it down so the next capture starts one with the new language (the event loop respawns lazily whenever `voice_cmd_tx` is None)
    // Tear down any in-flight session first so the mic indicator clears immediately and the pipeline's channel-close is not misreported as "pipeline ended"
    if language_changed && let Some(tx) = app.voice_cmd_tx.take() {
        app.voice_reset();
        let _ = tx.try_send(xai_grok_voice::VoiceCommand::Shutdown);
    }
}

/// Set the voice STT language.
/// SHELL-owned; persists to `[ui].voice_stt_language` via `Effect::PersistSetting`.
/// Live-applied to `voice_config` so the next capture picks it up (no restart).
pub(in crate::app::dispatch) fn set_voice_stt_language(
    app: &mut AppView,
    value: String,
) -> Vec<Effect> {
    let canonical = crate::settings::canonical_voice_stt_language(Some(&value));
    // `prev` is the live effective language so a failed persist rolls back to what's actually in effect
    let prev = crate::settings::canonical_voice_stt_language(Some(&app.voice_config.language));
    if prev == canonical && app.current_ui.voice_stt_language.as_deref() == Some(canonical) {
        return vec![];
    }
    set_voice_stt_language_inner(app, canonical);
    refresh_open_settings_modals(app);
    let effective = xai_grok_voice::language_for_api(canonical);
    tracing::info!(
        target: "settings",
        key = "voice_stt_language",
        value = canonical,
        effective,
        "setting changed"
    );
    let toast = if canonical == xai_grok_voice::STT_LANGUAGE_AUTO {
        format!("\u{2713} Voice language: System ({effective})")
    } else {
        let name = xai_grok_voice::stt_language_by_code(canonical).map_or(canonical, |l| l.name);
        format!("\u{2713} Voice language: {name}")
    };
    app.show_toast(&toast);
    vec![Effect::PersistSetting {
        key: "voice_stt_language",
        value: crate::settings::SettingValue::Enum(canonical),
        rollback_value: crate::settings::SettingValue::Enum(prev),
    }]
}

/// State-only mutation for `vim_mode`.
/// Propagates to every in-process agent so background subagents and side panes pick up the change without restart.
/// The cache mirror lets new agents created later read the same value via `cache::load_vim_mode()` in `AgentView::new`.
pub(super) fn set_vim_mode_inner(app: &mut AppView, new: bool) {
    for agent in app.agents.values_mut() {
        // Recursive so open subagent views also pick up the change; otherwise their scrollback j/k stay in the vim-OFF fallback
        agent.set_vim_mode_recursive(new);
    }
    crate::appearance::cache::set_vim_mode(new);
}

/// Set vim-mode scrollback keybindings (registry-driven path).
/// SHELL-OWNED: persisted to `[ui].vim_mode` in config.toml via `Effect::PersistSetting`.
/// Propagates to every in-process agent.
pub(in crate::app::dispatch) fn set_vim_mode(app: &mut AppView, new: bool) -> Vec<Effect> {
    let prev = crate::appearance::cache::load_vim_mode();
    if prev == new && app.agents.values().all(|a| a.vim_mode == new) {
        return vec![];
    }
    set_vim_mode_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "vim_mode",
        value = new,
        "setting changed",
    );
    app.show_toast(&save_success_toast("Vim scrollback", new));
    vec![Effect::PersistSetting {
        key: "vim_mode",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev),
    }]
}

/// Mirror the user-config layer in `current_ui` so the modal reflects it (the effective gate is resolved shell-side at session spawn).
pub(super) fn set_remember_tool_approvals_inner(app: &mut AppView, new: bool) {
    app.current_ui.remember_tool_approvals = Some(new);
}

/// SHELL-owned setter for `remember_tool_approvals`; persists via `Effect::PersistSetting`.
/// Applies to new sessions (restart-required).
pub(in crate::app::dispatch) fn set_remember_tool_approvals(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    let prev_state = app.current_ui.remember_tool_approvals;
    let prev_effective = prev_state.unwrap_or(false);
    if prev_effective == new && prev_state.is_some() {
        return vec![];
    }
    set_remember_tool_approvals_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "remember_tool_approvals",
        value = new,
        "setting changed",
    );
    app.show_toast(&format!(
        "{} (restart to apply)",
        save_success_toast("Remember tool approvals", new),
    ));
    vec![Effect::PersistSetting {
        key: "remember_tool_approvals",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev_effective),
    }]
}

/// Mirror the just-written TOML value in `app` so the modal reflects it (the effective timeout is re-resolved shell-side at agent build).
pub(super) fn set_ask_user_question_timeout_enabled_inner(app: &mut AppView, new: bool) {
    app.ask_user_question_timeout_enabled = Some(new);
}

/// SHELL-owned setter for the ask_user_question timeout gate; persists via `Effect::PersistSetting`.
/// Applies to new sessions (restart-required).
pub(in crate::app::dispatch) fn set_ask_user_question_timeout_enabled(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    use xai_grok_tools::implementations::grok_build::ask_user_question;
    let prev_state = app.ask_user_question_timeout_enabled;
    let prev_effective =
        prev_state.unwrap_or(ask_user_question::DEFAULT_ASK_USER_QUESTION_TIMEOUT_ENABLED);
    if prev_effective == new && prev_state.is_some() {
        return vec![];
    }
    set_ask_user_question_timeout_enabled_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "toolset.ask_user_question.timeout_enabled",
        value = new,
        "setting changed",
    );
    app.show_toast(&format!(
        "{} (restart to apply)",
        save_success_toast("Ask-Question timeout", new),
    ));
    vec![Effect::PersistSetting {
        key: "toolset.ask_user_question.timeout_enabled",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev_effective),
    }]
}

pub(in crate::app::dispatch) fn set_show_status_tool_calls(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    let prev = crate::appearance::cache::load_show_status_tool_calls();
    if prev == new {
        return vec![];
    }
    crate::appearance::cache::set_show_status_tool_calls(new);
    refresh_open_settings_modals(app);
    app.show_toast(&save_success_toast("Status tool calls", new));
    vec![Effect::PersistSetting {
        key: "show_status_tool_calls",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev),
    }]
}

pub(super) fn set_show_thinking_blocks_inner(app: &mut AppView, new: bool) {
    crate::appearance::cache::set_show_thinking_blocks(new);
    // Thinking visibility reshapes verb-group runs (shown thoughts claim into folds) AND dense N-more runs (hidden thoughts stop counting toward truncation)
    // Expansion ids therefore describe the OLD grouping shape even with `group_tool_verbs` off; drop them like `set_group_tool_verbs_inner`
    for agent in app.agents.values_mut() {
        agent.scrollback.clear_group_expansion();
        agent.scrollback.invalidate_heights();
        for child in agent.subagent_views.values_mut() {
            child.scrollback.clear_group_expansion();
            child.scrollback.invalidate_heights();
        }
    }
}

/// Set whether agent thinking blocks appear in scrollback.
/// SHELL-OWNED: cache mirror and `[ui].show_thinking_blocks` via `Effect::PersistSetting`.
/// Live hide/show: layout treats thinking as zero-height when off, and the create gate still skips new thinking while off.
pub(in crate::app::dispatch) fn set_show_thinking_blocks(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    let prev = crate::appearance::cache::load_show_thinking_blocks();
    if prev == new {
        return vec![];
    }
    set_show_thinking_blocks_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "show_thinking_blocks",
        value = new,
        "setting changed",
    );
    app.show_toast(&save_success_toast("Thinking blocks", new));
    vec![Effect::PersistSetting {
        key: "show_thinking_blocks",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev),
    }]
}

pub(super) fn set_thinking_border_colors_inner(new: bool) {
    crate::appearance::cache::set_thinking_border_colors(new);
}

/// Set whether thinking blocks stay folded while the agent is working.
/// SHELL-OWNED: cache mirror and `[ui].collapse_thinking_blocks` via `Effect::PersistSetting`.
pub(super) fn set_collapse_thinking_blocks_inner(app: &mut AppView, new: bool) {
    let prev = crate::appearance::cache::load_collapse_thinking_blocks();
    crate::appearance::cache::set_collapse_thinking_blocks(new);
    if prev == new {
        return;
    }
    // The fold shape of every thinking block changed, so the transcript's heights and
    // group expansion no longer describe the rendered rows.
    for agent in app.agents.values_mut() {
        agent
            .scrollback
            .apply_collapse_thinking_blocks_flip(new);
        for child in agent.subagent_views.values_mut() {
            child
                .scrollback
                .apply_collapse_thinking_blocks_flip(new);
        }
    }
}

/// Set whether thinking blocks stay folded while the agent is working.
/// SHELL-OWNED: cache mirror and `[ui].collapse_thinking_blocks` via `Effect::PersistSetting`.
pub(in crate::app::dispatch) fn set_collapse_thinking_blocks(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    let prev = crate::appearance::cache::load_collapse_thinking_blocks();
    if prev == new {
        return vec![];
    }
    set_collapse_thinking_blocks_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "collapse_thinking_blocks",
        value = new,
        "setting changed",
    );
    app.show_toast(&save_success_toast("Collapse thinking blocks", new));
    vec![Effect::PersistSetting {
        key: "collapse_thinking_blocks",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev),
    }]
}

/// Apply a live thinking stream mode to the cache, UI snapshot, and every agent's scrollback.
pub(super) fn set_thinking_stream_mode_inner(
    app: &mut AppView,
    new: crate::appearance::cache::ThinkingStreamMode,
) {
    let prev = crate::appearance::cache::load_thinking_stream_mode();
    crate::appearance::cache::set_thinking_stream_mode(new);
    app.current_ui.thinking_stream_mode = Some(new.as_canonical().to_string());
    if prev == new {
        return;
    }
    for agent in app.agents.values_mut() {
        agent.scrollback.apply_thinking_stream_mode_flip(new);
        for child in agent.subagent_views.values_mut() {
            child.scrollback.apply_thinking_stream_mode_flip(new);
        }
    }
}

/// Set the live thinking stream mode (`inline` | `single_line` | `height_hold`).
/// SHELL-OWNED: cache mirror and `[ui].thinking_stream_mode` via `Effect::PersistSetting`.
pub(in crate::app::dispatch) fn set_thinking_stream_mode(
    app: &mut AppView,
    new: String,
) -> Vec<Effect> {
    let Some(new) = crate::appearance::cache::ThinkingStreamMode::from_canonical(&new) else {
        return vec![];
    };
    let prev = crate::appearance::cache::load_thinking_stream_mode();
    if prev == new {
        return vec![];
    }
    set_thinking_stream_mode_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "thinking_stream_mode",
        value = new.as_canonical(),
        "setting changed",
    );
    app.show_toast(&format!("\u{2713} Thinking stream mode: {}", new.label()));
    vec![Effect::PersistSetting {
        key: "thinking_stream_mode",
        value: crate::settings::SettingValue::Enum(new.as_canonical()),
        rollback_value: crate::settings::SettingValue::Enum(prev.as_canonical()),
    }]
}

/// Set whether the normal prompt border follows the selected thinking level.
///
/// SHELL-OWNED: cache mirror + `[ui].thinking_border_colors` via
/// `Effect::PersistSetting`. The render path reads the cache every frame.
pub(in crate::app::dispatch) fn set_thinking_border_colors(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    let prev = crate::appearance::cache::load_thinking_border_colors();
    if prev == new {
        return vec![];
    }
    set_thinking_border_colors_inner(new);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "thinking_border_colors",
        value = new,
        "setting changed",
    );
    app.show_toast(&save_success_toast("Thinking border colors", new));
    vec![Effect::PersistSetting {
        key: "thinking_border_colors",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev),
    }]
}

/// Apply a density level to the live UI: cache, snapshot, and every agent's transcript.
///
/// Expansion ids describe the OLD grouping shape, so they are dropped before the
/// re-fold; stale ids would otherwise reopen a run that no longer exists.
pub(in crate::app) fn set_tool_call_density_inner(
    app: &mut AppView,
    prev: crate::appearance::cache::ToolCallDensity,
    level: crate::appearance::cache::ToolCallDensity,
) {
    crate::appearance::cache::set_tool_call_density(level);
    app.current_ui.tool_call_density = Some(level.as_canonical().to_string());
    for agent in app.agents.values_mut() {
        agent.scrollback.apply_tool_call_density_flip(prev, level);
        for child in agent.subagent_views.values_mut() {
            child.scrollback.apply_tool_call_density_flip(prev, level);
        }
    }
}

/// Set the tool-call density level from a label, canonical value, or legacy alias.
///
/// SHELL-OWNED: cache mirror, live transcript re-materialize, and
/// `[ui] tool_call_density` via `Effect::PersistSetting`.
pub(in crate::app::dispatch) fn set_tool_call_density(
    app: &mut AppView,
    value: String,
) -> Vec<Effect> {
    let Some(level) = crate::appearance::cache::ToolCallDensity::parse(&value) else {
        app.show_toast(&format!(
            "Unknown density '{value}'. Use detailed, compact-shells, compact-ungrouped, compact-grouped, or compact-all-grouped."
        ));
        return vec![];
    };
    let prev = crate::appearance::cache::load_tool_call_density();
    if prev == level {
        return vec![];
    }
    set_tool_call_density_inner(app, prev, level);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "tool_call_density",
        value = level.as_canonical(),
        "setting changed",
    );
    app.show_toast(&format!("\u{2713} Tool call density: {}", level.label()));
    vec![Effect::PersistSetting {
        key: "tool_call_density",
        value: crate::settings::SettingValue::Enum(level.as_canonical()),
        rollback_value: crate::settings::SettingValue::Enum(prev.as_canonical()),
    }]
}

pub(super) fn set_codemode_expanded_by_default_inner(app: &mut AppView, new: bool) {
    let prev = crate::appearance::cache::load_codemode_expanded_by_default();
    crate::appearance::cache::set_codemode_expanded_by_default(new);
    app.current_ui.codemode_expanded_by_default = Some(new);
    if prev == new {
        return;
    }
    for agent in app.agents.values_mut() {
        agent
            .scrollback
            .apply_codemode_expanded_by_default_flip(prev, new);
        for child in agent.subagent_views.values_mut() {
            child
                .scrollback
                .apply_codemode_expanded_by_default_flip(prev, new);
        }
    }
}

/// Set whether Code Mode cards show the full script, nested calls, and output by default.
/// SHELL-OWNED: cache mirror and `[ui].codemode_expanded_by_default` via `Effect::PersistSetting`.
pub(in crate::app::dispatch) fn set_codemode_expanded_by_default(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    let prev = crate::appearance::cache::load_codemode_expanded_by_default();
    if prev == new {
        return vec![];
    }
    set_codemode_expanded_by_default_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "codemode_expanded_by_default",
        value = new,
        "setting changed",
    );
    app.show_toast(&save_success_toast(
        "Expand Code Mode cards by default",
        new,
    ));
    vec![Effect::PersistSetting {
        key: "codemode_expanded_by_default",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev),
    }]
}

pub(super) fn set_side_by_side_edit_inner(new: bool) {
    crate::appearance::cache::set_side_by_side_edit(new);
}

/// Set the grok-pi-only side-by-side edit renderer preference.
/// PAGER-owned and intentionally process-local; no persistence effect.
pub(in crate::app::dispatch) fn set_side_by_side_edit(app: &mut AppView, new: bool) -> Vec<Effect> {
    let prev = crate::appearance::cache::load_side_by_side_edit();
    if prev == new {
        return vec![];
    }
    set_side_by_side_edit_inner(new);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "side_by_side_edit",
        value = new,
        "setting changed",
    );
    app.show_toast(&save_success_toast("Side-by-side edit diffs", new));
    vec![]
}

/// Change side-by-side highlight granularity, without touching shell settings.
/// PAGER-owned and process-local, like `side_by_side_edit`.
pub(in crate::app::dispatch) fn set_side_by_side_word_highlight(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    if crate::appearance::cache::load_side_by_side_word_highlight() == new {
        return vec![];
    }
    set_side_by_side_word_highlight_inner(new);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "side_by_side_word_highlight",
        value = new,
        "setting changed",
    );
    app.show_toast(&save_success_toast(
        "Word-level side-by-side highlight",
        new,
    ));
    vec![]
}

pub(super) fn set_side_by_side_word_highlight_inner(new: bool) {
    crate::appearance::cache::set_side_by_side_word_highlight(new);
}

/// Set grok-pi's Ctrl+O expansion scope. SHELL-owned: persists to
/// `[ui].ctrl_o_tool_expansion` and is read on the hot key path.
pub(in crate::app::dispatch) fn set_ctrl_o_tool_expansion(
    app: &mut AppView,
    new: String,
) -> Vec<Effect> {
    let canonical = match new.as_str() {
        "write_edit" => "write_edit",
        "all_tools" => "all_tools",
        _ => return vec![],
    };
    let prev = match app.current_ui.ctrl_o_tool_expansion.as_deref() {
        Some("all_tools") => "all_tools",
        _ => "write_edit",
    };
    if prev == canonical {
        return vec![];
    }
    app.current_ui.ctrl_o_tool_expansion = Some(canonical.to_string());
    refresh_open_settings_modals(app);
    app.show_toast(&format!(
        "Ctrl+O tool expansion: {}",
        canonical.replace('_', " ")
    ));
    vec![Effect::PersistSetting {
        key: "ctrl_o_tool_expansion",
        value: crate::settings::SettingValue::Enum(canonical),
        rollback_value: crate::settings::SettingValue::Enum(prev),
    }]
}

pub(super) fn set_tool_card_click_action_inner(
    app: &mut AppView,
    new: crate::appearance::cache::ToolCardClickAction,
) {
    crate::appearance::cache::set_tool_card_click_action(new);
    app.current_ui.tool_card_click_action = Some(new.as_canonical().to_string());
}

pub(in crate::app::dispatch) fn set_tool_card_click_action(
    app: &mut AppView,
    new: String,
) -> Vec<Effect> {
    let Some(new) = crate::appearance::cache::ToolCardClickAction::from_canonical(&new) else {
        return vec![];
    };
    let prev = crate::appearance::cache::load_tool_card_click_action();
    if prev == new {
        return vec![];
    }
    set_tool_card_click_action_inner(app, new);
    refresh_open_settings_modals(app);
    app.show_toast(&format!(
        "Tool card click action: {}",
        new.as_canonical().replace('_', " ")
    ));
    vec![Effect::PersistSetting {
        key: "tool_card_click_action",
        value: crate::settings::SettingValue::Enum(new.as_canonical()),
        rollback_value: crate::settings::SettingValue::Enum(prev.as_canonical()),
    }]
}

pub(super) fn set_timeline_haptics_inner(
    app: &mut AppView,
    new: crate::appearance::cache::TimelineHapticStrength,
) {
    crate::appearance::cache::set_timeline_haptics(new);
    app.current_ui.timeline_haptics = Some(new.as_canonical().to_string());
}

pub(in crate::app::dispatch) fn set_timeline_haptics(
    app: &mut AppView,
    new: String,
) -> Vec<Effect> {
    let Some(new) = crate::appearance::cache::TimelineHapticStrength::from_canonical(&new) else {
        return vec![];
    };
    let prev = crate::appearance::cache::load_timeline_haptics();
    if prev == new {
        return vec![];
    }
    set_timeline_haptics_inner(app, new);
    refresh_open_settings_modals(app);
    app.show_toast(&format!("Timeline haptics: {}", new.as_canonical()));
    vec![Effect::PersistSetting {
        key: "timeline_haptics",
        value: crate::settings::SettingValue::Enum(new.as_canonical()),
        rollback_value: crate::settings::SettingValue::Enum(prev.as_canonical()),
    }]
}

pub(super) fn set_pi_bash_run_display_inner(
    app: &mut AppView,
    new: crate::appearance::ExecuteHeaderContent,
) {
    crate::appearance::cache::set_execute_header_content(new);
    app.current_ui.pi_bash_run_display = Some(new.as_canonical().to_string());
    for agent in app.agents.values_mut() {
        agent.scrollback.invalidate_heights();
        for child in agent.subagent_views.values_mut() {
            child.scrollback.invalidate_heights();
        }
    }
}

/// Set the live grok-pi Bash/run header content and persist it to `[ui]`.
pub(in crate::app::dispatch) fn set_pi_bash_run_display(
    app: &mut AppView,
    new: crate::appearance::ExecuteHeaderContent,
) -> Vec<Effect> {
    let prev = crate::appearance::cache::load_execute_header_content();
    if prev == new {
        return vec![];
    }
    set_pi_bash_run_display_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "pi_bash_run_display",
        value = new.as_canonical(),
        "setting changed",
    );
    app.show_toast(&format!(
        "Bash run display: {}",
        new.as_canonical().replace('_', " ")
    ));
    vec![Effect::PersistSetting {
        key: "pi_bash_run_display",
        value: crate::settings::SettingValue::Enum(new.as_canonical()),
        rollback_value: crate::settings::SettingValue::Enum(prev.as_canonical()),
    }]
}

pub(super) fn set_pi_bash_command_format_inner(app: &mut AppView, enabled: bool) {
    crate::appearance::cache::set_pi_bash_command_format(enabled);
    app.current_ui.pi_bash_command_format = enabled;
    for agent in app.agents.values_mut() {
        agent.scrollback.invalidate_heights();
        for child in agent.subagent_views.values_mut() {
            child.scrollback.invalidate_heights();
        }
    }
}

/// Set display-only Bash/Eval formatting and persist it to `[ui]`.
pub(in crate::app::dispatch) fn set_pi_bash_command_format(
    app: &mut AppView,
    enabled: bool,
) -> Vec<Effect> {
    let previous = crate::appearance::cache::load_pi_bash_command_format();
    if previous == enabled {
        return vec![];
    }
    set_pi_bash_command_format_inner(app, enabled);
    refresh_open_settings_modals(app);
    let value = if enabled { "on" } else { "off" };
    app.show_toast(&format!("✓ Bash/Eval format: {value}"));
    vec![Effect::PersistSetting {
        key: "pi_bash_command_format",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(previous),
    }]
}

pub(super) fn set_write_edit_hover_popups_inner(app: &mut AppView, enabled: bool) {
    crate::appearance::cache::set_write_edit_hover_popups(enabled);
    app.current_ui.write_edit_hover_popups = enabled;
}

/// Set display-only Write/Edit hover popups and persist it to `[ui]`.
pub(in crate::app::dispatch) fn set_write_edit_hover_popups(
    app: &mut AppView,
    enabled: bool,
) -> Vec<Effect> {
    let previous = crate::appearance::cache::load_write_edit_hover_popups();
    if previous == enabled {
        return vec![];
    }
    set_write_edit_hover_popups_inner(app, enabled);
    refresh_open_settings_modals(app);
    let value = if enabled { "on" } else { "off" };
    app.show_toast(&format!("✓ Write/Edit hover popups: {value}"));
    vec![Effect::PersistSetting {
        key: "write_edit_hover_popups",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(previous),
    }]
}

pub(super) fn set_prompt_suggestions_inner(app: &mut AppView, new: bool) {
    crate::appearance::cache::set_prompt_suggestions(new);
    app.current_ui.prompt_suggestions = Some(new);
}

/// Set whether the predicted-next-prompt ghost (tab autocomplete) is offered.
/// SHELL-OWNED: cache mirror and `[ui].prompt_suggestions` via `Effect::PersistSetting`.
/// Read at turn end (fetch gate) and per frame (display gate), so toggling applies without a restart.
pub(in crate::app::dispatch) fn set_prompt_suggestions(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    let prev = crate::appearance::cache::load_prompt_suggestions();
    if prev == new {
        return vec![];
    }
    set_prompt_suggestions_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "prompt_suggestions",
        value = new,
        "setting changed",
    );
    app.show_toast(&save_success_toast("Prompt suggestions", new));
    vec![Effect::PersistSetting {
        key: "prompt_suggestions",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev),
    }]
}

pub(super) fn set_keep_text_selection_inner(kind: crate::appearance::TextSelection) {
    crate::appearance::cache::set_keep_text_selection(kind);
}

/// Set the unified scrollback text-selection mode (`flash` | `hold` | `word_select`): highlight lifetime and text multi-click behavior, kept in sync.
///
/// SHELL-OWNED: persisted to `[ui].keep_text_selection` via `Effect::PersistSetting`.
pub(in crate::app::dispatch) fn set_keep_text_selection(
    app: &mut AppView,
    kind: crate::appearance::TextSelection,
) -> Vec<Effect> {
    let prev = crate::appearance::cache::load_keep_text_selection();
    if prev == kind {
        return vec![];
    }
    set_keep_text_selection_inner(kind);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "keep_text_selection",
        value = kind.as_canonical(),
        "setting changed",
    );
    app.show_toast(&format!("\u{2713} Text selection: {}", kind.as_canonical()));
    vec![Effect::PersistSetting {
        key: "keep_text_selection",
        value: crate::settings::SettingValue::Enum(kind.as_canonical()),
        rollback_value: crate::settings::SettingValue::Enum(prev.as_canonical()),
    }]
}

/// State-only mutation for `scroll_speed`.
/// Updates the process-wide cache and recomputes `app.scroll_config`.
pub(super) fn set_scroll_speed_inner(app: &mut AppView, clamped: u8) {
    crate::appearance::cache::set_scroll_speed(clamped);
    // Full settings-cache rebuild: preserves the other scroll overrides (mode/invert/lines) instead of resetting them to profile defaults
    app.scroll_config = crate::input::mouse::ScrollConfig::from_settings();
}

/// Set mouse-wheel scroll speed (registry-driven path).
/// SHELL-OWNED: persisted to `[ui].scroll_speed` in config.toml via `Effect::PersistSetting`.
/// Clamps to `[1, 100]` to match the registry's `Int { min: 1, max: 100 }` bounds.
pub(in crate::app::dispatch) fn set_scroll_speed(app: &mut AppView, raw: i64) -> Vec<Effect> {
    let clamped = raw.clamp(1, 100) as u8;
    let prev = crate::appearance::cache::load_scroll_speed();
    if prev == clamped {
        return vec![];
    }
    set_scroll_speed_inner(app, clamped);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "scroll_speed",
        value = clamped,
        "setting changed",
    );
    app.show_toast(&format!("\u{2713} Scroll speed: {clamped}"));
    vec![Effect::PersistSetting {
        key: "scroll_speed",
        value: crate::settings::SettingValue::Int(clamped as i64),
        rollback_value: crate::settings::SettingValue::Int(prev as i64),
    }]
}

/// State-only mutation for `scroll_mode`.
/// Updates the process-wide cache and recomputes `app.scroll_config`.
pub(super) fn set_scroll_mode_inner(app: &mut AppView, mode: crate::appearance::ScrollMode) {
    crate::appearance::cache::set_scroll_mode(mode);
    app.scroll_config = crate::input::mouse::ScrollConfig::from_settings();
}

/// Set the scroll input classification (`auto` | `wheel` | `trackpad`).
///
/// SHELL-OWNED: persisted to `[ui].scroll_mode` via `Effect::PersistSetting`.
pub(in crate::app::dispatch) fn set_scroll_mode(
    app: &mut AppView,
    mode: crate::appearance::ScrollMode,
) -> Vec<Effect> {
    let prev = crate::appearance::cache::load_scroll_mode();
    if prev == mode {
        return vec![];
    }
    set_scroll_mode_inner(app, mode);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "scroll_mode",
        value = mode.as_canonical(),
        "setting changed",
    );
    app.show_toast(&format!("\u{2713} Scroll input: {}", mode.as_canonical()));
    vec![Effect::PersistSetting {
        key: "scroll_mode",
        value: crate::settings::SettingValue::Enum(mode.as_canonical()),
        rollback_value: crate::settings::SettingValue::Enum(prev.as_canonical()),
    }]
}

/// State-only mutation for `invert_scroll`.
/// Updates the process-wide cache and recomputes `app.scroll_config`.
pub(super) fn set_invert_scroll_inner(app: &mut AppView, enabled: bool) {
    crate::appearance::cache::set_invert_scroll(enabled);
    app.scroll_config = crate::input::mouse::ScrollConfig::from_settings();
}

/// Set whether vertical scroll direction is inverted ("natural" scrolling).
///
/// SHELL-OWNED: persisted to `[ui].invert_scroll` via `Effect::PersistSetting`.
pub(in crate::app::dispatch) fn set_invert_scroll(app: &mut AppView, new: bool) -> Vec<Effect> {
    let prev = crate::appearance::cache::load_invert_scroll();
    if prev == new {
        return vec![];
    }
    set_invert_scroll_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "invert_scroll",
        value = new,
        "setting changed",
    );
    app.show_toast(&save_success_toast("Invert scroll", new));
    vec![Effect::PersistSetting {
        key: "invert_scroll",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev),
    }]
}

/// State-only mutation for `scroll_lines`.
/// Updates the process-wide cache and recomputes `app.scroll_config`.
pub(super) fn set_scroll_lines_inner(app: &mut AppView, clamped: u8) {
    crate::appearance::cache::set_scroll_lines(clamped);
    app.scroll_config = crate::input::mouse::ScrollConfig::from_settings();
}

/// Set the lines-per-tick for both wheel and trackpad scrolling.
/// SHELL-OWNED: persisted to `[ui].scroll_lines` via `Effect::PersistSetting`.
/// Clamps to `[1, 10]` to match the registry's `Int { min: 1, max: 10 }` bounds.
pub(in crate::app::dispatch) fn set_scroll_lines(app: &mut AppView, raw: i64) -> Vec<Effect> {
    let clamped = raw.clamp(1, 10) as u8;
    // `None` (never configured, so the profile default applies) counts as changed: an explicit user value must stick even when it matches the profile
    let prev = crate::appearance::cache::load_scroll_lines();
    if prev == Some(clamped) {
        return vec![];
    }
    set_scroll_lines_inner(app, clamped);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "scroll_lines",
        value = clamped,
        "setting changed",
    );
    app.show_toast(&format!("\u{2713} Scroll lines: {clamped}"));
    vec![Effect::PersistSetting {
        key: "scroll_lines",
        value: crate::settings::SettingValue::Int(clamped as i64),
        // prev=None (never configured) can't round-trip through SettingValue::Int
        // Rolling back to an explicit 3 is the same deliberate one-way door as the `d`-reset path
        rollback_value: crate::settings::SettingValue::Int(prev.unwrap_or(3) as i64),
    }]
}

pub(super) fn set_prompt_cursor_inner(app: &mut AppView, new: crate::appearance::PromptCursor) {
    let mut config = app.appearance.clone();
    config.prompt.cursor = new;
    app.set_appearance(config);
}

/// Set the prompt cursor rendered in the input box.
///
/// PAGER-OWNED: live-applied to every agent and persisted to `[prompt].cursor`
/// in pager.toml via `Effect::PersistSetting`.
pub(in crate::app::dispatch) fn set_prompt_cursor(app: &mut AppView, raw: String) -> Vec<Effect> {
    let Some(new) = crate::appearance::PromptCursor::parse_config(&raw) else {
        tracing::warn!(target: "settings", key = "prompt_cursor", value = %raw, "invalid prompt cursor ignored");
        return vec![];
    };
    let prev = app.appearance.prompt.cursor.to_config_value();
    let canonical = new.to_config_value();
    if prev == canonical {
        return vec![];
    }
    set_prompt_cursor_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(target: "settings", key = "prompt_cursor", value = %canonical, "setting changed");
    app.show_toast(&format!("\u{2713} Prompt cursor: {canonical}"));
    vec![Effect::PersistSetting {
        key: "prompt_cursor",
        value: crate::settings::SettingValue::String(canonical),
        rollback_value: crate::settings::SettingValue::String(prev),
    }]
}

pub(super) fn set_respect_manual_folds_inner(app: &mut AppView, new: bool) {
    let mut config = app.appearance.clone();
    config.scrollback.scroll.respect_manual_folds = new;
    app.set_appearance(config);
}

/// Set `respect_manual_folds` (registry-driven path).
/// PAGER-OWNED: live-applied to every agent via `AppView::set_appearance`.
/// Persisted to `[scrollback.scroll]` in pager.toml via `Effect::PersistSetting`.
pub(in crate::app::dispatch) fn set_respect_manual_folds(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    let prev = app.appearance.scrollback.scroll.respect_manual_folds;
    if prev == new {
        return vec![];
    }
    set_respect_manual_folds_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "respect_manual_folds",
        value = new,
        "setting changed",
    );
    app.show_toast(&save_success_toast("Respect manual folds", new));
    vec![Effect::PersistSetting {
        key: "respect_manual_folds",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev),
    }]
}

/// Set the cursor preselection canonical (registry-driven path).
/// SHELL-OWNED: persisted to `[ui].default_selected_permission` via `Effect::PersistSetting`.
/// The `always_allow_all_sessions` canonical is the effective default (the cursor falls to the enable-always-approve row).
pub(in crate::app::dispatch) fn set_default_selected_permission(
    app: &mut AppView,
    new: String,
) -> Vec<Effect> {
    use crate::appearance::permission_cursor::DefaultSelectedPermission;
    // All callers pass a registry canonical; parsing is total (unknown becomes `Default`), so a garbage input degrades to the safe "no preselection" value
    // `debug_assert` catches a dispatch bug in tests without a parallel validator on the hot path
    let parsed = DefaultSelectedPermission::from_config_value(&new);
    debug_assert_eq!(
        parsed.as_canonical(),
        new.as_str(),
        "SetDefaultSelectedPermission expects a registry canonical",
    );
    let new_canonical = parsed.as_canonical();
    let prev_canonical = app
        .current_ui
        .default_selected_permission
        .as_deref()
        .map_or(DefaultSelectedPermission::AlwaysAllowAllSessions, |s| {
            DefaultSelectedPermission::from_config_value(s)
        })
        .as_canonical();
    if prev_canonical == new_canonical {
        return vec![];
    }
    set_default_selected_permission_inner(app, parsed);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "default_selected_permission",
        value = new_canonical,
        "setting changed",
    );
    app.show_toast(&format!(
        "\u{2713} Default selected permission: {}",
        parsed.display(),
    ));
    vec![Effect::PersistSetting {
        key: "default_selected_permission",
        value: crate::settings::SettingValue::Enum(new_canonical),
        rollback_value: crate::settings::SettingValue::Enum(prev_canonical),
    }]
}

/// State and cache mutation for `default_selected_permission`.
/// Called by the commit path AND by [`apply_setting_rollback`](super::ui::apply_setting_rollback) on persist failure.
pub(super) fn set_default_selected_permission_inner(
    app: &mut AppView,
    value: crate::appearance::permission_cursor::DefaultSelectedPermission,
) {
    // Mirror to in-memory `UiConfig` so `current_value_for` stays in sync
    // with the cache for the open settings modal.
    app.current_ui.default_selected_permission = Some(value.as_canonical().to_string());
    // Update the process-wide cache so the next permission prompt picks up
    // the new value without a restart.
    crate::appearance::permission_cursor::set_default_selected_permission(value);
}

// Settings setters: unified dispatch for the settings modal and slash commands
// `set_X_inner`: state-only mutation. Called on success AND rollback.
// Rollback (`apply_setting_rollback`) calls inner only; it never re-emits

/// State-only mutation for `compact_mode`.
/// Stores the USER value in the in-memory `current_ui` snapshot (read by the modal) and the thread-local cache used by hot reads.
/// Never touches disk; never emits effects.
pub(super) fn set_compact_mode_inner(app: &mut AppView, new: bool) {
    app.current_ui.compact_mode = new;
    crate::appearance::cache::set(new);
    app.apply_effective_compact();
}

/// Set compact mode. Idempotent: skips if `new == prev`.
pub(in crate::app::dispatch) fn set_compact_mode(app: &mut AppView, new: bool) -> Vec<Effect> {
    let prev = app.current_ui.compact_mode;
    if prev == new {
        return vec![];
    }
    set_compact_mode_inner(app, new);
    // Refresh modal snapshot so the indicator reflects the new value.
    refresh_open_settings_modals(app);
    tracing::info!(target: "settings", key = "compact_mode", value = new, "setting changed");
    // Turning the setting off while the short-terminal derivation holds keeps
    // the UI compact; say so instead of implying the layout will loosen.
    if !new && crate::views::agent::effective_compact(false, app.last_known_terminal_rows) {
        app.show_toast("\u{2713} Compact mode: off (auto-compact active on small terminal)");
    } else {
        app.show_toast(&save_success_toast("Compact mode", new));
    }
    vec![Effect::PersistSetting {
        key: "compact_mode",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev),
    }]
}

/// State-only mutation for `show_timestamps`.
/// Idempotent fast path mirrors `set_compact_mode_inner`.
pub(super) fn set_timestamps_inner(app: &mut AppView, new: bool) {
    app.current_ui.show_timestamps = Some(new);
    if app.appearance.show_timestamps == new {
        crate::appearance::cache::set_timestamps(new);
        return;
    }
    let mut config = app.appearance.clone();
    config.show_timestamps = new;
    app.set_appearance(config);
    crate::appearance::cache::set_timestamps(new);
}

pub(in crate::app::dispatch) fn set_timestamps(app: &mut AppView, new: bool) -> Vec<Effect> {
    let prev = app.current_ui.show_timestamps.unwrap_or(true);
    // Idempotency gate.
    if prev == new {
        return vec![];
    }
    set_timestamps_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(target: "settings", key = "show_timestamps", value = new, "setting changed");
    app.show_toast(&save_success_toast("Timestamps", new));
    vec![Effect::PersistSetting {
        key: "show_timestamps",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev),
    }]
}

/// State-only mutation for `show_timeline`. Mirrors `set_timestamps_inner`.
pub(super) fn set_timeline_inner(app: &mut AppView, new: bool) {
    app.current_ui.show_timeline = Some(new);
    if app.appearance.show_timeline == new {
        crate::appearance::cache::set_show_timeline(new);
        return;
    }
    let mut config = app.appearance.clone();
    config.show_timeline = new;
    app.set_appearance(config);
    crate::appearance::cache::set_show_timeline(new);
}

pub(in crate::app::dispatch) fn set_timeline(app: &mut AppView, new: bool) -> Vec<Effect> {
    // Gate on the displayed state (`appearance.show_timeline`, what the rail renders from and what `/timeline` toggles against)
    // The separately hydrated `current_ui` could disagree and make the toggle no-op
    let prev = app.appearance.show_timeline;
    // Idempotency gate.
    if prev == new {
        return vec![];
    }
    set_timeline_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(target: "settings", key = "show_timeline", value = new, "setting changed");
    app.show_toast(&save_success_toast("Timeline sidebar", new));
    vec![Effect::PersistSetting {
        key: "show_timeline",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev),
    }]
}

pub(super) fn set_page_flip_on_send_inner(app: &mut AppView, new: bool) {
    app.current_ui.page_flip_on_send = Some(new);
    crate::appearance::cache::set_page_flip_on_send(new);
}

/// SHARED: cache and `[ui].page_flip_on_send` via `Effect::PersistSetting`.
pub(in crate::app::dispatch) fn set_page_flip_on_send(app: &mut AppView, new: bool) -> Vec<Effect> {
    let prev = crate::appearance::cache::load_page_flip_on_send();
    if prev == new {
        return vec![];
    }
    set_page_flip_on_send_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(target: "settings", key = "page_flip_on_send", value = new, "setting changed");
    app.show_toast(&save_success_toast("Snap prompt to top on send", new));
    vec![Effect::PersistSetting {
        key: "page_flip_on_send",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev),
    }]
}

pub(in crate::app::dispatch) fn set_confirm_before_rewind_inner(app: &mut AppView, new: bool) {
    app.current_ui.confirm_before_rewind = Some(new);
}

/// SHARED: `[ui].confirm_before_rewind` via `Effect::PersistSetting`.
pub(in crate::app::dispatch) fn set_confirm_before_rewind(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    let prev = app.current_ui.confirm_before_rewind_enabled();
    if prev == new {
        return vec![];
    }
    set_confirm_before_rewind_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(target: "settings", key = "confirm_before_rewind", value = new, "setting changed");
    app.show_toast(&save_success_toast("Confirm before rewind", new));
    vec![Effect::PersistSetting {
        key: "confirm_before_rewind",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev),
    }]
}

pub(super) fn set_combine_queued_prompts_inner(app: &mut AppView, new: bool) {
    app.current_ui.combine_queued_prompts = Some(new);
    crate::appearance::cache::set_combine_queued_prompts(new);
}

/// SHARED: cache and `[ui].combine_queued_prompts` via `Effect::PersistSetting`.
pub(in crate::app::dispatch) fn set_combine_queued_prompts(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    let prev = crate::appearance::cache::load_combine_queued_prompts();
    if prev == new {
        return vec![];
    }
    set_combine_queued_prompts_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(target: "settings", key = "combine_queued_prompts", value = new, "setting changed");
    app.show_toast(&save_success_toast("Combine queued prompts", new));
    vec![Effect::PersistSetting {
        key: "combine_queued_prompts",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev),
    }]
}

pub(super) fn set_follow_up_behavior_inner(
    app: &mut AppView,
    new: crate::appearance::FollowUpBehavior,
) {
    app.current_ui.follow_up_behavior = Some(new.as_canonical().to_string());
    crate::appearance::cache::set_follow_up_behavior(new);
    // Same-process atomic only (tests / in-proc shell)
    // The real agent is a separate process; it re-resolves Steer from config.toml mtime after the PersistSetting disk write lands
    xai_grok_shell::util::config::set_follow_up_steer_cache(new.is_steer());
}

pub(in crate::app::dispatch) fn set_follow_up_behavior(
    app: &mut AppView,
    new: crate::appearance::FollowUpBehavior,
) -> Vec<Effect> {
    let prev = crate::appearance::cache::load_follow_up_behavior();
    if prev == new {
        return vec![];
    }
    set_follow_up_behavior_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "follow_up_behavior",
        value = new.as_canonical(),
        "setting changed",
    );
    let label = match new {
        crate::appearance::FollowUpBehavior::Queue => "Queue",
        crate::appearance::FollowUpBehavior::Steer => "Steer",
    };
    app.show_toast(&format!("\u{2713} Follow-up behavior: {label}"));
    vec![Effect::PersistSetting {
        key: "follow_up_behavior",
        value: crate::settings::SettingValue::Enum(new.as_canonical()),
        rollback_value: crate::settings::SettingValue::Enum(prev.as_canonical()),
    }]
}

pub(super) fn set_cancel_turn_key_inner(app: &mut AppView, value: &str) {
    let canonical = if value == "ctrl_c" { "ctrl_c" } else { "esc" };
    app.current_ui.cancel_turn_key = Some(canonical.to_string());
    crate::app::ESC_CANCELS_TURN.store(canonical == "esc", std::sync::atomic::Ordering::Release);
}

/// SHARED: live cancellation gesture + `[ui].cancel_turn_key` persistence.
pub(in crate::app::dispatch) fn set_cancel_turn_key(
    app: &mut AppView,
    value: String,
) -> Vec<Effect> {
    let canonical = if value == "ctrl_c" { "ctrl_c" } else { "esc" };
    let prev = app.current_ui.cancel_turn_key();
    if prev == canonical && app.current_ui.cancel_turn_key.is_some() {
        return vec![];
    }
    set_cancel_turn_key_inner(app, canonical);
    refresh_open_settings_modals(app);
    tracing::info!(target: "settings", key = "cancel_turn_key", value = canonical, "setting changed");
    let label = if canonical == "esc" { "Esc" } else { "Ctrl+C" };
    app.show_toast(&format!("\u{2713} Cancel running turn: {label}"));
    vec![Effect::PersistSetting {
        key: "cancel_turn_key",
        value: crate::settings::SettingValue::Enum(canonical),
        rollback_value: crate::settings::SettingValue::Enum(prev),
    }]
}

/// State-only mutation for `simple_mode`.
///
/// Propagates to every agent's `input_mode` so the toggle takes effect immediately (not just on new agents).
pub(super) fn set_simple_mode_inner(app: &mut AppView, new: bool) {
    app.current_ui.simple_mode = Some(new);
    crate::appearance::cache::set_simple_mode(new);

    // Reconcile every agent's `input_mode`; the toggle is global
    let target_mode = if new {
        crate::views::agent::InputMode::Simple
    } else {
        crate::views::agent::InputMode::Vim
    };
    for agent in app.agents.values_mut() {
        if agent.input_mode != target_mode {
            agent.set_input_mode(target_mode);
        }
    }
}

pub(in crate::app::dispatch) fn set_simple_mode(app: &mut AppView, new: bool) -> Vec<Effect> {
    let prev = app.current_ui.simple_mode.unwrap_or(true);
    // No idempotency gate: this fans out to every agent's `input_mode`
    // A newly-inserted agent may have a stale default, so we always propagate
    // The inner is per-agent idempotent
    set_simple_mode_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(target: "settings", key = "simple_mode", value = new, "setting changed");
    // Toast label mirrors the renamed registry label ("Disable vim input mode") so the user sees the same name in the modal and the toast
    app.show_toast(&save_success_toast("Disable vim input mode", new));
    vec![Effect::PersistSetting {
        key: "simple_mode",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev),
    }]
}

// Contextual-hint tips: the `contextual_hints.*` per-tip toggles.
// A toggle thus takes effect at runtime, not just on next launch
// `write` is a non-capturing closure that coerces to `fn` so the tips share one inner

/// State-only mutation: write one tip's user-config Option, then re-resolve and fan the resolved gates out to `app` and every agent prompt.
pub(super) fn set_contextual_hint_inner(
    app: &mut AppView,
    write: fn(&mut xai_grok_shell::agent::config::ContextualHints, Option<bool>),
    new: bool,
) {
    write(&mut app.current_ui.contextual_hints, Some(new));
    let resolved = xai_grok_shell::util::config::resolve_contextual_hints(
        &app.current_ui.contextual_hints,
        app.remote_contextual_hints.as_ref(),
    );
    app.apply_contextual_hints(resolved);
}

/// Shared outer for the per-tip toggles: idempotency gate, state mutation, modal refresh, toast, and `Effect::PersistSetting`.
fn set_contextual_hint(
    app: &mut AppView,
    key: crate::settings::SettingKey,
    label: &str,
    prev: Option<bool>,
    write: fn(&mut xai_grok_shell::agent::config::ContextualHints, Option<bool>),
    new: bool,
) -> Vec<Effect> {
    // Skip when the stored user-explicit value already matches (no-op toggle).
    if prev == Some(new) {
        return vec![];
    }
    // `None` (inherit) collapses to the default ON for rollback, the same lossy shape the other `Option<bool>` settings use
    let rollback = prev.unwrap_or(true);
    set_contextual_hint_inner(app, write, new);
    refresh_open_settings_modals(app);
    tracing::info!(target: "settings", key, value = new, "setting changed");
    app.show_toast(&save_success_toast(label, new));
    vec![Effect::PersistSetting {
        key,
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(rollback),
    }]
}

pub(in crate::app::dispatch) fn set_contextual_hint_undo(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    let prev = app.current_ui.contextual_hints.undo;
    set_contextual_hint(
        app,
        "contextual_hints.undo",
        "Undo hint",
        prev,
        |h, v| h.undo = v,
        new,
    )
}

pub(in crate::app::dispatch) fn set_contextual_hint_plan_mode(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    let prev = app.current_ui.contextual_hints.plan_mode;
    set_contextual_hint(
        app,
        "contextual_hints.plan_mode",
        "Plan mode hint",
        prev,
        |h, v| h.plan_mode = v,
        new,
    )
}

pub(in crate::app::dispatch) fn set_contextual_hint_image_input(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    let prev = app.current_ui.contextual_hints.image_input;
    set_contextual_hint(
        app,
        "contextual_hints.image_input",
        "Image input hint",
        prev,
        |h, v| h.image_input = v,
        new,
    )
}

pub(in crate::app::dispatch) fn set_contextual_hint_send_now(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    let prev = app.current_ui.contextual_hints.send_now;
    set_contextual_hint(
        app,
        "contextual_hints.send_now",
        "Send now hint",
        prev,
        |h, v| h.send_now = v,
        new,
    )
}

pub(in crate::app::dispatch) fn set_contextual_hint_small_screen(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    let prev = app.current_ui.contextual_hints.small_screen;
    set_contextual_hint(
        app,
        "contextual_hints.small_screen",
        "Small screen hint",
        prev,
        |h, v| h.small_screen = v,
        new,
    )
}

pub(in crate::app::dispatch) fn set_contextual_hint_word_select(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    let prev = app.current_ui.contextual_hints.word_select;
    set_contextual_hint(
        app,
        "contextual_hints.word_select",
        "Word select hint",
        prev,
        |h, v| h.word_select = v,
        new,
    )
}

pub(in crate::app::dispatch) fn set_contextual_hint_export_copy(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    let prev = app.current_ui.contextual_hints.export_copy;
    set_contextual_hint(
        app,
        "contextual_hints.export_copy",
        "Copy and export hint",
        prev,
        |h, v| h.export_copy = v,
        new,
    )
}

pub(in crate::app::dispatch) fn set_contextual_hint_ssh_wrap(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    let prev = app.current_ui.contextual_hints.ssh_wrap;
    set_contextual_hint(
        app,
        "contextual_hints.ssh_wrap",
        "SSH wrap hint",
        prev,
        |h, v| h.ssh_wrap = v,
        new,
    )
}

// Theme settings: `theme`, `auto_dark_theme`, `auto_light_theme`.
// `PreviewX` (preview): visual only, no persist/toast.
// Auto-theme setters apply visually only when `theme="auto"` AND the system is in the matching mode; otherwise the value is just stored

/// Format a "✓ <Label>: <value>" toast for theme-family settings.
/// `value` is the user-friendly display name, not the canonical.
fn save_theme_toast(label: &str, value: &str) -> String {
    format!("\u{2713} {label}: {value}")
}

/// Apply a (non-auto) theme to the live display.
/// Centralised so `set_theme_inner` and `preview_theme_inner` share the same visual-mutation path.
/// Resolves `Auto` via `theme::cache::resolve_auto` (does NOT toggle `AUTO_MODE`); concrete kinds go through `Theme::apply_kind` directly.
fn apply_theme_kind_for_display(kind: crate::theme::ThemeKind) {
    if kind.is_auto() {
        let resolved = crate::theme::cache::resolve_auto();
        crate::theme::Theme::apply_kind(resolved);
    } else {
        crate::theme::Theme::apply_kind(kind);
    }
}

/// Whether the system is in the appearance mode matching the given auto-* key.
/// Gates visual application of dormant auto-theme values.
fn system_is_in_matching_mode(key: &str) -> bool {
    use crate::theme::system_appearance;
    let Some(appearance) = system_appearance::detect() else {
        // Detection failure: fail closed (don't apply), matching the `resolve_auto` fallback behaviour
        return false;
    };
    matches!(
        (key, appearance),
        ("auto_dark_theme", system_appearance::SystemAppearance::Dark)
            | (
                "auto_light_theme",
                system_appearance::SystemAppearance::Light
            )
    )
}

/// Whether the given auto-* setting is currently "live": `theme="auto"` AND the system is in the matching mode.
fn auto_theme_setting_is_live(key: &str) -> bool {
    crate::theme::cache::is_auto_mode() && system_is_in_matching_mode(key)
}

// ── theme (commit path) ─────────────────────────────────────────────

/// State, cache, and visual mutation for `theme`; the commit path.
/// Updates `app.current_ui.theme`, toggles `AUTO_MODE` based on whether the value is `"auto"`, and applies the live theme.
/// Unknown / unrecognised names log at `warn` and no-op (a malformed `rollback_value` is a softer failure mode than an unknown commit-time value).
pub(super) fn set_theme_inner(app: &mut AppView, value: &str) {
    // Pi themes: `pi:<name>`.
    if crate::theme::pi::is_pi_theme_id(value) {
        match crate::theme::pi::apply_pi_theme(value) {
            Ok(canonical) => {
                app.current_ui.theme = Some(canonical);
                crate::theme::cache::set_auto_mode(false);
                return;
            }
            Err(e) => {
                tracing::warn!(
                    target: "settings",
                    key = "theme",
                    value = value,
                    error = %e,
                    "failed to apply Pi theme — set_theme_inner no-op",
                );
                return;
            }
        }
    }

    let Some(kind) = crate::theme::ThemeKind::from_name(value) else {
        tracing::warn!(
            target: "settings",
            key = "theme",
            value = value,
            "unknown theme name — set_theme_inner no-op",
        );
        return;
    };
    let canonical = kind.display_name();
    app.current_ui.theme = Some(canonical.to_string());
    crate::theme::cache::set_auto_mode(kind.is_auto());
    apply_theme_kind_for_display(kind);
}

/// Resolve a theme setting to its canonical persist id.
fn resolve_theme_canonical(value: &str) -> Option<String> {
    if crate::theme::pi::is_pi_theme_id(value) {
        // Validate it exists (or is a known builtin).
        return crate::theme::pi::load_palette(value).ok().map(|(id, _)| id);
    }
    crate::theme::canonical_name(value).map(str::to_owned)
}

/// State + cache + persist for `theme` commits.

pub(in crate::app::dispatch) fn set_theme(app: &mut AppView, new: String) -> Vec<Effect> {
    let prev_owned = app
        .current_ui
        .theme
        .clone()
        .unwrap_or_else(crate::theme::Theme::current_display_id);
    let Some(new_canonical) = resolve_theme_canonical(&new) else {
        tracing::error!(
            target: "settings",
            key = "theme",
            value = %new,
            "Action::SetTheme dispatched with unknown name — no-op",
        );
        return vec![];
    };
    set_theme_inner(app, &new_canonical);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "theme",
        value = %new_canonical,
        "setting changed",
    );
    let toast_label = if crate::theme::pi::is_pi_theme_id(&new_canonical) {
        new_canonical.as_str()
    } else {
        crate::theme::display_name_for_canonical(&new_canonical)
    };
    app.show_toast(&save_theme_toast("Theme", toast_label));

    // Built-in themes keep SettingValue::Enum for settings-modal parity;
    // Pi themes use String (dynamic ids are not &'static).
    let (value, rollback_value) = match (
        crate::theme::canonical_name(&new_canonical),
        crate::theme::canonical_name(&prev_owned),
    ) {
        (Some(new_static), Some(prev_static)) => (
            crate::settings::SettingValue::Enum(new_static),
            crate::settings::SettingValue::Enum(prev_static),
        ),
        _ => (
            crate::settings::SettingValue::String(new_canonical),
            crate::settings::SettingValue::String(prev_owned),
        ),
    };

    vec![Effect::PersistSetting {
        key: "theme",
        value,
        rollback_value,
    }]
}

// ── theme (preview path) ────────────────────────────────────────────

/// Preview-only mutation for `theme`.
/// Applies the live visual without modifying state, toggling `AUTO_MODE`, persisting, or toasting.
/// For `"auto"`, resolves and applies the theme but does NOT toggle `AUTO_MODE` (commit-only side effect).
fn preview_theme_inner(value: &str) {
    if crate::theme::pi::is_pi_theme_id(value) {
        if let Err(e) = crate::theme::pi::apply_pi_theme(value) {
            tracing::warn!(
                target: "settings",
                key = "theme",
                value = value,
                error = %e,
                "unknown Pi theme — preview_theme_inner no-op",
            );
        }
        return;
    }
    let Some(kind) = crate::theme::ThemeKind::from_name(value) else {
        tracing::warn!(
            target: "settings",
            key = "theme",
            value = value,
            "unknown theme name — preview_theme_inner no-op",
        );
        return;
    };
    apply_theme_kind_for_display(kind);
}

pub(in crate::app::dispatch) fn preview_theme(_app: &mut AppView, new: String) -> Vec<Effect> {
    if crate::theme::canonical_name(&new).is_none() && !crate::theme::pi::is_pi_theme_id(&new) {
        tracing::error!(
            target: "settings",
            key = "theme",
            value = %new,
            "Action::PreviewTheme dispatched with unknown name — no-op",
        );
        return vec![];
    }
    preview_theme_inner(&new);
    vec![]
}

// ── auto_dark_theme (commit path) ───────────────────────────────────

/// State, cache, and visual mutation for `auto_dark_theme`; the commit path.
/// Applies visually only when the setting is live (auto mode and the system dark).
/// Rejects `"auto"` as an invalid value (logs and no-ops).
pub(super) fn set_auto_dark_theme_inner(app: &mut AppView, value: &str) {
    let Some(kind) = crate::theme::ThemeKind::from_name(value) else {
        tracing::warn!(
            target: "settings",
            key = "auto_dark_theme",
            value = value,
            "unknown theme name — set_auto_dark_theme_inner no-op",
        );
        return;
    };
    if kind.is_auto() {
        tracing::warn!(
            target: "settings",
            key = "auto_dark_theme",
            "Auto is not a valid auto_dark_theme value — no-op",
        );
        return;
    }
    let canonical = kind.display_name();
    app.current_ui.auto_dark_theme = Some(canonical.to_string());
    crate::theme::cache::invalidate_auto_theme_config();
    if auto_theme_setting_is_live("auto_dark_theme") {
        crate::theme::Theme::apply_kind(kind);
    }
}

pub(in crate::app::dispatch) fn set_auto_dark_theme(app: &mut AppView, new: String) -> Vec<Effect> {
    let prev_canonical: &'static str = app
        .current_ui
        .auto_dark_theme
        .as_deref()
        .and_then(crate::theme::canonical_name)
        .filter(|s| *s != "auto")
        // No prior config: fall back to GrokNight (the default).
        .unwrap_or_else(|| crate::theme::ThemeKind::GrokNight.display_name());
    let new_canonical = match crate::theme::canonical_name(&new) {
        Some(c) if c != crate::theme::ThemeKind::Auto.display_name() => c,
        _ => {
            tracing::error!(
                target: "settings",
                key = "auto_dark_theme",
                value = %new,
                "Action::SetAutoDarkTheme dispatched with invalid name — no-op",
            );
            return vec![];
        }
    };
    set_auto_dark_theme_inner(app, &new);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "auto_dark_theme",
        value = %new_canonical,
        "setting changed",
    );
    app.show_toast(&save_theme_toast(
        "Auto dark theme",
        crate::theme::display_name_for_canonical(new_canonical),
    ));
    vec![Effect::PersistSetting {
        key: "auto_dark_theme",
        value: crate::settings::SettingValue::Enum(new_canonical),
        rollback_value: crate::settings::SettingValue::Enum(prev_canonical),
    }]
}

// ── auto_dark_theme (preview path) ──────────────────────────────────

/// Preview-only mutation for `auto_dark_theme`; applies visually only when the setting is live.
fn preview_auto_dark_theme_inner(value: &str) {
    let Some(kind) = crate::theme::ThemeKind::from_name(value) else {
        tracing::warn!(
            target: "settings",
            key = "auto_dark_theme",
            value = value,
            "unknown theme name — preview_auto_dark_theme_inner no-op",
        );
        return;
    };
    if kind.is_auto() {
        return;
    }
    if auto_theme_setting_is_live("auto_dark_theme") {
        crate::theme::Theme::apply_kind(kind);
    }
}

pub(in crate::app::dispatch) fn preview_auto_dark_theme(
    _app: &mut AppView,
    new: String,
) -> Vec<Effect> {
    match crate::theme::canonical_name(&new) {
        Some(c) if c != crate::theme::ThemeKind::Auto.display_name() => {}
        _ => {
            tracing::error!(
                target: "settings",
                key = "auto_dark_theme",
                value = %new,
                "Action::PreviewAutoDarkTheme dispatched with invalid name — no-op",
            );
            return vec![];
        }
    };
    preview_auto_dark_theme_inner(&new);
    vec![]
}

// ── auto_light_theme (commit path) ──────────────────────────────────

/// State, cache, and visual mutation for `auto_light_theme`; the commit path.
/// Mirror of `set_auto_dark_theme_inner` for the light bucket.
pub(super) fn set_auto_light_theme_inner(app: &mut AppView, value: &str) {
    let Some(kind) = crate::theme::ThemeKind::from_name(value) else {
        tracing::warn!(
            target: "settings",
            key = "auto_light_theme",
            value = value,
            "unknown theme name — set_auto_light_theme_inner no-op",
        );
        return;
    };
    if kind.is_auto() {
        tracing::warn!(
            target: "settings",
            key = "auto_light_theme",
            "Auto is not a valid auto_light_theme value — no-op",
        );
        return;
    }
    let canonical = kind.display_name();
    app.current_ui.auto_light_theme = Some(canonical.to_string());
    crate::theme::cache::invalidate_auto_theme_config();
    if auto_theme_setting_is_live("auto_light_theme") {
        crate::theme::Theme::apply_kind(kind);
    }
}

pub(in crate::app::dispatch) fn set_auto_light_theme(
    app: &mut AppView,
    new: String,
) -> Vec<Effect> {
    let prev_canonical: &'static str = app
        .current_ui
        .auto_light_theme
        .as_deref()
        .and_then(crate::theme::canonical_name)
        .filter(|s| *s != "auto")
        .unwrap_or_else(|| crate::theme::ThemeKind::GrokDay.display_name());
    let new_canonical = match crate::theme::canonical_name(&new) {
        Some(c) if c != crate::theme::ThemeKind::Auto.display_name() => c,
        _ => {
            tracing::error!(
                target: "settings",
                key = "auto_light_theme",
                value = %new,
                "Action::SetAutoLightTheme dispatched with invalid name — no-op",
            );
            return vec![];
        }
    };
    set_auto_light_theme_inner(app, &new);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "auto_light_theme",
        value = %new_canonical,
        "setting changed",
    );
    app.show_toast(&save_theme_toast(
        "Auto light theme",
        crate::theme::display_name_for_canonical(new_canonical),
    ));
    vec![Effect::PersistSetting {
        key: "auto_light_theme",
        value: crate::settings::SettingValue::Enum(new_canonical),
        rollback_value: crate::settings::SettingValue::Enum(prev_canonical),
    }]
}

// ── auto_light_theme (preview path) ─────────────────────────────────

/// Preview-only mutation for `auto_light_theme`.
/// Mirror of `preview_auto_dark_theme_inner` for the light bucket.
fn preview_auto_light_theme_inner(value: &str) {
    let Some(kind) = crate::theme::ThemeKind::from_name(value) else {
        tracing::warn!(
            target: "settings",
            key = "auto_light_theme",
            value = value,
            "unknown theme name — preview_auto_light_theme_inner no-op",
        );
        return;
    };
    if kind.is_auto() {
        return;
    }
    if auto_theme_setting_is_live("auto_light_theme") {
        crate::theme::Theme::apply_kind(kind);
    }
}

pub(in crate::app::dispatch) fn preview_auto_light_theme(
    _app: &mut AppView,
    new: String,
) -> Vec<Effect> {
    match crate::theme::canonical_name(&new) {
        Some(c) if c != crate::theme::ThemeKind::Auto.display_name() => {}
        _ => {
            tracing::error!(
                target: "settings",
                key = "auto_light_theme",
                value = %new,
                "Action::PreviewAutoLightTheme dispatched with invalid name — no-op",
            );
            return vec![];
        }
    };
    preview_auto_light_theme_inner(&new);
    vec![]
}

// default_model resolves the display name to a `ModelId`
// It then emits both `Effect::SwitchModel` (active session) and `Effect::PersistSetting` (next-session default)
// No live preview: a model switch has ACP side effects

/// State-only mutation for `default_model`: set `agent.session.models.current` to the supplied id.
/// Returns `true` if the catalog contains `id`; `false` otherwise.
pub(in crate::app::dispatch) fn set_default_model_inner(
    app: &mut AppView,
    id: &acp::ModelId,
) -> bool {
    let ActiveView::Agent(aid) = app.active_view else {
        return false;
    };
    {
        let Some(agent) = app.agents.get_mut(&aid) else {
            return false;
        };
        if !agent.session.models.available.contains_key(id) {
            return false;
        }
        // Update the agent's session model state's current pointer
        // Subsequent reads (e.g. `current_model_name` via the pager snapshot) then reflect the new selection without waiting for the ACP roundtrip.
        // `set_current(_, None)` resets `reasoning_effort` to model default.
        agent.session.models.set_current(id.clone(), None);
    }
    // Mirror the new default into the app-level model state too
    // A later `/new` or `/clear` creates a fresh session by cloning `app.models` (`dispatch_new_session_inner_with_id`)
    // Without this mirror, that new session (and the welcome card it commits) would show the previous default until the next `x.ai/models/update` roundtrip
    if app.models.available.contains_key(id) {
        app.models.set_current(id.clone(), None);
    }
    true
}

/// Toast format for `default_model`, mirroring `save_theme_toast`.
/// Renders the user-friendly model name (NOT the internal id) so the toast text matches what the user typed.
fn save_default_model_toast(value: &str) -> String {
    format!("\u{2713} Default model: {value}")
}

/// Outer dispatcher for `Action::SetDefaultModel` / `Action::SaveDefaultModel`.
/// Switches and persists and toasts. `force` (picker Ctrl+S) persists even when
/// the model is already active; otherwise idempotent (same model = no-op).
/// Pi lane persists to Pi `settings.json`; Grok lane via `Effect::PersistSetting`.
pub(in crate::app::dispatch) fn set_default_model(
    app: &mut AppView,
    new_id: acp::ModelId,
    force: bool,
) -> Vec<Effect> {
    let ActiveView::Agent(aid) = app.active_view else {
        tracing::error!(
            target: "settings",
            key = "default_model",
            "Action::SetDefaultModel dispatched with no active agent — no-op",
        );
        return vec![];
    };

    // Snapshot the previous id and display name from the active agent's session (the same source `set_default_model_inner` mutates and the modal reads)
    let (prev_id, session_id, available_has_new, new_display, new_info) = {
        let Some(agent) = app.agents.get(&aid) else {
            tracing::error!(
                target: "settings",
                key = "default_model",
                "Action::SetDefaultModel: active_view::Agent points to missing agent",
            );
            return vec![];
        };
        let prev_id = agent.session.models.current.clone();
        let session_id = agent.session.session_id.clone();
        let available_has_new = agent.session.models.available.contains_key(&new_id);
        let new_display = agent.session.models.display_name_for(&new_id);
        let new_info = agent.session.models.available.get(&new_id).cloned();
        (prev_id, session_id, available_has_new, new_display, new_info)
    };

    if !available_has_new {
        tracing::error!(
            target: "settings",
            key = "default_model",
            id = ?new_id,
            "Action::SetDefaultModel dispatched with model id not in catalog — \
             validator skew; no-op",
        );
        return vec![];
    }

    // Usage is counted once the switch succeeds (see `handle_switch_model_complete`),
    // so a rejected or rolled-back switch never counts as a choice.
    // Idempotent unless forced: same model already active is a no-op. The
    // picker's Ctrl+S (`force`) must still persist the already-active model
    // as the default (Pi `app.models.save` parity).
    let changed = prev_id.as_ref() != Some(&new_id);
    if !changed && !force {
        return vec![];
    }

    if changed {
        let did_mutate = set_default_model_inner(app, &new_id);
        debug_assert!(did_mutate, "available_has_new gate guarantees mutation");
        refresh_open_settings_modals(app);
    }
    tracing::info!(
        target: "settings",
        key = "default_model",
        new = ?new_display,
        new_id = %new_id.0,
        prev_id = ?prev_id.as_ref().map(|id| id.0.as_ref()),
        "setting changed",
    );

    // Persist. Pi lane: the Grok `default_model` config does not drive Pi's
    // startup default, so write Pi `settings.json` instead (and only there
    // claim "Default model" in the toast). Grok lane: `PersistSetting`.
    let mut effects: Vec<Effect> = Vec::new();
    let mut toast = save_default_model_toast(&new_display);
    if app.external_agent {
        match crate::pi_model_cache::persist_pi_default_model(&new_id, new_info.as_ref()) {
            Ok(display) => {
                toast = save_default_model_toast(&display);
                if let Some(agent) = app.agents.get_mut(&aid) {
                    agent.session.models.default_model = Some(new_id.clone());
                }
                app.models.default_model = Some(new_id.clone());
            }
            Err(err) => {
                tracing::error!(
                    target: "settings",
                    key = "default_model",
                    %err,
                    "failed to persist Pi default model",
                );
                toast = format!("\u{2717} Failed to save default model: {err}");
            }
        }
    } else if !xai_grok_shell::agent::chat_modes::process_chat_mode_enabled() {
        // Persist the **model ID** (catalog key), not the display name.
        let new_id_str = new_id.0.to_string();
        let prev_id_str = prev_id
            .as_ref()
            .map(|id| id.0.to_string())
            .unwrap_or_default();
        effects.push(Effect::PersistSetting {
            key: "default_model",
            value: crate::settings::SettingValue::String(new_id_str),
            rollback_value: crate::settings::SettingValue::String(prev_id_str),
        });
        if let Some(agent) = app.agents.get_mut(&aid) {
            agent.session.models.default_model = Some(new_id.clone());
        }
        app.models.default_model = Some(new_id.clone());
    }
    app.show_toast(&toast);

    if !changed {
        // Forced save-as-default of the already-active model: persist only.
        return effects;
    }

    // Best-effort session-level switch
    // The `Effect::SwitchModel` pipeline handles its own deferred switch when no session id exists yet (see line 583 of this file)
    if let Some(sid) = session_id {
        // We already hold a reference path to the agent above; re-borrow mutably here to flip `model_switch_pending`
        if let Some(agent) = app.agents.get_mut(&aid) {
            agent.session.model_switch_pending = true;
        }
        effects.push(Effect::SwitchModel {
            agent_id: aid,
            session_id: sid,
            model_id: new_id,
            effort: None,
            prev_model_id: prev_id.clone(),
        });
    } else if let Some(agent) = app.agents.get_mut(&aid) {
        // No session id yet: stash for `EventLoop::on_session_created` to apply once the session id arrives
        // Mirrors `Action::SwitchModel` line 586
        agent.session.deferred_model_switch = Some(crate::app::agent::DeferredModelSwitch {
            model_id: new_id,
            effort: None,
            prev_model_id: prev_id,
        });
    }
    effects
}

/// Outer dispatcher for `Action::SaveDefaultThinkingLevel` (picker Ctrl+S on
/// an effort row, Pi `app.thinking.save` parity). Applies the effort to the
/// session (chained `/model` picker rows also switch the pending model) and,
/// on the Pi lane, persists it as Pi's `defaultThinkingLevel`. The Grok lane
/// has no persisted default-effort setting, so it switches the session only
/// and makes no default claim in the toast.
pub(in crate::app::dispatch) fn save_default_thinking_level(
    app: &mut AppView,
    model_id: acp::ModelId,
    effort: xai_grok_shell::sampling::types::ReasoningEffort,
) -> Vec<Effect> {
    let ActiveView::Agent(aid) = app.active_view else {
        return vec![];
    };
    let (session_id, prev_model, prev_effort, in_catalog) = {
        let Some(agent) = app.agents.get(&aid) else {
            return vec![];
        };
        (
            agent.session.session_id.clone(),
            agent.session.models.current.clone(),
            agent.session.models.reasoning_effort,
            agent.session.models.available.contains_key(&model_id),
        )
    };
    if !in_catalog {
        tracing::error!(
            target: "settings",
            key = "default_thinking_level",
            id = ?model_id,
            "SaveDefaultThinkingLevel dispatched with model id not in catalog — no-op",
        );
        return vec![];
    }

    let mut toast: Option<String> = None;
    if app.external_agent {
        match crate::pi_model_cache::persist_pi_default_thinking_level(effort) {
            Ok(level) => {
                if let Some(agent) = app.agents.get_mut(&aid) {
                    agent.session.models.default_thinking_level = Some(effort);
                }
                toast = Some(format!("\u{2713} Default thinking level: {level}"));
            }
            Err(err) => {
                tracing::error!(
                    target: "settings",
                    key = "default_thinking_level",
                    %err,
                    "failed to persist Pi default thinking level",
                );
                toast = Some(format!("\u{2717} Failed to save default thinking level: {err}"));
            }
        }
    }

    let changed = prev_model.as_ref() != Some(&model_id) || prev_effort != Some(effort);
    let mut effects: Vec<Effect> = Vec::new();
    if changed {
        match session_id {
            Some(sid) => {
                if let Some(agent) = app.agents.get_mut(&aid) {
                    agent.session.model_switch_pending = true;
                }
                effects.push(Effect::SwitchModel {
                    agent_id: aid,
                    session_id: sid,
                    model_id: model_id.clone(),
                    effort: Some(effort),
                    prev_model_id: prev_model.clone(),
                });
            }
            None => {
                // Mirror `Action::SwitchModel`'s deferred path (no session yet).
                if let Some(agent) = app.agents.get_mut(&aid) {
                    let prev_model_now = agent.session.models.current.clone();
                    let prev_effort_now = agent.session.models.reasoning_effort;
                    agent.session.models.set_current(model_id.clone(), Some(effort));
                    let resolved = agent.session.models.reasoning_effort;
                    let unchanged =
                        prev_model_now.as_ref() == Some(&model_id) && prev_effort_now == resolved;
                    if !unchanged {
                        let rollback_prev = agent
                            .session
                            .deferred_model_switch
                            .take()
                            .and_then(|prior| prior.prev_model_id)
                            .or(prev_model_now);
                        agent.session.deferred_model_switch =
                            Some(crate::app::agent::DeferredModelSwitch {
                                model_id: model_id.clone(),
                                effort: Some(effort),
                                prev_model_id: rollback_prev,
                            });
                        effects.push(Effect::PersistPreferredModel {
                            model_id: model_id.clone(),
                            reasoning_effort: resolved,
                        });
                    }
                }
            }
        }
    }
    if let Some(toast) = toast {
        app.show_toast(&toast);
    }
    effects
}

/// Clear the default model override.
/// Persists `[models].default = None`; does NOT mutate the active session's current model.
pub(in crate::app::dispatch) fn clear_default_model(app: &mut AppView) -> Vec<Effect> {
    // Active-agent snapshot: the previous model ID for the rollback payload
    // Use the model ID (catalog key), not the display name, so that rollback persists a value `resolve_default_model` can match
    let prev_id_str = if let ActiveView::Agent(aid) = app.active_view
        && let Some(agent) = app.agents.get(&aid)
    {
        agent
            .session
            .models
            .current
            .as_ref()
            .map(|id| id.0.to_string())
            .unwrap_or_default()
    } else {
        String::new()
    };

    // During the startup window `current` is None even if a default is on disk
    // Emit persist unconditionally; the shell de-dupes
    if prev_id_str.is_empty() {
        // Cosmetic toast even when the persist may be a no-op.
        tracing::info!(
            target: "settings",
            key = "default_model",
            value = "<cleared>",
            "setting changed (startup-window clear — pager mirror was already None; \
             persist proceeds to ensure disk state matches user intent)",
        );
        app.show_toast("\u{2713} Default model: cleared");
        return vec![Effect::PersistSetting {
            key: "default_model",
            value: crate::settings::SettingValue::String(String::new()),
            rollback_value: crate::settings::SettingValue::String(String::new()),
        }];
    }

    tracing::info!(
        target: "settings",
        key = "default_model",
        value = "<cleared>",
        prev_id = %prev_id_str,
        "setting changed",
    );
    refresh_open_settings_modals(app);
    app.show_toast("\u{2713} Default model: cleared");
    vec![Effect::PersistSetting {
        key: "default_model",
        value: crate::settings::SettingValue::String(String::new()),
        rollback_value: crate::settings::SettingValue::String(prev_id_str),
    }]
}

// Model-family settings: fork_secondary_model (and formerly web_search_model, session_summary_model, default_reasoning_effort)
// SHELL-OWNED. Unlike `default_model`, these do NOT mutate live runtime state; they update `current_ui` mirrors and persist.
// No live preview. Rollback touches only the disk and the mirror.

/// State-only mutation for `fork_secondary_model`.
/// Updates the `app.current_ui.fork_secondary_model` mirror so the modal indicator stays in sync.
/// The shell's config-reloader propagates the disk change to any running agents on the next fork.
pub(super) fn set_fork_secondary_model_inner(app: &mut AppView, value: String) {
    app.current_ui.fork_secondary_model = value;
}

/// Toast format for `fork_secondary_model`, mirroring `save_default_model_toast`.
/// Renders the user-friendly model name (NOT the internal id).
fn save_fork_secondary_model_toast(value: &str) -> String {
    format!("\u{2713} Fork secondary model: {value}")
}

/// Outer dispatcher for `Action::SetForkSecondaryModel`: mirror, persist, and toast.
/// Idempotent: the same id is a no-op.
pub(in crate::app::dispatch) fn set_fork_secondary_model(
    app: &mut AppView,
    new_id: acp::ModelId,
) -> Vec<Effect> {
    let ActiveView::Agent(aid) = app.active_view else {
        tracing::error!(
            target: "settings",
            key = "fork_secondary_model",
            "Action::SetForkSecondaryModel dispatched with no active agent — no-op",
        );
        return vec![];
    };
    let (new_display, available_has_new) = {
        let Some(agent) = app.agents.get(&aid) else {
            tracing::error!(
                target: "settings",
                key = "fork_secondary_model",
                "Action::SetForkSecondaryModel: active_view::Agent points to missing agent",
            );
            return vec![];
        };
        let display = agent.session.models.display_name_for(&new_id);
        let has = agent.session.models.available.contains_key(&new_id);
        (display, has)
    };
    if !available_has_new {
        tracing::error!(
            target: "settings",
            key = "fork_secondary_model",
            id = ?new_id,
            "Action::SetForkSecondaryModel dispatched with id not in catalog — \
             validator skew; no-op",
        );
        return vec![];
    }
    // Mirror, idempotency, persist, and rollback all use the model ID (catalog key), not the display name
    // The shell's `cfg.ui.fork_secondary_model` consumers match by slug / map key
    // The `current_value_for` fold-to-empty comparison checks against `models::default_model()`, also a slug
    let new_id_str = new_id.0.to_string();
    let prev_id_str = app.current_ui.fork_secondary_model.clone();
    if prev_id_str == new_id_str {
        // Idempotent fast-path: no-op for redundant writes.
        return vec![];
    }
    set_fork_secondary_model_inner(app, new_id_str.clone());
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "fork_secondary_model",
        new = ?new_display,
        new_id = %new_id_str,
        prev_id = %prev_id_str,
        "setting changed",
    );
    app.show_toast(&save_fork_secondary_model_toast(&new_display));
    vec![Effect::PersistSetting {
        key: "fork_secondary_model",
        value: crate::settings::SettingValue::String(new_id_str),
        rollback_value: crate::settings::SettingValue::String(prev_id_str),
    }]
}

/// Outer dispatcher for `Action::ClearForkSecondaryModel`.
/// Resets the persisted override to the built-in baseline (`xai_grok_shell::models::default_model()`).
pub(in crate::app::dispatch) fn clear_fork_secondary_model(app: &mut AppView) -> Vec<Effect> {
    let baseline = xai_grok_shell::models::default_model().to_string();
    let prev_id_str = app.current_ui.fork_secondary_model.clone();
    if prev_id_str == baseline {
        // Idempotent: already at baseline.
        app.show_toast("\u{2713} Fork secondary model: already at default");
        return vec![];
    }
    tracing::info!(
        target: "settings",
        key = "fork_secondary_model",
        value = "<cleared>",
        prev_id = %prev_id_str,
        "setting changed",
    );
    set_fork_secondary_model_inner(app, baseline);
    refresh_open_settings_modals(app);
    app.show_toast("\u{2713} Fork secondary model: cleared");
    vec![Effect::PersistSetting {
        key: "fork_secondary_model",
        // Persist payload is the empty sentinel: the shell helper interprets empty as "restore the baseline default", the same contract as `default_model`
        value: crate::settings::SettingValue::String(String::new()),
        rollback_value: crate::settings::SettingValue::String(prev_id_str),
    }]
}

/// State-only mutation for `recap_model`.
pub(super) fn set_recap_model_inner(app: &mut AppView, value: String) {
    app.current_ui.recap_model = value;
}

fn save_recap_model_toast(value: &str) -> String {
    format!("\u{2713} Recap model: {value}")
}

/// Outer dispatcher for `Action::SetRecapModel`.
pub(in crate::app::dispatch) fn set_recap_model(
    app: &mut AppView,
    new_id: acp::ModelId,
) -> Vec<Effect> {
    let ActiveView::Agent(aid) = app.active_view else {
        return vec![];
    };
    let (new_display, available_has_new) = {
        let Some(agent) = app.agents.get(&aid) else {
            return vec![];
        };
        let display = agent.session.models.display_name_for(&new_id);
        let has = agent.session.models.available.contains_key(&new_id);
        (display, has)
    };
    if !available_has_new {
        return vec![];
    }
    let new_id_str = new_id.0.to_string();
    let prev_id_str = app.current_ui.recap_model.clone();
    if prev_id_str == new_id_str {
        return vec![];
    }
    set_recap_model_inner(app, new_id_str.clone());
    refresh_open_settings_modals(app);
    app.show_toast(&save_recap_model_toast(&new_display));
    vec![Effect::PersistSetting {
        key: "recap_model",
        value: crate::settings::SettingValue::String(new_id_str),
        rollback_value: crate::settings::SettingValue::String(prev_id_str),
    }]
}

/// Outer dispatcher for `Action::ClearRecapModel`.
pub(in crate::app::dispatch) fn clear_recap_model(app: &mut AppView) -> Vec<Effect> {
    let prev_id_str = app.current_ui.recap_model.clone();
    if prev_id_str.is_empty() {
        app.show_toast("\u{2713} Recap model: already disabled");
        return vec![];
    }
    set_recap_model_inner(app, String::new());
    refresh_open_settings_modals(app);
    app.show_toast("\u{2713} Recap model: disabled");
    vec![Effect::PersistSetting {
        key: "recap_model",
        value: crate::settings::SettingValue::String(String::new()),
        rollback_value: crate::settings::SettingValue::String(prev_id_str),
    }]
}

/// Persist a Pi built-in tool preference for the next grok-pi session.
pub(in crate::app::dispatch) fn set_pi_builtin_tool(
    app: &mut AppView,
    tool: PiBuiltinTool,
    enabled: bool,
) -> Vec<Effect> {
    let previous_tools = app.current_ui.pi_builtin_tools.clone();
    let current = match tool {
        PiBuiltinTool::Read => &mut app.current_ui.pi_builtin_tools.read,
        PiBuiltinTool::Bash => &mut app.current_ui.pi_builtin_tools.bash,
        PiBuiltinTool::PowerShell => &mut app.current_ui.pi_builtin_tools.powershell,
        PiBuiltinTool::Edit => &mut app.current_ui.pi_builtin_tools.edit,
        PiBuiltinTool::Write => &mut app.current_ui.pi_builtin_tools.write,
        PiBuiltinTool::Grep => &mut app.current_ui.pi_builtin_tools.grep,
        PiBuiltinTool::Find => &mut app.current_ui.pi_builtin_tools.find,
        PiBuiltinTool::Ls => &mut app.current_ui.pi_builtin_tools.ls,
        PiBuiltinTool::Eval => &mut app.current_ui.pi_builtin_tools.eval,
        PiBuiltinTool::Codemode => &mut app.current_ui.pi_builtin_tools.codemode,
    };
    if *current == enabled {
        return vec![];
    }
    *current = enabled;
    let selected_tools = app.current_ui.pi_builtin_tools.clone();
    refresh_open_settings_modals(app);
    app.show_toast(&format!(
        "\u{2713} Pi {}: {} (next session)",
        match tool {
            PiBuiltinTool::Read => "read",
            PiBuiltinTool::Bash => "bash",
            PiBuiltinTool::PowerShell => "powershell",
            PiBuiltinTool::Edit => "edit",
            PiBuiltinTool::Write => "write",
            PiBuiltinTool::Grep => "grep",
            PiBuiltinTool::Find => "find",
            PiBuiltinTool::Ls => "ls",
            PiBuiltinTool::Eval => "eval",
            PiBuiltinTool::Codemode => "codemode",
        },
        if enabled { "on" } else { "off" },
    ));
    vec![Effect::PersistSetting {
        key: "pi_builtin_tools",
        value: crate::settings::SettingValue::PiBuiltinTools(selected_tools),
        rollback_value: crate::settings::SettingValue::PiBuiltinTools(previous_tools),
    }]
}

/// Persist the optional PSM SQLite catalog setting.
pub(in crate::app::dispatch) fn set_pi_bash(app: &mut AppView, enabled: bool) -> Vec<Effect> {
    let previous = app.current_ui.pi_bash;
    if previous == enabled {
        return vec![];
    }
    app.current_ui.pi_bash = enabled;
    refresh_open_settings_modals(app);
    let value = if enabled { "on" } else { "off" };
    app.show_toast(&format!(
        "\u{2713} Pi Bash bridge: {value} \u{2014} restart grok-pi to apply"
    ));
    vec![Effect::PersistSetting {
        key: "pi_bash",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(previous),
    }]
}

pub(in crate::app::dispatch) fn set_pi_eval(app: &mut AppView, requested: String) -> Vec<Effect> {
    let canonical = match requested.as_str() {
        "v2" => "v2",
        _ => "v1",
    };
    let previous = match app.current_ui.pi_eval.as_str() {
        "v2" => "v2",
        _ => "v1",
    };
    if previous == canonical {
        return vec![];
    }
    app.current_ui.pi_eval = canonical.to_string();
    refresh_open_settings_modals(app);
    app.show_toast(&format!(
        "\u{2713} Eval bridge version: {canonical} \u{2014} restart grok-pi to apply"
    ));
    vec![Effect::PersistSetting {
        key: "pi_eval",
        value: crate::settings::SettingValue::Enum(canonical),
        rollback_value: crate::settings::SettingValue::Enum(previous),
    }]
}

pub(in crate::app::dispatch) fn set_pi_eval_v2_language(
    app: &mut AppView,
    requested: String,
) -> Vec<Effect> {
    let canonical = match requested.as_str() {
        "py" => "py",
        "all" => "all",
        _ => "js",
    };
    let previous = match app.current_ui.pi_eval_v2_language.as_str() {
        "py" => "py",
        "all" => "all",
        _ => "js",
    };
    if previous == canonical {
        return vec![];
    }
    app.current_ui.pi_eval_v2_language = canonical.to_string();
    refresh_open_settings_modals(app);
    app.show_toast(&format!(
        "\u{2713} Eval v2 language: {canonical} \u{2014} restart grok-pi to apply"
    ));
    vec![Effect::PersistSetting {
        key: "pi_eval_v2_language",
        value: crate::settings::SettingValue::Enum(canonical),
        rollback_value: crate::settings::SettingValue::Enum(previous),
    }]
}

pub(super) fn set_pi_eval_v2_display_mode_inner(app: &mut AppView, mode: &str) {
    let canonical = if mode.eq_ignore_ascii_case("legacy") {
        "legacy"
    } else {
        "effects"
    };
    crate::appearance::cache::set_pi_eval_v2_effects_first(canonical == "effects");
    app.current_ui.pi_eval_v2_display_mode = canonical.to_string();
    for agent in app.agents.values_mut() {
        agent.scrollback.invalidate_heights();
        for child in agent.subagent_views.values_mut() {
            child.scrollback.invalidate_heights();
        }
    }
}

/// Set Eval v2 presentation and persist it to `[ui]`. This is display-only and
/// takes effect immediately for existing scrollback blocks.
pub(in crate::app::dispatch) fn set_pi_eval_v2_display_mode(
    app: &mut AppView,
    requested: String,
) -> Vec<Effect> {
    let previous = if crate::appearance::cache::load_pi_eval_v2_effects_first() {
        "effects"
    } else {
        "legacy"
    };
    let canonical = match requested.trim().to_ascii_lowercase().as_str() {
        "legacy" => "legacy",
        "toggle" if previous == "effects" => "legacy",
        "toggle" => "effects",
        _ => "effects",
    };
    if previous == canonical {
        return vec![];
    }
    set_pi_eval_v2_display_mode_inner(app, canonical);
    refresh_open_settings_modals(app);
    app.show_toast(&format!("✓ Eval v2 display: {canonical}"));
    vec![Effect::PersistSetting {
        key: "pi_eval_v2_display_mode",
        value: crate::settings::SettingValue::Enum(canonical),
        rollback_value: crate::settings::SettingValue::Enum(previous),
    }]
}

pub(in crate::app::dispatch) fn set_pi_eval_v2_only(
    app: &mut AppView,
    enabled: bool,
) -> Vec<Effect> {
    let previous = app.current_ui.pi_eval_v2_only;
    if previous == enabled {
        return vec![];
    }
    app.current_ui.pi_eval_v2_only = enabled;
    refresh_open_settings_modals(app);
    let value = if enabled { "on" } else { "off" };
    app.show_toast(&format!(
        "\u{2713} Eval v2 only: {value} \u{2014} restart grok-pi to apply"
    ));
    vec![Effect::PersistSetting {
        key: "pi_eval_v2_only",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(previous),
    }]
}

pub(in crate::app::dispatch) fn set_pi_eval_mcp(app: &mut AppView, enabled: bool) -> Vec<Effect> {
    let previous = app.current_ui.pi_eval_mcp;
    if previous == enabled {
        return vec![];
    }
    app.current_ui.pi_eval_mcp = enabled;
    refresh_open_settings_modals(app);
    let value = if enabled { "on" } else { "off" };
    app.show_toast(&format!(
        "Eval MCP: {value} — restart grok-pi to apply (requires Eval v2 only)"
    ));
    vec![Effect::PersistSetting {
        key: "pi_eval_mcp",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(previous),
    }]
}

fn start_omp_shell_install(app: &mut AppView) -> Vec<Effect> {
    if let Some(prev) = app.omp_shell_install_modal.take() {
        prev.cancel
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }
    app.omp_shell_install_generation = app.omp_shell_install_generation.wrapping_add(1);
    let generation = app.omp_shell_install_generation;
    let modal = crate::views::omp_shell_install_modal::OmpShellInstallModalState::new(generation);
    let cancel = std::sync::Arc::clone(&modal.cancel);
    let progress = std::sync::Arc::clone(&modal.progress);
    app.omp_shell_install_modal = Some(modal);
    refresh_open_settings_modals(app);
    vec![Effect::InstallOmpShellHost {
        generation,
        cancel,
        progress,
    }]
}

pub(in crate::app::dispatch) fn set_pi_omp_shell(app: &mut AppView, enabled: bool) -> Vec<Effect> {
    let previous = app.current_ui.pi_omp_shell;
    if previous == enabled {
        return vec![];
    }
    if enabled
        && xai_grok_shell::util::omp_shell_install::find_installed_omp_shell_host().is_none()
    {
        // Keep `pi_omp_shell` OFF until the standalone `grok-pi-shell-host`
        // binary is downloaded, extracted, and passes `--handshake`.
        return start_omp_shell_install(app);
    }
    app.current_ui.pi_omp_shell = enabled;
    refresh_open_settings_modals(app);
    let value = if enabled { "on" } else { "off" };
    app.show_toast(&format!(
        "\u{2713} OMP Shell backend: {value} \u{2014} restart grok-pi to apply"
    ));
    vec![Effect::PersistSetting {
        key: "pi_omp_shell",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(previous),
    }]
}

pub(in crate::app::dispatch) fn cancel_omp_shell_install(app: &mut AppView) -> Vec<Effect> {
    if let Some(modal) = app.omp_shell_install_modal.take() {
        modal
            .cancel
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }
    app.omp_shell_install_generation = app.omp_shell_install_generation.wrapping_add(1);
    refresh_open_settings_modals(app);
    vec![]
}

pub(in crate::app::dispatch) fn retry_omp_shell_install(app: &mut AppView) -> Vec<Effect> {
    start_omp_shell_install(app)
}

pub(in crate::app::dispatch) fn finish_omp_shell_install(
    app: &mut AppView,
    generation: u64,
    result: Result<std::path::PathBuf, String>,
) -> Vec<Effect> {
    if generation != app.omp_shell_install_generation {
        return vec![];
    }
    match result {
        Ok(path) => {
            app.omp_shell_install_modal = None;
            let previous = app.current_ui.pi_omp_shell;
            app.current_ui.pi_omp_shell = true;
            refresh_open_settings_modals(app);
            app.show_toast(&format!(
                "\u{2713} OMP Shell installed ({}) & enabled \u{2014} restart grok-pi to apply",
                path.display()
            ));
            vec![Effect::PersistSetting {
                key: "pi_omp_shell",
                value: crate::settings::SettingValue::Bool(true),
                rollback_value: crate::settings::SettingValue::Bool(previous),
            }]
        }
        Err(err) => {
            if let Some(modal) = app.omp_shell_install_modal.as_ref() {
                modal.set_failed(err);
            }
            app.current_ui.pi_omp_shell = false;
            refresh_open_settings_modals(app);
            vec![]
        }
    }
}

pub(in crate::app::dispatch) fn set_psm_resume_index(
    app: &mut AppView,
    enabled: bool,
) -> Vec<Effect> {
    let previous = app.current_ui.psm_resume_index;
    if previous == enabled {
        return vec![];
    }
    app.current_ui.psm_resume_index = enabled;
    crate::appearance::cache::set_psm_resume_index(enabled);
    refresh_open_settings_modals(app);
    app.show_toast(&save_success_toast("PSM resume index", enabled));
    vec![Effect::PersistSetting {
        key: "psm_resume_index",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(previous),
    }]
}

pub(in crate::app::dispatch) fn set_pi_tree_file_rollback(
    app: &mut AppView,
    enabled: bool,
) -> Vec<Effect> {
    let previous = app.current_ui.pi_tree_file_rollback;
    if previous == enabled {
        return vec![];
    }
    app.current_ui.pi_tree_file_rollback = enabled;
    refresh_open_settings_modals(app);
    app.show_toast(&save_success_toast("Pi tree file rollback", enabled));
    vec![Effect::PersistSetting {
        key: "pi_tree_file_rollback",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(previous),
    }]
}

pub(in crate::app::dispatch) fn set_pi_tree_skip_summary_prompt(
    app: &mut AppView,
    enabled: bool,
) -> Vec<Effect> {
    let previous = app.current_ui.pi_tree_skip_summary_prompt;
    if previous == enabled {
        return vec![];
    }
    app.current_ui.pi_tree_skip_summary_prompt = enabled;
    refresh_open_settings_modals(app);
    app.show_toast(&save_success_toast("Pi tree skip summary prompt", enabled));
    vec![Effect::PersistSetting {
        key: "pi_tree_skip_summary_prompt",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(previous),
    }]
}

pub(in crate::app::dispatch) fn set_host_feature_bool(
    app: &mut AppView,
    key: xai_grok_shell::host_features::HostFeatureKey,
    enabled: bool,
) -> Vec<Effect> {
    let Some(spec) = xai_grok_shell::host_features::feature_spec(key) else {
        tracing::error!(target: "settings", key = key.as_str(), "unknown host feature");
        return vec![];
    };
    let previous = spec.current_bool(&app.current_ui);
    if previous == enabled {
        return vec![];
    }
    spec.set_bool(&mut app.current_ui, enabled);
    // The turn status row reads this preference from the render-thread cache
    // every frame. Keep it live so an F2 toggle applies without a restart.
    if spec.key.as_str() == "pi_working_message" {
        crate::appearance::cache::set_pi_working_message(enabled);
    }
    refresh_open_settings_modals(app);
    let value = if enabled { "on" } else { "off" };
    if spec.restart_required {
        app.show_toast(&format!(
            "\u{2713} {}: {value} \u{2014} restart grok-pi to apply",
            spec.label
        ));
    } else {
        app.show_toast(&format!("\u{2713} {}: {value}", spec.label));
    }
    vec![Effect::PersistSetting {
        key: spec.key.as_str(),
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(previous),
    }]
}

pub(in crate::app::dispatch) fn set_pi_ask_user_question_notifications(
    app: &mut AppView,
    enabled: bool,
) -> Vec<Effect> {
    let previous = app.current_ui.pi_ask_user_question_notifications;
    if previous == enabled {
        return vec![];
    }
    app.current_ui.pi_ask_user_question_notifications = enabled;
    refresh_open_settings_modals(app);
    let value = if enabled { "on" } else { "off" };
    app.show_toast(&format!("\u{2713} Q&A desktop notifications: {value}"));
    vec![Effect::PersistSetting {
        key: "pi_ask_user_question_notifications",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(previous),
    }]
}

/// Persist a side-call model slot (recap/btw fallback chain).
pub(in crate::app::dispatch) fn set_model_slot(
    app: &mut AppView,
    key: &'static str,
    value: String,
) -> Vec<Effect> {
    let previous = match key {
        "recap_model_2" => app.current_ui.recap_model_2.clone(),
        "recap_model_3" => app.current_ui.recap_model_3.clone(),
        "btw_model" => app.current_ui.btw_model.clone(),
        "btw_model_2" => app.current_ui.btw_model_2.clone(),
        "btw_model_3" => app.current_ui.btw_model_3.clone(),
        other => {
            tracing::error!(key = other, "set_model_slot: unknown key");
            return vec![];
        }
    };
    if previous == value {
        return vec![];
    }
    match key {
        "recap_model_2" => app.current_ui.recap_model_2 = value.clone(),
        "recap_model_3" => app.current_ui.recap_model_3 = value.clone(),
        "btw_model" => app.current_ui.btw_model = value.clone(),
        "btw_model_2" => app.current_ui.btw_model_2 = value.clone(),
        "btw_model_3" => app.current_ui.btw_model_3 = value.clone(),
        _ => {}
    }
    refresh_open_settings_modals(app);
    let label = if value.is_empty() {
        "cleared"
    } else {
        value.as_str()
    };
    app.show_toast(&format!("\u{2713} {key}: {label}"));
    vec![Effect::PersistSetting {
        key,
        value: crate::settings::SettingValue::String(value),
        rollback_value: crate::settings::SettingValue::String(previous),
    }]
}

pub(in crate::app::dispatch) fn set_pi_cache_graph(
    app: &mut AppView,
    enabled: bool,
) -> Vec<Effect> {
    let previous = app.current_ui.pi_cache_graph;
    if previous == enabled {
        return vec![];
    }
    app.current_ui.pi_cache_graph = enabled;
    refresh_open_settings_modals(app);
    let value = if enabled { "on" } else { "off" };
    app.show_toast(&format!("\u{2713} Pi cache graph in Context: {value}"));
    vec![Effect::PersistSetting {
        key: "pi_cache_graph",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(previous),
    }]
}

pub(in crate::app::dispatch) fn set_pi_config_skill(
    app: &mut AppView,
    enabled: bool,
) -> Vec<Effect> {
    let previous = app.current_ui.pi_config_skill;
    if previous == enabled {
        return vec![];
    }
    app.current_ui.pi_config_skill = enabled;
    refresh_open_settings_modals(app);
    let value = if enabled { "on" } else { "off" };
    app.show_toast(&format!(
        "\u{2713} Pi config skill: {value} \u{2014} restart grok-pi to apply"
    ));
    vec![Effect::PersistSetting {
        key: "pi_config_skill",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(previous),
    }]
}

pub(super) fn set_pi_user_markdown_inner(app: &mut AppView, enabled: bool) {
    crate::appearance::cache::set_pi_user_markdown(enabled);
    app.current_ui.pi_user_markdown = enabled;
    for agent in app.agents.values_mut() {
        agent.scrollback.apply_pi_user_markdown_flip(enabled);
        for child in agent.subagent_views.values_mut() {
            child.scrollback.apply_pi_user_markdown_flip(enabled);
        }
    }
}

pub(in crate::app::dispatch) fn set_pi_user_markdown(
    app: &mut AppView,
    enabled: bool,
) -> Vec<Effect> {
    let previous = app.current_ui.pi_user_markdown;
    if previous == enabled && crate::appearance::cache::load_pi_user_markdown() == enabled {
        return vec![];
    }
    set_pi_user_markdown_inner(app, enabled);
    refresh_open_settings_modals(app);
    let value = if enabled { "on" } else { "off" };
    app.show_toast(&format!("\u{2713} Markdown user messages: {value}"));
    vec![Effect::PersistSetting {
        key: "pi_user_markdown",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(previous),
    }]
}

pub(super) fn set_pi_at_search_hidden_inner(app: &mut AppView, enabled: bool) {
    app.current_ui.pi_at_search_hidden = enabled;
    for agent in app.agents.values_mut() {
        agent.prompt.file_search.set_default_hidden(enabled);
        for child in agent.subagent_views.values_mut() {
            child.prompt.file_search.set_default_hidden(enabled);
        }
    }
}

pub(in crate::app::dispatch) fn set_pi_at_search_hidden(
    app: &mut AppView,
    enabled: bool,
) -> Vec<Effect> {
    let previous = app.current_ui.pi_at_search_hidden;
    if previous == enabled {
        return vec![];
    }
    set_pi_at_search_hidden_inner(app, enabled);
    refresh_open_settings_modals(app);
    let value = if enabled { "on" } else { "off" };
    app.show_toast(&format!("\u{2713} Hidden files in @ search: {value}"));
    vec![Effect::PersistSetting {
        key: "pi_at_search_hidden",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(previous),
    }]
}

pub(in crate::app::dispatch) fn set_pi_keep_multi_agent(
    app: &mut AppView,
    enabled: bool,
) -> Vec<Effect> {
    let previous = app.current_ui.pi_keep_multi_agent;
    if previous == enabled {
        return vec![];
    }
    app.current_ui.pi_keep_multi_agent = enabled;
    refresh_open_settings_modals(app);
    let value = if enabled { "on" } else { "off" };
    app.show_toast(&format!("\u{2713} Keep multi-agent on /new: {value}"));
    vec![Effect::PersistSetting {
        key: "pi_keep_multi_agent",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(previous),
    }]
}

pub(in crate::app::dispatch) fn set_show_other_tool_args(
    app: &mut AppView,
    enabled: bool,
) -> Vec<Effect> {
    let previous = app.current_ui.show_other_tool_args;
    if previous == enabled && app.appearance.show_other_tool_args == enabled {
        return vec![];
    }
    app.current_ui.show_other_tool_args = enabled;
    let mut config = app.appearance.clone();
    config.show_other_tool_args = enabled;
    app.set_appearance(config);
    refresh_open_settings_modals(app);
    let value = if enabled { "on" } else { "off" };
    app.show_toast(&format!("\u{2713} Other tool args: {value}"));
    vec![Effect::PersistSetting {
        key: "show_other_tool_args",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(previous),
    }]
}

pub(in crate::app::dispatch) fn set_review_file_tree(
    app: &mut AppView,
    enabled: bool,
) -> Vec<Effect> {
    let previous = app.current_ui.review_file_tree;
    if previous == enabled {
        return vec![];
    }
    app.current_ui.review_file_tree = enabled;
    // Keep open review modal in sync without forcing a full reopen.
    if let crate::app::app_view::ActiveView::Agent(id) = app.active_view
        && let Some(agent) = app.agents.get_mut(&id)
        && let Some(review) = agent.review_state.as_mut()
    {
        review.set_tree_mode(enabled);
    }
    refresh_open_settings_modals(app);
    let value = if enabled { "tree" } else { "flat" };
    app.show_toast(&format!("\u{2713} Review file list: {value}"));
    vec![Effect::PersistSetting {
        key: "review_file_tree",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(previous),
    }]
}

pub(in crate::app::dispatch) fn set_review_include_reads(
    app: &mut AppView,
    enabled: bool,
) -> Vec<Effect> {
    let previous = app.current_ui.review_include_reads;
    if previous == enabled {
        return vec![];
    }
    app.current_ui.review_include_reads = enabled;
    if let crate::app::app_view::ActiveView::Agent(id) = app.active_view
        && let Some(agent) = app.agents.get_mut(&id)
        && let Some(review) = agent.review_state.as_mut()
    {
        // Rebuild file set from live scrollback (range stored on state).
        let files = crate::views::review::extract_review_files(
            &agent.scrollback,
            review.entry_range.clone(),
            if enabled {
                crate::views::review::ReviewKindFilter::All
            } else {
                crate::views::review::ReviewKindFilter::Changes
            },
        );
        review.replace_files(files, enabled);
        review.ensure_viewer(&agent.scrollback);
    }
    refresh_open_settings_modals(app);
    app.show_toast(if enabled {
        "\u{2713} Review includes reads"
    } else {
        "\u{2713} Review: changes only"
    });
    vec![Effect::PersistSetting {
        key: "review_include_reads",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(previous),
    }]
}

pub(in crate::app::dispatch) fn set_pi_custom_tool_renderer(
    app: &mut AppView,
    enabled: bool,
) -> Vec<Effect> {
    let previous = app.current_ui.pi_custom_tool_renderer;
    if previous == enabled {
        return vec![];
    }
    app.current_ui.pi_custom_tool_renderer = enabled;
    refresh_open_settings_modals(app);
    let value = if enabled { "Pi element" } else { "JSON" };
    app.show_toast(&format!("\u{2713} Custom tool Enter popup: {value}"));
    vec![Effect::PersistSetting {
        key: "pi_custom_tool_renderer",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(previous),
    }]
}

/// State-only mutation for auto session-recap toggle.
pub(super) fn set_session_recap_inner(app: &mut AppView, enabled: bool) {
    app.current_ui.session_recap = Some(enabled);
    app.notification_service.set_session_recap(enabled);
}

/// Outer dispatcher for `Action::SetSessionRecap`.
pub(in crate::app::dispatch) fn set_session_recap(app: &mut AppView, enabled: bool) -> Vec<Effect> {
    let prev = app.current_ui.session_recap.unwrap_or(true);
    if prev == enabled {
        return vec![];
    }
    set_session_recap_inner(app, enabled);
    refresh_open_settings_modals(app);
    app.show_toast(if enabled {
        "\u{2713} Session recap: on"
    } else {
        "\u{2713} Session recap: off"
    });
    vec![Effect::PersistSetting {
        key: "session_recap",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(prev),
    }]
}

/// State-only mutation for optional Mermaid generation in Recap.
pub(super) fn set_recap_mermaid_inner(app: &mut AppView, enabled: bool) {
    app.current_ui.recap_mermaid = Some(enabled);
}

pub(in crate::app::dispatch) fn set_recap_mermaid(app: &mut AppView, enabled: bool) -> Vec<Effect> {
    let prev = app.current_ui.recap_mermaid.unwrap_or(false);
    if prev == enabled {
        return vec![];
    }
    set_recap_mermaid_inner(app, enabled);
    refresh_open_settings_modals(app);
    app.show_toast(if enabled {
        "✓ Recap Mermaid: on"
    } else {
        "✓ Recap Mermaid: off"
    });
    vec![Effect::PersistSetting {
        key: "recap_mermaid",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(prev),
    }]
}

/// State-only mutation for OSC 9;4 terminal-tab progress indicators.
pub(super) fn set_progress_bar_inner(app: &mut AppView, enabled: bool) {
    app.current_ui.progress_bar = Some(enabled);
    if let Some(escapes) = app.notification_service.set_progress_bar(enabled) {
        app.pending_notification_escapes
            .get_or_insert_with(String::new)
            .push_str(&escapes);
    }
}

/// Outer dispatcher for `Action::SetProgressBar`.
pub(in crate::app::dispatch) fn set_progress_bar(app: &mut AppView, enabled: bool) -> Vec<Effect> {
    let prev = app.current_ui.progress_bar.unwrap_or(false);
    if prev == enabled {
        return vec![];
    }
    set_progress_bar_inner(app, enabled);
    refresh_open_settings_modals(app);
    app.show_toast(if enabled {
        "\u{2713} Terminal tab progress: on"
    } else {
        "\u{2713} Terminal tab progress: off"
    });
    vec![Effect::PersistSetting {
        key: "progress_bar",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(prev),
    }]
}

/// Outer dispatcher for `Action::SetRemoteTuiFooter`.
pub(in crate::app::dispatch) fn set_remote_tui_footer(
    app: &mut AppView,
    enabled: bool,
) -> Vec<Effect> {
    let prev = app.current_ui.remote_tui_footer.unwrap_or(false);
    if prev == enabled {
        return vec![];
    }
    app.current_ui.remote_tui_footer = Some(enabled);
    app.refresh_external_ui_surface();
    refresh_open_settings_modals(app);
    app.show_toast(if enabled {
        "✓ Remote TUI footer: on"
    } else {
        "✓ Remote TUI footer: off"
    });
    vec![Effect::PersistSetting {
        key: "remote_tui_footer",
        value: crate::settings::SettingValue::Bool(enabled),
        rollback_value: crate::settings::SettingValue::Bool(prev),
    }]
}

// `web_search_model`, `session_summary_model`, and
// `default_reasoning_effort` setters were removed alongside their
// registry entries. Mirror fields and TOML schema stay for compat.

// max_thoughts_width is an Int-valued setting
// The registry hands over an `i64`; it is clamped to `(min, max)` bounds and cast to `u16`
// Live application goes through `app.current_ui.max_thoughts_width`

/// Clamp `i64` to the registered `max_thoughts_width` bounds.
/// Bounds imported from `settings::defs` (single source of truth).
fn clamp_max_thoughts_width(value: i64) -> i64 {
    value.clamp(
        crate::settings::defs::MAX_THOUGHTS_WIDTH_MIN,
        crate::settings::defs::MAX_THOUGHTS_WIDTH_MAX,
    )
}

/// State-only mutation for `max_thoughts_width`.
/// Updates the `app.current_ui.max_thoughts_width` field; the renderer picks up the new value on the next frame.
pub(super) fn set_max_thoughts_width_inner(app: &mut AppView, value: i64) {
    app.current_ui.max_thoughts_width = clamp_max_thoughts_width(value) as u16;
}

/// Outer dispatcher for `Action::SetMaxThoughtsWidth`: state, refresh, persist, and toast.
pub(in crate::app::dispatch) fn set_max_thoughts_width(app: &mut AppView, new: i64) -> Vec<Effect> {
    let prev = app.current_ui.max_thoughts_width as i64;
    let clamped = clamp_max_thoughts_width(new);
    if prev == clamped {
        // Idempotent fast-path: no-op for redundant writes.
        // Matches the bool setters' idempotency contract
        return vec![];
    }
    set_max_thoughts_width_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "max_thoughts_width",
        value = clamped,
        "setting changed",
    );
    app.show_toast(&format!("\u{2713} Max thoughts width: {clamped}"));
    vec![Effect::PersistSetting {
        key: "max_thoughts_width",
        value: crate::settings::SettingValue::Int(clamped),
        rollback_value: crate::settings::SettingValue::Int(prev),
    }]
}

// The `auto_compact_threshold_percent` setter was removed alongside its registry entry
// The mirror field stays for compat

// show_tips and auto_update are SHELL-OWNED `Option<bool>` setters
// Changes take effect on next session start (restart_required: true).
// The first commit of the default value persists, so the resolver can tell user intent from a managed default

/// Effective-default lookup for the `Option<bool>` AppView mirrors (`show_tips`, `auto_update`, ask_user_question timeout).
/// Matches the consumer's `.unwrap_or(...)` fallback.
pub(super) fn pr13_effective_default(key: &str) -> Option<bool> {
    use xai_grok_tools::implementations::grok_build::ask_user_question;
    match key {
        "show_tips" => Some(true),
        "auto_update" => Some(true),
        "toolset.ask_user_question.timeout_enabled" => {
            Some(ask_user_question::DEFAULT_ASK_USER_QUESTION_TIMEOUT_ENABLED)
        }
        _ => None,
    }
}

/// State-only mutation for `show_tips`.
pub(super) fn set_show_tips_inner(app: &mut AppView, value: bool) {
    app.show_tips = Some(value);
}

/// Outer dispatcher for `Action::SetShowTips`.
pub(in crate::app::dispatch) fn set_show_tips(app: &mut AppView, new: bool) -> Vec<Effect> {
    let prev_state = app.show_tips;
    let prev_effective = prev_state.unwrap_or(true);
    if prev_effective == new && prev_state.is_some() {
        // Idempotent fast-path
        // `.is_some()` lets the first commit of the default value persist (so the resolver sees user intent)
        return vec![];
    }
    set_show_tips_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(target: "settings", key = "show_tips", value = new, "setting changed");
    // Restart-required: cue in the toast.
    app.show_toast(&format!(
        "{} (restart to apply)",
        save_success_toast("Show tips", new),
    ));
    vec![Effect::PersistSetting {
        key: "show_tips",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev_effective),
    }]
}

/// State-only mutation for `auto_update`.
pub(super) fn set_auto_update_inner(app: &mut AppView, value: bool) {
    app.auto_update = Some(value);
}

/// Outer dispatcher for `Action::SetAutoUpdate`.
pub(in crate::app::dispatch) fn set_auto_update(app: &mut AppView, new: bool) -> Vec<Effect> {
    let prev_state = app.auto_update;
    let prev_effective = prev_state.unwrap_or(true);
    if prev_effective == new && prev_state.is_some() {
        return vec![];
    }
    set_auto_update_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(target: "settings", key = "auto_update", value = new, "setting changed");
    app.show_toast(&format!(
        "{} (restart to apply)",
        save_success_toast("Auto-update", new),
    ));
    vec![Effect::PersistSetting {
        key: "auto_update",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev_effective),
    }]
}

// ---------------------------------------------------------------------------
// display_refresh_auto_cadence is a SHELL-OWNED nested Option on `[ui.display_refresh].auto_cadence_enabled`. Restart-required.
// ---------------------------------------------------------------------------

/// State-only mutation for `display_refresh_auto_cadence`.
pub(super) fn set_display_refresh_auto_cadence_inner(app: &mut AppView, value: bool) {
    app.current_ui.display_refresh.auto_cadence_enabled = Some(value);
}

/// Outer dispatcher for `Action::SetDisplayRefreshAutoCadence`.
pub(in crate::app::dispatch) fn set_display_refresh_auto_cadence(
    app: &mut AppView,
    new: bool,
) -> Vec<Effect> {
    let prev_state = app.current_ui.display_refresh.auto_cadence_enabled;
    let prev_effective = prev_state.unwrap_or(false);
    if prev_effective == new && prev_state.is_some() {
        return vec![];
    }
    set_display_refresh_auto_cadence_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "display_refresh_auto_cadence",
        value = new,
        "setting changed",
    );
    app.show_toast(&format!(
        "{} (restart to apply)",
        save_success_toast("Match display refresh rate", new),
    ));
    vec![Effect::PersistSetting {
        key: "display_refresh_auto_cadence",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev_effective),
    }]
}

/// State-only mutation for `skip_welcome`.
pub(super) fn set_skip_welcome_inner(app: &mut AppView, value: bool) {
    app.current_ui.skip_welcome = Some(value);
    crate::appearance::cache::set_skip_welcome(value);
}

/// Outer dispatcher for `Action::SetSkipWelcome`.
/// SHELL-OWNED: cache mirror and `[ui].skip_welcome` via `Effect::PersistSetting`.
/// Restart-required, because startup picks the landing view once.
pub(in crate::app::dispatch) fn set_skip_welcome(app: &mut AppView, new: bool) -> Vec<Effect> {
    let prev = crate::appearance::cache::load_skip_welcome();
    if prev == new && app.current_ui.skip_welcome.is_some() {
        // `.is_some()` lets the first commit of the default value persist
        // (so the resolver can tell user intent from a managed default).
        return vec![];
    }
    set_skip_welcome_inner(app, new);
    refresh_open_settings_modals(app);
    tracing::info!(
        target: "settings",
        key = "skip_welcome",
        value = new,
        "setting changed",
    );
    app.show_toast(&format!(
        "{} (restart to apply)",
        save_success_toast("Skip welcome screen", new),
    ));
    vec![Effect::PersistSetting {
        key: "skip_welcome",
        value: crate::settings::SettingValue::Bool(new),
        rollback_value: crate::settings::SettingValue::Bool(prev),
    }]
}
