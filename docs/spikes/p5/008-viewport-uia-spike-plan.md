# 008-B：网页 viewport 探测实验计划

Status: Draft v2（按 B1..B8 审核意见修订；待同一 plan-reviewer 增量复审 + 用户运行授权；未授权任何实现或运行）
Created: 2026-11-18
Revised: 2026-11-18（B1..B8）
Scope: 阶段 1 仅 UIA 几何/生命周期探测；无 WGC、无录制、无产品实现。
Approval: 仅 PRD 008 已批准（PRD 不变）；本实验待计划复审及用户运行授权。

## 1. 目标与前置事实

- 对应 PRD 008 AC-3..7：网页可见内容区、初始尺寸冻结、窗口移动跟随、尺寸/布局失效停止；不是只录网页视频。PRD 不因本计划改动。
- 008-A 已局部 Green 10/10，但完整验收受阻。此计划不解除 A 的全仓/真机门，也不触碰暂停的 007。
- 文档研究由 librarian `ses_e1532d286ffeSzPq7iZw3Qb0uJ` 完成：Chrome 138 起 Windows 原生 UIA 默认支持的官方公告是文档事实，不是本机证据；本机 Chrome 版本/provider 状态未知，不得写成固定要求。
- UIA BoundingRectangle 规范定义为物理屏幕包围框（规范事实，非本机事实）；不自动证明可见 viewport；provider 不保证发出全部变化事件，没事件不能证明裁剪仍有效。
- **PMv2 是本实验的保守前提，不是"UIA 仅在 PMv2 下定义物理坐标"的论断**：要求控制器进程与 UIA 工作进程（含操作线程）均为 PMv2，仅作为对齐 Win32 引用坐标的自设实验前提；其是否充分由实验本身检验。
- 尚无 UIA 屏幕坐标到 WGC 窗口帧坐标的像素证据；此实验第一阶段不建立该证据，不交付录制功能。

## 2. 两阶段与明确停止点

1. **本次拟授权阶段 1**：在隔离的自建 Chrome 窗口中收集 UIA 候选几何、归属、移动/resize/最小化/关闭行为；记录事件与查询结果，不抓图、不编码、不录屏。
2. **后续阶段 2，当前不授权**：候选可信后，另立有界 WGC 实验，把候选矩形与自有页面像素标记对应，测量布局变化与捕获帧的时序，再决定 B SDD。不能仅凭阶段 1 通过就实现或承诺 AC-3..7。

任一阶段 NO-GO/未知均保留证据，不猜顶部高度，不退回整窗/桌面选区，不开启浏览器调试端口或强行启用 provider。

## 3. 控制器与 DPI 前提（B1）

- 控制器限定 Windows PowerShell 5.1 `-NoProfile -MTA`；UIA 仅用系统内置托管程序集 UIAutomationClient/UIAutomationTypes；COM 管道未证明等价，不使用。启动后实测线程模型确为 MTA，不符 => BLOCKED。
- PMv2 配置顺序：先尝试进程级 PMv2 setter；进程已是 PMv2 时仅做验证即可（setter 被拒不算失败）；两条途径都无法达成 => BLOCKED。禁止线程级 override、禁止改清单/注册表。
- PMv2 配置与验证必须先于任何自有几何/UIA 调用完成；不在启动调用之前断言宿主 DPI 状态。
- 任何 Add-Type 之前把 TEMP 与 TMP 都指向本次运行目录。
- 组件缺失 => BLOCKED；无回退实现，不新增依赖。

## 4. Chrome 发现与启动（B2）

- 发现：读 HKCU/HKLM 的 `App Paths\chrome.exe` 获取安装路径，读取版本与签名；签名校验须为 Valid 才可用；不安装、不下载、不换浏览器。
- 允许的命令行参数恰为：`--user-data-dir=<本次新建空 profile>`、`--no-first-run`、`--no-default-browser-check`、两个自有 fixture URL。每次运行新建 profile，绝不复用。
- 禁止（静态门拦截）：`force-renderer-accessibility`、`enable-features` 中含 `Uia`、`remote-debugging*`、`enable-automation`、`headless`、`app`、`kiosk`、`start-fullscreen`。无任何 UIA provider 强制开关、无 CDP、不登录、不访问外部页面。
- 脚本不改任何全局配置。残余风险如实向用户呈现：无法承诺 Chrome 不做后台网络访问、不写自身 per-user HKCU 状态；属未验证残余风险。
- Edge 支持：PENDING。

