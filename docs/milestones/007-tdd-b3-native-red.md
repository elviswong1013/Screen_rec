# 007 TDD-B3 Native Red 报告（policy bridge / Admission / 全局准入 / 诊断保留）

- 日期：2026-11-11
- 角色：**test-writer（B3 Native Red）**，不是代码执行者；本会话未写任何生产 Green，未修改 `windows_backend`、旧 22 测试、`lib.rs`、`commands.rs`、Cargo/feature、UI、L2 fixtures 或管线 API。
- 授权与来源：`specs/007-region-recording-controls.md` v3（SD-007-B3-2）与 `docs/reviews/007-b3-implementation-plan-2026-11-11.md` Rev1；正式复审 APPROVED、Council 限定多数 APPROVED、watchdog **GO 仅 Red**。计划审阅原稿 304 行 SHA256 `2EBAD18317C853617F19ED7BC2B0271BFF942A6A0B0D4AC874A07C7EC4918FE0` 已存于 `screenrec-007-b3-v3-approved-20261111-220023/reviewed-rev1/`。本报告不把 Red 草案、编译失败或源码阅读称为 Green/运行验收。
- 写入范围：新增 `src-tauri/src/region_border/b3_tests.rs`；`src-tauri/src/region_border.rs` 仅在旧测试锚点前加入 `#[cfg(test)] mod b3_tests;`；新增本报告。没有其他仓库文件改动。
- 结论先行：focused 编译验证为 **exit 101，43 errors，0 tests ran**；全部错误仅指向计划 §2 已批准但尚不存在的 bridge/DTO/方法（`NativeSnapshot`、`NativeTokenSnapshot`、`invalidate`、`snapshot`、`preflight`、`commit_if_shown`）。没有测试被运行，因此**不声称任何新测试 pass/fail**；这是编译 Red，不是行为运行结果。

## 1. 交付物

