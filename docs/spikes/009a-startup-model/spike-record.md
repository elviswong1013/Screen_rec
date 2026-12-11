# 009A 启动契约模型：执行记录

Created: 2026-11-25  
配套：`009a-startup-model-spike-plan.md`（已批准方案）、`check-ledger.md`（检查账）、`expected/*.json`（机器可读期望）、`baseline-manifest.json`（基线哈希）。

证据标注：**观察到** = 实际命令及结果；**文档记载** = 注明来源；**推断** = 代码推理。

## 1. 基线（观察到）

- HEAD `5eb6338d385ab2c310f9b9d395e817351a1b1785`；开始时 `git status --porcelain` 90 行（36 个已修改条目、54 个未跟踪条目）。
- 初始清单逐文件固定 47 项。补录后 `baseline-manifest.json` 有 61 项，另有排除本 spike 的 621 个 git 可见文件的工作树摘要。后补摘要只能证明从补录截面起的一致性。

| 文件 | 字节 | SHA-256 前 16 位 |
|---|---|---|
| `docs/prd/009-source-aspect-and-region-cancel.md` | 15523 | 2AD473DD3960B71F |
| `docs/design/009-source-aspect-and-region-cancel.md` | 28508 | 9A2B2570B371CCCD |
| `specs/009-source-aspect-and-region-cancel.md` | 164222 | 31A79A4BF3FA13C2 |
| `docs/reviews/009-contract-migration-proposal-2026-11-20.md` | 64373 | 9BD8156D4E947C9B |
| `specs/009a-source-aspect-output.md`（SDD v4） | 93181 | CC3C95BCE3655E8E |
| `docs/reviews/009a-milestone-a-contract-migration-proposal-2026-11-24.md` | 59680 | 45CCC52DF15BF632 |
| `docs/reviews/009a-startup-contract-convergence-2026-11-24.md`（契约模型 v1） | 25122 | D9568813AE56EA73 |
| `specs/001-screen-recorder.md` | 39845 | 2E1100D8AF5AB586 |
| `crates/sr-pipeline/src/route.rs` | 179865 | 12BF3306101D3996 |
| `crates/sr-pipeline/src/sidecar.rs` | 30305 | 6513D43267F9CCDA |
| `crates/sr-capture/src/wgc.rs` | 15345 | 00A0F93A46FA0118 |
| `src-tauri/src/commands.rs` | 127819 | 0BD18171856E5A97 |

完整哈希以 `baseline-manifest.json` 为准。前 7 个文件与此前登记的冻结哈希一致。

## 2. 执行日志

### 步骤 1：方案落地与基线（观察到）

- 已批准方案由 harness 保存件逐字节复制为 `009a-startup-model-spike-plan.md`（复制后哈希相同，11222 字节，153 行）。
- `baseline-manifest.json` 由 PowerShell `Get-FileHash` 生成。

### 步骤 1 附带：MAP 来源事实（观察到，只读）

写检查账时对 `route.rs` 做了完整提取，得到以下与既有认知不同或更精确的事实：

1. **提及数是 56，不是方案里初扫的约 36**。生产段（第 3199 行 `#[cfg(test)]` 之前）`RouteError::<变体>` 共 56 处：构造 53、匹配模式 3。初扫只命中了 `Err(` 同行的构造。
2. **Start 与路级通知有两条出站路径**：`commands.rs:970` 把 `RouteError` 的 Display (`route.rs:206-210`) 脱敏后返回；`commands.rs:695-697` 的 `mark_failed` 才调用 `:1611-1625` 的路级错误码表。`:2261-2262` 断言的是后者。旧布尔探测把多个成因合并；并非其中每次 `false` 都是新契约的 EXACT 拒参。
3. **`start_routes` 的回滚路径今天会用清理错误覆盖原始终局**：`route.rs:818-824` 在 `abort_started_routes` 失败时返回 `FinalizeFailed`，把原始启动失败拼进 detail。这与 DR-4"清理错误不覆盖已定结果"相反，已列入 MAP 清单第 820 行（`change:true`）。
4. **007 阻断文件按变体名匹配**：`src-tauri/tests/region_border_windows.rs:583` 是 `Err(e @ RouteError::EncoderUnavailable)`。迁移提案 `:365` 规定该文件禁止 009A 触碰、只报告。变体改名会让它无法编译（推断；未编译）。
5. **独立码表**：`crates/sr-core/src/error.rs:19,46` 有另一份 `E_ENCODER_UNAVAILABLE` 定义（sr-core 的 `Error`）。迁移提案未提及该文件。
6. 三个完整旧记号在 spike 前的 git 可见树中命中 29 个文件；另有一个被忽略的生成日志。v1 清单漏记 R9 `:526` 和 V4 `:462`，两处均为选择不可用的兼容别名。25 行表是几何/负载 fixture 清单；文件出现在表中不代表该文件的旧变体匹配已迁移。