## 5. 本地 fixture 服务（B3）

- 仅 Node 内置 `http` 模块；Node 不可用 => BLOCKED，不安装包。
- 仅绑定 `127.0.0.1:0`（随机端口）；每次运行生成随机 128-bit 路径令牌 `<t>`。
- 仅内存路由：`GET /<t>/fixture`、`GET /<t>/frame`（供同源 iframe 使用的自有路由）、`POST /<t>/report`；其余一律 404，不服务任意文件/URL。
- 两个启动 fixture URL 仅允许固定枚举的数值 query 变体（用于构成含后台标签的启动组）；其余 query 拒绝。
- 请求校验：Host 必须恰为 `127.0.0.1:<port>`；GET 的 Origin 允许缺席（正常导航），出现则必须恰为 `http://127.0.0.1:<port>`；POST 必须同时具备完整序列化 Origin（含 `http://`）+ Host + `Content-Type: application/json`。
- 无 CORS 头、无 cookie、`Cache-Control: no-store`。CSP：`default-src 'self'`，且 `script-src` 另附独立随机 nonce（仅 `'self'` 会拦截 fixture 内联脚本）；`style-src` 同样只附该 nonce（内联 `<style>` 必须带 nonce），不允许 unsafe-inline/unsafe-eval；页面无外部资源、无输入元素、无键盘监听。
- report 仅接受预先声明的有限、有界数值字段（可见性情形编码为固定数值枚举）；body ≤ 4096 字节；每运行请求总数 ≤ 10000；每页上报频率 ≤ 4Hz。
- 被拒请求不落盘原始 body/URL/Host/Origin，只记原因计数。令牌与原始日志仅存 Temp，绝不进入 summary 或仓库。

## 6. 进程/窗口归属与终止（B4）

- 自启动起持续持有自有控制链子进程（Node、UIA worker、Chrome）的 OS 进程句柄，直至清理；manifest 记录 PID/启动时间/唯一 run-profile 路径参数/HWND 与归属关系。
- 浏览器必须保持为启动 PID；启动器进程即刻退出 => BLOCKED，不转为寻找其他实例。
- 窗口枚举仅两种合法方式：(a) 仅对浏览器 PID 自有线程 `EnumThreadWindows`；或 (b) 全 HWND 枚举但在匹配自有之前只读 PID。须恰好发现 1 个可见、无 owner 的顶层 `Chrome_WidgetWin_1` 窗口，否则 BLOCKED；不对其他窗口读 UIA/标题。
- Document 归属以 ProcessId == 浏览器 PID 判定；不以 renderer 父进程假设代替。
- 每次自有操作前复核 `IsWindow` + PID + 活动句柄 + 窗口类一致。绝不按映像名/标题 kill。
- 工具/控制器自身死亡的兜底仅限 manifest 三元组（PID + 创建时间 + run-profile CLI 参数）全部重新验证、开句柄后再复核、然后才 kill。
- Chrome 子进程残留 kill 仅当三项全部验证：父 PID == 浏览器 PID、启动晚于浏览器、CLI 含自有 profile 路径；否则仅 REPORT。子进程缺 profile 标记既不证明外来、也不授权 kill。只 kill 已知句柄对应的进程。
- 保留全部 profile 与日志；不递归删除运行目录之外的任何路径。

## 7. 输入与操作边界（B5）

- 禁止：一切 UIA control pattern（Invoke/Toggle/ExpandCollapse/Value/Scroll/SetFocus 等）、全局 SendKeys、焦点/光标 API。
- 窗口操作：移动/尺寸用 `SetWindowPos` 且 `NOACTIVATE|NOZORDER`；最小化 `SW_SHOWMINNOACTIVE`；恢复 `SW_SHOWNOACTIVATE`；关闭仅在最终步骤 `PostMessage WM_CLOSE`。全部坐标限制于显示器工作区内。
- 只读事件订阅仅限自有根窗口 Element/Subtree；订阅/退订在同一 MTA 线程执行；不订阅全局 FocusChanged、不做 desktop `RootElement.FindAll`。
- EXP-6 全部分项 PENDING（本实验不含任何人工浏览器操作）；浏览器缩放 PENDING。
- fixture 自身 JS 自动滚动允许；无键盘输入。
- 残余风险（向用户如实声明）：启动 Chrome 可能抢焦点；其他应用的 UIA 客户端可能感知到本客户端；Chrome 超出本 profile 的影响无法保证。用户须自行选择安全时段：无键鼠操作、无录制/屏幕共享；本实验不检查用户录制或进程——用户声明是前提，不查询其应用。

