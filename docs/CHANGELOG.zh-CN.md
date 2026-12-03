# 更新日志（中文）

**grok-pi**（在 Grok Build 生产级 TUI 中运行 Pi Agent Core）的版本说明。

- 英文完整版（含历史版本）：[CHANGELOG.MD](../CHANGELOG.MD)
- 格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)

---

## [Unreleased]

## [0.1.16] - 2026-12-03

### 新增

- **`/review` 的 diff 与文件预览支持语法高亮** — Pi 早已向自定义工具和扩展导出 `highlightCode` / `getLanguageFromPath`，但只有 `@file` 预览用到，review 浮层的代码块全是纯文本。`createPiCodeHighlighter` 收进 `pi-grok-tui-kit` 共用一份懒加载 loader（不影响 `jiti` 启动和独立 `bun test`）。文件预览高亮整个缓冲区；diff 先把带上下文的 hunk 拼成一段再高亮，多行字符串或块注释不会在 hunk 边界被切断错色。`+`/`-` 保留自己的颜色，代码使用语法色，结果按源码缓存，重复渲染不再重复计算。

- **通过 OSC 7577 实现程序恢复** — 支持 Program Resume Protocol 的终端现在能从 Grok Pager 得知「重启后用哪条命令把会话接回来」。Pi 自带的 reporter 只运行在它的 interactive 模式里，而 RPC 驱动的 grok-pi 从不进入该模式，因此由 Pager 上报：`grok-pi [--session-dir <dir>] --session <id>`，在会话所在目录执行，用终端下发的 `OSC7577_TOKEN` 认证。该 token 会在任何子进程得以继承之前就从环境中取出，之后每进程只读一次；当前会话变化时替换命令，主动退出时清除，而被终端以 `SIGHUP`/`SIGTERM` 结束时保留 —— 那正是终端需要恢复的时刻。

- **Remote TUI 跟随真实 PTY 尺寸，且每次启动独占传输目录** — Pager 在启动、resize/焦点事件以及弹窗打开期间的 100ms 探测中采样终端尺寸，只发一条带当前尺寸的 `pi/ui/remote_tui/resize`。适配器改为原子替换 `<meta>.viewport.json`，不再向 keyfile 追加 resize 记录，因此 resize 后新开的浮层和屏幕上的浮层拿到同一份快照。每次 grok-pi 启动把 meta、viewport 和 keyfile 放进退出即清理的私有临时目录，扩展源码仍留在共享内容寻址缓存；嵌套启动不再继承父进程的传输路径。TS host 监听目录变化，50ms 轮询作为兜底，无需按键事件即可重排布局。

### 变更

- **程序状态上报 `blocked:kind=question`，不再只有 `permission`** — `BlockedKind` 原本只有 `Permission` 一个变体，于是每一个“必须由用户回答”的对话框都被当作 `working` 播给终端。Pi 的 `question` 正好覆盖这一面，而 grok-pi 把每次 `ctx.ui.select/confirm/input`、`ask_user_question`、MCP elicitation 和 `exit_plan_mode` 复核全部路由到原生 QuestionView，权限队列始终为空，这个缺口遮蔽的恰好是最常见的阻塞形态。`TitleState::has_pending_permissions: bool` 改为 `blocked_kind: Option<BlockedKind>`，一个字段同时回答“是否阻塞”和“阻塞在什么上”；新增的 `AgentView::blocked_kind()` 由权限队列加三个问答态浮层推导得出。Pi 的 `auth` 变体有意不加：它只由 interactive mode 的 `/login` 阻塞态发出，RPC 驱动的 grok-pi 没有对应界面。

- **大型 Remote TUI 弹窗按原生规则暗化背景** — 当弹窗宽高都超过可绘制区域一半时，`render_remote_tui_overlay_surface` 复用原生 picker 的 `dim_area(buf, area, theme.bg_base, 0.5)`。随后重置并重绘弹窗矩形，只有背景被压暗；小弹窗和 inline 帧不影响周围 scrollback。四个单测覆盖门槛与重绘顺序。

- **Pi 扩展错误带上来源** — `extension_error` 通知会在消息前加上扩展目录/名称以及事件名（若有），不用翻日志就能看出是哪个内置浮层报错。

### 修复

- **Web 配置页还摆着一个 Pi 早已删除的安装遥测开关** — Pi 1.7.0 直接删掉了 `enableInstallTelemetry` 与 `PI_TELEMETRY`，而 `showCacheMissNotices` 早在 1.6.1 就拆成了 `notices.{cacheMisses,cacheWarming,compactionCosts,reasoningDrops}`。`ui-config.json` 仍在快捷开关里渲染 `enableInstallTelemetry`，写进去的键会被 Pi 默默丢弃。已移除该开关及 `i18n.json` 中对应的两条文案；剩余每个键在中英两种语言下均可解析。

- **edit 卡片行号和栏宽不再错位** — `oldText` 超出 patch 的上下文窗口时，适配器找不到整段文本便回退到第 1 行，把实际从第 329 行开始的区域画成 `6..16`。现在按最长公共行段定位，并把跳过的行数计入 old→new 映射。Pager 的栏宽改为按整张卡片的所有 hunk 计算，第二个位于第 201 行的区域不会把第一个区域的内容列挤偏。

- **会话路径查找不再无条件探测 PSM** — `resolve_session_path` 先确认数据库文件存在再查询；没有 PSM 的环境跳过端口探测，仍会回退到磁盘扫描。

- **会话替换后陈旧 UI 上下文不再抛错** — mentions 与 tree 把 `ctx.ui` 的读取挪进 try 块，shortcut-manager 在 `session_shutdown` 时清空缓存的 ctx。

### 验证

- `bun test --timeout 15000 extensions/pi-grok-tui-kit/ extensions/pi-grok-mentions/ extensions/pi-grok-tree/ extensions/pi-grok-review/ extensions/pi-grok-remote-tui/ extensions/pi-grok-config/ extensions/pi-grok-goal/` → **128 通过、0 失败、1,271 个断言**，覆盖 16 个文件。
- `git diff --check` 干净；changelog 自检（66 段）与 `0.1.16` 的 `--with-prereleases` 严格提取均通过。
- 未本地运行任何 Cargo 命令 —— 按 `AGENTS.md`，Rust 验证交给 GitHub Actions Linux（`pi-slim-linux-checks.yml`，`scope=all`）与本 tag 的六平台 `release.yml` 构建。

## [0.1.15-beta.5] - 2026-11-27

### 修复

- **`xai-grok-pager-render` 编译失败** — `queue_synchronized_clear` 里排的是 `crossterm::terminal::ClearType::AfterCursor`，但那个名字属于 `ratatui::backend::ClearType`；crossterm 里同一个 CSI 0J 叫 `FromCursorDown`（E0599）。`v0.1.15-beta.4` 因此未能发布：它的 `release.yml` macOS ARM64 构建与 Linux 源码检查都卡在这里，本 tag 带修复。

### 验证

- `node extensions/pi-grok-bash/test-v2.1.mjs` → **PASS 1 – PASS 21**（36 个断言）；`test-eval-pi-mcp.mjs`、`test-env-tool.mjs`、`test-shell-backend.mjs` 也全部通过。esbuild 可解析三个改动的扩展文件；`git diff --check` 干净；changelog 自检（66 段）与本 tag 的严格提取均通过。
- 未本地执行任何 Cargo 命令 —— 按 `AGENTS.md`，Rust 验证交由 GitHub Actions Linux（`pi-slim-linux-checks.yml`）与 `v0.1.15-beta.5` 发布构建。

## [0.1.15-beta.4] - 2026-11-27

### 新增

- **图片 `[Open]` 与回车改为 TUI 弹窗预览（不再弹系统查看器）** — 内联图片点击、图片型工具卡片的 `[Open]` 按钮以及图片块上的回车，统一走新增的 `AgentView::open_image_preview_modal` / `BlockViewerPane::for_image_path`，在 `read` 预览同款的居中 Kitty/iTerm2 浮层中渲染像素；无图形协定的终端自动回退到系统查看器。视频的 `[Open]` 与封面仍按原生打开/播放，`generate_image`、MCP 图片工具等通用工具卡片也获得同样的弹窗内容。
- **`searchTools` / `tools.search` / `skills.search` 支持预编译模式** — Eval v2 的 JS worker 可直接传 `RegExp`（自动剔除 `g`/`y` 标志，避免有状态 `lastIndex` 跳过匹配），Python worker 可传 `re.Pattern`；原有字符串形式保持不变，仍按不区分大小写编译并拒绝非法正则。

### 修复

- **`xai-grok-pager` 编译失败** — `ScrollbackImageRef::from_path(&path.to_string_lossy())` 把 `&Cow<'_, str>` 传给了 `impl Into<PathBuf>` 参数，而 `Cow<'_, str>` 未实现 `AsRef<OsStr>`，报 E0277。现改为直接传 `&PathBuf`。
- **iTerm2 每次全屏清屏都会黑屏一闪** — `terminal.clear()` 会把清屏转义单独写出并 flush，下一帧的 diff 尚未绘制，于是滚动、浮层开关、缩放下都会出现中间黑帧。新增的 `render::draw::queue_synchronized_clear()` 把清屏缓冲进 `BeginSynchronizedUpdate`、重置后备缓冲，由紧随的 `draw_frame()` 重绘全部单元格并发出 `EndSynchronizedUpdate`，整块原子写入 PTY。
- **`mcp_servers` 提示词改写被 `builtin:mcp` 覆盖** — Pi 的 `DefaultResourceLoader` 总是把 `builtin:*` 追加在文件系统 `--extension` 路径之后，于是 `builtin:mcp` 的 `before_agent_start` 在我们之后运行，把 `sections.mcp_servers` 覆盖回未改写的 codemode 文案。该字段现改为可配置的 getter/setter 访问器，读写两侧都做改写，`builtin:mcp` 前后写入都能渲染 Eval v2 指令。
- **`McpManagerView` 打开时没带上 Eval v2 notify 桥接** — `patchMcpEvalV2Notify` 原先在 `original.call(...)` 之后执行，但 `wrapUIPromptContext` 会浅拷贝 UI context，副本里抓到的仍是未打补丁的 `notify`。现在 facade 与 capture 两个 hook 都改为先打补丁再调用原方法。
- **`--eval-v2-only` 下 `builtin:mcp` 误报工具不可达** — Eval v2 在不加载 Pi 内置 `codemode` 工具的情况下桥接 codemode MCP 工具时，`builtin:mcp` 会警告 "MCP tools are only reachable from the codemode or tool_search tool, but neither is active"。`pi-grok-adapter` 现于 `eval_v2_only` 下丢弃这条特定警告。

### 验证

- `node extensions/pi-grok-bash/test-v2.1.mjs` → **PASS 1 – PASS 21**（36 个断言）。`test-eval-pi-mcp.mjs`、`test-env-tool.mjs`（8 个断言）、`test-shell-backend.mjs` 也全部通过。
- esbuild 可正常解析 `extensions/pi-grok-bash/{index,eval}.ts` 与 `extensions/pi-grok-rpc-compat/index.ts`；`git diff --check` 干净。
- Rust 改动仅做静态核对：`viewport_area`/`reset_back_buffer` 存在于 `xai_ratatui_inline::Terminal`，`for_image_path`/`install_block_viewer`/`EntryId::new`/`ViewerKind::PlainText` 均可解析，`RenderBlock::image_references` 经 delegate 宏可到达 `OtherToolCallBlock`，`PiAgent::eval_v2_only` 字段存在。未本地执行任何 Cargo 命令 —— 按 `AGENTS.md`，Rust 验证交由 GitHub Actions Linux 与本 tag 的发布构建。

## [0.1.15-beta.3] - 2026-11-26

### 新增