### 步骤 2：检查账 v1（观察到）

- `check-ledger.md` 与 `expected/` 六个 JSON 已写成。自检脚本（仓库外临时文件）结果：
  - 仲裁器 79 个条目（77 个普通，2 个模板各展开 3 和 13 次），展开后 93 个场景；未展开 279 步，展开后 293 步。顺序矩阵 9 对，穷举族 5 个。
  - UI 脚本场景 13 个，穷举字母表 13 个事件、长度 ≤ 4。
  - ENC 真值表 24 组合 × 4 阶段设置，16 个脚本场景。
  - 准入真值表 144 组合，10 个具名场景。
  - 供数 12 个场景，6 个集成回放。
  - MAP 56 处：`A-migrate` 3、`A-keep` 27、`rollback` 8、`runtime` 8、`audio-only` 10；其中 `change:true` 8 处（820、862、881、893、902、2000、2004、2019）。
- 34 个括号修复见 `raw/ledger-brace-repair.txt`。六份 JSON 可解析；外部校验器仍以 1 退出，独立复核发现语义矛盾。先前“通过自洽校验”的结论撤回。
- 检查账中依据重读契约模型修正的两处记忆偏差：D 阶段线程创建失败**带当前路下标**（不是无下标）；托盘登记后区域解析失败**带当前路下标**。

### 步骤 2：复核门及命令偏差

- v1 独立复核：NEEDS REVISION（L-01…L-12）；过程监测：WARN。两者都未授权进入模型实现。
- 执行边界偏差：在临时目录运行了 `validate-ledger.mjs`、`repair-ledger-braces.mjs`、`make-manifest.mjs`、`brace-diff.mjs`；其中 `make-manifest` 通过 `child_process` 读取 git。复核会话也使用了 `node -e`。这些都不在方案 §2 的单一 Node 命令内，不计作验收。仓库外的 `gen-arbiter.mjs` 草稿不执行。后续文件核对用 PowerShell/git；唯一可运行的 Node 命令仍是获批的检查入口，且须在检查账复核之后。

### v2 送复查清单（响应位置用稳定规则/检查 ID；不是通过证明）

