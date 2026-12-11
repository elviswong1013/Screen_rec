# 007 B3：规格 v2→v3 / 实施计划正式审查记录

- 状态：**规格/计划正式审查 APPROVED；Council 限定多数 APPROVED。UI 单点 Green 已独立核对；Native Red 测试修正 1/1 后 watchdog STOP，候选未接受，Actor/Desktop Green 不开放**。分阶段结果见 §7–10，先前 GO 不替代新检查点。
- 人类授权：用户明确选择“批准方案 A（推荐）”，覆盖 SD-007-B3-1 Rev2 的全部差异、15 条 AC 和边界。批准文档已同步；此记录不是替代正式审查的批准。
- 审查对象：首轮 PRD/SDD v2；本轮 PRD/SDD v3、`007-b3-implementation-plan-2026-11-11.md` Rev1（304 行）。父会话已完整读取计划；源码未变。
- 补充人类授权：用户回答“批准保守策略（推荐）”，批准 SD-007-B3-2 / B3-2A 完整差异、P2-AC1..5 / B3-AC16 与保守误阻断代价；精确问题/答复见补充提案 §7。只开放规格同步/正式复审，不直接开放 Red。
- 基线：`screenrec-007-b3-approved-baseline-20261111-202121`；Native 后端字节冻结、旧 22 断言/屏障、三个 pipeline API、依赖、用户图标和后台命令修复仍受保护。

## 1. 独立意见

| 审查者 | 当前裁决 | 范围与限制 |
|---|---|---|
| 同一 plan-reviewer | Rev1 APPROVED，四项及 F1 全解决 | 完整读取 304 行/PRD、SDD v3 及批准记录；最小 API/所有权/锁序/panic 栏/失败出口已足够冻结。未复算哈希、未执行构建/测试，仍要求 cross/Council/watchdog 后才 Red |
| councillor-glm | 首轮 F1；Rev1 额度受阻，无新裁决 | Weekly/Monthly Limit Exhausted，返回重置时间 2026-11-14 23:43:36；不重试、不冒称通过。其单项 F1/N1/N3 改由独立只读 explorer 后备核对 |
| councillor-kimi | Rev1 APPROVED，0 blockers | 核读修订后契约；确认全部 audio Err 分类/无 handle、调用前与已有 handle 区别、所有视频 hook、可构造 seam、全部 raw probe。未执行测试 |
| councillor-astra | Rev1 APPROVED，0 blockers | 核读 304 行及 v3；确认双 fence、cache/通知、构造接口、all-video/raw probe、新授权一致。未独立计算哈希，未执行测试 |
| explorer 后备 | VERIFIED SUFFICIENT FOR RED CONTRACT | 独立读取目标源码、v3/304 行并复算计划 SHA256，确认 F1/N1/N3 明确；仅替代该项技术核对，不冒称 GLM 席或完整第三席批准 |
| council 汇总 | Rev1 APPROVED，限定多数 | 两席批准、GLM 缺席无新裁决；后备仅支持 F1/N1/N3。正式 reviewer 是支持证据而非 Council 投票。无文件工具、不冒称直接核算；无新必改文档项，仍须 watchdog GO |
| watchdog 检查点 | Rev1 GO，仅 Red；旧 WARN 已关闭 | 新 audio 人类批准、v3/正式审查、限定交叉汇合及未改源码证据均核对。此前 WARN 及一次 DOC revision 历史保留，不追溯改写；下一门为 Red 落盘、范围/哈希冻结后才讨论 Green |

## 2. 证据界限

- 上表记录各审查者的实际返回意见，不称为构建/运行证据。
- 本阶段只修改规格与审计/计划文档，未写 B3 测试或生产实现，未运行构建、真实 Windows/Tauri、录制或安装。
- 单元/fake/mock、编译或源码审查不能代替后续像素、焦点、穿透与资源清理证据；007 仍 Approved，最终 acceptor 尚未执行。

## 3. 首轮具体意见（保留历史）

- GLM F1：`region_border.rs:886–894` 的 periodic/system health 路径将 `Err(_)` 折为 ProbeError，再写通用原因。SDD §3.3.1 的原始原因保留适用于全部健康探测；首轮计划 §2.4 只在 fresh admission 句中明确。建议一次性明确 periodic、pre-show 和 admission 全部探测点，并在既有 B3-AC10 的具名诊断测试中增加 periodic 子例。
- 父会话实际读取 `region_border.rs:785–935`：pre-show 810–813 保留 `e.0`；periodic/system 886–894 确为 `Err(_)` 后只写通用 ProbeError 原因；904 更新 periodic anchor。结合已完整读取的 SDD:90 / 计划:45，确认 F1 的源码与文档映射，不把 Council 无法直接读取的部分冒称独立源码验证。
- GLM 非阻断提醒：fresh admission 不应重置 periodic anchor；回调发布描述尽量预先准备；owner 在多 token 探测之间也检查截止。它们不是新增用户合同或原生后端改造许可。
- 父会话向正式 reviewer 排队的无边框同伴疑点，在其最终返回中被明确确认成立，列为下面第一项；不再仅凭传输确认推测其采纳。

## 4. 正式 reviewer 的四项阻断与下一步

1. **HIGH / 所有视频的提交前停捕获仲裁**：SDD:66 对任一路生效，计划:109 却只有边框路 hook。应对所有视频 handles 安装同一 batch-gate hook，有 lease 才附加 native 清理；false 全批 abort，空 lease 不造 token。现有 race 测试须涵盖混合无框同伴、全无框、late attach 与 commit 先胜。
2. **HIGH / audio API Err 且无 handle**：reviewer 指出 route.rs:1353–1395,1420–1433,1448–1482 存在部分产物/线程及未确认清理路径，不能把无 handle 等同未调用管线。具体 typed 分类、driver 门和已批准范围尚待本轮只读事实核对；不能据此扩大 pipeline API 或自动授予新失败语义。
3. **HIGH / fatal 公开可观察行为**：须固定既有错误/通知出口如何报告 unknown / safe restart，区分 last-observed cache；fence 必须在准入串行锁释放前生效，补命名验证，不仅写抽象原则。
4. **MEDIUM / 可构造 Red 契约**：冻结 RequestKind、validated-batch constructor、StartFailure 可断言入口、reconcile/terminal 参数与结果及确定性 panic 注入点；允许内部字段不透明，不引入框架。