- **桥接 Pi 原版 MCP 管理与 OAuth（`builtin:mcp` + `grok-pi mcp`）** — `grok-pi` 默认加载 Pi 内置 `builtin:mcp`（可用 `--no-mcp` 关闭）且不启动 `builtin:codemode`，直接复用原版 `mcp.json`、`mcp-auth.json` OAuth 凭据存储与 `/mcp` 命令（`/mcp`、`/mcp login`、`/mcp logout`、`/mcp reconnect`）。新增 `grok-pi mcp <args...>` 子命令直通宿主 `pi mcp`（list/add/remove/login/logout）；`pi-grok-rpc-compat` 在每次 `setUIContext` 自动重绑 Remote TUI 以直接渲染原版 `McpManagerView`；Remote TUI 补齐 `app.message.copy`（`Ctrl+X`）支持一键复制 OAuth 授权链接。
- **Pi 1.0–1.6 CLI、快捷键与工具耗时对齐** — 新增 `grok-pi auth <args...>` 直通 Pi 1.5.1 原版 `pi auth login`/`logout` CLI；`tools_extension` 支持 Pi 1.0.4/1.1.0 的 `--tools +name,-name` 增量语法与 `*` 通配符（修复 `-t +codemode` 误关增强 Bash 桥接）；Remote TUI 的 `app.message.copy` 默认键对齐 Pi 1.0.1 的 `Ctrl+X`；透传 Pi 1.1.0 的 `tool_execution_end.durationMs` 到 `xai-grok-pager` 工具卡片精确耗时。
- **Eval v2 完整对齐 Pi Codemode MCP 能力（不启动 `builtin:codemode`）** — `EvalSessionToolBridge` 支持 Pi `exposure` 策略（允许在 Eval v2 内发现并调用 `codemode`/`deferred` 工具，严格拦截 `hidden`/`model-only`/`codemode`/`tool_search`），透传 `structuredContent`、`namespace`、`outputSchema` 与 `annotations`，并按对象引用增量同步 `runner.getAllRegisteredTools()`，确保 `/mcp login`、`/mcp reconnect` 及 `tools/list_changed` 后立刻切换到新连接。Eval v2 声明 `reachesTools` 自动等待目标 MCP 服务就绪，将 `sections.mcp_servers` 引导文案改写为 `eval` 脚本，并在 JS/Python worker 中对齐提供 `ALL_TOOLS`、`searchTools(query, { namespace, limit })`、`describeTool`、`describeNamespace`、`tools.namespaces()` 与 `tools.describeNamespace()`。

### 变更

- **转向（steering）、追问（follow-up）与 Pi 快捷键对齐** — 实时转向消息立即渲染到对话流，接入 `clear_queue` 支持转向撤销/回填编辑，对齐 `pi-main` 快捷键（`Alt+Enter`、`Alt+Up`），并增加连续回车防重保护。
- **`!bash` / `!!bash` 直连即时执行且不排队** — `!bash`、`!!bash`、`!!!bash` 直接走 Pi `bash` RPC（`!!` 自动带 `excludeFromContext: true`），不再产生队列占位回显；实时流式推送 `bash_execution_update` 到执行卡片（预览缓冲按 UTF-8 边界上限 128 KB 截断），完成后自动派发后续排队消息。

### 修复

- **Eval v2 JavaScript 单元内的 `console.*` 输出全部丢失** — REPL 以 `output: replOutput`（`PassThrough`）启动后，只有 Node 26+（REPL domain 已移除）分支把这些字节转发到 `process.stdout`；Node ≤24 会创建 REPL domain，于是 `console.log` 输出根本到不了内核协议，仅打印不返回值的单元一律显示 `(no output)`。现在转发无条件生效，`Uncaught ...` 拯救逻辑只留在无 domain 分支。
- **切换模型与元数据刷新误入“假思考态 (Thinking…)”** — `PiAgent::send_update` 仅对真实输出更新（排除 `AvailableCommandsUpdate`、`SessionInfoUpdate`、`ConfigOptionUpdate`、`CurrentModeUpdate`、`UserMessageChunk` 及空 `totalTokens` 占位块）打流式时间戳，`xai-grok-pager` 的 tracker 也将 `pre_create_thinking` 收敛到非空输出更新。
- **并发 `!bash` 时按 `Esc` 导致后台 LLM 孤儿流** — `PiAgent::cancel` 在 `!bash` 与活跃对话并行时同时发送 `abort_bash` 与 `abort`，避免取消后 Pi 后台对话继续运行。
- **Pi RPC 状态同步修复** — `replace_bootstrap()` 在同会话刷新时保留运行态与队列，补齐 `agent_settled.aborted`、`prompt` 返回 `data.disposition`（`handled`/`started`/`queued`）以及 `summarization_retry_*` 状态栏提示。
- **Node 26 下 Eval v2 顶层 `await` 拒绝超时** — 在缺少 `server._domain` 的 Node 26+ 环境新增 `replOutput` 捕获路径，确保宿主调用抛错立即结算而非拖到超时。
- **同步 `pi-main` 近期上游修复（MCP `isError`、`/login` 未解析 `!command`、`!bash` `fullOutputError`）** — Eval v2 遇到携带 `structuredContent` 的 MCP `isError: true` 结果时改为正常返回 `{ ...value, isError: true }` 而非抛错丢失结构化内容（对齐 `pi-main` `1acc72acd`）；`/login` 将 `{ configured: false, source: "stored" }` 映射为 `{ kind: "unresolved" }` 以显示红色 `stored key did not resolve`（对齐 `pi-main` `585648aaf`）；`format_bash_result()` 在截断输出无法写入临时文件时透出 `fullOutputError`（对齐 `pi-main` `943a99e3c` / `8209929fb`）。

### 验证

- `node extensions/pi-grok-bash/test-v2.1.mjs` → **PASS 1 – PASS 21** 全部通过（含 PASS 3 验证宿主工具返回包、PASS 20 验证 Eval v2 × Pi Codemode MCP 对齐、PASS 21 验证 MCP 重连/登录后工具句柄刷新）。上面的 `console.*` 丢输出就是 PASS 3 在 `v0.1.15` 上以 `(no output)` 报出来的，因此本 beta 带的是真实修复，不只是测试修补。
- `git diff --check`、esbuild 语法检查与 Rust 括号平衡检查均通过；`pi-main` 未改动，未本地执行任何 Cargo 命令。

## [0.1.15] - 2026-11-26

### 新增

- **`/trace` 与 Pi 自定义工具渲染器** — `/trace` 与左方向键触发的 `__pi_trace` 在带边框双栏浮层中查看完整 JSONL 条目，支持可点击的类型过滤胶囊、多词实时搜索与 `Pretty → Pi Element → Raw JSON` 三态切换。Pi 插件自定义工具可在新增的 F2 选项 `Pi custom tool renderer`（`pi_custom_tool_renderer`，默认**关闭**，关闭时仍用通用 JSON 查看器）开启后，以插件自己的 `renderCall`/`renderResult`（`__pi_tool_render`）弹窗呈现；内置适配工具（`read`、`edit`、`write`、`bash`）始终保留原生查看器，且每个会话各自记住工具视图模式。
- **`/resume` 会话管理快捷键** — `Ctrl+S` 循环排序、`Ctrl+N` 只看已命名会话、`Ctrl+D` 确认后删除（当前会话受保护）、`Ctrl+P` 切换路径列、`Ctrl+R` 重命名。删除走 `trash` 并回退 `unlink`；重命名只在会话 JSONL 追加 `session_info`，不写 PSM 的 SQLite 索引。
- **跨平台 `sessions-lite.db` 回退索引** — 未安装 PSM（无 `sessions.db`）时，用一张懒维护的 `sessions-lite.db`（WAL、按 `(path, mtimeMs, size)` 增量同步、首 16 KB + 尾 32 KB 有界探测、详情懒加载、损坏自愈、无 SQLite 绑定时内存回退）支撑 `/resume`、`@session`、搜索与 ID 解析。仅在 `sessions.db` 缺失时启用，且绝不写入 PSM 数据库。
- **TS 化的 `extensions_modal` 与 `goal_detail`** — 重型 Rust 弹窗迁移为 `extensions/pi-grok-config/extensions-modal-tui.ts`（`__pi_extensions_modal`）与 `extensions/pi-grok-goal/goal-detail-tui.ts`（`__pi_goal_detail` / `/goal-detail`），接入统一分栏框架的 `DividerDragController`、`RenderCoalescer` 与有界预览缓存。

### 变更

- **`/resume` 对齐 Pi 原版并支撑万级会话** — 标题截断不再显示 `…`；本地过滤与 SQLite 全文共用一个防抖，带 `searching…` 提示、`Enter` 立即 flush、`Esc`/关闭取消；会话详情改用 Pi 的 `Markdown` 组件并按浮层主题映射。取消 300 条上限：列表不再预先 JOIN 详情、排序在 JS 内按 ISO 时间完成、用 DB/WAL `(ino, size, mtimeMs)` 指纹缓存目录、右栏详情按主键懒加载、O(1) 行映射保证全屏滚动稳定。`/resume` 默认进入 project 作用域，全屏分割线可拖动（比例仅存内存），`/review` 每 3 级路径合并为一个树节点。
- **会话路径快速点查** — `PiAgent::resolve_session_path` 先做 O(1) 索引点查，再回退磁盘扫描，不再为单个 ID 载入并遍历整个目录。
- **Pi RPC stdout 处理更省** — 子进程 stdout 读取改用 64 KB `BufReader`，响应路由直接匹配 `type`/`id`，不再为每个流式事件分配一份 owned ID。
- **PSM 探测只读化** — `psm_session_catalog` 的端口探测结果缓存 3 秒并支持 `PI_CODING_AGENT_DIR`，重复读取目录不再反复探测 PSM 服务。

### 修复

- **无 PSM 时 `/resume` 与 `@session` 为空** — `openReadOnlySqlite` 以只读方式打开自建的 `sessions-lite.db`，而 WAL 数据库需要创建 `-shm`/`-wal` 边车文件，于连接虽成功、每次查询却报 `unable to open database file`，列表因此为空。现在 lite 索引改为可写打开（写入仍全部收敛在 `session-lite-db.ts`），PSM 的 `sessions.db` 保持严格只读。
- **`xai-grok-pager` 无法编译** — `custom_tool_render_call_id` 调用了 `crate::app::dispatch::get_active_agent`，但 `dispatch` 只从 `ctx` 重导出 `SwitchCause` 与 `switch_to_agent`，符号始终无法解析（E0425）。现在改为从 `super::ctx` 导入 `get_active_agent`，与其他调用点一致。
- **`xai-grok-pager-bin` 无法编译** — injector 重写后去掉了 `anyhow::Context` 导入，`write_rollback_extension` 仍保留 `.context("create rollback control dir")` 调用（E0599）。导入已恢复。

### 验证

- `bun test --timeout 15000 extensions/pi-grok-tui-kit/ extensions/pi-grok-mentions/ extensions/pi-grok-tree/ extensions/pi-grok-review/ extensions/pi-grok-config/ extensions/pi-grok-remote-tui/ extensions/pi-grok-goal/` → **122 pass / 0 fail / 1,254 expect()**，共 16 个文件。上文 WAL 只读缺陷正是这组测试发现并在本次发版前修掉的。
- Changelog 自检（`python3 scripts/extract-changelog-section.py --self-test`）与带 `--with-prereleases` 的严格段落提取均通过；`git diff --check` 干净。
- 未本地运行任何 Cargo build / `check` / test —— 按 `AGENTS.md`，Rust 验证交给 GitHub Actions Linux（`pi-slim-linux-checks.yml`）与本 tag 的六平台 `release.yml` 构建。

## [0.1.14-beta.9] - 2026-11-23

### 新增

- **`@` 动态快捷键基座与 TS 插件化选择器（`@session`、`@skill`、`@file`、`@mcp`）** — Rust 提供通用 `MentionProviderAction` 协议、底部快捷键栏动态置顶、`pi/ui/mention_action` RPC 分发与 `pi/ui/mention_insert` 原子 chip 插入，交互式带边框左右分栏 TUI 全部由 TypeScript 扩展承接：
  - **`@session`（`Ctrl+O`）**：基于 PSM SQLite 的完整左右分栏会话选择器，默认全局并支持一键切换项目作用域，展示起止时间、消息数、项目、ID、Token（`M` 单位）与模型，搜索与预览严格隐藏工具调用与思考块，支持完整鼠标操作。
  - **`@skill`（`Ctrl+O`）**：基于 Pi 实时技能注册表的左右分栏技能选择器，支持全局/项目切换、多词排序、元数据卡片与 `SKILL.md` 懒加载预览。
  - **`@file`（`Ctrl+O`）**：参考 NvChad（`nvim-tree` + `nvim-web-devicons` + `telescope`）的三模式文件浏览器（`Tree` 懒展开、`Files·fd` 智能搜索、`Grep·rg` 全文检索与 `@path:line` 插入），支持 Nerd Font 图标自动探测/降级与高清图片直接预览。
  - **`@mcp`（`Ctrl+O`）**：基于 Pi 实时 MCP 服务与工具注册表的左右分栏选择器，支持 `All` / `With Tools` 过滤与工具描述高亮预览。
- **共享 TS TUI 基础库（`extensions/pi-grok-tui-kit/`）与重型弹窗 TS 化（`/resume`、`/review-*`、`/tree`、`/pi-config`）**：
  - 抽离圆角边框分栏框架、`ListController`、CJK 安全宽度截断与换行、Nerd/ASCII 图标库及 Rust 共享挂载 `grok_pi::tui_kit`。
  - 活跃会话 `/resume` 复用 TS `SessionPickerTui`；`/review-session` 与 `/review-message` 迁移为独立精简 TS 插件 `pi-grok-review`（支持高清图片预览）；`/tree` 迁移为 `pi-grok-tree`（保留原版 5 种过滤模式与 `Ctrl+D/T/U/L/A`/`Ctrl+O` 快捷键）；`/pi-config` 迁移为 `pi-grok-config`（保持 Rust `PiResourceCatalog` 权威 API + TS 渲染边界，保留原版 `Tab`/`f`/`/`/`j`/`k` 交互）。
