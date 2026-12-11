# 009A 阶段 2 验收口径修订与 D_READY 实现批准

- 日期：2026-11-26。
- 触发：阶段 2 终验 REJECTED（AC1 未实现 D_READY/提交失败回滚；AC2 发布竞态；真实树 lib 测试被既有 007 阻断；AC5 第四点无生产 Rust 契约）。
- 批准方式：OpenCode `question` 工具，用户逐项选择推荐项：
  1. “按 R13 实现 D_READY（推荐）”。
  2. “接受限定测试门（推荐）”。
  3. “修订为检查器断言（推荐）”。
- 本记录是对验收口径的修订，不修改 R13 SDD 正文；R13 的正式评审结论仍有效。
- 2026-11-27 补充：按实际整改顺序明确“视频首写先于 a0”、发布交错测试与 PH-06/源时间戳未实现边界；三项决定不变。

## 决定 1：AC1 按 R13 实现 D_READY

- 视频管道连接完成后，先等 CFR 发送器首次成功供数一个新鲜帧，再发起 a0 连接；之后逐轨“连接 → 启动采集/写线程 → 首次成功写 → 下一轨”，全部轨完成后 `start_route_impl` 才返回；命令层只在管线返回后提交槽。
- 批次共用启动入口的单一截止点（75s，对应 PH-02 数值）；首帧等待到期返回 `E_START_TIMEOUT`。
- 提交截面槽冲突时零插入，并对已启动句柄调用 `abort_started_routes`（取消收尾 → 请求停止 → 等待/join → 归属清理）。
- 边界：本阶段只实现 D_READY 首帧门、逐轨音频首次成功写顺序和提交失败回滚；不实现 PH-02 的完整期限仲裁、取消登记、PH-03/04 期限、PH-05 的 `min(5s, 剩余)` 连接期限、PH-06 的 2 秒返回/`cleanup_pending`，也不实现 T-S10 的 pending 批次取消。未用源时间戳验证“合格新帧”，音频以首次成功写为供数屏障；真实 WGC/音频采集仍无法在本环境验证。
- 启动失败清理本路会话目录：`StartSessionGuard` 在会话目录创建后覆盖所有未成功返回；成功启动时 `disarm`。首帧/音轨首写失败另有显式资源回收，音频写线程创建失败也走停止/回收。守卫自身有 drop/disarm 单元测试；不声称对真实设备故障做了注入。
- 验收条件：
  - `ReadyGate` 未就绪时超时；就绪/失败能唤醒等待（`unit_ready_gate_*`）。
  - 管线返回前必须已收到首个新鲜帧；无帧不得提交（代码路径 + 检查器轨迹）。
  - 提交冲突零插入（`unit_commands_commit_route_slots_is_atomic_and_recording`）；回滚复用 `abort_started_routes` 的既有测试。没有真实句柄的 commit-conflict 集成测试；该路径由“槽句柄不得共享”不变量 + 既有 abort 测试覆盖，证据如实披露。
  - 超时映射 `E_START_TIMEOUT`（`route_error_code` 断言）。
- 发布排序测试使用仅测试编译的状态发布钩子，卡在“已读 recording、未发送”点，再驱动真实停止扫描；断言 `recording → stopping`，反序即失败。生产不编译该钩子。负对照（隔离副本移除 `state_events` 锁）确认该测试必红，记录在 `stage2-interleaving-negative-control-2026-11-27.txt`。

## 决定 2：接受限定测试门

- 阶段 2 验收以 `cargo test -p sr-pipeline`、`cargo test -p sr-itests`、以及隔离副本中的命令层测试为证据。
- 真实树 `cargo test -p screen-rec --lib` 的 44 个错误全部来自未跟踪的既有 007 `b3_tests`（HEAD 不含，本阶段未触碰），不作为 009A 阶段 2 的回归或阻塞；不得据此宣称全量 lib 绿灯。
- 隔离副本只注释 `region_border.rs` 的 `#[cfg(test)] mod b3_tests;`；真实 007 文件不改、不删、不提交。
- 风险：命令层新增测试未在真实交付树执行；若后续 007 恢复，应在真实树复跑同一过滤集。

## 决定 3：AC5 第四点改为检查器断言

- 点 1–3 由 Rust 测试覆盖；点 4 按 R13 `specs/009a-source-aspect-output.md:378` 只约束 spike 的 `onPublish`/`onStopScan`，由 `tools/spikes/009a-startup-model/check.mjs` 的 `verifyReceiverCopies` 动态断言覆盖。
- 不新增生产接收器契约，不把 JavaScript 断言冒充 Rust 覆盖；计划 AC5 的“Rust 测试覆盖四点”按此口径解释。
- 验收条件：`PASS RECEIVER-COPY` 在十条轨迹前稳定输出；报告 `raw/report-v9.json` 字节不变。

## 授权范围

- 允许修改 `src-tauri/src/commands.rs` 与 `crates/sr-pipeline/src/route.rs`，并据此更新 61 个具名基线中这两个文件的哈希与树摘要。
- 不授权修改 007 文件、不授权里程碑 B、不授权 `OverlayRef`/prepare/epoch/后台刷新、不授权提交实现代码。
- 本修订不改变 R13 的“D_READY 定义”“PH-02 数值”“ERR-19”文字；仅批准阶段 2 的实现与验收口径。
