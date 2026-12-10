use super::*;
use crate::model::EVAL_TOOL_UI_BRIDGE_TYPE;

pub(super) fn timeline_only_tool_start(id: &str, name: &str) -> acp::SessionUpdate {
    let mut meta = acp::Meta::new();
    meta.insert("piToolName".into(), json!(name));
    meta.insert("piTimelineOnly".into(), Value::Bool(true));
    acp::SessionUpdate::ToolCall(
        acp::ToolCall::new(acp::ToolCallId::new(id), name.to_owned())
            .status(acp::ToolCallStatus::InProgress)
            .meta(Some(meta)),
    )
}

pub(super) fn timeline_only_tool_end(
    id: &str,
    result: &Value,
    is_error: bool,
) -> acp::SessionUpdate {
    acp::SessionUpdate::ToolCallUpdate(acp::ToolCallUpdate::new(
        acp::ToolCallId::new(id),
        acp::ToolCallUpdateFields::new()
            .status(Some(if is_error {
                acp::ToolCallStatus::Failed
            } else {
                acp::ToolCallStatus::Completed
            }))
            .raw_output(Some(timeline_tool_result(json!({}), result, is_error))),
    ))
}

/// Whether the top-level `eval` call must stay out of the native tool cards.
///
/// Eval-v2-only normally keeps the call model-visible but unrendered, showing
/// only its nested effects. `legacy` presentation exists precisely to show that
/// card, so it opts the same call back into rendering. Live handlers and
/// history replay share this predicate so a resumed turn matches the live one
/// instead of resurrecting an Eval card. Kept in one place so the two paths
/// cannot drift again.
pub(super) fn eval_top_level_hidden(eval_v2_only: bool, name: &str) -> bool {
    // Guard before the config read: tool start/update/end all cross here, and
    // only a top-level Eval call can ever be hidden.
    if !eval_top_level_call(eval_v2_only, name) {
        return false;
    }
    eval_card_hidden_for_mode(eval_legacy_display_selected())
}

/// Whether this tool event is the top-level `eval` call that Eval-v2-only owns.
pub(super) fn eval_top_level_call(eval_v2_only: bool, name: &str) -> bool {
    eval_v2_only && name.eq_ignore_ascii_case("eval")
}

/// Whether the card is hidden for a known display mode. Split out so the
/// override is testable without reading `[ui]` from disk.
pub(super) fn eval_card_hidden_for_mode(legacy_display: bool) -> bool {
    !legacy_display
}

/// Whether an eval result proves the cell never called a host tool
/// (`details.toolCalls == 0`). Unknown counts (extensions predating the
/// counter) are not "without tools": the historical suppression stays.
pub(super) fn eval_result_without_tool_calls(result: &Value) -> bool {
    result
        .pointer("/details/toolCalls")
        .or_else(|| result.get("toolCalls"))
        .and_then(Value::as_u64)
        == Some(0)
}

/// Whether `[ui].pi_eval_v2_display_mode` selects the legacy source/result card.
/// Owned by the Pager's appearance cache; the adapter reads the same config key
/// because it decides whether the card may reach the Pager at all.
fn eval_legacy_display_selected() -> bool {
    // Read per call, not cached at startup: the mode is a live-applied setting,
    // and a stale value would make a live turn disagree with its own replay.
    // Disk-only, matching the Pager appearance cache that owns this key; the
    // persisted F2 / `/eval-display` write lands on disk either way.
    // ponytail: ~1 small config read per Eval tool_start/update/end; cache and
    // push over its own ACP notification if that ever shows up in profiles.
    xai_grok_config::load_effective_config_disk_only()
        .ok()
        .and_then(|config| {
            config
                .get("ui")
                .and_then(|ui| ui.get("pi_eval_v2_display_mode"))
                .and_then(|value| value.as_str())
                .map(|mode| mode == "legacy")
        })
        .unwrap_or(false)
}

/// Whether a Pi `tool_execution_*` event belongs to a call a codemode script
/// made (`parentToolCallId` names a known codemode call id). Those nested calls
/// are projected by the Codemode card's own call list, never as separate native
/// rows — matching Pi's TUI and keeping live projection consistent with replay,
/// where nested calls have no history entries of their own. Parent ids stay in
/// the set for the session, so nested end events that straggle past the
/// script's own end cannot leak through either.
pub(super) fn is_codemode_nested_call(
    codemode_parent_ids: &HashSet<String>,
    event: &Value,
) -> bool {
    string(event, &["parentToolCallId"]).is_some_and(|parent| codemode_parent_ids.contains(parent))
}