- **高清图片直接预览（Herdr / Kitty / iTerm2 + Truecolor 半块降级）与 `read` 工具图片内联预览** — `pi-grok-adapter` 透传 `read` 图片内容，`xai-grok-pager` / `xai-grok-pager-render` 支持 Kitty、Herdr 与 iTerm2 滚动区及 Remote TUI 弹窗高清图片叠加（64 MB 有界缓存、稳态零重传、切图/关闭自动清理），无原生图形协议终端自动降级为 LRU 缓存的 Truecolor `▀` 半块渲染。
- **`@` 下拉支持文件夹引用** — 目录行统一以 `/` 结尾，Tab/Enter 闭合 `@dir` chip，右方向键保留逐层下钻，提示词阶段自动展开目录单层大纲。

## [0.1.14-beta.8] - 2026-11-21

### 修复

- **修复 `@` 引用 chip 无法编译** — `accept_mention_entry` 传给 `replace_range_with_element` 的是 `String`，而该参数要 `Option<Line<'static>>`，导致 `xai-grok-pager` 编译失败、`v0.1.14-beta.7` 没有产出资产。现在通过新增的 `mention_ref_display` 渲染带样式的 `Line`，与文件 chip 同一风格；提供方缺标题时回退到对象 id。

## [0.1.14-beta.7] - 2026-11-21

### 新增

- **可扩展的 `@` 对象引用** — `@` 补全不再只有文件。Rust 提供通用能力（目录状态、前缀/别名匹配、下拉渲染、原子 chip 插入），具体对象类型由 TypeScript 扩展注册，新增一类对象无需改 Pager。内置 `@skill`、`@session`、`@mcp` 与原文件搜索，支持中文别名（`@技能:`、`@会话:`、`@工具服务:`、`@文件:`）。裸 `@` 会在文件结果上方列出匹配的分类行，回车分类行进入该提供方，回车条目插入一枚 `@kind:标题` chip（整次插入是一个撤销步）；`@<kind>:<query>` 把下拉收敛到该提供方。`@session` 只读 PSM 的 SQLite 索引，不扫 JSONL 原文；无内置 `node:sqlite` 时由 `pi-grok-adapter` 的 `rusqlite` 补全。

### 修复

- **正式版说明丢失 beta 段落** — 提取脚本原先在 `-` 处截断版本号，导致 `0.1.14-beta.N` 全部压成同一个键、彼此无法排序，正式版也就无法汇总此前的 beta。现在按完整 SemVer 排序，非 beta tag 通过 `--with-prereleases` 把同核心版本的 beta 段落并入 release notes；正式版自己的段落仍在最前，beta tag 仍只输出一段，正式版段落缺失时 `--strict` 依旧失败。

### 变更

- **发布手册** — 补充 `--with-prereleases`、SemVer 排序保证，以及「正式版必须有自身段落」的要求。

## [0.1.14-beta.6] - 2026-11-21

### 新增

- **可配置的思考流展示模式** — F2 → Appearance → Thinking →「Thinking stream mode」（`[ui].thinking_stream_mode`）支持三种模式实时切换，解决多轮工具调用期间思考块反复展开/折叠导致的视口闪烁：`inline`（默认，多行截断预览）、`single_line`（单行固定高度 ticker，右锚定水平滚动，兼容中文双宽字符）、`height_hold`（把回缩高度保留为底部虚拟留白，保持滚动条与上方历史不动）。

### 变更

- **Pi-slim 特性拆分与 CI 精简** — 将 `sentry`、`mixpanel`、`bm25`、`moka`、`kanal` 收口到可选 stock 特性，移除冗余测试工作流并补充手动触发的 Linux 边界检查工作流。

## [0.1.14-beta.5] - 2026-11-21

### 新增

- **回复强调标签** — F2 → Agent → Pi features →「Pi reply emphasis」（`[ui].pi_emphasis`，默认开启）：回复里的 `[[Done]]`、`[[Failed]]`、`[[Needs you]]` 渲染为带颜色与图标的胶囊标签，仅展示层，复制与导出保留原 Markdown。
- **工具调用密度** — F2 → Appearance → Tool calls →「Tool call density」（`[ui].tool_call_density`）与 `/density` 对齐原生 Grok 的工具调用密度：五档（Detailed / Diff focus / Balanced / Grouped / Compact）决定编辑渲染 diff 还是一行 `+N/-M`、shell 命令是否保留输出预览、哪些工具调用连续行折叠成一行摘要。切换档位会重新 materialize 当前会话记录。已下线的 `collapsed_edit_blocks` / `group_tool_verbs` 在首次读取时迁移到最接近的档位。

### 变更

- 后续 beta 默认只发布 macOS ARM64（Apple Silicon）；独立缓存预热与编译实验也只保留 ARM64。正式版六平台发布与手动指定目标能力不变。

## [0.1.14-beta.4] - 2026-11-15

### 新增

- 时间线触感强度支持 off / light / medium / strong 四档，仅 macOS 生效。

### 变更

- Herdr 生命周期桥接默认启用；只有在 Herdr 内才会发送状态，可在 F2 关闭。
- beta tag 的 GitHub Actions 构建默认仅包含 macOS ARM64 和 Intel，正式版仍覆盖全部平台。

### 修复

- Herdr Session 与 State 报告改为有序发送，校验 Socket API 的 JSON 回复并记录错误；真实 Header 接管仍待新进程验收。

## [0.1.14-beta.1] - 2026-11-12

### 新增

- **普通文本会话树跳转增量投影** — 非 minimal 模式下，纯文本 Pi 会话树跳转通过 `text_tree_projection` 复用未变化的对话前缀；含状态、custom 或工具条目的历史仍保留完整回放。树跳转增加进行中保护，投影回退路径有 dispatch 测试覆盖。
- **`/fork-to-dashboard` 消息级 fork 命令** — 从选定消息 fork 并直达 Agent Dashboard。fork picker 携带 dashboard 目标，经新增的 `Action::ForkToDashboard` 路由；命令与 `/fork` 并列注册。
- **原生 Goal 工作区** — Goal 详情升级为全屏工作区 overlay，含 概览/时间线/诊断 三个标签页（键盘 `1`/`2`/`3`、Tab/hjkl 导航与鼠标点击标签）。Goal 状态按会话打标：迟到的 clear 不会清掉更新的 goal，attach 前不发送 GoalUpdated，bootstrap 会话切换会重置过期的 host 状态。
- **Ondine Mermaid 渲染与 Open SVG 动作** — 固定版本的 Ondine 配合内置 RobotoMono 将 Mermaid 编译为 PNG；Open Image 生成 PNG，Open SVG 通过同一隔离渲染 worker 打开单独缓存的矢量图。终端 ASCII 图保持独立。
- **`bash_env_tool` 环境变量工具** — 以 set/delete/list 管理 project 与 session 两层环境变量；.env 条目保持只读（`$ENV_FOO`），工具设置的键按原样注入（`$FOO`）。
- **扩展 dev 目录加载** — 内置 Pi 扩展可从 dev 目录加载，仅替换来源位置，不改变启用集合。

### 变更

- **Team V2 消息及时投递与模型错误终态** — team 消息按 25 ms 窗口合并、自动 flush 并去重；FINAL_ANSWER 对活跃 parent 进行 steer，不再等待其工具循环结束；单目标投递失败被隔离。能力模式收敛为 read-only 与 all 两档。对已安装 Pi 1.5.0 的 98/98 扩展测试全部通过。
- **子代理配置 UI 重写为 pi-tui 全屏组件** — runtime 设置与 UI 原语拆分为独立模块，支持键盘与鼠标交互；内嵌的子代理扩展一并打包新文件。
- **Rust 工具链升级到 1.97.0** — 为满足固定版本 Ondine 编译器的要求。

### 修复

- **iTerm2 Read 图片查看器** — OSC 1337 图片尺寸改用纯 cell 计数；Read 查看器在 resize 期间隐藏，overlay 所属 cell 在更新时重绘，block viewer 为 iTerm2 加载 Read 图片并在无图形协议时回退为文本。
- **Goal 生命周期竞态** — 迟到的旧会话 bridge 通知不会进入新会话的 Pager 状态（含过期的 `goal_cleared` 墓碑）；旧执行代的 in-flight clear 不会删除以不同 ID 创建或恢复的更新 goal。

### 依赖

- **pi-main 子模块** 推进到上游 v1.5.2+100（`a40abecaa`），跨 v1.4.0-v1.5.2 共 834 个上游提交。


## [0.1.13] - 2026-11-06

### 新增

- **Subagents V2 team surface 替代 V1 单代理工具** — team 模式下仅注册 team 工具：`spawn_team` 支持调用级 members/model/thinking_level/max_turns/capability_mode/instructions/timeout_ms 覆盖，`spawn_team_agent` 新增 description 与 capability_mode，五个 V1 单代理工具不再注册，V1 命令与 Rust bridge 命令保留。新增 `team_report` 路由 ready/blocked/failed/dropped 结果（blocked 映射为 `WAITING_DECISION`）；同一 sender/target 的连续 `team_send_message` 合并缓冲，在下一次 team action 或 turn 结束前 flush；`team_list` 展示 quiet gap 与待处理问题；`team_followup_task` 优先排队中的接收方。
- **工具/汇总卡片单击折叠** — 可折叠的工具与汇总卡片在所有选择模式下单击即切换，不受 `keep_text_selection` 影响；会话消息保持双击折叠/选词行为，viewer、行内编辑、plan 预览等双击动作不受影响。拖拽结束后清除 pending click，避免过期点击误折叠。
- **Code Mode 卡片默认展开配置** — F2 → Appearance → Tool output 新增「Expand Code Mode cards by default」，默认关闭并保留截断预览；开启后新卡片默认完整展开，切换时只更新仍处于旧默认模式的历史卡片；单张 Code Mode 卡片的手动折叠/展开会固定为用户选择。

### 变更

- **进程级 slash 目录预播种** — 延迟的新启动 attach 先发布 bootstrap 模型目录，再下发 host 级 `x.ai/commands/update`，最后才路由排队的 `session/new` 请求，Welcome 联想不再等待 session 级 `AvailableCommandsUpdate`。Welcome、dashboard 与活动 pre-session agent 被预播种，非活动 session 保留各自目录；序列化或确认失败会使本次 attach 直接失败。
- **流式工具调用参数驱动的实时原生 diff** — `toolcall_start/delta/end` 独立于执行进行投影：Bash 参数在规范执行开始前保持隐藏，文件参数渲染临时原生 diff（oldText 在前、newText 在后），纯路径前缀不引起卡片重排；Edit 块携带 content generation，打开的 viewer 原位重建并实时更新 +/- 计数。折叠/回车状态在参数流式期间保持。

## [0.1.12-beta.1] - 2026-10-30

### Added

- **Goal 模式：Agent 可自行设置目标** — 注入的 goal 扩展除 `update_goal` 外新增 `create_goal({ objective, token_budget? })`，对齐 codex 的 `create_goal`/`get_goal`/`update_goal` 工具族。仅响应用户显式要求；拒绝空目标、超 4000 字符目标与非正预算；已有 active goal 时拒绝，替换仍走 `/goal`。adapter 与 Pager 都把两个 goal 工具归入 goal 面，模型自建 goal 同样刷新原生 `GoalUpdated`，不新增第二套 UI。
- **Remote TUI 鼠标输入** — inline 与 overlay 组件现可收到 Pi 归一化鼠标事件，支持指针捕获、拖动/释放、连续点击、修饰键和加速滚轮；组件区域外的事件仍交由 Pager 原有输入路径处理。
- **后台 Bash 上下文注入** — 后台任务完成后，在 Pi turn boundary 追加原生 `custom_message`，下一次模型请求即可看到结果，不必等待 follow-up 队列；Pager 任务状态仍走即时带外通道。
- **子代理独立模型设置** — 可分别配置 Pi subagent 的模型与 thinking level；explore profile 保留明确的 Bash 能力下限。

### 变更

- **Pi 工具参数实时显示** — 部分 JSON 参数流式更新现有工具卡，最终调用到达时原位更新。
- **Pager 会话回放** — 从扁平 append log 重建 Pi session tree，保留活动父链与回放工具调用更新。
- **退出 Plan mode** — 关闭 Plan mode 时向正在运行的 turn 明确发送状态提醒。
- **更快首屏** — 先绘制原生 Pager，再连接 Pi RPC，减少启动黑屏。
- **代码审查与设置** — 并排 Edit diff 支持词级高亮；F2 搜索框在输入查询前也始终可见。
- **Codemode 卡片默认展开内容** — 新卡片默认展示脚本、嵌套调用和输出预览；左方向键仍可折叠回标题。

