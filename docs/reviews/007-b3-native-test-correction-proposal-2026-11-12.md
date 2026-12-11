# TD-007-B3-1：Native Red 测试缺陷修正提案

Status: Approved — 本次修正 1/1 已消耗，watchdog STOP；候选未接受，不授权续修/Green
Created: 2026-11-12
Scope: 仅新 B3 测试及其证据说明；SDD v3 规范性文本不变

## 1. 缺陷与证据

依据：`specs/007-region-recording-controls.md:26–28,90–96,128,160–179`、实施计划 §2.4 / §10。两位只读咨询者均完整审阅候选：oracle 确认错误/证据缺口，watchdog 返回 WARN，禁止当前候选冻结/Green，要求用户先批准一次集中 test-only 修正。

**实际观察**：`cargo test -p screen-rec --lib region_border::b3_tests` exit 101，43 个已批准接口尚不存在的编译错误，**零项测试运行**。下表是源码推理，不是观察到七次行为测试失败。

候选 `src-tauri/src/region_border/b3_tests.rs` 为 1559 行，SHA256 `F7CCE3D06E3B0165D6C41378315CBE9C1434A66F37E5B6FE886DA740E0E8D845`。原件、日志保留；父会话归档 `screenrec-007-b3-native-red-parent-review-20261112` 明确为 UNACCEPTED。

| ID / 类别 | 当前测试证据 | 问题 |
|---|---|---|
| D1 / 错误预期 | `unit_b3_admission_blocks_all_start_paths:717–759`；fake `destroy:428–448` | 两窗口已显示，脚本销毁 Err 不删窗口，仍应有两个可见窗口；总数 1 的断言错误地要求未确认窗口已消失。 |
| D2 / 配置及计时证据不一致 | `unit_b3_preflight_timeout_does_not_cancel_healthy_routes:890,921,941–950` | 配置 confirm=500ms，却测试默认 2s；主线程收取结果时的墙钟也不能代替调用线程实际返回时刻。 |
| D3 / 缺少完成见证 | 同测试 `952–983` | 放开门闩后检查原本就成立的 Shown，可能早于 owner 的迟到处理，未证明其后没有取消/销毁。 |
| D4 / 替代路径满足测试 | 同测试 `987–1078`；fast invalidate `1108–1109` | prepare 满队落选者留下 pending，preflight 可走全局拒绝而非 Admission 满队；固定 sleep 也不证明队列已满。 |
| D5 / 条件覆盖可空过 | `unit_b3_border_diagnostics_redacted_and_sticky:1488–1530` | invalidate 不保证写 root，`if Some(root)` 可不执行，不能称已经覆盖 root+later raw。 |
| D6 / 时序锚点错误 | `unit_b3_admission_forces_fresh_health:659–695` | show 不是周期锚点；worker 初始化/周期轮完成才影响锚点，1500/800/900ms 窗口可能错误归因。 |
| D7 / teardown 缺口 | 守卫 `182–203`；diagnostic E `1423–1486` | 守卫不恢复持续 destroy Err，E 无守卫；断言展开可能留下重试 owner，原报告的保证过强。 |

父会话撤回先前“后台 dispose 可确定制造原始 root”的建议：当前 `region_border.rs:304–324,1159–1192,1313–1315` 的取消/超时不填原始原因。不能把这个错误假设写入新测试。

## 2. 规格差异：无

- PRD、SDD v3 的 REQ-1..9、B3-AC1..16、pipeline API、失败语义、默认值均不改；不提升规格到 Implemented。
- 尤其保持 REQ-6/7 的“未确认不假称已撤下”、计划 §2.4 的“已有原始诊断与后来探测原文均不得静默丢失”和“Admission 不重置 periodic anchor”。
- 变化的是**错误的测试预期、测试前置/完成见证和证据划分**，不是放宽产品行为。D5 的 root+later 行为证据未获得，必须如实保留该限制；不得用源码审阅冒称运行通过。

## 3. 精确测试计划差异（修正前 → 修正后）

### R1 / D1：可见性

```diff
- assert_eq!(h.visible_windows(), 1, "健康边框必须保持可见");
+ assert_eq!(h.visible_windows(), 2, "销毁未确认时两个 fake 窗口均保留可见");
+ assert!(h.is_visible(healthy));
+ assert!(h.is_visible(pending));
+ assert_eq!(mgr.status(healthy), BorderStatus::Shown);
+ assert_eq!(mgr.status(pending), BorderStatus::PendingCleanup);
```