| 首轮发现 | 修改位置 | 复核员要能看到的区别 |
|---|---|---|
| L-01 仲裁分支 | 账 R2/R15；arbiter:RETURN-AT-DEADLINE、MX5、MX7、MX8 | 同登记先写期限；取消可扫描、返回可读取，迟到事实不改首因 |
| L-02 D 初态与时轴 | 账 §2.1/§6.1；M6、S1、S2b、S6 | 未就绪 D 没有 T0；旧帧 8.9<9；整数槽 6；连接完成不能冒充供数 |
| L-03 提交后失效 | R14、POST1、MX3a/b、SCAN-MIXED | 同一 Closed 登记在提交前整批失败，提交后只停当前路；异比例走 NAT-04 |
| L-04 回执归属 | U3–U6、U-S4、U-LATE、U-SAME | 成功清实例交集；旧按行回执不贴行；无关响应不清当前忙碌 |
| L-05 OWN | X14、OWN-RETURN-CLEAN/PENDING、I6 | 比较模型发出的 stop/observe 和外物；同一清理错误下两种释放证明给不同 pending |
| L-06 C/D 期限 | R3、PH05-VIDEO、PH04-TOTAL、ENC-WAIT/GLOBAL | 视频连接也到期，C 总期限跨候选；清理证实晚于期限不启动下一候选 |
| L-07 F3 可达性 | F3 前缀、I7set、BATCH-DISTINCT | 就绪前缀后能到 6；局部应为 [1] 而批必须为 [1,2]；oracle 不按模型 source 分流 |
| L-08 准入 | admission:domain、entryCases、AD-9 | 已有校验与准入分层；托盘解析在登记后，桌面/核心拒绝码有别 |
| L-09 MAP 语义 | map:inventory、R16、OPEN-D | A-payload 区分码与新增下标；旧 bool 按 typed 成因拆分；清理报错不等于 pending |
| L-10 引用面 | map:crossCheck、执行记录 §2 | 29 文件/48 次记号；Start 与路级映射分列；fixture 表第 22/23 行路径可解析 |
| L-11 越权定码 | enc:domain/gateCases、OPEN-D、Q1-POS/ZERO | 不可达合成输入只属夹具；3 个新站点只有下标有依据；缺失回退 0 的结论依赖 T0 |
| L-12 编号与预算 | 账 §4–6、各 JSON 具名数组 | 9 对矩阵各自保留；按父前缀展开并计每次登记，F1 为 444440 非空前缀 |

上一轮临时目录的五份 `.mjs` 和两份扫描 `.ps1` 已保留原字节、改名为 `.evidence.txt`；本次修订使用 patch 和 PowerShell，未调用这些工具，也未创建模型目录。`gen-arbiter.mjs.evidence.txt` 的 SHA-256 为 `0C8451C50E1199C200C2E45E5F3E9C6A9A2ECD409222BBAD2E36B10607B610A5`。这是草稿的身份记录，不是对历史进程执行情况的反向证明。

## 3. 待办与状态

- [ ] 检查账独立复核
- [ ] 静态门 + 驱动 + 报告骨架；空模型两次运行报告哈希一致
- [ ] 仲裁器 + 穷举族 + 不变量
- [ ] 供数 / UI / ENC / MAP
- [ ] 汇总报告
- [ ] 报告与检查账对应的独立复核

### v2 review candidate (SHA-256)

```text
check-ledger.md E4C8AEBCAEA5BB1758B3C8D29A3247F6AB7544E863CD9BB82358A7D24031C46C
admission.json 34F9ADABD199A9C7CD2DE2D6050E669B2B77F9CF19A22504516AFB4CD517159B
arbiter.json D54FAB1A0BDFE6239BD9BE6801B47C568C7AA9F9ED85ABED54FA3D6CB5452026
enc.json 265691F134709B2E90E26D0546A8EE2667A87891F125AEB8D7B5FB7A1C048BB7
map.json 0601D7B1FE0940FE1D544AE48A3EF2403C26AF08BE931392E8116EB03B5B28F0
supply.json 79B6191832850AF9CF7B68528137BB9FBB0A4550C14E9596D8249EECE60CDC1B
ui.json EA342ACB87B6F0BF6BCDCC3BC1B0BEEB0E86A0D98D1752C1CD9BE4A75572DB5E
```

### v2 独立语义复核：NEEDS REVISION；停止于步骤 2

过程复查复现七个冻结哈希和 621 文件树摘要。语义复核的反例为静态推导，未执行模型。按批准方案 §9，同类失败第二次出现，保留上述七个冻结件，不进入模型实现。

| 复发项 | 能区分两种结果的最小输入 | 缺少的可观察事实 |
|---|---|---|
| L-02 供数对照 | SI-6：`t0@10 → connstart(a0)@10 → tick@15` | 回放没有传主协议/对照模式，无法区分拒绝提前连接与 PH-05 到期 |
| L-04 UI 回执 | 调用 2 正忙，收到 `{ok:true}` | 旧调用 1 与当前调用 2 的回执输入相同，前者应保忙、后者应结束 |
| L-05 资源回收 | 发起获取 → 批失败 → 已知资源全释放 → 获取迟到完成 | 无法区分新获取与在途获取的完成；驱动选择 2s 返回也不能证明 PH-06 上限 |
| L-06 编码器探测 | Auto 候选 a 非零退出 → tick → 期限上证实清理 | `probe` 输入没有时钟或清理证实，无法检查候选 b 未启动 |

