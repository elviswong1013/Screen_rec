# 007 B2 新检查点：转换驱动的策略层重构方案

- 日期：2026-11-11
- 状态：**本检查点已闭合（策略层）**：方案 APPROVED → Red 接受 → 一次 Green 22/22 → watchdog GO → 独立源码契约复核 APPROVED。旧 STOP 保留；不授权后续修补或功能完成声明。
- 需求来源：`specs/007-region-recording-controls.md` REQ-4/5/6/7，既有产品契约不变。
- 用户已明确选择“批准重开（推荐）”：原 16 项不变、补充 6 类确定性验证、审查后一次集中实现、验证失败即停止，不自动追加次数。
- 旧检查点仍是 STOP / 0 passed / 16 failed，见 `docs/test-fix/2026-11-11-007-b2-lifecycle.md`。本方案不是把遗漏的 Preparing 放行臂算作旧尝试的补交。

## 1. 新假设、边界与分工

问题是状态转换顺序和失败仲裁没有一致执行，不是拥有线程架构不合适。采用 oracle 的只读建议：保留单 owner、单 registry、单清理路径，先审查转换与证据，再由**另一执行者 executor-backup** 替换有缺陷的内部调度，不叠加兼容层或并行状态机。

| 阶段 | 写范围 | 验证责任 |
|---|---|---|
| 方案 | 本文及父会话任务板 | 同一 plan-reviewer 只读审查真实源码与方案 |
| Red | 原测试作者：`region_border.rs` 的测试部分、自己的 Red 报告；批准临时目录中的诊断副本 | 六类证据、旧 16 项原始跨度及生产前缀完整性 |
| Green | executor-backup：仅该文件生产前缀、自己的 Green 报告 | 一次集中实现；聚焦测试、前缀格式、冻结完整性 |
| 汇合 | 父会话：只读代码/差异/日志复核及任务板 | 确认源码契约和实际证据；watchdog 检查点 |

不变：manager 的既有 8 个公共签名、native trait 9 方法、管线 3 接口；不改 Cargo/依赖、桌面接线、原生 Windows adapter、UI、manifest、图标或后台子进程修复。不启动/关闭用户应用，不做录屏交互、安装、提交或推送。

## 2. 统一不变量

1. registry 是唯一生命周期权威；owner-local live 表仅保存原生资源，不能成为第二套阶段协议。成功创建后立即登记；销毁失败不移除登记。
2. 任意失败/取消先在同一短锁内失效 token 并保留原因，**之后**才调用可能阻塞的原生清理。此时 status 不得仍为 Shown/可接受新工作。
3. 原生操作返回成功之后，才允许在同一仲裁锁内提交 Prepared/Shown；同时检查期望阶段、取消、关闭、死亡和截止时间。原生 Err 不能先提交成功态。
4. 每个原生阶段前重新检查有效性；能力查询、健康查询等可能阻塞的操作返回后，下一原生阶段前必须再次检查。已派发调用不可瞬间抢占，返回后禁止迟到成功并收敛资源。
5. 公共入口和 owner 处理已排队请求时都检查全局未决清理。原先合法入队不代表其执行时仍可创建。未知/已取消/已销毁/迟到 token 不复活。
6. 截止时间覆盖入场、投递、等待及回执观察；过期 Ok 不报告成功。队列满、断开、死亡或确认超时均失效受理操作。
7. 原始原因首次写入；最近清理失败独立保存。之后清理成功不能抹去已发生的诊断，后续 B3 仍需投影/脱敏；本检查点不提前增加桌面接口。
8. 原生调用、等待、join 均不持 registry 锁。取消/关闭不依赖向满队列投递。Drop 只请求关闭，不 join；单 owner 只有在全部确认清理后才能宣布关闭成功。
9. 每轮维护、消息/健康复查先于至多一条普通命令；新 show 不重置旧窗口健康周期，失败清理按有界节奏重试。

## 3. 转换表

“失效”统一指 CancelRequested / 对外 PendingCleanup；实际私有结构可简化，但不能另建协议。只有 owner 确认销毁或确认不存在且无可能迟到创建时才能为 Destroyed。

