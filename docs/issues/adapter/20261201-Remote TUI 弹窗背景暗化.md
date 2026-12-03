---
id: "2026-12-01-Remote TUI 弹窗背景暗化"
title: "Remote TUI 弹窗背景暗化（dim）对齐原生 Pager"
status: "todo"
created: "2026-12-01"
updated: "2026-12-01"
category: "adapter"
tags: ["workhub", "Remote TUI", "dim", "overlay"]
---

# Issue: Remote TUI 弹窗背景暗化（dim）对齐原生 Pager

## Goal

Pi RPC TUI（`ctx.ui.custom(..., { overlay: true })` 投影出的 Remote TUI 弹窗）打开时，背景与原生 Pager 弹窗一样暗下来，且弹窗内容保持清晰。

## 背景/问题

原生 Pager 的弹窗（如 `views/picker.rs`）在画 popup 前调用 `crates/codegen/xai-grok-pager-render/src/render/color.rs:371` 的 `dim_area(buf, area, theme.bg_base, 0.5)`：清空区域内所有 cell 的 modifier，再把 fg/bg 向 `bg_base` 混 50%；随后 `Clear` 弹窗矩形并重设 `base_style` 画边框内容。字符没有被清掉，只是变暗变平。

Remote TUI 走另一条路：Pi 侧 `extensions/pi-grok-remote-tui/host.ts` 的 `showOverlay` 只产出 `string[]`，经 RPC 投影为 `RemoteTuiOverlay.lines`（`app/app_view.rs:166`）。Pager 侧 `render_remote_tui_overlay_surface`（`app/agent_view/render.rs:194`）算好 `rect` 后直接 reset 矩形并画行，没有对背景做 dim。`RemoteTuiLayout`（`app/app_view.rs:211`）也没有 scrim/dim 字段。TS 侧 `theme.fg("dim", ...)` 只能改文字颜色，拿不到 Ratatui Buffer，做不了 cell 级混合。

结论：缺口在 Pager 的 overlay 绘制，不需要扩展 wire 协议。

## 验收标准 (Acceptance Criteria)

- [ ] WHEN `layout.overlay == true`、有 frame lines 且尺寸超过门槛，系统 SHALL 在绘制 frame 前对背景区域调用与原生 picker 相同的 `dim_area(buf, area, theme.bg_base, 0.5)`。
- [ ] WHEN frame 的宽或高不超过可用绘制区域 `area` 的 50%，系统 SHALL 不 dim；仅当 `rect.width * 2 > area.width` 且 `rect.height * 2 > area.height` 时才 dim。
- [ ] WHERE frame 矩形内，系统 SHALL 先 reset cell 再用 `theme.bg_base` 重绘，保证弹窗内容不被 dim 波及；`frame_occluder_rects` 登记行为不变。
- [ ] WHEN frame 为 inline（`layout.overlay == false`），系统 SHALL 保持现状，不对周围 scrollback 做 dim。
- [ ] IF 主题提供 RGB/Indexed 背景，THEN 背景 cell 的 fg/bg SHALL 可见地向 `bg_base` 混合；named ANSI/Reset 色被跳过的行为 SHALL 被明确记录，且不得破坏文字可读性。
- [ ] 增加 Pager 定向单测：断言 overlay 帧外背景 cell 被混合、帧内 cell 未被混合、inline 帧不 dim；不依赖真实终端截图。
- [ ] 更新 `docs/FEATURE_MATRIX.md` 的 Remote TUI 行为条目，并如实记录未运行的本地检查。

## 实施阶段

### Phase 1: 规划和准备
- [x] 定位原生 dim 实现与 Remote TUI 投影入口
- [x] workhub 搜索重复/已否决方案（无命中）
- [x] 实施前读取 `docs/NATIVE_GROK_TUI_ALIGNMENT.md`、`docs/FEATURE_MATRIX.md` 与 RSI skill 相关 seam

### Phase 2: 执行
- [x] 在 `render_remote_tui_overlay_surface` 中于 `rect` 计算后、reset 前插入带尺寸门槛的 `dim_area`（顺序与 picker 一致）
- [x] 补 Pager 定向单测覆盖 overlay dim / 帧内不 dim / inline 不 dim（未执行，见验证记录）
- [x] 检查 `recede_area` 降级路径是否适用于 profile 主题，记录结论（见实现记录）

### Phase 3: 验证
- [x] `git diff --check` 与静态审查（imports、buffer 顺序、occluder）
- [ ] 在线 Linux CI 手动派发 `pi-slim-linux-checks.yml`（`scope=fast`）；按项目规则不在本地跑 cargo
- [x] 确认 TypeScript 侧无需改动（`overlay` 布局字段已存在）