新增冲突 PH04-TOTAL：进 C 在 1s，首个探针在 2s，49s 的 tick 是否到 48s 总限取决于预检起点；期望中的 `ph04Total` 也不在公共 `source` 枚举。归档未改变这条期望。16 个 itests 中实际 V=23、R=1，共 24 处；冻结账少算一处，不是 MAP 漏文件。

本次验收：AC-1 名义追溯齐、有效覆盖未全；AC-9 未通过。AC-2…8 未执行模型验收。AC-10 的既有工作树摘要匹配；历史越界命令仍单独记录。模型目录未创建；STOP 后如需重启，须另行授权。

### 重启后的裁决：v4 三项观测协议通过静态语义复核

用户批准重启后，v3 复核仍因 MODE、RETURN、MEDIA-WRITES 的观察点不足而 STOP；用户随后明确批准修订这三项。v4 冻结件、只读过程复核与独立语义复核的摘要如下。此处不改变 v2 冻结账。

| 冻结件 | SHA-256 |
|---|---|
| `check-ledger-v4.md` | `1BAA9C174C74AA5F18E47F4FBCFF1F33488F5201FD745979F02A637FB8B5CE24` |
| `expected-v4/observations.json` | `14EC6CB4F0C41B3A55DDF069C61DCFFAA48733237D4C377E43E9F80A7424FB00` |

过程复核 GO；独立语义复核 GO，仅限 v4 六条轨迹及其三项判据。MODE 正例能拒绝从不主动请求 a0 的协调器；RETURN-LATE 在 12000ms 先读通道、12001ms 才给证明，能拒绝事后补发；MEDIA-TRIM 期望目标样本 `[4800,4848)` 的值为 49…96，能拒绝错取包头且接受内容相同的分块写。v3 的 UI-VAL、UI-START、OWN、ENC、PH04 保持原冻结解释。

非阻断覆盖边界：MEDIA 未在 `audioConnected` 和 `audioActivated` 之间采样内容；MODE 未覆盖 H6 在 16000ms 发请求后无人连接直到 21000ms 的期限。本次没有运行模型，未验收真实调度、内容同步或整个 spike。AC-10 的 621 文件全树摘要在不同审计中结果不一致，当前为**未验证**（更正上段 v2 当时的判断）。

### 六条轨迹已执行，三项负对照通过

独立执行者提交 `tools/spikes/009a-startup-model/model.mjs` 与 `check.mjs`。父会话复核后修正三个实现边界：种子永不写媒体、终局后不得新发起获取、某步失败后不得继续送输入。正确实现的 `model.mjs` 为 340 行，`check.mjs` 为 123 行。

| 检查 | 实际结果 |
|---|---|
| 六条 v4 轨迹 | 全部 PASS，退出码 0 |
| 负对照 1：不主动请求 a0 | MODE-H6 在 fresh 步失败，期望请求非空、实际为空；退出码 1 |
| 负对照 2：截止时不返回 | RETURN-LATE 在 12000ms 步失败，期望已有回执、实际为空；因首错停步，未再送释放证明；退出码 1 |
| 负对照 3：错取包头 48 样本 | MEDIA-TRIM 失败，实际 `rampFrom:1`，期望 `rampFrom:49`；退出码 1 |
| 恢复正确实现 | 文件哈希恢复为 `3255167645FDB38EA1B4C9630A89B2FA7D21536226F52310D4FD484BB0B853E8`；再次六条全绿 |
| 确定性 | 最终连续两次运行均退出 0，`raw/report.json` SHA-256 均为 `35967E41101135342FE8656C00FBB3DD436C4005B123F7DDBE287F5B054902D2` |
| 冻结与基线 | v4 两件哈希不变；61 个具名基线文件 0 漂移 |

负对照的逐步输出保存在 `raw/negative-controls.txt`。本阶段只覆盖批准的三项判据；真实调度、内容同步、完整启动组合路径、编译/CDP 和 AC-10 全树摘要仍未验证。

