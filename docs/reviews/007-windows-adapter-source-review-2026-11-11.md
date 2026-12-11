# 007 Windows 适配器首次交付：父会话源码复核

> 历史首份源码仍拒收；唯一单槽修正交付的父会话及独立源码 gate 见 §15，watchdog 已 GO 关闭编译/源码门（§16）。这不代表 Windows 运行或 007 整体验收。

- 状态：**源码 gate 未通过；plan-reviewer / oracle 均 NEEDS REVISION，watchdog WARN。仅授权有界修正方案，未授权生产修补**。
- 范围：仅新增 windows_backend（region_border.rs:1336–2690），原 B2 闭合/历史 STOP 不变。
- 父会话已阅读全部新增源码、完整交付报告、compile-link.stderr.log / meta.txt 与 integrity-final.json。
- 实际命令证据：既有一次 `cargo test -p screen-rec --test region_border_windows --no-run`，exit 0，24.43s；无 binary/test/桌面执行。新增 TranslateMessage must_use 仅为机械警告，不把它算运行失败。
- 首次复核时父会话独立字节核对：policy 52,199 bytes 完整原始子串；tests 139,506 bytes 与冻结副本逐字节相同；L2 fixture 与 icon 哈希相同。当时完整源码 SHA256 `72A9A87CBDD34757856262DC9071881F2B2E306A9E35C5D6B7F63502F906E746`。
- 证据与首次交付不可覆盖副本：临时目录 `screenrec-007-windows-adapter-parent-review-20261111/{integrity.json,full-source-first-delivery.rs}`。

以下是**源码推理中的失败路径**，不是已经观测到的 Windows 崩溃/泄漏，也不否定编译成功。

## 1. HIGH：WM_NCDESTROY 未确认解除 userdata 即释放 window reference

`region_border.rs:2481–2498` 忽略 SetWindowLongPtrW(clear) 结果，直接 Rc::from_raw，claim outstanding=false 后在默认处理返回时释放。没有核实 detachment，也没有独立的临时 strong-reference increment。

这与批准方案 §3.4“确认解除关联后 claim/释放；解除关联不确定则保留 window reference”不一致。默认处理期间持有被转回的 window ref，并不等于创建了独立的临时保护引用。需独立审查实际可达性与安全结论，不能把尝试清除等同已确认。

## 2. HIGH：身份不匹配被当作旧窗口已确定消失

`destroy_impl:2165–2179`：exists=true、live=false 时跳过 DestroyWindow，仍清除登记 HWND，并 reclaim_window_ref。live=false 既可能是已收到销毁信号，也可能只是 GWLP_USERDATA 不同；后者没有独立证明旧窗口已消失/句柄复用。

`Drop:2357–2377` 同样将 userdata mismatch 当作“不再属于自己”，可释放 outstanding window ref。该判定比批准方案的“正面确认不存在 / 确认 detachment”弱；不应由“身份不明”推导“确认结束”。需要区分销毁证据与单纯 identity loss，不能为了避免误毁外国窗口而虚假确认本窗口清理。

## 3. MEDIUM：DIB 取得后异常路径没有先登记所有权

`set_exclusion_impl:1983–1990`：CreateDIBSection 成功返回 bitmap 后，先判断 bits=null；该分支直接 `let _ = DeleteObject` 并 Err，只有非空分支才记入 gdi.bitmap。若这一防御路径且删除失败，资源不在重试登记中。即便 SDK 的正常成功契约应返回有效像素指针，代码既然处理该异常，也不应吞掉删除失败；报告“每项取得后立即登记”与此分支不符。

## 4. 待澄清：pre-key 普通创建失败后类注册残余

ensure_class 成功后，create 的 observed=0 或确认窗口不存在分支（1901–1925）普通返回 Err，没有尝试收尾新注册类，也没有可交还 policy 的 key。NativeState 保留 class_registered。请 reviewer 区分“合法的适配器级可复用注册”与方案 §4 要求的“无 key 残余资源不能虚假干净失败”；这是待澄清，不先声称已出现资源泄漏。

## 5. 当前处理

不修改生产、不重跑命令、不改测试。独立 reviewer 阅读整个后端核实这些点，watchdog 决定本阶段下一步（GO / REVISE / STOP）。任何继续都不能改闭合策略/冻结测试、放宽资源确认标准或自动追加 patch-run。B3、真实 L2、完整 workspace/fmt 和最终 acceptor 仍未完成，规格仍 Approved。

## 6. Watchdog 检查点结论（已收到）