### 修复

- **Pi fake-cursor 渲染** — Remote TUI 帧投影将 fake-cursor APC 标记转换为 ANSI 反显，并在 Pager 渲染前清除硬件光标标记。

### 验证

- Remote TUI host、transport 与 Rust bridge：Bun 测试 **15 passed**。
- 后台 Bash / Eval v2 生产回归：`node extensions/pi-grok-bash/test-v2.1.mjs` — PASS。
- Pi adapter：`./scripts/cargo-shared.sh test -p pi-grok-adapter` — **198 passed**。
- grok-pi 二进制：`./scripts/cargo-shared.sh test -p xai-grok-pager-bin --bin grok-pi` — **96 passed**。
- Pager 定向测试：Remote TUI 23、Codemode 17、always-active search 4、反馈搜索栏 1、并排 diff 7 — **52 passed**。
- 所有修改的 Rust 源文件格式检查及 `git diff --check` — PASS。

## [0.1.11] - 2026-10-21

### 变更

- 将测试通过的 0.1.11 beta 系列提升为新的 **0.1.11 稳定版**，附带六个新构建的平台二进制与安装器。发版的 `grok-pi --version` 显示 `0.1.11`（不带 `-beta`）。
- 沿用 beta.2 的主题与会话代码审查改进，包括当前 Pi 最大推理颜色与深浅色语言图标。
- 保留 beta.3 的发版构建优化：更快的跨平台 Rust 代码生成、更小的 Linux strip 归档、不再上传浪费的 tag 目标缓存，以及独立的 CI 计时诊断。

### 验证

- 紧邻的 `v0.1.11-beta.3` 发版已通过全部六个 GitHub Actions 构建并完成发布；实测端到端发版时间从约 64 分钟降至 42 分钟，六个下载归档从约 337 MB 降至 155 MB。
- 稳定版 `v0.1.11` 仅由 GitHub Actions 构建发布；本地不运行 Rust 构建；未提交的开发中功能一律排除在外。

## [0.1.11-beta.3] - 2026-10-21

### 变更

- 加速六平台 GitHub 发版构建：使用 16 个 Rust codegen 单元、关闭 Thin LTO 与 DWARF 输出，CI 内保持 Cargo 增量编译关闭。保留既有的 panic、链接器加固、沙箱与产品特性。
- 对 Linux 发行二进制做 strip 瘦身，解决 Linux 下载包过大的问题；macOS 与 Windows 保持原有符号处理行为。
- 停止从 tag 发版上传多 GiB 的 Rust 构建缓存：新 tag 无法复用按 tag 隔离的缓存，旧上传只增加流量不带来复用。
- 收集各平台 Cargo 计时报告、耗时与构建后磁盘占用；诊断产物与可下载发版二进制分离存放。

### 验证

- 仅在开发机做静态 GitHub Actions 配置与 changelog 检查；本地不运行 Rust 构建、check 或测试；六平台 beta 构建完全交由发版 CI。
- 发版性能与产物瘦身效果待以 0.1.11-beta.2 为基线实测。

## [0.1.11-beta.2] - 2026-10-20

### 变更

- max 推理强度的输入框边框色对齐 Pi 当前内置配色：深色 `#FE5462`，浅色 `#FE7479`。
- 可选 `pi-main` 源码子模块更新至上游提交 `26293e74f`。
- 包含会话代码审查的彩色语言图标及深浅主题支持。

### 验证

- 已用 Pi 自身颜色解析器核对 max 色值，并检查输入框映射、改动范围、Rust 格式与 diff 空白。本地未运行 Cargo 构建或 Rust 测试套件；各平台构建交由发布 CI 执行。

## [0.1.11-beta.1] - 2026-10-14

### 新增

- **常驻 mcpeval daemon** — Eval MCP 桥接改为常驻 daemon（`mcpeval-mcp-facade`、OAuth、protocol、registry 与 web 模块），附带 daemon/OAuth 回归覆盖，不再按请求现起现灭。
- **模型标签带 provider** — adapter 在 Pi 模型标签中包含 provider，同名不同源的模型在选择器中可区分。

### 变更

- 静态集成上游 Grok `2bdd1d6a`（七个 monorepo sync：daemon/Remote Control 运行时、结构化 MCP、permission-rule 抽取、memory/workflow API、plan/queue/subagent UX），在融合 Pager 层重放 fork 接缝与上游 API 迁移，并补回被上游合并丢掉的 `xai-grok-shell` workspace 依赖。
- Windows 构建将 `find-msvc-tools` 升至 0.14，以支持 `FILE_ATTRIBUTE_TEMPORARY` 类型。

### 修复

- 恢复上游合并中丢失的子代理目录面板链路与 `ActivePane::Catalog` 分支。

### 验证

- 本次为测试构建，不做六平台正式发布；mcpeval daemon/OAuth 与 adapter 模型标签 suites 随提交加入。平台二进制交由后续 beta tag。

## [0.1.10] - 2026-10-06

### 新增

- **工具追踪快捷键提示** — 当选中的折叠条目带有工具调用追踪（tool traces）时，底部快捷栏现在显示 `← trace`（vim 模式为 `h trace`），与既有的「← 打开工具追踪弹窗而非折叠」行为对应；无追踪的条目不显示该提示。

### 变更

- 将 0.1.10 beta 线（beta.1 至 beta.10）提升为正式版：首个 0.1.10 稳定版沿用 beta 标签相同的六平台产物与安装脚本。

### 修复

- **Codemode 卡片支持回车打开全屏查看器** — codemode 工具卡片此前被排除在块查看器入口之外，回车（以及选中框 ↗ 按钮、查看器内 ←/→ 卡片切换）完全无响应，尽管卡片自身的预览就写着 "press Enter to view"。现在专用查看器展示完整脚本、全部嵌套调用（参数不截断、含错误文本）与完整脚本输出。
- **恢复会话的工具卡片显示 0ms** — 会话回放时每个工具调用的 start 与 completion 在同一批内先后到达，本地计时只量到批处理延迟，所有工具卡片都显示 0ms。回放完成的时长改用事件自带的 agent 时间戳差（与 Tool trace 查看器显示的 Started/Updated 同源）；实时完成的计时保持单调时钟不变。
- **Codemode 嵌套调用时长被静默丢弃** — Pi 上报的 `durationMs` 是 `performance.now()` 的小数毫秒（如 `12.94…`），按整数解析会整行丢弃；嵌套调用行现在四舍五入到最近的毫秒。
- **无工具调用的 Eval cell 一律正常渲染** — 从未调用 host 工具的 Eval v2 cell 现在总是渲染为正常 Eval 卡（源码 + 输出），不受 effects-first 设置影响；在 Eval-v2-only 下也不再因没有 effect 行而整个消失。扩展在结果 details 中记录每 cell 的 host 工具调用数；旧扩展的 payload 保持原有行为。

## [0.1.10-beta.10] - 2026-09-30

### 新增

- **Pi Codemode 原生渲染** — Pi `codemode` 工具调用现在渲染为专属的 Grok Pager 卡片（Pi 风格）：语法高亮的脚本、嵌套工具调用列表（实时状态/耗时/费用，含不产生工具行的 `models.*` 分类调用费用）以及剥离 header 的脚本输出与完整输出落盘提示。adapter 会抑制嵌套调用的独立原生卡片行，使实时会话与 `/resume` 回放呈现一致的卡片。

### 修复

- **`pi_eval_v2_only` 下 `pi_eval_v2_display_mode = "legacy"` 完全无效** — adapter 在 Pager 拿到顶层 `eval` 卡之前就丢弃了它，legacy 的源码/结果渲染器因此无内容可渲染。现在 adapter 读取与 Pager 相同的 `[ui]` 配置键，`legacy` 时保留该卡片，`effects` 仍隐藏卡片、只显示嵌套 effects。live 与 `/resume` 回放共用同一判定，恢复会话不再与实时不一致。

- **eval-pi-mcp 的 URL 从未展示** — binding/URL 通知在 Pi `session_start` 时发出，与宿主 bootstrap 窗口竞争；Pager 会静默丢弃在任何 agent 视图出现之前到达的 `info` 通知，导致 MCP 实际已运行（每次启动都签发 binding ID）但用户始终看不到 URL。现在 Pager 会把先于首个 agent 视图到达的 info 通知排队，并在视图就绪后作为持久 system 块补投到 scrollback；扩展同时把活跃 binding 持久化到 `~/.grok-pi/eval-pi-mcp/binding.json`（0600，关闭时清除），通知文本也指向该恢复路径。

### 验证

- 发布验证通过 96 个 `grok-pi` bin 测试、189 个 `pi-grok-adapter` 测试、`grok-pi` bin 的 `cargo check`、两个相关 crate 的 rustfmt、changelog 自测与 beta.10 段严格提取，以及 `git diff --check`。发布前置编译修复：codemode 相关提交入库时未通过构建 —— `tool_usage.rs` 与 `verb_group.rs` 中 `Eval`/`Codemode` 合并分支的绑定类型不一致、缺少 `CodemodeToolCallBlock::with_error`、adapter codemode header 剥离函数的 `Option<&str>` 解构错误。

## [0.1.10-beta.9] - 2026-09-30

### 新增

- **Web Config 配置工作台** — `/pi-config web` / `/pi-models web` 支持完整中英双语、响应式布局、全局搜索、当前/默认模型摘要、明暗主题、Provider/Model 复制与高级字段、资源路径编辑、翻译后的 Grok/F2 选项、分组 Pi 设置以及显式暂存/保存与冲突反馈；保留原回环鉴权和独立配置根。
- **合入 PR #10（kyrosle）：Remote TUI 输入所有权** — 修复 Shift/Ctrl/Alt/Super 修改键事件丢失、输入误入聊天栏、组件焦点/生命周期以及键盘消息乱序；传输元数据按实例隔离，并补充测试。
- **可选 Pi Codemode** — F2「Built-in tools」新增默认关闭的 `codemode` 开关；启用后，grok-pi 会在下一次会话显式加载 Pi 的 `builtin:codemode` 扩展，CLI 工具排除规则仍保持最高优先级。

### 变更

- **Pi 基线** — grok-pi 现在要求 Pi `0.99.0+`，与内置 Codemode/MCP 基线一致；不再支持 Pi `0.84.3`。
- 继承 `v0.1.10-beta.8` 的 Eval v2 MCP、绑定 ID + URL 密钥、图片 Resource 与可选 npm `tokenizers` 统计。`beta.8` 的二进制构建已经取消，三项功能统一由本 `beta.9` 预发布版本交付。

### 修复

- **手动发布已有 tag** — `workflow_dispatch` 重建已有 tag 时不再向 Releases API 传 `target_commitish`，避免触发 GitHub workflow-write 权限拒绝。

### 验证

- 联合 Rust Cargo check、Web Config / Remote TUI 的 18 项 Bun 测试、合成浏览器场景 34 项检查及 Eval / MCP 回归检查通过。
- 本次发布刷新额外通过 96 个 `grok-pi` bin 测试、生产 `xai-grok-pager --lib` check、Pi `0.99.1` `builtin:codemode` RPC 烟测、带 `--locked` 的 `grok-pi` Cargo 构建、changelog 自测、shell 语法检查、rustfmt 与 `git diff --check`。宽泛 Pager lib-test 仍被与本次发布无关的既有陈旧测试 fixture 阻塞；本地 `build.sh` 也会先在可选 `pi-main` 0.82.1 TypeScript checkout 中停止，但与 release 等价的 Rust 构建已通过。

## [0.1.10-beta.8] - 2026-09-29

### 新增

- **Eval v2-only MCP（默认关闭）** — 在 F2 中同时开启 `[ui].pi_eval_v2_only` 和 `[ui].pi_eval_mcp` 并重启，使用官方 TypeScript MCP SDK 在本地回环地址上开放现有 Pi Eval v2 运行时；会话通知显示唯一绑定 ID 及独立密钥 URL。外部 Agent 每次调用 `get_context`、`get_desc`、`execute_eval` 均须提交绑定 ID。会话切换或关闭后旧地址失效。
- 绑定 ID 由本地文件独占锁持久化分配且永不重复；Eval 结果以及内嵌 Pi `read` 生成的图片自动转换成绑定专属 MCP Resource，支持 `resources/list` 和 `resources/read`，不把图片 Base64 当作普通工具文本输出。
- **可选 `tokenizers` 统计** — 配合匹配模型的 `tokenizer.json` 统计 MCP 文本输入、输出 Token；缺少依赖或模型文件时明确返回 `unavailable`/null，不估算或冒充模型计费数据。配置方法见 `extensions/pi-grok-bash/README.md`。

