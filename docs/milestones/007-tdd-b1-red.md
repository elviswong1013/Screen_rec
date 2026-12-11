# 007 TDD-B1 红测试报告（管线生命周期/批量中止/首因仲裁；REQ-6/7 §3.3 管线面）

- 日期: 2026-11-10（**v3：B1 Green 首轮复核回归**，见 §0.2；v2 修正见 §0.1）
- 规格: specs/007-region-recording-controls.md §2 REQ-6/7、§3.3（管线接口/首因权威/hook 语义）。本红**不含**原生窗口模块（B2 独立）、commands.rs、sidecar.rs、UI。
- 角色: Test Writer（TDD-B1 RED ONLY）。**只写测试**：生产函数体零改动（`cargo check -p sr-pipeline` 仍 Finished 干净，见 §4.0）；无依赖变更；无 git 提交。
- 前置: TDD-A 已 Green（父会话核对：3 生产文件差异、3/3/3/36 通过、itests check 干净、31 项 A 测试哈希 0 不匹配、图标未变）。本任务未触碰任何 A 测试与 A 生产改动。
- 写入面（唯一）: `crates/sr-pipeline/src/route.rs` 追加 `mod tests::lifecycle_b1_tests`（cfg(test)）；`tests/sr-itests/tests/container.rs` 窄扩展（导入 + 1 个 L2 用例，复用既有 helper：`start_one/cfg/fresh_dir/media_files/tmp_files/RouteStartedHookGuard/GATE/blocked`）。
- 完整原始日志: `%TEMP%\opencode\screenrec-007-red\redb1-{0,1,2}-*.log`。

## 0.1 v2 修正记录（父会话复核 REQUIRED）

1. **夹具缺陷已纠正**：v1 把 `Shared::for_lifecycle_tests` 留为「待绿阶段实现的钉子」并把缺失夹具计入功能 Red——违反「Green 不得实现测试夹具」的冻结测试策略。v2 已在本模块内**完整实现** cfg(test) 构造器（`impl Shared`，全代码 cfg(test)）：既有字段全部安全空值实例化，并固定 Green 需新增的**恰好两个**生产字段（`region_display_name: Option<String>`、`capture_stopping: Mutex<S>` 且 `S: Default`）。剩余编译 Red 全部归因缺失功能字段/已批准 API，不再含缺失夹具项（`for_lifecycle_tests` 错误已消失）。
2. **对照组有效性纠正**：`unit_stop_notice_plain_stop_and_read_promotion` 的「已有首因不被后到 latch 覆盖」对照，v1 用 `plain_shared`（`latch_region_loss_for_tests` 为 no-op，断言虚空）。v2 改为 `region_shared("firstwrite", "BENQ PD2700U")`——后到 latch 真实写入，既有首因仍不被覆盖（强化有效性，非放宽）。
3. **新增清理失败传播测试**（§5 已分类为 v1 未测缺口）：`unit_abort_routes_cleanup_error_propagates_without_recursive_delete`——事务上报 Ok(Finalized) 但成品位为**含哨兵的目录** → `remove_file` 必败；abort 必须 `Err`（RouteError 上报、不吞掉）且**不得递归删除** final_path 目录内容。编码 §3.3「清理错误用现有 RouteError 报告，不吞掉」。

## 0.2 v3：B1 Green 首轮复核回归（行为 Red，非夹具缺失）

Green 实现后 8/8 通过，但父会话读取实际代码发现三处契约缺口。v3 在 `lifecycle_b1_tests`
内**追加 3 个回归用例**（既有 8 项断言零改动、无生产编辑、无 container/A/native/ui/
commands 改动），`cargo test -p sr-pipeline --lib lifecycle_b1` 实测 **8 passed /
3 failed**（编译通过、纯行为失败；完整输出 `redb1-3-v3-reconciliation.log`）：

1. **单一仲裁器缺口**（发现①）：`Shared::set_stop_notice`（~L307）仍是旧 first-write
   （无 region_loss 提升），端点失效/捕获丢失/区域轮询生产者调用点（~L2607/2669/2695）
   仍直调它；仅新公开 API 走 `set_stop_notice_arbitrated` → 「全部原因经同一仲裁」
   未达成。回归 `unit_set_stop_notice_producer_path_promotes_latched_target_loss`：
   区域夹具先 latch，再以既有内部写入函数模拟真实生产者（端点原因）→ 权威首因必须是
   `E_TARGET_LOST` + 显示器标签（实际失败：endpoint 为生产者传入 GUID）。
