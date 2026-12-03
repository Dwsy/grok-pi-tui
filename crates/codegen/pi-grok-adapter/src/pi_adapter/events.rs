use super::tools::eval_top_level_hidden;
use super::*;

const CANCEL_IDLE_CONFIRMATIONS: u8 = 3;

fn cancellation_idle_confirmed(idle_polls: &mut u8, is_streaming: bool) -> bool {
    if is_streaming {
        *idle_polls = 0;
        return false;
    }
    *idle_polls = (*idle_polls).saturating_add(1);
    *idle_polls >= CANCEL_IDLE_CONFIRMATIONS
}

fn cancellation_probe_still_current(cancelling: bool, has_running_prompt: bool) -> bool {
    cancelling && !has_running_prompt
}

fn streamed_tool_call_input_update(
    id: &str,
    args: Value,
    content: Option<Vec<acp::ToolCallContent>>,
) -> acp::SessionUpdate {
    let fields = acp::ToolCallUpdateFields::new()
        .status(Some(acp::ToolCallStatus::InProgress))
        .raw_input(Some(args));
    let fields = match content {
        Some(content) => fields.content(Some(content)),
        None => fields,
    };
    acp::SessionUpdate::ToolCallUpdate(acp::ToolCallUpdate::new(
        acp::ToolCallId::new(id.to_string()),
        fields,
    ))
}

/// Reconstruct the presentation stream independently of Pi execution. The
/// canonical execution lifecycle still owns the tool's final input and status.
fn project_tool_call_stream(
    streams: &mut HashMap<usize, PiToolCallStream>,
    event: &Value,
    eval_v2_only: bool,
) -> Option<acp::SessionUpdate> {
    let streamed = event
        .get("assistantMessageEvent")
        .or_else(|| event.get("messageEvent"))
        .unwrap_or(event);
    let kind = string(streamed, &["type", "kind"])
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(
        kind.as_str(),
        "toolcall_start" | "toolcall_delta" | "toolcall_end"
    ) {
        return None;
    }
    let Some(content_index) =
        number(streamed, &["contentIndex"]).and_then(|index| usize::try_from(index).ok())
    else {
        return None;
    };

    match kind.as_str() {
        "toolcall_start" => {
            let Some(id) = string(streamed, &["id"]).filter(|id| !id.is_empty()) else {
                return None;
            };
            let Some(name) = string(streamed, &["toolName"]).filter(|name| !name.is_empty()) else {
                return None;
            };
            // Shell commands remain invisible until execution starts. In particular,
            // large heredoc arguments must not repeatedly reflow Execute cards.
            if tool_kind(name) == acp::ToolKind::Execute
                || eval_top_level_hidden(eval_v2_only, name)
            {
                return None;
            }

            let args = normalize_tool_raw_input(name, Some(json!({})));
            let content = edit_diff_content(name, args.as_ref(), None).unwrap_or_default();
            let tool_call =
                acp::ToolCall::new(acp::ToolCallId::new(id.to_string()), name.to_string())
                    .kind(tool_kind(name))
                    .status(acp::ToolCallStatus::InProgress)
                    .content(content)
                    .locations(Vec::new())
                    .raw_input(args)
                    .meta(pi_tool_metadata(name, None));
            streams.insert(
                content_index,
                PiToolCallStream::new(id.to_string(), name.to_string()),
            );
            Some(acp::SessionUpdate::ToolCall(tool_call))
        }
        "toolcall_delta" => {
            let Some(delta) = string(streamed, &["delta"]) else {
                return None;
            };
            let update = {
                let Some(stream) = streams.get_mut(&content_index) else {
                    return None;
                };
                let Some(partial_args) = stream.push_delta(delta) else {
                    return None;
                };
                let Some(args) = normalize_tool_raw_input(&stream.name, Some(partial_args)) else {
                    return None;
                };
                let content =
                    crate::tool_projection::streamed_edit_diff_content(&stream.name, &args);
                // Path-only updates expose a partly generated filename and
                // rebuild the card without adding anything the user can view.
                if tool_kind(&stream.name) == acp::ToolKind::Edit && content.is_none() {
                    return None;
                }
                (stream.id.clone(), args, content)
            };
            Some(streamed_tool_call_input_update(
                &update.0, update.1, update.2,
            ))
        }
        "toolcall_end" => {
            let Some(tool_call) = streamed.get("toolCall") else {
                return None;
            };
            let stream = streams.remove(&content_index);
            let Some(mut stream) = stream else {
                return None;
            };
            if let Some(final_id) = string(tool_call, &["id"])
                && final_id != stream.id
            {
                tracing::warn!(
                    streamed_id = %stream.id,
                    final_id,
                    "Pi tool-call id changed during argument streaming"
                );
                return None;
            }
            let Some(final_args) = tool_call.get("arguments").cloned() else {
                return None;
            };
            let Some(final_args) = stream.finish(final_args) else {
                return None;
            };
            let name = string(tool_call, &["name"]).unwrap_or(&stream.name);
            let Some(args) = normalize_tool_raw_input(name, Some(final_args)) else {
                return None;
            };
            let content = edit_diff_content(name, Some(&args), None);
            Some(streamed_tool_call_input_update(&stream.id, args, content))
        }
        _ => None,
    }
}