### 验证

- 官方 SDK MCP 端到端、30 个并发及跨进程绑定 ID、实际 Eval v2 嵌套 `read` 图片、URL 鉴权与绑定轮换，以及既有 Eval v2.1 回归、Cargo check 均通过。首次使用需根据说明安装可选 npm 依赖和分词器文件。

## [0.1.10-beta.7] - 2026-09-25

### 修复

- 在 beta.6 构建取消后加固发版 CI：平台构建限时 90 分钟，并禁止失败构建上传多 GiB Rust 缓存，避免陈旧的失败缓存残留与 runner 时间无上限消耗。

## [0.1.10-beta.6] - 2026-09-25

### 变更

- 发版 CI 改为仅为较慢的 macOS 与 Windows 构建保留持久 Rust 缓存，避免六个约 2 GiB 的 target 缓存争抢 GitHub 按仓库配额的 Actions 缓存。

### 修复

- 修正 Pager 中普通工具调用参数渲染与子代理 stdout 处理，包括相关的 ACP session 路由行为与回归覆盖。

## [0.1.10-beta.5] - 2026-09-23

### 变更

- 补完近期的 Pi session follow-up 工作：通知投递、任务面板状态渲染、ACP session 处理、设置及相关 Pager/Shell 集成路径。
- 补记 follow-up 审计期间沉淀的 scheduler 命令用法与智能排序配置设计说明。

### 修复

- 加固后台任务完成通知的准入、排队、抑制、持久化与回放行为，扩展 deferred 与重复唤醒场景的回归覆盖。
- 细化任务面板与 session 通知的渲染/状态处理，使后台完成更新在活动、deferred 与恢复会话间保持一致。

## [0.1.10-beta.4] - 2026-09-12

### 变更

- 同步上游 Grok `37949780`，整合最新 Pager、Shell、sampler、workspace、protocol、auth/login 与 terminal 架构更新，同时保留 grok-pi 的 external-agent 集成接缝。
- 在上游合并中继续保留 grok-pi workflow backend、External/Pi session 路由、`.grok-pi` 项目隔离、compact instruction/context 双字段转发、嵌套子代理路由与 compaction timeline 行为。

### 修复

- 恢复上游合并时被错误删除的 grok-pi tool-hook 渲染模块，包括 hook 状态数据、行内汇总、展开详情、stop-hook 汇总和对应测试。
- 修复 upstream `RowStyle` 重构合并后 Settings row 残留旧变量/缺失样式初始化的问题，并恢复 restart/chevron 预期样式。
- 在 upstream renderer 重构后继续保留窄终端 collapsed tool-group 的 hook 计数尾缀。

## [0.1.10-beta.3] - 2026-09-11

### 修复

- Release changelog 自检现在可正确处理共享相同 core semver 的连续 prerelease 小节（例如 `0.1.10-beta.2` / `0.1.10-beta.1`），beta tag 不再在构建矩阵开始前因 range 自检断言而失败。

## [0.1.10-beta.2] - 2026-09-11

### 变更

- **浏览器配置 UI 模块化** — 注入式 Pi Web Config 配置台从单体 HTML 拆分为 CSS、主 app、i18n、UI 配置、models、resources、host settings 与 settings 模块，同时保持随机回环端口、token 安全边界与原生 host catalog 接线。
- Web Config 的宿主注入与 server 校验现在会显式打包并验证这些模块化 UI 资源，包括 JSON 结构校验与 script/style marker 安全检查；相关实现与设计记录一并进入本版本。

## [0.1.10-beta.1] - 2026-09-11

### 新增

- **stable / beta 更新通道** — `grok-pi update --channel beta|stable` 现在会把产品隔离的通道持久化到 `~/.grok-pi/config.toml` 的 `[update].channel`；默认仍为 stable，`grok-pi --version` 会显示当前通道。
- `grok-pi update --check --json` 现在输出解析后的 `channel`；beta 用户可跟踪合法的 `-beta.N` GitHub prerelease，同时在 semver 更高时继续升级到新的正式版。

### 变更

- 带 `-beta.` 的 release tag 现在由现有 6 平台 GitHub Actions 发布流程标记为 GitHub prerelease；stable tag 继续保持普通 release 行为。
- 通道感知安装会从目标 release tag 精确获取 `install.sh` / `install.ps1`；安装器支持 `GROK_PI_VERSION=v1.2.0-beta.1` 这类 prerelease 固定版本。stable 更新发现永远不会选择 prerelease。

## [0.1.9] - 2026-09-08

### 新增

- **浏览器配置台** — `/pi-config web` 与 `/pi-models web` 由注入的 `pi-grok-web-config` Pi 扩展在浏览器中提供资源管理、provider/model 编辑与 F2 设置：随机回环端口、每次启动一次性 token、`Host` 校验、结构校验 + 原子写入，界面中/英随浏览器语言自动切换。不带 `web` 参数时两个命令仍打开原生 Pager 模态。
- Transcript 中的用户消息 block 现在可以用 Markdown block viewer 打开。

### 修复

- Tasks-pane 的 view 按钮处理现在会先释放 hit-test 借用再打开后代 subagent，修复 Subagents V2 残留的 release 构建借用检查失败。
- 原始 Tool Trace 查看器现在会把 `Vec<u8>` 工具载荷（`BashOutput.output`、`GrepSearchOutput.stdout`/`stderr`）解码回文本，命令输出不再渲染为一串 ASCII 字节值。
- Remote TUI 键盘 repeat/release 处理对齐 Pi 的焦点组件分发语义，修复桥接上的按键重复问题。

## [0.1.8] - 2026-09-05

### 修复

- Release 构建现在会导入后代 Tasks-pane 解析器所需的嵌套 subagent 元数据类型，修复导致 `v0.1.7` 无法发布的跨平台编译失败。

## [0.1.7] - 2026-09-04

### 新增

- Subagents V2 现在把稳定的层级 agent 身份与 parent/team 元数据持久化到每会话 sidecar，嵌套团队可在会话重载后存活，并能在存活的 Pager 进程之外重建。
- 根 Pager Tasks pane 现在渲染完整的递归 subagent 层级；子 AgentView 保持既有的直接子级焦点展示。
- Pi Session Manager 集成可从子会话 sidecar 递归重建已持久化的 Grok Pi 团队。

### 变更

- 嵌套 subagent 路由现在遵循直接的父 AgentView/会话边界进行实时更新、导航、取消与对账，不再假设每个 subagent 都直接挂在根上。
- Pager 深层级行支持与直接子级相同的状态覆盖、打开/查看动作、键鼠导航与 kill 行为。

### 修复

- 取消深层嵌套的 subagent 现在会通过其实际父会话发送 RPC，并递归清理 pending-kill 状态，包括 `NothingLive` 对账路径。

## [0.1.6] - 2026-09-03

### 新增

- `/subagent-history` 现在打开 Pager 原生的可搜索历史选择器，展示持久化的 subagent 状态、类型、turn/工具计数、前台/后台模式与模型元数据，同时保留扩展自有的 transcript 加载。

### 变更

- Subagent `maxTurns` 改为软性收尾阈值：达到后只发送一次总结提醒（在可行时），不再禁止完成或验证任务所需的额外工具调用。
- Release 构建按 target 缓存本地 workspace crate 并保留失败构建的缓存状态，减少跨 release tag 的重复编译。

### 修复

- 关闭或取消原生 subagent 历史选择器时现在会显式 resolve 挂起的 Pi 扩展 UI 请求，避免孤儿反向请求。

## [0.1.5] - 2026-09-01

### 修复

- 终端原生光标着色重新跟随活动主题的 `accent_user`（OSC 12），保持 stock Grok 行为；软件 prompt 光标继续使用面向可读性的浅色主题配色。
- Release tag 现在会在构建矩阵开始前校验对应 changelog 段，格式错误的 release notes 会在昂贵的分发构建开始前失败。

## [0.1.4] - 2026-09-01

### 修复

- Enter 不再打开原始 Tool Trace 查看器；请使用 Left Arrow/Collapse 动作查看折叠的工具 trace。

## [0.1.3] - 2026-08-31

### 新增

- Unix 与 Windows 安装器新增 `pig` 短别名，与现有 `pi-grok` 一并指向 `grok-pi`。
- Windows 现已在 grok-pi 原生工具/设置表面暴露内置 PowerShell 工具。
- Windows 现已开放 Plan mode 命令及相关原生 Pager 交互入口。
- F2 设置新增运行中 turn 的取消键选择，可在 `Esc` 与 `Ctrl+C` 间切换，实时生效并持久化为 `[ui].cancel_turn_key`。
- macOS 下 `Opt+Shift+V` 可强制把剪贴板文本保存为临时附件；Read 工具打开图片文件时，在支持 Kitty/iTerm2 图形协议的终端中可直接在 block viewer 内显示图片。

### 修复

- Pi RPC 扩展对话框现在保持 Pi 原生取消语义：`Esc` 会直接取消阻塞对话框，文本输入/编辑态下 `Ctrl+C` 也会直接取消，不再把对话框 park 到 Pager scrollback。
- 取消运行中的 turn 现在会中断前台 Bash/Eval 工作，不再让工具进程脱离 Pager 状态继续运行。
- 浅色主题下，原生与软件 prompt cursor 统一使用主题正文色，避免从深色主题切换后仍残留突兀的高对比 accent cursor。
- Timeline 侧栏把持久化 compaction summary 作为一等 marker，支持摘要预览并可直接跳到压缩边界。
- 由 assistant 模型片段产生的 tool usage 会保留到实时与 replay 的 ACP tool call，不再在工具执行前丢失。

### 变更

- grok-pi 会先进入原生 Pager 首屏，再在 Pager 启动表面之后完成 Pi RPC、兼容性检查与 extension self-heal，避免 bootstrap 阻塞终端首屏。
- 完成的 Plan-mode 文档改存到 session 的 `plans/` 目录，并在审批前规范化为带 session、model、cwd 与 overview 的确定性 YAML metadata。
- 大段粘贴确认默认改为保存成临时附件，同时保留显式的“Paste normally”选项。
- 折叠的同类工具组可通过现有 hover popup 查看成员详情，无需先展开 transcript 中的整组调用。

## [0.1.2] - 2026-08-25

### 新增

- 可选启用的 **Subagents V2 团队协作**：支持可配置 agent 定义、内置 implementation/research/review 团队、team-aware runtime 与 transport、配置 UI、兼容性测试，以及中英文使用/架构文档。
- Eval Bridge v2 新增语言选择器：`[ui].pi_eval_v2_language = "js" | "py" | "all"`（默认 `js`，需重启）；Python 与 JavaScript 共用同一套 host-RPC、skills、completion、store/load 与 task 契约。
- Eval v2 后台任务与 Bash 对齐：支持显式后台、达到共享最大等待阈值后自动由前台转后台、`get_task_output` / `wait_tasks` / `kill_task`、模型输出限长与完整输出临时文件。
- Eval v2 新增实时 display mode 控制，并接入原生 settings 与 slash-command 路径，无需重建 extension runtime 即可调整展示方式。
- Timeline 消息使用稳定时间戳，hover 时显示完整日期；行重新渲染后仍保持同一消息时间。
- Todo 拆分为可配置 V1/V2 runtime，并提供跨版本迁移与兼容性覆盖，升级行为时不会丢弃已有任务状态。
- 基于 manifest 的扩展 UI 注册：内置 Pi 扩展可在 `grok-pi.json` 中声明 F2 category/section/order，宿主自动导入到原生设置表面。
- 新增 grok-pi leader 生命周期的 CLI 管理命令。

### 修复

- Recap 与 `/btw` 桥接流量不再泄漏进 agent loop context：两个扩展的摘要、delta 和答案一律通过 `appendEntry` 写入 custom entry（不再产生 custom message），adapter 解析对应的 `entry_appended` 事件，并由 `context` hook 把旧会话中 sendMessage 时代的遗留条目从 LLM context 中剔除。
- `tools.describe(name)` 在 JavaScript REPL 中会深层展示嵌套 tool schema，不再把 `properties` 折叠为 `[Object]`。
- Bash `timeout: 0` 现在统一表示“不设置超时”，与 Eval v2 的 escape hatch 语义一致；嵌套 `tool.bash(...)` 不再因 0 值触发校验失败。
- Eval v2 前台任务自动转后台后会立即补充新的前台 kernel，后续 cell 不再被已转后台任务阻塞；同时加固 task wait 与 timeout 默认值，减少前后台切换竞态。
- Eval v2 host-tool 投影与 palette 启动现在能正确保留注入工具目录，并补齐 Pager 原生渲染 input-only tool 所需的参数信息。
- Pi Bash 扩展不再为 Eval v2 注入工具编辑器注册 `F2`，因此不会再抢占宿主保留的原生 Settings 快捷键。
- PSM session 数据库发现、resume 与 search 路径改为跨平台解析，不再依赖单一平台目录布局。
- Steer row 会等待 safe point 再派发，避免排队 steering input 在不安全时机跨越 adapter turn 边界。
- Provider ID 含 `/` 的模型现在能正确解析，不再被错误拆成 provider/model 分隔结构。
- 大段粘贴确认改用原生 prompt dropdown；阻塞式 question card 会随所属 turn 一起取消，不再残留到 teardown 之后。
- Write/Edit hover popup 在鼠标停留内部时保持打开并支持滚动，检查较长工具详情时不会意外消失。
- Response stream 会在 turn teardown 前关闭，避免延迟 stream state 与完成流程竞态；同一轮 Pager 生命周期工作也扩展了 session review 导航。
- 本地构建不再要求机器上预先安装 Pi runtime，干净开发环境可直接进入构建流程。

