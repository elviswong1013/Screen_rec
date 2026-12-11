# 008-A 固定画布修正：规格审查记录

日期：2026-11-13
当前状态（2026-11-18）：SDD rev2 正式/用户批准，局部 Green 10/10；acceptor 总裁决 REJECTED（完整验收 BLOCKED），未发现局部源码/测试缺陷，未标 Implemented。007 继续冻结，008-B 未实现。

## 1. 范围与用户授权

- 用户报告窗口内容过小、黑边过多及浏览器工具栏被录入。用户确认网页 viewport、启动尺寸固定、移动跟随、尺寸/布局变化停止保留。
- 用户选择“批准，先处理黑边（推荐）”，批准 PRD 008 AC-1..8、先 A 后 B；当前 A 仅修正 CanvasConverter 比例及背景，不实施网页裁剪。
- 008 与暂停的 007 不同任务，不改变 007 的 reviewer 恢复阻断或授权。生产 root C57、007 测试 87FA 保持。

## 2. 文档与正式审查

- 主文档执行者配额受限，未写文件；备用执行者仅起草 `specs/008-canvas-fit-correction.md`。
- fresh 008 reviewer `ses_e2c655accffeLFdZc4YClRBaEM` 首轮 NEEDS REVISION：最终验收边界、缓冲 insufficient-length 真实行为、极小画布/上下边距测试、同文件 Red/Green 冻结写域。
- 同一作者集中修订为 rev2，196 行，SHA256 `63CB2DF5A726A448B42E2903C3483E99561758CBC1A4EECE6DB39CB49CA0C0A3`。父会话完整读回。
- 同一 reviewer 完整读回并独立复算哈希后返回 **APPROVED**，四项全部关闭、无剩余必改：SDD 158–181/196、30/88、131–143、100–103/172–175。
- 算法/u64 界证明、像素期望、复用 rebuilt 清背景、唯一生产写域 `canvas.rs` 获技术认可；本裁决不是编译、测试或录制证据。

## 3. 初次复审时未决问题与边界（后续批准见 §5）

- Q-1 必须用户明确接受：所有非限制轴投影 <2px（包括极小画布）保留既有最小 2px，允许该轴比例偏差；常规投影仅有不到 2px 的取偶误差。例如 `100000×2→1920×1080` 的短边投影 0.0384px 最终为 2px；`3×2→2×2` 也适用。
- PRD 澄清须在人类接受后同步，不能把技术 APPROVED 当人类许可。
- 既有真实 resize、全仓测试及相关成品媒体证据未建立；有阻断则 BLOCKED/未验收，不标 Implemented，不在 008 修 007。
- watchdog 首次 WARN 原因为 SDD 当时尚未落盘（主作者额度阻断，非技术方案失败）；下一门须核对实际 rev2 及正式裁决，不能自动解除。
- 无 UI 变更、无新增依赖或 feature、无窗口操作/真实录制、无格式化/构建/测试/安装/提交。008-B 后续另行技术方案。

## 4. Watchdog 文档一致性核对

- Watchdog 已确认实际 rev2 与正式 APPROVED，关闭此前 artifact 缺失 WARN；另发现 SDD 元数据仍写 re-review pending，返回仅 bookkeeping 的 WARN。
- 父会话按要求仅更新版本/approval/review status 与 Q-2 的审核状态，保留 Draft 和 Q-1 未决，不改 REQ/算法/测试/范围或 PRD AC。下一门为用户对完整 SDD 与所有投影 <2px 场景 min2 例外的明确批准；此前无 TDD。

## 5. 用户 SDD/Q-1 批准及同步

- 用户精确选择 **“批准SDD及2像素例外（推荐）”**；问题明确覆盖 REQ-1..8、四组测试/冻结规则、所有投影 <2px 的情况（极端比例和极小画布）。不授权真实录制、安装、依赖、007 修改。
- 同步前 SDD/PRD/canvas 已归档 `screenrec-008-a-approved-20261113`，approval.json 含答复、范围和哈希；生产源仍为 `F02BC60D5BE2C703BCC63305197475D087EFD27DBD7C75242707FCBDAC906A2B`。
- PRD v2 AC-1 仅加入已批准 min2 澄清；SDD Status Approved，Q-1 已解决；REQ/算法/四组测试和冻结边界不变。下一检查点由同一 watchdog 复核状态一致性及批准，然后才派 Red。

