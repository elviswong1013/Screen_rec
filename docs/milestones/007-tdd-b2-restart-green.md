# 007 TDD-B2 重开 Green 报告（一次内聚生命周期实现；策略层聚焦验收）

- 日期：2026-11-11
- 角色：executor-backup（新实现 lane；仅生产前缀 + 本报告）
- 依据：`docs/reviews/007-b2-restart-transition-plan-2026-11-11.md`（plan-reviewer APPROVED，含 §7 条件）、`docs/test-fix/2026-11-11-007-b2-lifecycle.md`（旧 STOP 不重置）、`docs/milestones/007-tdd-b2-restart-red.md` §7、watchdog `ses_e4b1e98c9ffeExjc1a54xICxmh` 最终 **GO（仅一次 executor-backup Green）**。
- 结论先行：生产前缀已完成**一次**集中重写；唯一聚焦命令 `cargo test -p screen-rec --lib region_border::` **exit 0，22 passed / 0 failed**（耗时 2.11s）。此后按预算执行 `cargo check -p screen-rec`（Finished）、前缀单独 rustfmt 检查（exit 0）、22 项函数原始跨度与冻结后缀完整性检查（22/22）。**未自动补丁、未重复聚焦运行**。

> 本报告仅表示 B2 **策略层** Green 与聚焦验收通过，**不**表示 007 功能完成、不表示原生 Windows 适配器/L2/B3/交互/安装包验收，规格仍为 Approved（未改为 Implemented）。

## 1. 写入范围与基线保留

| 文件 | 动作 |
|---|---|
| `src-tauri/src/region_border.rs` | **仅生产前缀**（`#[cfg(test)]\nmod tests {` 锚点之前）整体替换；测试后缀逐字节未动 |
| `docs/milestones/007-tdd-b2-restart-green.md` | 本报告（新增） |

- 未改：测试后缀、任何测试函数、`lib.rs`、命令层、B3/UI/pipeline/Cargo/依赖/原生 Windows adapter/安装器/用户应用。
- 工作树其余 dirty/untracked 文件均为既有基线，**未清理、未触碰**；`git status --porcelain=v1` 在交付后与本检查点开始时一致（仅新增本报告）。
- 未提交、未推送、未安装、未启动/关闭用户应用、未做交互录屏。

## 2. 冻结与完整性（实测）

| 工件 | 字节 | SHA256 |
|---|---:|---|
| 旧生产前缀（baseline，仅参考） | 50,944 | `058CC7E8246D770EA1E7EA5637E5A1B352FB57339C5A7FBC0A96C8DA29C3F3B9` |
| **新生产前缀** | **56,355** | **`A473CB0D4F73B5EA5833507F34C6FB6C930A9F448ABAC41FD8CE1CA146A43263`** |
| 冻结测试后缀（未改） | 139,506 | `6FB2D16C54B12D39E916015F78DA0453176D69EEA702DDB4A388BE514149102A` |
| 安装后整文件 | 195,861 | `D5DE11B1BC2F1B3500E2FF24F4AF4035B962B723BDCED311C6DBE7FF2AEB48DB` |

- 锚点正则 `(?m)^#\[cfg\(test\)\]\r?\nmod tests \{` 在安装文件中**恰 1 处**匹配；锚点物理行 = **1336**。模块文档中的 `#[cfg(test)]` 行内引用不构成第二锚点。
- 安装后测试后缀与冻结文件**逐字节相同**（长度 + SHA + 逐字节比较均为真）。
- `functions-22.json` 独立复核：22 个函数 raw span 的 SHA256、出现性、UTF-8 字节数 **22/22 全部匹配**；旧 16 项因整个后缀逐字节未动而保持原始字节（不依赖测试通过替代）。
- 旧 26 项测试既有格式差异与 `Caller.token` 警告按指令**完全延期**：未改动、未加 blanket allow。

## 3. 实现要点（生产前缀锚点）