## 8. 时序、上限与执行顺序（B6）

- 控制器分片总计 480s 硬上限（含清理）；执行工具上限 600s，若该工具不可用则以后台方式运行并显式声明截止时间。
- 每次运行仅启动 1 次 Chrome；拟申请的首次运行授权仅含 1 次运行；各次授权累计最多 2 次运行，第 2 次须先有 watchdog GO、记录新假设并另获用户运行授权；当前尚未获得任何运行授权。
- HWND 就绪等待 20s；Document 等待 15s、250ms 轮询（初始 axtree 按需获取）；worker 步骤 30s 无有效进展即超时，不用心跳线程为卡死查询续期。
- 采样目标 100ms、顺序执行不重叠；记录实际时间戳与漏采次数，不承诺严格 100ms。
- 稳定判定：连续 3 次查询一致且 fixture 状态稳定；每个动作后等待 3s；事件观察窗 3s。
- 3 个位置、3 个尺寸各重复 2 次；最小化/恢复 2 次；关闭 1 次且最后执行。
- 跨屏仅在既有不同 DPI 且两端工作区均可容纳时执行 1 次；否则 PENDING；不修改系统 DPI。
- 事件队列 ≤ 20000 条；日志总量 ≤ 20MiB 并为清理与 summary 预留空间；溢出仅记计数且测量数据判定不可用 => BLOCKED，不产生假 GO。
- 超时链：`WM_CLOSE` 后等 10s；子进程残留宽限 10s；worker/本地服务宽限 5s，之后仅对已验证的自有句柄 kill；清理计入总上限。
- 执行顺序：EXP-1→2→3→4→5（先最小化/恢复，关闭最后）→8；EXP-6 PENDING；EXP-7 仅限既有环境下的安全操作，不使用全局键。

## 9. 候选选择与判定标准（B7）

- 候选仅按预定义规则从自有 HWND → Document 选取：ProcessId == 浏览器 PID；无 Document 祖先；IsOffscreen = false；非空矩形位于 DWM 扩展框内。归属异常或歧义 => 判定"该选择器 NO-GO"，不是"UIA 普遍不可行"的结论。
- 须恰好 1 个候选；fixture 数据永不参与候选选择。
- fixture 必须包含同源 iframe，且两 URL 启动组含后台标签（无输入元素）；页面包含自有自动滚动。
- 允许记录的元数据白名单：UIA 自身 ControlType、BoundingRectangle、IsOffscreen、RuntimeId、FrameworkId、ClassName、ProcessId、NativeWindowHandle、祖先 ControlType/深度；自有窗口 IsIconic、GetWindowRect / DWM 扩展框 / client 屏幕矩形。候选规则所需属性均在此表内，不放行 §7/§12 的禁读属性。
- fixture 上报字段：实例变体编号（取自 §5 固定数值枚举）、顶层/iframe 数值标志、innerWidth/innerHeight、clientWidth/clientHeight、visualViewport、DPR、scrollY/scrollHeight、可见性数值枚举。REF 判据只用当前可见的顶层实例上报；iframe 与后台实例上报只用于前提判定。
- 所有原生观察/动作以 QPC 打点并记录频率；Node 侧 fixture 数据记录"控制器接收时刻"的 QPC，不宣称 JS `performance.now` 与 QPC 同钟、不假设 IPC 零延迟。
- 窗口相对原点采用自有窗口 DWM 扩展框左上角：UIA BoundingRectangle 与 DWM 扩展框均以虚拟屏幕物理坐标读取，再计算 `(UIA.left − DWM.left, UIA.top − DWM.top)`；到 WGC 帧原点的映射仍未证明。
- 参照对（REF 对）预声明：`innerWidth/Height` 与 `clientWidth/Height` 是两个独立的候选 REF 对；报告"单一固定 REF 对是否匹配全部相关场景"，禁止按场景分别挑对（visualViewport 仅作诊断）；滚动条策略与像素级正确性留待阶段 2/SDD，不由本探测裁决。
- 数值判据：
  - 尺寸：对固定 REF 对的宽、高分别验证 `|UIA_dim − round(CSS_dim × DPR)| ≤ ceil(DPR) px`；REF 为 CSS 像素，UIA 为物理像素；
  - 滚动：前提是可见顶层实例上报 scrollHeight ≥ 2×clientHeight，且自动滚动期间 scrollY 确实变化，否则该子场景 BLOCKED（fixture 缺陷），不计 PASS 或 NO-GO；满足前提时，UIA 高度变化 ≤ 1px，且与 round(scrollHeight×DPR) 之差 > ceil(DPR) px；
  - 移动：前提是每次动作后自有窗口 DWM 扩展框左上角的实际位移与请求位移一致（每轴 `|actual Δ − requested Δ| ≤ 1px`，且请求及实际位移向量均 non-zero），否则该动作 BLOCKED，不计 PASS；满足前提时，DWM 相对偏移与首个稳定基线之差 ≤ 1px；
  - resize：前提是自有窗口 DWM 扩展框尺寸确实改变（未改变或被钳制则该动作 BLOCKED）；每个动作后 3s 内轮询观测到 UIA 尺寸变化，稳定后同一固定 REF 对仍满足 §9 尺寸判据 `|UIA_dim − round(CSS_dim × DPR)| ≤ ceil(DPR) px`；
  - 事件覆盖率：仅 REPORT，不构成 GO 依据；
  - 最小化：自有窗口 `IsIconic = true`；
  - 恢复：与每轮最小化前紧邻的最后稳定样本比较，矩形各边差 ≤ 1px，不与移动/resize 前的启动矩形混比；
  - 关闭：`WM_CLOSE` 后 10s 宽限内根元素失效且浏览器自然正常退出才算通过；使用强制 kill 清理时本项为 BLOCKED，绝不记 PASS。