## 6. Red 启动门

- 同一 watchdog 复核实际 SDD/PRD/审查记录后返回 **GO，仅 Red 追加与 focused 验证**；metadata WARN 关闭，不开放 Green/全 workspace/真实录制。
- 因原 test-writer/primary executor 已知配额受限，按 008 通用回退约定启用 fresh executor-backup Red-only 会话 `ses_e2c37baeaffeVoAbiPPbk8r6DJ`；该作者不能承担 Green。
- 唯一源码写域为 `canvas.rs` 末尾四个 `#[test]` 及 helpers；原生产前缀 F02BC60D…06A2B 冻结，测试格式化在后缀冻结前完成；聚焦运行 `cargo test -p sr-capture`，日志/哈希放 approved Temp。父会话核对源码、UTF-8 日志、exit 和冻结哈希后再交 watchdog Green 门。
- 当前 Red 交付待返回，不提前宣称已正确失败或通过。

## 7. Red 交付与重启后父会话核对（2026-11-18）

- Red 作者 `ses_e2c37baeaffeVoAbiPPbk8r6DJ` 已终态返回；服务器重启后，从该终态继续，不重复测试编写或执行。
- 父会话完整读回当前 `canvas.rs` 477 行、实际 UTF-8 diff 324 行、test2 stdout/stderr、exit 与 freeze manifest。生产前缀 7258B 独立复算仍为 F02BC60D…06A2B，与批准归档逐字节相同；测试后缀 12075B 为 `4BD7702574D4C3A365C7B09A7D122A2D0E147245FE21B0E74687FFFAD6D34FFA`；完整源 `4E1C4926B933826EC46C032944BB537777DF1C248983D87B2517A33050AF5BA9`。diff 为 316 行纯追加、0 删除，四个测试、无 ignore；007 root C57 / test87FA 未变。
- 权威执行记录为 `screenrec-008-a-red-20261113/test2.{stdout,stderr}.log` 与 `test2.exit.txt`：`cargo test -p sr-capture -- --nocapture` exit 101，5 个原 region 测试通过、4 个新测试行为断言失败。pacer_cfr 因 lib 失败尚未执行，不计通过。
- 几何测试明确揭示应铺满位置仍黑；margin 测试 full→B 在本来正确的 960×720 fit 外残留旧白像素；zero 恢复残留绿色边缘；same-geometry 的 800×600 未按期望覆盖内容。失败均为具体像素断言，不是编译/依赖错误；11 行矩阵及上下边距案例符合批准 SDD，部分后续分支因首次断言失败尚未执行，需 Green 验证。
- Red 第一轮因 Start-Process wrapper 未返回 exit，作者在冻结前仅移除未用 helper 参数警告并改 native 重定向取得第二轮权威结果；未弱化断言。父会话未重复这两次执行。当前接纳 Red 的源码/失败证据，冻结测试后缀；尚未授权或执行 Green。
- 当前主机日期已为 2026-11-18；旧目录日期代表任务/产物位置，不代表把旧日期用作新执行时间。下一门仍为同一 watchdog 的重启恢复及 Red→Green 检查点。

## 8. 008 watchdog 重启恢复授权（2026-11-18）

- 原 watchdog `ses_e4b1e98c9ffeExjc1a54xICxmh` 的状态查询从历史确认 completed，但显式续接无法解析 sessionID，task_revive 也因 host session-status capability unavailable 无法确认；无新会话被隐式创建，Green 未开始。
- 用户明确选择 **“授权新008复核（推荐）”**：允许新建仅负责 008-A 的只读 watchdog，复用已完成 Red 证据，不重跑 Red、不改 007、不放宽验收。该授权不替换暂停的 007 原审核员。

## 9. Green 启动门（2026-11-18）