行号为安装后 `region_border.rs` 生产前缀内行号。

### 3.1 公共入口与统一登记

- `pub fn prepare`：L1061。入场即生成**唯一绝对 deadline**；死亡/关闭/全局未决/重复 token 检查后，在短临界区原子预留 `Preparing`（L1081），随后非阻塞 `submit`（L1092）；队列满/断开 → `cancel_token_at_entry`（失效已预留操作）并返回明确 Fault（L1099）。
- `pub fn show`：L1107。仅 `Prepared` 可受理（与队列无关）；其他 token 未决清理同样拒绝；原子预留 `Showing` 并写入同一 deadline（L1126）；投递失败同样失效。
- `fn wait_reply`：L1276。收取**前**判截止（L1283），`recv_timeout` 只用 `min(remaining, POLL_SLICE)`（L1288），收到 `Ok(())` 后**再**判截止（L1290）；过期成功失效本 token 并返回 `ConfirmTimeout`。公共两方法各自只创建一个 deadline 并同时用于命令与回执。
- `fn submit`：L1144，`try_send` 非阻塞；Full/Disconnected 明确 Fault。

### 3.2 单一提交仲裁（冻结内核）

- `fn commit_if_current(shared: &Shared, token: BorderToken, expect: TokenState, next: TokenState, deadline: Instant) -> Result<(), BorderError>`：L463，签名逐字保持。
- 同一临界区内检查 dead → closing → 本 token 相位/取消/销毁 → 期限，通过后才写入 `next`；真实 prepare 成功路径（L766）与 show 成功路径（L833）共用。

### 3.3 失效先于清理、唯一清理路径与诊断保留

- `fn invalidate_with_cause`：L403。**先**原子置 `CancelRequested`（销毁/已取消不动）并首次写入原始原因，再唤醒；所有失败/取消/健康/死亡路径先经此。
- `fn attempt_token_cleanup`：L501。唯一原生销毁点；成功才移除 owner-local live 并收敛 `Destroyed`（L513–516）；Err 保留 live + `PendingCleanup` + 清理失败诊断（L518–521）。
- `fn resolve_destroyed`：L434，收敛不清诊断；`fn note_cleanup_failure`：L450，仅写最近失败；不存在“清理成功抹历史诊断”的路径。
- 周期重试 `fn process_cleanups`：L539，25ms 有界节奏（L557–561），非忙等；只处理已失效登记。

### 3.4 prepare/show 阶段复查与错误顺序

- `handle_prepare`：L664。执行起点仲裁（L673）→ build（L678）→ 复查（L693）→ DWM（L698）→ **能力查询返回后、创建前复查**（L713–717）→ create（L727）→ **创建成功立即登记 live**（L737）→ 复查（L738）→ set_exclusion（L743）→ 复查（L749）→ get_exclusion（L754）→ 提交（L766）。任何原生失败均先失效（含原始原因）再统一清理。
- `handle_show`：L785。起点仲裁（L793）→ live 查找（L797）→ 显示前健康（L810）及阻塞返回后的复查（L821）→ 原生显示（L826）→ **Err 分支先于任何 Shown 提交**（L827–831）→ 成功才进入 `Showing→Shown` 仲裁（L833）；提交失败一律撤下（L845）。
- 死亡/关闭/取消/期限在 `prepare_entry_error`（L571）、`show_entry_error`（L597）、`current_phase_error`（L620）分别检查；全局未决门槛仅出现在公共入口（L1073；show 见 L1123）与 owner 执行排队命令的**起点**（L590/L612），不在阶段中途中止无关在飞操作。

### 3.5 健康、死亡、关闭