`is_visible` 仅查询 fake 自己的窗口表，不能访问/修改生产 registry，也不能在 destroy Err 时自动隐藏窗口。

### R2 / D2–D3：默认预算和迟到处理

- 该超时子例 `cfg_b3(500, 300, 60_000, 8)` → 使用局部 `config=cfg_b3(2000, 300, 60_000, 8)`，保存 `budget=config.confirm_timeout` 后传入 manager。
- 新增 test-only 带时戳的后台调用辅助：调用线程在紧邻调用前/返回后记录 `entered_at/returned_at`，连同结果回传。以实际调用线程的 `returned_at >= entered_at + budget` 验证默认预算；受控测试及时返回上限为 `budget + 1500ms`，不把主线程稍后观察的时刻算作返回时刻。此上限是测试环境超时判据，不是任意系统调度下的硬实时承诺。
- 保留失败、两健康路、无 destroy/无 dummy、其他历史诊断不变的断言。
- `health_gate.open()` 后，先完成一次**成功的后续公共 preflight**，再检查上述负向副作用。该单 owner 串行屏障替换原本就成立的 `soon(Shown && Shown)`；若屏障失败，不能继续宣布迟到处理安全。

### R3 / D4：真正建立满队前置

- Admission 子例：删除两个 prepare 填充者/相应取消；改为 owner 已明确进入 wait gate、容量 1 时的两个公共 preflight 候选。动态记录一个早于预算到期的明确 Fault 和另一个仍未完成的候选，不指定线程 winner；在此时检查 `dead=false/closing=false/pending_cleanup=false`、token 集不变。由此排除全局 pending 等替代拒绝。正常路径放行 owner，回收候选结果，并用后续成功 preflight 结束串行观察。
- 所有“满队”观察须发生在候选入口预算下界之前，使用调用线程时戳/一次性就绪与有界接收；若无法建立前置，报告前置失败，不称产品满队行为已验证。不能把候选自身超时或通道断开当满队。
- fast-invalidate 子例：保留 owner 卡在 t1 create；增加两个有标识的 prepare 候选，通过一个提前满队 Fault 和另一个仍等待的事实，动态识别已排队 token。随后在截止前失效 t1/排队 token/落选者，保留 <200ms 的受控快速返回检查、迟到创建回滚、排队 token 零 create/show、最终清理断言。删除作为入队证明的固定 100ms sleep。不读内部队列、sender 锁或私有可变 map。

### R4 / D5：不以可空过分支虚构覆盖

- F 子例保留“在飞健康探测 → 并发 invalidate → 放行晚到 NativeError → 原文保留”的**无条件运行断言**。
- 删除 `root_after_cancel` 的可选 `if let Some(root)` 覆盖宣称；不改用没有依据的 dispose-root 前提，不写私有 registry，不增加生产取消原因/验证钩子。
- **另外列出强制源码门 S2**：未来 Actor Green 交付必须审阅真实原始诊断/晚到 raw 合并路径，确认已有非空原始原因不会静默覆盖/丢失，且独立清理错误及销毁后历史仍保留。由父会话和独立审查者读完整相关路径；未满足则不能关闭 Actor Green。
- 本轮只能提供 late-raw 的可执行测试，**不能提供 pre-existing-root + later-raw 的公共路径行为证明**。用户批准的是此明确证据划分，不是免除该产品义务。将来若自然形成可直接测试的真实生产合并 helper，另给精确测试提案；不能先加假算法或未经确认修改 Red。

### R5 / D6：去除错误 show 锚点

- `unit_b3_admission_forces_fresh_health` 保留 A 的周期未到但鲜新检查、故障及无额外窗口行为断言。
- 移除 B 的 show+800ms/900ms 错误计时子例，按批准计划 §10:293 的明确许可改列**源码门 S1**：未来真实 Admission 分支及其调用链不写周期 anchor/deadline、不调用会重置锚点的 forced 周期入口；读完整分支和相关 helper，不以 grep 一个变量名代替审阅。
- S1 是源码证据，单独记为 SOURCE PASS/FAIL/PENDING，**不增加 executable PASS 数量**；失败或尚未完成不能关闭 Actor Green。不新增生产时钟框架/调度器。

### R6 / D7：统一 test-only 清理

