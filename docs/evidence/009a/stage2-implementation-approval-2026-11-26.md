# 009A 阶段 2 实现批准记录

- 日期：2026-11-26。
- 批准方式：OpenCode `question` 工具，用户选择“提交文档并实现（推荐）”。
- 前置状态：R13 正式复审 **APPROVED**（`r13-formal-approval-2026-11-26.md`）。
- 文档提交：`73fb65a`（`docs: 009A R13 startup contract and review evidence`）。

## 授权范围

仅实现已批准后续方案的四点：

1. 提交准入与资源移交。
2. 提交后扫描与发布。
3. 收尾恰一次。
4. 接收器复制参数。

不做整份 009A，不实现里程碑 B，不引入票据、会话、prepare、epoch、OverlayRef、后台刷新或新状态机框架。

验收命令：`cargo test -p sr-pipeline`、`cargo test -p sr-itests`，以及 `node tools/spikes/009a-startup-model/check.mjs`。真实工作区的 `cargo test -p screen-rec --lib` 被既有 007 `b3_tests` 编译错误阻断；隔离副本仅用于验证本次新增命令层测试，不能据此宣称全量 lib 测试通过。既有 007 文件不由本阶段修改。