- `run_health_if_due`：L856。只采样 `Shown`；失效 → 先失效并保留原因（L894）→ 统一清理尝试（L895）→ 恰一次故障通知（L896–902，销毁失败也送达）；不自动修复/重建。
- `handle_owner_death`：L911。**先**在锁内失效全部未决登记并首次写原因（status 不再 Shown），**再** `mark_dead` 唤醒，**最后**按 token 发送既有故障通道；全程无原生调用。`Shared::lock`（L341）与 `wait_on_state`（L364）均容忍锁毒化，`status`/`take_fault_receiver`/`dispose`/`shutdown` 共用；死亡回调无 `expect`/`unwrap` 递归 panic。
- `worker_loop`：L941。每轮：清理收敛 → 健康（含系统唤醒 forced）→ **至多一条**命令 → 关闭收敛（L990–995）→ 短有界等待；无 `continue` 绕过；新 show 不重置 `last_health`。
- `shutdown`：L1199，同一登记 closing + 失效全部；有界 Condvar 等待，仅 `shutdown_done` 才 Ok，未确认如实 Err（含诊断）。`Drop`：L1318，只请求关闭、不 join/不等待、无额外队列/回收线程。

## 4. 不变量核对（PASS / FAIL / 未运行）

| # | 不变量 | 结果 | 证据 |
|---:|---|---|---|
| 1 | 公共 prepare/show 原子预留 `Preparing`/`Showing` 后再投递；满队/断开非阻塞 Err + 失效 | **PASS** | 源码 L1061–1141；聚焦 22/22 |
| 2 | `commit_if_current` 精确签名；期望相位/取消/死亡/关闭/期限同一临界区；prepare/show 共用 | **PASS** | 源码 L463–495、L766、L833；内核测试通过 |
| 3 | 原生 Show Err 先于任何 Shown 提交；阻塞观察期状态 `PendingCleanup` | **PASS** | 源码 L826–849；`restart_show_error_not_shown` 通过（严格顺序由源码承担） |
| 4 | 每个原生阶段前复查；build/DWM/health 返回后、后续 create/show/config 前；能力期间取消/截止不创建 | **PASS** | 源码 L693、L713–717、L738、L749、L821；`restart_capability_cancel_deadline` 通过 |
| 5 | 公共入口 + owner 执行起点检查全局未决；已入队 B 在 A 未决时零创建；不中止无关在飞操作 | **PASS** | 源码 L590/L612/L1073/L1123；`restart_queued_admission_rechecked`、`dispose_atomic_under_full_queue` 通过 |
| 6 | 任意失败/取消/健康/死亡先原子失效 + 保留原因，后统一清理；阻塞销毁期间不得 Shown/Prepared | **PASS** | 源码 L403、L501、L894；D-001/D-004 重启测试通过 |
| 7 | 创建成功立即登记 owner-local live；仅确认销毁（或确认无窗口且无迟到创建）→ Destroyed | **PASS** | 源码 L737、L507–516；失败矩阵/确认超时测试通过 |
| 8 | 销毁 Err 保留 live + Pending + cleanup_failure，25ms 有界重试；清理成功不抹历史诊断 | **PASS** | 源码 L518–521、L434–457、L539–566；`restart_ack_and_diagnostics`(b) 通过 |
| 9 | 死亡先失效未决登记（status 非 Shown）再发布 dead；按 token 故障通知；毒化锁容错；死亡路径零原生调用 | **PASS（源码）+ 测试覆盖 fake 级行为** | 源码 L341–373、L911–935；`restart_owner_death_with_live_window` 通过；真实 HWND 回收不在证明范围 |
| 10 | shutdown 有界等待，仅全部确认清理才 Ok；Drop 不等待并经同一登记清理全部（含未提交 Prepared） | **PASS** | 源码 L1199–1251、L1318–1335；`family_drop_full_queue`、`family_health_shutdown_pending_evidence` 通过 |
| 11 | 每轮维护/唤醒/健康先于至多一条命令；新 show 不重置旧健康周期 | **PASS** | 源码 L947–1001；`family_maintenance_fairness`、健康系统消息场景通过 |
| 12 | `wait_reply` 收取前后判截止、只用剩余预算；过期成功失效 token 并 Err | **PASS** | 源码 L1282–1307；`restart_ack_and_diagnostics`(a) 通过 |
| 13 | manager 8 公共签名、native trait 9 方法、pipeline 3 接口不变 | **PASS** | 新旧前缀 `pub fn` 逐条一致；trait 段未动；pipeline 文件零改动 |
| 14 | 单 owner 原生线程；Send+Sync 安全组合；无 `unsafe impl`；不持 registry 锁调用/等待原生 | **PASS** | 源码结构；`window_policy...` 线程断言通过；全部 `lock()` 站点人工核对无原生调用 |
| 15 | 生产无测试钩子/兼容 shim；无遗留死代码 | **PASS** | 旧 `cleanup_late_or_failed`/`stale_for_commit`/`clear_cleanup_failure` 等被单一路径替代，无残留定义 |
| 16 | 真实 Windows adapter / WGC 像素/焦点/穿透 / L2 / 全工作区 / 交互 / 安装包 | **未运行（超范围）** | 本检查点仅策略层；`cargo check` 不编译 cfg(test) 模块，不构成原生证明 |

