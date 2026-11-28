---
name: eval-bridge
description: "Eval Bridge v2 script contract. Read before the first `eval` cell: awaited host-tool calls, tool/skills discovery (tool, tools.*, ALL_TOOLS, searchTools), store/load persistence, parallel/pipeline, agent, completion, display, and background task management."
---

# Eval Bridge v2

`eval` runs Python or JavaScript in a per-language kernel. Every cell gets a fresh lexical scope, so nothing crosses cells except explicit `store()` data.

The reason to prefer it over `bash` is cost: intermediate values and tool results stay inside the kernel, and only what you print reaches the transcript. A `bash` pipeline that greps, filters, and summarizes N results pays for all N in context every later turn; the equivalent cell pays for the summary only.

## When not to use eval

- Shell-native work: filesystem, process, git, build, package managers, and pipeline commands. Use `bash`.
- Anything that needs a real shell environment, a long-running process, or interactive control (`tmux`, servers, watchers). Use `bash`.
- A single tool call with no loop, filter, or aggregation around it. Call that tool directly: a cell around it adds a code round trip and renders as an Eval cell instead of that tool's own card, for no saving.
- Work that needs its own conversation or a long independent task. Use `spawn_subagent`/team tools; `agent()` below is only a blocking leaf.

## Cell contract

- Top-level `await` is supported in both languages.
- `store(key, value)` / `load(key)` move JSON-serializable state between cells. Persist only what later cells need; state is lost on `reset`, timeout, abort, kernel failure, cwd change, background promotion, or session shutdown.
- `reset: true` destroys the kernel (and its stored state) before the cell runs.
- `timeout` is in seconds, defaults to 300, and `0` disables it.
- `title` is the transcript label; set it the way `bash` takes `task_name`.
- `is_background: true` returns `{task_id, status, output_file}` immediately. Drive it with `get_task_output`, `wait_tasks`, and `kill_task`. A long foreground cell can be promoted to a background task automatically and then returns a `task_id` instead of the result.

## Host calls

- `await tool.<name>(args)` invokes an active session tool; `await tool["mcp__server__tool"](args)` invokes an MCP tool. Always await: an unawaited promise loses its result and its error.
- Discover tools with `tools.list()`, `tools.search(regex, { limit, namespace })`, `tools.describe(name)`, `tools.namespaces()`, and `tools.describeNamespace(name)`, or with the Codemode-compatible globals `ALL_TOOLS`, `searchTools(query, { limit, namespace })`, `describeTool(name)`, and `describeNamespace(name)`.
- Metadata lives on the tool: `tool.<name>.schema` and `tool.<name>.description`. Enumerate with `Object.keys(tool)` in JavaScript or `tool.keys()` in Python.
- Skills: `skills.list()`, `skills.search()`, `skills.describe()`, then `await skills.read(name)` to read one admitted skill file instead of guessing its content.
- `eval`, `codemode`, and `tool_search` are rejected inside a cell. Each of them dispatches work back into the orchestrator that is already running this cell, so the bridge refuses the re-entry instead of nesting two dispatch layers; compose with `parallel`/`pipeline`/`agent` instead.

## Concurrency and sub-work

- `parallel` runs independent work concurrently and rejects as soon as one item rejects. JavaScript takes an array of thunks (`parallel([() => a(), () => b()])`); Python takes awaitables or zero-argument callables (`await parallel([a(), b()])`).
- `pipeline(items, ...stages)` applies every stage to every item and returns the last stage's outputs; each stage fans out through `parallel`.
- `agent(prompt, options)` is a blocking leaf wrapper over the active `spawn_subagent` tool. It requires `spawn_subagent` in the current loadout, and `background: true` is rejected, so use `parallel([() => agent(...), ...])` for concurrent leaves.
- `completion(prompt, options)` is a one-shot model call with no session history and no tools, available only when the `code` description mentions it. Use it for cheap classification, extraction, and synthesis.

## Output

- Print or `console.log` only what the next step needs. The cell's last expression is its return value.
- `display(imageBlock)` forwards an image block (`{ type: "image", data, mimeType }`, for example from `tool.read`) to the model as vision content, like the native `read` tool. Never print base64 image data as text.
