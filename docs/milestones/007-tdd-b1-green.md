# 007 TDD-B1 绿实现报告（管线生命周期/批量中止/首因仲裁；REQ-6/7 §3.3 管线面）

> **状态修订（v2，有界更正轮）**：首轮 Green（8/8）**未被接受**——父会话以 v3 冻结红
> （3 个生产行为缺口回归，raw log `redb1-3-v3-reconciliation.log`：8 passed / 3 behavior
> failed）复核后判定 3 项契约缺口。本轮按 watchdog GO 做**一次有界更正**后 **11/11 全绿**
> （58/58 lib）；无第三次补丁需求，未出现同测试重复失败。

- 日期: 2026-11-10
- 上游: `docs/milestones/007-tdd-b1-red.md`（v2 冻结红：20 errors 全归因缺失功能）→ v3 复核红（3 个行为缺口回归，route.rs 4065-4146）；watchdog B1 Redv2→Green GO + 更正轮 GO（硬顶：同一失败再现即 STOP）。
- 角色: 代码执行员（TDD-B1 GREEN + 一次有界更正）。最小生产实现；**测试/cfg(test)/夹具/断言/container 零改动**；无依赖变更；无 git 提交。
- 唯一写范围兑现: 仅 `crates/sr-pipeline/src/route.rs`（生产节）+ 本报告。
- 验证日志: 首轮 `...\opencode\screenrec-007-b1-green-verification-20261110.log`；更正轮 `...\opencode\screenrec-007-b1-green-correction-20261110.log`（均全 `[EXIT]=0`）。

## 0. 更正轮（v3 复核 3 项缺口 → 有界修复）

| 复核发现（v3 红） | 缺口 | 有界修复（生产节） | 绿证据 |
|---|---|---|---|
| `unit_set_stop_notice_producer_path_promotes_latched_target_loss` | 既有 `Shared::set_stop_notice` 仍为旧 first-write（无提升），端点失效/捕获丢失/区域轮询生产者调用点绕过仲裁器 | **合并为单一仲裁器**：`set_stop_notice` 本体即仲裁实现（首因空→锁内 region_loss 提升，否则接纳；first-write；置 stop）；删除 `set_stop_notice_arbitrated`（无重复/死代码），`request_stop_with_notice` 改调 `set_stop_notice`；两处生产者调用点（capture_ended notice / 区域轮询）自动收敛 | ✓ |
| `unit_plain_stop_promotes_latched_loss_at_entry` | `RouteHandle::request_stop` 只置标志位，入口不提升（把提升推迟到读取）；注释误称「plain stop atomic-only/lazy」 | 入口调用 `shared.stop_notice()` 读取/仲裁（锁内写入槽位）后再原子置 stop；无等待、不触碰原生流/worker，快路径与 §9 T5 语义保留；注释更正；`Drop` 兜底保持非阻塞析构（纯标志置位，不加锁） | ✓ |
| `unit_abort_routes_unresolved_outcome_not_success` | abort 在 join 后重读仍 `WaitTimeout` 时落入 Err 分支但**不记清理错误 → 返回 Ok**（未决当成功；且会误删归属未确认段） | 新增独立 `Err(WaitTimeout)` 分支：**保留**本路已见段（未决不删除），以既有 `Err(WaitTimeout)` 上报、继续其余 handle（无提前返回）；doc 注释同步 | ✓ |

更正轮后未新增公共 API/字段/模块/架构；未触碰 v3 冻结测试。

## 1. 变更清单（全部 route.rs 生产节；首轮 + 更正轮累计）