| 路径 | 性质 |
|---|---|
| `src-tauri/src/region_border/b3_tests.rs` | 新 B3 Native 测试模块：8 个默认执行的测试 + 自足纯 std 夹具（无 Win32/无真实窗口）。 |
| `src-tauri/src/region_border.rs` | 仅 3 行 wiring：在旧 `#[cfg(test)] mod tests {` 前插入 `#[cfg(test)]\nmod b3_tests;`；旧测试后缀字节未动。 |
| `docs/milestones/007-tdd-b3-native-red.md` | 本报告。 |
| Temp `%LOCALAPPDATA%\Temp\opencode\screenrec-007-b3-native-red-20261111\` | 原始 UTF-8 日志、冻结副本、diff、`integrity.json`。 |

允许的可观测性：既有公共 manager API、操作日志、门闩、一次性就绪通道；新批准的 crate-private bridge 方法/DTO 仅按计划 §2 调用。未使用 raw `Command`、未写 token map、未探测命令队列/发送端内部、未加生产 test hook。旧 `FakeNative`/22 断言/屏障未被复用或修改；新夹具是独立 `B3FakeNative`（实现既有九方法）。

## 2. 八个测试 → REQ/AC/计划映射

| 测试（`region_border::b3_tests::`） | 映射 | 关键行为观察 |
|---|---|---|
| `unit_b3_preflight_rejects_before_create` | B3-AC1 / REQ-4/5/6/7/8 | 无 Shown/无边框请求时 `preflight` 不查询 build/DWM、不施加 19041；已有 Shown 健康路不禁用能力；新边框 build/DWM 不支持时在 `create`/`show` 前 `Unavailable` 拒绝，已有路保持 Shown/可见。 |
| `unit_b3_admission_forces_fresh_health` | B3-AC2 / REQ-5/7 | periodic 未到期时 `preflight` 仍对已有 Shown 做恰一次鲜新探测；原始 `NativeError` 故障经 fault 通道报告；健康 admission 不重置 periodic anchor（计时窗 1500ms/800ms/900ms，留有调度余量，不钉线程顺序）。 |
| `unit_b3_admission_blocks_all_start_paths` | B3-AC3 / REQ-6/7/8 | native 全局门：pending cleanup、closing、dead；空 token 与非空 commit 均拒绝且回调不执行；健康 Shown 不被取消。桌面 abort 未决属 B3-2 Desktop lane，本测试明确不伪造 Core handle。 |
| `unit_b3_empty_token_commit_owner_death_linearized` | B3-AC3/AC5 / REQ-6 | 两种合法顺序：commit-first（健康现场空 token commit Ok + 回调执行）；death-first（owner 在空登记上死亡后 `dead && closing`，空 token commit Err、回调不执行）。行为断言不猜私有字段；`Inner.closing` 源码绑定作为补充证据见 §6。 |
| `unit_b3_preflight_timeout_does_not_cancel_healthy_routes` | B3-AC3 / REQ-6/7 | (A) owner 卡在鲜新健康探测：Admission 使用自身约 2s 绝对预算有界失败（>=1.5s、<3.5s），释放后健康路仍 Shown/可见、无 destroy、无 dummy token，其他 token 原始诊断不变；(B) 容量 1 + owner 等待门闩：两个 prepare 候选恰一者立即满队 Fault，证明队列被占；`preflight` 满队有界快速拒绝（<800ms），不取消健康路。 |
| `unit_b3_fast_invalidate_does_not_wait` | B3-AC4 / REQ-6 | owner 卡在 create、队列容量 1 时：`invalidate(t1)`/`invalidate(t2)` 均 <200ms 返回，状态先失效；迟到 `show` 立即 InvalidToken；放行后迟到 create 被回滚、排队命令零 create/零 show、最终 Destroyed 且窗口清零。 |
| `unit_b3_native_invalidation_precedes_dispatch_commit` | B3-AC5 / REQ-6 | `invalidate` 后 fault dispatcher 尚无事件时，`commit_if_shown` 已拒绝且回调不执行；有效 Shown 正向提交返回 `Ok(42)`；mixed tokens 整次拒绝；BORROWED probe 拒绝后仍可用且计数 0。真实 `Vec<RouteHandle>` 所有权保留由 Desktop lane 验证，本测试不伪造。 |
| `unit_b3_border_diagnostics_redacted_and_sticky` | B3-AC10 / REQ-7 | native 子例：preShow/periodic/system/newAdmission 四个探测点的原始 `NativeError` 均在分类前保留（non-redacted 原文，供 Desktop 出口后续脱敏）；`original_cause` 与 `cleanup_failure` 独立，确认 Destroyed 后仍保留；in-flight 探测期间并发取消后晚到 raw 不丢失（若取消已写 root，root+later raw 同时保留）；snapshot tokens 按 token 排序、source_token 为 `border-`+16 位小写 hex。Desktop 脱敏/sticky 子例延后。 |

所有新测试默认执行（无 `#[ignore]`）。当前因编译 Red 未运行；Green 后必须按上述语义通过，不得改断言/跳过。

## 3. 夹具完整性

- `B3FakeNative` 独立实现既有 `BorderNative` **九方法**：`query_build`、`is_composition_enabled`、`create_hidden_border`、`set_exclusion`、`get_exclusion`、`show_no_activate`、`destroy`、`health_snapshot`、`wait_wakeup`。纯 std，无 `WindowsBorderNative`/`win32`/`windows` 引用，无 `unsafe`，不创建真实窗口。
- 脚本化结果与确定性门闩：build/DWM/create/set/get/show/destroy/health 结果；`create/dwm/show/destroy/health/wait` 门闩。门闩等待均在 fake/state 锁之外；操作日志在锁内短记录。
- 一次性就绪信号：`bg_ready` 在调用前发送 ready，再回传结果；等待全部有界。`B3Guard` 在任意离开路径（含 panic 展开）先打开全部门闩，再对 manager 做有界 `shutdown`，不留永久阻塞的 owner 线程。
- 未使用旧测试模块任何符号；未修改旧 `FakeNative`、旧 22 断言、屏障或结果预期。未把缺失夹具/依赖/类型歧义混入本 Red。
- 公开 `RegionBorderManager` 既有 8 方法保持不变；仅新增测试通过计划 §2 的 crate-private 方法/DTO 访问。

## 4. 验证命令与原始证据（实际观察）

命令（`workingDirectory = C:\Users\elvis\Documents\From MSI\git_repository\Screen_rec`，`UseShellExecute=false`，`StandardOutputEncoding=StandardErrorEncoding=UTF8`，stdout/stderr 均 `ReadToEndAsync`）：

