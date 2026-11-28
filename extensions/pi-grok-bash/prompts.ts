import type { EvalV2LanguageSelection, EvalVersion } from "./eval.ts";

export type ToolPromptBundle = {
	description: string;
	promptSnippet: string;
	promptGuidelines: string[];
};

export type EvalPromptBundle = ToolPromptBundle & {
	codeDescription: string;
};

const EVAL_COMMON_DESCRIPTION =
	"Prefer eval over bash for calculations, JSON/text/data parsing or transformation, quick experiments, and multi-step logic. ";
const EVAL_BASH_BOUNDARY =
	"Use bash instead for shell-native filesystem, process, git, build, package-manager, or pipeline commands. ";

const EVAL_V1_PROMPTS: EvalPromptBundle = {
	codeDescription: "Code to run verbatim in the selected persistent Eval v1 kernel. Top-level await is supported.",
	description:
		"Run a small, stateful Python or Node.js JavaScript computation in a persistent per-language Eval v1 kernel. " +
		EVAL_COMMON_DESCRIPTION +
		"Work incrementally: set up once, then inspect/transform/test in later cells; after an error, fix and rerun only the failing step. " +
		EVAL_BASH_BOUNDARY +
		"State survives across calls until reset, timeout, abort, process failure, cwd change, or session shutdown.",
	promptSnippet: "Prefer for calculations, parsing/data transforms, quick experiments, and stateful multi-step Python/JavaScript; reuse prior cells.",
	promptGuidelines: [
		"Prefer eval over bash for non-shell computation: calculations, parsing or transforming JSON/text/data, collection analysis, quick algorithms/experiments, and multi-step Python/JavaScript that benefits from persistent state.",
		"Use eval incrementally: import/setup once, then reuse prior variables and functions in later cells. After an error, fix only the failing step; reset only when state is stale or the kernel must restart.",
		"Do not use bash with python -c, node -e, heredocs, or temporary scripts for ordinary computation that eval can perform; reserve bash for shell-native filesystem/process/git/build/package/pipeline work.",
	],
};

// Eval v2 keeps its usage contract in a bundled skill so the always-on tool
// description only routes the model instead of restating the whole API.
const EVAL_V2_SKILL_NAME = "eval-bridge";
const EVAL_V2_SKILL_POINTER =
	`Read the \`${EVAL_V2_SKILL_NAME}\` skill before the first v2 cell: it owns the host-call, store/load, parallel/pipeline, agent, completion, background-task, and display contract.`;

function evalV2LanguageLabel(selection: EvalV2LanguageSelection) {
	if (selection === "js") return "JavaScript";
	if (selection === "py") return "Python";
	return "Python or JavaScript";
}

function buildEvalV2Prompts(completionAvailable: boolean, selection: EvalV2LanguageSelection): EvalPromptBundle {
	const languageLabel = evalV2LanguageLabel(selection);
	const completionHelper = completionAvailable ? ", plus completion" : "";
	const promptGuidelines = [
		`Prefer eval over bash for non-shell computation: calculations, parsing or transforming JSON/text/data, collection analysis, quick algorithms/experiments, and multi-step ${languageLabel}, because intermediate values stay in the kernel while only what you print reaches the transcript. Cells do not inherit prior cell-local bindings and keep only explicit store/load state.`,
		EVAL_V2_SKILL_POINTER,
		`Do not use bash with inline interpreters, heredocs, or temporary scripts for ordinary ${languageLabel} computation that eval can perform; reserve bash for shell-native filesystem/process/git/build/package/pipeline work.`,
	];

	return {
		codeDescription:
			`Code to run verbatim in an isolated Eval Bridge v2 ${languageLabel} cell. Top-level await is supported; cross-cell data persistence is explicit through store/load; host helpers include tool/tools, skills, parallel, pipeline, and agent${completionHelper}.`,
		description:
			`Run a ${languageLabel} computation in Eval Bridge v2 with an isolated lexical scope per cell. ` +
			EVAL_COMMON_DESCRIPTION +
			EVAL_BASH_BOUNDARY +
			EVAL_V2_SKILL_POINTER,
		promptSnippet:
			`Eval Bridge v2: isolated ${languageLabel} cells with explicit store/load persistence; read the \`${EVAL_V2_SKILL_NAME}\` skill for the host-call, concurrency, and background-task contract.`,
		promptGuidelines,
	};
}

export function buildEvalPrompts(
	evalVersion: EvalVersion,
	completionAvailable: boolean,
	evalV2Language: EvalV2LanguageSelection = "js",
): EvalPromptBundle {
	if (evalVersion === "v1") return EVAL_V1_PROMPTS;
	return buildEvalV2Prompts(completionAvailable, evalV2Language);
}

const BASH_TASK_NAME_DESCRIPTION =
	"Always set task_name: a short human-readable UI title (3–8 words) in the user's language " +
	"(match the language of their messages). Required for every call — foreground and background. " +
	"This is what the terminal UI shows instead of the raw shell, especially for long/complex commands. " +
	"Never annotate command with # comments — put the label in task_name only.";
const BASH_BACKGROUND_WAIT_GUIDELINE =
	"A long-running foreground Bash call may be automatically backgrounded and return a task_id. When wait_tasks/get_task_output returns a running task at the configured max-wait cap, continue the agent loop and call it again if the result is still needed.";

const BASH_ENV_GUIDELINE =
	"Project .env values appear as $ENV_<KEY>. Keys set with bash_env_tool are injected verbatim ($KEY, no prefix) " +
	"and persist across Bash calls; bash_env_tool cannot change .env entries.";

export function buildBashPrompts(
	evalVersion: EvalVersion,
	nativeDescription: string,
	nativeGuidelines: readonly string[] = [],
	evalV2Language: EvalV2LanguageSelection = "js",
): ToolPromptBundle {
	let evalPreference =
		"Use bash for shell-native filesystem/process/git/build/package/pipeline work; prefer eval for Python/JavaScript calculations, parsing, data transforms, and stateful experiments. ";
	let promptSnippet =
		"Run shell-native commands; prefer eval for Python/JavaScript computation. Always pass task_name in user's language.";
	let evalGuideline =
		"Use bash for shell-native filesystem/process/git/build/package/pipeline work. Prefer eval for Python/JavaScript calculations, parsing/data transforms, quick experiments, or stateful multi-step computation.";

	if (evalVersion === "v2") {
		const languageLabel = evalV2LanguageLabel(evalV2Language);
		evalPreference =
			`Use bash for shell-native filesystem/process/git/build/package/pipeline work; prefer eval for ${languageLabel} calculations, parsing, data transforms, and multi-step work with explicit store/load persistence. `;
		promptSnippet =
			`Run shell-native commands; prefer eval for ${languageLabel} computation. Always pass task_name in user's language.`;
		evalGuideline =
			`Use bash for shell-native filesystem/process/git/build/package/pipeline work. Prefer eval for ${languageLabel} calculations, parsing/data transforms, quick experiments, or multi-step computation with explicit store/load persistence.`;
	}

	return {
		description: `${nativeDescription} ${evalPreference}${BASH_TASK_NAME_DESCRIPTION}`,
		promptSnippet,
		promptGuidelines: [...nativeGuidelines, evalGuideline, BASH_BACKGROUND_WAIT_GUIDELINE, BASH_ENV_GUIDELINE],
	};
}