### 变更

- Eval v2 `agent()` 明确为 blocking leaf；`background=true` 会快速失败，并发 leaf agent 通过 `parallel([...])` 执行。
- Eval v2 任务状态复用增强 Bash 相同的 Pager 原生 task channel 与统一等待/输出限制。
- 高价值内置 Pi bridge（auth、BTW、loop、recap、Remote TUI、rollback、shortcut、subagent 等 runtime）拆成职责明确的 TypeScript 模块与独立 host wrapper，缩小单体 extension entrypoint，同时保持原有行为。
- grok-pi 启动与原生设置改由 host/extension manifest 驱动，并将 runtime config、extension self-heal、host-feature registration 与 Pi subagent transport 从主二进制接线中拆分出来。
- Session review 导航、block viewer、timeline 交互和 tool-detail 检查针对长会话进一步打磨。
- 本地 Cargo 开发构建采用更快的 incremental 配置与共享 target 维护；仓库参考资料统一迁移到 `docs/`，并同步更新相关链接。

## [0.1.0] - 2026-08-21

范围：`v0.0.18` → `v0.1.0`（2026-08-18 → 2026-08-21）。Tag `v0.1` 与 `v0.1.0` 指向同一发布提交。

### 亮点

- **Pi 内置工具编排** — F2 与 resource policy 统一协调 Bash、Eval、Eval v2、Todo 及相关注入工具，不再依赖零散扩展准入。
- **Eval Bridge v2 基础能力** — 落地 host-RPC 设计、bundle 验证 harness、Bash/Eval 托管任务 runtime 与原生 Eval 展示改进。
- **可交互子代理** — Pager 子代理行补充生命周期投影与交互式 session 行为，同时继续由 Pi 拥有执行语义。
- **文件与 Skill 工作流增强** — 扩展文件搜索/预览、Ctrl-L 行内查看 `SKILL.md`、prompt/paste 处理及相关 Pi 文件交互。

### 新增

- Eval Bridge v2 设计记录、runtime 模块、demo/验证 harness、host-tool bridge、任务管理、prompt helpers 与文档。
- Pi 内置 Bash/Eval/Todo/tool policy 的 F2 控制与启动接线。
- 原生 Todo extension 与 grok-pi config skill 支持。
- 交互式子代理 session 表面、生命周期 metadata 与 background/idle-barrier 处理。
- Ctrl-L 行内 `SKILL.md` 预览以及更多文件搜索/粘贴交互路径。

### 修复

- Pi Bash 扩展注入现在会完整物化模块依赖闭包，避免 `Cannot find module './eval-tasks.ts'` 一类启动失败。
- Remote TUI 导航键不再通过 bridge 重复发送长按事件。
- Session/subagent 投影、prompt dispatch 与工具渲染针对扩展后的 Pi runtime 表面进一步加固。

### 变更

- Bash 与 Eval 卡片采用更清晰的 Pager 原生格式和状态展示。
- Session-info usage 与多处 settings/modal 表面随新工具 runtime 控制一起打磨。
- 仓库指南补充 Pi RPC bootstrap / extension failure 的权威诊断流程。

## [0.0.18] - 2026-08-18

范围：`v0.0.17` → `v0.0.18`（2026-08-16 → 2026-08-18）。

### 新增

- 扩展 adapter cache metrics 与 session 信息，供 Context / Usage 原生表面使用。
- 补充 GoalHost 状态与 notification 处理，使原生 goal/status 投影更完整。
- 新增 tag 监控相关 release automation。

### 修复

- 加固 Pager ↔ adapter 边界上的 Context/Usage modal、cache graph 交互与 session-event 展示。
- 调整 user/session event block 与 scrollback state，以适配更新后的 session metadata 投影。

### 变更

- Context cache graph、usage modal、ACP session metadata 与 goal/status plumbing 同步扩展，保持 Pager 原生表面与 Pi 所有的 session state 对齐。

## [0.0.17] - 2026-08-16

范围：`v0.0.16` → `v0.0.17`（2026-08-15 → 2026-08-16）。

### 修复

- Linux ARM64 release 改为在 arm64 runner 上原生编译，不再从共享 16 GB x64 runner 交叉编译。此前大型 `release-dist` profile（`codegen-units=1` + thin LTO）会因 OOM 以 exit 143 终止，导致 `v0.0.16` 缺少 Linux ARM64 asset。

## [0.0.16] - 2026-08-15

范围：`v0.0.15` → `v0.0.16`（2026-08-09 → 2026-08-15）。

### 亮点

- **Pi 运行时自愈** — Pi RPC 子进程意外退出或心跳卡死后，grok-pi 可自动恢复、重新挂接当前 session，并收敛原本会悬空的后台 Bash 状态。
- **grok-pi 原生设置面板** — F2 改为打开分栏、可搜索的 grok-pi 设置面板，继续复用上游同一套 settings registry 与 Action。
- **更稳的上游整合** — 同步 Grok Build 至 `e5fd481`，同时恢复合并时丢失的 Pi-Grok 测试适配、Edit coalescing 与 `/fork` 选择器输入接缝。

### 新增

- 按类别/分区组织的 F2 标签页设置面板，支持跨标签搜索与固定描述区。
- 大幅扩充内置 Pi theme 目录并刷新主题资源。

### 修复

- Pi RPC 意外退出与 heartbeat 卡死进入有上限的自动恢复；主动 teardown 仍不会误触发恢复。
- 后台 Bash 终态通过独立状态通道投影并去重，RPC 丢失后完成/孤儿任务不再永久保持运行动画。
- cancel idle probe 在 `await` 后重新确认 ownership，旧取消快照不再覆盖刚启动的 Goal successor turn。
- 恢复 `/fork` 选择器键盘与鼠标输入路由，包括 Enter/Esc、`j`/`k`、Ctrl+C 取消逃生口与 Ctrl+Q 放行。
- 恢复上游抽离测试模块中的 grok-pi 适配，并重新接上 Edit coalescing 调用点。
- 适配本轮上游同步带来的 theme、event loop、settings 与 workflow API 变化。

### 变更

- Grok Build 同步至 `e5fd481`，继续保留已声明的 Pi-Grok 窄接缝与产品隔离规则。

## [0.0.15] - 2026-08-09

范围：`v0.0.14` → `v0.0.15`（2026-07-31 → 2026-08-09）。

### 亮点

- **持久 BTW 历史** — 成功的 `/btw` 答案保存为 Pi 自有 custom entry，`/btw-history` 无需再次调用模型即可把 active branch 投影到原生 Pager scrollback。
- **更易读的用户消息** — grok-pi 用户消息默认使用 Markdown 渲染，F2 可即时切换，同时支持持久化 prompt cursor 设置。
- **更安全的开发构建** — 共享 Cargo 输出加入受控并行、过期增量缓存维护和可配置剩余空间门禁。

### 新增

- Active branch BTW 历史回放，包含问答去重、时间、request identity 与实际使用模型信息。
- external-only `[ui].pi_user_markdown`，默认开启；关闭后恢复经典可折叠纯文本。
- 持久化 prompt cursor 预设，或经过校验的单列自定义字符。
- Cargo 磁盘门禁与维护脚本，统一用于 build、verify、绑定生成和 stop hook 检查。

### 修复

- 取消流程抑制残留队列 continuation 事件，并等待连续稳定 idle 后再结束 Pager 状态。
- BTW 与 recap 请求跨 ACP 边界时保留配置的模型链和扩展参数。
- Session preview 滚动持久保存已钳制的底部偏移，鼠标滚轮后不再回弹。
- Pi skill discovery 继续归 Pi 所有，skill 设置与 `/reload` 无需重启 grok-pi 即可生效。

### 变更

- 整合 Grok Build `a422116`，同时保留已声明的 Pi-Grok 接缝。
- 项目文档与验证命令统一改用带门禁的共享 Cargo wrapper。

### 修复（2026-08-09）

- Pi RPC 子进程改由独立 exit-coordinator 通道持有，`kill()` 不再因 `Child::wait()` 阻塞关停。
- 每次 Pi bootstrap 都受 60 秒 deadline 约束，扩展启动卡死不再挂起 grok-pi；启动自愈已写入 `--help`。
- CLI 工具解析支持 `--tools=/--exclude-tools=`，且仅在无显式工具覆盖时才注入 tools 扩展。
- 恢复 review 弹窗的键/鼠标/粘贴路由（上游合并曾丢失 `handle_review_key`），Esc/q 关闭与点击聚焦恢复可用。

### 变更（2026-08-09）

- 默认关闭增量编译，共享 Cargo target 硬上限 64 GiB（`CARGO_TARGET_MAX_GIB`）；maintenance 先清遗留 incremental 缓存，超限再回退 `cargo clean`。磁盘门禁实时执行上限，单次 Cargo 调用无法撑爆共享 target。

## [0.0.14] - 2026-07-31

范围：`v0.0.13` → `v0.0.14`（2026-07-30 → 2026-07-31）。

### 亮点

- **Pi 原生交互打磨** — 支持运行时模型映射、强化 ask-user 响应、Context 会话成本、工作流目录稳定性、可配置 Thinking 边框及提示词光标。
- **Remote TUI 对齐** — `ctx.ui.custom()` 默认继续以内联方式呈现，并支持 Pager 原生 overlay、尺寸/位置元数据以及 Kitty 重复/释放按键序列。
- **EditTool review** — external-only F2 开关可在宽终端并排显示 EditTool diff，窄终端自动回退 unified；code review 保持 unified 双 gutter 布局。

### 新增

- EditTool 并排渲染：old/new 两列、`-`/`+` 标记、全屏 viewer、patch-copy 保留，以及默认关闭的 **Side-by-side edit diffs** 设置。
- Remote TUI overlay 定位、宽高约束、锚点、偏移和重复/释放输入转发。
- 可配置 Thinking 边框颜色和提示词光标外观。
- Context 信息中的会话成本和运行时 Pi 模型映射。

### 修复

- Pi `ask_user` 响应处理，以及失效/重复的会话 handler。
- 目录 reload 期间的工作流可见性，以及意外准入 `pi-open-tui` renderer。
- Native verifier 对声明的 EditTool renderer 接缝进行准确计数。

### 变更

- 同步 Grok Build 至 `dd04f39`，同时保留 Pi-Grok 的原生 Pager 接缝。

### 说明

- EditTool 并排 diff 由 Pager 所有，仅 external-only、进程内生效且默认关闭；窄终端和 code-review 表面继续使用原生 unified renderer。

## [0.0.13] - 2026-07-30

范围：`v0.0.12` → `v0.0.13`（2026-07-28 → 2026-07-30）。

### 新增

- **Q&A 桌面通知** — 已启用的原生 `ask_user_question` 在 grok-pi 失焦时抵达，Pager 会尽力发送原生桌面通知。F2 → Agent → **Q&A desktop notifications** 可即时控制，默认开启，且不影响 Q&A 工具准入开关。

### 修复

- **外部 ACP 启动噪声** — Pager 所有的认证管理器不再为 grok-pi 产品隔离的 external profile 记录预期缺失的 Grok 认证文件诊断。

---

## [0.0.12] - 2026-07-28

范围：`v0.0.11` → `v0.0.12`（2026-07-25 → 2026-07-28）。

### 亮点

- **原生 Pi 模型管理中心** — 在 Pager 弹窗内管理 `models.json`，保存后热更新 Pi，无需重启会话。
- **产品导览与 Herdr** — grok-pi 专属 18 篇导览，以及可选启用的原生 Herdr 生命周期桥接。
- **更安全的产品边界** — 仅当 recap 桥接实际加载时才声明该能力；未加载的桥接命令会明确报错。

### 新增