```text
cargo test -p screen-rec --lib region_border::b3_tests
```

实际结果：

- exit code：**101**
- stdout：**0 bytes**
- stderr：**16,574 bytes（UTF-8）**
- 测试运行数：**0**（编译失败；不能声称任何测试 pass/fail 或运行期 Red）
- 错误：**43 total = 1 × E0432 + 42 × E0599**
  - E0432：`super::NativeSnapshot`、`super::NativeTokenSnapshot` 不存在（计划 §2 批准 DTO）。
  - E0599：`commit_if_shown` ×6、`invalidate` ×7、`preflight` ×10、`snapshot` ×19。
  - 无其他错误 ID；无 fixture/dependency/type-ambiguity 错误。
- 唯一 warning：`unused import: windows_backend::WindowsBorderNative`（`region_border.rs:2819`，既有 re-export，不在本次改动区域；未修）。

原始日志（UTF-8，未经 PowerShell 管道转码）：

- `%LOCALAPPDATA%\Temp\opencode\screenrec-007-b3-native-red-20261111\cargo-test.stdout.log`
- `%LOCALAPPDATA%\Temp\opencode\screenrec-007-b3-native-red-20261111\cargo-test.stderr.log`
- `%LOCALAPPDATA%\Temp\opencode\screenrec-007-b3-native-red-20261111\integrity.json`
- `%LOCALAPPDATA%\Temp\opencode\screenrec-007-b3-native-red-20261111\wiring.patch`
- `%LOCALAPPDATA%\Temp\opencode\screenrec-007-b3-native-red-20261111\b3_tests.rs.frozen`

明确区分：这是**编译期缺失已批准接口**的 Red，不是已经执行到的行为失败；Green 后重新运行前不得把本结果改称运行 Red/通过。

## 5. 完整性与冻结证明

- 原 Native 全文件（写入前）：**260,459 B / SHA256 `0B2F8679F2DC9EEC97DC56835624C8101792EA974C239F009F4AA4B77DC65410`**。
- 本写入后全文件：**260,486 B / SHA256 `C57D892E3F6D0602665514466B9B274123114F09BCC4BA969D6A2A81D8033909`**。
- **只移除新声明**（精确移除 `#[cfg(test)]\nmod b3_tests;\n`，不做 rustfmt/尾随修复）：恢复 **260,459 B / `0B2F8679F2DC9EEC97DC56835624C8101792EA974C239F009F4AA4B77DC65410`**，与基线全文件逐字节一致（`integrity.json.restore_removing_only_declaration_*`）。
- 旧测试后缀（锚点正则 `(?m)^#\[cfg\(test\)\]\r?\nmod tests \{`；文档注释中的字面 needle 不是锚点）：**139,506 B / SHA256 `6FB2D16C54B12D39E916015F78DA0453176D69EEA702DDB4A388BE514149102A`**；`#[test]` 计数 **22**，与冻结基线一致；函数体/断言/屏障/预期未改。
- 冻结 `windows_backend` 完整模块：基线 `native-backend-frozen.rs` **63,328 B / `BA506CF2C820FC13D10EDDBC6058BA2C6669468F44762AE70299934DBC0319D4`**；当前 `region_border.rs` 提取（`#[cfg(windows)] mod windows_backend {` 至模块结束后的空行）**逐字节相等**，SHA 同为 `BA506CF2…C0319D4`。
- 新测试文件：**59,055 B / SHA256 `F7CCE3D06E3B0165D6C41378315CBE9C1434A66F37E5B6FE886DA740E0E8D845`**；冻结副本与仓库文件同哈希（`b3_tests.rs.frozen`）。
- wiring 实际 diff（`wiring.patch` 摘要）：仅在 `pub(crate) use windows_backend::WindowsBorderNative;` 与旧 `#[cfg(test)] mod tests {` 之间插入：`#[cfg(test)]` / `mod b3_tests;`。无其他生产前缀/尾段改动。
- 同一基线核对（本会话未改）：`src-tauri/icons/icon.ico` 63,298 B / `7A7530EC6F04B1DC07E049257053352771F3F18CC9C96765328F4ED2D83D208D`；`src-tauri/Cargo.toml` 1,809 B / `B72E7CEB612591631460ECE852B994659CCCC1FBEE1E927D5CC202C630C78E7F`；根 `Cargo.toml` 873 B / `6A8BFEB144C3EFE3150DAC1EE11421387985EF868B4DEE28557746DA864E745D`；`Cargo.lock` 122,672 B / `734D84FFF7B4A2F1198BF6058E5CF1694413614F4F23772125183CA91ED83C0C`；`src-tauri/src/lib.rs` 28,930 B / `19321F3941715671CF5E7C3DC0E196A119D4658EF6FC6FA8FF949F1724404F9A`；`src-tauri/src/commands.rs` 127,819 B / `0BD18171856E5A975F0E5E39C92BF88E75401CCBA7068BA7701F5EBB375F2DEA`；`src-tauri/tests/region_border_windows.rs` 45,872 B / `135C891F078BE7046A9E40AA8C71A312566A10B1749EFFAD6C98343102E791CB`。
- 本会话未运行/未改：完整 suite、真实 Windows/Tauri、L2、交互式桌面、安装器或提交；未改 pipeline 三 API、Cargo/feature、UI/Node 测试或用户已有改动。