impl PiAgent {
    pub(super) async fn handle_event(&self, event: Value) -> Result<()> {
        let event_type = event
            .get("type")
            .or_else(|| event.get("event"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let cancelling = self.state.borrow().cancelling;
        if cancelling && matches!(event_type, "agent_start" | "turn_start") {
            // Pi RPC exposes abort but not clearQueue(). A residual steering
            // message can therefore open another turn after the first abort;
            // keep cancelling each continuation until Pi emits agent_settled.
            if let Err(error) = self.rpc.notify(json!({ "type": "abort" })) {
                tracing::warn!(%error, "failed to re-abort Pi continuation during cancellation");
            }
            return Ok(());
        }
        let suppress_cancelled_stream = cancelling
            && matches!(
                event_type,
                "turn_end"
                    | "message_start"
                    | "message_update"
                    | "message_end"
                    | "tool_execution_start"
                    | "tool_execution_update"
                    | "tool_execution_end"
                    | "agent_end"
                    | "queue_update"
            );
        if suppress_cancelled_stream {
            return Ok(());
        }
        match event_type {
            "agent_start" => {
                let now = utc_now_ms();
                let claimed_parked = {
                    let mut state = self.state.borrow_mut();
                    state.agent_running = true;
                    for active in &mut state.active_prompts {
                        active.agent_started = true;
                    }
                    if !state.cancelling {
                        state.turn_start_ms = Some(now);
                        state.stream_start_ms = Some(now);
                        if state.live_prompt_id.is_none() {
                            state.live_prompt_id = state
                                .active_prompts
                                .iter()
                                .rev()
                                .find_map(|p| p.client_prompt_id.clone())
                                .or_else(|| {
                                    state.queue_mirror.running().map(|entry| entry.id.clone())
                                });
                        }
                    }
                    // Server-chained turn (e.g. a Pi-queued goal reminder that
                    // starts right after the `/goal` command turn): claim the
                    // free running slot so the turn is broadcast to the pager
                    // and receives its paired prompt_complete at settle.
                    if !state.cancelling
                        && state.active_prompts.is_empty()
                        && state.queue_mirror.running().is_none()
                    {
                        state.queue_mirror.promote_parked_running()
                    } else {
                        false
                    }
                };
                if claimed_parked {
                    self.publish_queue_snapshot().await;
                }
            }
            "agent_settled" => {
                let aborted = event
                    .get("aborted")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let stop_reason = if aborted {
                    acp::StopReason::Cancelled
                } else {
                    acp::StopReason::EndTurn
                };
                self.refresh_context_usage().await;
                let (mode_update, persist_plan, running) = {
                    let mut state = self.state.borrow_mut();
                    state.agent_running = false;
                    state.cancelling = false;
                    state.turn_start_ms = None;
                    state.stream_start_ms = None;
                    state.live_prompt_id = None;
                    state.primary_user_echo_pending = false;
                    state.bash_stream_output.clear();
                    state.streaming_tool_calls.clear();
                    let running = state.queue_mirror.clear_running();
                    let mut persist_plan = false;
                    let mode_update = if matches!(
                        state.plan_mode.state(),
                        crate::plan_mode::PiPlanState::ExitPending
                    ) {
                        state.plan_mode.complete_deferred_exit();
                        state.active_plan_approval_id = None;
                        persist_plan = true;
                        Some(acp::SessionModeId::new("default"))
                    } else if state.plan_mode.is_awaiting_plan_approval() {
                        state.plan_mode.set_awaiting_plan_approval(false);
                        state.active_plan_approval_id = None;
                        persist_plan = true;
                        None
                    } else {
                        None
                    };
                    (mode_update, persist_plan, running)
                };
                if persist_plan {
                    self.persist_plan_mode_state()?;
                }
                if let Some(mode_id) = mode_update {
                    self.sync_plan_mode_control()?;
                    self.send_update(acp::SessionUpdate::CurrentModeUpdate(
                        acp::CurrentModeUpdate::new(mode_id),
                    ))
                    .await;
                }
                self.rebroadcast_queue_mirror().await;
                self.finish_prompts(stop_reason.clone());
                if let Some(entry) = running
                    && entry.origin != QueueOrigin::Client
                {
                    self.send_server_prompt_complete(&entry, stop_reason)
                        .await;
                }
                let dispatched = self.dispatch_next_queued().await;
                if !dispatched && !aborted {
                    self.maybe_continue_goal().await;
                }
            }
            // `agent_end` is not the Pi idle barrier. Retry, compaction and
            // extension handlers can continue after it; `agent_settled` owns
            // ACP prompt completion.
            "agent_end" => {}
            "turn_start" => {
                // Multi-turn agent loops: each turn is a new stream segment.
                let now = utc_now_ms();
                let mut state = self.state.borrow_mut();
                if state.turn_start_ms.is_none() {
                    state.turn_start_ms = Some(now);
                }
                state.stream_start_ms = Some(now);
            }
            "turn_end" => self.refresh_context_usage().await,
            "message_start" => self.handle_message_start(&event).await,
            "message_update" => self.handle_message_update(&event).await,
            "message_end" => {
                if self.handle_btw_bridge_message(&event).await
                    || self.handle_recap_bridge_message(&event).await?
                    || self.handle_background_bash_bridge_message(&event).await?
                    || self.handle_workflow_bridge_message(&event).await?
                    || self.handle_goal_bridge_message(&event).await?
                    || self.handle_loop_bridge_message(&event).await?
                {
                    // Bridge custom messages are display/control traffic.
                } else if !self.handle_subagent_bridge_message(&event).await? {
                    self.handle_message_end(&event).await;
                }
            }
            // Live subagent bridge traffic is persisted with appendEntry so it
            // cannot enter Pi's steering/follow-up queues while the parent is
            // streaming. RPC exposes that append as entry_appended.
            "entry_appended" => {
                if self.handle_eval_tool_bridge_entry(&event).await {
                    // Eval-v2-only nested tools are display-only native ACP rows.
                } else if self.handle_btw_bridge_message(&event).await {
                    // /btw deltas and answers are appended custom entries.
                } else if self.handle_recap_bridge_message(&event).await? {
                    // Recap summaries are appended custom entries.
                } else if !self.handle_workflow_bridge_message(&event).await?
                    && !self.handle_goal_bridge_message(&event).await?
                    && !self.handle_loop_bridge_message(&event).await?
                {
                    self.handle_subagent_bridge_message(&event).await?;
                }
            }
            "tool_execution_start" => self.handle_tool_start(&event).await,
            "tool_execution_update" => self.handle_tool_update(&event).await,
            "tool_execution_end" => self.handle_tool_end(&event).await,
            "bash_execution_update" => self.handle_bash_execution_update(&event).await,
            "extension_ui_request" => self.handle_extension_ui(event).await?,
            "extension_error" => {
                let raw_error = event
                    .get("error")
                    .map(json_text)
                    .filter(|text| !text.is_empty())
                    .or_else(|| string(&event, &["message"]).map(ToOwned::to_owned))
                    .unwrap_or_else(|| "Pi extension error".to_string());
                let ext_label = string(&event, &["extensionPath"]).and_then(|p| {
                    let trimmed = p.trim();
                    if trimmed.is_empty() {
                        return None;
                    }
                    if trimmed.starts_with("command:") {
                        return Some(trimmed.to_string());
                    }
                    let path = std::path::Path::new(trimmed);
                    let file = path.file_name().and_then(|s| s.to_str());
                    let parent = path
                        .parent()
                        .and_then(|p| p.file_name())
                        .and_then(|s| s.to_str());
                    match (parent, file) {
                        (Some(dir), Some("index.ts" | "index.js" | "index.mjs")) => {
                            Some(dir.to_string())
                        }
                        (_, Some(name)) => Some(name.to_string()),
                        _ => Some(trimmed.to_string()),
                    }
                });
                let ev_name = string(&event, &["event"]).filter(|s| !s.trim().is_empty());
                let message = match (ext_label, ev_name) {
                    (Some(ext), Some(ev)) => format!("[{ext} ({ev})] {raw_error}"),
                    (Some(ext), None) => format!("[{ext}] {raw_error}"),
                    _ => raw_error,
                };
                self.send_ui_notification(&message, Some("error")).await;
            }
            "compaction_start" | "auto_compaction_start" => {
                self.handle_compaction_start(&event).await;
            }
            "compaction_end" | "auto_compaction_end" => {
                self.handle_compaction_end(&event).await;
            }
            "auto_retry_start" => {
                let attempt = event.get("attempt").and_then(Value::as_u64).unwrap_or(0);
                let maximum = event
                    .get("maxAttempts")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let delay_ms = event.get("delayMs").and_then(Value::as_u64).unwrap_or(0);
                let error =
                    string(&event, &["errorMessage", "message", "reason"]).unwrap_or_default();
                let mut text = if maximum > 0 {
                    format!("Retrying {attempt}/{maximum}")
                } else {
                    "Retrying".to_string()
                };
                if delay_ms > 0 {
                    text.push_str(&format!(" in {:.1}s", delay_ms as f64 / 1000.0));
                }
                if !error.is_empty() {
                    text.push_str(": ");
                    text.push_str(error);
                }
                self.send_status("retry", Some(&text)).await;
            }
            "auto_retry_end" => {
                self.send_status("retry", None).await;
                if event.get("success").and_then(Value::as_bool) == Some(false)
                    && let Some(error) = string(&event, &["finalError", "errorMessage"])
                {
                    self.send_ui_notification(error, Some("error")).await;
                }
            }
            "summarization_retry_scheduled" => {
                let source = match string(&event, &["source"]) {
                    Some("branchSummary") => "branch summary",
                    _ => "compaction",
                };
                let attempt = event.get("attempt").and_then(Value::as_u64).unwrap_or(0);
                let maximum = event.get("maxAttempts").and_then(Value::as_u64).unwrap_or(0);
                let delay_ms = event.get("delayMs").and_then(Value::as_u64).unwrap_or(0);
                let mut text = if maximum > 0 {
                    format!("Retrying {source} {attempt}/{maximum}")
                } else {
                    format!("Retrying {source}")
                };
                if delay_ms > 0 {
                    text.push_str(&format!(" in {:.1}s", delay_ms as f64 / 1000.0));
                }
                if let Some(error) = string(&event, &["errorMessage", "message"])
                    && !error.is_empty()
                {
                    text.push_str(": ");
                    text.push_str(error);
                }
                self.send_status("retry", Some(&text)).await;
            }
            "summarization_retry_attempt_start" => {
                let source = match string(&event, &["source"]) {
                    Some("branchSummary") => "branch summary",
                    _ => "compaction",
                };
                self.send_status("retry", Some(&format!("Retrying {source}…")))
                    .await;
            }
            "summarization_retry_finished" => {
                self.send_status("retry", None).await;
            }
            "queue_update" => {
                // Pi emits full text arrays; mirror them into the native queue
                // pane so optimistic server rows confirm and dequeue.
                self.apply_pi_queue_update(&event).await;
            }
            "thinking_level_changed" | "session_info_changed" => match self.refresh().await {
                Ok(bootstrap) => self.publish_bootstrap(&bootstrap).await,
                Err(error) => {
                    tracing::warn!(%error, "failed to refresh Pi state after state change");
                }
            },
            "adapter_diagnostic" => {
                if let Some(message) = string(&event, &["message"]) {
                    self.send_ui_notification(message, Some("warning")).await;
                }
            }
            "adapter_process_exit" => {
                let message = string(&event, &["message"]).unwrap_or("Pi RPC process exited");
                let intentional = event
                    .get("intentional")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let (queued, running) = {
                    let mut state = self.state.borrow_mut();
                    state.agent_running = false;
                    state.cancelling = false;
                    state.primary_user_echo_pending = false;
                    state.active_direct_bash = None;
                    // An interrupted session transition cannot complete against
                    // a dead child; clear it so post-recovery reattach can
                    // begin a fresh one.
                    state.subagent_bridge_sequences.clear();
                    state.subagent_session_to_id.clear();
                    state.pending_subagent_replays.clear();
                    let queued = state.queue_mirror.clear_local();
                    let running = state.queue_mirror.clear_running();
                    state.queue_mirror.clear();
                    (queued, running)
                };
                self.finish_queued_entries(queued, acp::StopReason::Cancelled);
                self.finish_prompts(acp::StopReason::Cancelled);
                if let Some(entry) = running
                    && entry.origin != QueueOrigin::Client
                {
                    self.send_server_prompt_complete(&entry, acp::StopReason::Cancelled)
                        .await;
                }
                self.publish_queue_snapshot().await;
                // Background shells are children of the Pi process, so they died
                // with it. This holds for a deliberate teardown too — only the
                // toast and recovery round below are crash-specific.
                self.settle_orphaned_background_bash().await;
                // Deliberate teardown (respawn, probes) is not a crash: no
                // toast, no recovery round.
                if !intentional {
                    self.send_ui_notification(message, Some("error")).await;
                    // Recovery waits for a request-scoped subagent socket
                    // marker. Running it inline would deadlock this sole event
                    // consumer, which must stay free to receive that marker.
                    let recovery = self.clone();
                    tokio::task::spawn_local(async move {
                        recovery.recover_rpc_connection().await;
                    });
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) async fn handle_message_start(&self, event: &Value) {
        if message_role(event) == Some("user") {
            let is_primary_echo = {
                let mut state = self.state.borrow_mut();
                if state.primary_user_echo_pending {
                    state.primary_user_echo_pending = false;
                    true
                } else {
                    false
                }
            };
            if is_primary_echo {
                return;
            }
            let Some(message) = event.get("message") else {
                return;
            };
            let raw_text = parse_messages(&json!({ "messages": [message] }))
                .into_iter()
                .filter_map(|entry| match entry.item {
                    PiHistoryItem::UserText(text) => Some(text),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("\n");
            if raw_text.trim().is_empty() {
                return;
            }
            let (session_id, interjection_id, display_text) = {
                let mut state = self.state.borrow_mut();
                let claimed = state.queue_mirror.claim_delivered_interjection(&raw_text);
                let (id, text) = match claimed {
                    Some((id, display)) => (Some(id), display),
                    None => (None, raw_text),
                };
                (state.acp_session_id.clone(), id, text)
            };
            let mut params = json!({
                "sessionId": session_id,
                "text": display_text,
            });
            if let Some(id) = interjection_id {
                params["interjectionId"] = Value::String(id);
            }
            self.send_ext_notification("x.ai/session/interjection", params)
                .await;
            return;
        }
        if message_role(event) == Some("assistant") {
            let now = utc_now_ms();
            let mut state = self.state.borrow_mut();
            state.live_assistant = Some(StreamSeen::default());
            state.streaming_tool_calls.clear();
            // New assistant message = new LLM stream segment (same semantics
            // as Grok shell StreamStarted → record_stream_start).
            if state.turn_start_ms.is_none() {
                state.turn_start_ms = Some(now);
            }
            state.stream_start_ms = Some(now);
        }
    }

    pub(super) async fn handle_message_update(&self, event: &Value) {
        self.handle_tool_call_stream_update(event).await;
        let (text, thought) = extract_delta(event);
        {
            let mut state = self.state.borrow_mut();
            let seen = state.live_assistant.get_or_insert_with(StreamSeen::default);
            seen.text |= !text.is_empty();
            seen.thought |= !thought.is_empty();
        }
        if !thought.is_empty() {
            self.send_update(acp::SessionUpdate::AgentThoughtChunk(text_chunk(thought)))
                .await;
        }
        if !text.is_empty() {
            self.send_update(acp::SessionUpdate::AgentMessageChunk(text_chunk(text)))
                .await;
        }
    }

    /// Feed argument-generation updates into the existing native ACP tool row.
    async fn handle_tool_call_stream_update(&self, event: &Value) {
        let update = project_tool_call_stream(
            &mut self.state.borrow_mut().streaming_tool_calls,
            event,
            self.eval_v2_only,
        );
        if let Some(update) = update {
            self.send_update(update).await;
        }
    }

    pub(super) async fn handle_message_end(&self, event: &Value) {
        if message_role(event) == Some("toolResult") {
            let msg = event.get("message").unwrap_or(event);
            let name = string(msg, &["toolName", "tool_name", "name"]).unwrap_or_default();
            let is_error = msg.get("isError").and_then(Value::as_bool) == Some(true);
            if let Some(plan) = plan_update_for_tool(name, msg, is_error) {
                self.send_update(acp::SessionUpdate::Plan(plan)).await;
            }
            return;
        }
        if message_role(event) != Some("assistant") {
            return;
        }
        self.state.borrow_mut().streaming_tool_calls.clear();
        let seen = self
            .state
            .borrow_mut()
            .live_assistant
            .take()
            .unwrap_or_default();
        let Some(message) = event.get("message") else {
            return;
        };
        // Prefer the assistant message's own usage for a low-latency bar update;
        // agent_settled still revalidates via get_session_stats.
        if let Some(tokens) = message.get("usage").and_then(context_tokens_from_usage) {
            self.note_context_tokens(tokens);
        }
        let terminal_error = string(message, &["errorMessage", "error_message"])
            .filter(|error| !error.is_empty())
            .map(ToOwned::to_owned);
        for entry in parse_messages(&json!({ "messages": [message] })) {
            match entry.item {
                PiHistoryItem::ToolStart {
                    id,
                    usage: Some(usage),
                    ..
                } => {
                    self.state.borrow_mut().tool_usage.insert(id, usage);
                }
                PiHistoryItem::AgentThought(text) if !seen.thought => {
                    self.send_update(acp::SessionUpdate::AgentThoughtChunk(text_chunk(text)))
                        .await;
                }
                PiHistoryItem::AgentText(text) if !seen.text => {
                    self.send_update(acp::SessionUpdate::AgentMessageChunk(text_chunk(text)))
                        .await;
                }
                _ => {}
            }
        }
        if seen.text
            && let Some(error) = terminal_error
        {
            self.send_ui_notification(&error, Some("error")).await;
        }
        self.flush_pending_steering().await;
    }

    pub(super) fn finish_prompts(&self, requested_reason: acp::StopReason) {
        let active_prompts = {
            let mut state = self.state.borrow_mut();
            // Drop stream anchors so idle notifications do not re-trigger
            // Pager Thinking pre-create with a stale streamStartMs.
            state.turn_start_ms = None;
            state.stream_start_ms = None;
            state.live_prompt_id = None;
            state.bash_stream_output.clear();
            state.tool_usage.clear();
            state.streaming_tool_calls.clear();
            std::mem::take(&mut state.active_prompts)
        };
        for active in active_prompts {
            let reason = if active.cancelled {
                acp::StopReason::Cancelled
            } else {
                requested_reason.clone()
            };
            let _ = active.completion.send(PromptCompletion {
                reason,
                client_prompt_id: active.client_prompt_id,
            });
        }
    }

    pub(super) fn remove_prompt(&self, id: u64) {
        let mut state = self.state.borrow_mut();
        if let Some(index) = state
            .active_prompts
            .iter()
            .position(|active| active.id == id)
        {
            state.active_prompts.remove(index);
        }
    }

    pub(super) fn allocate_operation_id(&self) -> u64 {
        let mut state = self.state.borrow_mut();
        let id = state.next_prompt_id;
        state.next_prompt_id = state.next_prompt_id.wrapping_add(1).max(1);
        id
    }

    /// Poll until Pi is truly idle after a fire-and-forget abort. ACP prompt
    /// completion already happened synchronously in `cancel()`; this only
    /// re-opens the adapter scheduler once the underlying Pi run has stopped.
    pub(super) async fn settle_cancelled_prompts(&self) {
        const SETTLE_POLL_INTERVAL: Duration = Duration::from_millis(100);
        const SETTLE_POLL_DEADLINE: Duration = Duration::from_secs(30);
        let deadline = Instant::now() + SETTLE_POLL_DEADLINE;
        let mut idle_polls = 0;
        loop {
            if !self.state.borrow().cancelling {
                return;
            }
            let Ok(value) = self.rpc.request(json!({ "type": "get_state" })).await else {
                return;
            };
            let is_streaming = parse_state(&value).is_streaming;
            if cancellation_idle_confirmed(&mut idle_polls, is_streaming) {
                {
                    let mut state = self.state.borrow_mut();
                    if !cancellation_probe_still_current(
                        state.cancelling,
                        state.queue_mirror.running().is_some(),
                    ) {
                        return;
                    }
                    state.agent_running = false;
                    state.cancelling = false;
                    state.live_prompt_id = None;
                    state.primary_user_echo_pending = false;
                    state.queue_mirror.clear_running();
                }
                self.publish_queue_snapshot().await;
                self.dispatch_next_queued().await;
                return;
            }
            if Instant::now() >= deadline {
                tracing::warn!("Pi still streaming after asynchronous cancel deadline");
                self.state.borrow_mut().cancelling = false;
                return;
            }
            tokio::time::sleep(SETTLE_POLL_INTERVAL).await;
        }
    }

    pub(super) async fn probe_prompt_without_agent(&self) {
        self.probe_prompt_without_agent_inner().await;
    }

    /// Immediately settle a prompt whose `prompt` RPC returned
    /// `disposition: "handled"` (consumed by an extension command or input
    /// hook without starting an agent turn).
    pub(super) async fn settle_handled_prompt(&self, operation_id: u64, pin_primary_running: bool) {
        let active = self.take_active_prompt(operation_id);
        let should_dispatch = {
            let mut state = self.state.borrow_mut();
            if pin_primary_running || state.active_prompts.is_empty() {
                state.agent_running = false;
                state.cancelling = false;
                state.live_prompt_id = None;
                state.primary_user_echo_pending = false;
                state.turn_start_ms = None;
                state.stream_start_ms = None;
                state.queue_mirror.clear_running();
                true
            } else {
                false
            }
        };
        if let Some(active) = active {
            let _ = active.completion.send(PromptCompletion {
                reason: acp::StopReason::EndTurn,
                client_prompt_id: active.client_prompt_id,
            });
        }
        if should_dispatch {
            self.publish_queue_snapshot().await;
            let dispatched = self.dispatch_next_queued().await;
            if !dispatched {
                self.maybe_continue_goal().await;
            }
        }
    }

    async fn probe_prompt_without_agent_inner(&self) {
        tokio::time::sleep(Duration::from_millis(40)).await;
        let should_probe = {
            let state = self.state.borrow();
            state
                .active_prompts
                .iter()
                .any(|active| !active.agent_started)
                || (state.queue_mirror.running().is_some() && state.agent_running)
        };
        if !should_probe {
            return;
        }
        let Ok(value) = self.rpc.request(json!({ "type": "get_state" })).await else {
            return;
        };
        if parse_state(&value).is_streaming {
            return;
        }
        let running = {
            let mut state = self.state.borrow_mut();
            state.agent_running = false;
            state.cancelling = false;
            state.live_prompt_id = None;
            state.primary_user_echo_pending = false;
            state.turn_start_ms = None;
            state.stream_start_ms = None;
            state.queue_mirror.clear_running()
        };
        self.publish_queue_snapshot().await;
        self.finish_prompts(acp::StopReason::EndTurn);
        if let Some(entry) = running
            && entry.origin != QueueOrigin::Client
        {
            self.send_server_prompt_complete(&entry, acp::StopReason::EndTurn)
                .await;
        }
        let dispatched = self.dispatch_next_queued().await;
        if !dispatched {
            self.maybe_continue_goal().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream_event(
        streams: &mut HashMap<usize, PiToolCallStream>,
        event: Value,
    ) -> Option<acp::SessionUpdate> {
        project_tool_call_stream(streams, &json!({"assistantMessageEvent": event}), false)
    }

    #[test]
    fn bash_argument_stream_never_emits_cards_or_input_updates() {
        for name in ["bash", "execute", "run_terminal_command", "BASH"] {
            let mut streams = HashMap::new();
            for event in [
                json!({"type":"toolcall_start", "contentIndex":0, "id":"bash-1", "toolName":name}),
                json!({"type":"toolcall_delta", "contentIndex":0, "delta":"{\"command\":\"cat <<EOF\\nlong body"}),
                json!({"type":"toolcall_end", "contentIndex":0, "toolCall":{"id":"bash-1", "name":name, "arguments":{"command":"echo done"}}}),
            ] {
                assert!(
                    stream_event(&mut streams, event).is_none(),
                    "{name} must wait for execution"
                );
            }
            assert!(streams.is_empty());
        }
    }

    #[test]
    fn file_argument_stream_exposes_native_diff_before_json_completes() {
        for (name, prefix, old, new) in [
            (
                "write",
                r#"{"path":"a.rs","content":"first\nsecond"#,
                None,
                "first\nsecond",
            ),
            (
                "edit",
                r#"{"path":"a.rs","oldText":"old\nline"#,
                Some("old\nline"),
                "",
            ),
            (
                "edit",
                r#"{"path":"a.rs","edits":[{"oldText":"old","newText":"new"#,
                Some("old"),
                "new",
            ),
        ] {
            let mut streams = HashMap::new();
            assert!(matches!(
                stream_event(
                    &mut streams,
                    json!({"type":"toolcall_start", "contentIndex":1, "id":"file-1", "toolName":name})
                ),
                Some(acp::SessionUpdate::ToolCall(_))
            ));
            let Some(acp::SessionUpdate::ToolCallUpdate(update)) = stream_event(
                &mut streams,
                json!({"type":"toolcall_delta", "contentIndex":1, "delta":prefix}),
            ) else {
                panic!("{name}: expected an input update before execution");
            };
            assert_eq!(update.tool_call_id.0.as_ref(), "file-1");
            let Some(acp::ToolCallContent::Diff(diff)) =
                update.fields.content.as_ref().and_then(|c| c.first())
            else {
                panic!("{name}: native Edit fold/viewer requires Diff content");
            };
            assert_eq!(diff.path.to_string_lossy(), "a.rs");
            assert_eq!(diff.old_text.as_deref(), old);
            assert_eq!(diff.new_text, new);
            let final_args = json!({"path":"a.rs","oldText":"old","newText":"final"});
            let Some(acp::SessionUpdate::ToolCallUpdate(final_update)) = stream_event(
                &mut streams,
                json!({"type":"toolcall_end", "contentIndex":1, "toolCall":{"id":"file-1","name":name,"arguments":final_args}}),
            ) else {
                panic!("canonical input must override the provisional prefix");
            };
            assert_eq!(
                final_update.fields.raw_input.as_ref().unwrap()["newText"],
                "final"
            );
            assert!(streams.is_empty());
        }
    }

    #[test]
    fn partial_file_paths_do_not_rebuild_cards_and_final_input_is_flushed() {
        let mut streams = HashMap::new();
        stream_event(
            &mut streams,
            json!({"type":"toolcall_start","contentIndex":0,"id":"w","toolName":"write"}),
        );
        assert!(
            stream_event(
                &mut streams,
                json!({"type":"toolcall_delta","contentIndex":0,"delta":r#"{"path":"src/part"#})
            )
            .is_none()
        );
        let Some(acp::SessionUpdate::ToolCallUpdate(update)) = stream_event(
            &mut streams,
            json!({"type":"toolcall_end","contentIndex":0,"toolCall":{"id":"w","name":"write","arguments":{"path":"src/full.rs","content":"ready\n"}}}),
        ) else {
            panic!("final update must bypass throttling");
        };
        assert!(matches!(
            update.fields.content.as_ref().unwrap()[0],
            acp::ToolCallContent::Diff(_)
        ));
        assert_eq!(update.fields.raw_input.unwrap()["path"], "src/full.rs");
    }

    #[test]
    fn cancellation_probe_requires_stable_idle() {
        let mut idle_polls = 0;
        assert!(!cancellation_idle_confirmed(&mut idle_polls, false));
        assert!(!cancellation_idle_confirmed(&mut idle_polls, false));
        assert!(cancellation_idle_confirmed(&mut idle_polls, false));

        assert!(!cancellation_idle_confirmed(&mut idle_polls, true));
        assert_eq!(idle_polls, 0);
        assert!(!cancellation_idle_confirmed(&mut idle_polls, false));
    }

    #[test]
    fn stale_cancellation_probe_cannot_clear_successor_goal_turn() {
        assert!(cancellation_probe_still_current(true, false));
        assert!(!cancellation_probe_still_current(false, false));
        assert!(!cancellation_probe_still_current(true, true));
    }
}