只读 source recon、oracle delta、watchdog 与 designer 咨询返回后，先取得下节补充人类批准，再同步 v3 和集中修订计划；不是在 HOLD 期间擅改合同。旧 B2/Native STOP 和 CLOSED 预算不变，其他测试/源码不改。

## 5. Audio 权限 HOLD 的解除记录与明确化建议

- 父会话实际读取 route.rs:1280–1486，确认各副作用前后分支、忽略清理结果以及 coordinator spawn Err/无 handle 的证据。仅凭现有同步错误 variant 无法证明清理完成，任何 core Err 均保守 unknown 才不漏判；但它会让实际干净的早期失败也要求安全重启。
- 接受 watchdog 的权限风险判断。Oracle 明确撤回“该新增 latch 已获原 AC15 授权”的解释。另建补充提案，先以 Draft 呈现完整差异/验收/边界；用户选择“批准保守策略（推荐）”后才同步 PRD/SDD v3。权限 HOLD 的这一项已有人类授权，但正式复审/Red 门仍未通过。
- Oracle 已补回最小可构造 RequestKind/ticket、pure-Rust validated builder、StartFailure accessor、observation/terminal 类型、all-video hook 和双层 unwind fence／cfg(test) panic-only 注入建议。这些是待写入/正式复审的技术建议，不是实现或 Red 批准。
- Designer 建议在既有 fatal unknown 契约内复用 `tray_notice` MessageBox：仅异常全局状态未知、一个并发框、后续新 subscribe 可重新提示、当前 RPC 仍用现有 toast；不得阻塞 native/dispatcher/锁/停捕获 hook，不造 failed 卡片或新 wire/UI。父会话实际读取 lib.rs:265–293、commands.rs:1264–1335，核实出口确实存在而 subscribe 本身不报 fatal。
- 该现有框使用 MB_SETFOREGROUND，可能抢前台并出现在屏幕录像中；不能对它套用边框 NoActivate/排除保证。只用安全静态文案，不说已全停/清理成功，不自动重启。最终 copy 与通知去重/缓存边界仍须在集中计划中落定并正式复审。
- 本次不再缺 audio 人类批准；本记录不把批准、建议、源码推理或通知出口存在当成运行验证。未运行测试、构建、真实窗口、录制或安装。

## 6. Rev1 集中修订对照与复审边界

| 首轮意见 | 父会话处理 | 落盘位置 |
|---|---|---|
| all-video hook | 采纳：所有视频 handle 同门，lease 有无只决定额外 native 清理；false 整批 abort，race 子例不漏无框 | 计划 §5 / §7 / §10 |
| audio Err/无 handle | 先请求并获得 SD-007-B3-2 批准；所有实际 core Err 保守 unknown，调用前拒绝不锁存 | PRD/SDD v3；计划 §3 / §5 / §10 |
| fatal 可见行为/析构 | 采纳：双层 fence、last-complete 独立 cache、fatal subscribe 不读 partial table/Hub，静态 E_INTERNAL/RPC toast + 既有 modal 通知，明确激活/入镜代价 | 计划 §6 / §6.1；designer 只读意见 |
| 可构造 Red 接口 | 采纳：RequestKind/ticket、builder、失败 accessor、observation/terminal 签名、cfg(test) panic-only 点 | 计划 §4 / §6 / §7 |
| GLM/Council F1 | 采纳：全部 probe 原始错误及独立清理错误、销毁后留存；native 子例再接 Desktop 脱敏 | 计划 §2.4 / §10 |
| N1–N3 | 采纳实现约束；不加 allocation 禁令、硬实时或新的调度框架 | 计划 §2.3–4 / §5 |

- v3 修改前归档 `screenrec-007-b3-v3-approved-20261111-220023`，精确批准答复、HEAD、文档及八项源码/依赖哈希可复核。
- 本轮仅这一集中 DOC revision；四项/F1/新授权一并复审。第二次仍 NEEDS REVISION/新 blocker 按 watchdog STOP/REVISE 再咨询，不自动第三次补文；不以新授权重置旧预算。
- 接下来同一正式 reviewer 与交叉复核相关席位只读复审；汇合后复查原 WARN，watchdog 下一 GO 之前不写 B3 Red/代码。007 仍 Approved。
- Rev1 GLM 额度错误属于基础设施受阻，不是批准，也不算新的技术失败/预算重置。保留原会话，不另试同一限额。后备 explorer 只查原 F1 与期限/anchor 明确化，明确不是 GLM 席，不扩大成另一次全架构审查；Council 汇合时须披露缺席与后备证据。
- 同一正式 reviewer 已逐项确认四个原阻断及 F1 全部解决，APPROVED，零剩余必改项。其未重算哈希不冒称完整性验证；父会话的八项 unchanged hashes 与文档检查是单独观察证据。两席 Rev1 APPROVED 已返回，后备 F1/Council/下一 watchdog 仍待汇合，不抢跑 Red。
- 后备已返回 F1/N1/N3 契约足够，并独立复算计划 `2EBAD183…4918FE0`。采纳其覆盖/期限/anchor 文档核对；不把源码核对称为可执行 Red 或运行通过。N1 若用 source binding 辅证须单独标记证据类别，fresh-health/超时不取消健康路的行为测试仍需实际编写。
- 历史上未采纳后备“Shown 首次失败后失效，因此 later raw 冲突不可达”的推断，父会话当时以“普通取消可能先写原因”为依据；**该具体依据已在 §8 撤回**，不可再据此制造测试前置。计划:45 的保留两者义务仍不删减、不强加新公开字段；历史审查结论不等于当前公共路径已有行为证据。
- Council Rev1 返回限定多数 APPROVED，无新文档必改项；同意拒绝后备过强不可达推断、保留 root-plus-later-raw，源审查不冒称测试。GLM 没有成功完成第三席复审，不能写“三席全部通过”。该汇合不授权 Red；原 watchdog WARN 必须下一检查点恢复 GO。
- Watchdog 已复核并返回 **GO（仅 Red）**，原 Audio NoHandle WARN 无剩余项。Native Red 先，独立 Node UI Red 可并行；Desktop Red 必须等 Actor Green，避免同 Rust lib 缺 API 互相阻塞，不用 cfg skip/stub 绕过。GLM quota 可用有界技术后备，明确测试作者身份，不自动重试同一限额。
- 正式审阅的 304 行/`2EBAD183…4918FE0` 原稿完整保存至 v3 approved baseline 的 `reviewed-rev1/`；随后仅更新门状态说明，不修改批准合同或接口。新 Red 仍须作者验证、父会话审阅及冻结检查点，不能凭本 GO 开始生产实现。

