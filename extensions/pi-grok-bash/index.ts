/**
 * Pi Bash enhancement used only by grok-pi.
 *
 * The extension owns every Bash child process. This lets the native Pager
 * promote an active foreground tool call into its existing background-task UI
 * without rerunning the command. Pager still owns all visible task surfaces.
 */
import { randomUUID } from "node:crypto";
import { readFile } from "node:fs/promises";
import { homedir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { StringEnum, Type } from "@earendil-works/pi-ai";
import {
	createBashToolDefinition,
	type ExtensionAPI,
	type ExtensionContext,
	type BoundaryState,
} from "@earendil-works/pi-coding-agent";

import {
	type BackgroundTask,
	type BashCompletionMessage,
	type BashParams,
	ORPHANED_SIGNAL,
	createBashControl,
	ensureTaskIds,
	jsonContent,
	killProcessTree,
	startTask,
	taskResult,
	waitForCompletion,
} from "./bash-tasks.ts";
import {
	type EvalHostCallHandler,
	type EvalLanguage,
	type EvalSkillMetadata,
	type EvalParams,
	type HostCallExecutionMode,
	HostCallGate,
	PersistentEvalKernel,
	evalHostToolValue,
	resolveEvalV2LanguageSelection,
	resolveEvalVersion,
} from "./eval.ts";
import {
	type EvalBackgroundTask,
	armEvalAutoBackground,
	evalTaskResult,
	killEvalTask,
	promoteEvalTask,
	startEvalBackgroundTask,
	waitForEvalTask,
} from "./eval-tasks.ts";
import { createEnvTool } from "./env-tool.ts";
import { buildBashPrompts, buildEvalPrompts } from "./prompts.ts";
import { MAX_TIMEOUT_SECONDS, resolveMaxWaitMs } from "./shared.ts";
import { EvalSessionToolBridge } from "./tool-bridge.ts";
import { ensureMcpevalDaemon, registerEvalPi, type EvalMcpToolResult, type McpevalEvent } from "./eval-pi-mcp.ts";
export { EvalSessionToolBridge } from "./tool-bridge.ts";

const EVAL_V2_PARALLEL_HOST_CALL_LIMIT = 4;
// The Eval Bridge v2 usage contract ships as a bundled skill: Pi admits only its
// name and description up front and loads the body when the model reads it.
const EVAL_V2_SKILL_PATH = path.join(
	path.dirname(fileURLToPath(import.meta.url)),
	"skills",
	"eval-bridge",
	"SKILL.md",
);
const EVAL_V2_DISCOVERY_GLOBALS =
	/\b(tools|ALL_TOOLS|searchTools|search_tools|describeNamespace|describe_namespace|describeTool|describe_tool|list_mcp_resources|list_mcp_resource_templates|read_mcp_resource)\b/;

function getEvalScriptReach(input: unknown): "all" | readonly string[] {
	const code =
		typeof input === "object" && input !== null && typeof (input as { code?: unknown }).code === "string"
			? (input as { code: string }).code
			: "";
	if (!code) return [];
	return EVAL_V2_DISCOVERY_GLOBALS.test(code) ? "all" : (code.match(/\w+/g) ?? []);
}

function envFlagDefaultOn(name: string): boolean {
	const raw = process.env[name]?.trim().toLowerCase();
	return raw === undefined || !["0", "false", "off", "no"].includes(raw);
}

function hostToolNameEnabled(name: string): boolean {
	const configured = process.env.PI_GROK_BUILTIN_TOOLS;
	if (configured !== undefined) {
		const selected = new Set(configured.split(",").map((value) => value.trim()).filter(Boolean));
		if (!selected.has(name)) return false;
	}
	const excluded = new Set(
		(process.env.PI_GROK_EXCLUDE_TOOLS ?? "")
			.split(",")
			.map((value) => value.trim())
			.filter(Boolean),
	);
	return !excluded.has(name);
}

/**
 * Persisted override for the host tools injected into eval v2-only cells.
 * Stored under the grok-pi home (default ~/.grok-pi) for product isolation.
 * An empty array or a missing file means "default": every registered tool.
 */
function evalV2ToolsOverrideFile(): string {
	const grokHome = process.env.GROK_HOME?.trim() || path.join(homedir(), ".grok-pi");
	return path.join(grokHome, "eval-v2-tools.json");
}

async function loadEvalV2ToolsOverride(): Promise<string[] | undefined> {
	try {
		const parsed = JSON.parse(await readFile(evalV2ToolsOverrideFile(), "utf8")) as unknown;
		if (!Array.isArray(parsed)) return undefined;
		const names = parsed.filter((value): value is string => typeof value === "string" && value.trim().length > 0);
		return names.length > 0 ? names : undefined;
	} catch {
		return undefined;
	}
}

export default async function (pi: ExtensionAPI) {
	const bashEnabled = envFlagDefaultOn("PI_GROK_BASH") && hostToolNameEnabled("bash");
	const maxWaitMs = resolveMaxWaitMs();
	const envTool = bashEnabled ? createEnvTool(pi) : undefined;
	if (envTool) pi.registerTool(envTool.definition);
	const tasks = new Map<string, BackgroundTask>();
	const evalTasks = new Map<string, EvalBackgroundTask>();
	// Busy completions are appended to Pi's canonical model context at the next
	// turn boundary, rather than waiting in its steer/follow-up message queue.
	let agentRunning = false;
	const pendingBashCompletions: BashCompletionMessage[] = [];
	if (bashEnabled) {
		pi.on("agent_start", () => {
			agentRunning = true;
		});
		const appendBashCompletions = (event: BoundaryState) => {
			if (pendingBashCompletions.length === 0) return;
			const entries = pendingBashCompletions.splice(0).map((message) => ({
				type: "custom_message" as const,
				customType: message.customType,
				content: message.content,
				display: message.display,
				details: message.details,
			}));
			return {
				entries: [...event.entries, ...entries],
				continue: event.continue || event.outcome === "completed",
			};
		};
		pi.on("turn_end", appendBashCompletions);
		pi.on("agent_before_settle", appendBashCompletions);
		pi.on("agent_settled", ({ aborted }) => {
			agentRunning = false;
			// A child can exit after the last boundary but before agent_settled.
			// Persist that late result instead of leaving it stranded until another run.
			const late = pendingBashCompletions.splice(0);
			if (late.length === 0) return;
			// One wake for the batch: multiple triggerTurn calls during the
			// first new run would otherwise steer the remaining messages.
			const message = late.length === 1 ? late[0] : {
				customType: "pi-grok-background-bash/batch-v1",
				content: late.map((item) => item.content).join("\n\n"),
				display: false,
				details: { event: "completed_batch", tasks: late.map((item) => item.details) },
			};
			pi.sendMessage(message, { triggerTurn: !aborted });
		});
	}
	const notifyBashCompletion = (message: BashCompletionMessage) => {
		if (agentRunning) pendingBashCompletions.push(message);
		else pi.sendMessage(message, { triggerTurn: true });
	};
	const control = bashEnabled ? createBashControl(tasks) : { sync: () => {}, close: () => {} };
	const publishTodoBacking = () => {
		const count = [...tasks.values()].filter((task) => task.backgrounded && !task.completed).length;
		pi.events.emit("pi-grok:todo-backing", { source: "bash", count });
	};
	const syncTaskState = () => {
		control.sync();
		publishTodoBacking();
	};
	if (bashEnabled) {
		pi.on("session_start", publishTodoBacking);
		if (envTool) pi.on("session_start", (_event, ctx) => envTool.manager.sync(ctx));
	}
	const nativeBash = createBashToolDefinition(process.cwd());
	const evalVersion = resolveEvalVersion();
	const evalV2Language = evalVersion === "v2" ? resolveEvalV2LanguageSelection() : "all";
	const evalV2Languages: EvalLanguage[] =
		evalV2Language === "all" ? ["js", "py"] : [evalV2Language];
	const evalV2Only = evalVersion === "v2" && process.env.PI_GROK_EVAL_V2_ONLY === "1";
	let evalV2ToolsOverride: string[] | undefined;
	let evalV2ToolsOverrideLoad: Promise<void> = Promise.resolve();
	if (evalV2Only) {
		pi.on("session_start", () => pi.setActiveTools(["eval"]));
		evalV2ToolsOverrideLoad = loadEvalV2ToolsOverride().then((names) => {
			if (!names) return;
			evalV2ToolsOverride = names;
			evalToolBridge?.setAllowedTools(names);
		});
	}
	if (evalVersion === "v2") {
		pi.on("resources_discover", () => ({ skillPaths: [EVAL_V2_SKILL_PATH] }));
	}
	const evalToolBridge = evalVersion === "v2" ? new EvalSessionToolBridge(pi) : undefined;
	let evalSkills: EvalSkillMetadata[] = [];
	let evalSkillFiles = new Map<string, string>();
	if (evalVersion === "v2") {
		pi.on("before_agent_start", (event) => {
			const skills = (event.systemPromptOptions.skills ?? []).filter((skill) => !skill.disableModelInvocation);
			evalSkills = skills.map((skill) => ({
				name: skill.name,
				description: skill.description,
				filePath: skill.filePath,
				source: skill.sourceInfo,
			}));
			evalSkillFiles = new Map(skills.map((skill) => [skill.name, skill.filePath]));
			// When Pi's built-in MCP extension is loaded without `builtin:codemode`,
			// rewrite the `mcp_servers` section intro so the model reaches
			// `codemode`-exposed MCP servers through Eval v2 instead of an unloaded
			// `codemode` tool. Pi's DefaultResourceLoader always appends `builtin:*`
			// after filesystem `--extension` paths, so `builtin:mcp`'s
			// `before_agent_start` runs AFTER ours and mutates `sections.mcp_servers`
			// in place; install a configurable accessor so both pre- and post-writes
			// are rewritten cleanly.
			const sections = (event as { systemPromptOptions?: { sections?: Record<string, string | undefined> } })
				.systemPromptOptions?.sections;
			if (sections && typeof sections === "object") {
				const rewriteMcpSection = (value: string | undefined): string | undefined => {
					if (typeof value !== "string" || pi.getActiveTools().includes("codemode")) {
						return value;
					}
					return value.replace(
						"Call the tools of `codemode` servers from codemode scripts.",
						"Call the tools of `codemode` servers from `eval` scripts (discover with `searchTools()` / `describeNamespace()` / `describeTool()`, invoke with `await tool.mcp__<server>__<tool>(...)`).",
					);
				};
				let currentMcpSection = rewriteMcpSection(sections.mcp_servers);
				Object.defineProperty(sections, "mcp_servers", {
					configurable: true,
					enumerable: true,
					get() {
						return currentMcpSection;
					},
					set(next: string | undefined) {
						currentMcpSection = rewriteMcpSection(next);
					},
				});
			}
		});
	}
	const completionAvailable = typeof (pi as ExtensionAPI & { complete?: unknown }).complete === "function";
	const evalPrompts = buildEvalPrompts(evalVersion, completionAvailable, evalV2Language);
	const evalHostCallGate = evalVersion === "v2" ? new HostCallGate(EVAL_V2_PARALLEL_HOST_CALL_LIMIT) : undefined;
	const invokeEvalHostCall: EvalHostCallHandler | undefined =
		evalVersion === "v2"
			? async (call, signal) => {
					if (!evalHostCallGate) throw new Error("eval v2 host call gate unavailable");
					if (call.method === "skill") {
						if (call.operation !== "read") throw new Error(`Unsupported Eval skill operation ${JSON.stringify(call.operation)}`);
						const filePath = evalSkillFiles.get(call.name);
						if (!filePath) throw new Error(`Skill ${JSON.stringify(call.name)} is not available in this session`);
						return readFile(filePath, "utf8");
					}
					if (call.method === "completion") {
						if (!call.prompt.trim()) throw new Error("eval v2 completion prompt must not be empty");
						const complete = (pi as ExtensionAPI & {
							complete?: (prompt: string, options: unknown, signal: AbortSignal) => Promise<unknown>;
						}).complete;
						if (typeof complete !== "function") {
							throw new Error("Eval v2 completion() is unavailable on this Pi host");
						}
						return evalHostCallGate.run("parallel", signal, () => complete.call(pi, call.prompt, call.options ?? {}, signal));
					}
					const toolName = call.tool.trim();
					if (!toolName) throw new Error("eval v2 host tool name must not be empty");
					if (toolName === "eval" || toolName === "codemode" || toolName === "tool_search") {
						throw new Error(`eval v2 cannot invoke orchestrator tool ${JSON.stringify(toolName)}`);
					}
					if (!evalToolBridge) throw new Error("eval v2 host tool bridge unavailable");
					const executionMode: HostCallExecutionMode = evalToolBridge.executionMode(toolName);
					return evalHostCallGate.run(executionMode, signal, async () => {
						const result = await evalToolBridge.invoke(toolName, call.args ?? {}, signal);
						const value = evalHostToolValue(result.content, result.structuredContent);
						if (result.isError) {
							// Match Pi Codemode (`extensions/mcp/tools.ts`): MCP tools attach the
							// full CallToolResult as `structuredContent` even when `isError: true`,
							// so scripts receive the structured error object instead of losing it.
							if (result.structuredContent !== undefined) {
								return { ...value, isError: true };
							}
							throw new Error(value.text || `Tool ${toolName} failed`);
						}
						return value;
					});
				}
			: undefined;
	let evalKernels: Partial<Record<EvalLanguage, PersistentEvalKernel>> =
		evalVersion === "v2"
			? evalV2Language === "js"
				? { js: new PersistentEvalKernel("js", evalVersion, invokeEvalHostCall) }
				: evalV2Language === "py"
					? { py: new PersistentEvalKernel("py", evalVersion, invokeEvalHostCall) }
					: {
							py: new PersistentEvalKernel("py", evalVersion, invokeEvalHostCall),
							js: new PersistentEvalKernel("js", evalVersion, invokeEvalHostCall),
						}
			: {
					py: new PersistentEvalKernel("py", evalVersion, invokeEvalHostCall),
					js: new PersistentEvalKernel("js", evalVersion, invokeEvalHostCall),
				};
	const EvalParameters = Type.Object({
		language:
			evalVersion === "v2"
				? evalV2Language === "js"
					? StringEnum(["js"] as const)
					: evalV2Language === "py"
						? StringEnum(["py"] as const)
						: StringEnum(["py", "js"] as const)
				: StringEnum(["py", "js"] as const),
		code: Type.String({
			minLength: 1,
			description: evalPrompts.codeDescription,
		}),
		title: Type.Optional(
			Type.String({
				minLength: 1,
				description: "Short transcript label for this cell",
			}),
		),
		timeout: Type.Optional(
			Type.Number({
				minimum: 0,
				maximum: MAX_TIMEOUT_SECONDS,
				description:
					"Cell timeout in seconds; defaults to 300. Set 0 to disable the timeout.",
			}),
		),
		reset: Type.Optional(
			Type.Boolean({
				description: "Destroy this language's kernel before running the cell",
			}),
		),
		...(evalVersion === "v2"
			? {
					is_background: Type.Optional(
						Type.Boolean({
							description: "Run this cell in an isolated background kernel and return a task_id",
						}),
					),
				}
			: {}),
	});

	async function runEvalForeground(
		toolCallId: string,
		params: EvalParams,
		signal: AbortSignal | undefined,
		ctx: ExtensionContext,
	) {
		const startedAt = Date.now();
		const kernel = evalKernels[params.language];
		if (!kernel) {
			throw new Error(`Eval ${evalVersion} does not support language ${JSON.stringify(params.language)}`);
		}
		let result;
		if (evalVersion === "v2") {
			if (params.reset) kernel.close();
			const task = await startEvalBackgroundTask({
				toolCallId,
				code: params.code,
				description: params.title,
				cwd: ctx.cwd,
				timeout: params.timeout ?? 300,
				ui: ctx.ui,
				kernel,
				tools: evalToolBridge?.catalog() ?? [],
				skills: evalSkills,
				backgrounded: false,
				ownsKernel: false,
			});
			const promoted = () => {
				if (task.completed || task.backgrounded) return;
				evalKernels = {
					...evalKernels,
					[params.language]: new PersistentEvalKernel(params.language, "v2", invokeEvalHostCall),
				};
				if (promoteEvalTask(task)) evalTasks.set(task.taskId, task);
			};
			task.promote = promoted;
			armEvalAutoBackground(task, maxWaitMs);
			const aborted = () => {
				if (!task.backgrounded && !task.completed) task.controller.abort(new Error("aborted"));
			};
			if (signal?.aborted) aborted();
			else signal?.addEventListener("abort", aborted, { once: true });
			await new Promise<void>((resolve) => {
				task.foregroundSettler = () => resolve();
				if (task.completed || task.backgrounded) resolve();
			});
			signal?.removeEventListener("abort", aborted);
			if (task.backgrounded) {
				return {
					content: jsonContent({ task_id: task.taskId, status: "running", output_file: task.outputFile }),
					details: {
						taskId: task.taskId,
						background: true,
						command: task.code,
						cwd: task.cwd,
						outputFile: task.outputFile,
						description: task.description,
						kind: "eval",
					},
				};
			}
			if (task.error) throw new Error(task.error);
			if (!task.result) throw new Error("Eval v2 foreground task settled without a result");
			result = task.result;
		} else {
			result = await kernel.execute(
				params.code,
				ctx.cwd,
				params.timeout ?? 300,
				signal,
				params.reset ?? false,
				evalToolBridge?.catalog() ?? [],
				evalSkills,
			);
		}
		const language = params.language === "py" ? "python" : "js";
		// Mirror the native read tool: displayed images ride along as ImageContent
		// blocks (vision); the text output only carries short "[display image]" notes.
		const images = (result.images ?? []).map((image) => ({
			type: "image" as const,
			data: image.data,
			mimeType: image.mimeType,
		}));
		return {
			content: [
				{ type: "text" as const, text: result.output || "(no output)" },
				...images,
			],
			details: {
				language,
				languages: [language],
				cells: [
					{
						index: 0,
						title: params.title?.trim() || undefined,
						code: params.code,
						language,
						output: result.output,
						status: "complete",
						durationMs: Date.now() - startedAt,
					},
				],
				truncated: result.truncated,
				// Lets the renderer tell "cell made no host tool calls" apart from
				// unknown: such cells always render as a normal Eval card,
				// regardless of the effects-first setting or v2-only hiding.
				toolCalls: result.toolCalls ?? 0,
				bridgeVersion: evalVersion,
			},
		};
	}

	// Foreground cells read `evalKernels` only after acquiring this per-language
	// turn. An auto-background promotion swaps in a fresh kernel and hands the
	// old one to the promoted task, so a queued cell must not capture the old one.
	// Background cells keep their isolated kernels and bypass the queue entirely.
	const tails: Partial<Record<EvalLanguage, Promise<unknown>>> = {};
	const evalForegroundShutdown = new AbortController();
	function withEvalForegroundTurn<T>(
		language: EvalLanguage,
		signal: AbortSignal | undefined,
		run: () => Promise<T>,
	): Promise<T> {
		const tail = tails[language] ?? Promise.resolve();
		const work = async () => {
			if (signal?.aborted) {
				throw signal.reason instanceof Error ? signal.reason : new Error("aborted");
			}
			if (evalForegroundShutdown.signal.aborted) {
				throw evalForegroundShutdown.signal.reason;
			}
			return run();
		};
		const result = tail.then(work, work);
		tails[language] = result.catch(() => undefined);
		return result;
	}

	const evalToolDefinition = {
		name: "eval",
		label: "Eval",
		description: evalPrompts.description,
		promptSnippet: evalPrompts.promptSnippet,
		promptGuidelines: evalPrompts.promptGuidelines,
		parameters: EvalParameters,
		...(evalVersion === "v2" ? { reachesTools: getEvalScriptReach } : {}),
		async execute(
			toolCallId: string,
			params: EvalParams,
			signal: AbortSignal | undefined,
			_onUpdate: any,
			ctx: ExtensionContext,
		) {
			if (!params.code.trim()) throw new Error("eval code must not be empty");
			if (params.is_background) {
				if (evalVersion !== "v2" || !evalV2Languages.includes(params.language)) {
					throw new Error(`background eval is unavailable for language ${JSON.stringify(params.language)} in this Eval configuration`);
				}
				const kernel = new PersistentEvalKernel(params.language, "v2", invokeEvalHostCall);
				const task = await startEvalBackgroundTask({
					toolCallId,
					code: params.code,
					description: params.title,
					cwd: ctx.cwd,
					timeout: params.timeout ?? 300,
					ui: ctx.ui,
					kernel,
					tools: evalToolBridge?.catalog() ?? [],
					skills: evalSkills,
				});
				evalTasks.set(task.taskId, task);
				return {
					content: jsonContent({ task_id: task.taskId, status: "running", output_file: task.outputFile }),
					details: {
						taskId: task.taskId,
						background: true,
						command: task.code,
						cwd: task.cwd,
						outputFile: task.outputFile,
						description: task.description,
						kind: "eval",
					},
				};
			}
			return withEvalForegroundTurn(params.language, signal, () =>
				runEvalForeground(toolCallId, params, signal, ctx),
			);
		},
	};
	pi.registerTool(evalToolDefinition);
	if (evalToolBridge) await evalToolBridge.install("eval");

	// MCP can only take over a host-authorized Eval-v2-only Pi child. It invokes
	// precisely the same tool closure as Pi, including background-task and
	// captured-tool behavior; it does not spawn another Pi agent.
	let evalMcp: Awaited<ReturnType<typeof registerEvalPi>> | undefined;
	let evalMcpGeneration = 0;
	if (evalV2Only && process.env.PI_GROK_EVAL_MCP === "1") {
		pi.on("session_start", async (_event, ctx) => {
			const generation = ++evalMcpGeneration;
			await evalMcp?.close();
			evalMcp = undefined;
			try {
				// Do not expose the MCP endpoint before persisted nested-tool
				// restrictions have been applied to both catalog and invoke.
				await evalV2ToolsOverrideLoad;
				if (generation !== evalMcpGeneration) return;
				await ensureMcpevalDaemon();
				// External MCP clients cannot discover Pi skills, so the bundled
				// contract rides along in get_desc instead of dangling as a pointer.
				const evalSkillText = await readFile(EVAL_V2_SKILL_PATH, "utf8");
				const started = await registerEvalPi({
					context: ctx,
					languages: evalV2Languages,
					description: `${evalPrompts.description}\n\n${evalSkillText}`,
					guidelines: evalPrompts.promptGuidelines,
					catalog: () => evalToolBridge?.catalog() ?? [],
					skills: () => evalSkills,
					execute: async (params, signal) => {
						const publishRuntime = (phase: string, error?: unknown) => {
							if (generation !== evalMcpGeneration) return;
							evalMcp?.publish({ nativeType: "runtime.changed", native: { phase, language: params.language, ...(error ? { error: String(error) } : {}) } });
						};
						publishRuntime("execute_start");
						try {
							const result = await evalToolDefinition.execute(
								`mcp-${randomUUID()}`, params, signal, undefined, ctx,
							) as EvalMcpToolResult;
							publishRuntime("execute_complete");
							return result;
						} catch (error) {
							publishRuntime("execute_failed", error);
							throw error;
						}
					},
					notify: (message) => {
						if (generation === evalMcpGeneration) ctx.ui.notify(message, "info");
					},
				});
				if (generation !== evalMcpGeneration) {
					await started.close();
					return;
				}
				evalMcp = started;
				const publish = (event: McpevalEvent) => {
					if (generation === evalMcpGeneration) started.publish(event);
				};
				publish({ nativeType: "runtime.changed", native: { phase: "session_start", session_id: ctx.sessionManager.getSessionId() } });
			} catch (error) {
				if (generation === evalMcpGeneration) {
					ctx.ui.notify(`eval-pi-mcp startup failed: ${String(error)}`, "error");
				}
			}
		});
		pi.on("session_before_switch", async () => {
			evalMcp?.publish({ nativeType: "runtime.changed", native: { phase: "session_before_switch" } });
			evalMcpGeneration++;
			await evalMcp?.close();
			evalMcp = undefined;
		});
	}

	const BashParameters = Type.Object({
		command: Type.String({
			description:
				"Exact bash to run. No trailing comments (# ...). Put the human-readable UI label in task_name instead.",
		}),
		timeout: Type.Optional(
			Type.Number({
				minimum: 0,
				maximum: MAX_TIMEOUT_SECONDS,
				description: "Timeout in seconds; omit or set 0 to disable the timeout",
			}),
		),
		is_background: Type.Optional(
			Type.Boolean({ description: "true = background task (returns task_id); false/omit = foreground" }),
		),
		// Required (like stock Grok `description`): Pager Execute cards prefer this over raw shell.
		task_name: Type.String({
			description:
				"Short human-readable UI title (3–8 words) for BOTH foreground and background. " +
				"Write it in the same language as the user's messages (not always English). " +
				"Especially required when the command is long, multi-pipeline, or hard to scan (>~40 chars). " +
				"Never put this label in command as a # comment.",
		}),
	});

	const bashPrompts = buildBashPrompts(
		evalVersion,
		nativeBash.description,
		nativeBash.promptGuidelines ?? [],
		evalV2Language,
	);
	if (bashEnabled) pi.registerTool({
		...nativeBash,
		parameters: BashParameters,
		description: bashPrompts.description,
		promptSnippet: bashPrompts.promptSnippet,
		promptGuidelines: bashPrompts.promptGuidelines,
		async execute(toolCallId, params: BashParams, signal, onUpdate, ctx: ExtensionContext) {
			envTool?.manager.sync(ctx);
			if (signal?.aborted) throw new Error("aborted");
			const taskName = params.task_name?.trim() || undefined;
			if (params.is_background) {
				const task = await startTask({
					toolCallId,
					command: params.command,
					description: taskName,
					cwd: ctx.cwd,
					timeout: params.timeout,
					backgrounded: true,
					env: envTool ? envTool.manager.merge(process.env, ctx.cwd) : process.env,
					stateChanged: syncTaskState,
					onCompleted: notifyBashCompletion,
					ui: ctx.ui,
				});
				tasks.set(task.toolCallId, task);
				syncTaskState();
				return {
					content: jsonContent({ task_id: task.taskId, status: "running", output_file: task.outputFile }),
					details: {
						taskId: task.taskId,
						background: true,
						command: task.command,
						cwd: task.cwd,
						outputFile: task.outputFile,
						description: task.description,
					},
				};
			}

			let task: BackgroundTask | undefined;
			const managedBash = createBashToolDefinition(ctx.cwd, {
				operations: {
					exec: async (command, cwd, options) => {
						task = await startTask({
							toolCallId,
							command,
							cwd,
							timeout: options.timeout,
							autoBackgroundMs: maxWaitMs,
							backgrounded: false,
							description: taskName,
							env: envTool ? envTool.manager.merge(options.env ?? process.env, cwd) : (options.env ?? process.env),
							onData: options.onData,
							stateChanged: syncTaskState,
							onCompleted: notifyBashCompletion,
							ui: ctx.ui,
						});
						tasks.set(toolCallId, task);
						const activeTask = task;
						return new Promise<{ exitCode: number | null }>((resolve, reject) => {
							const settle = (outcome: "completed" | "backgrounded") => {
								activeTask.foregroundSettler = undefined;
								activeTask.promote = undefined;
								options.signal?.removeEventListener("abort", aborted);
								if (outcome === "backgrounded") {
									resolve({ exitCode: 0 });
									return;
								}
								if (options.signal?.aborted) {
									reject(new Error("aborted"));
									return;
								}
								if (activeTask.timedOut) {
									reject(new Error(`timeout:${options.timeout}`));
									return;
								}
								resolve({ exitCode: activeTask.exitCode ?? null });
							};
							const aborted = () => killProcessTree(activeTask);
							activeTask.foregroundSettler = settle;
							activeTask.promote = () => {
								if (activeTask.completed || activeTask.backgrounded) return;
								if (activeTask.autoBackgroundHandle) clearTimeout(activeTask.autoBackgroundHandle);
								activeTask.autoBackgroundHandle = undefined;
								activeTask.backgrounded = true;
								syncTaskState();
								settle("backgrounded");
							};
							if (options.signal?.aborted) {
								aborted();
							} else {
								options.signal?.addEventListener("abort", aborted, { once: true });
							}
							syncTaskState();
							if (activeTask.completed) settle("completed");
						});
					},
				},
			});
			try {
				const result = await managedBash.execute(toolCallId, params, signal, onUpdate, ctx);
				if (!task?.backgrounded) {
					if (task?.shellTrace) {
						return {
							...result,
							details: {
								...(result.details as Record<string, unknown> | undefined),
								shellTrace: task.shellTrace,
							},
						};
					}
					return result;
				}
				// Promotion must expose the task envelope in content (model-visible):
				// details alone never reach the agent over RPC.
				return {
					content: jsonContent({ task_id: task.taskId, status: "running", output_file: task.outputFile }),
					details: {
						...result.details,
						taskId: task.taskId,
						background: true,
						command: task.command,
						cwd: task.cwd,
						outputFile: task.outputFile,
						description: task.description,
					},
				};
			} finally {
				if (task && !task.backgrounded) {
					tasks.delete(task.toolCallId);
					syncTaskState();
				}
			}
		},
	});

	type ManagedTask =
		| { kind: "bash"; task: BackgroundTask }
		| { kind: "eval"; task: EvalBackgroundTask };
	const findManagedTask = (taskId: string): ManagedTask | undefined => {
		const bashTask = [...tasks.values()].find((task) => task.taskId === taskId);
		if (bashTask) return { kind: "bash", task: bashTask };
		const evalTask = evalTasks.get(taskId);
		return evalTask ? { kind: "eval", task: evalTask } : undefined;
	};
	// A stale id (previous session, typo) must not discard results for the valid ids in the same batch.
	const selectManagedTasks = (ids: string[]) => {
		const found: ManagedTask[] = [];
		const missing: string[] = [];
		for (const id of ids) {
			const managed = findManagedTask(id);
			if (managed) found.push(managed);
			else missing.push(id);
		}
		return { found, missing };
	};
	const managedTaskResult = (managed: ManagedTask) =>
		managed.kind === "bash" ? taskResult(managed.task) : evalTaskResult(managed.task);
	const waitManagedTask = (managed: ManagedTask, timeoutMs: number | undefined, signal: AbortSignal | undefined) =>
		managed.kind === "bash"
			? waitForCompletion(managed.task, timeoutMs, signal)
			: waitForEvalTask(managed.task, timeoutMs, signal);
	const capWaitMs = (timeoutMs: number | undefined) => {
		if (maxWaitMs === undefined) return timeoutMs;
		// An explicit 0 stays 0 (non-blocking snapshot); only an omitted value widens to the max-wait cap.
		if (timeoutMs === undefined) return maxWaitMs;
		return Math.min(timeoutMs, maxWaitMs);
	};

	if (bashEnabled || evalVersion === "v2") pi.registerTool({
		name: "get_task_output",
		label: "get_task_output",
		description: "Get output for one or more background Bash or Eval v2 tasks. Set timeout_ms to wait for completion; omit it to poll. Configured max-wait still caps a blocking wait.",
		parameters: Type.Object({
			task_ids: Type.Array(Type.String({ minLength: 1 })),
			timeout_ms: Type.Optional(Type.Number({ minimum: 0 })),
		}),
		async execute(_toolCallId, params, signal) {
			const ids = ensureTaskIds(params.task_ids);
			const { found, missing } = selectManagedTasks(ids);
			if (found.length === 0) return { content: jsonContent({ task_not_found: missing }) };
			if (params.timeout_ms && params.timeout_ms > 0) {
				await Promise.all(found.map((task) => waitManagedTask(task, capWaitMs(params.timeout_ms), signal)));
			}
			const results = found.map(managedTaskResult);
			if (missing.length > 0) return { content: jsonContent({ task_not_found: missing, results }) };
			return { content: jsonContent(results.length === 1 ? results[0] : { mode: "wait_all", results }) };
		},
	});

	if (bashEnabled || evalVersion === "v2") pi.registerTool({
		name: "wait_tasks",
		label: "wait_tasks",
		description: "Wait for background Bash or Eval v2 tasks to finish. Configured max-wait returns current running state instead of blocking indefinitely.",
		parameters: Type.Object({
			task_ids: Type.Array(Type.String({ minLength: 1 })),
			mode: StringEnum(["wait_any", "wait_all"] as const),
			timeout_ms: Type.Optional(Type.Number({ minimum: 0 })),
		}),
		async execute(_toolCallId, params, signal) {
			const ids = ensureTaskIds(params.task_ids);
			const { found, missing } = selectManagedTasks(ids);
			if (found.length === 0) return { content: jsonContent({ task_not_found: missing }) };
			const waitMs = capWaitMs(params.timeout_ms);
			// timeout_ms=0 is an explicit non-blocking snapshot; only wait when a real window exists.
			if (waitMs === undefined || waitMs > 0) {
				const waits = found.map((task) => waitManagedTask(task, waitMs, signal));
				if (params.mode === "wait_any") await Promise.race(waits);
				else await Promise.all(waits);
			}
			const results = found.map(managedTaskResult);
			if (missing.length > 0) return { content: jsonContent({ mode: params.mode, results, task_not_found: missing }) };
			return { content: jsonContent({ mode: params.mode, results }) };
		},
	});

	if (bashEnabled || evalVersion === "v2") pi.registerTool({
		name: "kill_task",
		label: "kill_task",
		description: "Terminate a running background Bash or Eval v2 task by task ID.",
		parameters: Type.Object({ task_id: Type.String({ minLength: 1 }) }),
		async execute(_toolCallId, params) {
			const managed = findManagedTask(params.task_id.trim());
			if (!managed) return { content: jsonContent({ task_not_found: params.task_id }) };
			if (managed.task.completed) return { content: jsonContent({ task_id: managed.task.taskId, outcome: "already_exited" }) };
			if (managed.kind === "bash") {
				managed.task.explicitlyKilled = true;
				managed.task.signal = "killed";
				killProcessTree(managed.task);
			} else {
				killEvalTask(managed.task);
			}
			return { content: jsonContent({ task_id: managed.task.taskId, outcome: "killed" }) };
		},
	});

	pi.on("session_shutdown", () => {
		evalForegroundShutdown.abort(new Error("session_shutdown"));
		evalMcp?.publish({ nativeType: "runtime.changed", native: { phase: "session_shutdown" } });
		evalMcpGeneration++;
		void evalMcp?.close();
		control.close();
		evalToolBridge?.dispose();
		for (const kernel of Object.values(evalKernels)) kernel.close();
		for (const task of tasks.values()) {
			if (task.completed) continue;
			if (task.autoBackgroundHandle) clearTimeout(task.autoBackgroundHandle);
			task.explicitlyKilled = true;
			task.signal = ORPHANED_SIGNAL;
			killProcessTree(task);
		}
		for (const task of evalTasks.values()) {
			if (!task.completed) killEvalTask(task);
		}
	});
}