- 新 watchdog `ses_e1570b324ffewkBeNG0xJ7FAOa` 独立核对实际源、HEAD/批准归档、四测试/日志及受保护 007 哈希后返回 **GO，一次有界 Green**；不重复 Red、不改冻结测试、不扩大范围。
- fresh executor `ses_e1568a2e7ffe91IEPfCDHarvfn` 仅获 `canvas.rs` 生产前缀写权（前缀长度可变化，末尾 12075B 测试后缀 SHA4BD770… 仍必须相同），执行整数 fit 与 rebuilt 时背景清理。仅一次聚焦 `cargo test -p sr-capture` 及 scoped rustfmt check；失败即回 watchdog，不自动二次修补。
- Green 未返回前，不提前宣称通过；全工作区、真实 resize/媒体与完整验收仍在后续门，007 冻结不变。

## 10. Green 返回与父会话汇合（2026-11-18）

- 一次 Green 聚焦命令 exit 0，实际 lib 9 + pacer_cfr 1 = 10 passed，四个冻结 canvas 测试均通过。父会话读回生产前缀、累计 diff 372 行、原始日志/exit；独立复算完整源 SHA244217…D4C5F8 与测试后缀 12075B SHA4BD770… 一致，007 C57/87FA 未变。
- 当前局部结果及 REQ 映射见 `docs/milestones/008-tdd-a-green.md`，SDD 不标 Implemented。
- 父会话一次全仓格式检查实际 exit 1，99 个格式差异标题位于未改动的 007 root/B3 与既有 region_video WIP，并有 mod b3_tests 解析错误；不越权格式化它们。
- `cargo test --workspace` 未执行：会编译暂停中的 007（workspace Cargo.toml:12、src-tauri/src/lib.rs:24–25），与原编译门限制相关；真实 resize/L2 也未获当前运行授权。两项均记 BLOCKED/未验证，而非捏造本候选编译失败或测试通过。
- 下一步同一新 008 watchdog 复核 Green 收敛和权限冲突，再交 acceptor 作有边界的独立验收；不以局部 Green 豁免完整验收。

## 11. Green 后 / acceptor 前复核（2026-11-18）

- 新 008 watchdog 同一会话 `ses_e1570b324ffewkBeNG0xJ7FAOa` 返回 **GO，仅只读 acceptor 门**：首轮 Green 收敛，源/冻结/10 个聚焦测试证据有效；无第二次 Green，无范围漂移。
- 独立核实实际生产前缀 167 行 / 7789B；父会话 read 的 190 行含测试模块开头，不是“190 行生产代码”。生产是两个逻辑变更，累计 diff 的文本 hunk 数不作为功能变更数。
- 全仓格式检查的 99 条标题仅涉 3 个既有 WIP 路径、0 canvas 提及；007 C57/87FA 及 region.rs 未变。full workspace 未执行/007 编译门关闭，真实 L2 未授权。完整 008-A 为 BLOCKED/NOT PASS，不作全局豁免。
- acceptor 只读独立核对源/哈希/现有日志，可给 converter 技术范围结论，但必须明确整体未满足全部检查；不重跑已有效的 10-pass 测试，不编译 workspace/007，不跑应用或更改文件。

## 12. 独立验收结论（2026-11-18）

- acceptor `ses_e153987e8ffeXJo2Bxk7ZcJYlW` 实际核对 PRD/SDD/全量差异/当前源码及冻结后缀，复用哈希匹配的原始执行证据，不重跑测试或运行应用。
- **总裁决 REJECTED（完整验收 BLOCKED）**；CanvasConverter 技术范围通过，未发现需修改的源码/测试缺陷。REQ-1..8 映射、冻结、10 passed 日志及受保护 007 哈希获独立确认。
- 未满足项：全工作区测试因 007 编译门未执行；必需真实 resize L2 未获授权/未执行；全仓格式检查 exit 1，涉及未改动的 WIP 与 b3_tests 解析错误。不得用局部 Green 豁免、不得修改 007 来取绿。
- 成品像素/边距未验证，用户截图全部黑边根因未完整证明；浏览器工具栏排除仍属 008-B、未实现。保持 SDD Approved/局部 Green，不标 Implemented，不发布或安装。
- 没有新的源码缺陷或失败修复循环，不调度重复修复/复跑；继续检查需相应权限，或在 A 保持受阻时另行推进 B 的技术方案。