| 位置 | 变更 |
|---|---|
| `CaptureStoppingState`（新私有类型，`#[derive(Default)]`） | `begun: bool` + `hook: Option<Box<dyn FnOnce() + Send + 'static>>`——状态并入单一类型，Shared 恰新增两字段 |
| `struct Shared` | **恰好两个**新字段（夹具钉子）：`region_display_name: Option<String>`、`capture_stopping: Mutex<CaptureStoppingState>`；无其他新字段 |
| `impl Shared` | 新增 `region_loss_notice()`（持仲裁锁只读 latch → `E_TARGET_LOST`/标签/latch 原因；锁序单向：latch 写侧从不取 notice 锁）、`register_capture_stopping_hook()`（单一 one-shot：未开始入槽 true；已开始锁外立即执行 false；重复注册**保留既有**、丢弃后到者不执行并返回 false——文档化拒绝，不泄漏原 hook）、`begin_capture_stopping()`（标记 begun + 取出 hook **锁外**执行；幂等，重复 begin 不二次执行）。**更正轮**：`set_stop_notice()` 重写为**单一仲裁器**实现（首因空→锁内提升，否则接纳；first-write；置 stop），删除独立的 `set_stop_notice_arbitrated`（无重复/死代码） |
| `Shared::stop_notice()`（既有读取） | 读取时同样做首因提升（先见 stop 不漏已 latch 首因；已有首因不覆盖；幂等）——**更正轮**：普通 `request_stop` 在入口调用本读取完成提升；带原因停止与收尾读取同口径 |
| `impl RouteHandle` | 新增 `pub fn on_capture_stopping(Box<dyn FnOnce()+Send+'static>) -> bool`、`pub fn request_stop_with_notice(StopNotice)`（更正轮：改调合并后的 `set_stop_notice`）。**更正轮**：`request_stop` 入口即提升已 latch 首因（`shared.stop_notice()` + 原子置 stop；无等待、不触碰原生流/worker，快路径/§9 T5 保留）；注释更正（不再声称 plain stop 仅惰性提升）；`Drop` 兜底保持非阻塞析构（纯标志置位） |
| `RouteHandle::join_worker`（pub(crate)） | 返回 `bool`（false = join 观察到 worker panic；唯一调用方为 abort，上报不静默） |
| `pub fn abort_started_routes(Vec<RouteHandle>) -> Result<(), RouteError>`（新） | ① 取消**全部** `cancel_finalize_for_rollback` + `ROLLBACK_CANCELS` 每路一次 → ② 请求**全部** `request_stop` → ③ 逐一 wait(120s)/join/再读 → 归属清理：`Ok(Finalized)`=已提交 → 删成品/段/清单（仅文件，不递归 final_path）；`Err`=未提交 → 只清本路已见段（绝不删除仅预留路径）。**更正轮**：join 后重读仍 `WaitTimeout` = 收尾**未决** → **保留**本路已见段并以既有 `Err(WaitTimeout)` 上报（不当清理成功；继续其余 handle）。`remove_file` NotFound 幂等；清理失败以既有变体上报并**继续其余 handle**（无提前返回）；worker panic → `Internal` 上报 |
| `start_routes_with_options_rate_container_and_privacy` 批量回滚分支 | 复用 `abort_started_routes(handles)`（ROLLBACK_CANCELS/P1-2 join 语义保留）；中止失败时以 `FinalizeFailed` 携带「原始启动失败 + 清理失败」（既有变体，不吞掉）；成功时原样返回原始错误 |
| hook 触发点（3 处） | `run_worker` sidecar 退出分支（stop_capture 之前）、`graceful_stop` 入口（stop_capture/remux 之前）、worker 闭包结束幂等兜底——均不持任何锁执行 hook |
| `start_route_impl` 的 `Shared` 字面量 | 补两新字段（`region_display_name` = 区域显示器标签；非区域 None） |

未触碰：所有测试/cfg(test)/夹具、`sidecar.rs`/`commands.rs`（A 绿代码原样）、`finalize.rs`/`container.rs`/ui/native/deps。

## 2. REQ → 实现 → 绿测试映射