2. **普通停止入口提升缺口**（发现②）：`request_stop`（~L398）只置原子标志，提升全靠
   读取惰性补写；§3.3 要求普通 stop 也做提升。回归
   `unit_plain_stop_promotes_latched_loss_at_entry`：先 latch 再普通停止，**直接检查
   `shared.stop_notice` 仲裁槽位**（不经 `handle.stop_notice()` 读取路径）→ 槽位必须
   已存 `E_TARGET_LOST`+标签（实际失败：槽位为空）。读取路径无法掩盖该缺口。
3. **未决收尾误报成功缺口**（发现③）：`abort_started_routes`（~L866）join 后重读仍
   `Err(WaitTimeout)` 时，Err 分支未置 cleanup_error → 返回 `Ok(())`。
   回归 `unit_abort_routes_unresolved_outcome_not_success`（§5 命名）：夹具无 worker、
   预置 `Err(WaitTimeout)` 结果（已发布 → 零等待返回，不触发 120s；确定性，无时钟/
   进程）→ abort 必须 `Err`（实际失败：返回 `Ok(())`）。


## 1. 交付物

| 文件 | 性质 | 内容 |
|---|---|---|
| `crates/sr-pipeline/src/route.rs`（mod tests 内新增子模块 `lifecycle_b1_tests`） | cfg(test) 追加（L1 ×11：v1 ×7 + v2 ×1 + **v3 复核回归 ×3**） | `unit_on_capture_stopping_one_shot_and_late_attach`、`unit_stop_notice_first_write_and_region_loss_promotion`、`unit_stop_notice_plain_stop_and_read_promotion`、`unit_stop_notice_concurrent_first_write_serialized`、`unit_abort_routes_empty_ok`、`unit_abort_routes_cleanup_ownership_and_foreign_reserved_path`、`unit_abort_routes_cleanup_error_propagates_without_recursive_delete`（v2）、`unit_abort_routes_cancels_all_before_wait`（§5 点名）、**v3：`unit_set_stop_notice_producer_path_promotes_latched_target_loss`、`unit_plain_stop_promotes_latched_loss_at_entry`、`unit_abort_routes_unresolved_outcome_not_success`（§5 点名）**；夹具 helper + 完整实现的 `impl Shared::for_lifecycle_tests` cfg(test) 构造器 + 契约注释 |
| `tests/sr-itests/tests/container.rs` | 窄扩展（L2 ×1，`#[ignore]` 显式执行门，沿用既有 L2 纪律） | `it_abort_started_routes_real_rollback`：真实双路批次 → `abort_started_routes`；导入行补 `abort_started_routes`（既有内容零改动） |
| `docs/milestones/007-tdd-b1-red.md` | 新增 | 本报告 |

未改动：生产 src（含 route.rs 生产体）、A 的测试/生产改动、commands.rs、sidecar.rs、`tests/ui`、`ui/*`、依赖/lib 模块接线；未跑 `cargo fmt --all`（仅对 2 个触碰文件 scoped rustfmt，`--check` 证明其余内容本已 fmt-clean）。

## 2. REQ → 测试 → 文件映射