| 输入/检查点 | 原生工作阻塞时的权威状态 | 资源/诊断 | 允许的回执/后续 |
|---|---|---|---|
| 新 prepare 入场且全局可用 | 原子预留 Preparing，对外 Unknown | owner 尚无窗口；记录绝对 deadline | try_send；不得提前成功 |
| 队列满/断开、prepare 过期 | 立即失效 | 无窗口也需排除迟到创建；保留失败原因 | 明确 Err，不阻塞投递 |
| owner 取出 prepare | 全局可用且仍为 Preparing 才继续 | 每个原生阶段前检查 | 已有未决清理则拒绝并确认该命令不会迟到创建 |
| 能力查询/创建/配置进行中 | Preparing；并发取消立即变为失效 | 创建成功立即记录 live；不暴露未排除窗口 | 下一阶段前重新检查；失败统一失效→清理 |
| prepare 原生配置成功 | 只在仲裁通过后 Prepared | live 保留，affinity 精确回读 | 期限内成功回执；迟到则失效→清理 |
| show 入场 | Prepared → Showing，对外仍 Prepared | 同一窗口、同一 token | 显示前健康/有效性检查 |
| show 原生调用阻塞 | Showing；并发取消立即失效 | 已派发调用不可抢占 | 返回 Err 直接失败清理，不能先提交 Shown |
| show 成功返回 | 仲裁通过才 Shown | live 保留 | 回执观察也必须期限内，否则取消回滚 |
| 普通取消/超时/准备或显示失败 | **销毁调用前**已失效 | 原始原因先保留，live 不移除 | 销毁未确认不报成功 |
| 健康失败 | **清理前**已失效 | 保留诊断，统一清理尝试 | 清理失败仍通知一次故障；不自动修复 |
| destroy 阻塞/Err | 始终失效 | live 保留；清理 Err 独立记录 | Pending/Err；按有界节奏重试，阻止新创建 |
| destroy 确认成功 | Destroyed | 移除 live，历史诊断不抹去 | 幂等 dispose；不得复用 token |
| owner 在已有资源后死亡 | 所有未决登记失效，status 不得 Shown | 资源清理未知，保留诊断，不能伪称 Destroyed | 唤醒等待者，现有故障通道报告，未来请求 Fault |
| shutdown/Drop | 原子 closing + 全部未完成 token 失效 | 同一 registry/清理路径 | 显式等待有界；Drop 不等；未确认不能 AllDestroyed |

owner death 的诊断/通知必须在不引入锁序反转的情况下完成；发生毒化不能再次无条件 expect 同一锁后声称已收敛。非拥有线程不得尝试销毁 HWND。

## 4. 六类补充证据（先审查后写）

原 16 项测试函数体、断言逐字保留，新增六个 `restart` 测试，每项可包含表驱动子场景：

| 名称（`unit_region_border_restart_` 前缀） | 操作与决定性观察 | 对应契约 |
|---|---|---|
| invalidate_before_destroy | 稳定创建/显示后注入故障，门闩卡住 destroy；确认已进入该调用后读取 PendingCleanup，不能为 Shown；新 prepare 被拒绝；放行后收敛 | REQ-6/7、D-001 |
| show_error_not_shown | show 返回 Err，紧接清理卡住；观察 PendingCleanup、错误回执/最终原因；另由源码审查证明 Err 分支在任何成功提交前处理 | REQ-6/7、D-004 |
| owner_death_with_live_window | 先经真实 manager prepare/show 建立 A，再在另一次 native 操作触发 panic；观察 A 非 Shown、故障通知/等待者 Fault、清理未知而不是干净成功 | REQ-6/7、D-002 |
| capability_cancel_deadline | 能力查询进入可观察门闩后分别取消/跨过 deadline；返回后无后续 create；不以创建后的销毁代替“不再创建” | REQ-6、D-003 |
| queued_admission_rechecked | A 健康查询卡住时公开入队 B；随后 A 清理失败进入 Pending，B 到 owner 后不得创建；无 raw Command 或 token map 写入 | REQ-6/7、队列时间边界 |
| ack_and_diagnostics | 已过期且队列有 Ok 的回执不能成功；独立场景注入原始错误及 destroy 错误，之后释放清理并确认诊断仍在 | REQ-6/7、截止与诊断 |

### 可控性与局限

- 复用现有 FakeNative，仅增默认 None/false 的门闩/脚本；等待必须在 fake/registry 锁外。使用可观察操作进入、channel/门闩和有界等待；不以反复轮询是否偶然看到瞬态证明顺序。
- 不改原 16 项函数；不修改 token map、不构造私有 Command、不锁 sender、不增加生产测试钩子或兼容 shim。
- 可读已有 registry 诊断以证明保留，不能写入构造状态。`ack_and_diagnostics` 可直接测试生产现有 `wait_reply` 对“已经过期 + 已排队 Ok”的语义：token 必须由真实 prepare 建立，测试只创建回执 channel，不伪造命令/registry。这与已冻结提交 kernel 的私有语义测试一样需要 reviewer 明确接受；不新增生产 API。
- 阻塞清理时的状态断言证明稳定边界，**不单独证明从未瞬态 Shown**；Err→提交的严格顺序必须由源码复核补足。
- owner 死亡后的实际 HWND 回收及任意系统异常的零污染帧，不在 fake 策略测试的证明范围。

## 5. 不先修生产入口的 Red 路径

当前 Preparing 拒绝使全部公开场景前置失败。原样运行时的前置失败必须如实记录，不能说这已复现六种隐藏缺陷。

选择最小、可审计的**临时诊断副本**，不修改仓库生产前缀：