| REQ/§ | 实现点 | 绿证据 |
|---|---|---|
| REQ-6 §3.3 hook one-shot/迟到/重入 | `register_capture_stopping_hook`/`begin_capture_stopping`（锁外执行） | `unit_on_capture_stopping_one_shot_and_late_attach` ✓ |
| REQ-7 §3.3 首因提升/first-write（含生产者路径） | **单一仲裁器** `Shared::set_stop_notice`（合并后）+ 锁内 region_loss 提升 | `unit_stop_notice_first_write_and_region_loss_promotion` ✓、`unit_set_stop_notice_producer_path_promotes_latched_target_loss` ✓（更正轮） |
| REQ-7 §3.3 读取/普通停止提升（入口） | `Shared::stop_notice` 读取提升（幂等）+ `request_stop` 入口提升 | `unit_stop_notice_plain_stop_and_read_promotion` ✓、`unit_plain_stop_promotes_latched_loss_at_entry` ✓（更正轮） |
| REQ-7 §3.3 并发串行仲裁 | 单一 notice 锁内整写（字段成对） | `unit_stop_notice_concurrent_first_write_serialized` ✓ |
| REQ-6 §3.3 abort 空批次 | `abort_started_routes` | `unit_abort_routes_empty_ok` ✓ |
| REQ-6 §3.3 abort 归属 | Ok 提交删产物 / Err 只清已见段、预留名不动 | `unit_abort_routes_cleanup_ownership_and_foreign_reserved_path` ✓ |
| REQ-6 §3.3 清理失败传播 | `FinalizeFailed` 上报 + remove_file 仅文件（不递归） | `unit_abort_routes_cleanup_error_propagates_without_recursive_delete` ✓ |
| REQ-6 §3.3 未决收尾不当成功 | join 后仍 `WaitTimeout` → `Err(WaitTimeout)` 上报、保留未决段 | `unit_abort_routes_unresolved_outcome_not_success` ✓（更正轮） |
| REQ-6 §3.3 先取消全部再等待 | abort 三阶段顺序 | `unit_abort_routes_cancels_all_before_wait` ✓ |
| REQ-6 真实批次（L2） | hook 触发点接线（graceful_stop/sidecar 退出/兜底） | `it_abort_started_routes_real_rollback` 留待汇合 `--ignored` 显式执行 |

## 3. 绿证据（实际通过数；全部 `[EXIT]=0`，原始输出见日志）

**首轮（8/8，未被接受）**：`lifecycle_b1` 8 passed；`--lib` 55 passed；itests check Finished；A 3/3+3/3。父会话 v3 复核判定 3 项生产行为缺口（raw log `redb1-3-v3-reconciliation.log`：8 passed / 3 behavior FAILED，无夹具错误）。

**更正轮（最终，全绿）**：

| 命令 | 结果 |
|---|---|
| `cargo test -p sr-pipeline --lib lifecycle_b1` | **11 passed; 0 failed**（47 filtered；8 原有 + 3 更正全绿，无同失败再现） |
| `cargo test -p sr-pipeline --lib` | **58 passed; 0 failed**（47 既有 + 11 B1 = 预期总数） |
| `cargo check -p sr-itests --tests` | **Finished** |
| `cargo test -p sr-pipeline --test ffmpeg_args_snapshot` / `--test region_quality`（更正轮复核） | **3 passed**、**3 passed**（A 未受影响） |

一次有界更正通过（符合 watchdog GO 硬顶：无第三次补丁）。scoped `rustfmt --edition 2021 --check route.rs` = 0 diff（未改写冻结夹具）。未跑 workspace 套件/`cargo fmt --all`/L2 显式执行（按编排留待汇合）。

## 4. 冻结完整性核验（对照 `screenrec-007-b1-v3-red-freeze-20261110-090048`，SHA `595E13A9...42FB` 核对一致）

- `route.rs` **`mod tests` → EOF（含 11 项 B1 冻结测试 + 既有 cfg(test)）：更正轮后仍 byte-identical**；B1 标记 → EOF：byte-identical。
- 全部更正编辑位于生产节（`mod tests` 之前，行号核验）。
- 首轮对照 `screenrec-007-b1-red-freeze-20261110-012620`：`container.rs` SHA256 = `70E859A5DC15C937AC66678EC2D7999481B29FD60161D4127F5B7A0547C7B842` **MATCH**（全程未触碰）。
- A 绿生产文件（sidecar.rs/commands.rs）两轮零编辑；图标未触碰。

## 5. 边界与移交

- hook 重复注册（槽位占用）行为为**文档化拒绝**：保留既有 hook、丢弃后到者并返回 false（红契约未钉该路径；无静默泄漏/覆盖）。
- worker panic 仅在 abort 的 join 观察面上报（`Internal`）；正常路径 join 语义不变。
- 原生边框窗口生命周期（B2）、commands 层快照/事件、region_border.rs 与 ui/* 归各自执行者，未触碰。
- L2 `it_abort_started_routes_real_rollback`（`#[ignore]`）与像素/原生集成证明未执行——汇合阶段显式 `--ignored`；本报告不宣称原生集成/像素证据。
- 未提交任何 git commit；无依赖/Cargo 变更。