| REQ/§ | 测试名 | 层 | 断言要点 |
|---|---|---|---|
| REQ-6/§3.3 hook | `unit_on_capture_stopping_one_shot_and_late_attach` | L1 | 注册→true 且不立即执行；`begin_capture_stopping` 恰执行一次；重复 begin（worker 退出幂等兜底）不二次执行；迟到注册同步锁外立即执行且返回 false；重入注册（hook 内再注册）不死锁——独立线程 + 5s 通道超时把潜在持锁死锁转为可诊断失败，重入返回 Some(false) |
| REQ-7/§3.3 首因 | `unit_stop_notice_first_write_and_region_loss_promotion` | L1 | 已 latch 目标丢失 + 后到边框故障 `request_stop_with_notice` → 提升为 `E_TARGET_LOST`（endpoint=Shared 存的显示器标签，detail=latch 原因）；带原因停止同时置 stop；后到原因不覆盖（first-write） |
| REQ-7/§3.3 提升 | `unit_stop_notice_plain_stop_and_read_promotion` | L1 | 普通停止后 latch → `stop_notice()` 读取时提升（先见 shared.stop 不漏首因）；读取幂等；对照：真实首因已写入时后 latch 不覆盖 |
| REQ-7/§3.3 并发仲裁 | `unit_stop_notice_concurrent_first_write_serialized` | L1 | 无 latch：8 线程两原因并发 → 恰一胜出且 code/detail 成对一致（串行仲裁不混写）；已 latch：并发混合（带因停止/普通停止/读取）终态恒 `E_TARGET_LOST`+标签 |
| REQ-6/§3.3 abort | `unit_abort_routes_empty_ok` | L1 | 空批次 → `Ok(())` |
| REQ-6/§3.3 abort 归属 | `unit_abort_routes_cleanup_ownership_and_foreign_reserved_path` | L1 | 同批混合：Ok(Finalized)=已提交 → 成品/段/收尾清单全删；Err=未提交 → 只清本路已见段、被外部占用的预留名**绝不删除**；清理完成返回 `Ok(())`（路级 Err 是回滚预期，非回滚失败） |
| REQ-6/§3.3 清理失败传播（v2） | `unit_abort_routes_cleanup_error_propagates_without_recursive_delete` | L1 | 事务上报 Ok(Finalized) 但成品位为含哨兵的**目录**（remove_file 必败）→ abort 必须 `Err`（清理失败以 RouteError 上报、不吞掉）；目录与哨兵必须保留（不得递归删除任意 final_path） |
| **REQ-7 单一仲裁器（v3 发现①）** | `unit_set_stop_notice_producer_path_promotes_latched_target_loss` | L1（行为 Red） | 区域夹具先 latch → 以**既有内部 `set_stop_notice`** 模拟真实生产者（端点原因）→ 权威首因必须 `E_TARGET_LOST` + 显示器标签 + latch 原因；生产者调用点不得绕过仲裁直写 |
| **REQ-7 入口提升（v3 发现②）** | `unit_plain_stop_promotes_latched_loss_at_entry` | L1（行为 Red） | 先 latch → 普通 `request_stop` → **直接检查 `shared.stop_notice` 槽位**（不经读取路径）必须已存 `E_TARGET_LOST`+标签；stop 标志同时置位；惰性读取实现无法掩盖 |
| **REQ-6 未决收尾（v3 发现③，§5 命名）** | `unit_abort_routes_unresolved_outcome_not_success` | L1（行为 Red） | 夹具无 worker、预置 `Err(WaitTimeout)`（零等待、确定性）→ abort 必须 `Err`：join 后仍未解析的收尾不得当清理成功 |
| REQ-6/§3.3（§5 点名） | `unit_abort_routes_cancels_all_before_wait` | L1 | 观察者线程仅在两路 `finalize_control.is_cancelled()`（既有 pub(crate) 查询）都为真后才放行收尾结果；错误顺序（逐路 cancel→wait）5s 兜底放行后断言失败；中止后两路 stop 均置位 |
| REQ-6 真实批次 | `it_abort_started_routes_real_rollback`（container.rs） | L2（`#[ignore]` 显式执行） | 真实双路在录 → 中止：两路停捕获 hook 恰各触发一次；`rollback_cancel_count` 增加（复用既有显式取消）；外部占用预留名保留；输出目录仅剩外部文件（无本事务成品/无 .tmp）；2s 迟到窗口无成品；环境缺失走既有 `blocked`（非 skip 通过） |

## 3. API 契约（供绿阶段实现；与编排批准一致）

### 3.1 生产 API（已批准，红测试直接驱动）

```rust
// crates/sr-pipeline/src/route.rs
/// 007 §3.3：中止已启动批次——先取消**全部** handle 收尾 → 请求**全部**停止 →
/// 逐一等待/join → 清理本事务产物。Ok(Finalized)=已提交 → 删成品/段/收尾清单；
/// Err=未提交 → 只清本路已见段（绝不删除仅预留路径）。清理完成 Ok(())；
/// 清理/等待失败才 Err（既有 RouteError；保留原始失败并附清理失败信息）。
/// start_routes 既有批量回滚复用本函数（保留 ROLLBACK_CANCELS 计数语义）。
pub fn abort_started_routes(handles: Vec<RouteHandle>) -> Result<(), RouteError>;

impl RouteHandle {
    /// 007 §3.3：单一 one-shot 停捕获 hook。停捕获开始前注册 → true（不立即执行）；
    /// 已开始 → 在生命周期锁**外**立即执行并返回 false。触发点不得持锁执行 hook。
    pub fn on_capture_stopping(&self, hook: Box<dyn FnOnce() + Send + 'static>) -> bool;

    /// 007 §3.3：带原因停止。首因为空时在 notice 仲裁锁内先检查已 latch 的
    /// region_loss → 提升为 E_TARGET_LOST（endpoint=Shared 保存的显示器标签，
    /// detail=latch 原因）；否则接纳本次原因。首因 first-write；同时请求停止。
    /// 普通 request_stop / stop_notice 读取 / 终态前同样做提升（锁序：loss latch
    /// 写入路径不得反向取得 notice 锁）。
    pub fn request_stop_with_notice(&self, notice: StopNotice);
}
```