## 7. 2026-11-12：独立 UI 小门与 Native Red 候选

- **UI 单点 Green 已核对**：经独立 Red 冻结检查点的 watchdog GO，由不同执行会话仅将 `ui/app.js:1176` 的 unavailable 标签改为“范围边框：不可用”。父会话读取原始 focused stdout 的 47 PASS、两个 exit=0、报告及差异摘要；独立逆替换后恢复原 app SHA256 `08B44ECBFDFC81DB427306A71F7707C3DA347F0C9EE03855927639226592E10A`，当前 app 为 `FA337DFFA623FDF3413C70BCFCD79F4C99037C6940C0312B870BE153B207C398`。冻结测试逐字节一致，SHA256 `8FB8F90459B41EBA2C3A0669266C58BCF88DBA5B06FDE434DF864B2EA6F1706A`。原始证据见 `screenrec-007-b3-ui-green-20261111` 与 `docs/milestones/007-tdd-b3-ui-green.md`。这是 Node/headless mock focused 证据，不是全前端或真实 Tauri 验收。
- **Native Red 尚未接受**：新增八项测试及唯一 27-byte `mod b3_tests` wiring。focused 编译 exit 101，仅 43 个已批准缺失接口错误，零项测试执行；不能称八项行为已运行失败。父会话已读完整 1559 行测试、102 行报告及 281 行原始 stderr。
- 父会话独立移除 wiring 后恢复原 Native 全文件 SHA256 `0B2F8679F2DC9EEC97DC56835624C8101792EA974C239F009F4AA4B77DC65410`；旧 22 测试后缀仍为 `6FB2D16C54B12D39E916015F78DA0453176D69EEA702DDB4A388BE514149102A`。候选测试为 `F7CCE3D06E3B0165D6C41378315CBE9C1434A66F37E5B6FE886DA740E0E8D845`，归档 `screenrec-007-b3-native-red-parent-review-20261112` 明确标为 **UNACCEPTED / review only**，不是 Green 冻结授权。
- 审阅发现可见窗口总数错误断言，以及迟到回执/满队列/已有根因等证据缺口；当前仅为源码推理，尚非运行结果。同一 oracle 与 watchdog 正只读交叉核查；在详细测试缺陷提案获用户确认前，不修改 Red 测试、规格或 Actor 生产代码。Desktop Red 仍等待 Actor Green，旧 Native 1/1 与旧 policy 关闭预算不重置。
- 本次父会话辅助完整性脚本先后遇到 PowerShell 别名/括号解析错误，均在归档写入前终止；改用简单分步 .NET 哈希后观察到上述匹配。它们不是测试运行失败，未重跑 UI/Cargo 命令，未写生产或测试代码。

## 8. Native Red 分诊返回与父会话处置

- Watchdog **WARN**：当前候选不冻结、不接收、不开放 Green；先提出详细 test-only 修正并获用户确认，之后只允许一次集中修正，再复查。若仍有同类缺陷/未证前置，STOP。采纳其七项风险及门禁；其“34c 仍 live”的附带描述不作为调度依据，父会话已收原作者完成交付，不据此重复派新作者或擅改测试。
- Oracle 完读 1559 行及相关 policy，确认 D1/D2/D3/D4/D7，D5/D6 为真实覆盖/前提缺口；未发现需改 SDD 规范性语义的理由。采纳其串行完成屏障、公共 Admission 竞争建立满队、fake-only teardown 与证据分列建议。
- **撤回父会话错误建议及其源码解释**：当前 `Inner::invalidate:304–324` 不填原始原因；`dispose:1171` 调用该方法，`cancel_token_at_entry:1314` 传 None。父会话重新实际阅读这些完整方法，确认后台 dispose 不能确定建立非空 root。不能把它作为修正测试的强制前置；也不能把现有条件 Some 分支称为 root+later 已验证。
- 仅原始诊断与 later raw 的产品保留义务不变。提案 `007-b3-native-test-correction-proposal-2026-11-12.md` 单独请求用户批准测试修正及 S1/S2 证据划分：鲜新/迟到 raw 仍需行为测试，周期锚点和 pre-existing-root 合并单列强制源码门，不计 executable PASS；后一项公共路径行为证据明确欠缺。若用户不接受此边界，暂停并另拟验证方案，不能自动扩充生产接口。
- 目前无 Red/生产源码修正、无新构建/测试、无规格变更；UI 47 小门与原 Native/旧 policy 已关闭预算不受此提案重置。
- 测试修正提案原 124 行经同一正式 reviewer 完读候选/policy 后 **APPROVED FOR USER PROPOSAL**，无提交用户前必改项。原稿哈希 `F3EB23AA…500ED5D` 另存 parent-review 归档；此后仅补审查/待请求元数据。该裁决不是修改测试或 Green 许可。父会话另观察到 commands/lib/core route、三项依赖文件、图标、Native root/候选/L2 fixture、UI app/测试共 12 项保护哈希匹配，文档分诊未改这些文件。
- 用户随后在精确问题中明确选择 **“批准测试修正（推荐）”**，批准 TD-007-B3-1 的 R1–R6、TC-1..7、S1/S2 证据边界及一次集中修正预算；允许测试修正，不直接授权实现。原候选不追溯接受。父会话一次读取保留会话的 completed 结果确认原作者已结束，再继续同一会话；未新建重复作者或轮询进度。
- 获批后、修正前，父会话归档 16 项文档/源码/依赖为 `screenrec-007-b3-test-correction-approved-20261112-150510`，manifest 记录精确答复/HEAD/范围/哈希；测试仍 `F7CCE3D0…E8D845`、Native root 仍 `C57D892E…D8033909`。同一原 Red 作者仅获一个新测试文件及自有修订报告写域、一次指定 compile-Red 检查；当前修正已启动，尚无结果，不开放 Actor/Desktop Green。