- **`/pi-models`**（别名：`/model-config`、`/models-config`）：原生 Provider → Model → Detail 三栏管理 Pi `models.json`，支持搜索、新建/克隆/编辑/删除、校验、外部修改冲突检测、备份与恢复。保存复用 Pi 官方 reload；激活模型仍走 typed ACP `session/set_model`。
- **grok-pi 教程 profile**：`/tutorial`、`/tour`、`/onboarding` 现在提供 18 篇产品专属内容，覆盖 Pager 原生表面、Pi 能力、可选桥接及边界，不再复用 stock Grok 文案。
- **Herdr 生命周期集成**：F2 中可控制、需重启的 **Pi Herdr integration** 注入宿主拥有的扩展，上报根 Pi 会话身份及 working/blocked/idle 状态；在 Herdr 外无副作用，`[ui].pi_herdr = false` 可关闭。
- **子代理会话隔离**：子代理 session 文件创建在父 session 目录下的 `subagent/` 树中。

### 修复

- **Recap 与桥接命令** — 仅当注入扩展存在时声明 session recap；拒绝调用未加载的桥接命令，并阻止并发 recap 请求。
- **Thinking 流式渲染** — 剥离完整 ANSI 控制序列，并跨 chunk 保留未完成序列，避免终端转义码泄漏到 Thinking 文本或 Rust fence 中。
- **启动噪声** — 不再向 stderr 打印成功的 Pi host 版本检查。

### 变更

- 依照“先 changelog、后隔离同步”的流程整合 Grok Build `47348d1`；保留 Pi-Grok 窄接缝，并为 linked worktree 复用 Cargo target。
- README、功能矩阵、架构记录及中英文 Herdr 使用指南同步说明新产品表面与可选启用策略。

### 说明

- 模型管理中心刻意不伪造 enabled/disabled 状态：模型可用性和认证仍归 Pi 所有。
- Herdr 与 recap 桥接的扩展准入设置变更后，需要完全重启才能生效。

---

## [0.0.11] - 2026-07-25

范围：`v0.0.10` → `v0.0.11`（2026-07-25）。

### 修复

- **发布完整性** — 纳入 bash run-display 集成所需的本地 Pager appearance、settings、router 与 renderer 源码，确保所有发布目标能从 tag checkout 完整编译。

## [0.0.10] - 2026-07-25

范围：`v0.0.9` → `v0.0.10`（2026-07-24 → 2026-07-25）。

### 修复

- **会话替换崩溃** — shortcut-manager 不再在会话重载、fork 或切换后，通过延时回调保留失效的 Pi extension context。
- **Pi RPC 诊断** — 完整子进程 stderr 追加写入 `$GROK_HOME/logs/pi-rpc-stderr.log`，终端错误表面窄时仍保留未裁切的 Node stack trace。

## [0.0.9] - 2026-07-24

范围：`v0.0.8` → `v0.0.9`（2026-07-22 → 2026-07-24）。

### 亮点

- **透明主题波浪 accent 恢复** — 工具运行 / Thinking 左侧 `┃` 呼吸动画在 `pi:transparent` 等主题下不再冻成静态色
- **会话表面** — Context 缓存图、`/review-session` / `/review-message`、会话树地图
- **原生桥接（F2，多数默认关）** — 原生问答 QuestionView、`/btw`、`/loop` 调度
- **Adapter 对齐** — 每条 ACP 通知打 `promptId`；bash/Execute 中途 `output_delta` 流式输出
- **上游** — 合并 Grok Build `a5727c5` 并保留 Pi-Grok 窄接缝；合并后丢失接缝已回补
- **Windows / 多架构安装** — 可靠解析 Pi host shim；安装与 Release 覆盖 macOS / Linux / Windows 的 x86_64 + aarch64

### 新增

#### Context、Review、树

- Context 弹窗 **缓存图**（F2 `[ui].pi_cache_graph`，默认 **开**）：adapter 从 Pi `get_entries` 投影 `cacheMetrics`；视图 `0/1/2/3`，`s` 排序，`e` 导出，`r` 刷新 — 不走 `ctx.ui.custom`
- **`/review-session`**、**`/review-message`**：原生 Pager 审查弹窗（文件列表 + BlockViewer diff）；F2 `review_file_tree` 默认 **关**；弹窗内 `t` 切换树形
- 会话 **树地图** 表面，便于分支方位（与既有 Session Tree 导航并存）

#### 扩展桥接（F2 / 注入，多为可选）

- **原生问答** — F2 `[ui].pi_ask_user_question`（默认 **关**，需重启）：`ask_user_question` → `x.ai/ask_user_question` → 原生 QuestionView；控制目录回写答案。冲突包见 `assets/native_feature_conflicts.toml`（可用 `$GROK_HOME` / 项目目录覆盖）
- **`/btw`** — F2 `pi_btw`（默认 **关**）：旁路提问经 adapter `x.ai/btw` + `pi-grok-btw`（不映射 juicesharp 覆盖层）
- **`/loop` 调度** — F2 `[ui].pi_loop`（默认 **关**，需重启）：`scheduler_create` / `delete` / `list` → 原生 `ScheduledTask*` / tasks pane；仅会话内（无持久 loop 子代理）
- Slash **`getArgumentCompletions`** 桥接：扩展命令（如 `/gapp`）可填充 Grok 参数下拉；`/model` 补全与 Pi `provider/id` 对齐
- 实验性 **rust-tui bridge**（本 tag 仅注释清理）；shortcut-manager / remote-tui 快照归档至 `extensions/_archived/`

#### Adapter / 队列 / 工具流式

- 每条 live ACP **`SessionNotification._meta` 打上客户端 `promptId`**，Pager 的 prompt-id gate 与 turn 铬条与 stock Grok shell 一致
- 主 `session/prompt` 时 **固定 `runningPromptId`**（`QueueMirror::set_running`）；在首个 Pi 事件前再广播，便于队列 adoption
- Pi 递增全文 **`partialResult` → `BashOutput.output_delta`**，Run/bash 卡片中途流式刷新，而非仅结束时跳变

#### 资源、遥测、网站

- 项目级 **resource policy** 与崩溃自愈报告路径
- **`tools/ext-crash-telemetry`**：扩展崩溃上报 CLI + Cloudflare Worker + dashboard（可选运维工具）
- 网站：**静态导出** 部署 GitHub Pages；`basePath` 下 `/docs` 链接可用；中英文档字典扩充

#### 平台

- Windows：将裸 `pi` / `pi.cmd` 解析为绝对路径（PATH + pi-node/npm）；经 `cmd.exe` 拉起 `.cmd`；版本探测后回写 `args.pi_bin`
- 安装与 Release：macOS / Linux / Windows × x86_64 + aarch64

#### 上游

- 合并 Grok Build **`a5727c5`**；写入 `docs/upstream/UPSTREAM_CHANGELOG.md`；验证后更新 AGENTS `base`
- 合并后 **窄接缝回补**（render / effects / shortcuts / shell ops 等）

### 修复

#### 透明主题波浪 accent（用户可见回归）

- **根因：** 透明 / 终端原生主题将 `Theme.bg_base` 设为 `Color::Reset`。运行中 accent 调用 `blend_color(bg, accent, wave_brightness)`；旧实现对 `Reset` 返回 `None`，调用方 `unwrap_or(accent)` → **每帧同一实色**（主观「完全没有呼吸」）
- **修复：** `blend_color` 仅在插值时将 `Reset` 映射为合成深色 canvas `(0x12, 0x12, 0x18)`（页面仍透明，不强制铺不透明底）。命名 ANSI 色仍不可 blend
- **回归测试：** `test_blend_color_reset_base_keeps_wave`
- **附带：** `EntryRenderer` 在 `entry.is_running` 时，即使 block `accent()` 为 `None`（Collapsed 默认）也强制 `accent_running` 动画

#### 其他

- Resume：全文搜索、fork 树、预览模式、快捷键提示
- `a5727c5` 整合后的接缝回补
- GH Pages `basePath` 下文档链接
- rust-tui-bridge 注释噪声清理

### 变更

- FEATURE_MATRIX / README（中英）与 session tree、review、queue、问答、btw、loop、cache graph、notify 行为对齐
- 多行 info 通知优先 **scrollback `SystemMessage`**（对齐 Pi `showStatus`，避免仅 toast 丢失）
- 文档启动路径简化为 **`grok-pi` / `pi-grok`**
- `.gitignore`：本地 fabric mesh 运行态
- 上游流程：先 changelog，再隔离 merge + 窄接缝 reapply

### 说明

- 依赖注入扩展的 F2（**ask-user / btw / loop / workflows / goal**）开关后需 **完全退出并重启**
- 透明主题：波浪仅用合成 canvas 做明度调制，UI 仍保持宿主透明
- 排查笔记（可选）：`docs/investigation/breathing-animation-debug.md`
- 自 **0.0.8** 升级：无额外迁移；透明主题用户无需换主题即可恢复呼吸
- GitHub Release 说明默认仍从 **0.0.6** 起累计章节（`scripts/extract-changelog-section.py`）

---

## [0.0.8] - 2026-07-22

范围：`v0.0.7` → `v0.0.8`（2026-07-21 → 2026-07-22）。

### 新增

#### 产品状态隔离

- 默认用户目录改为 **`~/.grok-pi`**（`$GROK_HOME`），不再与 stock Grok 的 `~/.grok` 共用。
- 默认项目配置树改为 **`<repo>/.grok-pi`**（`$GROK_PROJECT_DIR`）；统一通过 `xai_grok_config::project_config_dirname()` / `project_config_dir` 解析。
- 启动时在任何库通过 `OnceLock` 固定 `grok_home()` 前注入 home 与项目目录名。
- **`grok-pi migrate-home`**：从旧 `~/.grok`（或 `$GROK_LEGACY_HOME`）复制 allowlist 文件，支持 `--status` / `--dry-run` / `--force` / `--from` / `--into` / 可选 `--include-auth`。
- 目标 home 为空且 legacy 有数据时安全执行一次 **自动迁移**，并写入 `.migrated-from-legacy` 标记。
- 默认**不双扫描** stock `~/.grok` / `<repo>/.grok`，保持真正的产品隔离。
- 无环境变量的单元测试仍保持 stock `.grok` 默认值，避免破坏上游风格测试。

#### Pi Workflows（Rhai，F2 默认关闭）

- 复用上游 **`xai-workflow`** 引擎与 shell orchestration；**SpawnBackend** 可插拔（默认 `Grok`，grok-pi 使用 `Pi` bridge）。
- Adapter 提供 `WorkflowHost`、`pi_workflow_backend`、ACP `x.ai/workflow/{launch,pause,stop}`、`x.ai/workflows/list` 与 `workflow_updated` 通知。
- 注入 extension + slash：`/workflow`、`/workflows`、`/create-workflow`（及命名脚本）；`__pi_workflow_*` bridge command 从目录中过滤。
- F2 **`[ui].pi_workflows`** 默认**关闭**，开启后需重启才能注入 extension。
- 项目 workflow 位于 `<repo>/.grok-pi/workflows`，用户 workflow 位于 `~/.grok-pi/workflows`。
- `/create-workflow` 是 Pager PassThrough 用户 prompt，不是 Pi skill。

#### Goal 模式（F2 默认关闭）

- F2 **`[ui].pi_goal`** 默认**关闭**，开启后需重启。
- 注入 extension：`/goal` + `create_goal` + `update_goal` 工具 + control file。
- Adapter **`GoalHost`** 状态机投影为原生 `GoalUpdated`（`goal_detail` / status bar）。
- Active goal 通过 `agent_settled` follow-up 继续执行，不等同于 shell 的完整 multi-agent classifier/planner/strategist 栈。

#### 导出 / 分享

- 默认开启 **`pi-grok-export`**：`/export-html`（Pi HTML 或 `.jsonl` 路径）与 `/pi-share`（private gh gist + pi.dev viewer）。
- Grok `/export` 继续导出 Markdown transcript，不引入第二套 TUI。

#### Website & CI

- `website/` 新增营销站与文档站（Next.js 15，中英双语 landing + docs）。
- GitHub Actions **`Website`** workflow 仅支持 `workflow_dispatch`；执行 `npm ci` + `npm run build`，上传 standalone/static/public artifacts。
- Release workflow 引入 **Swatinem/rust-cache**，加速多平台构建。

#### Session picker 与主题

- External Pi session picker 增加 **全文搜索**（`Ctrl+F`），搜索页独立于 catalog，每次切换都会重置状态。
- 透明主题 `pi:transparent` / `pi:transparent-light`：代码块使用终端默认背景（`Color::Reset`）；canvas 背景为 Reset 时用户消息增加**左侧 accent bar**。
- 更新透明主题 JSON 与 Pi theme map（`theme/pi/map.rs`）的 code/user surface 映射。
- 同步补齐 session load、jump、modal、welcome 与 overlay list 相关 Pager app/view/dispatch 接线。