### 3.2 私有内部钉子与夹具（夹具已实现；字段钉子）

```rust
impl Shared {
    /// 生产内部：标记停捕获开始并触发已注册 hook（锁外、恰一次；幂等）。
    /// run_worker 的 sidecar 退出路径与 graceful_stop 在 stop_capture/remux 之前
    /// 调用；worker 结束兜底再调一次。
    fn begin_capture_stopping(&self);
}

// —— cfg(test) 夹具（已在本红模块内完整实现；生产代码不得调用）——
// impl Shared { fn for_lifecycle_tests(tag, root, region) -> Arc<Shared> }
//
// 该夹具固定 Green 必须新增的**恰好两个** Shared 字段（名称/类型约束由此固定）：
//   ① region_display_name: Option<String>
//      —— 区域显示器标签；request_stop_with_notice/读取提升的 endpoint 来源；
//   ② capture_stopping: Mutex<S>，其中 S: Default（状态类型由实现选择；
//      停捕获 begun 标志 + one-shot hook 槽位，begin_capture_stopping/
//      on_capture_stopping 使用）。
// 除这两个字段外不得新增其他 Shared 字段（更多状态并入 S 内部）。
```

观察面复用既有设施：`FinalizeControl::is_cancelled()`（finalize.rs 既有 pub(crate)）、`latch_region_loss_for_tests`（既有 #[doc(hidden)]）、`rollback_cancel_count_for_tests`、`set_route_started_hook_for_tests`。**未**新增任何生产 test-hook/公开假构造器；夹具构造器在 `lifecycle_b1_tests` 内 `impl Shared`，全部 cfg(test)。

## 4. Red 证据（命令 + 输出；完整日志见 §0 路径）

### 4.0 前置（生产未被触碰）

`cargo check -p sr-pipeline` → `Finished dev profile ... 0.81s`（`redb1-0-prod-check-clean.log`）。

### 4.1 `cargo test -p sr-pipeline --lib lifecycle_b1`（redb1-1，v2：20 errors，6 类）

```text
error[E0560]: struct `route::Shared` has no field named `region_display_name`   (×1：夹具钉子①缺失)
error[E0560]: struct `route::Shared` has no field named `capture_stopping`      (×1：夹具钉子②缺失)
error[E0599]: no method named `on_capture_stopping` found for struct `route::RouteHandle`   (×4)
error[E0599]: no method named `request_stop_with_notice` found for struct `route::RouteHandle` (×7)
error[E0599]: no method named `begin_capture_stopping` found for struct `std::sync::Arc<route::Shared>` (×3)
error[E0425]: cannot find function `abort_started_routes` in this scope         (×4)
error: could not compile `sr-pipeline` (lib test) due to 20 previous errors
```

全部错误仅指向：缺失的已批准 API（`on_capture_stopping`/`request_stop_with_notice`/`abort_started_routes`）、缺失的私有触发器 `begin_capture_stopping`、以及缺失的**恰好两个**计划生产字段（E0560）。v1 的 `for_lifecycle_tests` 缺失项已随夹具实现消失——Red 不再含缺失测试设置（§0.1-1）。无 typo/夹具/环境类错误（编译期 Red，无需进程/捕获）。

### 4.2 `cargo check -p sr-itests --tests`（redb1-2，仅 container 目标，3 errors）

```text
error[E0432]: unresolved import `sr_pipeline::route::abort_started_routes`
  --> tests\sr-itests\tests\container.rs:36:5
error[E0599]: no method named `on_capture_stopping` found for struct `RouteHandle`  (1379 / 1386)
error: could not compile `sr-itests` (test "container") due to 3 previous errors
```

其余 itest 目标全部照旧编译（仅 container 受影响，与写入面一致）。

### 4.3 v3 行为 Red（Green 实现后复核回归；`redb1-3-v3-reconciliation.log`）

`cargo test -p sr-pipeline --lib lifecycle_b1`（生产已 Green、编译通过）：