- 新守卫持 fake handle；在故障/阻塞场景前安装，diagnostic E 补守卫。
- 退出时：fake 短锁内恢复妨碍退出的脚本（尤其 destroy Err/panic 注入），收集/移除门闩 → 释放锁 → 打开门闩 → 有界 shutdown。不清日志、窗口表或已捕获的诊断来掩盖失败；在飞 native fake 已复制的 Err 可以再返回一次，后续重试才见恢复值。
- 正常路径有显式结束/清理结果检查和后台结果的有界回收；预期 owner-death 例独立记录其不确认边界。unwind Drop 不二次 panic，未确认则留诊断，不包装成已清理。不能承诺强行终止任意错误实现。
- 在现有 `unit_b3_admission_blocks_all_start_paths` 内补 guard-only 展开子例：外层保留 manager/fake，内层安装守卫、建立持续 destroy Err/门闩场景后主动触发 test panic，由 test-only `catch_unwind` 观察展开；随后有界确认门闩已放行、manager 可确认关闭、原操作日志未清除。不新增具名测试家族，不 catch 产品 panic 假装事务恢复。

## 4. 编号、可测试验收条件

| TC | Given / When / Then | REQ / 原具名测试 |
|---|---|---|
| TC-1 | 两窗口 Shown；一者销毁持续 Err；两 fake 窗口仍可见，healthy Shown、pending PendingCleanup，全局准入拒绝 | 6/7/8、AC3；`unit_b3_admission_blocks_all_start_paths` |
| TC-2 | 默认 2000ms，owner 停在健康探测；调用超时返回；用调用线程时戳确认预算，完成后续成功 preflight 后才断言两路无取消/销毁、无 dummy、历史诊断不变 | 6/7、AC3；`unit_b3_preflight_timeout_does_not_cancel_healthy_routes` |
| TC-3 | 健康现场无全局拒绝条件，owner 被持、容量1；公共 preflight 竞争；在截止前确认满队落选/另一候选等待，tokens/global 条件不变，放行后有界回收且健康路不被取消 | 6/7、AC3；同上 |
| TC-4 | t1 native create 被持且已观察满队；同步 invalidate；不依赖 sleep/队列空间而快速返回，迟到路径不创建/显示排队 token，清理正常收敛 | 6、AC4；`unit_b3_fast_invalidate_does_not_wait` |
| TC-5 | 在飞探测被并发取消；晚到 raw 返回；原文无条件保留；root+later 的 S2 仍须独立源码验证，未有的行为证据不计通过 | 7、AC10；`unit_b3_border_diagnostics_redacted_and_sticky` + S2 |
| TC-6 | 周期远未到；Admission 仍鲜新检查；不再用 show 当 anchor，S1 单列源码证据、不计执行 PASS，生产义务不变 | 5/7、AC2；`unit_b3_admission_forces_fresh_health` + S1 |
| TC-7 | 测试成功或受控 test-only 展开；守卫恢复 fake 脚本/放行门闩并有界请求清理；正常路径及 guard-only 子例检查结果，未知如实报告，原 22 测试字节不变 | 6/7/8、AC14；`unit_b3_admission_blocks_all_start_paths` 的 guard-only 子例、八项测试/守卫完整性审阅 |

其他原有有效断言保留；仍为同一八个具名测试，不新增测试家族、不 skip/ignore、不删除失败边界。preShow/periodic/system/Admission 原始错误、独立 cleanup_failure、销毁后诊断的现有子例保持。

## 5. 边界与不确定性

- 空 token/未知 token、无边框现场、negative rect、dead/closing/pending、断开/过期/晚到、取消及失败分支不降级；不新增 null/极值或平台合同。
- 单 owner、同一有界队列；动态观察竞争结果，禁止固定线程 winner、私有命令/map 注入或固定 sleep 充当完成证明。原生/等待仍不持状态锁。
- Gate 故意阻塞，靠守卫在正常/展开路径放行；无法确认任意错误实现退出时，只能报告失败/未知。时间上界不覆盖进程被暂停或极端调度，不能冒称硬实时保证。
- 仅纯 std fake；无真实 Win32/Tauri/WGC、鼠标/焦点/录制/L2。S1/S2 不代替未来像素、交互或运行验证；S2 的公共路径行为覆盖仍明确欠缺。
- 无 settings/manifest/schema/API/依赖迁移，不改变产品回滚/音频保留语义，不删除用户产物。原始候选与 raw 日志保留，不 reset/恢复覆盖已有改动。

## 6. 影响、替代与验证预算

