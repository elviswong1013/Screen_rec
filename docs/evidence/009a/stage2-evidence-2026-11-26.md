# 009A 阶段 2 实现与验证记录

- 日期：2026-11-26；终验后整改更新 2026-11-27。
- 授权来源：`docs/evidence/009a/stage2-implementation-approval-2026-11-26.md`（用户选择“提交文档并实现”）；终验后的 AC 修订见 `docs/evidence/009a/stage2-ac-revision-2026-11-26.md`（用户批准 D_READY 实现、限定测试门、第四点检查器断言）。
- 前置：R13 正式复审 APPROVED（`docs/evidence/009a/r13-formal-approval-2026-11-26.md`）。
- 范围：仅已批准后续方案的四点；不实现里程碑 B，不引入票据、会话、prepare、epoch、OverlayRef、后台刷新或新状态机框架。

## 代码变更

| 点 | 位置 | 行为 |
|---|---|---|
| 1 提交准入与资源移交 | `commands.rs:614`、`:1031`；`route.rs:522`、`:2001`、`:2371`、`:2406` | `ReadyGate` 在 CFR 发送器首次成功供数新鲜帧后放行；视频首写先于 a0 连接，之后逐轨“连接 → 启动采集/写线程 → 首次成功写 → 下一轨”，全部轨完成后才返回，命令层随后整批提交。批次共用 75s 启动截止点；首帧/音轨首写等待超时返回 `E_START_TIMEOUT`。`StartSessionGuard` 覆盖会话目录创建后的所有未成功返回（成功时 disarm）；首帧/音轨首写失败与音频写线程创建失败另有显式停止/回收。提交槽冲突零插入，已启动句柄按不共享不变量取回并调用 `abort_started_routes`（取消收尾 → 请求停止 → 等待/join → 归属清理）。 |
| 2 提交后扫描与发布 | `commands.rs:488`、`:640`、`:668`、`:1196` | `state_events` 串行化“读当前槽 + 发事件”；`publish_current_route_state` 在锁内读状态、锁外发送，停止/收尾事件走同一把锁；`stop_recording_slots` 只扫描 `recording`，同截面置 `stopping`，重复为空。测试用仅测试编译的发布钩子卡在“已读未发”点，验证停止不能反超启动发布。 |
| 3 收尾恰一次 | `commands.rs:734` | `mark_finalized` 对已终态槽 `continue`，不重复写成品、不重复发事件；`final_path`/`stop_notice` 保留首次结果。 |
| 4 接收器复制参数 | `check.mjs` `verifyReceiverCopies` | `onPublish`/`onStopScan` 记录后修改调用方数组，断言已记录日志不变；在十条轨迹前独立运行并输出 `PASS RECEIVER-COPY`，不写入报告。 |

`commands.rs` 与 `route.rs` 的 old→new 增量都包含既有未提交的 007 改动（区域选项、区域采集等），不是本阶段产物，未被回退；本阶段只在其上追加上述启动契约、发布排序与测试。

## 验证结果

### 通过

- `cargo check -p screen-rec --lib`：退出码 0；仅既有 `region.rs` `is_closing` dead_code 警告。
- `rustfmt --check --edition 2021 --config skip_children=true src-tauri/src/commands.rs crates/sr-pipeline/src/route.rs`：通过。
  - 全仓 `cargo fmt --check` 仍报告既有 007/008 文件的格式差异（`region_border.rs`、`region_border/b3_tests.rs`、`region_video.rs`），并因存在格式差异退出 1；这些文件本阶段未改。
- `cargo test -p sr-pipeline`：77 passed / 0 failed，退出码 0（lib 62，含 2 个 `ReadyGate` 测试 + 2 个 `StartSessionGuard` 测试 + 7 个次级 target 15；日志：`stage2-regression-2026-11-26.txt`）。
- `cargo test -p sr-itests`：0 passed / 0 failed / 93 ignored，退出码 0（24 个 target 均为 0 个可执行用例；93 个 L2/L3 用例全部未运行）。只能声明默认套件无失败，不能宣称真实录制/同步已验证。
- `node tools/spikes/009a-startup-model/check.mjs` 连续两次：`PASS RECEIVER-COPY` + 十条轨迹全 PASS；`raw/report-v9.json` SHA-256 两次均为 `D31A95B4C22EDD0A153F17C692908B2EBA705800EA85F5B5313FC94BAE748FD0`，与阶段 1 冻结报告一致。
- 隔离命令层测试：`cargo test -p screen-rec --lib unit_commands_` 12 passed / 0 failed。日志：`stage2-unit-tests-isolated-2026-11-26.txt`；仅在该临时副本中注释既有 007 `region_border.rs` 的 `#[cfg(test)] mod b3_tests;`，真实工作区 007 文件未改。
- 新增命令层测试覆盖：提交槽原子性/冲突零插入（点 1）、停止只扫 `recording` 且重复为空（点 2）、发布读取当前状态（点 2）、状态发布串行化且不补发旧 `recording`（点 2 竞态）、“已读 recording、未发送”时停止不能反超（点 2 交错）、收尾只发布一次（点 3）。
- 交错测试负对照：隔离副本移除 `publish_current_route_state` 的 `state_events` 锁后，同一测试以“A 仍阻塞时不得出现 stopping”失败；恢复锁后 12 项全过。日志：`stage2-interleaving-negative-control-2026-11-27.txt`。

