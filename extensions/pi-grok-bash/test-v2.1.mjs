import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { homedir, tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const require = createRequire(import.meta.url);
const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const esbuild = require(join(repoRoot, "pi-main/node_modules/esbuild"));
const sleep = (ms) => new Promise((resolvePromise) => setTimeout(resolvePromise, ms));

function success(text) {
  return {
    content: [{ type: "text", text }],
    details: {},
    isError: false,
  };
}

async function buildExtension() {
  const tempDir = await mkdtemp(join(tmpdir(), "pi-grok-eval-v21-"));
  const outfile = join(tempDir, "pi-grok-bash.mjs");
  const previousPackageDir = process.env.PI_PACKAGE_DIR;
  process.env.PI_PACKAGE_DIR = join(repoRoot, "pi-main/packages/coding-agent");
  await esbuild.build({
    entryPoints: [join(repoRoot, "extensions/pi-grok-bash/index.ts")],
    bundle: true,
    outfile,
    platform: "node",
    format: "esm",
    target: "node22",
    banner: {
      js: 'import { createRequire as __createRequire } from "node:module"; const require = __createRequire(import.meta.url);',
    },
    nodePaths: [
      join(homedir(), ".pi/agent/npm/node_modules"),
      join(repoRoot, "pi-main/node_modules"),
    ],
    logLevel: "silent",
  });
  const loaded = await import(`${pathToFileURL(outfile).href}?v=${Date.now()}`);
  return { register: loaded.default, EvalSessionToolBridge: loaded.EvalSessionToolBridge, tempDir, previousPackageDir };
}

async function createHarness(register, version, options = {}) {
  const registeredTools = new Map();
  const handlers = new Map();
  const previousVersion = process.env.PI_GROK_EVAL_VERSION;
  const previousEvalV2Language = process.env.PI_GROK_EVAL_V2_LANGUAGE;
  const previousBash = process.env.PI_GROK_BASH;
  const previousBuiltinTools = process.env.PI_GROK_BUILTIN_TOOLS;
  const previousExcludedTools = process.env.PI_GROK_EXCLUDE_TOOLS;
  const previousControlMeta = process.env.PI_GROK_BASH_CONTROL_META;
  const previousEvalV2Only = process.env.PI_GROK_EVAL_V2_ONLY;
  const previousBashMaxWaitMins = process.env.PI_GROK_BASH_MAX_WAIT_MINS;
  process.env.PI_GROK_EVAL_VERSION = version;
  if (options.evalV2Language === undefined) delete process.env.PI_GROK_EVAL_V2_LANGUAGE;
  else process.env.PI_GROK_EVAL_V2_LANGUAGE = options.evalV2Language;
  process.env.PI_GROK_BASH = options.bashEnabled === false ? "0" : "1";
  if (options.builtinTools === undefined) delete process.env.PI_GROK_BUILTIN_TOOLS;
  else process.env.PI_GROK_BUILTIN_TOOLS = options.builtinTools;
  if (options.excludedTools === undefined) delete process.env.PI_GROK_EXCLUDE_TOOLS;
  else process.env.PI_GROK_EXCLUDE_TOOLS = options.excludedTools;
  delete process.env.PI_GROK_BASH_CONTROL_META;
  if (options.evalV2Only === true) process.env.PI_GROK_EVAL_V2_ONLY = "1";
  else delete process.env.PI_GROK_EVAL_V2_ONLY;
  if (options.bashMaxWaitMins === undefined) delete process.env.PI_GROK_BASH_MAX_WAIT_MINS;
  else process.env.PI_GROK_BASH_MAX_WAIT_MINS = String(options.bashMaxWaitMins);

  let activeToolNames = (options.activeToolNames ?? options.toolInfo?.map((tool) => tool.name) ?? []).slice();
  const customMessages = [];
  const pi = {
    events: { emit() {} },
    sendMessage(message, options) {
      customMessages.push({ message, options });
    },
    on(event, handler) {
      const existing = handlers.get(event) ?? [];
      existing.push(handler);
      handlers.set(event, existing);
    },
    registerTool(definition) {
      registeredTools.set(definition.name, definition);
    },
    getActiveTools() {
      return activeToolNames;
    },
    setActiveTools(toolNames) {
      activeToolNames = [...toolNames];
    },
    getAllTools() {
      return options.toolInfo ?? [];
    },
    invokeTool(toolName, args, signal) {
      if (!options.invokeTool) throw new Error(`Unexpected invokeTool(${toolName})`);
      return options.invokeTool(toolName, args, signal);
    },
    complete(prompt, completionOptions, signal) {
      if (!options.complete) throw new Error(`Unexpected completion(${prompt})`);
      return options.complete(prompt, completionOptions, signal);
    },
  };

  await register(pi);
  const evalTool = registeredTools.get("eval");
  assert(evalTool, "eval tool must be registered");

  return {
    evalTool,
    registeredTools,
    getActiveTools() {
      return [...activeToolNames];
    },
    customMessages,
    async run(params, signal) {
      return evalTool.execute(
        `test-${Math.random().toString(16).slice(2)}`,
        params,
        signal,
        undefined,
        { cwd: repoRoot },
      );
    },
    async emit(event, payload) {
      const results = [];
      for (const handler of handlers.get(event) ?? []) results.push(await handler(payload));
      return results;
    },
    async close() {
      for (const handler of handlers.get("session_shutdown") ?? []) await handler();
      if (previousVersion === undefined) delete process.env.PI_GROK_EVAL_VERSION;
      else process.env.PI_GROK_EVAL_VERSION = previousVersion;
      if (previousEvalV2Language === undefined) delete process.env.PI_GROK_EVAL_V2_LANGUAGE;
      else process.env.PI_GROK_EVAL_V2_LANGUAGE = previousEvalV2Language;
      if (previousBash === undefined) delete process.env.PI_GROK_BASH;
      else process.env.PI_GROK_BASH = previousBash;
      if (previousBuiltinTools === undefined) delete process.env.PI_GROK_BUILTIN_TOOLS;
      else process.env.PI_GROK_BUILTIN_TOOLS = previousBuiltinTools;
      if (previousExcludedTools === undefined) delete process.env.PI_GROK_EXCLUDE_TOOLS;
      else process.env.PI_GROK_EXCLUDE_TOOLS = previousExcludedTools;
      if (previousControlMeta === undefined) delete process.env.PI_GROK_BASH_CONTROL_META;
      else process.env.PI_GROK_BASH_CONTROL_META = previousControlMeta;
      if (previousEvalV2Only === undefined) delete process.env.PI_GROK_EVAL_V2_ONLY;
      else process.env.PI_GROK_EVAL_V2_ONLY = previousEvalV2Only;
      if (previousBashMaxWaitMins === undefined) delete process.env.PI_GROK_BASH_MAX_WAIT_MINS;
      else process.env.PI_GROK_BASH_MAX_WAIT_MINS = previousBashMaxWaitMins;
    },
  };
}

const { register, EvalSessionToolBridge, tempDir, previousPackageDir } = await buildExtension();
try {
  const v1 = await createHarness(register, "v1");
  try {
    assert.equal(Object.hasOwn(v1.evalTool.parameters?.properties ?? {}, "is_background"), false);
    assert.match(v1.evalTool.description, /persistent per-language Eval v1 kernel/);
    assert.match(v1.evalTool.promptSnippet, /reuse prior cells/);
    assert.match(v1.evalTool.promptGuidelines.join("\n"), /reuse prior variables and functions/);
    const js = await v1.run({ language: "js", code: "40 + 2", timeout: 2 });
    const py = await v1.run({ language: "py", code: "40 + 2", timeout: 2 });
    assert.match(js.content[0].text, /42/);
    assert.match(py.content[0].text, /42/);
    console.log("PASS 1  Eval v1 keeps JavaScript/Python foreground behavior and exposes no background job parameter");
  } finally {
    await v1.close();
  }

  const state = {
    hangStarts: 0,
    hangAborts: 0,
    parallelRunning: 0,
    parallelMax: 0,
    delayedAbortRunning: 0,
    delayedAbortMax: 0,
    trace: [],
    spawnCalls: [],
    agentRunning: 0,
    agentMax: 0,
  };
  const toolInfo = [
    {
      name: "json_tool",
      description: "Return a JSON test payload",
      parameters: {
        type: "object",
        properties: { input: { type: "string", description: "Optional probe input" } },
      },
      promptGuidelines: ["Use json_tool for bridge metadata tests."],
      sourceInfo: { path: "/test/json-tool.ts", kind: "extension" },
      executionMode: "parallel",
    },
    { name: "hang", executionMode: "parallel" },
    { name: "parallel_probe", executionMode: "parallel" },
    { name: "delayed_abort_probe", executionMode: "parallel" },
    { name: "sequential_probe" },
    { name: "spawn_subagent", executionMode: "parallel" },
  ];

  const v2 = await createHarness(register, "v2", {
    toolInfo,
    async complete(prompt, _options, signal) {
      if (signal?.aborted) throw signal.reason;
      await sleep(5);
      return { text: `completion:${prompt}`, stopReason: "stop", usage: {} };
    },
    async invokeTool(toolName, args, signal) {
      if (toolName === "json_tool") return success('{"x":1}');
      if (toolName === "hang") {
        state.hangStarts += 1;
        return new Promise((_resolve, reject) => {
          const abort = () => {
            state.hangAborts += 1;
            reject(signal?.reason instanceof Error ? signal.reason : new Error("host aborted"));
          };
          if (signal?.aborted) abort();
          else signal?.addEventListener("abort", abort, { once: true });
        });
      }
      if (toolName === "delayed_abort_probe") {
        state.delayedAbortRunning += 1;
        state.delayedAbortMax = Math.max(state.delayedAbortMax, state.delayedAbortRunning);
        try {
          await sleep(Number(args.ms ?? 80));
          return success(String(args.name));
        } finally {
          state.delayedAbortRunning -= 1;
        }
      }
      if (toolName === "parallel_probe" || toolName === "sequential_probe") {
        const name = String(args.name);
        const ms = Number(args.ms ?? 10);
        if (toolName === "parallel_probe") {
          state.parallelRunning += 1;
          state.parallelMax = Math.max(state.parallelMax, state.parallelRunning);
        }
        state.trace.push(`${name}:start`);
        try {
          await sleep(ms);
          if (signal?.aborted) throw signal.reason;
          return success(name);
        } finally {
          state.trace.push(`${name}:end`);
          if (toolName === "parallel_probe") state.parallelRunning -= 1;
        }
      }
      if (toolName === "spawn_subagent") {
        state.spawnCalls.push({ ...args });
        state.agentRunning += 1;
        state.agentMax = Math.max(state.agentMax, state.agentRunning);
        try {
          await sleep(20);
          if (signal?.aborted) throw signal.reason;
          return success(`agent:${args.prompt}`);
        } finally {
          state.agentRunning -= 1;
        }
      }
      throw new Error(`Unexpected tool ${toolName}`);
    },
  });

  try {
    const languageSchema = v2.evalTool.parameters?.properties?.language;
    assert.deepEqual(languageSchema?.enum, ["js"]);
    assert.equal(Object.hasOwn(v2.evalTool.parameters?.properties ?? {}, "is_background"), true);
    assert.match(v2.evalTool.parameters?.properties?.code?.description ?? "", /isolated Eval Bridge v2 JavaScript cell/);
    assert.match(v2.evalTool.description, /isolated lexical scope per cell/);
    assert.match(v2.evalTool.promptSnippet, /explicit store\/load persistence/);
    assert.doesNotMatch(v2.evalTool.promptSnippet, /reuse prior cells/);
    assert.match(v2.evalTool.promptGuidelines.join("\n"), /Read the `eval-bridge` skill/);
    assert.match(v2.evalTool.promptGuidelines.join("\n"), /intermediate values stay in the kernel/);
    assert.doesNotMatch(v2.evalTool.promptGuidelines.join("\n"), /completion\(prompt, options\)/);
    assert.doesNotMatch(v2.evalTool.description, /tools\.list\(\)/);
    const discovered = await v2.emit("resources_discover", {});
    const evalSkillPath = discovered.find((entry) => entry?.skillPaths)?.skillPaths[0];
    assert.ok(
      evalSkillPath?.endsWith("/skills/eval-bridge/SKILL.md"),
      `resources_discover must expose the eval-bridge skill, got ${evalSkillPath}`,
    );
    const skill = await readFile(join(repoRoot, "extensions/pi-grok-bash/skills/eval-bridge/SKILL.md"), "utf8");
    for (const phrase of [
      "name: eval-bridge",
      "## When not to use eval",
      "re-entry",
      "store(key, value)",
      "parallel([",
      "pipeline(items",
      "agent(prompt, options)",
      "completion(prompt, options)",
      "is_background: true",
    ]) {
      assert.ok(skill.includes(phrase), `eval skill must document ${phrase}`);
    }
    console.log("PASS 2a Eval v2 prompt bundle routes to the bundled eval-bridge skill");
    await assert.rejects(
      v2.run({ language: "py", code: "1 + 1", timeout: 1 }),
      /does not support language "py"/,
    );
    console.log("PASS 2  Eval v2 schema/runtime are JavaScript-only");

    const isolatedA = await v2.run({
      language: "js",
      code: "const reused = 40; await Promise.resolve(); reused + 2",
      timeout: 1,
    });
    const isolatedB = await v2.run({
      language: "js",
      code: "const reused = 20; await Promise.resolve(); reused + 22",
      timeout: 1,
    });
    assert.match(isolatedA.content[0].text, /42/);
    assert.match(isolatedB.content[0].text, /42/);
    await v2.run({
      language: "js",
      code: 'store("shared", { answer: 42, nested: { ok: true } })',
      timeout: 1,
    });
    const stored = await v2.run({
      language: "js",
      code: 'const reused = load("shared"); reused.answer + Number(reused.nested.ok === true) - 1',
      timeout: 1,
    });
    assert.match(stored.content[0].text, /42/);
    console.log("PASS 2b Eval v2 isolates lexical bindings per cell and persists only explicit store/load state");

    const envelope = await v2.run({
      language: "js",
      code: 'const r = await tool.json_tool({}); console.log(JSON.stringify({hasData:Object.hasOwn(r,"data"),keys:Object.keys(r).sort(),text:r.text}));',
      timeout: 2,
    });
    assert.match(envelope.content[0].text, /"hasData":false/);
    assert.match(envelope.content[0].text, /"keys":\["content","text"\]/);
    assert.match(envelope.content[0].text, /\\"x\\":1/);
    console.log("PASS 3  Host tool envelope is exactly {text, content}");

    const discovery = await v2.run({
      language: "js",
      code: `const names = Object.keys(tool);
const listed = tools.list();
const described = tools.describe("json_tool");
console.log(JSON.stringify({
  hasJson: names.includes("json_tool"),
  hasEval: names.includes("eval"),
  listedJson: listed.some(item => item.name === "json_tool"),
  searchJson: tools.search("json").map(item => item.name),
  description: tool.json_tool.description,
  schemaType: tool.json_tool.schema?.type,
  schemaMatches: JSON.stringify(tool.json_tool.schema) === JSON.stringify(described?.schema),
  sourcePath: tool.json_tool.meta?.source?.path,
}));`,
      timeout: 2,
    });
    assert.match(discovery.content[0].text, /"hasJson":true/);
    assert.match(discovery.content[0].text, /"hasEval":false/);
    assert.match(discovery.content[0].text, /"listedJson":true/);
    assert.match(discovery.content[0].text, /"searchJson":\["json_tool"\]/);
    assert.match(discovery.content[0].text, /"description":"Return a JSON test payload"/);
    assert.match(discovery.content[0].text, /"schemaType":"object"/);
    assert.match(discovery.content[0].text, /"schemaMatches":true/);
    assert.match(discovery.content[0].text, /"sourcePath":"\/test\/json-tool.ts"/);
    console.log("PASS 4  Eval v2 exposes enumerable active-tool discovery and real schema metadata");

    const describedBare = await v2.run({
      language: "js",
      code: 'tools.describe("json_tool")',
      timeout: 2,
    });
    assert.match(describedBare.content[0].text, /properties:/);
    assert.match(describedBare.content[0].text, /input:/);
    assert.doesNotMatch(describedBare.content[0].text, /\[Object\]/);
    console.log("PASS 4a bare tools.describe() deeply renders nested schema metadata without [Object]");

    const skillPath = join(tempDir, "eval-search-skill.md");
    await writeFile(skillPath, "# Eval Search Skill\n\ntrusted skill body\n", "utf8");
    await v2.emit("before_agent_start", {
      systemPromptOptions: {
        skills: [
          {
            name: "eval-search-skill",
            description: "A trusted searchable Eval skill",
            filePath: skillPath,
            sourceInfo: { path: skillPath, kind: "project" },
            disableModelInvocation: false,
          },
          {
            name: "hidden-skill",
            description: "Must stay hidden from model invocation",
            filePath: join(tempDir, "hidden-skill.md"),
            sourceInfo: { path: join(tempDir, "hidden-skill.md"), kind: "project" },
            disableModelInvocation: true,
          },
        ],
      },
    });
    const skillDiscovery = await v2.run({
      language: "js",
      code: `const listedSkills = skills.list();
const describedSkill = skills.describe("eval-search-skill");
const searchedSkills = skills.search("searchable");
const skillBody = await skills.read("eval-search-skill");
let hiddenError = "";
try { await skills.read("hidden-skill"); } catch (error) { hiddenError = String(error.message || error); }
console.log(JSON.stringify({
  names: listedSkills.map(item => item.name),
  describedName: describedSkill?.name,
  searchedNames: searchedSkills.map(item => item.name),
  body: skillBody,
  hiddenDescription: skills.describe("hidden-skill"),
  hiddenError,
}));`,
      timeout: 2,
    });
    assert.match(skillDiscovery.content[0].text, /"names":\["eval-search-skill"\]/);
    assert.match(skillDiscovery.content[0].text, /"describedName":"eval-search-skill"/);
    assert.match(skillDiscovery.content[0].text, /"searchedNames":\["eval-search-skill"\]/);
    assert.match(skillDiscovery.content[0].text, /trusted skill body/);
    assert.match(skillDiscovery.content[0].text, /"hiddenDescription":null/);
    assert.match(skillDiscovery.content[0].text, /Skill \\"hidden-skill\\" is not available in this session/);
    console.log("PASS 4b Eval v2 discovers/searches/reads only Pi-loaded model-invokable skills");

    const timeoutAbortBefore = state.hangAborts;
    const timeoutStarted = Date.now();
    await assert.rejects(
      v2.run({ language: "js", code: "await tool.hang({})", timeout: 0.05 }),
      /timed out after 0\.05 seconds/,
    );
    const timeoutElapsed = Date.now() - timeoutStarted;
    await sleep(10);
    assert(state.hangAborts > timeoutAbortBefore, "hung host call must observe timeout abort");
    assert(timeoutElapsed < 500, `wall timeout took ${timeoutElapsed}ms`);
    const afterTimeout = await v2.run({ language: "js", code: "20 + 22", timeout: 1 });
    assert.match(afterTimeout.content[0].text, /42/);
    console.log(`PASS 5  Absolute wall timeout aborts host work (${timeoutElapsed}ms) and kernel restarts`);

    const outerAbortBefore = state.hangAborts;
    const outer = new AbortController();
    const outerRun = v2.run({ language: "js", code: "await tool.hang({})", timeout: 0 }, outer.signal);
    setTimeout(() => outer.abort(new Error("outer-stop")), 40);
    await assert.rejects(outerRun, /aborted; eval kernel reset/);
    await sleep(10);
    assert(state.hangAborts > outerAbortBefore, "host call must observe outer abort");
    console.log("PASS 6  Outer abort propagates through the run-scoped signal");

    state.parallelMax = 0;
    state.parallelRunning = 0;
    state.trace.length = 0;
    await v2.run({
      language: "js",
      code: `await parallel([${Array.from({ length: 6 }, (_, i) => `() => tool.parallel_probe({name:"cap${i}",ms:35})`).join(",")}])`,
      timeout: 2,
    });
    assert.equal(state.parallelMax, 4);
    console.log("PASS 7  Parallel host calls obey fixed cap=4");

    state.delayedAbortRunning = 0;
    state.delayedAbortMax = 0;
    const delayedAbort = new AbortController();
    const delayedAbortRun = v2.run({
      language: "js",
      code: `await parallel([${Array.from({ length: 4 }, (_, i) => `() => tool.delayed_abort_probe({name:\"old${i}\",ms:120})`).join(",")}])`,
      timeout: 0,
    }, delayedAbort.signal);
    await sleep(20);
    delayedAbort.abort(new Error("delayed-abort"));
    await assert.rejects(delayedAbortRun, /aborted; eval kernel reset/);
    const nextAfterAbort = v2.run({
      language: "js",
      code: 'await tool.delayed_abort_probe({name:"new",ms:5})',
      timeout: 1,
    });
    await nextAfterAbort;
    assert.equal(state.delayedAbortMax, 4, "aborted host work must retain gate slots until the underlying work settles");
    console.log("PASS 7b Abort settles the caller without releasing live host-call slots early");

    state.parallelMax = 0;
    state.parallelRunning = 0;
    state.trace.length = 0;
    await v2.run({
      language: "js",
      code: 'await parallel([() => tool.parallel_probe({name:"p1",ms:35}), () => tool.parallel_probe({name:"p2",ms:25}), () => tool.sequential_probe({name:"s3",ms:5}), () => tool.parallel_probe({name:"p4",ms:5})])',
      timeout: 2,
    });
    const at = Object.fromEntries(state.trace.map((event, index) => [event, index]));
    assert(at["s3:start"] > at["p1:end"] && at["s3:start"] > at["p2:end"]);
    assert(at["p4:start"] > at["s3:end"]);
    console.log(`PASS 8  Undefined executionMode fails closed sequential and forms FIFO barrier: ${state.trace.join(" -> ")}`);

    const orphanStartBefore = state.hangStarts;
    const orphanAbortBefore = state.hangAborts;
    const orphanResult = await v2.run({
      language: "js",
      code: 'tool.hang({}); "cell-finished"',
      timeout: 1,
    });
    assert.match(orphanResult.content[0].text, /cell-finished/);
    await sleep(20);
    const orphanStarts = state.hangStarts - orphanStartBefore;
    const orphanAborts = state.hangAborts - orphanAbortBefore;
    assert(orphanStarts === 0 || orphanAborts === orphanStarts, "cell settle must cancel queued host work or abort every started orphan");
    const afterOrphan = await v2.run({ language: "js", code: "6 * 7", timeout: 1 });
    assert.match(afterOrphan.content[0].text, /42/);
    console.log("PASS 9  Cell settlement aborts orphan host work without poisoning the next cell");

    await assert.rejects(
      v2.run({ language: "js", code: 'await agent("background", {background:true, model:"demo"})', timeout: 1 }),
      /agent\(\) is blocking/,
    );

    await v2.run({ language: "js", code: 'await agent("foreground", {background:false, model:"demo"})', timeout: 1 });
    const foregroundArgs = state.spawnCalls.at(-1);
    assert(foregroundArgs);
    assert.equal(Object.hasOwn(foregroundArgs, "background"), false);
    assert.equal(foregroundArgs.model, "demo");

    state.agentMax = 0;
    await v2.run({
      language: "js",
      code: 'await parallel([() => agent("a"), () => agent("b")])',
      timeout: 2,
    });
    assert.equal(state.agentMax, 2);
    console.log("PASS 10 agent() rejects background handles and remains parallelizable as a blocking leaf");

    const completion = await v2.run({
      language: "js",
      code: 'const r = await completion("probe"); console.log(r.text);',
      timeout: 1,
    });
    assert.match(completion.content[0].text, /completion:probe/);
    console.log("PASS 11 completion() remains a one-shot parallel-safe host leaf");

    const bashTool = v2.registeredTools.get("bash");
    const bashWaitTool = v2.registeredTools.get("wait_tasks");
    const bashOutputTool = v2.registeredTools.get("get_task_output");
    assert(bashTool && bashWaitTool && bashOutputTool);
    const zeroTimeoutBash = await bashTool.execute(
      "zero-timeout-bash",
      { command: "printf 'zero-timeout-ok\\n'", task_name: "zero timeout bash", timeout: 0 },
      new AbortController().signal,
      undefined,
      { cwd: repoRoot },
    );
    assert.match(zeroTimeoutBash.content[0].text, /zero-timeout-ok/);
    console.log("PASS 11a Bash timeout=0 disables the timeout instead of failing validation");

    const bashBackground = await bashTool.execute(
      "long-background-bash",
      { command: "for i in $(seq 1 3000); do printf 'x\\n'; done", task_name: "long background output", is_background: true },
      new AbortController().signal,
      undefined,
      { cwd: repoRoot },
    );
    const bashStarted = JSON.parse(bashBackground.content[0].text);
    await bashWaitTool.execute(
      "wait-long-background-bash",
      { task_ids: [bashStarted.task_id], mode: "wait_all", timeout_ms: 3000 },
      new AbortController().signal,
    );
    const bashOutputResult = await bashOutputTool.execute(
      "output-long-background-bash",
      { task_ids: [bashStarted.task_id] },
      new AbortController().signal,
    );
    const bashOutput = JSON.parse(bashOutputResult.content[0].text);
    assert.equal(bashOutput.truncated, true);
    assert.match(bashOutput.output, /Full output:/);
    const bashReturnedLines = bashOutput.output.split("\n").filter((line) => line === "x").length;
    assert(bashReturnedLines > 0 && bashReturnedLines <= 2000);
    const bashFullOutput = await readFile(bashOutput.output_file, "utf8");
    assert.equal(bashFullOutput.split("\n").filter((line) => line === "x").length, 3000);
    console.log("PASS 11b background Bash truncates model output by Pi limits while preserving full temp output");

    const killTool = v2.registeredTools.get("kill_task");
    assert(killTool);
    const cancelledBackground = await bashTool.execute(
      "cancelled-background-bash",
      { command: "sleep 30", task_name: "cancelled background", is_background: true },
      new AbortController().signal,
      undefined,
      { cwd: repoRoot },
    );
    const cancelledTask = JSON.parse(cancelledBackground.content[0].text);
    await killTool.execute(
      "kill-cancelled-background-bash",
      { task_id: cancelledTask.task_id },
      new AbortController().signal,
    );
    await bashWaitTool.execute(
      "wait-cancelled-background-bash",
      { task_ids: [cancelledTask.task_id], mode: "wait_all", timeout_ms: 3000 },
      new AbortController().signal,
    );
    assert.equal(
      v2.customMessages.filter((entry) => entry.message?.details?.taskId === cancelledTask.task_id).length,
      0,
    );
    console.log("PASS 11b.1 killed background Bash does not inject a context message");

    // During a running agent turn, completions must enter Pi's canonical
    // custom_message context at the next boundary (not its follow-up queue).
    await v2.emit("agent_start");
    const contextStatuses = [];
    const contextTasks = [];
    for (const [command, exitCode] of [["printf context-ok", 0], ["printf context-failed; exit 7", 7]]) {
      const result = await bashTool.execute(
        `context-bash-${exitCode}`,
        { command, task_name: "context injection", is_background: true },
        new AbortController().signal,
        undefined,
        { cwd: repoRoot, ui: { setStatus(key, text) { contextStatuses.push({ key, data: JSON.parse(text) }); } } },
      );
      const taskId = JSON.parse(result.content[0].text).task_id;
      contextTasks.push({ taskId, exitCode });
      await bashWaitTool.execute(
        `wait-context-bash-${exitCode}`,
        { task_ids: [taskId], mode: "wait_all", timeout_ms: 3000 },
        new AbortController().signal,
      );
    }
    assert.equal(contextStatuses.length, 2, "UI terminal updates must remain immediate while agent is busy");
    assert.equal(contextStatuses.every(({ key }) => key === "__pi_grok_bash_task__"), true);
    for (const { taskId } of contextTasks) {
      assert.equal(v2.customMessages.some(({ message }) => message?.details?.taskId === taskId), false,
        "busy completion must not enter Pi's delayed follow-up queue");
    }
    const boundaryResults = await v2.emit("turn_end", {
      entries: [{ type: "custom", customType: "previous-extension", data: {} }],
      continue: false,
      outcome: "completed",
    });
    const boundary = boundaryResults.find((result) => result?.entries?.length === 3);
    assert(boundary, "turn_end must append both completed tasks");
    assert.equal(boundary.continue, true, "continue to the next model request with injected results");
    assert.equal(boundary.entries[0].customType, "previous-extension", "preserve preceding boundary drafts");
    for (const { taskId, exitCode } of contextTasks) {
      const injected = boundary.entries.find((entry) => entry.details?.taskId === taskId);
      assert(injected, `missing context injection for ${taskId}`);
      assert.equal(injected.type, "custom_message", "custom entries alone are invisible to the model");
      assert.equal(injected.display, false);
      assert.equal(injected.details.taskSnapshot.exit_code, exitCode);
      assert.match(injected.content, exitCode === 0 ? /completed:.*context-ok/ : /failed:.*context-failed/);
    }
    const drainedBoundary = await v2.emit("agent_before_settle", {
      entries: [],
      continue: false,
      outcome: "completed",
    });
    assert.equal(drainedBoundary.every((result) => result === undefined), true, "no duplicate context injection");
    await v2.emit("agent_settled", { aborted: false });
    assert.equal(v2.customMessages.some(({ message }) => contextTasks.some(({ taskId }) => message?.details?.taskId === taskId)), false);
    console.log("PASS 11b.2 busy Bash success/failure append real model context at turn_end, preserve other drafts, no follow-up/duplicate");

    await v2.emit("agent_start");
    const killedWhileBusy = await bashTool.execute(
      "context-killed",
      { command: "sleep 30", task_name: "killed in turn", is_background: true },
      new AbortController().signal,
      undefined,
      { cwd: repoRoot },
    );
    const busyKilledId = JSON.parse(killedWhileBusy.content[0].text).task_id;
    await killTool.execute("kill-context-busy", { task_id: busyKilledId }, new AbortController().signal);
    await bashWaitTool.execute("wait-context-killed",
      { task_ids: [busyKilledId], mode: "wait_all", timeout_ms: 3000 },
      new AbortController().signal);
    const killedDrafts = await v2.emit("turn_end", { entries: [], continue: false, outcome: "completed" });
    assert.equal(killedDrafts.every((result) => result === undefined), true,
      "explicit kill must not create a second model notification");
    await v2.emit("agent_settled", { aborted: false });

    await v2.emit("agent_start");
    const abortedResult = await bashTool.execute(
      "context-aborted",
      { command: "printf abort-context", task_name: "abort context", is_background: true },
      new AbortController().signal,
      undefined,
      { cwd: repoRoot },
    );
    const abortedId = JSON.parse(abortedResult.content[0].text).task_id;
    await bashWaitTool.execute("wait-context-aborted",
      { task_ids: [abortedId], mode: "wait_all", timeout_ms: 3000 },
      new AbortController().signal);
    const abortedBoundary = (await v2.emit("turn_end", {
      entries: [], continue: false, outcome: "aborted",
    })).find((result) => result?.entries?.length === 1);
    assert.equal(abortedBoundary.entries[0].type, "custom_message");
    assert.equal(abortedBoundary.continue, false, "ESC must not restart an aborted agent turn");
    await v2.emit("agent_settled", { aborted: true });
    console.log("PASS 11b.3 aborted turns persist Bash completion context without auto-restarting");

    await v2.emit("agent_start");
    const lateIds = [];
    for (const i of [1, 2]) {
      const result = await bashTool.execute(
        `context-late-${i}`,
        { command: `printf late-context-${i}`, task_name: "late context", is_background: true },
        new AbortController().signal,
        undefined,
        { cwd: repoRoot },
      );
      const id = JSON.parse(result.content[0].text).task_id;
      lateIds.push(id);
      await bashWaitTool.execute(`wait-context-late-${i}`,
        { task_ids: [id], mode: "wait_all", timeout_ms: 3000 },
        new AbortController().signal);
    }
    // Simulate a completion that missed the final boundary of an agent run.
    await v2.emit("agent_settled", { aborted: false });
    const lateMessages = v2.customMessages.filter(({ message }) =>
      message?.details?.event === "completed_batch");
    assert.equal(lateMessages.length, 1, "late completions must share one wake");
    assert.equal(lateMessages[0].options.triggerTurn, true);
    assert.deepEqual(lateMessages[0].message.details.tasks.map((task) => task.taskId), lateIds);
    console.log("PASS 11b.4 late Bash completion batches one agent_settled wake rather than steering/stranding tasks");
  } finally {
    await v2.close();
  }

  const v2All = await createHarness(register, "v2", {
    evalV2Language: "all",
    bashEnabled: false,
    activeToolNames: ["py_echo"],
    toolInfo: [{
      name: "py_echo",
      description: "Echo a Python bridge value",
      parameters: { type: "object", properties: { value: { type: "number" } } },
      executionMode: "parallel",
    }],
    async invokeTool(toolName, args) {
      assert.equal(toolName, "py_echo");
      return success(String(Number(args.value) + 1));
    },
    async complete(prompt) {
      return { text: `py-completion:${prompt}`, stopReason: "stop", usage: {} };
    },
  });
  try {
    assert.deepEqual(v2All.evalTool.parameters?.properties?.language?.enum, ["py", "js"]);
    const pyPlain = await v2All.run({ language: "py", code: "6 * 7", timeout: 2 });
    assert.match(pyPlain.content[0].text, /42/);
    const pyTool = await v2All.run({
      language: "py",
      code: 'r = await tool.py_echo({"value": 41})\nprint(r["text"])\ntools.describe("py_echo")',
      timeout: 2,
    });
    assert.match(pyTool.content[0].text, /42/);
    assert.match(pyTool.content[0].text, /properties/);
    await v2All.run({ language: "py", code: 'store("shared", {"answer": 42})', timeout: 2 });
    const pyStored = await v2All.run({ language: "py", code: 'load("shared")["answer"]', timeout: 2 });
    assert.match(pyStored.content[0].text, /42/);
    const pyCompletion = await v2All.run({ language: "py", code: 'r = await completion("probe")\nr["text"]', timeout: 2 });
    assert.match(pyCompletion.content[0].text, /py-completion:probe/);
    const jsStillAvailable = await v2All.run({ language: "js", code: "6 * 7", timeout: 2 });
    assert.match(jsStillAvailable.content[0].text, /42/);

    const pyBackground = await v2All.run({
      language: "py",
      code: 'await asyncio.sleep(0.05)\nprint("py-background-done")',
      is_background: true,
      timeout: 2,
    });
    const pyBackgroundStarted = JSON.parse(pyBackground.content[0].text);
    const waitTool = v2All.registeredTools.get("wait_tasks");
    assert(waitTool);
    const pyWaited = await waitTool.execute(
      "wait-py-background",
      { task_ids: [pyBackgroundStarted.task_id], mode: "wait_all", timeout_ms: 2000 },
      new AbortController().signal,
    );
    assert.match(JSON.parse(pyWaited.content[0].text).results[0].output, /py-background-done/);
    console.log("PASS 4c Eval v2 all-mode runs Python + JavaScript with the same host RPC/store/task contract");
  } finally {
    await v2All.close();
  }

  const autoBackground = await createHarness(register, "v2", { bashMaxWaitMins: "0.005" });
  try {
    const bashTool = autoBackground.registeredTools.get("bash");
    const waitTool = autoBackground.registeredTools.get("wait_tasks");
    const outputTool = autoBackground.registeredTools.get("get_task_output");
    assert(bashTool && waitTool && outputTool);

    const promoted = await bashTool.execute(
      "auto-background-bash",
      { command: "sleep 2; printf 'auto-background-done\\n'", task_name: "auto background threshold" },
      new AbortController().signal,
      undefined,
      { cwd: repoRoot },
    );
    assert.equal(promoted.details.background, true);
    assert.match(promoted.details.taskId, /^bash-/);
    const promotedEnvelope = JSON.parse(promoted.content[0].text);
    assert.equal(promotedEnvelope.task_id, promoted.details.taskId);
    assert.equal(promotedEnvelope.status, "running");

    const zeroWaitStart = Date.now();
    const zeroWait = await waitTool.execute(
      "auto-background-wait-zero-snapshot",
      { task_ids: [promoted.details.taskId], mode: "wait_all", timeout_ms: 0 },
      new AbortController().signal,
    );
    assert.equal(JSON.parse(zeroWait.content[0].text).results[0].status, "running");
    assert.ok(Date.now() - zeroWaitStart < 1000, "timeout_ms=0 must return a non-blocking snapshot");

    const mixedBatch = await outputTool.execute(
      "auto-background-output-mixed-batch",
      { task_ids: [promoted.details.taskId, "bash-does-not-exist"] },
      new AbortController().signal,
    );
    const mixedBody = JSON.parse(mixedBatch.content[0].text);
    assert.equal(mixedBody.results.length, 1);
    assert.equal(mixedBody.results[0].task_id, promoted.details.taskId);
    assert.deepEqual(mixedBody.task_not_found, ["bash-does-not-exist"]);

    const outputCapped = await outputTool.execute(
      "auto-background-output-cap",
      { task_ids: [promoted.details.taskId], timeout_ms: 5000 },
      new AbortController().signal,
    );
    assert.equal(JSON.parse(outputCapped.content[0].text).status, "running");

    const waitCapped = await waitTool.execute(
      "auto-background-wait-cap",
      { task_ids: [promoted.details.taskId], mode: "wait_all", timeout_ms: 5000 },
      new AbortController().signal,
    );
    assert.equal(JSON.parse(waitCapped.content[0].text).results[0].status, "running");

    let finalStatus = "running";
    for (let attempt = 0; attempt < 6 && finalStatus === "running"; attempt += 1) {
      const waited = await waitTool.execute(
        `auto-background-rewait-${attempt}`,
        { task_ids: [promoted.details.taskId], mode: "wait_all", timeout_ms: 5000 },
        new AbortController().signal,
      );
      finalStatus = JSON.parse(waited.content[0].text).results[0].status;
    }
    assert.equal(finalStatus, "completed");
    const completed = await outputTool.execute(
      "auto-background-completed",
      { task_ids: [promoted.details.taskId] },
      new AbortController().signal,
    );
    assert.match(JSON.parse(completed.content[0].text).output, /auto-background-done/);
    console.log("PASS 11c foreground Bash auto-backgrounds once and both blocking task APIs return at the shared max-wait cap");

    const evalTool = autoBackground.registeredTools.get("eval");
    assert(evalTool);
    const promotedEval = await evalTool.execute(
      "auto-background-eval",
      { language: "js", code: 'await new Promise(resolve => setTimeout(resolve, 900)); console.log("auto-eval-done")', title: "auto background eval", timeout: 2 },
      new AbortController().signal,
      undefined,
      { cwd: repoRoot },
    );
    assert.equal(promotedEval.details.background, true);
    assert.match(promotedEval.details.taskId, /^eval-/);
    const foregroundAfterPromotion = await evalTool.execute(
      "foreground-after-auto-eval",
      { language: "js", code: "20 + 22", timeout: 1 },
      new AbortController().signal,
      undefined,
      { cwd: repoRoot },
    );
    assert.match(foregroundAfterPromotion.content[0].text, /42/);
    let evalWaitedBody;
    for (let attempt = 0; attempt < 6; attempt += 1) {
      const evalWaited = await waitTool.execute(
        `wait-auto-background-eval-${attempt}`,
        { task_ids: [promotedEval.details.taskId], mode: "wait_all", timeout_ms: 3000 },
        new AbortController().signal,
      );
      evalWaitedBody = JSON.parse(evalWaited.content[0].text).results[0];
      if (evalWaitedBody.status !== "running") break;
    }
    assert.equal(evalWaitedBody?.status, "completed");
    assert.match(evalWaitedBody.output, /auto-eval-done/);
    console.log("PASS 11d foreground Eval v2 auto-backgrounds in place and immediately frees a fresh foreground kernel");
  } finally {
    await autoBackground.close();
  }

  const evalOnly = await createHarness(register, "v2", { bashEnabled: false });
  try {
    assert.deepEqual([...evalOnly.registeredTools.keys()], ["eval", "get_task_output", "wait_tasks", "kill_task"]);
    const background = await evalOnly.run({
      language: "js",
      code: 'const until = Date.now() + 120; while (Date.now() < until) {} console.log("background-done")',
      title: "background eval probe",
      is_background: true,
      timeout: 2,
    });
    const started = JSON.parse(background.content[0].text);
    assert.match(started.task_id, /^eval-/);
    assert.equal(started.status, "running");

    const foreground = await evalOnly.run({ language: "js", code: "6 * 7", timeout: 1 });
    assert.match(foreground.content[0].text, /42/);

    const waitTool = evalOnly.registeredTools.get("wait_tasks");
    const outputTool = evalOnly.registeredTools.get("get_task_output");
    const killTool = evalOnly.registeredTools.get("kill_task");
    assert(waitTool && outputTool && killTool);
    const waited = await waitTool.execute(
      "wait-eval-task",
      { task_ids: [started.task_id], mode: "wait_all", timeout_ms: 1000 },
      new AbortController().signal,
    );
    const waitedBody = JSON.parse(waited.content[0].text);
    assert.equal(waitedBody.results[0].status, "completed");
    assert.match(waitedBody.results[0].output, /background-done/);
    assert.equal(waitedBody.results[0].kind, "eval");

    const largeEval = await evalOnly.run({
      language: "js",
      code: 'for (let i = 0; i < 3000; i++) console.log(String(i).padStart(4, "0") + ":" + "x".repeat(24)); "eval-tail"',
      title: "large eval output",
      is_background: true,
      timeout: 2,
    });
    const largeEvalStarted = JSON.parse(largeEval.content[0].text);
    await waitTool.execute(
      "wait-large-eval-task",
      { task_ids: [largeEvalStarted.task_id], mode: "wait_all", timeout_ms: 3000 },
      new AbortController().signal,
    );
    const largeEvalOutputResult = await outputTool.execute(
      "output-large-eval-task",
      { task_ids: [largeEvalStarted.task_id] },
      new AbortController().signal,
    );
    const largeEvalOutput = JSON.parse(largeEvalOutputResult.content[0].text);
    assert.equal(largeEvalOutput.truncated, true);
    assert.match(largeEvalOutput.output, /2999:/);
    assert.match(largeEvalOutput.output, /Full output:/);
    assert(Buffer.byteLength(largeEvalOutput.output, "utf8") < 60 * 1024);
    const largeEvalFullOutput = await readFile(largeEvalOutput.output_file, "utf8");
    assert.match(largeEvalFullOutput, /^0000:/);
    assert.match(largeEvalFullOutput, /2999:/);
    assert.match(largeEvalFullOutput, /eval-tail/);
    assert(Buffer.byteLength(largeEvalFullOutput, "utf8") > 80 * 1024);
    console.log("PASS 12b background Eval externalizes full output and returns only a bounded Pi-style tail");

    const longBackground = await evalOnly.run({
      language: "js",
      code: 'const until = Date.now() + 5000; while (Date.now() < until) {} console.log("should-not-finish")',
      is_background: true,
      timeout: 0,
    });
    const longStarted = JSON.parse(longBackground.content[0].text);
    const killed = await killTool.execute("kill-eval-task", { task_id: longStarted.task_id });
    assert.match(killed.content[0].text, /"outcome": "killed"/);
    await waitTool.execute(
      "wait-killed-eval-task",
      { task_ids: [longStarted.task_id], mode: "wait_all", timeout_ms: 1000 },
      new AbortController().signal,
    );
    const killedOutput = await outputTool.execute(
      "output-killed-eval-task",
      { task_ids: [longStarted.task_id] },
      new AbortController().signal,
    );
    assert.equal(JSON.parse(killedOutput.content[0].text).status, "cancelled");
    console.log("PASS 12 pi_bash=off keeps Eval v2 background task start/wait/get/kill and foreground kernel independence");
  } finally {
    await evalOnly.close();
  }

  const builtinBashOff = await createHarness(register, "v2", {
    builtinTools: "read,edit,write,eval",
  });
  try {
    assert.deepEqual([...builtinBashOff.registeredTools.keys()], ["eval", "get_task_output", "wait_tasks", "kill_task"]);
    console.log("PASS 13 builtin Bash=off suppresses enhanced Bash but keeps Eval v2 task management");
  } finally {
    await builtinBashOff.close();
  }

  const lifecycle = [];
  let fallbackActiveTools = ["notes_list", "eval"];
  const fallbackPi = {
    getActiveTools() {
      return fallbackActiveTools;
    },
    getAllTools() {
      return [{ name: "notes_list", executionMode: "parallel" }];
    },
  };
  assert.equal(Object.hasOwn(fallbackPi, "invokeTool"), false);
  const bridge = new EvalSessionToolBridge(fallbackPi);
  let observedTools = [];
  const runner = {
    getActiveTools() {
      return ["notes_list", "eval"];
    },
    getAllRegisteredTools() {
      return observedTools;
    },
    createContext() {
      return { cwd: repoRoot };
    },
    async emit(event) {
      lifecycle.push(event.type);
    },
    async emitToolCall(event) {
      lifecycle.push(event.type);
      return undefined;
    },
    async emitToolResult(event) {
      lifecycle.push(event.type);
      return undefined;
    },
  };
  const notesTool = {
    definition: {
      name: "notes_list",
      description: "test notes tool",
      parameters: { type: "object", properties: {} },
      executionMode: "parallel",
      async execute(_toolCallId, args, _signal, _onUpdate, ctx) {
        assert.equal(ctx.cwd, repoRoot);
        return success(JSON.stringify({ notes: [{ name: "probe" }], limit: args.limit }));
      },
    },
    sourceInfo: { path: "/test/pi-notes/index.ts" },
  };
  observedTools = [notesTool];
  bridge.observeRegisteredTools(observedTools, runner);
  const fallbackResult = await bridge.invoke("notes_list", { limit: 1 }, new AbortController().signal);
  assert.match(fallbackResult.content[0].text, /\"probe\"/);
  assert.deepEqual(lifecycle, [
    "tool_execution_start",
    "tool_call",
    "tool_result",
    "tool_execution_end",
  ]);
  console.log("PASS 14 Eval v2 invokes captured extension tools without ExtensionAPI.invokeTool");

  const previousBridgeEvalV2Only = process.env.PI_GROK_EVAL_V2_ONLY;
  try {
    fallbackActiveTools = ["eval"];
    delete process.env.PI_GROK_EVAL_V2_ONLY;
    await assert.rejects(
      () => bridge.invoke("notes_list", { limit: 1 }, new AbortController().signal),
      /inactive tool "notes_list"/,
    );

    process.env.PI_GROK_EVAL_V2_ONLY = "1";
    const evalUiEntries = [];
    const evalOnlyPi = {
      ...fallbackPi,
      appendEntry(customType, data) {
        evalUiEntries.push({ customType, data });
      },
      async invokeTool() {
        throw new Error("eval-v2-only nested calls must bypass the native active-tool gate");
      },
    };
    const evalOnlyBridge = new EvalSessionToolBridge(evalOnlyPi);
    evalOnlyBridge.observeRegisteredTools([notesTool], runner);
    assert.deepEqual(evalOnlyBridge.catalog().map((tool) => tool.name), ["notes_list"]);
    const evalOnlyResult = await evalOnlyBridge.invoke(
      "notes_list",
      { limit: 1 },
      new AbortController().signal,
    );
    assert.match(evalOnlyResult.content[0].text, /\"probe\"/);
    assert.deepEqual(
      evalUiEntries.map((entry) => [entry.customType, entry.data.phase, entry.data.toolName]),
      [
        ["pi-grok-eval-tool/v1", "start", "notes_list"],
        ["pi-grok-eval-tool/v1", "end", "notes_list"],
      ],
    );
    assert.equal(evalUiEntries[0].data.version, 1);
    assert.match(evalUiEntries[0].data.toolCallId, /^eval-host-/);
    assert.equal(evalUiEntries[1].data.toolCallId, evalUiEntries[0].data.toolCallId);

    const lateBash = {
      definition: {
        name: "bash",
        async execute(toolCallId) {
          assert.match(toolCallId, /^eval-host-/);
          return success("managed-bash");
        },
      },
    };
    observedTools = [notesTool, lateBash];
    const lateBashPi = {
      ...evalOnlyPi,
      getAllTools() {
        return [{ name: "bash" }];
      },
    };
    const lateBashBridge = new EvalSessionToolBridge(lateBashPi);
    lateBashBridge.observeRegisteredTools([notesTool], runner);
    const lateBashResult = await lateBashBridge.invoke(
      "bash",
      { command: "printf native-fallback-must-not-run" },
      new AbortController().signal,
    );
    assert.equal(lateBashResult.content[0].text, "managed-bash");

    evalOnlyBridge.setAllowedTools(["other_tool"]);
    assert.deepEqual(evalOnlyBridge.catalog(), []);
    await assert.rejects(
      evalOnlyBridge.invoke("notes_list", { limit: 1 }, new AbortController().signal),
      /inactive tool/,
    );
    evalOnlyBridge.setAllowedTools(undefined);
    assert.deepEqual(evalOnlyBridge.catalog().map((tool) => tool.name), ["notes_list"]);
  } finally {
    fallbackActiveTools = ["notes_list", "eval"];
    if (previousBridgeEvalV2Only === undefined) delete process.env.PI_GROK_EVAL_V2_ONLY;
    else process.env.PI_GROK_EVAL_V2_ONLY = previousBridgeEvalV2Only;
  }
  console.log("PASS 15 eval-v2-only exposes registered tools only inside Eval while normal v2 still rejects inactive tools");

  const isolated = await createHarness(register, "v2", {
    evalV2Only: true,
    toolInfo: [{ name: "notes_list" }, { name: "eval" }],
    activeToolNames: ["notes_list", "eval"],
  });
  try {
    assert.deepEqual(isolated.getActiveTools(), ["notes_list", "eval"]);
    await isolated.emit("session_start");
    assert.deepEqual(isolated.getActiveTools(), ["eval"]);
  } finally {
    await isolated.close();
  }
  console.log("PASS 16 eval-v2-only collapses only the top-level active tool set at session start");

  const searchHarness = await createHarness(register, "v2", {
    evalV2Only: true,
    evalV2Language: "all",
    toolInfo: [{ name: "notes_list" }, { name: "eval" }],
    activeToolNames: ["notes_list", "eval"],
  });
  try {
    const jsRegex = await searchHarness.run({
      language: "js",
      code: "JSON.stringify(tools.search('^no').map((item) => item.name));",
      timeout: 5,
    });
    assert.match(jsRegex.content[0].text, /notes_list/);
    const pyRegex = await searchHarness.run({
      language: "py",
      code: "import json\nprint(json.dumps([item['name'] for item in tools.search('list$')]))",
      timeout: 5,
    });
    assert.match(pyRegex.content[0].text, /notes_list/);
    const invalid = await searchHarness.run({
      language: "js",
      code: "try { tools.search('('); } catch (error) { error.constructor.name; }",
      timeout: 5,
    });
    assert.match(invalid.content[0].text, /TypeError/);
  } finally {
    await searchHarness.close();
  }
  console.log("PASS 17 tools.search treats queries as case-insensitive regexes and rejects invalid patterns");

  const png1x1 = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
  const imageHarness = await createHarness(register, "v2", {
    evalV2Only: true,
    evalV2Language: "all",
    toolInfo: [{ name: "notes_list" }, { name: "eval" }],
    activeToolNames: ["notes_list", "eval"],
  });
  try {
    const jsImage = await imageHarness.run({
      language: "js",
      code: `display({ type: "image", data: "${png1x1}", mimeType: "image/png" });`,
      timeout: 5,
    });
    const imageBlock = jsImage.content.find((block) => block.type === "image");
    assert(imageBlock, "displayed image must ride along as an image content block");
    assert.equal(imageBlock.mimeType, "image/png");
    assert.equal(imageBlock.data, png1x1);
    assert.match(jsImage.content[0].text, /\[display image image\/png\]/);
    assert.doesNotMatch(jsImage.content[0].text, new RegExp(png1x1.slice(0, 24)), "base64 must never leak into text output");
    const pyImage = await imageHarness.run({
      language: "py",
      code: `display({"type": "image", "data": "${png1x1}", "mimeType": "image/png"})`,
      timeout: 5,
    });
    assert(pyImage.content.some((block) => block.type === "image" && block.data === png1x1));
  } finally {
    await imageHarness.close();
  }
  console.log("PASS 18 display(image) forwards vision content like the native read tool without base64 text");

  const fifoTrace = [];
  const fifoHarness = await createHarness(register, "v2", {
    evalV2Language: "all",
    bashEnabled: false,
    toolInfo: [{ name: "fifo_probe", executionMode: "parallel" }],
    async invokeTool(toolName, args) {
      assert.equal(toolName, "fifo_probe");
      fifoTrace.push(`${args.name}:start`);
      await sleep(Number(args.ms ?? 40));
      fifoTrace.push(`${args.name}:end`);
      return success(String(args.name));
    },
  });
  try {
    for (const language of ["py", "js"]) {
      const probe = (name, ms) =>
        language === "py"
          ? `r = await tool.fifo_probe({"name":"${name}","ms":${ms}})\nprint(r["text"] + "${name}-output")`
          : `const r = await tool.fifo_probe({name:"${name}",ms:${ms}}); r.text + "${name}-output"`;
      fifoTrace.length = 0;
      const [first, second] = await Promise.all([
        fifoHarness.run({ language, code: probe("fifo-first", 80), timeout: 5 }),
        fifoHarness.run({ language, code: probe("fifo-second", 10), timeout: 5 }),
      ]);
      assert.match(first.content[0].text, /fifo-first-output/);
      assert.doesNotMatch(first.content[0].text, /fifo-second|already executing/i);
      assert.match(second.content[0].text, /fifo-second-output/);
      assert.doesNotMatch(second.content[0].text, /fifo-first|already executing/i);
      assert.deepEqual(fifoTrace, [
        "fifo-first:start",
        "fifo-first:end",
        "fifo-second:start",
        "fifo-second:end",
      ], `${language} foreground cells must execute strictly FIFO`);
    }
    console.log("PASS 19 concurrent same-language foreground cells queue FIFO instead of failing with already executing");
  } finally {
    await fifoHarness.close();
  }

  const mcpHarness = await createHarness(register, "v2", {
    bashEnabled: false,
    activeToolNames: ["eval"],
    toolInfo: [
      { name: "eval", description: "Eval v2" },
      {
        name: "mcp__github__list_issues",
        description: "List GitHub issues in a repository",
        parameters: { type: "object", properties: { repo: { type: "string" } }, required: ["repo"] },
        outputSchema: { type: "object", properties: { count: { type: "number" } } },
        exposure: "deferred",
        namespace: { name: "mcp__github", aliases: ["github"], description: "GitHub MCP server" },
        executionMode: "parallel",
      },
      {
        name: "mcp__github__hidden_admin",
        description: "Hidden admin tool",
        exposure: "hidden",
        namespace: { name: "mcp__github", aliases: ["github"] },
      },
      {
        name: "codemode",
        description: "Pi codemode orchestrator",
        exposure: "direct",
      },
    ],
    async invokeTool(toolName, args) {
      assert.equal(toolName, "mcp__github__list_issues");
      if (args.failWithStructured) {
        return {
          content: [{ type: "text", text: "repo not found" }],
          structuredContent: { isError: true, code: "NOT_FOUND", repo: args.repo },
          details: {},
          isError: true,
        };
      }
      return {
        content: [{ type: "text", text: `issues for ${args.repo}` }],
        structuredContent: { count: 2, repo: args.repo },
        details: {},
        isError: false,
      };
    },
  });
  try {
    // 1. reachesTools returns targeted MCP tool names and "all" on discovery globals.
    assert.equal(typeof mcpHarness.evalTool.reachesTools, "function");
    const targetedReach = mcpHarness.evalTool.reachesTools({ code: 'await tool.mcp__github__list_issues({ repo: "pi" })' });
    assert(Array.isArray(targetedReach) && targetedReach.includes("mcp__github__list_issues"));
    assert.equal(mcpHarness.evalTool.reachesTools({ code: 'searchTools("issue")' }), "all");
    assert.equal(mcpHarness.evalTool.reachesTools({ code: 'ALL_TOOLS.length' }), "all");
    assert.equal(mcpHarness.evalTool.reachesTools({ code: 'describeNamespace("github")' }), "all");

    // 2. before_agent_start rewrites builtin:mcp's mcp_servers section from codemode to eval.
    const promptEvent = {
      systemPromptOptions: {
        sections: {
          mcp_servers: "MCP servers\nCall the tools of `codemode` servers from codemode scripts.\n- github",
        },
      },
    };
    await mcpHarness.emit("before_agent_start", promptEvent);
    assert.match(promptEvent.systemPromptOptions.sections.mcp_servers, /`eval` scripts/i);
    assert.match(promptEvent.systemPromptOptions.sections.mcp_servers, /searchTools\(\)/);

    // 3. Deferred/codemode MCP tools are discoverable & callable with structuredContent; hidden/codemode are blocked.
    const probe = await mcpHarness.run({
      language: "js",
      code: `
        const allNames = ALL_TOOLS.map(t => t.name);
        const found = searchTools("issues", { namespace: "github" });
        const ns = describeNamespace("github");
        const meta = describeTool("mcp__github__list_issues");
        const res = await tool.mcp__github__list_issues({ repo: "pi-grok" });
        JSON.stringify({
          allNames,
          foundNames: found.map(t => t.name),
          nsName: ns && ns.name,
          hasOutputSchema: Boolean(meta && meta.outputSchema),
          text: res.text,
          structured: res.structuredContent,
        });
      `,
      timeout: 5,
    });
    const parsed = JSON.parse(probe.content[0].text.trim().replace(/^'|'$/g, ""));
    assert.deepEqual(parsed.allNames, ["mcp__github__list_issues"]);
    assert.deepEqual(parsed.foundNames, ["mcp__github__list_issues"]);
    assert.equal(parsed.nsName, "mcp__github");
    assert.equal(parsed.hasOutputSchema, true);
    assert.equal(parsed.text, "issues for pi-grok");
    assert.deepEqual(parsed.structured, { count: 2, repo: "pi-grok" });

    // 4. MCP isError=true with structuredContent resolves cleanly instead of throwing (matches Pi Codemode).
    const errProbe = await mcpHarness.run({
      language: "js",
      code: `
        const errRes = await tool.mcp__github__list_issues({ repo: "missing", failWithStructured: true });
        JSON.stringify({ isError: errRes.isError, text: errRes.text, structured: errRes.structuredContent });
      `,
      timeout: 5,
    });
    const parsedErr = JSON.parse(errProbe.content[0].text.trim().replace(/^'|'$/g, ""));
    assert.equal(parsedErr.isError, true);
    assert.equal(parsedErr.text, "repo not found");
    assert.deepEqual(parsedErr.structured, { isError: true, code: "NOT_FOUND", repo: "missing" });

    await assert.rejects(
      mcpHarness.run({ language: "js", code: 'await tool.mcp__github__hidden_admin({})', timeout: 5 }),
      /cannot invoke inactive tool/i,
    );
    await assert.rejects(
      mcpHarness.run({ language: "js", code: 'await tool.codemode({})', timeout: 5 }),
      /cannot invoke orchestrator tool/i,
    );
    console.log("PASS 20 Eval v2 aligns with Pi Codemode MCP (exposure, discovery, namespaces, structuredContent, reachesTools, prompt rewrite)");
  } finally {
    await mcpHarness.close();
  }

  // PASS 21: EvalSessionToolBridge refreshes replaced MCP tool handlers after /mcp reconnect or /mcp login.
  {
    let generation = 1;
    const makeRegisteredMcpTool = (gen) => ({
      definition: {
        name: "mcp__demo__ping",
        description: `Ping generation ${gen}`,
        exposure: "deferred",
        namespace: { name: "mcp__demo", aliases: ["demo"] },
        parameters: { type: "object", properties: {} },
        async execute() {
          return {
            content: [{ type: "text", text: `pong-gen-${gen}` }],
            structuredContent: { gen },
            details: {},
          };
        },
      },
    });
    let registeredList = [makeRegisteredMcpTool(generation)];
    const fakeRunner = {
      getAllRegisteredTools: () => registeredList,
      createContext: () => ({ cwd: repoRoot }),
      hasHandlers: () => false,
      emit: async () => undefined,
      emitToolCall: async () => undefined,
      emitToolResult: async () => undefined,
    };
    const fakePi = {
      getActiveTools: () => ["eval"],
      getAllTools: () =>
        registeredList.map((entry) => ({
          name: entry.definition.name,
          description: entry.definition.description,
          exposure: entry.definition.exposure,
          namespace: entry.definition.namespace,
          parameters: entry.definition.parameters,
        })),
    };
    const bridge = new EvalSessionToolBridge(fakePi, "eval");
    bridge.observeRegisteredTools(registeredList, fakeRunner);
    const first = await bridge.invoke("mcp__demo__ping", {}, new AbortController().signal);
    assert.equal(first.content[0].text, "pong-gen-1");
    // Simulate /mcp reconnect replacing the tool definition with a new connection closure.
    generation = 2;
    registeredList = [makeRegisteredMcpTool(generation)];
    const refreshedCatalog = bridge.catalog();
    assert.equal(refreshedCatalog[0].description, "Ping generation 2");
    const second = await bridge.invoke("mcp__demo__ping", {}, new AbortController().signal);
    assert.equal(second.content[0].text, "pong-gen-2");
    assert.deepEqual(second.structuredContent, { gen: 2 });
    bridge.dispose();
    console.log("PASS 21 EvalSessionToolBridge refreshes replaced MCP tool handlers after reconnect/login");
  }
} finally {
  await rm(tempDir, { recursive: true, force: true });
  if (previousPackageDir === undefined) delete process.env.PI_PACKAGE_DIR;
  else process.env.PI_PACKAGE_DIR = previousPackageDir;
}

console.log("\nEval v2.1 focused production regression: PASS");