- 失败 => NO-GO，或清理/环境 => BLOCKED；UNEXECUTED 的 PENDING 永不视为通过；EXP-6/7 的 PENDING 不构成阶段 1 候选 GO 对产品的豁免。候选 GO 仅允许生成阶段 2 计划。

## 10. 场景与证据

| 实验 | 操作/观察 | 判定 |
|---|---|---|
| EXP-1 身份与前提 | 记录 Chrome/Windows/DPI、MTA 与 PMv2 配置/验证结果；从已验证 HWND 按白名单枚举候选元数据 | 归属可确定；provider/版本不能确定则记 unknown，不把公告当本机证据 |
| EXP-2 可见候选 | 静态页 + 自有自动滚动；同源 iframe；两 URL 启动组（含后台标签）；对照 fixture REF 对 | 恰 1 候选；零/多候选不可消歧、矩形随整页高度延伸等 => 该选择器 NO-GO 或待阶段 2；CSS×DPR 只佐证尺寸，不证明 WGC 原点 |
| EXP-3 移动 | 3 个位置 × 2 次，`SetWindowPos NOACTIVATE\|NOZORDER`，坐标限工作区 | 按 §9 前提与判据 |
| EXP-4 resize | 3 个尺寸 × 2 次，再恢复 | 按 §9 前提与判据；轮询与事件序列/延迟并记；漏事件如实记录，不以无事件当无变化 |
| EXP-5 生命周期 | 最小化/恢复 × 2（`SW_SHOWMINNOACTIVE`/`SW_SHOWNOACTIVATE`）；关闭 1 次（最后，`WM_CLOSE` 后限 10s） | 最小化 IsIconic=true；恢复对照紧邻最小化前稳定样本，各边差 ≤ 1px；关闭后根失效且浏览器自然正常退出才通过；强制 kill 仅清理、本项 BLOCKED；陈旧框不得当实时有效 |
| EXP-6 同尺寸布局变化 | 书签栏、侧栏、停靠 DevTools、全屏、缩放 | 全部 PENDING（不含人工浏览器操作）；不执行不得宣称支持 |
| EXP-7 环境边界 | 当前 DPI/屏幕；既有不同 DPI 且工作区可容纳时跨屏 1 次 | 不改系统 DPI；环境不具备的组合 PENDING，不推广 |
| EXP-8 收尾 | 超时/正常退出后的进程、订阅、本地服务 | 仅处理已验证自有资源；无残留订阅继续读取；保留 profile/日志 |

报告分开列出实际查询、文档推论与未运行项。输出未知/失败本身是有效实验结果，不修正产品需求或偷偷缩小验收。

## 11. 阶段 1 的出口