## 9. 唯一一次测试修正交付后的核对（1/1 已消耗）

- 作者完成同一八项新测试的修正，当前 1743 行 / 66,784 B / SHA256 `B94F3A7A374A8E49FA0A8656CB93A012C3E54A338C6AA0F8313FFEFC77CB634E`。父会话完整读取当前源码、86 行修订报告、275 行 raw stderr、完整性及运行元数据。一次指定 Cargo 命令 exit 101，仅 42 个批准缺失接口错误，仍零项测试执行；不称行为通过或运行失败。
- 独立核对 manifest：修正目标测试有意变化，其他 14 项完全匹配。审计文件的唯一差异已由父会话确认是 **438-byte 自有追加，旧全文作为精确前缀未变**；追加内容是上节的批准后基线/启动记录，不是作者越界。证据及当前未接受副本保存在 `screenrec-007-b3-native-red-correction-parent-review-20261112`。原 F7CC 候选和日志不变。
- 作者 diff 文件的非 ASCII 注释出现解码损坏；当前 Rust 源码文本正常。父会话用 .NET UTF-8 双流重新捕获实际 git no-index 差异为 `test-correction-parent-utf8.diff`（792 行），原 artifact 保留，不借此修改测试。
- **源码验收仍未接受**：新 guard-only 子例 `b3_tests.rs:880–895` 先设置持续 destroy Err/关闭门闩、启动调用并进行前置断言，直到 `898–900` 才创建守卫；前置断言失败时保护尚不存在，仍违反 R6 的“故障/阻塞场景前安装”。这是源码顺序推理，非已运行的泄漏证据。另有 shutdown/后台接收错误忽略、满队截止前置是否充分的问题交独立复核，不先夸大为确定运行故障。
- 按用户“一次修正后仍有缺陷/前置未证即停止”的边界，已停止进一步测试/生产修改，不冻结候选、不开放 Actor/Desktop Green。独立 watchdog cap 检查点现返回 **STOP**：确认守卫安装顺序为 HIGH blocker；`Drop:253–255` 丢弃 shutdown Err、`:905` 忽略接收错误为独立问题；满队观察后未验证仍早于最早截止为证据缺口。全部仍为源码判断，未观察实际 hang/leak；42 个缺失接口不是生产失败。
- 本次 1/1 已消耗，禁止自动追加修正或新 writer，旧 Native/B2 预算不重置。任何继续必须先另提完整 test-only 方案并取得新用户授权。同一 oracle 的只读方向咨询已完成，见下节，不构成续修许可。S1/S2 仍 PENDING，007 仍 Approved。

## 10. Step-back 方向意见与暂停结论

- 采纳 oracle 对根因的判断：独立返回裸 manager、由各子例手动决定何时安装 guard，使清理责任可以晚于危险场景；同时清理动作、结果证据和截止基准分散。这不是再补一处 guard 就能系统性避免的维护风险。
- **当前默认动作：暂停，保留原候选/修正版/日志/差异及 STOP，不改测试或生产代码。**没有新 writer 或预算扩展，也没有运行行为验证。
- 若用户以后希望继续，可另提一个 test-only owning fixture 方向：先建立 fake/manager 的清理责任，才允许配置故障、启动调用或断言；正常路径显式 finish 检查结果，展开路径恢复脚本/开门/有界关闭并保留未知诊断。仍只需要一个小夹具，不增加生产接口/owner/时钟框架；不是本次已经批准的后续修正。
- 同一未来提案须统一保守入口下界：在首个相关后台调用前取下界，以配置预算得共同安全截止，满队观察及 invalidate 完成都须早于它；ready/Empty 不冒充入队或未过期。错过窗口就报前置未建，不能 skip/通过；不删除 AC4 的真实满队覆盖。
- 上述只是只读咨询建议，成本是重新审阅八项测试的生命周期与时间证据；不能强制终止任意错误 owner。采用前仍须完整差异/编号验收/边界提案、必要审查及新的人类明确授权。SDD 语义、八项测试名称、旧22/后端/依赖和 S1/S2 义务不变；不据此自动启动新循环。

## 11. SD-007-B3-3 恢复提案就绪，待用户批准

- 用户要求“提出详细方案，修正PRD SDD TDD，列明验收条件”后，仅形成 Draft 恢复提案；已批准 PRD/SDD、测试及生产代码未因提案改动。
- 同一正式 reviewer 首轮 919 行稿 NEEDS REVISION（5 项），第二轮 823 行稿 NEEDS REVISION（3 项）；watchdog 仅允许一次表驱动 DOC 收敛。第三轮 442 行稿现 **APPROVED FOR USER PROPOSAL**，无剩余必改项。随后同一 watchdog **DOC GO**，关闭 DOC WARN；这是提案就绪，不是解除 Native TEST STOP。
- 提案原稿 SHA256 `DC9C1F79321855D551BE6C05A8D9BE11706596FA8D1B058B53F91B003CCA3435` 已归档 `screenrec-007-b3-recovery-reviewed-20261112/proposal-rev3-reviewed.md`。父会话完整读回并核对 SD3-AC-01..18 完整，Native tests B94F/root C57/UI app FA33/UI tests 8FB 哈希不变。
- Council 仍仅有此前 v3/Rev1 的限定多数意见；GLM 额度缺席事实不变。本 SD-007-B3-3 未取得新的 Council 裁决，不能写成三席全票或移用旧裁决。
- 下一步仅请求用户批准 PRD QG、SDD VREQ/18 AC、TDD 顺序和新周期边界；答复后先同步 v4、正式复审，再谈一次新 test-only pass。旧修正 1/1 不复用，Actor/Desktop Green、真实运行/L2/安装/提交不开放，S1/S2 仍 SOURCE ONLY/PENDING。

## 12. 用户批准及 v4 同步核对（正式复审待返回）