## 5. 验证命令与原始证据

UTF-8 捕获（.NET `ProcessStartInfo`，stdout/stderr 均 `ReadToEndAsync` 后再 `WaitForExit`），日志目录：
`C:\Users\elvis\AppData\Local\Temp\opencode\screenrec-007-b2-restart-green-20261111\`

| # | 命令 | 退出码 | 结果 | 原始日志 |
|---:|---|---:|---|---|
| 1 | `cargo test -p screen-rec --lib region_border::`（唯一聚焦运行，未重复） | **0** | **22 passed; 0 failed; 0 ignored; 96 filtered out; finished in 2.11s** | `focused-22-run.stdout.log` / `.stderr.log` / `.meta.txt` |
| 2 | `cargo check -p screen-rec` | **0** | `Finished dev profile`（仅既有 `region.rs: is_closing` dead_code 警告，与本模块无关） | `cargo-check.stdout.log` / `.stderr.log` / `.meta.txt` |
| 3 | `rustfmt --edition 2021 --check installed-production-prefix-check.rs`（仅前缀） | **0** | 前缀格式检查通过 | 终端记录（本报告 §2 前缀哈希） |
| 4 | 22 函数 raw span 复核（`functions-22.json`） | — | **OK=22 / FAIL=0**（SHA、出现性、字节数均匹配） | 终端记录 |

- 聚焦运行 stderr 仅 1 条警告：测试后缀内已知延期的 `field token is never read`（`Caller.token`，L2797），按指令未处理；**生产前缀无警告**。
- 未运行（按预算/范围禁止）：完整 workspace、`cargo fmt --all`、整文件 rustfmt、L2、原生 adapter、交互录屏、`appkill`、安装器、提交/推送。

## 6. 边界与不外推

1. 22/22 只证明本模块策略/协议层在当前 fake 夹具下的行为与既有契约；**不能**替代原生 Windows 适配器、WGC 像素/焦点/鼠标穿透、真实 affinity/DWM 行为验收。
2. `show_error_not_shown` 的阻塞观察证明稳定边界，不单独证明“从未瞬态 Shown”；严格 Err→提交顺序由本报告 §3.4 源码锚点承担（与 plan §4/§7 分工一致）。
3. owner 死亡后的真实 HWND/GDI 回收未知、不伪称已清理；poisoned registry 恢复为源码级容错，fake 锁不毒化，未由测试证明。
4. 旧 STOP 不被本 Green 重置；旧 16 项原始字节、历史 Red 工件与父会话冻结保持原样。最终功能接线（B3）、完整工作区与最终 acceptor 仍未完成。

## 7. 变更文件

- `src-tauri/src/region_border.rs`（生产前缀：1,335 行 / 56,355 B；锚点后测试后缀 139,506 B 逐字节未动）
- `docs/milestones/007-tdd-b2-restart-green.md`（本报告）

无其他文件改动；无提交、无推送。
