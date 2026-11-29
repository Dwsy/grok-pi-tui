pub mod config;
pub mod focus;
pub mod hooks;
pub mod program_resume;
pub mod program_status;
pub mod progress;
pub mod protocol;
pub mod sleep;
pub(crate) mod system;
pub mod title;
pub mod tmux;

use std::time::{Duration, Instant};

use crate::render::draw::EscapeWriter;
use program_resume::{ProgramResumeCommand, ProgramResumeSender};

/// Ghostty resets the OSC 9;4 progress indicator after ~15 s of silence.
/// Re-send the sequence at this interval to keep it alive.
const PROGRESS_KEEPALIVE: Duration = Duration::from_secs(5);

pub use config::{
    NotificationCondition, NotificationConfig, NotificationEventKind, NotificationHook,
    NotificationMethod, TitleConfig, TitleItem,
};
pub use title::TitleState;

pub struct NotificationEvent {
    pub kind: NotificationEventKind,
    pub title: String,
    pub body: String,
    pub session_id: Option<String>,
}

/// Reports how to resume this session to terminals that support OSC 7577.
///
/// The terminal holds one command per process. It is replaced when the command changes (new, resumed or forked
/// session, first message written) and cleared when the user quits.
struct ProgramResumeReporter {
    sender: ProgramResumeSender,
    /// The command the terminal currently holds for this process. `None` when it holds none.
    reported: Option<String>,
}

impl ProgramResumeReporter {
    fn new(token: String) -> Self {
        Self {
            sender: ProgramResumeSender::new(token),
            reported: None,
        }
    }

    /// Report `command` if it changed since the last report.
    ///
    /// A command the protocol cannot carry is cleared instead, so the terminal does not resume an older one in
    /// its place.
    fn report(&mut self, command: Option<&ProgramResumeCommand>, writer: &EscapeWriter) {
        let sequence = command
            .and_then(|cmd| program_resume::format_resume(cmd, &self.sender))
            .unwrap_or_else(|| program_resume::format_clear(&self.sender));
        if self.reported.as_deref() == Some(sequence.as_str()) {
            return;
        }
        self.reported = Some(sequence.clone());
        writer.emit(sequence.into_bytes());
    }

    /// Remove the command because the user quit.
    ///
    /// Ending grok-pi through the terminal (`SIGHUP`, `SIGTERM`) never reaches this, because that is exactly
    /// when the terminal needs the command.
    fn clear(&mut self, writer: &EscapeWriter) {
        if self.reported.is_none() {
            return;
        }
        self.reported = None;
        writer.emit(program_resume::format_clear(&self.sender).into_bytes());
    }
}

pub struct NotificationService {
    config: NotificationConfig,
    pub focus_tracker: focus::FocusTracker,
    pub sleep_inhibitor: sleep::SleepInhibitor,
    title_manager: title::TitleManager,
    program_status: program_status::ProgramStatusReporter,
    protocol: protocol::NotificationProtocol,
    terminal_ctx: &'static crate::terminal::TerminalContext,
    /// Whether the OSC 9;4 progress indicator is currently active.
    progress_active: bool,
    /// Last time the progress bar escape was emitted (keep-alive clock).
    progress_last_sent: Option<Instant>,
    /// Whether we have already fired an `ApprovalRequired` terminal notification for the current batch of queued permissions.
    /// Set to `true` after the first notification; cleared via [`clear_permission_notification`] when the queue drains to empty.
    permission_notified: bool,
    /// Out-of-band escape queue for notification/shutdown escapes; see [`EscapeWriter`](crate::render::draw::EscapeWriter).
    escape_writer: EscapeWriter,
    /// Reports how to resume this session to terminals that support OSC 7577. `None` without a token.
    program_resume: Option<ProgramResumeReporter>,
}