- **候选通过**：受控环境可消歧为正确 Document（§9 判据全部满足）；初始几何/移动/resize/生命周期观察一致；资源隔离与清理成立。只允许形成阶段 2 计划，不代表网页裁剪或编码通过。
- **NO-GO**：候选无法可靠绑定/消歧、矩形明显不是 viewport（按 §9 数值判据）、移动不稳定、身份/生命周期不安全。先归档证据并提交替代方案，不实现固定 toolbar 裁剪；选择器失败仅否决该选择器，除非另有证据才升级为普遍结论。
- **PENDING/BLOCKED**：组件/Chrome/环境不可用，或场景未执行；列明限制，不宣称对应场景可用；UNEXECUTED PENDING 永不视为通过。
- 事件不完整和 UIA/帧异步的问题仍需阶段 2 验证。既有 PRD 不承诺任意系统故障下绝对零污染；本计划也不以"阶段 1 没看到错误"证明时序安全。若受控有效场景仍会录入工具栏，必须分诊，不自行放宽 AC。
- 阶段 2 通过后才编写带 REQ/具名测试映射的 B SDD，经正式计划审核及用户批准；生产 UI/依赖变更另按批准范围实施。

## 12. 静态门与产出（B8）

- 用户授权后允许编写实验代码；但在任何探测执行之前：父会话对脚本及生成的 C#/HTML/JS 全文阅读；对禁用 API 与 Chrome 禁用标志做 grep 对照；核对常量上限与元数据/网络输出与本文一致；记录 `static_check.txt` 与哈希；任何偏差即停止。
- grep 命中缺席不能单独作为证明，须辅以语义全文阅读。
- 禁用清单（静态门对照）：
  - 输入类：`SendInput`、`keybd_event`、`mouse_event`、`SendKeys`、`AppActivate`、`SetForegroundWindow`、`SetCursorPos`、`AttachThreadInput`；
  - UIA 类：全部 control pattern；NameProperty/AutomationIdProperty/Value 属性读取；全局 FocusChanged 订阅；desktop `RootElement.FindAll`；
  - 进程类：`Stop-Process -Name`、`taskkill /IM`；运行目录之外递归删除；
  - 画面类：`CopyFromScreen`、`BitBlt`、`PrintWindow`、GraphicsCapture 系列；
  - Chrome：§4 禁用标志清单。
- 产出仅限 Temp：`env.json`、`manifest.json`、`uia_samples/events/oracle/actions.jsonl`、`cleanup.json`、`static_check.txt`、`summary.md`、`sha256.txt`。
- 仓库侧最终研究总结另立 `docs/research/` 文档，仅含脱敏内容：无个人路径、无令牌。

## 13. 用户授权措辞

用户批准申请须包含以下要点（准确措辞，不缩小范围）：

- 允许：Temp 下有界实验代码与本地 fixture 服务；新建空 Chrome profile 与独立窗口；对该窗口的移动/resize/最小化/恢复/关闭；对该窗口的 UIA 只读几何查询与只读事件订阅。仅 1 次运行（1 次 Chrome 启动），控制器总上限 480s（含清理），§8 全部上限适用；超时或异常时，只对已验证的自有进程（Chrome/Node/worker）通过已核对身份的句柄强制终止。批准须引用父会话呈现时给出的本计划最终 SHA256（不写入文件本身）。
- 残余风险：Chrome 可能的后台网络访问与本机 per-user 状态写入（未验证）；其他应用可能感知 UIA 客户端；启动可能抢焦点。
- 用户义务：自选安全时段——无键鼠操作、无录制/屏幕共享。
- 明确不包含：用户既有浏览器/窗口/标签、007、008-A、生产代码/测试、阶段 2（截图/WGC/录制）、任何人工浏览器操作。

## 14. 审核与执行门

- 本 v2 修订由同一 plan-reviewer 做增量复审（delta-only：仅核对 B1..B8 相关差异）；父会话对最终文件全文核对，作为验证 owner。
- 用户须按 §13 措辞明确批准后才可编写实验代码；静态门（§12）通过后才可执行。
- 获批后由有界实验执行者负责代码/结果，父会话核对日志/身份/实际退出与结论；阶段推进和重复失败按 watchdog 检查，不无限重试或转用全局键鼠。

## 15. B1..B8 处置表