#### Adapter / Queue（隔离波次前）

- `pi-grok-adapter` 更新 model/RPC/session/queue bridge：扩展 session catalog 字段、让 queue mirror 对齐 Pager optimistic dequeue，并加固后续 workflow/goal host 所需的 RPC client/session 路径。

#### 上游与工具链

- 同步 Grok Build **`3af4d5d`**（`SOURCE_REV` `0f4d7c91`）：包含新 **`xai-workflow`** crate、workspace permission/security 重构（exec-risk、auto-mode、hardened shell）、shell 工作目录迁移、doctor/terminal-setup 表面与 prompt-queue batching；完整列表见 `docs/upstream/UPSTREAM_CHANGELOG.md`。
- 新增 **`upstream-changelog`** skill（`.pi/skills/upstream-changelog/`）并写入 3af4d5d 首条结构化记录；AGENTS.md 明确“两阶段同步：先 changelog，再 merge”。
- `pi-main` 子模块推进至 earendil-works/pi `main` 的 `a5afc3f1`；拒绝子模块中的本地 dirty RPC 修改，只允许干净 pin。
- Release CI 使用 **Swatinem/rust-cache**；release notes 由 `scripts/extract-changelog-section.py` 从 `CHANGELOG.MD` 生成（strict，可选 `--since 0.0.6` 累计段 + 安装 footer），再追加 GitHub 自动 commit 列表。

#### 文档 / 法务

- 新增 queue architecture redesign 研究：`docs/issues/queue-architecture-redesign.md`、`queue-redesign-feasibility.md`（Pager-owned queue / 消除多层 reconcile，仅研究，未交付）。
- Isolation/workflow/goal Issue 归档到 `docs/issues/架构/` 与 `docs/issues/adapter/`。
- LICENSE 保留 SpaceXAI 上游 Apache-2.0，同时注明 Dwsy fork 修改版权。
- README / FEATURE_MATRIX / AGENTS 中英同步产品隔离、workflow、goal 与 export 行为。

### 变更

- Adapter model/RPC/session/queue bridge 对齐上游，并支持 workflow/goal host。
- Pager app logic、jump/session picker、views、dispatch、effects 与 `grok-pi` binary 接线加入 `pi_workflows` / `pi_goal` F2 gate 与 extension 注入顺序。
- `install.sh` / path helper 在相关路径上遵循产品隔离 home。
- Slash command registration 统一 external profile gate；`/doctor` 作为 Pager 原生 terminal diagnostics。

### 修复

- `pi-grok-bash` extension 与后台任务 kill 控制路径 `x.ai/task/kill` 对齐。

### 说明

- **`pi-main`** 源码不允许本地 dirty 修改；子模块只保留干净 pin。
- F2 **Pi workflows** / **Pi goal** 改动后需完全退出并重启，因为 extension 在进程启动时注入。
- 未提交 WIP（例如 `/review-session` polish）不属于该 tag，除非 cut tag 前已经落地。
- 从 **0.0.6** 升级时也应阅读 **[0.0.7]**（Plan mode、`/jump`、`/fork`/`/clone`/`/reload`、resource policy、Remote TUI、tree rollback、update proxy）；0.0.8 的 GitHub Release notes 默认包含两段。

---

## [0.0.7] - 2026-07-21

范围：`v0.0.6` → `v0.0.7`。（该版本曾从 changelog 中遗漏，后按 Git 历史重建。）

### 新增

#### Plan 模式（原生 Pager ↔ Pi）

- Pager 原生 Plan toggle 桥接到 adapter 所有的 `Inactive` / `Pending` / `Active` / `ExitPending` 状态机。
- Session 私有 `.plan.md` sidecar 与 `.plan-mode.json` 持久化。
- Active 时注入 tool gate，除 plan file 外阻止 `edit` / `write` / `bash`。
- Pi `exit_plan_mode` 映射到原生 `x.ai/exit_plan_mode` 审批表面。
- 按模式阶段使用 full/sparse system-reminder 前缀。
- **Ctrl+Shift+T** 切换 Plan mode；向 `/view-plan` 发布 plan file path。

#### Session 导航与树

- **`/jump`**：原生 turn picker，含 timeline preview、紧凑 `HH:MM` 时间与 viewport 恢复。
- External profile 下，空输入时 **double-Esc** 与 **`/rewind`** 打开 **SessionTree**（Pi tree navigation，不是 Grok destructive rewind）。
- SessionTree 选中行高亮对齐 Pi selection 语义。
- **Tree file rollback**（F2 `pi_tree_file_rollback`，external-only，需重启）：SessionTree `r` 预览、`R` 执行；write/edit checkpoint preimage 经 `pi-grok-rollback` + adapter `pi/session/rollback_preview|execute` 完成。

#### Pi Session 分支操作

- **`/fork`**（external）：RPC `get_fork_messages` → jump 风格 `ListOverlay`；`fork` 创建分支 session file；同一 agent 重新绑定 `sessionId` + `session/load` 回放；所选文本预填 prompt。
- **`/clone`**（external）：RPC `clone` 复制当前 leaf；同一 agent 重绑并 replay，prompt 清空以对齐 Pi。
- 非 external profile 保持 Grok peer-agent `/fork` 不变。

#### Reload、Hotkeys 与 Session 别名

- **`/reload`**：`__pi_reload` → `ctx.reload()`；streaming 或 compacting 时禁止；adapter 刷新 command/model catalog；Pager 重新发现 Pi theme 并重应用当前 `pi:*` 主题；toast 文案对齐 Pi interactive。
- **`/hotkeys`**（别名 `shortcuts` / `keys`）：打开原生 ShortcutsHelp modal，与 Ctrl+. 相同。
- **`/session`** 作为 `/session-info` 别名；payload 可包含 `session_file` + message/turn/tool-call 计数。

#### Resource Policy 与 CLI

- **Pi resource admission policy**（`ResourcePolicy`）：allow/block list + heuristic（例如阻止 `pi-tool-display`、custom header/footer），在 `grok-pi` 启动时执行。
- 启动按需关闭 Pi auto-discovery（`--no-extensions/skills/prompt-templates/themes`），仅通过显式 flag 注入 policy 允许的资源。
- Catalog discovery 对齐 Pi package auto-entry 规则；package dir 只展开声明的 entry，不扫描嵌套私有模块。
- `/pi-config` modal：All/Enabled/Disabled filter、policy view（`a`）、refresh（`r`）、Tab scope、扩展快捷键；F2 在 `pi_config` 上 Enter 可打开。
- CLI tool flags：`--no-tools` / `-nt` / `--no-builtin-tools` / `-nbt`、`--exclude-tools` / `-xt`，以及 `PI_GROK_EXCLUDE_TOOLS`。
- 一等转发 Pi 的 model、session、prompt、resource、tools、trust/network flags；`--` 后参数继续透传。

#### Remote TUI、Auth 与 Recap

- Remote TUI host 使用官方 Pi **`rpc-entry.js`** + extension mode facade（extension 看到 `ctx.mode=tui`，底层 transport 仍为 RPC），**不 fork Pi 源码**。
- `pi-grok-remote-tui` 增加 multi-select capability lab（header/footer widget、status、title、editor text）与 overlay stacking/restore。
- `pi-grok-auth` 修复 nested `openCustom` 导致 LoginDialog 被拆除的问题，补齐 `showOverlay` / `showAuthPrompt` / `prompt.signal`。
- `pi-grok-recap` 可通过 F2 `recap_mermaid` 启用 **Mermaid**；markdown cleaner 保留内部 mermaid fence，recap 正文用 Markdown 渲染。

#### Settings（external-only gate）

- `SettingMeta.external_only`：仅在 grok-pi / external profile 活跃时显示对应行。
- F2 新增 `pi_tree_file_rollback`（需重启）、`recap_mermaid`、`remote_tui_footer`。
- `EXTERNAL_AGENT_ACTIVE` atomic 在启动时根据 UI profile 设置一次。

#### Timeline / Theme Render

- Timeline rail glyph（chevron、粗/细横线、active/hover tick）提供 ConHost fallback；横向 stroke 对齐 Pi 视觉。
- `/reload` 后 Pi theme registry 执行 **`rediscover()`**。

#### 更新通道

- GitHub release discovery 增加 **JSP proxy** fallback（`jsp.dwsy.link`）以规避未认证 API rate limit，失败再回退 `api.github.com`。

### 修复

- 展开 Edit 卡片：仅在 viewport 内节流 redraw；优化 sticky-header cache 与 edit gutter 高度估算。
- Live-turn sticky suppress 与 Pi 对齐 spinner。
- 版本比较忽略 dirty prerelease，改用 `+dirty` build metadata，避免本地构建误报“有更新”。
- Package extension discovery 只展开 Pi auto-entry（manifest entry）。
- Bash task kill：`x.ai/task/kill` 通过 `runningTaskIds` 校验（`KillOutcome`）到达 Pi Bash extension。
- Widget 渲染对齐与 picker `label_color` 打磨。

### 变更

- Adapter：Pi RPC stderr ring buffer diagnostics 与 rustfmt 清理。
- 精简双语 README，更新 Remote TUI 文档/流程 demo。
- 吸收该时间窗内上游 monorepo 同步（见 Git 的 `Synced from monorepo` commits）。

### 文档

- FEATURE_MATRIX 增加 `/fork`、`/clone`、`/reload`、`/hotkeys`、`/session` 行。
- 增加 Resume preview 与 search 对齐 Issue 规范。

---

## [0.0.6] - 2026-07-20

### 新增

- Adapter 增加 PSM session catalog、丰富 metadata 与 tree editor text 支持。
- Session picker 支持排序、全部展开、丰富 metadata 展示与 tree navigation。

### 修复

- Model picker 高度限制在可用 viewport 内。
- Remote TUI paste event 正确转发。
- Subagent live traffic 改用 `appendEntry`，并简化 recap emit。

## [0.0.5] - 2026-07-18

### 新增

- 为 extensions、skills、prompts、themes 提供原生 Pi resource manager。
- Context visualization bridge 进入 Pager 原生渲染。
- 改进 session recap、timeline 与 Pi model selection 集成。

### 变更

- Welcome hero card 使用 `grok-pi` 名称、产品版本与 Pi 描述。
- Release build、update check 与 update install 只使用 `GROK_PI_VERSION`。

### 修复

- 上游 Grok `GROK_VERSION` 与 workspace version 不再影响 `grok-pi` 版本显示或更新比较。

## [0.0.4] - 2026-07-17

### 新增

- 点击 Context / `/context`：adapter 基于 Pi `get_session_stats` + message estimate 实现 `x.ai/session/info`，进入原生 `ContextInfoBlock`。
- Queue pane bridge：Pi `queue_update` 完整数组 → `x.ai/queue/changed`，使 optimistic dequeue 生效。
- 通过 `GROK_PI_VERSION` / git describe 注入产品版本，`--version` 不再显示上游 `0.1.220-alpha.*`。

### 修复

- message estimate 为空时 Context breakdown 不再把整个窗口计入 Reasoning/overhead，而是回退到 Messages。
- Session-info payload 省略 null Option 字段，降低 Pager 反序列化风险。
- 修复 Welcome / dashboard / session load 路径上的 Pi catalog 连续性。

## [0.0.3] - 2026-07-17

### 变更

- Update check/install 改为**仅 GitHub**（`Dwsy/grok-pi` release JSON + install.sh/ps1）。
- 删除 npm registry fallback（未 scope 的 `grok-pi` 是外部包，scope 包当时也尚未发布）。

## [0.0.2] - 2026-07-17

### 新增

- 原生 Welcome screen + Pi π block logo（默认启动；`-c/--continue` 继续会话）。
- Agent Dashboard 适配：`/dashboard` · Ctrl+\\ · Pi session catalog → dormant roster。
- 更新检查与安装：
  - 来源：GitHub `Dwsy/grok-pi` release JSON（npm fallback 在 0.0.3 移除）。
  - CLI：`grok-pi update`、`grok-pi update --check`、`grok-pi update --to 0.0.2`。
  - Welcome **Ctrl+U** 在 quit-for-update 后运行同一安装器。
- Welcome **Changelog** 在 GitHub 打开本文件。
- Welcome **Resume session** 使用原生 SessionPicker（Pi catalog）。

### 变更

- Welcome 对 Pi 隐藏 **New worktree**（没有 Grok worktree 产品路径）。
- Canonical GitHub repo 为 `Dwsy/grok-pi`。
- Release workflow 用 git tag 注入 `GROK_VERSION`。

## [0.0.1] - 2026-07-17

### 新增

- 初始 `grok-pi` composition：Pi JSONL RPC ↔ ACP adapter + Grok Pager TUI。
- 安装脚本与多平台 GitHub release packaging。