## 6. 源码绑定补充（非执行证据）

以下为父会话已指定阅读、本测试作者复核的**源码事实**，仅用于说明测试期望绑定何处；不称为运行通过：

- `handle_show` 的显示前健康复查（当前 `region_border.rs:810–813`）已保留 `NativeError.0` 原文 → 测试 A 的 preShow 子例绑定此行为。
- `run_health_if_due`（`region_border.rs:886–894`）当前将 `Err(_)` 折叠为 `ProbeError` 并写通用原因；本次 B3-AC10 测试要求 periodic/system 保留 raw（Green 必须修，不是测试自证）。
- `handle_owner_death`（`region_border.rs:911–935`）当前只置 `dead` 并失效 token；计划 §2.5 要求 owner-death 在同一 registry 锁内先 `closing=true`。测试断言 `dead && closing`；源码绑定作为补充，行为由测试在 Green 后验证。
- 计划 §2 的 `Command::Admission`、`NativeSnapshot`/`NativeTokenSnapshot`、`invalidate`/`snapshot`/`preflight`/`commit_if_shown` 当前均不存在；这是本次编译 Red 的唯一缺失来源。
- `BorderToken` 为私有 u64 字段；测试只通过已批准 DTO 的 `source_token` 断言 `border-`+16 位小写 hex，不建立 Debug/HWND 文本契约。

## 7. 不确定性、边界与后续

- 编译 Red 下无法执行任何断言；§2 的 fresh-health、timeout、diagnostics 等行为结果均为 **Green 待验证**，不是已观察失败。父会话/Green 后重跑同一 focused 命令即为首个运行证据。
- `unit_b3_border_diagnostics_redacted_and_sticky` 仅覆盖 native 原始保留；Desktop 出口脱敏、sticky 终态/事件合成属 B3-2 Desktop lane。测试不要求新增公开字段；现有 String 可容纳复合诊断；F 子例不通过私有状态写入制造 root，也不用“既有状态不可能”弱化合同。
- `unit_b3_native_invalidation_precedes_dispatch_commit` 只证明 borrowed probe 回调未执行；真实 `Vec<RouteHandle>`/Audio 所有权与显式 abort 属 Desktop lane，本文件不伪造该类 handle。
- `unit_b3_admission_forces_fresh_health` 的 anchor 子例使用有界计时窗（1500ms 周期、show 后 800ms admission、900ms 观察窗）而不是固定线程顺序；它不建立硬实时保证，只验证“admission 不重置 periodic anchor”的可观察语义。
- Desktop Red 按 watchdog 决定延后至 Actor Green 后，因 Rust lib 测试会编译全部模块；未添加 `cfg` skip/stub 绕过。未新增生产 stub/feature flag。
- 下一步（父会话编排，非本 Red 权限）：读取本报告 + 全部新 artifact + raw 日志 → 冻结新文件/后缀 → watchdog 检查点 → 批准后才进入 B3-1 Green。任何测试预期与 spec/plan 冲突应停下分诊，不在 Green 改红测试。