impl NotificationService {
    pub fn new(config: NotificationConfig, escape_writer: EscapeWriter) -> Self {
        let terminal_ctx = crate::terminal::terminal_context();
        let protocol = resolve_protocol(config.method, terminal_ctx);
        let focus_tracker = focus::FocusTracker::new(
            config.idle_threshold_secs,
            config.session_recap_threshold_secs,
        );
        let sleep_inhibitor = sleep::SleepInhibitor::new(config.sleep_prevention);
        let title_manager = title::TitleManager::new(&config.title);
        Self {
            config,
            focus_tracker,
            sleep_inhibitor,
            title_manager,
            program_status: program_status::ProgramStatusReporter::new(),
            protocol,
            terminal_ctx,
            progress_active: false,
            progress_last_sent: None,
            permission_notified: false,
            escape_writer,
            program_resume: program_resume::take_token_once().map(ProgramResumeReporter::new),
        }
    }

    pub fn config(&self) -> &NotificationConfig {
        &self.config
    }

    /// Live-update the auto session-recap toggle (F2 settings).
    pub fn set_session_recap(&mut self, enabled: bool) {
        self.config.session_recap = enabled;
    }

    /// Live-update OSC 9;4 progress indicators (F2 settings).
    pub fn set_progress_bar(&mut self, enabled: bool) -> Option<String> {
        self.config.progress_bar = enabled;
        if enabled {
            None
        } else {
            let mut buf = String::new();
            self.clear_progress_into(&mut buf);
            (!buf.is_empty()).then_some(buf)
        }
    }

    pub fn protocol(&self) -> protocol::NotificationProtocol {
        self.protocol
    }

    /// Record a failed turn so the settled program status reports `error` instead of `done`.
    pub fn record_agent_error(&mut self, message: &str) {
        self.program_status.record_error(message);
    }

    fn is_event_enabled(&self, kind: &NotificationEventKind) -> bool {
        self.config.events.contains(kind)
    }

    fn should_emit_terminal(&self) -> bool {
        match self.config.condition {
            NotificationCondition::Always => true,
            NotificationCondition::Unfocused => self.focus_tracker.should_notify(),
            NotificationCondition::Never => false,
        }
    }

    /// Notifications bypass the frame pipeline: rare one-shot events that must not wait for the next draw (16ms away,
    /// or indefinitely while a frame ack is outstanding). For `ApprovalRequired` events, the caller must check
    /// [`should_suppress_permission_notification`] first.
    pub fn notify(&self, event: NotificationEvent) {
        if !self.is_event_enabled(&event.kind) {
            return;
        }
        if self.should_emit_terminal() {
            protocol::emit_notification(
                self.protocol,
                &event.title,
                &event.body,
                self.terminal_ctx,
                &self.escape_writer,
            );
            xai_grok_telemetry::session_ctx::log_event(
                xai_grok_telemetry::events::NotificationEmitted {
                    protocol: self.protocol.into(),
                    event_kind: event.kind.into(),
                    was_focused: self.focus_tracker.is_focused(),
                },
            );
        }
    }

    /// Build escape sequences to set the title, program status, and progress bar to idle without writing to stderr.
    /// The caller can route these through the frame pipeline (`pending_notification_escapes`) so they go through the writer thread.
    /// They are then ordered correctly relative to previous frames that may still carry the busy title.
    pub fn build_idle_escapes(&mut self, state: &title::TitleState<'_>) -> Option<String> {
        let mut buf = String::new();

        if self.config.title.enabled
            && let Some(esc) = self.title_manager.update(state)
        {
            buf.push_str(&esc);
        }

        if self.config.program_status
            && let Some(status_esc) = self.program_status.update(state)
        {
            buf.push_str(&status_esc);
        }

        if !state.is_busy {
            self.clear_progress_into(&mut buf);
        }

        if buf.is_empty() { None } else { Some(buf) }
    }

