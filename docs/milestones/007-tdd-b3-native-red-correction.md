# 007 TDD-B3 Native Red 修正报告（TD-007-B3-1：R1–R6 / TC-1..7）

- 日期：2026-11-12
- 角色：**test-writer（B3 Native Red）**；本会话未写生产 Green，未修改 `region_border.rs`（含 wiring）、旧 22 测试、`windows_backend`/L2、`commands`/`lib`/pipeline/UI/Cargo、已批准 spec/plan/proposal/audit。
- 授权：用户在精确问题中明确答复 **“批准测试修正（推荐）”**，批准 `docs/reviews/007-b3-native-test-correction-proposal-2026-11-12.md`（SHA256 `864913974194C936258ADF7747648230B678669F4925959F3D801351D1C19AB6`）的 R1–R6、TC-1..7 及全部边界；plan-reviewer 对原 124 行提案 + 1559 行候选返回 **APPROVED FOR USER PROPOSAL**。本报告不把该批准称为 Green/验收通过。
- 写入范围：仅 `src-tauri/src/region_border/b3_tests.rs` 与本报告。原候选/原报告/raw 日志保留，不 reset/覆盖用户已有改动。
- 结论先行：修正后的测试文件 SHA256 **`B94F3A7A374A8E49FA0A8656CB93A012C3E54A338C6AA0F8313FFEFC77CB634E`**（66,784 B）；指定 focused 命令仅运行一次，**exit 101、42 errors、0 tests ran**。全部错误仍只指向已批准但未实现的 `NativeSnapshot`/`NativeTokenSnapshot` 与 4 个 bridge 方法；没有语法/fixture/类型推断错误。不能据此声称任何 TC 行为通过。

## 1. TC-1..7 与精确修正

| TC | 修正后证据 | 具体变更 |
|---|---|---|
| TC-1 | `unit_b3_admission_blocks_all_start_paths`（A） | R1：两窗口已显示且 destroy 持续 Err 时，`visible_windows()==2`；新增 fake-only `is_visible(token)` 断言 healthy 与 pending 两窗口均可见；断言 healthy=Shown、pending=PendingCleanup；全局 preflight/commit 仍拒绝。 |
| TC-2 | `unit_b3_preflight_timeout_does_not_cancel_healthy_routes`（A） | R2：局部 `config=cfg_b3(2000,300,60_000,8)` 并保存 `budget=config.confirm_timeout`；新增 `TimedCall`/`bg_timed`，调用线程在紧邻调用前/返回后记录 `entered_at/returned_at`，返回后先记时再 channel send；以实际调用线程时戳断言 `returned-entered >= budget` 且 `<= budget+1500ms`。`health_gate.open()` 后先完成一次成功后续 `preflight` 作为单 owner 串行屏障，再检查两健康路仍 Shown/可见、无 destroy、无 dummy token、历史诊断不变。 |
| TC-3 | 同测试（B） | R3：删除 prepare 填充者/取消路径。capacity 1 + owner wait gate 下启动两个公共 `preflight` 候选；动态记录一个在自身 2s 入口预算内返回的明确 `Fault` loser，另一个仍 `Empty` pending；此时断言 `dead=false/closing=false/pending_cleanup=false` 且 token 集仅 healthy。放行 owner，有界回收 winner（必须 Ok），再以成功后续 preflight 结束串行观察；健康路保持 Shown/可见/无 destroy。 |
| TC-4 | `unit_b3_fast_invalidate_does_not_wait` | R3：删除 100ms 入队 sleep。owner 卡在 t1 create；t2 先留下公开登记后启动 t3；两个有标识 prepare 候选动态产生一个入口预算内明确 `Fault` loser 与另一个仍等待者，动态识别真正排队 token。随后在截止前快速 invalidate t1/排队 token/落选者（各 <200ms）；放行 create 后收集全部后台结果，断言候选零 create/show、t1 迟到 create 回滚、t1/t2/t3 最终 Destroyed、窗口清零。无队列/sender/私有 map 探测。 |
| TC-5 | `unit_b3_border_diagnostics_redacted_and_sticky`（F） | R4：保留 in-flight 探测→并发 invalidate→放行晚到 `NativeError`→原文无条件保留。删除 `root_after_cancel` 的 `if let Some(root)` 可选覆盖宣称；不伪造 dispose-root/私有 registry。既有 root+later raw 合并与保留改列强制源码门 **S2（PENDING）**；本测试只提供 late-raw 可执行证据。 |
| TC-6 | `unit_b3_admission_forces_fresh_health`（A） | R5：保留“periodic 远未到期但 admission 仍鲜新检查、raw fault、无额外窗口”的执行断言；删除 show+固定计时窗的 anchor 子例，不再用 show 当周期锚点。真实 Admission 分支/调用链不写 anchor/deadline、不调用 forced 周期入口改列强制源码门 **S1（PENDING）**，不增加 executable PASS。 |
| TC-7 | `unit_b3_admission_blocks_all_start_paths`（D）、全部守卫 | R6：`B3Guard` 持 fake handle；Drop 在 fake 短锁内恢复 build/DWM/create/set/get/show/destroy/health 脚本与 `panic_on`，收集并移除六类门闩，释放 fake 锁后再 open，最后有界 shutdown；不清 ops/windows/诊断。diagnostic E 补守卫。新增 guard-only active **test panic** 子例：内层安装守卫、建立持续 destroy Err + 阻塞门闩后主动 panic，`catch_unwind` 观察展开；随后有界确认门闩移除、manager 可确认关闭、原操作日志/ destroy 记录仍在。正常路径补显式 shutdown/收敛结果检查与后台结果有界回收。 |