### Phase 4: 交付
- [x] 更新 `docs/FEATURE_MATRIX.md`
- [ ] 创建 PR 文档并关联本 issue
- [ ] 合并主分支

## 关键决策

| 决策 | 理由 |
|------|------|
| 触发条件用 `layout.overlay`，不新增配置键 | 与 Pi `ctx.ui.custom` overlay 语义一致；YAGNI，避免 speculative switch |
| dim 放在 Pager 渲染侧，不改 TS/wire | TS 组件只返回 `string[]`，拿不到 Ratatui Buffer；cell 级混合只能在这里做 |
| 复用 `dim_area`，不新写遮罩实现 | 与原生 picker 同一条路径，主题/ANSI 行为天然一致 |
| 对整块 `area` dim，再 reset 帧矩形 | 与原生 “dim → Clear → draw” 同序，帧自身不受影响，occluder 逻辑不变 |
| 尺寸门槛：宽和高均 > 可用区域 50% 才 dim | 小弹窗不暗化整屏；整数比较 `rect.width * 2 > area.width && rect.height * 2 > area.height` |

## 遇到的错误

| 日期 | 错误 | 解决方案 |
|------|------|---------|
| — | 暂无 | — |

## 实现记录（2026-12-01）

- `app/agent_view/render.rs` 的 `render_remote_tui_overlay_surface` 在 `remote_tui_overlay_rect` 算出 `rect` 后，用 `u32::from(...) * 2` 比较宽高是否都超过 `area` 的一半；满足时对整块 `area` 调 `dim_area(buf, area, theme.bg_base, 0.5)`，随后原有 reset + `set_style(surface)` + `set_line` 照常覆盖帧矩形。
- `frame_occluder_rects.push(rect)` 与 RSI 的 “reset covered cells / fill transparent span bg” 约束保持不变。
- `remote_tui_layout_tests` 新增 4 个用例：大帧 dim 背景且帧区被重画、小帧不动背景、宽而矮不 dim、inline 不 dim。
- `recede_area` 结论：未接入。原生 picker 只用 `dim_area`；named ANSI/Reset 色在 `blend_area` 中被跳过，但 modifier 被清空，profile 主题不会因此破坏可读性，行为与原生弹窗一致。

## 验证记录（2026-12-01）

- `git diff --check`：退出码 0。
- 静态审查：新增调用只用 crate 内已有的 `crate::render::color::dim_area`；dim 发生在帧 reset 之前，帧矩形仍被完整重画；测试模块沿用 `use super::*`，无新增 import 需求；`draw_remote_tui_overlay` 位于 draw 尾部，dim 作用于此前已画完的画面。
- 按项目规则未在本地运行 cargo；新增 4 个 Pager 单测尚未执行，结果待在线 CI。
- 在线 Linux CI 尚未派发，等待用户确认。
- TypeScript 侧确认无需改动：`extensions/pi-grok-remote-tui/layout.ts` 已输出 `overlay` 布局字段，wire 不变。

## 相关资源

- `docs/NATIVE_GROK_TUI_ALIGNMENT.md`（协议/UI 变更前置阅读）
- `docs/FEATURE_MATRIX.md`（Remote TUI 行为矩阵）
- `docs/issues/adapter/20261029-Remote-TUI鼠标事件对齐.md`（同类跨进程 UI 对齐）
- 代码：`crates/codegen/xai-grok-pager-render/src/render/color.rs:371`（`dim_area`）
- 代码：`crates/codegen/xai-grok-pager/src/app/agent_view/render.rs:194`（`render_remote_tui_overlay_surface`）
- 代码：`crates/codegen/xai-grok-pager/src/views/picker.rs:733`（原生调用样例）

## Notes

- 原生 `dim_area` 先清空 modifier（BOLD/ITALIC/UNDERLINE），再 `blend_area`；`blend_area` 注释明确 named ANSI 色会被跳过，RGB/Indexed 才混合。
- `recede_area`（同文件）是 profile/named 主题的降级方案：插 `Modifier::DIM` 并移除 BOLD。是否在本任务中一并接入，Phase 2 决定并记录。
- 原生全屏 modal 走 `draw_active_modal` 后 early-return，不画背景，因此不需要 dim；本 issue 只处理 Remote TUI overlay 帧。
- 尺寸门槛按 `area`（agent view 可用绘制区域）计算，不按终端全屏；“高宽 >50%” 当前按**两者同时**超过解释。若实际语义是任一超过，只需改一个布尔条件。

---

## Status 更新日志

- **[2026-12-01]**: 创建 issue，状态 → todo；已完成背景定位与方案收敛。
- **[2026-12-01]**: 补充 50% 尺寸门槛：宽和高均超过可用区域一半才 dim。
- **[2026-12-01]**: 实现完成，Phase 1–2 与主要验证项已勾选；单测与 CI 待执行。