- 用户明确选择“批准完整恢复提案（推荐）”；精确问题及答复见恢复提案附录 C。同步前基线为 `screenrec-007-b3-v4-approved-20261112-185133`，不重复请求批准。
- 已同步 PRD v4、SDD v4 和实施计划 §12；父会话完整读回三份文件，并执行与基线的 `git diff --no-index`。差异仅为状态/版本、PRD QG、SDD §5.2 验证契约及验收矩阵、任务/变更记录、计划 §12；原产品 AC-1..6、REQ-1..9、B3-AC1..16、生产接口及计划生产正文未变。diff exit 1 表示存在文档差异，不是测试失败。
- 父会话独立重算 SHA256：PRD `70F3CC4BCCDD050402D57C216AFE649C581D7C264EA56D23CF1B9E6CACCB5F15`；SDD `CE69895B6DFA9064F972FC3562907A7D26C5CB3DF94D4B3D11A623458D428F4E`；计划 `4D3173F3235442CAA0F32081CF5BCA5AEAAC5790610736B2983DB171CB04A076`。
- 对 manifest 核对确认 Native tests/root、commands/lib、UI app/test、Cargo.toml/Cargo.lock/src-tauri Cargo.toml 均与同步前一致；没有运行构建、测试或录制应用。
- 计划 §12 末句“测试…不动”在当前文档同步阶段适用；未来通过正式复审及 watchdog 后，唯一测试写域为该节表中 `b3_tests.rs`，不是禁止已获批的有界 fixture pass，也不是开放生产修改。
- 当前提交的是实际 v4 三文档的正式复审/计划复核，不以提案 APPROVED FOR USER PROPOSAL 代替。待同一 reviewer 裁决和 watchdog 下一门；旧 STOP/1⁄1 历史、S1/S2 SOURCE ONLY/PENDING 及无 Green/运行时许可保持。

### 12.1 实际 v4 正式复审结果

- 同一 reviewer 完整读取实际 PRD/SDD v4 与实施计划，返回 **APPROVED**，无剩余阻断或必改项；这是正式规格/计划批准，不是提案就绪批准。
- 审查依据：PRD 40–52 的 QG 与 21–26 产品 AC；SDD 183–259 的 VREQ/权威表/接口引用及 261–292 的 SD3-AC；计划 306–329 的有界流程。计划末句按当前文档同步阶段解释，不阻止未来唯一测试写域。
- Reviewer 未执行编译、测试、运行应用或复算哈希；完整性执行证据仍为父会话上述 diff/hash 核对。夹具实现未验证，S1/S2 SOURCE ONLY/PENDING 与真实 Windows/L2 缺口保持。
- 下一门是同一 watchdog；其 GO 前不得派 fixture 作者或运行编译。本正式批准不开放 Green、生产修改或真实运行，也不重置旧 1/1 STOP。

### 12.2 Watchdog authoring GO

- 同一 watchdog 核对实际 v4 文档、正式批准及保护哈希后返回 **GO，仅一次 `b3_tests.rs` fixture authoring**；不开放 cargo/编译/Green/生产或运行时。
- 必须先确认原 B3 Red 作者身份，原会话不可用则停止，不静默更换作者。当前正在核对保留的 Red 会话；尚未派发 fixture 写任务，未消耗新 authoring pass。
- 完成后父会话与独立审查者必须完整阅读新测试源码及差异；source 不通过即 STOP。通过后由 watchdog 决定单次 compile-Red 门，不将本 authoring GO 当作编译许可；异常编译错误不得自动补丁或重跑。
- 旧 Native 1/1 STOP、B2 历史关闭状态、S1/S2 SOURCE ONLY/PENDING 及后续 Green/真实运行独立门保持不变。

### 12.3 作者身份/额度阻断：authoring 派发 STOP

- 从 B2 记录找出的保留会话 `ses_e3eb8a633ffeiN8LypbbaSfsyn` 的最终结果仅证明 B2 restart 工作，不能证明 B3 作者身份。仅身份核对请求返回 `Weekly/Monthly Limit Exhausted`，工具报告恢复时间 `2026-11-14 23:43:36`（时区未说明），未取得身份答复。
- 同一 watchdog 返回 **STOP，仅停止 authoring 派发**；这是基础设施/身份问题，不是测试失败。未派 fixture pass、未改测试、未编译，新 authoring 预算 **0/1** 未消耗；v4 正式批准与全部保护边界保持。
- 恢复须原会话恢复后确认身份，或用户明确授权替代 Red 作者。不得自动重试相同额度、替换模型/作者或开放 Green；替代作者也只能改 `b3_tests.rs`，保留八测试及编译前独立完整 source/diff review、后续单次 compile gate。

### 12.4 用户授权替代 Red 作者

- 用户明确选择 **“授权替代 Red 作者（推荐）”**；选项明确指定 executor-backup 仅承担 Red 测试作者、不能承担本轮 Green，只改 `b3_tests.rs`，保留八测试，先独立源码审阅，再经门禁允许单次编译。
- 使用已有文档内容持有者会话 `ses_e30e9e8c8ffeEAyrDNr1AW9wrO` 承担此次替代 Red 作者，不冒称原 B3 作者。此答复解决 §12.3 作者替换权限，不重置旧预算、不修改验收条件。
- 派发一次 authoring pass；源码审阅前禁止 cargo/编译/测试。父会话负责完整差异与保护哈希核对，独立 reviewer 负责完整源码审查，watchdog 决定下一单次编译门；本作者后续不得承担对应 Green。

### 12.5 新 fixture 候选源码拒收，禁止编译/自动修补

- 替代作者交付 2161 行候选 SHA256 `D4DE1874E602DEBF016F050DA35D65720131405A944681A7C27DFB5AC5778107`；一次 authoring 预算已用尽。父会话完整读回，独立核对八个测试名及 manifest 中 root/commands/lib/UI/Cargo/lock 均未改；完整差异保存在临时目录 `screenrec-b3-fixture-recovery-source-review.diff`（2985 行）。父会话尚未完整审阅该差异，不宣称此项通过。
- 同一独立 reviewer 返回 **NEEDS REVISION / REJECTED**：`b3_tests.rs:1813–1822` 调用可变捕获闭包却未使用可变绑定；`:1958,2079` 保留了临时 snapshot 内的借用；`:1631–1634,1802–1805` 仅以调用账本 Pending 作为另一候选未完成见证，而 `wait_one` 首个结果即停止扫描（`:586–598`），不能排除另一个 receiver 已有结果。
- 上述是源码判断，不是已运行的编译错误或行为失败；BorderConfig 的 Copy 已确认，不构成缺陷。新候选未编译，历史 42 缺失 API/零执行结果不属于本候选。
- 编译前源码门失败：保持现场，不运行 cargo，不修补、不重跑、不开放 Green。交同一 watchdog 作预算/停止检查点；旧 STOP/1⁄1 及 S1/S2 证据边界保持。