    /// Advance the tab title, program status, and progress bar state.
    /// Returns escape sequences to emit (title and progress) as a single `String`, or `None` if nothing changed.
    /// The caller should route these bytes through the frame pipeline's `post_flush_escapes`.
    pub fn on_tick(&mut self, state: &title::TitleState<'_>) -> Option<String> {
        let mut buf = String::new();

        if self.config.title.enabled
            && let Some(title_esc) = self.title_manager.update(state)
        {
            buf.push_str(&title_esc);
        }

        // Drive OSC 9;4 tab progress bar
        // Ghostty resets the indicator after ~15 s of silence, so we re-send it as a keep-alive
        if self.config.progress_bar {
            let should_be_active = state.is_busy;
            if should_be_active {
                let needs_emit = !self.progress_active
                    || self
                        .progress_last_sent
                        .is_none_or(|t| t.elapsed() >= PROGRESS_KEEPALIVE);
                if needs_emit {
                    if let Some(esc) = progress::build_progress_escape(
                        progress::ProgressState::Indeterminate,
                        self.terminal_ctx,
                    ) {
                        buf.push_str(&esc);
                    }
                    self.progress_active = true;
                    self.progress_last_sent = Some(Instant::now());
                }
            } else {
                self.clear_progress_into(&mut buf);
            }
        }

        if self.config.program_status
            && let Some(status_esc) = self.program_status.update(state)
        {
            buf.push_str(&status_esc);
        }

        if buf.is_empty() { None } else { Some(buf) }
    }

    /// Reset the tab title back to "grok" and clear the progress bar so neither lingers after exit. Enqueued, never
    /// inline: `/quit` can land while the writer is parked holding the stderr lock, and the queue orders the reset
    /// after any still-queued busy-title escape.
    pub fn shutdown(&mut self) {
        let mut buf = self.title_manager.reset();
        if let Some(clear) = self.program_status.clear() {
            buf.push_str(clear);
        }
        self.clear_progress_into(&mut buf);
        self.escape_writer.emit(buf);
        // A deliberate quit removes the command. A process ended by the terminal (SIGHUP, SIGTERM) never
        // reaches this, which is exactly when the terminal needs the command to resume the session.
        if let Some(reporter) = self.program_resume.as_mut() {
            reporter.clear(&self.escape_writer);
        }
    }

    /// Tell the terminal which command brings the current session back after a restart (OSC 7577).
    ///
    /// A no-op when the terminal did not hand over a token. Call it whenever the active session changes.
    pub fn report_program_resume(&mut self, command: Option<&ProgramResumeCommand>) {
        if let Some(reporter) = self.program_resume.as_mut() {
            reporter.report(command, &self.escape_writer);
        }
    }

    /// Whether the terminal asked for progress/resume reports at all.
    ///
    /// Callers that would have to build a report payload check this first, so a terminal without the token
    /// costs no per-frame work.
    pub fn wants_program_resume(&self) -> bool {
        self.program_resume.is_some()
    }

    /// Returns `true` if a terminal notification for `ApprovalRequired` has already been emitted and should not be repeated.
    pub fn should_suppress_permission_notification(&self) -> bool {
        self.permission_notified
    }

    /// Record that an `ApprovalRequired` notification has been emitted.
    pub fn mark_permission_notified(&mut self) {
        self.permission_notified = true;
    }

    /// Reset the permission notification flag.
    /// Call this when the permission queue drains to empty.
    pub fn clear_permission_notification(&mut self) {
        self.permission_notified = false;
    }

    fn clear_progress_into(&mut self, buf: &mut String) {
        if !self.progress_active {
            return;
        }
        if let Some(esc) =
            progress::build_progress_escape(progress::ProgressState::Clear, self.terminal_ctx)
        {
            buf.push_str(&esc);
        }
        self.progress_active = false;
        self.progress_last_sent = None;
    }

    /// Whether the OSC 9;4 progress indicator is currently considered active.
    /// Test-only: production callers drive progress exclusively via [`Self::on_tick`] / [`Self::build_idle_escapes`].
    #[cfg(test)]
    pub(crate) fn is_progress_active(&self) -> bool {
        self.progress_active
    }