所有 8 个原测试名保持不变，无新增测试家族、无 `#[ignore]`/skip、无删除失败边界：
`unit_b3_preflight_rejects_before_create`、`unit_b3_admission_forces_fresh_health`、`unit_b3_admission_blocks_all_start_paths`、`unit_b3_empty_token_commit_owner_death_linearized`、`unit_b3_preflight_timeout_does_not_cancel_healthy_routes`、`unit_b3_fast_invalidate_does_not_wait`、`unit_b3_native_invalidation_precedes_dispatch_commit`、`unit_b3_border_diagnostics_redacted_and_sticky`。

其余原有有效断言保留：preShow/periodic/system/Admission 原始错误、独立 `cleanup_failure`、Destroyed 后诊断历史、空 token death 线性化、native invalidate 先于 commit、source_token 排序/格式等。

## 2. 强制源码门 S1 / S2（PENDING，非执行证据）

- **S1（periodic anchor）PENDING**：未来 Actor Green 交付必须完整审阅真实 Admission 分支及调用链，确认不写 periodic anchor/deadline、不调用会重置锚点的 forced 周期入口。源码门需单独记 SOURCE PASS/FAIL/PENDING；未满足不能关闭 Actor Green。本修正**不提供** anchor 行为公共路径证明，也不新增时钟/调度器。
- **S2（root + later raw）PENDING**：未来 Actor Green 交付必须审阅真实原始诊断/晚到 raw 合并路径，确认已有非空原始原因不会被静默覆盖/丢失，独立清理错误与销毁后历史仍保留。当前取消/invalidate/dispose 路径不写 `original_cause`；本测试不写私有 registry、不制造假 root，也不以可选分支宣称覆盖。S2 未满足不能关闭 Actor Green；将来若有自然形成的真实生产 helper，另提精确测试提案。

## 3. 守卫与 teardown 限制

- `B3Guard` 现在持 `B3FakeHandle` + manager；Drop 先短锁恢复脚本、`take` 全部门闩，再释放锁、打开门闩，最后有界 `shutdown`。不清理 fake 操作日志、窗口表或已捕获诊断；在飞 fake 调用已复制的旧 Err 可再返回一次，后续重试才见恢复值。
- 正常路径补显式 shutdown/收敛检查及后台结果有界回收；guard-only 子例只观察 **active test panic** 下的 RAII 清理，不 catch 产品 panic、不声称事务恢复。
- 预期 owner-death 子例保持诚实边界：不强制终止线程、不宣称资源已清理/无残留线程；能确认则确认，未知则保留诊断并报告。时间窗口不覆盖进程暂停或极端调度，不冒称硬实时保证。

## 4. 验证命令、原始证据与错误分类

指定命令（仅执行一次）：

```text
cargo test -p screen-rec --lib region_border::b3_tests
```

实际结果：