### 12.6 三项源码缺陷的新 test-only 周期

- Watchdog 已对 §12.5 返回 STOP；随后用户在明确说明“三项阻断、旧额度已用尽、继续需新的 test-only 修正提案/周期授权”后答复 **“批准，继续”**。本答复仅用于上述三项测试缺陷的新周期，不重置旧额度，不开放生产/Green/真实运行。
- D4DE 候选已校验并归档至 `screenrec-b3-three-source-fixes-baseline/b3_tests.rs`。先审核精确修正计划，后由同一替代 Red 作者实施一次局部修正；禁止借此重新改写夹具或弱化断言。
- 修正目标：可变捕获闭包使用可变绑定；两处 snapshot 先绑定所有者再借用；满队场景通过夹具拥有的真实 receiver 做非阻塞观察，收到结果/断连/缺失均不能冒称未完成，结果所有权和诊断不得丢失。账本状态不再单独作为未完成证明。
- 验收：三项静态缺陷消除；可控通道覆盖 Empty/已有结果/断连，已有结果（包括 API Err）不得误算 pending；实际两种满队场景仍结合 owner held、提前 Fault、真实未完成观察、关闭 gate 和严格截止。八个测试名、其余覆盖、生产代码、v4 契约及 S1/S2 义务保持。
- 验证顺序：计划复核 → 一次 test-only 局部修正 → 父会话与独立 reviewer 完整源码/完整差异审阅 → watchdog 单次 compile 门。任何新增规格缺陷或越界需求须停下提出，不自动改规格；当前仅派计划复核，未改测试。

### 12.7 五项合并修正授权（尚未实施）

- 三项局部计划获 APPROVED 后，reviewer 另列 Fast 缺成功串行屏障、runner 仅检查报告存在且 finish 后 panic 漏印报告。此前父会话收到的拒收摘要未列此二项，不将其冒称已完整告知。Watchdog 独立核对后 STOP 三项派发；新周期仍 0/1，测试未改。
- 向用户列出五项及精确验收后，用户选择 **“批准五项合并修正（推荐）”**。这是扩展尚未执行的局部周期，不重置已耗尽历史预算；仅 `b3_tests.rs`，先精确计划复核、一次 pass、完整源码/差异审阅，再经 watchdog 单次编译门。
- 五项验收：①可变闭包保留三目标/时间断言；②两处 owned snapshot 生命周期覆盖全部断言、无需 Clone DTO；③真实 receiver 观察，Empty/预排队 Ok/API Err/断连/Taken/未注册及双 ready 回归，不能因其他 panic 空过，且不改变共同截止；④Fast 放行后有可确认成功的串行操作，不能以 teardown 代替；⑤runner 校验报告内容，区分 clean 与明确获准的 expected unknown，finish 后 panic 仍输出报告并传播原异常、不二次 panic。
- 八个测试名、既有覆盖与生产/依赖/规格冻结。S1/S2 SOURCE ONLY/PENDING 保持；本授权不开放 Green、运行时、安装或提交。当前先交同一 reviewer 精确复核五项实现契约，不提前修改。

### 12.8 五项精确计划正式 APPROVED，待 authoring gate

- 同一 reviewer 返回 **APPROVED，仅五项局部计划**；完整候选仍 REJECTED，不开放编译。闭包/snapshot 修正不变；满队短包装复用单 label、零截止 `wait_one`：Timeout 仅表示实际 Empty；Settled 输出时间/结果种类/错误后拒绝 FULL；AllDisconnected 按状态/原因拒绝。保留双 ready、Empty、Ok/Err、断连、Taken、未注册回归，负例核对具体失败而非任意 panic。
- Fast 屏障：原三 token 回执与 Destroyed/零窗口断言完成后，新建后置 probe token，成功 `prepare` 并确认 fake create；再核原 t2/t3 零 create、原三 token 零 show。probe 不 show，由 finish 清理，不参与 FULL 或延长 D。
- 报告契约：`CleanupExpectation::{Clean, OwnerDeathUnknown, ControlledMissing { label, reason }}`，子例开始先声明，不得 finish 后倒选。`CleanupReport::validate` 返回 Result，不在诊断路径 assert。所有模式检查脚本/gate/历史/零残留；Clean 全部干净；OwnerDeath 仅两个原子例，复核 dead/closing、shutdown Fault、无 missing/send-failure、unknown 仅 shutdown；ControlledMissing 的 missing/unknown 必须恰为指定一项且 shutdown Ok、无 send-failure。
- Runner 共同路径记录显式 finish、取得唯一报告并验证。保留 typed `HarnessFailure::{MissingFinish, MissingPlannedUnwind, InvalidReport(String)}`；合法 planned 需模式/witness/报告全部满足。普通 panic 即使已有 report 也输出诊断并传播原 payload，不以新 panic 替代。stderr 使用 io::Result，锁外写入；observer 仅增窄 `(诊断文本, 写入结果)` 记录，失败不得记为输出成功。
- 子例：原两 owner-death 显式期望；controlled missing 精确正例及错误 label/分类反例；D 增加已有坏报告被默认 Clean 拒绝、finish 后普通 panic 的原 payload/report/诊断/写入结果检查；原真实 planned 场景保留。
- 当前同一 watchdog 正在复核 authoring 门；新周期仍 0/1，测试未改。下一步若 GO：同一替代 Red 作者一次局部 pass → 父/独立完整源码与完整差异审阅 → watchdog 单次编译门。

### 12.9 五项 pass 交付与源码再次拒收