    #[cfg(test)]
    fn new_for_test(config: NotificationConfig) -> Self {
        let terminal_ctx = crate::terminal::terminal_context();
        let focus_tracker = focus::FocusTracker::new(
            config.idle_threshold_secs,
            config.session_recap_threshold_secs,
        );
        let sleep_inhibitor = sleep::SleepInhibitor::new(config.sleep_prevention);
        let title_manager = title::TitleManager::new(&config.title);
        Self {
            config,
            focus_tracker,
            sleep_inhibitor,
            title_manager,
            program_status: program_status::ProgramStatusReporter::new(),
            protocol: protocol::NotificationProtocol::None,
            terminal_ctx,
            progress_active: false,
            progress_last_sent: None,
            permission_notified: false,
            escape_writer: EscapeWriter::disconnected(),
            program_resume: None,
        }
    }
}

fn resolve_protocol(
    method: NotificationMethod,
    ctx: &crate::terminal::TerminalContext,
) -> protocol::NotificationProtocol {
    match method {
        NotificationMethod::Auto => protocol::select_protocol(ctx),
        NotificationMethod::Osc9 => protocol::NotificationProtocol::Osc9,
        NotificationMethod::Osc99 => protocol::NotificationProtocol::Osc99,
        NotificationMethod::Osc777 => protocol::NotificationProtocol::Osc777,
        NotificationMethod::Bel => protocol::NotificationProtocol::Bel,
        NotificationMethod::None => protocol::NotificationProtocol::None,
    }
}