### 首轮验收的阻断与修复

独立验收员首轮 **REJECTED**：此前请求/返回/媒体日志由模型自己维护，不满足接收端独立观测。已按 v4 协议重构，而非修改期望：

- 模型只调用检查器注入的 `onAudioRequest` / `onMediaWrite` / `onReturn` / `onStop`；不再保存或归并验收日志。
- 检查器用当前输入时刻记录返回，模型不能传入或补写返回时间。
- 检查器从原始 `[轨,目标位置,值]` 独立检测重复/空洞并展开实际内容；分块边界不参与比较。
- 修复后 `model.mjs` 285 行、`check.mjs` 123 → 233 行；正确模型 SHA-256 为 `5546CC9331103D6F736F046070FB9666F1812567CD30817AAA1E5B0DF386AEE4`。
- 三项负对照在接收器版上重跑，仍以目标分歧失败并退出 1；NC1 同时使两个 MEDIA 用例失败（都属于“未主动请求”这一错误）。恢复后六条全绿，两次 `raw/report.json` SHA-256 均为 `35967E41101135342FE8656C00FBB3DD436C4005B123F7DDBE287F5B054902D2`。
- 终局后 `begin` 拒绝只有静态实现，v4 六例没有该输入，不计为执行覆盖。

### 本阶段独立终验：ACCEPTED

验收员独立运行两次 `node tools/spikes/009a-startup-model/check.mjs`，六条均 PASS、退出码 0，报告逐字节一致。`check.mjs` SHA-256 为 `AC41B579A58EB678210136C3FB1EF683ED2680CD97954AFEC95ADBB006FE9F9A`；`model.mjs` 与报告哈希同上节。

结论仅覆盖六条 v4 轨迹及三项负对照证据，不代表整个 spike 或产品验收通过。真实调度、内容同步、完整产品测试、编译/CDP 和 AC-10 的 621 文件树摘要仍未验证。未提交。

### v5 组合轨迹：三次复核未通过，停止

按用户“按照建议推进”的授权，新增 `check-ledger-v5.md` 与 `expected-v5/combinations.json` 两条组合轨迹，尝试把供数、取消/失败、在途资源完成和释放返回串起来。v4 的模型与冻结件未因此改变。

三次独立语义复核依次为：
1. 迟到包与已写区间重合，且采样不足、在途资源含义不明。
2. 首次返回时刻被错写为 10202ms，与 pipe 在 10203ms 才释放矛盾；同时要求补充准入和 held/pending 采样。
3. 修订后仍有 `releaseProof("dir")` 步的 `held=["dir","pipe"]`，应为 `["pipe"]`。

watchdog 在第二次失败后仅允许一次有界修订，并明确第三次仍失败即 STOP。现已触及该条件，**v5 停止**，不再修改组合期望或实现组合模型。最终候选文件哈希：
- `check-ledger-v5.md` = `B7D544BE7934FEC096747048A4D0D66060C95936F75AFA65F612D3C9AA48261A`
- `expected-v5/combinations.json` = `F6CD5C5B250C48D76F14E6AAA73B81B1DA4E35F11A9A57F2A0F4C3DEE07DB2A0`

v4 的 ACCEPTED 结论不受影响；v5 没有任何执行验收结果。

### v6 单条取消组合轨迹：语义通过并已执行

用户再次按建议推进后，改为只设计一条取消组合轨迹，不再同时维护两份长状态表。`check-ledger-v6.md` 与 `expected-v6/cancel.json` 经独立语义复核 **GO**；冻结哈希分别为 `38E950349523932846E32838463963704EF4F3EB05CBB1E2C1F13E4A3FF0F09D`、`617F69563875A2CEA765AEC2F8F077F6E616B76291817406700582CDA5FD9EDD`。

实现只增加 `cancel`、终局后 packet 守卫、held/pending 快照及独立报告入口。最终 `model.mjs` 305 行（SHA-256 `BB45677F399E380294174608E86F7515639E9B3E9176787A645CA7C0F4D9C907`），`check.mjs` 234 行（SHA-256 `A9FFE70A4876E6BA123094A809C11777533DF70CFB75454D0961F1735749F540`）。