- WARN，不接收首次交付，不是 GO/STOP；独立确认上述四个所有权/回收问题可限定在既有 TLS / WindowSignals / opaque key 内内聚解决，不需要新产品授权，不重开 B2。
- 只批准同一 backend 作者先写修正计划与 invariant/验证映射；同一 plan-reviewer 及独立审阅通过后才可一次交付。当前作者仅获文档范围，没有生产写授权。
- 一次未来交付仍只允许 compile/link --no-run 与独立源码/完整性 gate；不得执行 binary、桌面、L2、完整 workspace 或旧 22 重跑。后续失败不自动 patch-run。
- TranslateMessage 的显式 let _ 作为唯一机械项可并入未来获批交付，不能单独形成一轮。
- WARN 必须在下一检查点复核至恢复；任何成功仍仅是 compile/source，不是原生运行或 007 整体验收。

## 7. 独立 oracle 全后端 / 修正草案复核（已收到）

- 首次 source NOT ACCEPTED，确认 A–C；D 的 BootstrapReusable 可接受。但修正草案 **NEEDS REVISION**：既然显式支持 userdata 被替换，WndProc/with_signals 不能把任意非空 userdata 当成有效 Rc 指针（当前 2536–2540、草案 NC destroy 入口）。保留原 Rc 并不能证明替换指针有效。
- 采纳其最小修订方向：类独占的一字长 window-extra slot 保存 canonical signals 指针；仍只代表同一个 window-owned Rc，不增加引用、actor、TLS 注册表或公开 API。回调仅从该可信槽取得指针，userdata 只做身份/关联核对；任一原始关联的解除不能确认时保留引用。私有槽任意内存破坏不在支持的故障模型内，必须写明。
- 同时采纳两项一致性校正：DestroyWindow 后同样使用“旧 NC 销毁信号或确认不存在”的正面判据；pre-key 的矩阵、正文、成功返回异常路径均不得仅凭旧 HWND 数值主动销毁。
- 该方向只获方案层建议；作者目前仅获文档修订范围。修订后必须再经 plan-reviewer / oracle 和 watchdog 检查点，尚无生产写授权，未来唯一一次修正交付未使用。

## 8. plan-reviewer 全后端正式结论（已收到）

- 首次 source NEEDS REVISION，另确认 HIGH：支持 userdata replacement 时，2482–2488 / 2536–2540 的非空指针并不具有 Rc/signals 来源证明。这是源码安全缺陷，不是观测到崩溃。
- 先前修正 Draft 同样 NEEDS REVISION；private canonical extra-slot 方向仅收到、尚未批准。后续必须审查其 attachment/rollback、单一 R_win、两个原始关联的解除、OldGone 与禁止 stale-HWND 销毁规则。
- 无代码或验证授权；不新增写者、不执行命令。当前 doc 作者继续既有文档修订范围。

## 9. Rev2 独立审查分歧与暂停

- Oracle：APPROVED 修正方案；不接受未改的首次源码。认可 canonical provenance、单一 R_win、保护引用、checked-read 和 OldGone，但仍要求未来完整源码/完整性复核。
- Plan-reviewer：NEEDS REVISION，剩余一项协议问题。读 userdata 为 our raw 后再 SetWindowLongPtr(clear) 不是原子 compare-and-clear；并发外来写者可在两者之间替换值，返回旧值只能在覆盖后发现问题。安装同样不能把事后旧值检查当成防止覆盖。自身 owner-thread confinement 不足以约束另一个写者。
- 父会话采纳该反例：当前“双关联且保证不覆盖 foreign userdata”的方案不可批准；没有观测到实际并发写者或运行故障。不能以 oracle 单方批准绕过此门，也不自动再补协议。
- 已暂停实现并回到 watchdog WARN/次数检查点，另向同一 oracle 咨询更小方向：完全移除 userdata 的读写/身份用途，仅保留既有 class-owned canonical slot。此候选尚非批准方案，不以缩小故障模型掩盖问题；若改变方向，先按 step-back 向用户咨询。
- 生产源码、冻结 policy/tests/L2/API/依赖和首次 compile 证据均未变化；本次只记录审查结论。下一步由检查点裁定，无新增实现/构建权限。

## 10. Rev2 STOP 与用户批准的新方向