impl PiAgent {
    pub(super) async fn execute_bash(
        &self,
        raw_command: String,
        meta: Option<&acp::Meta>,
    ) -> Result<acp::PromptResponse, acp::Error> {
        // Pager strips the first `!` when entering Bash mode, so `!!cmd` / `!!!cmd`
        // arrives here with one or more leading `!` characters. Align with Pi's
        // `excludeFromContext` semantics so `!!cmd` runs locally without entering
        // LLM context.
        let (command, exclude_from_context) = if let Some(stripped) = raw_command.strip_prefix('!')
        {
            let cleaned = stripped.trim_start_matches('!').trim().to_string();
            if cleaned.is_empty() {
                return Err(acp::Error::invalid_params().data("Pi bash command is empty"));
            }
            (cleaned, true)
        } else {
            (raw_command, false)
        };
        let serial = self.allocate_operation_id();
        let client_prompt_id = meta
            .and_then(|meta| meta.get("promptId"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_string);
        let call_id = client_prompt_id
            .as_deref()
            .map(|id| format!("pi-bash:{id}"))
            .unwrap_or_else(|| format!("pi-bash:{serial}"));
        {
            let mut state = self.state.borrow_mut();
            if state.bash_running {
                return Err(
                    acp::Error::invalid_params().data("Pi already has a Bash command running")
                );
            }
            state.bash_running = true;
            state.active_direct_bash = Some(ActiveDirectBash {
                call_id: call_id.clone(),
                command: command.clone(),
                output: Vec::new(),
                total_bytes: 0,
                truncated: false,
            });
        }
        // Direct `!bash` / `!!bash` executes immediately alongside any active turn
        // rather than queuing; republish the authoritative queue snapshot so Pager
        // immediately clears any optimistic `"bash"` queue echo row.
        self.publish_queue_snapshot().await;

        let title = if exclude_from_context {
            format!("!! {command}")
        } else {
            format!("$ {command}")
        };
        self.send_update(acp::SessionUpdate::ToolCall(
            acp::ToolCall::new(acp::ToolCallId::new(call_id.clone()), title.clone())
                .kind(acp::ToolKind::Execute)
                .status(acp::ToolCallStatus::InProgress)
                .content(Vec::new())
                .locations(Vec::new())
                .raw_input(Some(json!({ "command": command.clone() }))),
        ))
        .await;

        let mut rpc_req = json!({ "type": "bash", "command": command });
        if exclude_from_context {
            rpc_req["excludeFromContext"] = Value::Bool(true);
        }
        let result = self.rpc.request(rpc_req).await;
        let should_dispatch_queued = {
            let mut state = self.state.borrow_mut();
            state.bash_running = false;
            state.active_direct_bash = None;
            !state.agent_running && !state.cancelling
        };
        if should_dispatch_queued {
            self.dispatch_next_queued().await;
        }

        match result {
            Ok(result) => {
                let cancelled = result
                    .get("cancelled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let exit_code = result.get("exitCode").and_then(Value::as_i64);
                let failed = cancelled || exit_code.is_some_and(|code| code != 0);
                let output = format_bash_result(&result);
                let raw_output = bash_tool_output(&command, None, &result, failed && !cancelled);
                self.send_update(acp::SessionUpdate::ToolCallUpdate(
                    acp::ToolCallUpdate::new(
                        acp::ToolCallId::new(call_id),
                        acp::ToolCallUpdateFields::new()
                            .title(Some(title))
                            .status(Some(if failed {
                                acp::ToolCallStatus::Failed
                            } else {
                                acp::ToolCallStatus::Completed
                            }))
                            .content(Some(vec![acp::ToolCallContent::from(
                                acp::ContentBlock::Text(acp::TextContent::new(output)),
                            )]))
                            .raw_output(Some(raw_output)),
                    ),
                ))
                .await;
                Ok(prompt_response(
                    if cancelled {
                        acp::StopReason::Cancelled
                    } else {
                        acp::StopReason::EndTurn
                    },
                    client_prompt_id.as_deref(),
                ))
            }
            Err(error) => {
                self.send_update(acp::SessionUpdate::ToolCallUpdate(
                    acp::ToolCallUpdate::new(
                        acp::ToolCallId::new(call_id),
                        acp::ToolCallUpdateFields::new()
                            .title(Some(title))
                            .status(Some(acp::ToolCallStatus::Failed))
                            .content(Some(vec![acp::ToolCallContent::from(
                                acp::ContentBlock::Text(acp::TextContent::new(error.to_string())),
                            )])),
                    ),
                ))
                .await;
                Err(acp_internal(error))
            }
        }
    }

    /// Stream live `bash_execution_update` deltas from Pi's direct `bash` RPC
    /// into the active Execute card.
    pub(super) async fn handle_bash_execution_update(&self, event: &Value) {
        let Some(delta) = string(event, &["delta"]) else {
            return;
        };
        if delta.is_empty() {
            return;
        }
        let update = {
            let mut state = self.state.borrow_mut();
            let Some(active) = state.active_direct_bash.as_mut() else {
                return;
            };
            const DIRECT_BASH_LIVE_PREVIEW_MAX_BYTES: usize = 128 * 1024;
            let delta_bytes = delta.as_bytes().to_vec();
            active.total_bytes = active.total_bytes.saturating_add(delta_bytes.len());
            active.output.extend_from_slice(&delta_bytes);
            if active.output.len() > DIRECT_BASH_LIVE_PREVIEW_MAX_BYTES {
                let mut cut = active.output.len() - DIRECT_BASH_LIVE_PREVIEW_MAX_BYTES;
                while cut < active.output.len() && (active.output[cut] & 0b1100_0000) == 0b1000_0000
                {
                    cut += 1;
                }
                active.output.drain(..cut);
                active.truncated = true;
            }
            let full_text = String::from_utf8_lossy(&active.output).into_owned();
            let raw_output = json!({
                "type": "Bash",
                "output": active.output.clone(),
                "output_for_prompt": full_text,
                "exit_code": 0,
                "command": active.command.clone(),
                "truncated": active.truncated,
                "signal": null,
                "timed_out": false,
                "description": null,
                "current_dir": "",
                "output_file": "",
                "total_bytes": active.total_bytes,
                "was_bare_echo": false,
                "output_delta": delta_bytes,
            });
            (active.call_id.clone(), full_text, raw_output)
        };
        let (call_id, full_text, raw_output) = update;
        self.send_update(acp::SessionUpdate::ToolCallUpdate(
            acp::ToolCallUpdate::new(
                acp::ToolCallId::new(call_id),
                acp::ToolCallUpdateFields::new()
                    .status(Some(acp::ToolCallStatus::InProgress))
                    .content(Some(vec![acp::ToolCallContent::from(
                        acp::ContentBlock::Text(acp::TextContent::new(full_text)),
                    )]))
                    .raw_output(Some(raw_output)),
            ),
        ))
        .await;
    }

    /// Whether this event belongs to a tool call a codemode script made; see
    /// [`is_codemode_nested_call`].
    fn suppressed_codemode_nested_call(&self, event: &Value) -> bool {
        is_codemode_nested_call(&self.state.borrow().codemode_parent_ids, event)
    }

    pub(super) async fn handle_tool_start(&self, event: &Value) {
        let id = string(event, &["toolCallId", "id"]).unwrap_or("pi-tool");
        let name = string(event, &["toolName", "name"]).unwrap_or("Tool");
        if name.eq_ignore_ascii_case("codemode") {
            self.state
                .borrow_mut()
                .codemode_parent_ids
                .insert(id.to_string());
        }
        if self.suppressed_codemode_nested_call(event) {
            // A script may still call interactive tools. The question/plan
            // dialogs run outside card projection; suppression only removes the
            // nested tool row, so the extension must not be left polling.
            if name == "ask_user_question" {
                let args = normalize_tool_raw_input(
                    name,
                    event.get("args").or_else(|| event.get("input")).cloned(),
                );
                let agent = self.clone();
                let tool_call_id = id.to_string();
                tokio::task::spawn_local(async move {
                    agent.request_ask_user_question(&tool_call_id, args).await;
                });
            } else if name == "enter_plan_mode" {
                let args = normalize_tool_raw_input(
                    name,
                    event.get("args").or_else(|| event.get("input")).cloned(),
                );
                let agent = self.clone();
                let tool_call_id = id.to_string();
                tokio::task::spawn_local(async move {
                    agent.handle_enter_plan_mode(&tool_call_id, args).await;
                });
            } else if name == "exit_plan_mode" {
                let args = normalize_tool_raw_input(
                    name,
                    event.get("args").or_else(|| event.get("input")).cloned(),
                );
                let agent = self.clone();
                let tool_call_id = id.to_string();
                tokio::task::spawn_local(async move {
                    agent.request_plan_approval(&tool_call_id, args).await;
                });
            }
            return;
        }
        let args = normalize_tool_raw_input(
            name,
            event.get("args").or_else(|| event.get("input")).cloned(),
        );
        // Store args even when the top-level card is withheld: an Eval-v2-only
        // cell that never calls a host tool gets its card materialized at end
        // (see handle_tool_end) and still needs the code/title input.
        if let Some(args) = args.clone() {
            self.state
                .borrow_mut()
                .tool_args
                .insert(id.to_string(), args);
        }
        if eval_top_level_hidden(self.eval_v2_only, name) {
            self.send_update(timeline_only_tool_start(id, name)).await;
            return;
        }
        let content = edit_diff_content(name, args.as_ref(), None).unwrap_or_default();
        let usage = self.state.borrow_mut().tool_usage.remove(id);
        let ask_user_args = (name == "ask_user_question")
            .then(|| args.clone())
            .flatten();
        let plan_args = (name == "enter_plan_mode" || name == "exit_plan_mode")
            .then(|| args.clone())
            .flatten();
        // When the tool is Q&A or Plan we still spawn even if args is None so
        // the control directory gets a response instead of leaving the
        // extension polling forever.
        let open_ask_user = name == "ask_user_question";
        let enter_plan = name == "enter_plan_mode";
        let exit_plan = name == "exit_plan_mode";
        let tool_call = acp::ToolCall::new(acp::ToolCallId::new(id.to_string()), name.to_string())
            .kind(tool_kind(name))
            .status(acp::ToolCallStatus::InProgress)
            .content(content)
            .locations(Vec::new())
            .raw_input(args)
            .meta(pi_tool_metadata(name, usage));
        self.send_update(acp::SessionUpdate::ToolCall(tool_call))
            .await;
        if enter_plan {
            let agent = self.clone();
            let tool_call_id = id.to_string();
            let enter_plan_args = plan_args.clone();
            tokio::task::spawn_local(async move {
                agent.handle_enter_plan_mode(&tool_call_id, enter_plan_args).await;
            });
        }
        if exit_plan {
            let agent = self.clone();
            let tool_call_id = id.to_string();
            tokio::task::spawn_local(async move {
                agent.request_plan_approval(&tool_call_id, plan_args).await;
            });
        }
        if open_ask_user {
            let agent = self.clone();
            let tool_call_id = id.to_string();
            tokio::task::spawn_local(async move {
                agent
                    .request_ask_user_question(&tool_call_id, ask_user_args)
                    .await;
            });
        }
    }

    /// Bridge Pi extension `ask_user_question` to native Grok QuestionView.
    ///
    /// Writes `{outcome,message}` under a hashed filename in
    /// `PI_GROK_ASK_USER_DIR` so opaque provider ids stay valid on Windows.
    pub(super) async fn request_ask_user_question(&self, tool_call_id: &str, args: Option<Value>) {
        let Some(_dir) = std::env::var_os("PI_GROK_ASK_USER_DIR") else {
            write_ask_user_response(
                tool_call_id,
                json!({
                    "outcome": "error",
                    "message": "ask_user_question host control missing (enable F2 Q&A and restart).",
                }),
            );
            return;
        };
        let questions = normalize_ask_user_questions(args.as_ref());
        if questions.is_empty() {
            write_ask_user_response(
                tool_call_id,
                json!({
                    "outcome": "error",
                    "message": "ask_user_question requires at least one question with options.",
                }),
            );
            return;
        }
        let mode = if self.state.borrow().plan_mode.is_active() {
            "plan"
        } else {
            "default"
        };
        let params = json!({
            "sessionId": self.session_id().0.to_string(),
            "toolCallId": tool_call_id,
            "questions": questions,
            "mode": mode,
        });
        let raw = match serde_json::value::to_raw_value(&params) {
            Ok(raw) => raw,
            Err(error) => {
                write_ask_user_response(
                    tool_call_id,
                    json!({
                        "outcome": "error",
                        "message": format!("failed to serialize Q&A request: {error}"),
                    }),
                );
                return;
            }
        };
        let request = acp::ExtRequest::new("x.ai/ask_user_question", raw.into());
        let response = match acp_send(request, &self.client_tx).await {
            Ok(response) => response,
            Err(error) => {
                write_ask_user_response(
                    tool_call_id,
                    json!({
                        "outcome": "error",
                        "message": format!("Q&A request failed: {error}"),
                    }),
                );
                return;
            }
        };
        let outer: Value = match serde_json::from_str(response.0.get()) {
            Ok(value) => value,
            Err(error) => {
                write_ask_user_response(
                    tool_call_id,
                    json!({
                        "outcome": "error",
                        "message": format!("invalid Q&A response: {error}"),
                    }),
                );
                return;
            }
        };
        let result = outer.get("result").unwrap_or(&outer);
        write_ask_user_response(tool_call_id, format_ask_user_tool_result(result));
    }

    /// Bridge Pi's extension-owned `enter_plan_mode` tool so the agent can
    /// proactively enter (or re-enter) Plan Mode, seed the session plan file,
    /// notify the Pager, and publish `active: true` before the tool returns.
    pub(super) async fn handle_enter_plan_mode(&self, tool_call_id: &str, _args: Option<Value>) {
        let plan_file_path = self.state.borrow().plan_mode.plan_file_path().to_path_buf();
        let had_existing_plan = plan_content_for_approval(&plan_file_path).is_some();
        if let Err(error) = ensure_plan_file(&plan_file_path) {
            tracing::warn!(
                %error,
                path = %plan_file_path.display(),
                "failed to prepare session plan file on enter_plan_mode"
            );
            self.write_plan_mode_response(
                tool_call_id,
                json!({
                    "outcome": "error",
                    "message": format!(
                        "Failed to prepare session plan file {}: {error}",
                        plan_file_path.display()
                    ),
                }),
            );
            return;
        }
        let (prior_snapshot, was_active, was_pending, reentry, changed) = {
            let mut state = self.state.borrow_mut();
            let prior_snapshot = state.plan_mode.snapshot();
            let was_active = state.plan_mode.is_active();
            let was_pending = state.plan_mode.state() == crate::plan_mode::PiPlanState::Pending;
            let reentry = state.plan_mode.was_previously_active();
            let changed = state.plan_mode.activate_from_tool();
            if changed {
                state.active_plan_approval_id = None;
            }
            (prior_snapshot, was_active, was_pending, reentry, changed)
        };
        if let Err(error) = self.persist_plan_mode_state() {
            tracing::warn!(%error, "failed to persist agent-initiated plan mode entry");
        }
        if let Err(error) = self.sync_plan_mode_control() {
            tracing::warn!(%error, "failed to publish plan gate on enter_plan_mode");
            if changed {
                {
                    let mut state = self.state.borrow_mut();
                    state.plan_mode = crate::plan_mode::PiPlanTracker::from_snapshot_with_plan_file(
                        plan_file_path.clone(),
                        prior_snapshot,
                    );
                }
                let _ = self.persist_plan_mode_state();
            }
            self.write_plan_mode_response(
                tool_call_id,
                json!({
                    "outcome": "error",
                    "message": format!("Failed to activate plan mode gate: {error}"),
                }),
            );
            return;
        }
        self.publish_plan_file_path().await;
        if changed && !was_pending {
            self.send_update(acp::SessionUpdate::CurrentModeUpdate(
                acp::CurrentModeUpdate::new(acp::SessionModeId::new("plan")),
            ))
            .await;
        }
        let plan_path_str = plan_file_path.display().to_string();
        let seed_status = if had_existing_plan {
            "existing"
        } else {
            "empty"
        };
        let message = if was_active {
            format!(
                "Plan mode is already active. Your session plan file is {plan_path_str}. \
                 Update it with Goal, Ordered Steps, Write Scopes (if delegating to Subagents V2), Verification, and Re-plan if: triggers, then call exit_plan_mode proactively when ready."
            )
        } else if reentry {
            format!(
                "Returned to plan mode. Your previous session plan file is at {plan_path_str} ({seed_status}). \
                 Read and update {plan_path_str} with revised steps, Write Scopes, and Re-plan if: triggers (edits outside the plan file and non-read-only subagents are blocked; read-only bash stays available for exploration), then call exit_plan_mode in this same turn once ready."
            )
        } else {
            format!(
                "Entered plan mode. Edits/writes outside {plan_path_str} and mutating subagents are now blocked (pass capability_mode: \"read-only\" for parallel exploration); read-only bash stays available for exploration, but do not use it to mutate the system. \
                 Write your structured plan to {plan_path_str} (Goal, Ordered Steps, Write Scopes if using Subagents V2, Verification, and Re-plan if: triggers), then call exit_plan_mode proactively in this same turn when ready for user approval."
            )
        };
        self.write_plan_mode_response(
            tool_call_id,
            json!({
                "outcome": "entered",
                "alreadyActive": was_active,
                "reentry": reentry && !was_active,
                "seedStatus": seed_status,
                "planFilePath": plan_path_str,
                "message": message,
            }),
        );
    }

    /// Bridge Pi's extension-owned `exit_plan_mode` tool to the Pager's
    /// native PlanApprovalView. The adapter remains the state authority; the
    /// extension waits for the response file so Plan Mode transitions and
    /// `control.json` stay strictly ordered within the active turn.
    pub(super) async fn request_plan_approval(&self, tool_call_id: &str, args: Option<Value>) {
        enum EntryCheck {
            Inactive,
            AlreadyAwaiting,
            Proceed(PathBuf),
        }
        let check = {
            let mut state = self.state.borrow_mut();
            if !state.plan_mode.is_active() {
                EntryCheck::Inactive
            } else if state.plan_mode.is_awaiting_plan_approval() {
                EntryCheck::AlreadyAwaiting
            } else {
                state.plan_mode.set_awaiting_plan_approval(true);
                state.active_plan_approval_id = Some(tool_call_id.to_string());
                EntryCheck::Proceed(state.plan_mode.plan_file_path().to_path_buf())
            }
        };
        let plan_file_path = match check {
            EntryCheck::Inactive => {
                self.write_plan_mode_response(
                    tool_call_id,
                    json!({
                        "outcome": "inactive",
                        "message": "Plan mode is not active. Nothing to submit; continue in the current mode.",
                    }),
                );
                return;
            }
            EntryCheck::AlreadyAwaiting => {
                self.write_plan_mode_response(
                    tool_call_id,
                    json!({
                        "outcome": "cancelled",
                        "message": "A plan approval dialog is already open. Wait for the user's decision before calling exit_plan_mode again.",
                    }),
                );
                return;
            }
            EntryCheck::Proceed(path) => path,
        };

        let clear_awaiting_if_current = || {
            let mut state = self.state.borrow_mut();
            if state.active_plan_approval_id.as_deref() == Some(tool_call_id) {
                state.plan_mode.set_awaiting_plan_approval(false);
                state.active_plan_approval_id = None;
            }
        };

        if let Err(error) = self.persist_plan_mode_state() {
            tracing::warn!(%error, "failed to persist plan approval state");
            clear_awaiting_if_current();
            self.write_plan_mode_response(
                tool_call_id,
                json!({
                    "outcome": "error",
                    "message": format!("Failed to persist plan approval state: {error}"),
                }),
            );
            return;
        }
        if let Err(error) = self.sync_plan_mode_control() {
            tracing::warn!(%error, "failed to publish plan gate before approval");
            clear_awaiting_if_current();
            self.write_plan_mode_response(
                tool_call_id,
                json!({
                    "outcome": "error",
                    "message": format!("Failed to publish plan gate before approval: {error}"),
                }),
            );
            return;
        }
        if let Some(inline_plan) = args
            .as_ref()
            .and_then(|value| value.get("plan"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|plan| !plan.is_empty())
        {
            let body = if inline_plan.ends_with('\n') {
                inline_plan.to_string()
            } else {
                format!("{inline_plan}\n")
            };
            if let Err(error) = ensure_plan_file(&plan_file_path)
                .and_then(|()| atomic_write(&plan_file_path, body.as_bytes()))
            {
                tracing::warn!(
                    %error,
                    path = %plan_file_path.display(),
                    "failed to write inline plan before approval"
                );
                clear_awaiting_if_current();
                let _ = self.persist_plan_mode_state();
                self.write_plan_mode_response(
                    tool_call_id,
                    json!({
                        "outcome": "error",
                        "message": format!(
                            "Failed to write plan file {}: {error}",
                            plan_file_path.display()
                        ),
                    }),
                );
                return;
            }
        }
        let pi_state = self.state.borrow().bootstrap.state.clone();
        if let Err(error) = normalize_plan_document(&plan_file_path, &pi_state) {
            tracing::warn!(%error, "failed to normalize plan document before approval");
            clear_awaiting_if_current();
            let _ = self.persist_plan_mode_state();
            self.write_plan_mode_response(
                tool_call_id,
                json!({
                    "outcome": "error",
                    "message": format!(
                        "Failed to normalize plan file {}: {error}",
                        plan_file_path.display()
                    ),
                }),
            );
            return;
        }
        let plan_content = plan_content_for_approval(&plan_file_path);
        let params = json!({
            "sessionId": self.session_id().0.to_string(),
            "toolCallId": tool_call_id,
            "planContent": plan_content,
        });
        let raw = match serde_json::value::to_raw_value(&params) {
            Ok(raw) => raw,
            Err(error) => {
                tracing::warn!(%error, "failed to serialize plan approval request");
                clear_awaiting_if_current();
                let _ = self.persist_plan_mode_state();
                self.write_plan_mode_response(
                    tool_call_id,
                    json!({
                        "outcome": "error",
                        "message": format!("Failed to serialize plan approval request: {error}"),
                    }),
                );
                return;
            }
        };
        let request = acp::ExtRequest::new("x.ai/exit_plan_mode", raw.into());
        let response = match acp_send(request, &self.client_tx).await {
            Ok(response) => response,
            Err(error) => {
                tracing::warn!(%error, "plan approval request failed");
                clear_awaiting_if_current();
                let _ = self.persist_plan_mode_state();
                self.write_plan_mode_response(
                    tool_call_id,
                    json!({
                        "outcome": "error",
                        "message": format!("Plan approval request failed: {error}"),
                    }),
                );
                return;
            }
        };
        let response_value: Value = match serde_json::from_str(response.0.get()) {
            Ok(value) => value,
            Err(error) => {
                tracing::warn!(%error, "invalid plan approval response");
                clear_awaiting_if_current();
                let _ = self.persist_plan_mode_state();
                self.write_plan_mode_response(
                    tool_call_id,
                    json!({
                        "outcome": "error",
                        "message": format!("Invalid plan approval response: {error}"),
                    }),
                );
                return;
            }
        };
        let result = response_value.get("result").unwrap_or(&response_value);
        let outcome = result
            .get("outcome")
            .and_then(Value::as_str)
            .unwrap_or("cancelled");
        let feedback = result
            .get("feedback")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|feedback| !feedback.is_empty())
            .map(str::to_owned);
        let plan_path_str = plan_file_path.display().to_string();
        match outcome {
            "approved" => {
                let (allow_transition, changed) = {
                    let mut state = self.state.borrow_mut();
                    let allow = state.active_plan_approval_id.as_deref() == Some(tool_call_id)
                        || state.active_plan_approval_id.is_none();
                    if allow {
                        state.active_plan_approval_id = None;
                        (true, state.plan_mode.deactivate_approved())
                    } else {
                        (false, false)
                    }
                };
                if allow_transition {
                    if let Err(error) = self.persist_plan_mode_state() {
                        tracing::warn!(%error, "failed to persist approved plan-mode exit");
                    }
                    if let Err(error) = self.sync_plan_mode_control() {
                        tracing::warn!(%error, "failed to publish approved plan-mode exit");
                    }
                    if changed {
                        self.send_update(acp::SessionUpdate::CurrentModeUpdate(
                            acp::CurrentModeUpdate::new(acp::SessionModeId::new("default")),
                        ))
                        .await;
                    }
                }
                let message = "The user approved the plan. Plan mode is now OFF: you can make edits, run tools, and launch implementation subagents normally. Begin executing the approved plan now, and do not call exit_plan_mode again. (If execution hits a Re-plan if condition or architectural blocker, call enter_plan_mode before guessing.)";
                let wrote_sync = self.write_plan_mode_response(
                    tool_call_id,
                    json!({
                        "outcome": "approved",
                        "planFilePath": plan_path_str,
                        "message": message,
                    }),
                );
                if !wrote_sync {
                    let _ = self.rpc.notify(json!({
                        "type": "follow_up",
                        "message": "The user approved the plan. Plan mode is now OFF: you can make edits and run tools normally. Do not call exit_plan_mode again.",
                    }));
                }
            }
            "abandoned" => {
                let (allow_transition, changed) = {
                    let mut state = self.state.borrow_mut();
                    let allow = state.active_plan_approval_id.as_deref() == Some(tool_call_id)
                        || state.active_plan_approval_id.is_none();
                    if allow {
                        state.active_plan_approval_id = None;
                        (true, state.plan_mode.deactivate_approved())
                    } else {
                        (false, false)
                    }
                };
                if allow_transition {
                    if let Err(error) = self.persist_plan_mode_state() {
                        tracing::warn!(%error, "failed to persist abandoned plan-mode exit");
                    }
                    if let Err(error) = self.sync_plan_mode_control() {
                        tracing::warn!(%error, "failed to publish abandoned plan-mode exit");
                    }
                    if changed {
                        self.send_update(acp::SessionUpdate::CurrentModeUpdate(
                            acp::CurrentModeUpdate::new(acp::SessionModeId::new("default")),
                        ))
                        .await;
                    }
                }
                let message = "The user chose to abandon the plan entirely (via Abandon in the plan approval dialog). Plan mode is now OFF. Do NOT implement the abandoned plan and do not call exit_plan_mode again unless asked; stop and wait for the user's next instruction.";
                let wrote_sync = self.write_plan_mode_response(
                    tool_call_id,
                    json!({
                        "outcome": "abandoned",
                        "planFilePath": plan_path_str,
                        "message": message,
                    }),
                );
                if !wrote_sync {
                    let _ = self.rpc.notify(json!({
                        "type": "follow_up",
                        "message": message,
                    }));
                }
            }
            _ => {
                let is_current = {
                    let mut state = self.state.borrow_mut();
                    if state.active_plan_approval_id.as_deref() == Some(tool_call_id) {
                        state.plan_mode.set_awaiting_plan_approval(false);
                        state.active_plan_approval_id = None;
                        true
                    } else {
                        false
                    }
                };
                if is_current {
                    if let Err(error) = self.persist_plan_mode_state() {
                        tracing::warn!(%error, "failed to persist rejected plan approval");
                    }
                    if let Err(error) = self.sync_plan_mode_control() {
                        tracing::warn!(%error, "failed to publish rejected plan gate");
                    }
                }
                let message = if let Some(ref feedback) = feedback {
                    format!(
                        "The user requested plan changes (plan mode remains active):\n{feedback}\n\nUpdate {plan_path_str} and call exit_plan_mode when ready."
                    )
                } else if plan_content.is_none() {
                    format!(
                        "The user did not approve exiting plan mode because no plan content was found at {plan_path_str}. Write your plan there first or ask clarifying questions before calling exit_plan_mode again."
                    )
                } else {
                    format!(
                        "The user wants to revise or pause before approving the plan (plan mode remains active). Ask what changes they would like to make to {plan_path_str} before calling exit_plan_mode again."
                    )
                };
                let wrote_sync = self.write_plan_mode_response(
                    tool_call_id,
                    json!({
                        "outcome": "cancelled",
                        "planFilePath": plan_path_str,
                        "message": message,
                    }),
                );
                if !wrote_sync && let Some(feedback) = feedback {
                    let _ = self.rpc.notify(json!({
                        "type": "follow_up",
                        "message": format!("The user requested plan changes:\n{feedback}"),
                    }));
                }
            }
        }
    }

    pub(super) async fn handle_tool_update(&self, event: &Value) {
        let id = string(event, &["toolCallId", "id"]).unwrap_or("pi-tool");
        if self.suppressed_codemode_nested_call(event) {
            return;
        }
        let output = event
            .get("partialResult")
            .or_else(|| event.get("result"))
            .cloned()
            .unwrap_or(Value::Null);
        let name = string(event, &["toolName", "name"]).unwrap_or_default();
        if eval_top_level_hidden(self.eval_v2_only, name) {
            return;
        }
        let args = normalize_tool_raw_input(
            name,
            event
                .get("args")
                .or_else(|| event.get("input"))
                .cloned()
                .or_else(|| self.state.borrow().tool_args.get(id).cloned()),
        );
        if let Some(args) = args.clone() {
            self.state
                .borrow_mut()
                .tool_args
                .insert(id.to_string(), args);
        }
        // Execute streaming: stock Grok shell sends BashOutput with
        // `output_delta` so the pager appends and keeps is_running. Pi only
        // gives growing full text in partialResult; convert the growth into
        // output_delta so Run/bash cards actually breathe mid-command.
        let raw_output = if tool_kind(name) == acp::ToolKind::Execute {
            let command = args
                .as_ref()
                .and_then(|value| string(value, &["command", "cmd"]))
                .unwrap_or_default()
                .to_string();
            let description = args.as_ref().and_then(|value| {
                string(value, &["description", "task_name"])
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
            });
            let full_text = pi_result_text(&output);
            let full_bytes = full_text.as_bytes().to_vec();
            let prev = self
                .state
                .borrow_mut()
                .bash_stream_output
                .insert(id.to_string(), full_bytes.clone())
                .unwrap_or_default();
            let delta = if full_bytes.starts_with(&prev) {
                full_bytes[prev.len()..].to_vec()
            } else {
                // Truncation / reset: send full buffer as delta after empty
                // (tracker append path only; set_execute_output on full replace).
                full_bytes.clone()
            };
            json!({
                "type": "Bash",
                "output": full_bytes,
                "output_for_prompt": full_text,
                "exit_code": 0,
                "command": command,
                "truncated": false,
                "signal": null,
                "timed_out": false,
                "description": description,
                "current_dir": "",
                "output_file": "",
                "total_bytes": full_bytes.len(),
                "was_bare_echo": false,
                "output_delta": delta,
            })
        } else {
            normalize_tool_raw_output(name, args.as_ref(), &output, false)
        };
        let mut fields = acp::ToolCallUpdateFields::new()
            .status(Some(acp::ToolCallStatus::InProgress))
            .raw_output(Some(raw_output));
        if tool_kind(name) != acp::ToolKind::Edit {
            fields = fields.content(Some(tool_content(&output)));
        }
        self.send_update(acp::SessionUpdate::ToolCallUpdate(
            acp::ToolCallUpdate::new(acp::ToolCallId::new(id.to_string()), fields),
        ))
        .await;
    }

    pub(super) async fn handle_tool_end(&self, event: &Value) {
        let id = string(event, &["toolCallId", "id"]).unwrap_or("pi-tool");
        if self.suppressed_codemode_nested_call(event) {
            return;
        }
        let output = event.get("result").cloned().unwrap_or(Value::Null);
        let is_error = event.get("isError").and_then(Value::as_bool) == Some(true);
        let status = if is_error {
            acp::ToolCallStatus::Failed
        } else {
            acp::ToolCallStatus::Completed
        };
        let name = string(event, &["toolName", "name"]).unwrap_or_default();
        if eval_top_level_hidden(self.eval_v2_only, name) {
            if !eval_result_without_tool_calls(&output) {
                self.state.borrow_mut().tool_args.remove(id);
                self.send_update(timeline_only_tool_end(id, &output, is_error))
                    .await;
                return;
            }
            // Eval-v2-only withheld the start card, but this cell never called
            // a host tool: emit the shell now so the cell renders itself
            // instead of disappearing behind its absent effects. The completed
            // update below then fills in output and status.
            let args = self.state.borrow_mut().tool_args.remove(id);
            let tool_call =
                acp::ToolCall::new(acp::ToolCallId::new(id.to_string()), name.to_string())
                    .kind(tool_kind(name))
                    .status(acp::ToolCallStatus::InProgress)
                    .content(Vec::new())
                    .locations(Vec::new())
                    .raw_input(args)
                    .meta(pi_tool_metadata(name, None));
            self.send_update(acp::SessionUpdate::ToolCall(tool_call))
                .await;
        }
        let args = normalize_tool_raw_input(
            name,
            event
                .get("args")
                .or_else(|| event.get("input"))
                .cloned()
                .or_else(|| self.state.borrow_mut().tool_args.remove(id)),
        );
        self.state.borrow_mut().bash_stream_output.remove(id);
        let raw_output = normalize_tool_raw_output(name, args.as_ref(), &output, is_error);
        let mut fields = acp::ToolCallUpdateFields::new()
            .status(Some(status))
            .raw_output(Some(timeline_tool_result(raw_output, &output, is_error)));
        if tool_kind(name) == acp::ToolKind::Edit {
            fields = fields.content(edit_diff_content(name, args.as_ref(), Some(&output)));
        } else {
            fields = fields.content(Some(tool_content(&output)));
        }
        self.handle_background_bash_tool_end(name, id, args.as_ref(), &output)
            .await;
        // Goal control file is the SSOT; tool_end reloads if bridge entry lags.
        if is_goal_tool_name(name)
            && let Some(control) = self.refresh_goal_from_disk().await
        {
            self.emit_goal_updated_from_control(&control).await;
        }
        // Live path: rpiv-todo (and future TodoSource plugins) publish a full
        // task snapshot under tool result details → native TodoPane via Plan.
        if let Some(plan) = plan_update_for_tool(name, &output, is_error) {
            self.send_update(acp::SessionUpdate::Plan(plan)).await;
        }
        let mut tool_update =
            acp::ToolCallUpdate::new(acp::ToolCallId::new(id.to_string()), fields);
        if let Some(duration_ms) = event.get("durationMs").and_then(Value::as_u64) {
            let mut meta = acp::Meta::new();
            meta.insert("durationMs".into(), json!(duration_ms));
            tool_update = tool_update.meta(Some(meta));
        }
        self.send_update(acp::SessionUpdate::ToolCallUpdate(tool_update))
            .await;
    }

    /// Project Eval-v2-only nested host calls onto native ACP tool rows without
    /// adding those calls to Pi's model transcript. The extension sends these
    /// through appendEntry, so this path is display-only by construction.
    pub(super) async fn handle_eval_tool_bridge_entry(&self, event: &Value) -> bool {
        let entry = event.get("entry").unwrap_or(event);
        if entry.get("type").and_then(Value::as_str) != Some("custom")
            || entry.get("customType").and_then(Value::as_str) != Some(EVAL_TOOL_UI_BRIDGE_TYPE)
        {
            return false;
        }
        if !self.eval_v2_only {
            return true;
        }
        let Some(data) = entry.get("data").and_then(Value::as_object) else {
            return true;
        };
        if data.get("version").and_then(Value::as_u64) != Some(1) {
            return true;
        }
        let phase = data
            .get("phase")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let projected = Value::Object(data.clone());
        match phase {
            "start" => self.handle_tool_start(&projected).await,
            "update" => self.handle_tool_update(&projected).await,
            "end" => self.handle_tool_end(&projected).await,
            _ => {}
        }
        true
    }

    pub(super) async fn handle_background_bash_bridge_message(
        &self,
        event: &Value,
    ) -> Result<bool> {
        let Some(projection) = parse_background_bash_message(event) else {
            return Ok(false);
        };
        self.project_background_bash(projection).await;
        Ok(true)
    }

    pub(super) async fn handle_background_bash_tool_end(
        &self,
        tool_name: &str,
        tool_call_id: &str,
        args: Option<&Value>,
        result: &Value,
    ) {
        let Some(projection) =
            parse_background_bash_tool_result(tool_name, tool_call_id, args, result)
        else {
            return;
        };
        self.project_background_bash(projection).await;
    }

    /// Consume the private `__pi_grok_bash_task__` status payload.
    ///
    /// This is the channel the task UI actually converges on: unlike the bridge
    /// message, it is not queued behind streaming and is not discarded when the
    /// user aborts the turn.
    pub(super) async fn handle_background_bash_status(&self, payload: &Value) {
        let Some(projection) = parse_background_bash_status(payload) else {
            tracing::warn!("ignored malformed background Bash status payload");
            return;
        };
        self.project_background_bash(projection).await;
    }

    /// Settle every background task the adapter still mirrors as running.
    ///
    /// The shells are children of the Pi process, so its exit ended them too.
    /// Without this, the rows animate forever: the extension instance that owned
    /// them is gone and can never report their terminal state.
    pub(super) async fn settle_orphaned_background_bash(&self) {
        let orphans =
            drain_running_background_bash(&mut self.state.borrow_mut().background_bash_tasks);
        if orphans.is_empty() {
            return;
        }
        tracing::info!(
            count = orphans.len(),
            "settling background Bash tasks orphaned by the Pi process exit"
        );
        for projection in orphans {
            self.emit_background_bash(&projection).await;
        }
    }

    /// Single projection choke point for Pi-owned background Bash tasks: the
    /// mirror decides whether this transition still has news for Pager.
    async fn project_background_bash(&self, projection: BackgroundBashProjection) {
        let forward = record_background_bash(
            &mut self.state.borrow_mut().background_bash_tasks,
            &projection,
        );
        if forward {
            self.emit_background_bash(&projection).await;
        }
    }

    async fn emit_background_bash(&self, projection: &BackgroundBashProjection) {
        if let Some(output) = background_bash_output_update(projection) {
            self.send_update(acp::SessionUpdate::ToolCallUpdate(
                acp::ToolCallUpdate::new(
                    acp::ToolCallId::new(output["toolCallId"].as_str().unwrap_or_default()),
                    acp::ToolCallUpdateFields::new()
                        .status(Some(acp::ToolCallStatus::InProgress))
                        .raw_output(Some(output["rawOutput"].clone())),
                ),
            ))
            .await;
        }
        let session_id = self.session_id().0.to_string();
        let (method, notification) = background_bash_notification(&session_id, projection);
        self.send_ext_notification(method, notification).await;
    }

    pub(super) async fn handle_extension_ui(&self, event: Value) -> Result<()> {
        let method = string(&event, &["method"])
            .unwrap_or_default()
            .to_ascii_lowercase();
        match method.as_str() {
            "notify" => {
                let message = string(&event, &["message"]).unwrap_or_default();
                let kind = string(&event, &["notifyType", "kind"]);
                // Suppress builtin:mcp's false-positive warning when Eval v2 bridges
                // codemode MCP tools without loading Pi's built-in `codemode` tool.
                if self.eval_v2_only
                    && kind.is_some_and(|value| value.eq_ignore_ascii_case("warning"))
                    && message.starts_with(
                        "MCP tools are only reachable from the codemode or tool_search tool, but neither is active",
                    )
                {
                    return Ok(());
                }
                self.send_ui_notification(message, kind).await;
            }
            "setstatus" => {
                let key = string(&event, &["statusKey", "key"]).unwrap_or("extension");
                let text = string(&event, &["statusText", "text"]);
                // A few private keys carry a JSON control payload instead of
                // status-bar text; everything else is a real status line.
                match key {
                    EXTENSION_QUEUE_STATUS_KEY => {
                        if let Some(payload) = control_status_payload(text) {
                            let message =
                                string(&payload, &["text"]).unwrap_or_default().to_string();
                            let images = payload
                                .get("images")
                                .and_then(Value::as_array)
                                .cloned()
                                .unwrap_or_default();
                            let behavior = string(&payload, &["streamingBehavior", "deliverAs"]);
                            self.enqueue_extension_message(message, images, behavior)
                                .await;
                        }
                    }
                    EXTENSION_BASH_TASK_STATUS_KEY => {
                        if let Some(payload) = control_status_payload(text) {
                            self.handle_background_bash_status(&payload).await;
                        }
                    }
                    EXTENSION_WORKING_MESSAGE_STATUS_KEY => {
                        // Pi's RPC mode cannot carry `setWorkingMessage`; the
                        // injected mirror extension republishes it here so the
                        // Pager can substitute it for selected activity labels.
                        // `null`/blank clears the slot; the Pager also filters
                        // blanks so a stale value cannot linger after a clear.
                        self.send_ext_notification(
                            "pi/ui/working_message",
                            json!({ "text": text }),
                        )
                        .await;
                    }
                    EXTENSION_MENTIONS_STATUS_KEY => {
                        if let Some(mut payload) =
                            control_status_payload(text.filter(|text| text.len() <= 512 * 1024))
                        {
                            hydrate_psm_thread_mentions(&mut payload).await;
                            self.send_ext_notification("pi/ui/mentions_catalog", payload)
                                .await;
                        }
                    }
                    EXTENSION_MENTION_INSERT_STATUS_KEY => {
                        if let Some(payload) =
                            control_status_payload(text.filter(|text| text.len() <= 64 * 1024))
                        {
                            self.send_ext_notification("pi/ui/mention_insert", payload)
                                .await;
                        }
                    }
                    "__pi_grok_tree_leaf__" => {
                        if let Some(payload) = control_status_payload(text)
                            && let Some(id) = string(&payload, &["requestId"])
                            && let Some(sender) = self.state.borrow_mut().pending_tree_leaves.remove(id)
                        {
                            let _ = sender.send(payload);
                        }
                    }
                    "__pi_grok_timeline__" => {
                        if let Some(payload) =
                            control_status_payload(text.filter(|text| text.len() <= 768 * 1024))
                        {
                            self.send_ext_notification("pi/ui/timeline", payload).await;
                        }
                    }
                    _ => {
                        self.send_status(key, text.filter(|text| !text.is_empty()))
                            .await;
                    }
                }
            }
            "setwidget" => {
                // Grok owns the sticky surface and ordering; the adapter only
                // forwards Pi's semantic widget payload.
                self.send_ext_notification("pi/ui/widget", event).await;
            }
            "settitle" => {
                if let Some(title) = string(&event, &["title"]) {
                    self.send_extension_title(title).await;
                }
            }
            "set_editor_text" | "seteditortext" => {
                if let Some(text) = string(&event, &["text"]) {
                    self.send_ext_notification("pi/ui/editor_text", json!({ "text": text }))
                        .await;
                }
            }
            // Experimental Remote TUI: frames projected from Pi-process component host.
            "remote_tui_open" => {
                self.send_ext_notification(
                    "pi/ui/remote_tui",
                    json!({
                        "op": "open",
                        "id": event.get("id").cloned().unwrap_or(Value::Null),
                        "title": event.get("title").cloned().unwrap_or(Value::Null),
                        "width": event.get("width").cloned().unwrap_or(Value::Null),
                    }),
                )
                .await;
            }
            "remote_tui_frame" => {
                self.send_ext_notification(
                    "pi/ui/remote_tui",
                    json!({
                        "op": "frame",
                        "id": event.get("id").cloned().unwrap_or(Value::Null),
                        "lines": event.get("lines").cloned().unwrap_or(json!([])),
                        "width": event.get("width").cloned().unwrap_or(Value::Null),
                    }),
                )
                .await;
            }
            "remote_tui_close" => {
                self.send_ext_notification(
                    "pi/ui/remote_tui",
                    json!({
                        "op": "close",
                        "id": event.get("id").cloned().unwrap_or(Value::Null),
                    }),
                )
                .await;
            }
            "select" | "confirm" | "input" | "editor" => {
                let agent = self.clone();
                tokio::task::spawn_local(async move {
                    if let Err(error) = agent.ask_extension_question(event.clone()).await {
                        tracing::warn!(%error, "Pi extension question failed");
                        agent.respond_extension_cancelled(&event);
                        agent
                            .send_ui_notification(
                                &format!("Pi extension dialog failed: {error}"),
                                Some("error"),
                            )
                            .await;
                    }
                });
            }
            _ => self.respond_extension_cancelled(&event),
        }
        Ok(())
    }

    pub(super) fn respond_extension_cancelled(&self, event: &Value) {
        if let Some(id) = event.get("id") {
            let _ = self.rpc.notify(json!({
                "type": "extension_ui_response",
                "id": id,
                "cancelled": true,
            }));
        }
    }

    pub(super) async fn ask_extension_question(&self, event: Value) -> Result<()> {
        let id = event
            .get("id")
            .cloned()
            .ok_or_else(|| anyhow!("Pi extension UI request has no id"))?;
        let method = string(&event, &["method"])
            .unwrap_or_default()
            .to_ascii_lowercase();
        let raw_title = string(&event, &["title", "message"]).unwrap_or("Pi extension");
        // grok-pi's subagent configuration uses Pi's standard `ui.select`
        // callback, but requests the existing native QuestionView multi-select
        // affordance through a namespaced title envelope. Pi core remains
        // unchanged and other extension selects keep their single-choice
        // semantics.
        let multi_select_title = (method == "select")
            .then(|| extension_multi_select_title(raw_title))
            .flatten();
        let resource_picker = (method == "select")
            .then(|| extension_resource_picker(raw_title))
            .flatten();
        let subagent_history = (method == "select")
            .then(|| extension_subagent_history(raw_title))
            .flatten();
        let resource_picker_title = resource_picker
            .as_ref()
            .and_then(|picker| picker.get("title"))
            .and_then(Value::as_str);
        let subagent_history_title = subagent_history
            .as_ref()
            .and_then(|picker| picker.get("title"))
            .and_then(Value::as_str);
        let title = resource_picker_title
            .or(subagent_history_title)
            .or(multi_select_title.as_deref())
            .unwrap_or(raw_title);
        let mut options = Vec::new();
        if method == "select" {
            for option in event
                .get("options")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                options.push(json!({
                    "label": option,
                    "description": "",
                    "preview": null,
                    "id": null,
                }));
            }
        } else if method == "confirm" {
            options.push(json!({ "label": "Yes", "description": "", "preview": null, "id": null }));
            options.push(json!({ "label": "No", "description": "", "preview": null, "id": null }));
        }
        let mut question = if method == "confirm" {
            string(&event, &["message"]).unwrap_or(title).to_string()
        } else {
            title.to_string()
        };
        if method == "input"
            && let Some(placeholder) = string(&event, &["placeholder"])
            && !placeholder.is_empty()
        {
            question.push_str("\n\n");
            question.push_str(placeholder);
        }
        let initial_text = if method == "editor" {
            string(&event, &["prefill"]).unwrap_or_default()
        } else {
            ""
        };
        let tool_call_id = extension_tool_call_id(&id);
        let mut params = json!({
            "sessionId": self.session_id().0.to_string(),
            "toolCallId": tool_call_id.clone(),
            "questions": [{
                "question": question,
                "options": options,
                "multiSelect": multi_select_title.is_some(),
                "id": "pi-question",
            }],
            "mode": "default",
            "initialText": initial_text,
            "noFreeform": method == "select" || method == "confirm",
        });
        if let Some(resource_picker) = resource_picker.clone() {
            params
                .as_object_mut()
                .expect("extension question params must be an object")
                .insert("piGrokResourcePicker".to_owned(), resource_picker);
        }
        if let Some(subagent_history) = subagent_history.clone() {
            params
                .as_object_mut()
                .expect("extension question params must be an object")
                .insert("piGrokSubagentHistory".to_owned(), subagent_history);
        }
        let raw = serde_json::value::to_raw_value(&params)?;
        let request = acp::ExtRequest::new("x.ai/ask_user_question", raw.into());
        let response = match extension_dialog_timeout(&event) {
            Some(duration) => {
                match tokio::time::timeout(duration, acp_send(request, &self.client_tx)).await {
                    Ok(response) => response.map_err(|error| anyhow!(error.to_string()))?,
                    Err(_) => {
                        // Pi resolves its own dialog promise on the same timeout but
                        // does not emit a cancellation event. Explicitly retract the
                        // native Grok QuestionView so it cannot remain as a zombie
                        // overlay after the extension has resumed.
                        self.send_ext_notification(
                            "pi/ui/cancel_interaction",
                            json!({ "toolCallId": tool_call_id }),
                        )
                        .await;
                        self.respond_extension_cancelled(&event);
                        return Ok(());
                    }
                }
            }
            None => acp_send(request, &self.client_tx)
                .await
                .map_err(|error| anyhow!(error.to_string()))?,
        };
        let outer: Value = serde_json::from_str(response.0.get())?;
        let result = outer.get("result").unwrap_or(&outer);
        if result.get("outcome").and_then(Value::as_str) == Some("cancelled") {
            self.rpc.notify(json!({
                "type": "extension_ui_response",
                "id": id,
                "cancelled": true,
            }))?;
            return Ok(());
        }
        let answer = if resource_picker.is_some() {
            extension_resource_picker_answer(result).unwrap_or_else(|| "[]".to_string())
        } else if subagent_history.is_some() {
            extension_subagent_history_answer(result).unwrap_or_default()
        } else if multi_select_title.is_some() {
            extension_multi_select_answer(result).unwrap_or_else(|| "[]".to_string())
        } else {
            extension_answer(&method, result).unwrap_or_default()
        };
        let response = match method.as_str() {
            "confirm" => json!({
                "type": "extension_ui_response",
                "id": id,
                "confirmed": answer.eq_ignore_ascii_case("yes"),
            }),
            _ => json!({
                "type": "extension_ui_response",
                "id": id,
                "value": answer,
            }),
        };
        self.rpc.notify(response)?;
        Ok(())
    }
}

/// Decode the JSON body of a private control status. Only the namespaced keys
/// go through here, so an ordinary status line never pays for a parse.
fn control_status_payload(text: Option<&str>) -> Option<Value> {
    serde_json::from_str(text?).ok()
}

/// Hydrate empty `session` mention providers directly from the read-only PSM
/// SQLite index (`~/.pi/agent/sessions/sessions.db`) with zero disk scan.
///
/// The TS extension tries `node:sqlite` first; when the host Node runtime lacks
/// built-in SQLite (or returns empty), the Rust adapter fills up to 50 recent
/// sessions from `psm_session_catalog::load_catalog` before forwarding the
/// catalog to the Pager.
async fn hydrate_psm_thread_mentions(payload: &mut Value) {
    let is_session_provider = |provider: &Value| {
        matches!(
            provider.get("kind").and_then(Value::as_str),
            Some("session" | "thread")
        )
    };
    let needs_sessions = payload
        .get("providers")
        .and_then(Value::as_array)
        .is_some_and(|providers| {
            providers.iter().any(|provider| {
                is_session_provider(provider)
                    && provider
                        .get("items")
                        .and_then(Value::as_array)
                        .is_none_or(Vec::is_empty)
            })
        });
    if !needs_sessions {
        return;
    }

    let Ok(Some(sessions)) = tokio::task::spawn_blocking(|| {
        crate::psm_session_catalog::load_catalog(std::path::Path::new("."), true)
    })
    .await
    else {
        return;
    };

    let items: Vec<Value> = sessions
        .into_iter()
        .take(50)
        .map(|info| {
            let raw_title = info
                .name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(info.first_message.trim());
            let title: String = if raw_title.is_empty() {
                info.id.clone()
            } else {
                let single_line: String = raw_title
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                let mut truncated: String = single_line.chars().take(72).collect();
                if single_line.chars().count() > 72 {
                    truncated.push('…');
                }
                truncated
            };
            let date_part = info.modified_at.get(..10).unwrap_or(&info.modified_at);
            let cwd_tail = std::path::Path::new(&info.cwd)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&info.cwd);
            let short_id: String = info.id.chars().take(8).collect();
            let subtitle = format!("{short_id} · {date_part} · {} msgs · {cwd_tail}", info.message_count);
            let uri = format!("grok-pi://session/{}", info.id);
            let insert_text = format!("@session:{short_id}");
            let search_text = format!("{} {} {}", info.id, title, info.cwd);
            json!({
                "id": info.id,
                "title": title,
                "subtitle": subtitle,
                "uri": uri,
                "insertText": insert_text,
                "searchText": search_text,
            })
        })
        .collect();

    if items.is_empty() {
        return;
    }

    if let Some(providers) = payload.get_mut("providers").and_then(Value::as_array_mut) {
        for provider in providers {
            if is_session_provider(provider)
                && provider
                    .get("items")
                    .and_then(Value::as_array)
                    .is_none_or(Vec::is_empty)
                && let Some(obj) = provider.as_object_mut()
            {
                obj.insert("items".to_string(), Value::Array(items.clone()));
                break;
            }
        }
    }
}