| 检查 | 实际结果 |
|---|---|
| v4 六条 + COMBO-CANCEL-V6 | 全部 PASS；两次 `raw/report-v6.json` SHA-256 均为 `1063BCC654FDFEC78D1F59FE382B4CB0748DE491443877945BFE87C6DE392585` |
| 负对照 1–3 | 不请求 a0、截止不返回、错取包头，均以目标分歧退出 1 |
| 负对照 4：终局后仍写包 | COMBO-CANCEL-V6 在 LATE@4848 步新增 `[4848,4944)`，退出 1 |
| 负对照 5：dir 证明即返回 | COMBO-CANCEL-V6 在 10202 步提前 free 并返回，期望 held 且无返回，退出 1 |
| v4 证据保留 | `raw/report.json` 仍为 `35967E41101135342FE8656C00FBB3DD436C4005B123F7DDBE287F5B054902D2` |
| 基线 | 61 个具名基线文件 0 漂移 |

新增负对照输出在 `raw/negative-controls-v6.txt`。失败终局路径、提交及提交后运行期仍未实现或验收；AC-10 全树摘要仍未验证。

### v6 独立终验：ACCEPTED

验收员独立运行两次 `node tools/spikes/009a-startup-model/check.mjs`，七条均 PASS、退出码 0，`raw/report-v6.json` 逐字节一致，SHA-256 为 `1063BCC654FDFEC78D1F59FE382B4CB0748DE491443877945BFE87C6DE392585`。组合轨迹 12 步全部通过；`raw/report.json` 保持原哈希。

验收覆盖 v4 六条回归、单条取消组合轨迹及五项负对照证据。PH-05 对 held 资源的停止语义、失败终局组合路径、提交后运行期、真实调度/内容同步、产品全套测试及 AC-10 全树摘要仍未验证。未提交。

### v7 单条失败终局组合轨迹：语义通过并已执行

按既定顺序只新增一条失败终局轨迹。`check-ledger-v7.md` 与 `expected-v7/fail.json` 经独立语义复核 **GO**；冻结哈希分别为 `0C4AFA4805B4FCE8DC167FBEEF4251773357BB1363A8229EAF8BC35D6D42371C`、`63E21CEFE9D92BA9DD26F0177702A6EFE7E400B4DC64AD237231F49DCF5988DE`。

`check.mjs` 仅新增 v7 输入文件和独立 `raw/report-v7.json` 输出；`model.mjs` 未改。v4、v6、v7 共八条全部 PASS，连续两次报告 SHA-256 均为 `165EB023E6792118D0A6BD35B056359794BB6CE3F3AB466E43D29361E46037AD`。v4/v6 原报告哈希不变。

失败专项负对照已执行并保存于 `raw/negative-controls-v7.txt`：
- 失败时不停 held：COMBO-FAIL-V7 在 10105ms 缺少 `stopHeld=[dir]`，退出 1。
- 终局后仍写包：COMBO-CANCEL-V6 与 COMBO-FAIL-V7 均在 LATE@4848 新增 `[4848,4944)`，退出 1。
- dir 证明即提前返回：两条轨迹均在 10202ms 提前 free 并返回，期望 held 且无返回，退出 1。

其余三项既有负对照（不请求 a0、截止不返回、错取包头）继续适用，证据在 `raw/negative-controls-v6.txt`。当前模型已恢复为 `BB45677F399E380294174608E86F7515639E9B3E9176787A645CA7C0F4D9C907`。

### v7 独立终验：ACCEPTED

验收员独立运行两次 `node tools/spikes/009a-startup-model/check.mjs`，八条均 PASS、退出码 0，报告逐字节一致，SHA-256 为 `165EB023E6792118D0A6BD35B056359794BB6CE3F3AB466E43D29361E46037AD`。`check.mjs` 当前哈希为 `472B19398BA794A7612613D20E1C8C1644584222FF7E6D3C55A6DE5BD0DFF544`，`model.mjs` 恢复哈希同上节。

