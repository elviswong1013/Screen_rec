# 007 TDD-B2 内聚家族修正 —— 验证失败 STOP/REVISE 证据报告（非 Green）

- 日期: 2026-11-11
- 上游: watchdog `ses_e4b1e98c9ffeExjc1a54xICxmh` GO（**同一执行者一次内聚生产修正**，非功能验收）；方案 `docs/reviews/007-b2-policy-lifecycle-review-2026-11-10.md`（APPROVED 内聚修正计划）；家族 Red `docs/milestones/007-tdd-b2-family-red.md` §8/9（v3 冻结）。
- 角色: 代码执行员。写入范围遵守: 仅 `src-tauri/src/region_border.rs` 生产前缀（锚点 `#[cfg(test)]\nmod tests {` 之前）+ 本报告 + 对旧 `007-tdd-b2-green.md` 的更正声明（原内容保留）。
- **结论: 一次内聚修正已交付但聚焦验证失败（0/16）。按预算硬性规定 STOP——无自动补丁、零测试改动、生产停止在当前状态，等待 watchdog/orchestrator 裁决。本报告不声称 Green、不声称功能完整。**

## 1. 交付的内聚修正（已落盘；设计本身完整覆盖 5 项批准要求）

1. **统一 token 登记**：`TokenEntry { state, deadline, original_cause, cleanup_failure }`；`TokenState` 增加在途阶段 `Preparing`/`Showing`（prepare/show **入口原子预留**，短临界区）；未决语义由记录派生（`has_pending_cleanup()`），删除分离计数器 `pending_disposals`。
2. **单一原子提交仲裁** `commit_if_current(shared, token, expect, next, deadline)`（模块级自由函数，签名与内核测试钉住一致）：取消/已销毁、关闭、线程死亡、期望态不符、期限已过 → Err，**绝不覆盖 `CancelRequested`**；被真实 prepare/show 提交点共用。
3. **唯一拥有线程清理路径** `attempt_token_cleanup`：prepare/show 失败、确认超时回滚、dispose、健康撤框、关闭收敛全部经它——销毁失败**保留**窗口登记 + `CancelRequested` + 独立清理诊断（`CLEANUP_RETRY=25ms` 有界重试）；仅确认成功（或确认无窗口且无在途创建）→ `Destroyed`；原始失败诊断独立保留（`Unavailable` 原文不变）。
4. **入场绝对截止 + 非阻塞投递**：deadline 进入命令；`try_send`（队列满/断开 → 失效已受理操作 + 明确 Err）；各原生阶段前 + 显示前 + 提交时复查；移除 `cmd_tx` Mutex（本机 rustc 1.99.0 `SyncSender: Sync`，已核实）。
5. **关闭/Drop 经同一登记**（无 Shutdown 命令、无第二队列/线程）：失效全部未完成 token；拥有线程确认全部清理才置 `shutdown_done` 并退出；Drop 只请求不 join（无反向 inner→sender 锁序）。
6. **公平工作轮**：每轮 = 清理收敛 → 健康（全局周期，新 show 不重置）→ **至多 1 条**命令（无 `continue` 饿死）；健康失效 → 清理尝试 → 恰一次故障通知（销毁失败也送达）。

## 2. 验证结果（STOP 依据；原始 UTF-8 日志）

日志目录 `C:\Users\elvis\AppData\Local\Temp\opencode\screenrec-007-b2-family-green-20261111\`（.NET `ProcessStartInfo` + UTF8 双流异步捕获，`capture-utf8.ps1` 复用）：

| 命令 | 结果 |
|---|---|
| `cargo test -p screen-rec --lib region_border::`（focused） | **exit=101：0 passed; 16 failed**（`family-green-focused.log`） |
| `cargo check -p screen-rec`（正常构建门） | **exit=0 Finished**（`normal-check.log`；region_border 为 cfg(test) 隔离） |
| 冻结完整性 | v3 测试后缀（`tests-suffix.rs`，SHA `295A2AD6…D4AA6D0`）运行**前后均与在树文件 byte-identical**；生产前缀为唯一改动面 |
| 预存在未决项（非本轮、如实报告） | `src-tauri/tests/region_border_windows.rs`（未跟踪 L2 集成目标）`use region_border::WindowsBorderNative` E0432——真实适配器属后续独立 Red/Green，红冻结前缀即无该类型，本轮不触碰；`region.rs` `is_closing` never-used 与冻结测试 `Caller.token` never-read/26 项格式差异为测试侧既有事项 |

## 3. 精确根因（单一交付缺陷；证据 = `family-green-focused.log`）

**16/16 全部失败，其中 15 条失败信息引用同一值 `InvalidToken(BorderToken(1))`（其余为该失败的下游 panic）**——首个 prepare 即被拒，单一根因：

`handle_prepare` 的权威前置匹配臂（当前交付版本）：

```rust
match st.tokens.get(&token.0).map(|e| e.state) {
    Some(TokenState::CancelRequested) | Some(TokenState::Destroyed) => InvalidToken,
    Some(TokenState::Preparing) if Instant::now() > deadline => InvalidToken,
    Some(_) => InvalidToken,        // ← 缺陷：token 自身新鲜的 Preparing 预留落入此臂
    None => InvalidToken,
}
```

工作线程弹出 prepare 命令时，该 token 的登记正是**自己入口预留的 `Preparing`**（未过期），却落入 `Some(_)`（陈旧期望臂）→ 零原生操作跳过 + 回执 `InvalidToken` → 所有 prepare 全部失败，下游全部家族/原九项连锁失败（thread_death 期望 Fault 得 InvalidToken；family 2 的公开前置 prepare 全败等）。`handle_show` 的前置臂书写正确（`Showing → 放行`），与失败模式（全部止于首个 prepare）一致。

**拟议最小更正（未实施，待 watchdog/orchestrator 批准后一次完成）**：`Preparing` 未过期臂显式放行（proceed），仅 `CancelRequested/Destroyed/过期 Preparing/其他态（Prepared/Shown/Showing 陈旧重复）` → InvalidToken。属**同一内聚修正的交付缺陷更正**，非行为设计变更、非逐测试补丁。

## 4. 预算合规声明

- 本轮交付为**一次内聚修正**（5 项要求一次落盘），非逐测试补丁。
- 聚焦验证失败 → **立即停止**：未再改动源码、未跑第三次、未改任何测试/夹具/断言、未加 blanket allow。
- 冻结完整性运行前后两次核验通过；无 lib/commands/route/sidecar/ui/Cargo/deps 提交；无新公共 API/测试钩子；公共 manager 8 签名/native 9 方法/管线 3 接口未变。

## 5. 待裁决项

1. 是否批准上节「单一匹配臂更正」作为同一内聚修正的完成（预期 16/16）。
2. 16 项测试中 9 项原测试的失败全部由同一根因连锁导致——无任何原断言被放宽或绕过。
3. 未解决非功能项（如实）：L2 `region_border_windows` 目标 E0432（真实适配器未实现）；测试侧 `Caller.token`/26 格式差异（作者清理）；无 Windows/L2/交互运行。