1. 补充测试落盘后，记录仓库完整生产前缀哈希、旧 16 项函数原始跨度；仓库仍保持当前失败实现。
2. 将完整 `region_border.rs` 复制到批准的临时目录。此模块当前仅依赖 std，测试可用 `rustc --edition=2021 --test <copy.rs> -o <temp.exe>` 独立编译；不能因此声称完整 Tauri 构建通过。
3. **仅在副本**的 `handle_prepare` 加入一个未过期 Preparing 放行臂，不改变其他生产逻辑或测试。记录精确 patch、替换唯一性、修改前后哈希，并证明测试后缀不变。
4. 对该副本执行补充六项，获得真实行为失败/已通过项及精确失败原因；原样副本/仓库的入口阻断与该诊断结果严格分栏。诊断副本结果绝不是生产 Green。
5. 不允许在诊断副本继续修复生命周期问题以迎合测试；若单臂无法揭示目标场景，应记录阻断并停止该证据路径，交检查点裁决，不增加第二种 unmask 补丁。

这不是生产实现尝试，也不从现有 0/16 推断修臂后必为 16/16。Red 作者最多一次完整夹具交付、允许一次明确的夹具纠错后重采；仍有前置/夹具失败则停止交检查点，不重复 v1/v2/v3 harness 循环。无需依赖安装、额外 Cargo 项目或巨大工作树复制。实际是否可独立编译仍由 Red 命令证明；未验证不能记为通过。

## 6. 冻结、实现和验收预算

1. 方案经同一 plan-reviewer APPROVED 才派 Red；用户上述授权已覆盖本检查点范围，不重问已批准产品选项。
2. Red 作者交付：六类 REQ/测试映射、实际 UTF-8 日志及退出码、诊断副本的唯一单臂差异、生产前缀完整性、旧 16 项逐字不变。父会话审阅后冻结新整个测试后缀。旧 v3 后缀仍保留为历史，不能要求添加后整后缀哈希还相同。
3. watchdog 确认新证据满足检查点后，executor-backup **一次**集中重构生产前缀：替换问题路径，删除被替代的死代码，不加第二套状态管理。新冻结测试完全不改。
4. 实现者执行 `cargo test -p screen-rec --lib region_border::`（预期 16+6=22）、`cargo check -p screen-rec`，前缀单独 rustfmt 检查、冻结完整性。完整 workspace/fmt 留待所有功能写者汇合后父会话执行一次；旧测试 26 项格式差异及 Caller.token 清理由原作者另行机械处理，不在 Green 中改变。
5. **任一聚焦验收失败即 STOP**；不补一行后再跑、不加测试家族、不自动换执行者重试。把真实库存、根因与新观察交同一 watchdog，不擅自延长。
6. 父会话阅读全部新生产前缀、完整差异（含未跟踪文件）、日志和旧 16 项/新后缀冻结证明。审查表逐条关闭本方案不变量、D-001–004、排队准入、回执截止与诊断保留；22/22 不能代替源码契约复核。

通过仅表示 B2 **策略层**验收。Windows adapter、B3、真实 WGC 像素/焦点/穿透、L2、完整工作区与最终 acceptor 尚未完成；规格仍 Approved。

## 7. 方案审查结论与必须满足的条件

同一审核者 `ses_e4afe75d1ffe2J39WlvOdrbM1V` 返回 APPROVED，仅覆盖用户授权的新检查点，不重置旧 STOP。未执行测试。父会话采纳全部限定：

- 临时 unmask 只准唯一的未过期 Preparing 放行臂；编译仍需实际证明，副本结果与仓库入口阻断分栏报告。
- 排队准入用例必须证明 B **确实已入队、仍在期限内、没有独立取消**，且 A 已有未决清理。只通知“调用者已进入”不足；可用公开满队列证人，不准 raw Command 或 registry 写入。因 B 自身超时而拒绝不能充当全局准入证明。
- 死亡用例不要求死去的 owner 确认销毁；必须覆盖权威状态失效、等待者 Fault 和故障通知。源码审查须逐处核对 poisoned registry 的 death callback、status、fault receiver、Condvar 重获锁，不能仅修 mark_dead；fake 自身锁毒化不等于 registry 锁毒化证明。
- 阻塞清理观察与源码顺序审查互补，不能用轮询把瞬态提交漏检当作“从未 Shown”。
- 批准既有 private wait_reply 的过期 Ok 语义测试与只读诊断检查；源码须核对收取前后截止判断和等待只用剩余预算。
- 旧 16 项保持原始字节。Caller.token 和旧格式差异在本检查点**完全延期**，不随 Red/Green 机械清理。

闭合证据：`docs/milestones/007-tdd-b2-restart-green.md` 与 `docs/test-fix/2026-11-11-007-b2-lifecycle.md` 末尾。原生 adapter、B3、L2 和整体验收仍待完成，规格状态未变。