- 开始：`2026-11-12T15:17:58.1374471+08:00`；结束：`2026-11-12T15:18:18.1600899+08:00`
- exit：**101**
- stdout：**0 bytes**
- stderr：**16,242 bytes（UTF-8）**
- 测试运行数：**0**
- 错误：**42 total = 1 × E0432 + 41 × E0599**
  - E0432：`super::NativeSnapshot`、`super::NativeTokenSnapshot` 缺失（已批准 DTO）
  - E0599：`commit_if_shown` ×6、`invalidate` ×4、`preflight` ×12、`snapshot` ×19
  - 无其他错误 ID；无语法/fixture/类型推断/dependency 错误
- 唯一 warning：既有 `windows_backend::WindowsBorderNative` unused re-export（`region_border.rs:2819`，非本修正区域；未修）

原始日志/工件（新建目录，不覆盖原 Red 日志）：

`%LOCALAPPDATA%\Temp\opencode\screenrec-007-b3-native-red-correction-20261112\`
- `cargo-test.stdout.log`（0 B）
- `cargo-test.stderr.log`（16,242 B UTF-8）
- `command.txt`
- `run-metadata.json`（command/start/end/exit/bytes）
- `b3_tests.rs.corrected`（与仓库当前文件同哈希）
- `test-correction.patch`（相对原候选的完整差异）
- `integrity.json`（含 manifest 对照与保护哈希）

明确区分：这是**编译期缺失已批准接口**的 Red；零项测试执行，因此不声称任何行为测试 pass/fail，也不声称 TC 行为已通过。未追加第二次 cargo、未自动修错重跑。

## 5. 完整性与保护哈希

- 原候选（保留，不追溯接受）：`F7CCE3D06E3B0165D6C41378315CBE9C1434A66F37E5B6FE886DA740E0E8D845`（59,055 B）；原件/父会话 UNACCEPTED 归档保留。
- 修正后测试：**`B94F3A7A374A8E49FA0A8656CB93A012C3E54A338C6AA0F8313FFEFC77CB634E`**（66,784 B）；temp `b3_tests.rs.corrected` 同哈希。
- 原 Red 报告：`docs/milestones/007-tdd-b3-native-red.md` 仍为 `603E13366D8F32FDF291667659429A3C2EC5FB039B65A4971CCA060ED31318A1`（13,901 B），未改。
- Native root：`C57D892E3F6D0602665514466B9B274123114F09BCC4BA969D6A2A81D8033909`（260,486 B），未改。
- 旧 22 测试后缀：**139,506 B / `6FB2D16C54B12D39E916015F78DA0453176D69EEA702DDB4A388BE514149102A`**，未改。
- 冻结 `windows_backend`：**`BA506CF2C820FC13D10EDDBC6058BA2C6669468F44762AE70299934DBC0319D4`**，当前提取逐字节相同。
- 16 文件 manifest 对照：`src-tauri/src/region_border/b3_tests.rs` 为本修正目标（F7CC→B94F）；其余 15 项中 14 项匹配，唯一不匹配为 `docs/reviews/007-b3-formal-review-2026-11-11.md`：manifest 期望 16,727 B / `F78A5616…9B5C34F8`，当前 17,165 B / `1D8139B6…162299EB`，差异为文末追加的获批后审计文字（父会话所有；本会话未编辑）。此项须父会话 reconcile；不冒充“全部 16 项未变”。
- 图标、根/`src-tauri` Cargo、`Cargo.lock`、`lib.rs`、`commands.rs`、`route.rs`、UI app/测试、L2 fixture、spec 均与 manifest 匹配；未改 pipeline 三 API/依赖/feature。

## 6. 范围与下一步

- 未运行完整 suite、workspace check、clippy/lint、额外 cargo、真实 Windows/Tauri/WGC、交互式桌面、L2、安装器或提交；未新增依赖/feature；未写生产 stub/unmask/假启动算法。
- 未修改 `region_border.rs` wiring、旧 22、Windows backend/L2、commands/lib/pipeline/UI/Cargo、已批准 spec/plan/proposal/audit。
- 下一步（父会话编排）：完整读取本报告 + 修正后源码 + `test-correction.patch` + `integrity.json` + raw 日志 → 处理 formal-review 基线差异 → watchdog 下一检查点 → 批准后才讨论冻结/Actor Green。S1/S2 仍须未来独立源码门；未有公共路径行为证据前不得声称 root+later/anchor 行为通过。