本次终验还独立重算了 **621 文件全树摘要**，与 manifest 原值 `02A24F81A87F07F409663EE9884622E6F63CD7393489C60442213B861B3F098F` 一致。验收员指出普通 PowerShell `Sort-Object` 与规定的 Ordinal 路径排序会产生不同摘要，这可解释此前审计不一致，不能据此断言历史文件曾变化。因此本阶段 AC-10 的具名基线与全树摘要均通过。

范围仍仅限八条 spike 轨迹及负对照证据，不代表完整 spike 或产品验收通过。提交后运行期、真实调度/内容同步、产品全套测试未验证。未提交。

### v8 单条提交轨迹：选项 A 后通过并已执行

v8 首两轮语义复核未通过后，用户选择 watchdog 建议的选项 A（最后一次有界修订）。修订内容：`req` 恢复累计数组形状；`onStartOk` 回调当刻须同时满足 `committed=true`、`admission=free`、启动侧 `held/pending/outstanding` 为空、`routeHeld=["dir"]`、`routePending=["pipe"]`；新增“先回执后释放/移交”负对照。终轮语义复核 **GO**；冻结哈希为 `check-ledger-v8.md` = `ADC89D8A506135FE478C80B31CADEE490FC0E9282AA0556D08F6F818200EB37C`、`expected-v8/commit.json` = `B1272C7B59BA7A9C665470CD0E5D99897A7B3A4755D6D7145216F8D786994801`。

实现后 `model.mjs` 332 行（SHA-256 `0E3DB1F7506C3FA3F854FB7EB3E2092918B6D5559E96C68721E2DD1AE20DF4DA`）、`check.mjs` 277 行（SHA-256 `57C430CC62E8580E9357A5E3BE7A418506CA861DE5AC48D1EB7394AFAF7592A5`）。九条（v4 六条 + v6 + v7 + COMBO-COMMIT-V8）全部 PASS，两次 `raw/report-v8.json` SHA-256 均为 `9119DF92D27B05FCB5E74AFC2A55536DE9F2D2828B9AF94504E3CA3C1DA20838`；v4/v6/v7 报告哈希不变。

三项提交负对照已执行并保存于 `raw/negative-controls-v8.txt`：不发成功回执、提交后丢弃资源、先回执后释放/移交，均在 commit 步以目标分歧退出 1。模型已恢复为上列正确哈希；61 个具名基线文件 0 漂移。

### v8 独立终验：ACCEPTED

验收员独立运行两次 `node tools/spikes/009a-startup-model/check.mjs`，九条均 PASS、退出码 0，`raw/report-v8.json` 逐字节一致，SHA-256 为 `9119DF92D27B05FCB5E74AFC2A55536DE9F2D2828B9AF94504E3CA3C1DA20838`。`model.mjs` 与 `check.mjs` 哈希与上节一致；v4/v6/v7 报告未覆盖；61 个具名基线文件零漂移；HEAD 未变。

范围仍仅限九条轨迹及三项提交负对照证据。未就绪提交、提交后停止/发布、真实调度/内容同步、产品全套测试未验证；未提交。

### v9 提交后停止与发布轨迹：两轮语义复核后通过并已执行

`check-ledger-v9.md` 与 `expected-v9/stop-publish.json` 前两轮语义复核未通过：第一轮指出 v8 前缀与 v9 期望共用导致轨迹边界不独立；第二轮要求在 v9 前缀后加入 `publish`、`stopAll`、`finalize` 的具体输入，并引入 `published`、`requested`、`publishedMedia`、`slot` 四个观测字段。第三轮修订后语义复核与过程复核均为 **GO**。冻结哈希：`check-ledger-v9.md` = `735773415FD7D82A708DBAC5944A7790F80DD975817EFAF232823BCE0807344C`，`expected-v9/stop-publish.json` = `9C50CCE7182DBF9B032CAE372FAC3C987505236195CAF3BFAD9EE8D877AD8690`。