/// Load `NotificationConfig` from a raw TOML config value.
///
/// Looks for `[ui.notifications]`; falls back to defaults if absent or malformed.
pub fn load_notification_config(raw_config: &toml::Value) -> NotificationConfig {
    raw_config
        .get("ui")
        .and_then(|ui| ui.get("notifications"))
        .and_then(|n| toml::to_string(n).ok())
        .and_then(|s| toml::from_str(&s).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::draw::WriterSync;
    use crate::terminal::{TerminalContext, TerminalName};

    #[test]
    fn resolve_protocol_auto_delegates_to_select() {
        let ctx = TerminalContext {
            brand: TerminalName::Kitty,
            ..Default::default()
        };
        assert_eq!(
            resolve_protocol(NotificationMethod::Auto, &ctx),
            protocol::NotificationProtocol::Osc99,
        );
    }

    #[test]
    fn resolve_protocol_explicit_overrides_auto_detection() {
        let ctx = TerminalContext {
            brand: TerminalName::Kitty,
            ..Default::default()
        };
        assert_eq!(
            resolve_protocol(NotificationMethod::Bel, &ctx),
            protocol::NotificationProtocol::Bel,
        );
    }

    #[test]
    fn resolve_protocol_all_explicit_methods() {
        let ctx = TerminalContext::default();
        let cases = [
            (
                NotificationMethod::Osc9,
                protocol::NotificationProtocol::Osc9,
            ),
            (
                NotificationMethod::Osc99,
                protocol::NotificationProtocol::Osc99,
            ),
            (
                NotificationMethod::Osc777,
                protocol::NotificationProtocol::Osc777,
            ),
            (NotificationMethod::Bel, protocol::NotificationProtocol::Bel),
            (
                NotificationMethod::None,
                protocol::NotificationProtocol::None,
            ),
        ];
        for (method, expected) in cases {
            assert_eq!(
                resolve_protocol(method, &ctx),
                expected,
                "mismatch for {method:?}"
            );
        }
    }

    #[test]
    fn is_event_enabled_filters_absent_kinds() {
        let svc = NotificationService::new_for_test(NotificationConfig {
            events: vec![NotificationEventKind::TurnComplete],
            condition: NotificationCondition::Always,
            ..Default::default()
        });
        assert!(!svc.is_event_enabled(&NotificationEventKind::SessionReady));
        assert!(!svc.is_event_enabled(&NotificationEventKind::AgentError));
    }

    #[test]
    fn is_event_enabled_allows_present_kinds() {
        let svc = NotificationService::new_for_test(NotificationConfig {
            events: vec![
                NotificationEventKind::TurnComplete,
                NotificationEventKind::AgentError,
            ],
            condition: NotificationCondition::Always,
            ..Default::default()
        });
        assert!(svc.is_event_enabled(&NotificationEventKind::TurnComplete));
        assert!(svc.is_event_enabled(&NotificationEventKind::AgentError));
    }

    #[test]
    fn should_emit_terminal_never_blocks() {
        let svc = NotificationService::new_for_test(NotificationConfig {
            condition: NotificationCondition::Never,
            ..Default::default()
        });
        assert!(!svc.should_emit_terminal());
    }

    #[test]
    fn should_emit_terminal_always_fires_when_focused() {
        let svc = NotificationService::new_for_test(NotificationConfig {
            condition: NotificationCondition::Always,
            ..Default::default()
        });
        assert!(svc.focus_tracker.is_focused());
        assert!(svc.should_emit_terminal());
    }

    #[test]
    fn should_emit_terminal_unfocused_blocks_when_focused() {
        let svc = NotificationService::new_for_test(NotificationConfig {
            condition: NotificationCondition::Unfocused,
            idle_threshold_secs: 0,
            ..Default::default()
        });
        assert!(svc.focus_tracker.is_focused());
        assert!(!svc.should_emit_terminal());
    }

    #[test]
    fn should_emit_terminal_unfocused_fires_when_idle() {
        let svc = NotificationService::new_for_test(NotificationConfig {
            condition: NotificationCondition::Unfocused,
            idle_threshold_secs: 0,
            ..Default::default()
        });
        svc.focus_tracker.on_focus_lost();
        assert!(svc.should_emit_terminal());
    }

    #[test]
    fn should_emit_terminal_unfocused_respects_idle_threshold() {
        let svc = NotificationService::new_for_test(NotificationConfig {
            condition: NotificationCondition::Unfocused,
            idle_threshold_secs: 60,
            ..Default::default()
        });
        svc.focus_tracker.on_focus_lost();
        assert!(!svc.should_emit_terminal());
    }

    #[test]
    fn should_emit_terminal_refocus_stops_notifications() {
        let svc = NotificationService::new_for_test(NotificationConfig {
            condition: NotificationCondition::Unfocused,
            idle_threshold_secs: 0,
            ..Default::default()
        });
        svc.focus_tracker.on_focus_lost();
        assert!(svc.should_emit_terminal());
        svc.focus_tracker.on_focus_gained();
        assert!(!svc.should_emit_terminal());
    }

    #[test]
    fn notify_enqueues_nothing_with_none_protocol() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut svc = NotificationService::new_for_test(NotificationConfig {
            events: vec![NotificationEventKind::TurnComplete],
            condition: NotificationCondition::Always,
            ..Default::default()
        });
        svc.escape_writer = EscapeWriter::new(tx, WriterSync::new());
        svc.notify(NotificationEvent {
            kind: NotificationEventKind::TurnComplete,
            title: "Grok".into(),
            body: "Turn complete".into(),
            session_id: Some("test-session".into()),
        });
        assert!(
            rx.try_recv().is_err(),
            "protocol None must enqueue no payload"
        );
    }

    #[test]
    fn notify_skips_filtered_event() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut svc = NotificationService::new_for_test(NotificationConfig {
            events: vec![NotificationEventKind::TurnComplete],
            condition: NotificationCondition::Always,
            ..Default::default()
        });
        svc.escape_writer = EscapeWriter::new(tx, WriterSync::new());
        svc.notify(NotificationEvent {
            kind: NotificationEventKind::SessionReady,
            title: "Grok".into(),
            body: "Session ready".into(),
            session_id: None,
        });
        assert!(
            rx.try_recv().is_err(),
            "a filtered event kind must enqueue no payload"
        );
    }

    #[test]
    fn load_parses_valid_ui_notifications() {
        let raw: toml::Value = toml::from_str(
            r#"
            [ui.notifications]
            method = "osc99"
            condition = "always"
            idle_threshold_secs = 15
            "#,
        )
        .unwrap();

        let config = load_notification_config(&raw);
        assert_eq!(config.method, NotificationMethod::Osc99);
        assert_eq!(config.condition, NotificationCondition::Always);
        assert_eq!(config.idle_threshold_secs, 15);
    }

    #[test]
    fn load_returns_defaults_when_ui_key_missing() {
        let raw: toml::Value = toml::from_str("[other]\nkey = 1\n").unwrap();
        assert_eq!(
            load_notification_config(&raw),
            NotificationConfig::default()
        );
    }

    #[test]
    fn load_returns_defaults_when_notifications_key_missing() {
        let raw: toml::Value = toml::from_str("[ui]\ntheme = \"dark\"\n").unwrap();
        assert_eq!(
            load_notification_config(&raw),
            NotificationConfig::default()
        );
    }

    #[test]
    fn load_returns_defaults_for_malformed_notifications() {
        let raw: toml::Value = toml::from_str("[ui]\nnotifications = \"not-a-table\"\n").unwrap();
        assert_eq!(
            load_notification_config(&raw),
            NotificationConfig::default()
        );
    }

    #[test]
    fn load_returns_defaults_for_empty_config() {
        let raw: toml::Value = toml::from_str("").unwrap();
        assert_eq!(
            load_notification_config(&raw),
            NotificationConfig::default()
        );
    }

    // --- Progress bar (OSC 9;4) tests ---

    fn make_title_state(is_busy: bool) -> title::TitleState<'static> {
        title::TitleState {
            session_name: None,
            model: None,
            activity: None,
            blocked_kind: None,
            cwd: None,
            turn_elapsed: None,
            is_busy,
            focused: true,
        }
    }

    #[test]
    fn progress_activates_when_busy_without_activity() {
        let mut svc = NotificationService::new_for_test(NotificationConfig {
            progress_bar: true,
            ..Default::default()
        });
        assert!(!svc.is_progress_active());
        svc.on_tick(&make_title_state(true));
        assert!(svc.is_progress_active());
    }

    #[test]
    fn progress_clears_when_idle_after_busy() {
        let mut svc = NotificationService::new_for_test(NotificationConfig {
            progress_bar: true,
            ..Default::default()
        });
        svc.on_tick(&make_title_state(true));
        assert!(svc.is_progress_active());

        svc.on_tick(&make_title_state(false));
        assert!(!svc.is_progress_active());
    }

    #[test]
    fn progress_deduplicates_repeated_busy_ticks() {
        let mut svc = NotificationService::new_for_test(NotificationConfig {
            progress_bar: true,
            ..Default::default()
        });
        // Multiple busy ticks should not change the flag after the first.
        svc.on_tick(&make_title_state(true));
        assert!(svc.is_progress_active());
        svc.on_tick(&make_title_state(true));
        assert!(svc.is_progress_active());
    }

    #[test]
    fn progress_deduplicates_repeated_idle_ticks() {
        let mut svc = NotificationService::new_for_test(NotificationConfig {
            progress_bar: true,
            ..Default::default()
        });
        // Multiple idle ticks: progress_active stays false.
        svc.on_tick(&make_title_state(false));
        assert!(!svc.is_progress_active());
        svc.on_tick(&make_title_state(false));
        assert!(!svc.is_progress_active());
    }

    #[test]
    fn progress_keepalive_re_emits_after_interval() {
        let mut svc = NotificationService::new_for_test(NotificationConfig {
            progress_bar: true,
            ..Default::default()
        });

        // Activate the progress bar.
        let _result = svc.on_tick(&make_title_state(true));
        assert!(svc.is_progress_active());
        // First tick should produce output (the indeterminate sequence).
        // (build_progress_escape returns None for unsupported brands, but the flag still flips; the test verifies the timing logic.)
        let first_sent = svc.progress_last_sent;
        assert!(first_sent.is_some());

        // Immediately following ticks should NOT refresh (interval not elapsed).
        let _result = svc.on_tick(&make_title_state(true));
        assert_eq!(svc.progress_last_sent, first_sent);

        // Simulate the keep-alive interval elapsing.
        svc.progress_last_sent =
            Some(Instant::now() - PROGRESS_KEEPALIVE - std::time::Duration::from_millis(1));
        svc.on_tick(&make_title_state(true));
        assert!(svc.progress_last_sent.unwrap() > first_sent.unwrap());
    }

    #[test]
    fn progress_keepalive_clears_timestamp_on_idle() {
        let mut svc = NotificationService::new_for_test(NotificationConfig {
            progress_bar: true,
            ..Default::default()
        });
        svc.on_tick(&make_title_state(true));
        assert!(svc.progress_last_sent.is_some());

        svc.on_tick(&make_title_state(false));
        assert!(!svc.is_progress_active());
        assert!(svc.progress_last_sent.is_none());
    }

    #[test]
    fn progress_disabled_when_config_off() {
        let mut svc = NotificationService::new_for_test(NotificationConfig {
            progress_bar: false,
            ..Default::default()
        });
        svc.on_tick(&make_title_state(true));
        assert!(!svc.is_progress_active());
    }

    #[test]
    fn shutdown_clears_active_progress() {
        let mut svc = NotificationService::new_for_test(NotificationConfig {
            progress_bar: true,
            ..Default::default()
        });
        svc.on_tick(&make_title_state(true));
        assert!(svc.is_progress_active());

        svc.shutdown();
        assert!(!svc.is_progress_active());
    }

    /// Shutdown's title/progress resets must ride the writer queue, never an inline write.
    #[test]
    fn shutdown_enqueues_resets_on_the_writer_queue() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut svc = NotificationService::new_for_test(NotificationConfig {
            progress_bar: true,
            ..Default::default()
        });
        svc.escape_writer = EscapeWriter::new(tx, WriterSync::new());
        svc.on_tick(&make_title_state(true));

        svc.shutdown();

        assert!(!svc.is_progress_active());
        let payload = rx
            .try_recv()
            .expect("shutdown escapes must ride the writer queue");
        assert!(
            String::from_utf8_lossy(payload.data()).contains("grok"),
            "expected the title reset in the queued escape"
        );
        assert!(rx.try_recv().is_err(), "one combined payload expected");
    }

    #[test]
    fn build_idle_escapes_clears_progress_and_title() {
        let mut svc = NotificationService::new_for_test(NotificationConfig {
            progress_bar: true,
            ..Default::default()
        });

        // Activate progress bar.
        svc.on_tick(&make_title_state(true));
        assert!(svc.is_progress_active());
        assert!(svc.progress_last_sent.is_some());

        // Building idle escapes with is_busy=false should clear both.
        svc.build_idle_escapes(&make_title_state(false));
        assert!(!svc.is_progress_active());
        assert!(svc.progress_last_sent.is_none());
    }

    #[test]
    fn build_idle_escapes_noop_when_already_idle() {
        let mut svc = NotificationService::new_for_test(NotificationConfig {
            progress_bar: true,
            ..Default::default()
        });
        // Never activated: building idle escapes should not panic or change state
        svc.build_idle_escapes(&make_title_state(false));
        assert!(!svc.is_progress_active());
    }

    // --- Permission notification rate-limiting tests ---

    #[test]
    fn permission_suppression_lifecycle() {
        let mut svc = NotificationService::new_for_test(NotificationConfig::default());

        // Initially not suppressed: first permission should fire
        assert!(!svc.should_suppress_permission_notification());

        // After marking, subsequent notifications are suppressed.
        svc.mark_permission_notified();
        assert!(svc.should_suppress_permission_notification());

        // Clearing (queue drained) allows the next batch to fire.
        svc.clear_permission_notification();
        assert!(!svc.should_suppress_permission_notification());
    }

    #[test]
    fn notify_with_suppression_still_allows_non_permission_events() {
        // Even when permission notifications are suppressed, other event kinds (e.g. TurnComplete) must still fire through notify().
        let mut svc = NotificationService::new_for_test(NotificationConfig {
            events: vec![
                NotificationEventKind::TurnComplete,
                NotificationEventKind::ApprovalRequired,
            ],
            condition: NotificationCondition::Always,
            ..Default::default()
        });
        svc.mark_permission_notified();

        // TurnComplete should not panic: suppression is only a flag the *caller* checks before calling notify(), not enforced inside notify() itself
        // This verifies the protocol=None path doesn't crash regardless of suppression state
        svc.notify(NotificationEvent {
            kind: NotificationEventKind::TurnComplete,
            title: "Grok".into(),
            body: "Done".into(),
            session_id: None,
        });
    }

    /// A reporter with a fixed token, so these tests do not touch the process environment.
    fn reporter_svc() -> (NotificationService, std::sync::mpsc::Receiver<Vec<u8>>) {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut svc = NotificationService::new_for_test(NotificationConfig::default());
        svc.escape_writer = EscapeWriter::new(tx, WriterSync::new());
        svc.program_resume = Some(ProgramResumeReporter {
            sender: ProgramResumeSender {
                token: "tok".to_owned(),
                pid: 7,
                time: 1_700_000_000,
            },
            reported: None,
        });
        (svc, rx)
    }

    fn resume_cmd(session: &str) -> ProgramResumeCommand {
        ProgramResumeCommand {
            argv: vec![
                "grok-pi".to_owned(),
                "--session".to_owned(),
                session.to_owned(),
            ],
            cwd: Some("/repo".to_owned()),
        }
    }

    #[test]
    fn resume_reports_once_and_not_again_for_the_same_command() {
        let (mut svc, rx) = reporter_svc();
        let cmd = resume_cmd("abc");
        svc.report_program_resume(Some(&cmd));
        let first = rx.try_recv().expect("one report");
        assert!(
            String::from_utf8_lossy(&first).starts_with("\x1b]7577;"),
            "starts like OSC 7577"
        );

        // The tick calls this every frame; an unchanged command must not re-send.
        svc.report_program_resume(Some(&cmd));
        assert!(
            rx.try_recv().is_err(),
            "an unchanged command is not re-sent"
        );
    }

    #[test]
    fn resume_replaces_the_command_when_the_session_changes() {
        let (mut svc, rx) = reporter_svc();
        svc.report_program_resume(Some(&resume_cmd("one")));
        let first = rx.try_recv().expect("first report");
        svc.report_program_resume(Some(&resume_cmd("two")));
        let second = rx.try_recv().expect("second report");
        assert_ne!(first, second, "a new session must replace the command");
    }

    #[test]
    fn resume_without_a_command_clears() {
        let (mut svc, rx) = reporter_svc();
        svc.report_program_resume(Some(&resume_cmd("abc")));
        rx.try_recv().expect("first report");
        svc.report_program_resume(None);
        let cleared = rx.try_recv().expect("clear report");
        assert!(
            String::from_utf8_lossy(&cleared).contains(":clear=1:"),
            "no session means the terminal holds no command"
        );
    }

    #[test]
    fn shutdown_clears_the_command() {
        let (mut svc, rx) = reporter_svc();
        svc.report_program_resume(Some(&resume_cmd("abc")));
        rx.try_recv().expect("first report");
        svc.shutdown();
        let mut saw_clear = false;
        while let Ok(bytes) = rx.try_recv() {
            if String::from_utf8_lossy(&bytes).contains(":clear=1:") {
                saw_clear = true;
            }
        }
        assert!(
            saw_clear,
            "a deliberate quit must remove the resume command"
        );
    }

    #[test]
    fn report_is_a_no_op_without_a_token() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut svc = NotificationService::new_for_test(NotificationConfig::default());
        svc.escape_writer = EscapeWriter::new(tx, WriterSync::new());
        assert!(!svc.wants_program_resume());
        svc.report_program_resume(Some(&resume_cmd("abc")));
        assert!(rx.try_recv().is_err(), "no token, nothing to report to");
    }
}