**推荐 A**：接受上述测试修正及 S1/S2 证据划分。工作限一个新测试文件、同一作者的修订报告、父会话审计；风险是两项特定义务只有源码证据，故保留独立源码门，不能写成行为验收。

**替代 B**：要求 root+later 和 anchor 均有额外确定性行为验证。先另拟最小可验证接口/真实 helper 方案并获授权；当前无已确认公共 root 制造路径，不能靠修改取消语义/私有注入硬凑。代价是扩大验证设计与重新审查，当前阶段暂停。

**替代 C**：不批准，保留候选与证据并暂停 Native/依赖它的 Desktop 阶段；不将错误断言留给生产执行者迎合。

获批后仅允许**一次集中 test-only correction**（同一 Red 作者，绝不兼任该阶段 Green）。父会话审阅全部差异/源码边界，修订副本另行归档。确认后的 frozen SHA 才能成为后续输入；若仍有同类缺陷/未证前置，STOP，不自动追加修正。

验证所有者与命令：

1. Red 作者仅运行一次 `cargo test -p screen-rec --lib region_border::b3_tests`，捕获 UTF-8 stdout/stderr/exit。预期仍 exit 101、仅批准的 DTO/四 bridge 方法缺失；零测试运行。任何 fixture/语法/类型错误不是正确 Red，不能自动改到通过。
2. 父会话核对新测试完整差异；`region_border.rs` 保持当前 wiring 版本 `C57D892E3F6D0602665514466B9B274123114F09BCC4BA969D6A2A81D8033909`，旧 22 尾段 `6FB2D16C…149102A`、冻结 backend、UI 47 测试及用户图标/后台命令基线不变。
3. 同一 watchdog 复查 WARN；未 GO 不开 Actor Green。未来 Actor Green 必须运行这八项及旧 22 回归并完成 S1/S2 独立源码门；本提案不预授 Green，也不以缺失接口编译 Red 当行为证明。
4. 完整 fmt/workspace/必要前端检查仍等所有 writer 汇合，由父会话一次执行；安全时段 L2/最终 acceptor 仍待完成。

## 7. 待用户确认的范围

批准仅覆盖 R1–R6、TC-1..7 和上述边界：**一次测试/证据说明修正，包括 S1/S2 的明确源码证据划分；不改变规格义务，不直接开放产品实现。**不开放原 Native 1/1 预算、生产 policy/API/后端/旧22改动、依赖、安装、关闭应用、提交或推送。

待请求的精确问题：是否批准 TD-007-B3-1 的 R1–R6、TC-1..7 及全部边界？仅允许一次集中测试修正，接受周期锚点与既存根因/晚到错误采用强制独立源码审阅、而非行为通过的证据限制；修正后仍有缺陷或前置未证即停止，不直接授权产品实现。

用户明确答复：**“批准测试修正（推荐）”**。该答复覆盖上述精确问题、R1–R6、TC-1..7 和全部边界；仅开放一次集中测试/证据说明修正。复查、冻结和 watchdog 下一门未完成前不开放 Actor Green。

## 8. 提交用户前的审查记录

- 同一 plan-reviewer 完读原 124 行提案、1559 行候选和相关契约，返回 **APPROVED FOR USER PROPOSAL**，无阻止提交用户的项；不是测试/冻结/Green 授权。
- 审阅原稿归档 `screenrec-007-b3-native-red-parent-review-20261112/reviewed-test-correction-proposal.md`，SHA256 `F3EB23AACA197C7673C064B36D86F57989ACB80650A921C0042BD6DDE500ED5D`。之后仅补本状态/审查及待请求记录，不变更 R1–R6/TC/边界。
- 明示风险：S1/S2 不提供对应公共路径行为证明，产品义务仍须完整独立源码门；调度导致计时/竞争前置未建立时，失败或受阻不能计通过。

## 9. 执行结果：STOP，不自动续修

- 唯一一次修正产物为 `B94F3A7A…CB634E`；指定命令仍是缺少批准接口的 compile Red，零行为执行。父会话审阅仍发现 R6/TC7 守卫安装晚于故障前置，独立 watchdog 确认 HIGH blocker 并返回 **STOP**；另确认静默清理/接收错误及截止前置证据缺口。
- 本次人类授权已消耗，不能用本文件再派 writer 或进入 Green；原始批准答复及规范义务不追溯更改。继续必须另有完整新提案及明确人类授权，当前只保留证据和只读方向咨询。详见正式审查记录 §9。