- Watchdog authoring GO 后，同一替代 Red 作者交付 2596 行候选，SHA256 `B56A2F5F4FB7859298D3C7B9C4E52C7D634A1163CC3145F78A0D9D163F3FCC85`；本次一次 pass 已消耗。未执行 cargo/rustc/测试/构建/运行时。
- 父会话完整读回当前源码，核对八名及 root/commands/lib/UI/Cargo/lock 哈希不变；读取 D4DE→当前 799 行局部 diff。B94F→当前 3422 行完整 diff 父会话尚未通读，不标 PASS。两份 diff 位于 `screenrec-b3-five-fixes-review`；PowerShell 捕获的中文存在乱码，不能作为原文无损证明，实际源码 read 正常。一次哈希脚本错误地把已批准同步的 SDD 与 v3 基线比较而中止；修正排除文档后源码保护检查通过，不是源码被作者修改。
- 同一 reviewer 声明完整读取当前/D4DE/B94F 三候选及两份差异，返回 **NEEDS REVISION / REJECTED**，列全三组阻断：①1139–1141 移出 validation 的 String 后再借用 validation；②1127–1128 缺 runner dead/closing 复核，784–793 仅 unknown 前缀匹配而非此次 shutdown 精确匹配；③1973–2004 API Err 未经过 probe，2120–2164 双 ready 首次仅单 label，未覆盖双 label 提前 break。
- Reviewer 确认 mut 闭包、owned snapshot、真实 FULL 主路径、隐藏 prepare 串行屏障及原断言/八名均已落实，没有另留已知 blocker。上述缺陷为静态判断，不是已运行 E0382 或行为失败；历史 42 错误不适用于当前候选。
- 当前候选拒收，禁止编译/自动补丁；同一 watchdog 处理 1/1 用尽及重复源码失败检查点。S1/S2 SOURCE ONLY/PENDING、无 Green/生产权限保持。

## 13. 最小闭合可行性评估（未授权实施）

- Watchdog 在 §12.9 后 STOP，标记 process plateau。用户随后要求检阅现有方案、列出边界与验收，并进一步分析合理性和能否推进；本阶段只读，不修改测试或编译。
- Oracle 只读判断三组剩余问题可局部闭合，无需重写 fixture/修改产品规格。父会话用 `git diff --no-index --output=...` 直接生成 UTF-8 `screenrec-b3-five-fixes-review/full-utf8.diff`，SHA256 `6615F78FA585BFCDA25DBD66B879678FAFC788E66F6C1E5C82D2CB3238B29CA1`，3511 行（UTF-8 严格解码、无替换字符），已完整读回。此前 PowerShell 乱码及全文未读证据缺口因此关闭；它不是新源码 APPROVED。
- 同一 formal reviewer 返回 **APPROVED AS BOUNDED PROPOSAL**，仅限方案就绪；当前 B56A 仍 REJECTED，旧 1/1 不重置。方案核对真实 shutdown/death 路径：`region_border.rs:1208–1209` shutdown 自身设置 closing，`:1233–1247` 普通超时也 Fault，故后置 closing/Fault 不足；现有死亡处理 `:911–935` 未设 closing 属未来 Green 已批准义务，不得改生产或放宽 Red。
- 最小写域仅 `b3_tests.rs` 的 runner validation、CleanupReport/Guard、两个 receiver 子例与既有报告负例：诊断输出与消费 validation 的顺序消除部分移动；cleanup 从 manager 同一 snapshot 取得真实 dead/closing，在恢复脚本/放行/shutdown 之前；报告保留这两个只读事实；runner 收尾复核；unknown 唯一且精确等于实际 shutdown Err 的 `format!("shutdown: {error:?}")`；预排队 API Err 直接经过 probe，双 ready 首次等待两 label 并动态定位另一接收器。无新抽象/DTO Clone/生产接口。
- 正式条件：普通未死 Fault、仅 teardown 死亡、错误/额外 unknown 均拒绝；普通 panic 即使报告无效仍输出诊断并传播原 payload；合成分类负例只证分类器，不证明公共竞争可达。八个名称、其余五项修正、R1–R6、截止和 S1/S2 限制不变。

### 13.1 RC 验收映射（全部待验证）

| ID | 验收 | 既有测试／证据 |
|---|---|---|
| RC-01 | validation Err 时先保留诊断，再构造 InvalidReport；消除部分移动，错误/报告均保留，不改变原 panic 传播 | `unit_b3_admission_blocks_all_start_paths` D 坏报告／panic；源码＋未来编译 |
| RC-02 | 清理前真实 owner death 且 closing，前置快照与 runner 后置复核一致；唯一 unknown 精确对应当前 shutdown Err；共同清理条件成立 | 两个既有 owner-death 子例；源码＋未来行为 |
| RC-03 | 未死的普通 Fault 或仅 teardown 期间死亡，即使后置 dead/closing 成立，也不得接纳为 OwnerDeathUnknown | 现有报告/runner 负例；分类行为 |
| RC-04 | unknown 只有前缀、文本不符或多出一项，validate 必须拒绝；报告有效但普通 panic 仍传播原 payload | 既有报告/D 子例；分类行为 |
| RC-05 | 预排队 API Err 直接经过 probe，得到已有完成结果拒绝及 entered/returned/unit err/原 Fault 诊断，状态 Taken，不能再次取结果 | `unit_b3_preflight_timeout_does_not_cancel_healthy_routes` 可控子例；未来行为 |
| RC-06 | 双 ready 首次 wait 同时传两 label，按实际返回 label 定位另一接收器；账本 Pending 但真实结果存在时 probe 必须拒绝 | 同上双 ready；未来行为 |
| RC-07 | Empty/断连/Taken/未注册及错误 label 分类不回退；负例核对目标分类/消息，不以 MissingFinish 等无关 panic 空过 | 同上既有负例；未来行为 |
| RC-08 | FULL 主路径、三目标截止、隐藏 prepare 屏障、late raw、fresh health、八名及原断言/原 panic 传播全部保留 | 八项既有测试；完整源码/累计差异＋未来行为 |
| RC-09 | 仅批准测试写域变化；保护哈希不变，当前候选不引用历史 42 缺失接口结果充当执行证据 | 文件/哈希及新命令证据 |
| RC-10 | S1/S2 继续 SOURCE ONLY/PENDING；Actor 实现后独立完整路径审阅，未完成不得关闭 Green | 后续 SOURCE 门，不是 executable PASS |