### 未通过或未覆盖

- 真实工作区 `cargo test -p screen-rec --lib` 仍因既有 007 `b3_tests` 的 44 个编译错误失败；44 个错误全部在 `region_border/b3_tests.rs`，`region_border.rs:2819` 只是未使用导入警告。两个 007 文件在当前工作区均为未跟踪（HEAD 不含），最后修改于 2026-11-11/13，本阶段未触碰。该红灯不是本次改动引入；按用户批准的限定测试门，不宣称全量 lib 绿灯。复现日志：`stage2-screen-rec-lib-compile-2026-11-26.txt`（退出码 101，44 previous errors / 1 warning）。
- 未运行真实 WGC/FFmpeg 录制、媒体同步、真实 GUI/托盘、截图 PNG/像素或 Chrome/CDP；未验证真实首帧行为、真实调度与锁内顺序。静态目标是否总能产生首个 WGC 帧仍未实测。
- 只实现 D_READY 首帧门与提交失败回滚；未实现 PH-02 的完整期限仲裁、取消登记、PH-03/04 期限，也未把 PH-05 的连接等待改为 `min(5s, PH-02 剩余)`。
- 提交失败回滚是严格阻塞到 `abort_started_routes` 完成（含 join），满足“资源完成回滚”但不满足 PH-06 的 2 秒返回上限，也未返回 `cleanup_pending`；该限制已披露，不声称 PH-06 通过。
- START-07 已实现视频首次成功写先于 a0 连接，并逐轨连接/启动写线程/首次成功写后再推进下一轨；未用源时间戳验证“合格新帧”，音频以首次成功写为供数屏障，首个捕获样本本身未单独断言。
- 提交冲突路径没有真实句柄的集成测试；回滚复用 `abort_started_routes` 的既有单元测试，并由“槽句柄不得共享”不变量保证不静默丢句柄。
- 未实现规范中的完整 `unit_009a_stop_all_against_pending_batch`（T-S10）；在途 pending 批次取消、成功回执/状态事件均未送达时的 Stop 窗口仍待 TDD。

## 验收点映射（按 `stage2-ac-revision-2026-11-26.md`）

1. **提交准入与资源移交**：`start_route_impl` 在 CFR 首帧成功供数前不返回，命令层因此不会提前提交；批量启动的既有“全成功或回滚”仍在 `route.rs:928` 一带（`abort_started_routes`）。提交冲突时命令层显式调用同一回滚。未新增 D_READY 持久状态，也不宣称完整 START-01/05 或 PH-02 仲裁。
2. **提交后扫描与发布**：`state_events` 覆盖“读槽 + 发送”，停止/收尾与启动发布不会交错成 `stopping` 后补发旧 `recording`；`stop_recording_slots` 只命中 `recording`，重复为空。
3. **收尾恰一次**：新增测试对同一路重复 `mark_finalized`，断言只发布一次且状态/成品路径稳定。
4. **接收器复制参数**：规范把该约束限定在 `onPublish`/`onStopScan` 两个观测接收器（`specs/009a-source-aspect-output.md:378`）。本阶段在检查器中加入动态抗篡改断言；该行为位于 spike 检查器而非生产 Rust，故没有对应的 Rust 测试，也不虚构生产接收器契约。

## 基线

- 具名基线：61 个文件，0 不匹配。
- `src-tauri/src/commands.rs`：139802 bytes，SHA-256 `63E536B64E43466F7968E747573DE227B0936887720B40DA702F84DC1988D72E`。
- `crates/sr-pipeline/src/route.rs`：190096 bytes，SHA-256 `AE79103CAEC5BD3D8476B32BF3E4FD23FD28021BBA2D1A04BA520893F70D702F`。
- 本阶段对两个文件的基线更新已记入 `baseline-manifest.json` 的 `baseline_history.superseded`，授权为本目录的 `stage2-ac-revision-2026-11-26.md`；两个文件的 old→new 增量都含既有未提交的 007 改动，supersede 仅用于基线更新，不代表 009A 实现或验收这些 007 功能。
- 树摘要最终值以 `baseline-manifest.json` 与 `docs/evidence/009a/compute-tree-digest.ps1` 为准；两份文档基线（R13）未变。
