# 007 TDD-B3 UI Red：unavailable 不声称已销毁

- 日期：2026-11-11
- 阶段：**TEST ONLY / RED 已确认；未授权、未实施生产修复**
- 范围：`tests/ui/region_controls.test.cjs` 与本报告；无生产 UI、CSS、Rust、依赖或设计修改。
- 契约：spec v3 §3.4（SD-007-B3-1 唯一 UI 文案更正）、§5.1 B3-AC13；实施计划 §8/§10。

## 基线与测试变更

原测试 SHA256 已核对并归档：

`57C13A31CB483EF283BD67D5D926EE6CE8ECB1DCE751ABB8C3840AEF8EB4B1C2`

1. 原 46 个检查全部保留。仅把 B19 的 unavailable **元数据状态标签**预期由“范围边框：异常关闭”改为“范围边框：不可用”。B19 的相同 code/message 去重、检查成品文案不重复、不同诊断独立呈现、首因和卡片数据不变等断言未改；原始 `border_error.message` 文本未全局替换。
2. 新增具名检查 `B20_unavailable_does_not_claim_destroyed`，直接调用当前生产 `routeCard`（复用已有 test-only source instrumentation，无新增生产 export）：
   - active=`recording` 与 terminal=`done` 两子例均使用 `region_recording.border='unavailable'`、cleanup-unknown 独立 `borderError`、sticky `captureWarning` 和首因 `stopNotice`。
   - 仅截取元数据行检查状态标签必须为“范围边框：不可用”，不得为“异常关闭”/“已关闭”，不得出现 Destroyed/已销毁/已撤框/已撤下/清理完成等承诺；不把这些否定断言错误施加到合法诊断原文。
   - 同时检查冻结 rect/quality/fps/cursor、独立边框诊断、旁路警告、首因、生命周期徽标与卡片数据不变。
   - 同一检查保留正常 `off → 范围边框：关闭` 与 `closed → 范围边框：已关闭` 标签。

## 实际 Red 证据

仅执行一次：

```text
node tests/ui/region_controls.test.cjs
```

实际退出码 `1`；**45 PASS / 2 FAIL / 0 RUNNER_ERROR，共 47 个检查**。无夹具、导出、浏览器启动或 harness 错误。

失败均为当前生产 `routeCard` 的 unavailable 映射仍输出旧标签“范围边框：异常关闭”：

1. `[B/REQ-9/§3.5] 相同 error/borderError 视觉去重：仅 1 个同码错误块、请检查成品不重复、元数据仍示不可用且不改动卡片数据`
   - `lostBlocks=1`、`checkCopies=1`、`unchanged=true`，仅 `meta=false`。
2. `B20_unavailable_does_not_claim_destroyed [B3-AC13/REQ-7/9] …`
   - recording 与 done 的元数据均为 `区域 1280×720 · 高清 · 30 fps · 光标：开 · 范围边框：异常关闭`。
   - `destroyed=true`、`frozen=true`、`diagnostics=true`、`unchanged=true`、`normalLabelsUnchanged=true`；仅新状态标签条件失败。

因此旧 46 中 45 个原行为检查通过，剩余 B19 仅因获批的新标签字面量进入预期 Red；新增 B20 同样只因该生产标签失败。未删除、skip 或弱化任何旧断言。

## 文件、哈希与日志

新测试 SHA256（供父会话审阅并冻结后再开放 Green）：

`8FB8F90459B41EBA2C3A0669266C58BCF88DBA5B06FDE434DF864B2EA6F1706A`

- 测试：`tests/ui/region_controls.test.cjs`
- 完整变更 diff：`C:\Users\elvis\AppData\Local\Temp\opencode\screenrec-007-b3-ui-red-20261111\region_controls.red.diff`
- 原始测试副本：`C:\Users\elvis\AppData\Local\Temp\opencode\screenrec-007-b3-ui-red-20261111\region_controls.original.cjs`
- 合并 UTF-8 日志：`C:\Users\elvis\AppData\Local\Temp\opencode\screenrec-007-b3-ui-red-20261111\region_controls.red.log`
- 分离 stdout/stderr：同目录 `region_controls.red.stdout.log` / `region_controls.red.stderr.log`
- 退出码：`region_controls.red.result.json`；计数与新哈希：`red-summary.json` / `red-sha256.txt`

## 限制与下一门

本证据仅为独立 Node VM + 既有 headless Chrome mock runner；不是实际 Tauri、Native 窗口或 L2 像素/焦点/穿透证明。本任务未运行完整前端回归、Cargo、交互式桌面或真实录屏。父会话须审阅完整 diff/raw logs 并冻结新 SHA 后再决定 Green；本报告不构成实现或集成完成声明。