| 编号 | 处置 | 落点与理由 |
|---|---|---|
| B1 | 采纳 | §1/§3：PMv2 改写为保守实验前提而非事实论断；限定 PowerShell 5.1 `-NoProfile -MTA` + 内置托管 UIA + MTA 实测；先进程 setter、已 PMv2 仅验证、不可达即 BLOCKED；TEMP/TMP 先行；无回退/新依赖。 |
| B2 | 采纳 | §4：App Paths 发现 + 签名 Valid 才可用；允许参数精确枚举 + 每次新 profile；禁用标志清单；不改全局配置，残余风险如实呈现；Edge PENDING。 |
| B3 | 采纳 | §5：Node 内置 http、随机端口 + 128-bit 令牌、白名单路由、Host/Origin 精确校验、CSP `default-src 'self'` + 独立 script nonce、数值字段/频控/大小/请求数上限、拒绝日志仅计数、令牌/日志不出 Temp。 |
| B4 | 采纳 | §6：句柄全程保留 + manifest；启动器即退 => BLOCKED；两种合法枚举 + 恰 1 个顶层窗口；操作前四项复核；manifest 三元组兜底；残留 kill 三条件否则 REPORT；不递归删除。"unowned" 按 Win32 无 owner 顶层窗口解释（§16）。 |
| B5 | 采纳 | §7：禁 pattern/全局输入/焦点光标 API；激活抑制的窗口操作常量；同 MTA 线程订阅；EXP-6 全 PENDING、缩放 PENDING；抢焦点/被感知残余风险与用户安全时段前提（不查询用户应用）。 |
| B6 | 采纳并收窄 | §8：480s/600s 上限；每运行 1 启动、首次运行授权仅 1 次、跨授权累计 ≤2 次；第 2 次另需 watchdog GO/新假设及用户授权；全部等待/轮询/稳定/重复/队列/日志常量；溢出 => 数据不可用 BLOCKED；超时链与执行顺序。 |
| B7 | 采纳 | §9：候选预定义判据 + 元数据白名单 + 恰 1 候选；REF 对预声明与"单固定对匹配全部场景"报告；QPC 打点与控制器接收时刻；数值判据逐项；UNEXECUTED PENDING 不通过、候选 GO 仅到阶段 2 计划。 |
| B8 | 采纳 | §12：执行前父会话全文读 + grep 对照 + 常量核对 + `static_check.txt`/哈希、偏差即停；完整禁用清单；Temp 产出白名单；仓库总结另行脱敏。 |

## 16. 待澄清（复审确认，不自造）

- B4 "unowned"：按"无 Win32 owner 的可见顶层窗口"解释；如复审另有定义，复审时修正。
- B3/B7 后台标签前提：两条启动 URL 仅以允许的数值 query 变体区分；须由上报确认恰有 2 个顶层 fixture 实例（两个变体编号各 1 个，一可见、一隐藏；iframe 按标志排除）；非 fixture 标签不可观测，不作“仅 2 个标签”的声明；不能确认则该子场景 PENDING/NO-GO，不记 PASS，也不使用禁读属性或控制模式查验。
- B1 "不在启动调用之前断言宿主"：按"PMv2 配置/验证调用必须先于任何自有几何/UIA 调用"的顺序约束解释。
- B7 最小化决定：仅以自有窗口 IsIconic=true 判定，不保留未定义的替代信号。
- B7 单位决定：尺寸参照必须先将固定 CSS REF 对乘 DPR 并 round，再与 UIA 物理尺寸比较；不逐场景换 REF 对。
- B7 原点决定：自有窗口 DWM 扩展框左上角为相对原点，不是屏幕原点；WGC 映射仍待阶段 2。
- B7 白名单决定：自身 ControlType、BoundingRectangle、IsOffscreen 显式纳入；不扩大到 Name/Value/AutomationId 或控制模式。
- B7 生命周期决定：恢复基线为每轮最小化前稳定样本；关闭须自然正常退出，强制清理不充当通过；后台标签前提不可降为无判定的观察项。

## 17. 文档来源（研究，不是本机运行证据）

- https://developer.chrome.com/blog/windows-uia-support-update （2025-08-14；Chrome 138 默认支持公告）
- https://chromium.googlesource.com/chromium/src.git/+/refs/heads/main/docs/accessibility/browser/uiautomation.md （旧/开发表述不可代替实际 provider 验证）
- https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-automation-element-propids
- https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-screenscaling
- https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-eventsforclients
- https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-threading
- https://learn.microsoft.com/en-us/windows/apps/develop/media-authoring-processing/screen-capture