- 下一步仅为 watchdog 对方案就绪的复核和用户对**新的最小 test-only 周期**的明确授权；未获授权不派作者、不修改。建议独立作者但须用户选择，不自动替换；即使源码门通过，也须 watchdog 单次 compile 门，compile-Red 仍不等于行为通过。

### 13.2 新周期用户授权

- Watchdog 返回 GO，仅允许请求新的最小闭环授权，不授权 authoring/编译。用户随后明确选择 **“新 test-writer 执行（推荐）”**，批准一次 RC-01..10 最小 test-only 闭合修改及独立 Red 测试作者，不修改模型配置。
- 授权前 B56A 候选已校验并归档至 `screenrec-b3-minimal-closure-baseline-20261113`，approval.json 保存精确答复、范围及哈希。旧 STOP 历史保留，新周期一次局部 pass 独立于已耗尽预算，不得自动重试。
- 实施顺序：新 test-writer 仅改 `b3_tests.rs`，交付逐条 RC→源码分支→正反例映射；父会话和独立 reviewer 完整源码/完整累计差异复审；watchdog 后才可单次 compile。不得 Green/生产/依赖/规格/运行时。

### 13.3 新作者额度阻断，未消耗周期

- 新 test-writer `ses_e2f247959ffeEHIJLyXwOvN1Ur` 派发返回 `Weekly/Monthly Limit Exhausted`，工具报告 reset 为 `2026-11-14 23:43:36`（时区未知）；未取得子会话完成。父会话随后核对测试仍为 B56A、root 仍为 C57，未改文件或编译。
- Watchdog 返回 **STOP，仅停止 authoring 派发**，明确这是基础设施限制而非新的源码/测试失败；minimal RC 新周期 **0/1 未消耗**，不需要重写已批准方案。
- 可等待额度恢复后复核新作者，或用户明确授权此前已授权的 alternate Red writer，或暂停。不得自动重试、替换模型或 fallback；任一后续仍一次局部 pass、完整源码/差异审阅和 watchdog 单次编译门。

### 13.4 用户明确选择沿用 alternate Red writer

- 用户选择 **“沿用已授权替代作者”**，明确解决 fresh test-writer 不可用后的 fallback 权限；不改变 RC-01..10 或范围，不重试额度受限会话。
- 继续 `ses_e30e9e8c8ffeEAyrDNr1AW9wrO` 仅作 Red，不能承担本周期 Green；从归档 B56A 执行同一未消耗 minimal RC 周期的一次局部 pass。交付后完整源码/差异审阅及 watchdog 单次编译门不变，不自动续修。

### 13.5 连接失败后的同会话重试

- 上述替代作者派发以及后续 watchdog 调用均返回 `ECONNREFUSED`，无交付；父会话核对测试 B56A/root C57 未变。未执行编译，minimal RC pass 仍 0/1，连接失败不是新的源码失败。
- 用户随后明确答复 **“重试”**，承接父会话“重试同一替代作者”的恢复选项；只恢复同一作者、同一 RC 范围，不换模型、不重试额度耗尽的 test-writer，也不重置旧预算。
- 本轮重新核对 HEAD、工作区及 B56A/root C57 哈希。任务历史证实原作者和 watchdog 均为 error，重启后的本地 board 未跟踪；使用原 sessionID revive，先恢复 watchdog 基础设施检查。检查通过后仅允许一次原作者连接重试，仍禁止编译/Green/生产修改。

### 13.6 同会话重试交付及 reviewer 恢复阻断

- Watchdog GO 仅一次原作者重试后，作者交付 2775 行候选，SHA256 `87FAEDF531740222FF41D967BE5CEE3D5C791803030D2304BF05E83C7C4BF03B`；本周期 pass 1/1 已消耗，未编译/测试/运行时。
- 父会话核对候选哈希、八名及 manifest 中 root/commands/lib/UI/Cargo/lock 均不变。生成严格 UTF-8 local diff 309 行（SHA `665F65FFA52B5FC3D22D6D3FE77CCDBABB14827019A6B5F51DB1F80A8417A860`）与 cumulative diff 3688 行（SHA `7E2249EA1FC28E81E7C2DD840888C520153A6E48BAA24443A05351AE7383C079`），位于 `screenrec-b3-minimal-closure-review-20261113`。局部差异已完整读回，当前完整源码/累计差异审阅未完成，不标 PASS。
- 原 reviewer `ses_e4afe75d1ffe2J39WlvOdrbM1V` 在 host 恢复后 transcript 无法分类；同 session continuation 与 revive 均拒绝，未发送审核提示。没有新建替代 reviewer，也不移用历史提案批准作为源码门。
- Watchdog 返回 **STOP，仅 reviewer 派发/正式审核**，不拒收当前候选。这是审核基础设施故障，不是新的源码/测试失败；编译门保持关闭。
- 下一步须恢复原 reviewer，或用户明确授权具名的非作者独立替代审核者；父会话可继续只读，但不能代替独立审核。不得新增 author pass、自动修补或更换模型；通过完整源码/差异门后仍须 watchdog 单次 compile 门。

### 13.7 用户选择等待原审核员

- 用户明确选择 **“等待恢复原审核员”**，未授权 oracle 或其他替代审核者。当前候选及证据保留，不新派审核、不修改、不编译；待原会话恢复后再完成独立审核及后续门。

### 13.8 原审核员单次恢复重试仍阻断

- 用户答复 **“重试”** 后，仅重试原 reviewer 的 task_revive。task_status 仍为未跟踪/历史不完整；revive 再次拒绝 `transcript could not be classified (no delivered user round); no prompt was sent`，审核未启动。未新建会话或替换审核者。
- 本轮独立复算测试仍为 `87FAEDF531740222FF41D967BE5CEE3D5C791803030D2304BF05E83C7C4BF03B`、root 仍为 C57；没有修改、编译或测试。沿用 §13.6 watchdog 的审核基础设施 STOP，等待原会话恢复，不把恢复失败记为源码拒收。