- Watchdog：**STOP 当前 Rev2 技术假设**，不再补双关联协议；两次草案修订已用。未消耗的生产修正预算不等于可绕过方案门。旧 B2 闭合和历史 STOP 均不重开。
- Oracle 随后确认 reviewer 的并发反例成立，撤回先前过强的无覆盖保证；建议删除全部 userdata 访问，仅保留唯一 canonical 关联。父会话采纳简化方向；同时采纳其 HWND reuse 补充：读取窗口扩展字节前须证明正确私有类，可使用既有 class_name/hinstance，不新增标识框架。
- 用户问题原文：“是否批准改用‘单一可信存储’的简化方案？先重新审查，通过后仅允许一次实现；验证失败即停止。” 用户选择：**“单一存储方案（推荐）”**。
- 本人类授权启动新方向的清晰替代方案，不把旧 Rev2 改成已通过。作者当前仅获文档范围：`007-windows-adapter-single-slot-plan-2026-11-11.md`；经同一 plan-reviewer / oracle 审查及 watchdog 检查点后，才允许一次未来实现。失败即停，不自动追加次数。
- 下一 gate 核对：唯一可信槽与一个 R_win；userdata 零访问；正确类/身份/OldGone；不确定 attach 的实际持有与禁止曝光路径；既有 GDI / BootstrapReusable / class tombstone；冻结 policy/tests/L2/API/依赖不变。仍无本机运行证据。

## 11. 单槽方案首次审查：unwinding Drop 顺序阻塞

- Oracle APPROVED 有界单槽方案；plan-reviewer 接受单槽协议、绑定及字段映射，但返回 **NEEDS REVISION**，发现一项 HIGH 集成顺序问题。
- 当前 policy `region_border.rs:1041–1046` 在 catch_unwind 的 worker_loop 内拥有 boxed adapter。panic 时 Native Drop 先运行，随后才调用 handle_owner_death。原 Native Drop `:2352–2390` 可调用 DestroyWindow/GDI/类清理；它可能在旧 token 仍 Shown、dead=false 时阻塞，与既有“先失效、后清理”不变量冲突。
- 这是源码推理，不是观测到挂起；旧 B2 不重开。Reviewer 要求区分 unwinding Drop 与正常 best-effort Drop：发布 owner-Fault 前不得进行可能阻塞的原生清理、释放未确认 R_win 或制造清理确认，且须交代 TLS/线程退出所有权。
- 父会话接受该阻塞，未改方案/源码或运行命令；已交同一 watchdog 检查点裁定。当前新方向仅首次方案审查失败，未来代码修正仍 0/1，不能据此自动补方案或实施。

## 12. 单槽 ordering 的唯一文档校正

- Watchdog WARN：允许同一单槽假设的一次有界 DOC delta，不批准代码；初始源码仍拒收，生产修正仍 0/1。旧 Rev2 STOP 保留。
- 父会话采纳其 unwind-aware 契约，写入 single-slot-plan §6.1：panicking Drop 立即返回，不访问/移除适配器 TLS、不做原生清理、不释放未确认 R_win；既有 catch_unwind 返回后先公布 owner-Fault。TLS 后续只释放 Rust 引用，原生回收未知，不假造确认；普通 Drop 独立维持 best-effort 审阅。
- 本次仅校正计划与记录；同一 plan-reviewer / oracle 必须复核 ordering 和有界跨层顺序，任一仍 NEEDS REVISION 即 STOP 回用户，不继续补方案。实现、编译及运行门仍关闭。

## 13. 单槽唯一文档 delta 的双审结果

- 同一 plan-reviewer 与 oracle 均 **APPROVED — bounded plan only**；§6.1 关闭 unwind-before-Fault 阻塞，跨 prepare/show/health/dispose/shutdown/panic→Drop→Fault 的有界审核未发现追加阻塞。首份源码仍 NEEDS REVISION。
- 父会话复读实际 boxed worker/catch/handler `:1041–1046`、Native Drop `:2322–2392` 和既有 NativeState/WindowsBorderNative 字段 `:1460–1501`，确认该顺序及无资源 bootstrap 的事实。没有修改或执行生产代码。
- 双审要求未来实现逐项证明：Drop 第一动作 unwind guard；TLS/raw 保留链无新清理析构绕过；零 userdata；单一 R_win 与独立 R_tmp；类/模块先于 canonical 解读；OldGone 一致；不确定创建隐藏登记后 fault；GDI/class 资源确认；完整后端/diff 与冻结边界。
- 现交 watchdog 新方向检查点；未取得 GO 前无实现/编译授权。双方批准不是运行证明、不是整体 007 验收，也不改写旧 Rev2 STOP/B2 历史。

## 14. 新方向 watchdog GO 与唯一交付启动