```text
running 11 tests
test ...::unit_abort_routes_empty_ok ... ok
test ...::unit_plain_stop_promotes_latched_loss_at_entry ... FAILED
test ...::unit_abort_routes_unresolved_outcome_not_success ... FAILED
test ...::unit_abort_routes_cleanup_error_propagates_without_recursive_delete ... ok
test ...::unit_set_stop_notice_producer_path_promotes_latched_target_loss ... FAILED
test ...::unit_stop_notice_first_write_and_region_loss_promotion ... ok
test ...::unit_on_capture_stopping_one_shot_and_late_attach ... ok
test ...::unit_abort_routes_cancels_all_before_wait ... ok
test ...::unit_stop_notice_plain_stop_and_read_promotion ... ok
test ...::unit_stop_notice_concurrent_first_write_serialized ... ok
test ...::unit_abort_routes_cleanup_ownership_and_foreign_reserved_path ... ok

failures:
    route::tests::lifecycle_b1_tests::unit_abort_routes_unresolved_outcome_not_success
    route::tests::lifecycle_b1_tests::unit_plain_stop_promotes_latched_loss_at_entry
    route::tests::lifecycle_b1_tests::unit_set_stop_notice_producer_path_promotes_latched_target_loss

test result: FAILED. 8 passed; 3 failed; 0 ignored; 0 measured; 47 filtered out; finished in 0.01s
```

失败原因逐条对应缺口（完整 panic 文本见日志）：
① `endpoint 必须是显示器标签… left: Some("{0.0.0.00000000}.{…guid}")  right: Some("DELL U2720Q")`（生产者路径绕过仲裁）；
② `普通停止必须在入口提升已 latch 首因（不得只置标志位、留空槽位）`（槽位为空）；
③ `未决收尾（join 后仍 WaitTimeout）不得报告回滚成功（得到 Ok(())）`（Err 分支未上报未决）。

## 5. 归因与绿阶段就绪审计

- 错误类别全集 = {E0599, E0560, E0425, E0432}，逐一核对行号均在新测试/新导入/夹具钉子字段内；夹具本身已完整实现并参与编译（除两个钉子字段外无 E0063 缺字段错误）。
- **v1→v2 纠偏**（父会话复核）：① 夹具由「钉子」改为本模块完整实现（Green 只补生产字段/API，不写测试夹具）；② first-write 对照组改用区域夹具使后到 latch 真实写入；③ 补清理失败传播用例（§2 表）。
- 预修一处绿阶段才会暴露的接收者借用冲突（hook 重入场景 closure 捕获 handle 与方法接收者互斥 → E0505）：改为 outer/inner 双 handle 持同一 `Arc<Shared>`。
- 确定性设计：无时间敏感断言（顺序观察=线程观察 `is_cancelled` + 5s 兜底放行；死锁防护=独立线程 + `recv_timeout(5s)` 转可诊断失败）；并发测试只断言不变量（单一胜出者字段成对 / latch 恒胜出），不依赖线程调度；清理失败用例用「目录当成品位」确定性触发 remove_file 失败（Windows/文件语义，无权限注入）。
- 真实进程需求归类：仅 `it_abort_started_routes_real_rollback` 为 L2（沿用 container.rs 既有 `#[ignore]` 显式执行 + `blocked` 环境缺失语义，非 skip 通过）。

## 6. 未测/移交（非缺陷）

- REQ-6 边框窗口生命周期（prepare/show/dispose 确认、token 失效）、StartBatch 提交门竞态、REQ-7 revision 合并与 commands 层快照/事件：B2/命令层范围（新 `src-tauri` 测试文件，不与本红共享写入）。
- `graceful_stop`/sidecar 退出路径在生产 wiring 中调用 `begin_capture_stopping` 的时机（stop_capture/remux 之前）由 L2 用例 `it_abort_started_routes_real_rollback` 的 hook 触发断言覆盖（Green 后显式执行）。
- Shared 新增字段（hook 槽/显示器标签）具体命名由实现者定；本红仅通过公开/钉子接口观察行为。

## 7. 验证预算

本报告 = B1 Red（v3，含 Green 首轮复核回归）+ REQ 映射。B1 Green 执行者（同一会话）：
按 §0.2 修复三处缺口（生产者路径并入单一仲裁器 / 普通停止入口提升 / 未决收尾上报 Err）后
重跑 `cargo test -p sr-pipeline --lib lifecycle_b1`（应 **11/11** 通过）与
`cargo check -p sr-itests --tests`；L2 用例按 spec §5 于汇合阶段显式 `--ignored` 执行。
完整 `cargo fmt --all --check` / `cargo test --workspace` 仅汇合后统一一次。