实现只新增提交后的三个输入：`publish`、`stopAll`、`finalize`。`model.mjs` 为 `369` 行（SHA-256 `8A1B9E97597641988512EDCBC067150AB5B12AE8663A7B3EDC16B49FC553C836`），`check.mjs` 为 `296` 行（SHA-256 `6396B57E36110FA39E2D3EBF16E83D46B97E875B151D0BA32A4C44526C02B289`）。`check.mjs` 现在读五份期望（v4/v6/v7/v8/v9）并写 `raw/report-v9.json`；模型新增 `slot` 与 `publishedMedia` 状态。首轮终验发现的接收器直接保存 `routeIds` 引用问题已修复：`onPublish` 与 `onStopScan` 现按数组复制记录。十条（v4 六条 + v6 + v7 + v8 + COMBO-STOP-PUBLISH-V9）全部 PASS，连续两次 `raw/report-v9.json` SHA-256 均为 `D31A95B4C22EDD0A153F17C692908B2EBA705800EA85F5B5313FC94BAE748FD0`；v4/v6/v7/v8 原报告哈希不变。61 个具名基线文件 0 漂移。

三条 v9 负对照已执行并保存于 `raw/negative-controls-v9.txt`：

- 停止后发布仍报 recording：step 10 期望 `stopping`、实际 `recording`，退出 1。
- 重复 finalize 重复计数：step 13 期望 `publishedMedia=1`、实际 `2`，退出 1。
- 第二次 stopAll 仍扫描 r0：step 11 期望空集、实际 `["r0"]`，退出 1。

正确实现随后恢复，十条全绿；报告两次运行逐字节一致。范围仍仅限十条轨迹及负对照证据；提交后的多路停止、真实调度、内容同步、产品全套测试未验证。未提交。

### v9 独立复验（接收器复制修复专项）：ACCEPTED

- `check.mjs:113–117` 两个接收器均先以 `[...routeIds]` 复制数组再记录，满足 `check-ledger-v9.md:20`；对原数组的事后修改不再影响历史日志。
- 两次运行 `node tools/spikes/009a-startup-model/check.mjs`：各 **10 条 PASS，退出码 0**，报告逐字节一致。
- `check.mjs` 哈希实测为 `6396B57E36110FA39E2D3EBF16E83D46B97E875B151D0BA32A4C44526C02B289`；`model.mjs` 哈希与上文一致。
- 报告 SHA-256 保持 `D31A95B4C22EDD0A153F17C692908B2EBA705800EA85F5B5313FC94BAE748FD0`。
- 本轮为只读专项复验，未重跑三条负对照；上一轮负对照证据仍然有效，因修复仅涉及接收器复制，不改变模型逻辑。

### v9 过程复查：GO

- 过程复查独立复现：10 条全 PASS、两次输出逐字节相同、三条负对照在当前 checker 上重跑仍为期望/实际分歧退出 1。
- 前 8 步与 v8 逐字段一致；新增 7 步的静态字段相对 v8 第 7 步零漂移。
- 61 个具名基线文件 0 漂移；621 文件全树摘要与冻结值一致。
- 残余观察（不阻断）：提交前 `stopAll` 不回调 `onStopScan`，账本已把该范围排除；`check.mjs` 中 slot 断言是代码内字面量，属账本授权范围，仅靠代码评审保护。

### 阶段 2 追加：接收器复制动态断言（2026-11-26）

阶段 2 在 `check.mjs` 增加 `verifyReceiverCopies()`：调用 `onPublish`/`onStopScan` 后修改调用方数组，断言已记录日志不变；该检查在十条轨迹之前运行并输出 `PASS RECEIVER-COPY`，不写入 `raw/report-v9.json`。模型、期望与十条轨迹未改，报告两次运行仍为 `D31A95B4C22EDD0A153F17C692908B2EBA705800EA85F5B5313FC94BAE748FD0`。

`check.mjs` 现为 `331` 行，SHA-256 `920BE72E717D75DDAEF2E782B5267B7272149F2A6B6E0CA3F364F9DC8003655C`；上节 `296` 行 / `6396B57E…` 指阶段 2 之前的 v9 验收版本。`model.mjs` 仍为 `369` 行 / `8A1B9E…`。该断言只覆盖两个观测接收器，不扩展生产日志或其他数组参数。