- Watchdog 核对用户授权、完整单槽方案及 §6.1 双审后 **GO**。只放行一次 windows_backend 私有修正和自有报告，可附 TranslateMessage 的既有机械项；不改字段/API/policy/tests/L2/依赖/lib/B3/UI，不执行 binary/22/L2/桌面/workspace/fmt/安装器。
- 同一 backup writer 已收到唯一交付范围；只允许一次 `cargo test -p screen-rec --test region_border_windows --no-run`，UTF-8 原始双流与退出码。交付返回后，父会话和独立 reviewer 须读取完整新后端/差异并验证全部冻结边界。
- 实现/编译或源码 gate 失败即 STOP，不自动补丁或追加次数。GO 不接受旧源码、不证明 Windows 运行、不把 007 标 Implemented；旧 Rev2 STOP、B2 闭合与历史失败完整保留。

## 15. 唯一单槽交付：父会话与独立源码 gate

- 本次预算 **1/1 已消耗**；无追加源码或编译次数。父会话读取完整后端 `region_border.rs:1336–2819`、实际完整 diff（679 行）、交付报告及原始 stderr/meta/integrity；不是只采信作者自检。
- 观察到的既有命令日志：唯一 `cargo test -p screen-rec --test region_border_windows --no-run`，exit 0，2.35s；stderr 仅旧 is_closing / Caller.token。未重跑任何构建或测试，二进制未执行。
- 父会话独立静态/字节检查：整文件 260,459 B，SHA256 `0B2F8679F2DC9EEC97DC56835624C8101792EA974C239F009F4AA4B77DC65410`；policy 52,199 B 原始连续匹配，byte offset 4,169；tests 139,506 B 与冻结副本逐字节相同；L2 `135C…91CB` / icon `7A75…208D` 相同；零 GWLP_USERDATA。实际 diff +276/−147，仅后端及其附着说明；本地默认上下文 diff 为 23 hunks，hunk 数受上下文设置影响，不当作功能证据。
- 父会话归档：`screenrec-007-windows-single-slot-parent-review-20261111/{full-source-reviewed.rs,first-to-single-slot.diff,integrity.json,diff.stderr.log}`，仅临时证据，无生成物写入仓库。

| 本门检查 | 结论 / 源码证据 |
|---|---|
| canonical-only / 一个 R_win / checked install、clear | PASS（源码）；1416、1566、2501–2530、2590–2601；失败读取不等于有效零 |
| R_tmp 与 Default 生命周期、恰一次 claim | PASS（源码）；2606–2627，canonical 解除确认后 claim，Default 返回后才释放 R_win |
| 正确类/模块、保留 allocation 身份、OldGone | PASS（源码）；1627–1650、2221–2248、2534–2572；未知身份不等于消失 |
| pre-key 异常、unwind→Fault 保留链 | PASS（源码）；1901–1996、2392 首语句 guard；不交还 hidden Ok，无新资源清理析构 |
| DIB / GDI 与类重试所有权 | PASS（源码）；1731–1749、1780–1836、2043–2045、2756–2788 |
| 版本/DWM、排除前隐藏、非激活显示、health/DPI/message pump | PASS（源码）；1841–1866、2001–2188、2251–2344、2476–2497 |
| 冻结边界、类型/接口、无额外框架/依赖 | PASS（静态/字节）；旧 policy/测试不变；私有 context 字段只改名，无新增字段/API |
| 运行、边界故障、回归与物理资源回收 | **未运行**；本门仅编译/源码，不计作运行通过 |

- 同一独立 plan-reviewer 阅读全部 `1351–2816`、所有九方法/helper、完整 diff、报告及日志，返回 **APPROVED — native whole-source gate only**，无阻塞及必改项；独立验证整文件/冻结 policy/tests/L2/icon 与范围。
- 父会话同意该有限结论，现交 watchdog 下一检查点收口；不追加美化修补。仍保留 exclusive canonical failure model、OS teardown/callback timing 未知等限制。B3、真实 L2、完整 workspace/fmt、最终 acceptor 未完成；规格仍 Approved。

## 16. Native 编译/源码门 CLOSED

- Watchdog 最终 **GO**：接受 §15 的有限证据并关闭 Native compile/source checkpoint，只允许下一 B3 独立规划/plan review，不直接实施或运行。
- Native 修正 **1/1 已消耗**，不再有 Native patch/compile/run 权限。首次拒收、旧 Rev2 STOP、B2 CLOSED 22/22 历史均不改写。若 B3 需要改变 backend 契约/API/字段/依赖，先回用户/plan review，不自动扩围。
- 下一检查点为 B3 计划落盘后的审核。真实 WGC 像素/黑孔、焦点、穿透、资源回收、Tauri 接线、L2、完整适用检查及最终 acceptor 仍未完成；007 仍 Approved。
