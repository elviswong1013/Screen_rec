# 007 B3 v4 状态更正记录（2026-11-26；实测复核 2026-11-27）

- 性质：**只读状态更正记录**。仅新建本文件；未修改任何测试、生产代码、规格、既有批准文档；未运行 cargo/编译/测试/构建/运行时。
- 触发：父会话核对发现三份现行文档的状态行滞后于 v4 正式复审实际结果（formal review §12.1 已记 APPROVED，而 PRD/SDD/计划正文仍写"待复审/待完成"），且最新人类授权（新周期取代已耗尽周期、oracle 独立审核）尚未落入任何既有文档。按用户指示以本记录更正状态，原文与保护哈希保留不动。
- 证据类别声明：**【实测】**＝本会话实际执行的读取/计算结果；**【历史】**＝既有文档或归档记载，本文不重做其背后的工作；**【父会话记录】**＝父会话转述的最新对话内容，本文无法独立复核；**【未验证】**＝未实际核对，不作断言。

## 1. v4 正式复审已 APPROVED（核心状态更正）

- 【父会话记录】v4 正式复审（PRD v4 + SDD v4 + 实施计划 §12）由只读复审会话 `ses_de4424a81ffeYVfM3s5KnF7jXR` 返回 **APPROVED**，无剩余阻断/必改项。与 formal review §12.1 记载一致；该节同时声明：这是规格/计划正式批准，**不是测试放行**，不开放 Green/生产/运行时，不重置旧 1/1 STOP，下一门仍是 watchdog。
- **滞后状态更正**：现行三份文档状态行——PRD `Review status: v4 质量门/证据边界的正式复审与 watchdog 检查待完成`、SDD `Review status: v4 正式复审/计划复核与 watchdog 下一检查点待完成`、计划头部"仍须同一正式复审/计划复核与 watchdog 下一检查点"——滞后于 §12.1 实际结果。按指示保留原文不改，以本记录为准：**v4 正式复审已 APPROVED；watchdog 下一检查点仍未通过**。formal review §12 标题"（正式复审待返回）"同为历史层积，以 §12.1 正文为准。
- 三份现行文档实际计算 SHA256【实测 2026-11-27，.NET SHA256 全文件字节】：
  - `docs/prd/007-region-recording-controls.md`（7,472 B）＝ `70F3CC4BCCDD050402D57C216AFE649C581D7C264EA56D23CF1B9E6CACCB5F15`
  - `specs/007-region-recording-controls.md`（55,552 B）＝ `CE69895B6DFA9064F972FC3562907A7D26C5CB3DF94D4B3D11A623458D428F4E`
  - `docs/reviews/007-b3-implementation-plan-2026-11-11.md`（36,437 B）＝ `4D3173F3235442CAA0F32081CF5BCA5AEAAC5790610736B2983DB171CB04A076`
  - 三值与 formal review §12.2 v4 同步时父会话重算值完全一致【历史】，即**当前文件与已获正式复审 APPROVED 的 v4 版本字节一致**。
- **旧 pre-sync manifest 不是现行 v4 基线**【实测归档内容】：`%TEMP%\opencode\screenrec-007-b3-v4-approved-20261112-185133\` 当前仅存 `manifest.json`（3,253 B，SHA256 `1224D9B9F1009B3943CF7BDD9ACE56EE701FA8C5D1085123F3325FC3E315DD76`），其文档哈希均为 **v4 同步前（v3）值**（PRD `868DADA8…`、SDD `870A673D…`、计划 `CBE9635D…`、审查记录 `08D5BE20…`），源码哈希为当时值（b3_tests `B94F…`、commands `0BD1…`）。它是同步前快照记录，**不得以其哈希核对现行 v4 文件**。
- **不可复做的历史 diff 不能冒称已完成**【实测归档为空】：`screenrec-b3-minimal-closure-review-20261113`、`screenrec-b3-minimal-closure-baseline-20261113`、`screenrec-b3-five-fixes-review`、`screenrec-b3-three-source-fixes-baseline` 四个归档目录当前均为空（无任何文件）；v4-approved 归档亦无文档/源码副本。§12.9 记载的 B94F→当前 3422 行完整 diff（当时未通读、不标 PASS）、§13 的 3511 行 `full-utf8.diff`（SHA `6615F78F…`【历史】）、§13.6 的 309 行局部 diff（SHA `665F65FF…`）与 3688 行累计 diff（SHA `7E2249EA…`）均无法从归档复取复算【实测】。这些差异审阅至今**未完成**，任何后续记录不得写成"已完成审阅"。

## 2. 最小闭合周期：pass 1/1 已消耗，候选已交付未接受，源码审核从未发生

- 【历史 §13.6】最小闭合周期（RC-01..10）唯一一次 pass **已消耗**：替代作者交付 2,775 行候选，SHA256 `87FAEDF531740222FF41D967BE5CEE3D5C791803030D2304BF05E83C7C4BF03B`；交付时未编译/未测试/未运行时。
- 【实测】当前工作区 `src-tauri/src/region_border/b3_tests.rs`（99,906 B）SHA256 与上述候选**完全一致**：候选在树，状态为**已交付、未接受**——无 source review 裁决、无冻结、无 compile gate。root `src-tauri/src/region_border.rs`（260,486 B）实测 `C57D892E3F6D0602665514466B9B274123114F09BCC4BA969D6A2A81D8033909`，与各处记载的 C57 冻结值一致【实测＋历史值比对】。
- 【历史 §13.6–13.8】原独立 source review **未发生**：原 reviewer 会话 `ses_e4afe75d1ffe2J39WlvOdrbM1V` 两次恢复尝试均因基础设施失败（transcript 无法分类、revive 拒绝、未发送审核提示），审核未启动。watchdog 当时 STOP 仅停止审核派发，明确"**不拒收当前候选**"；用户此前明确选择"等待恢复原审核员"（§13.7），其后一次 task_revive 重试仍失败（§13.8）。**这是审核基础设施停止，不是源码拒收**：87FA 候选既未通过、也未否决。
- 【历史 §9】旧 Native STOP（守卫安装顺序 HIGH blocker、`Drop` 丢弃 shutdown Err、`:905` 忽略接收错误、旧修正 1/1 已消耗）**原样保留**，未被任何新授权改动或重置。

## 3. 009A 带外编译证据与 commands.rs 漂移

- 【实测读取 `docs/evidence/009a/stage2-screen-rec-lib-compile-2026-11-26.txt`】该文件标题为 "009A stage-2 real-worktree lib compile probe (2026-11-27, startup-cleanup fix)"；命令 `cargo test -p screen-rec --lib --no-run`；结果 **exit 101，44 个错误（1×E0432 ＋ 43×E0599，全部指向 `b3_tests.rs` 对已批准缺失接口的引用），0 tests**，另有 1 条 unused import warning。文件自身注明预期失败原因为 "pre-existing untracked 007 b3_tests module (not part of stage 2)"。
- 定性更正：这是 **009A 的带外 compile probe，不是 007 compile-Red**——后者按恢复提案 §7.3 是 watchdog 授权后由 Red 作者单次运行 `cargo test -p screen-rec --lib region_border::b3_tests` 的门。同时**不得称"未发生编译"**：编译尝试确实发生并有上述文件为证。它不产生任何 007 行为/通过证据。
- commands.rs 漂移【实测】：当前 `src-tauri/src/commands.rs`（139,802 B）SHA256 ＝ `63E536B64E43466F7968E747573DE227B0936887720B40DA702F84DC1988D72E`，**已偏离旧冻结值 `0BD18171856E5A975F0E5E39C92BF88E75401CCBA7068BA7701F5EBB375F2DEA`（127,819 B）**。历史标注来源【历史】：`docs/milestones/007-tdd-b3-native-red.md:82`（完整哈希）、`docs/spikes/009a-startup-model/baseline-manifest.json`（完整哈希）、`docs/spikes/009a-startup-model/spike-record.md`（前缀）、`docs/reviews/007-b3-prd-sdd-tdd-recovery-proposal-2026-11-12.md` §7.3（`0BD1…F2DEA`）。漂移发生时间与内容本文不审计、不断言。
- **不宣称其他文件无漂移**：本文仅实测上述点名文件（三份文档、`b3_tests.rs`、`region_border.rs`、`commands.rs`）与归档目录清单；`lib.rs`、`ui/app.js`、`tests/ui`、Cargo 三件、图标、`windows_backend` 冻结模块、旧 22 尾段等其余保护文件**未复测**，其漂移状态**未验证**、不作任何断言。

## 4. 最新人类授权与新周期边界

- 【父会话记录，最新对话原话】
  1. 用户："**授权用新周期取代已耗尽的最小闭合周期**"。
  2. 用户："**同意**"——语义限定为：**先查 RC-01..10，有具体缺口才改；无缺口原样送审**。
  3. 用户授权 **oracle 作为非作者独立审核者**，审核完整源码及累计差异。
- 边界（不得扩大解释）：
  - 新授权**不重置旧预算**：旧 Native 修正 1/1、旧最小闭合 1/1 均保持已耗尽；新周期独立记账，当前 **0/1 未消耗**。
  - 不开放 Green、生产代码修改、运行时/真实运行/安装/提交。
  - 执行顺序固定：**先完成本状态更正 → watchdog 复查通过 → 之后才进行**新周期；单次 pass 写域仅 `b3_tests.rs` 且**不运行 cargo**；随后独立源码审查（完整源码＋累计差异）→ 后续 watchdog 单次编译门；**绝不先行编译**。
  - RC-01..10 检查只允许产出"具体缺口清单"或"无缺口"结论，不产生任何执行授权；无缺口时原样送审。

## 5. 当前不得主张的事项（负面清单）

- 最新对话中的替代 reviewer（oracle）授权是**审核授权**，不是审核结果；**source review 尚未完成，更未通过**。
- 不得主张任何 GO、测试已完成、compile-Red 已通过、行为已验证；**S1/S2 仍 SOURCE ONLY/PENDING**；007 仍 Approved（未 Implemented）；最终 acceptor 未执行。
- 87FA 候选保持"已交付、未接受"；不得写成"已拒收"（从未有源码裁决）或"已通过"。

## 6. 本记录的写入与验证

- 写入：仅新建本文件；写入前已确认 `docs/reviews/007-b3-v4-status-correction-2026-11-26.md` 不存在，未覆盖任何文件。
- 读回与哈希复测：写入后完整读回本文件，并复测 §1/§3 所列目标与保护文件哈希；结果见下方验证记录（如出现任何不一致立即停止并报告）。
- git：所有既有改动保留；本文件为唯一新增未跟踪文件，由写入后 `git status --porcelain` 复核。

### 验证记录（2026-11-27 实测追加）

- 读回：写入后已完整读回本文件全部 57 行，内容与预期一致；追加本节前版本 9,641 B，SHA256 `ECDEAAA30A4053E4262ACD1E2C88D1EC34A02670C7D5D82E3553D5A408CD3C71`（本节追加后文件自身哈希随之变化，最终哈希由读回验证方读取时计算，本节不写自引用哈希）。
- 保护/目标文件哈希复测（写入后，全部与写入前实测一致，无任何变化）：
  - `docs/prd/007-region-recording-controls.md` 7,472 B `70F3CC4B…CACCB5F15` ✔ 与 §12.2 一致
  - `specs/007-region-recording-controls.md` 55,552 B `CE69895B…458D428F4E` ✔ 与 §12.2 一致
  - `docs/reviews/007-b3-implementation-plan-2026-11-11.md` 36,437 B `4D3173F3…B04A076` ✔ 与 §12.2 一致
  - `docs/reviews/007-b3-formal-review-2026-11-11.md` 45,390 B `08E09099428859FD6C650A6DA5510C92E310C9815A4E5768362644EB92BD9CFC`（本次实测当前值；未被本会话修改）
  - `docs/reviews/007-b3-prd-sdd-tdd-recovery-proposal-2026-11-12.md` 38,537 B `DF853407282DB45AA4D855FED6E9093091D740E9ED9AC1C12DD53B77FF18610C`（本次实测当前值；未被本会话修改）
  - `docs/evidence/009a/stage2-screen-rec-lib-compile-2026-11-26.txt` 18,511 B `76791C5574A507F2143141726EDF4C649F3385734DB41E21FB35B4152B166667`（未被本会话修改）
  - `src-tauri/src/commands.rs` 139,802 B `63E536B6…1988D72E` ✔（漂移结论不变）
  - `src-tauri/src/region_border/b3_tests.rs` 99,906 B `87FAEDF5…C4BF03B` ✔（与候选一致）
  - `src-tauri/src/region_border.rs` 260,486 B `C57D892E…D8033909` ✔
- git 状态复核：`git status --porcelain` 共 99 条（写入前 98 条）；唯一新增条目为本文件 `?? docs/reviews/007-b3-v4-status-correction-2026-11-26.md`，既有 39 项修改与 59 项未跟踪条目全部原样保留。
- 本会话未运行 cargo/编译/测试/构建/运行时；除本文件外未写入任何路径。

## 7. 2026-11-27 追加：源码审核证据恢复（会话 DB 哈希验证）与新流程前置

本节为**追加记录**，不改写上文任何历史；§1 中"四个归档目录为空、历史 diff 无法从归档复取"的观察仍是事实，本节记录其后续：证据已从另一来源恢复并经哈希验证。

### 7.1 恢复来源与方法

- 来源【实测】：本机 opencode 会话数据库 `C:\Users\elvis\.local\share\opencode\opencode.db`，仅查询 `session_message` 表中 `session_id='ses_ec072e260ffeIqafnh8A1Z7tQk'` 的 12 个指定 seq（只读 URI 打开；未访问其他表/其他会话/敏感信息）。工具调用读文件结果（`state.content[].text`）保存了带 `Read file <path>, lines a-b` 头行、`N: 内容` 编号行及 `[Output truncated...]` 截断脚注的完整 read 输出。
- 方法【实测】：按行号去前缀（逐行校验编号连续），剔除头行/截断脚注，LF 连接＋结尾 LF，UTF-8 无 BOM，内存计算 SHA256；**仅在哈希与预期精确一致时才写目标文件**。目标目录 `%TEMP%\opencode\screenrec-007-b3-evidence-recovered-20261127\`（新建，未覆盖任何已有目录）。
- 独立复核【实测】：写入后用 PowerShell .NET SHA256 从磁盘重新计算全部文件，与 Python 内存哈希一致；恢复的 B94F 字节数 66,784 B 与 formal review §9 历史记载（1,743 行/66,784 B）逐字吻合。

### 7.2 逐项恢复结果（全部为逐字节原始恢复，非重建）

| 对象 | 行数/字节 | SHA256（实测＝预期） | 来源 seq | 判定 |
|---|---|---|---|---|
| `b3_tests_B94F_recovered.rs`（§9 修正后候选） | 1,743 行 / 66,784 B | `B94F3A7A374A8E49FA0A8656CB93A012C3E54A338C6AA0F8313FFEFC77CB634E` | 23022（3 段 1-620/621-1250/1251-1743） | **逐字节恢复** |
| `b3_tests_D4DE_recovered.rs`（§12.5 首候选） | 2,161 行 / 75,973 B | `D4DE1874E602DEBF016F050DA35D65720131405A944681A7C27DFB5AC5778107` | 23745/23752/23759 | **逐字节恢复** |
| `b3_tests_B56A_recovered.rs`（§12.9 五项候选） | 2,596 行 / 93,431 B | `B56A2F5F4FB7859298D3C7B9C4E52C7D634A1163CC3145F78A0D9D163F3FCC85` | 23996/24003/24019 | **逐字节恢复** |
| `full-utf8_recovered.diff`（§13 原始累计 diff） | 3,511 行 / 141,706 B | `6615F78FA585BFCDA25DBD66B879678FAFC788E66F6C1E5C82D2CB3238B29CA1` | 24179/24191/24198/24205 | **原始 diff 逐字节恢复**（非重建） |
| `local-utf8_recovered.diff`（§13.6 原始局部 diff） | 309 行 / 12,771 B | `665F65FFA52B5FC3D22D6D3FE77CCDBABB14827019A6B5F51DB1F80A8417A860` | 24511 | **原始 diff 逐字节恢复**（非重建） |

- 清单与来源元数据：`manifest-recovery-20261127.json`（11,394 B，SHA256 `416F8A21C670FDF81752336434541E2FC87AD4D57FD99801AA659F4E4AD2952A`【实测】）。
- 证据状态更正：§1 所述"无法复取复算"的两份原始 diff（6615F78F…、665F65FF…）**现已逐字节恢复并可审**；`screenrec-b3-five-fixes-review` 等归档目录仍为空（该观察不变）。历史 7E2249EA1FC28E81E7C2DD840888C520153A6E48BAA24443A05351AE7383C079（3688 行）未在本批 seq 中，仍是未恢复对象。

### 7.3 重建累计 diff（明确标注为重建，不冒称原始）

- 【实测】从恢复 B94F 与仓库当前 `src-tauri/src/region_border/b3_tests.rs`（87FAEDF5…，写入前后哈希未变）以 `git diff --no-index --no-color --output=…` 生成 `cumulative_B94F-to-current-87FA_REGENERATED.diff`：3,688 行 / 148,277 B，SHA256 `89886C859109EB593389AB7E919C92ADCC7EABB1D2261AB479CB68A7B17FC685`；exit 1（存在差异，预期）。
- 与历史累计 diff 对比：行数同为 3,688，**SHA256 不同**（≠7E2249EA…）。**该文件仅是重建**（生成时点、路径标注与命令细节不同），不得当作历史原始 diff 引用；两者内容等同性未被证明，也不需要证明——历史原始 `full-utf8.diff` 已逐字节恢复（§7.2），可直接审阅。

### 7.4 新流程前置（授权与 STOP 不变，不降低要求）

- 前置顺序固定：**RC-01..10 只读核查先行**——无具体缺口则**零修改、原样送 oracle 审**（该核查与送审**不消耗**新周期 0/1 的一次写入预算）；发现具体缺口则**先报清单**，获批前不改任何文件。
- 作者约束：**oracle 不能担任作者**；如需写域改动，可尝试恢复历史替代作者既有授权会话 `ses_e30e9e8c8ffeEAyrDNr1AW9wrO`；该会话不可用时须另行确认，不自动换人、不自动修补。
- 预算：**只有实际写入 `b3_tests.rs` 才消耗新周期一次写入预算**（0/1→1/1）；写后源码门失败交 watchdog 处置，不自动续修。旧 Native 1/1、旧最小闭合 1/1 不变。
- Oracle 审核义务：**完整读取当前 `b3_tests.rs`（87FAEDF5…）与恢复/重建的累计差异**，并明确区分"逐字节恢复的原始 diff"（6615F78F…、665F65FF…）与"重建 diff"（89886C85…）；本次恢复成功，若恢复失败则不得声称相应 diff 已审。
- 状态不变量：87FA 候选仍"已交付、未接受"；无任何 GO；S1/S2 仍 SOURCE ONLY/PENDING；旧 STOP 全部保持；本次恢复不构成任何测试/编译/运行授权（本会话未运行 cargo/编译/测试/构建）。

## 8. 2026-11-28 追加：oracle 独立审核 NEEDS REVISION、watchdog WARN 四类断言缺口与有界修正授权

- 证据类别声明（本节）：oracle 审核裁决、watchdog 核对结论与用户最新决定均为**【父会话记录】**——本会话未读取 oracle/watchdog 会话 transcript，无法独立复核其内部过程，仅如实转记；文件哈希、字节/行数与 git 状态为**【实测 2026-11-28】**。本节为**只读状态转记**：仅追加本节，未修改任何测试、生产代码、规格或既有文档，未运行 cargo/编译/测试/构建/运行时。

### 8.1 oracle 独立审核结果：NEEDS REVISION

- 【父会话记录】oracle 独立审阅（会话 `ses_de2b73b88ffe6BzLBb9umzEPjv`，非作者）返回 **NEEDS REVISION**。审核输入为**完整读取**：
  - 当前 `src-tauri/src/region_border/b3_tests.rs`（87FAEDF5…）第 1–2775 行（全文）；
  - 原始累计 diff（6615F78F…，3,511 行）第 1–3511 行；
  - 局部 diff（665F65FF…，309 行）第 1–309 行。
- 【父会话记录】该审核**未执行任何测试**，为纯静态审阅；其裁决是审阅结论，**不构成任何行为验证、compile-Red 或 Green 证据**。
- 状态不变量：source review 首轮返回 NEEDS REVISION，即**尚未通过**；87FA 候选仍保持"已交付、未接受"；S1/S2 仍 SOURCE ONLY/PENDING；007 仍 Approved（未 Implemented）；无任何 GO。

### 8.2 watchdog WARN：四类明确断言缺口（逐项核对）

- 【父会话记录】watchdog（会话 `ses_de35af54cffeMmen04X4l7tkxL`）对 oracle 结论逐项核对后判 **WARN**，发现四类明确断言缺口（行号指 87FA `b3_tests.rs`；"恢复 B94F"指 §7.2 逐字节恢复的 `B94F3A7A…` 候选）：
  1. **D1 对比缺口**：1584–1612 行（D1）对比恢复 B94F:904–923，缺少原 gate 的具体移除、该 token 的 destroy 日志及 Destroyed 断言。
  2. **api err label 缺口**：2150–2173 行中 label 正文相同，时间未精确区分；未验证同一 label 二次 probe 得到 Taken。
  3. **截止边界缺口**：1923–1942 行声称覆盖截止 before/equal/after，但只测了 before_deadline（1270 行）；实际判定器 admission_full_valid / fast_valid（1245–1266 行）未涵盖 equal/after 边界。
  4. **PendingCleanup 放宽缺口**：2402–2409 行与 2429–2432 行在 owner 放行前对 loser 与 queued 放宽至 Destroyed，与规格的 PendingCleanup 不符。
- 【父会话记录】定性：以上均为**静态发现的断言缺口**，**不是已观测的产品行为失败**；先行的 explorer 核查**不构成 source 通过**。
- 本会话未重读上述行号原文核对缺口内容（缺口明细以 oracle/watchdog 会话记录为准，本文仅转记）；本会话仅实测 87FA 文件哈希与字节数未变（见 §8.4）。

### 8.3 用户最新决定：批准有界修正（推荐）

- 【父会话记录】用户刚刚明确选择"**批准有界修正（推荐）**"，范围严格限定如下（不得扩大解释）：
  - **写域仅 `b3_tests.rs`**；一次修正，仅覆盖上述四类缺口。
  - **保留 8 名与原有断言**（既有测试名与既有断言不删除、不改弱）。
  - **直接测实际判定器**（测试指向实际判定逻辑，不以替身自证）。
  - **不改生产代码、不改规格、不编译**。
- 预算：**新周期 0/1 尚未实际写入**——只有实际写入 `b3_tests.rs` 才消耗一次写入预算（0/1→1/1）；本节转记与任何只读核查不消耗预算。
- 作者约束：作者**仅尝试既有授权会话 `ses_e30e9e8c8ffeEAyrDNr1AW9wrO`**；该会话不可用时须另行向用户确认，**不自动换人、不自动修补**。
- 复审链固定：oracle **不得担任作者**；修正完成后 oracle 必须复审**完整源码与累计差异**，随后由 watchdog 决定编译门。
- 边界：**无 Green、无任何运行授权**；历史 STOP（旧 Native 1/1、旧最小闭合 1/1 等）**全部保持、不重置**；**若测试修正需要改动生产/协议或超出上述有界范围，立即停止并回报**；不得杜撰任何通过或编译证据。

### 8.4 本节写入与验证（验证所有者实测）

- 写入前基线【实测 2026-11-28】：
  - 本文件追加前 16,825 B，SHA256 `30E1186A5E1DB82D6045123630F285C66BC90D971B228FCE8ECA0C91E7BD9764`；
  - `git status --porcelain` 共 99 条，本文件为 `?? docs/reviews/007-b3-v4-status-correction-2026-11-26.md`（唯一相关未跟踪条目），其余 39 项修改与 59 项未跟踪条目原样保留。
- 保护/目标文件写入前实测（全部与既有记载一致，无任何漂移）：
  - `src-tauri/src/region_border/b3_tests.rs` 99,906 B `87FAEDF5…C4BF03B` ✔
  - `src-tauri/src/region_border.rs` 260,486 B `C57D892E…D8033909` ✔
  - `src-tauri/src/commands.rs` 139,802 B `63E536B6…1988D72E` ✔
  - `docs/prd/007-region-recording-controls.md` 7,472 B `70F3CC4B…CACCB5F15` ✔
  - `specs/007-region-recording-controls.md` 55,552 B `CE69895B…458D428F4E` ✔
  - `docs/reviews/007-b3-implementation-plan-2026-11-11.md` 36,437 B `4D3173F3…B04A076` ✔
  - `docs/reviews/007-b3-formal-review-2026-11-11.md` 45,390 B `08E09099…92BD9CFC` ✔
  - `docs/reviews/007-b3-prd-sdd-tdd-recovery-proposal-2026-11-12.md` 38,537 B `DF853407…FF18610C` ✔
  - `docs/evidence/009a/stage2-screen-rec-lib-compile-2026-11-26.txt` 18,511 B `76791C55…B166667` ✔

### 验证记录（2026-11-28 实测追加）

- 追加范围：仅在 §7 末尾追加 §8（含 §8.1–§8.4 与本验证记录）；既有 1–107 行内容未改写、未删除。
- 追加后复测【实测 2026-11-28】：上列 9 个保护/目标文件哈希与字节计数全部与写入前基线一致（逐字节无变化）；`b3_tests.rs` 仍为 87FA 候选值，**源码未改变**。
- git 状态复核：追加后 `git status --porcelain` 仍为 99 条（与追加前一致——本文件此前已存在为未跟踪条目，追加内容不新增条目），既有 39 项修改与 59 项未跟踪条目全部原样保留。
- 读回：写入后已完整读回追加段（§8 起），内容与预期一致；追加前文件 16,825 B，追加后文件自身最终哈希由读回验证方读取时计算，本节不写自引用哈希。
- 本会话未运行 cargo/编译/测试/构建/运行时；除本文件追加外未写入任何路径；本节不产生任何测试、行为或编译证据。

## 9. 2026-11-28 追加：原作者会话恢复失败（task_revive Unknown or unowned）、watchdog STOP→GO 与新作者会话（test-writer）派发

- 证据类别声明（本节）：本节事件（revive 返回、watchdog STOP/GO、用户选择、派发与基线/预算数据）均为**【父会话记录】**——本会话未读取相关会话 transcript，无法独立复核，仅如实转记；文件哈希、字节数与 git 状态为**【实测 2026-11-28】**。本节为**只读状态转记**：仅追加本节，未修改任何测试、生产代码、规格或既有文档，未运行 cargo/编译/测试/构建/运行时。
- **写窗声明**：本节写入时点，新作者会话 `ses_ddf0befbdffeXIxwsoKQN4gZCW`（agent test-writer）**可能正在写入 `b3_tests.rs`**。本会话**不读取其内容、不以其任何中间状态判断交付或通过、不修改/锁定该文件**；本节对其当前哈希**不作任何实测或断言**。

### 9.1 原作者会话恢复失败与 watchdog STOP

- 【父会话记录】对 §8.3 指定的既有授权作者会话 `ses_e30e9e8c8ffeEAyrDNr1AW9wrO` 尝试 task_revive，返回 **"Unknown or unowned"**；宿主 session-status capability 不可用。按 §8.3 约束（不可用不自动换人），未自动改派。
- 【父会话记录】watchdog（同会话 `ses_de35af54cffeMmen04X4l7tkxL`）对此判 **STOP**，并确认该失败尝试**未发现启动或部分写入**（`b3_tests.rs` 未被此尝试改动）。

### 9.2 用户最新决定：授权 test-writer（推荐）与派发

- 【父会话记录】用户在 question 中选择"**授权 test-writer（推荐）**"：批准**新的非原作者会话**，**仅执行 §8.2 四类已批准修正**；该作者**不承担 Green**，交付后由 **oracle 独立复审**。
- 【父会话记录】watchdog 同会话其后判 **GO**，放行一次派发。
- 新作者会话：`ses_ddf0befbdffeXIxwsoKQN4gZCW`（agent：test-writer）；**唯一写域 `b3_tests.rs`**。
- 派发基线【父会话记录，watchdog 实测】：`b3_tests.rs` SHA256 `87FAEDF531740222FF41D967BE5CEE3D5C791803030D2304BF05E83C7C4BF03B`（即 §8 记录的 87FA 候选值）。
- 预算【父会话记录】：新预算派发时 **0/1**；**只有实际写入 `b3_tests.rs` 才消耗为 1/1**。
- 不变量与边界：**不得预断交付或通过**（交付与通过判定由后续 oracle 复审、watchdog 门作出）；**编译/生产/Green 仍全部关闭**；旧 STOP（旧 Native 1/1、旧最小闭合 1/1 等）**原样保留、不重置**；若修正需要改动生产/协议或超出四类有界范围，立即停止并回报。

### 9.3 本节写入与验证边界（验证所有者实测）

- **`b3_tests.rs` 排除声明**：自派发起，该文件处于活动写窗，§8.4 的 87FA 值仅为**派发前时点基线**，**不再构成静止断言**；本节前后均未实测其哈希。任何会话（含本会话）此后观测到的哈希仅是时点快照，不得用于宣称"源码未变/已交付/已通过"。
- 写入前基线【实测 2026-11-28】：
  - 本文件追加前 23,325 B，SHA256 `EF2376668210C5201D190FD998362184FDC60DC0832518382562B6949A1E99F6`；
  - `git status --porcelain` 共 99 条（与本文件追加前两次记录一致）。
- 非写域保护文件写入前时点观测【实测 2026-11-28，时点快照】（均与既有记载一致；**不含 `b3_tests.rs`**，理由见上）：
  - `src-tauri/src/region_border.rs` 260,486 B `C57D892E…D8033909`
  - `src-tauri/src/commands.rs` 139,802 B `63E536B6…1988D72E`
  - `docs/prd/007-region-recording-controls.md` 7,472 B `70F3CC4B…CACCB5F15`
  - `specs/007-region-recording-controls.md` 55,552 B `CE69895B…458D428F4E`
  - `docs/reviews/007-b3-implementation-plan-2026-11-11.md` 36,437 B `4D3173F3…B04A076`
  - `docs/reviews/007-b3-formal-review-2026-11-11.md` 45,390 B `08E09099…92BD9CFC`
  - `docs/reviews/007-b3-prd-sdd-tdd-recovery-proposal-2026-11-12.md` 38,537 B `DF853407…FF18610C`
  - `docs/evidence/009a/stage2-screen-rec-lib-compile-2026-11-26.txt` 18,511 B `76791C55…B166667`

### 验证记录（2026-11-28 实测追加）

- 追加范围：仅在 §8 末尾追加 §9（含 §9.1–§9.3 与本验证记录）；既有 1–166 行内容未改写、未删除。
- 追加后复测【实测 2026-11-28】：上列 8 个非写域保护文件哈希与字节计数与写入前时点观测完全一致（时点快照，非持续静止断言）；`b3_tests.rs` 处于 test-writer 活动写窗，**本节前后均未实测其哈希，不对其状态作任何断言**。
- git 状态复核：追加后 `git status --porcelain` 仍为 99 条（与追加前一致）。
- 读回：写入后已完整读回追加段（§9 起），内容与预期一致；追加前本文件 23,325 B / `EF237666…1E99F6`，追加后文件自身最终哈希由读回验证方读取时计算，本节不写自引用哈希。
- 本会话未读取 `b3_tests.rs` 任何内容、未运行 cargo/编译/测试/构建/运行时；除本文件追加外未写入任何路径；本节不产生任何交付、测试、行为或编译证据，不得预断交付或通过。

## 10. 2026-11-28 追加：test-writer 首次交付（6C，新周期 1/1 已耗）、oracle 二审 NEEDS REVISION、watchdog STOP 与"批准两处修正（推荐）"

- 证据类别声明（本节）：test-writer 交付事实、oracle 二审结论、watchdog STOP 与用户决定均为**【父会话记录】**（本会话未读取相关 transcript，仅如实转记）；文件哈希、字节数、行数与 git 状态为**【实测 2026-11-28】**。本节为**只读状态转记**：仅追加本节，未修改任何测试、生产代码、规格或既有文档，未运行 cargo/编译/测试/构建/运行时。
- 写窗状态：首次交付已完成、6C 候选当前**静止**（新写入尚未派发），本会话恢复对 `b3_tests.rs` 的时点哈希核验；仍不读取其内容作行为判断、不预断任何复审/门禁结果。

### 10.1 test-writer 首次交付（新周期 1/1 已耗）

- 【父会话记录】test-writer 会话 `ses_ddf0befbdffeXIxwsoKQN4gZCW` 实际交付 `b3_tests.rs`：SHA256 `6C374F1D3EECE2B9E5281EC8F45040D3FC7B0FF9190E8A813978A3418DB0DF24`，2,849 行。§9.2 的新周期预算随之 **1/1 已消耗**。
- 【实测 2026-11-28，静止时点核验】当前 `src-tauri/src/region_border/b3_tests.rs`：
  - SHA256 ＝ `6C374F1D3EECE2B9E5281EC8F45040D3FC7B0FF9190E8A813978A3418DB0DF24`，104,289 B——**与交付值逐字节一致** ✔；
  - 行数：UTF-8 感知计数（.NET `ReadAllLines(UTF8)`）＝ **2,849 行** ✔（2,849 个 LF、0 个 CR、结尾 LF）；注：PowerShell `Get-Content` 默认（ANSI）解码得 2,833，为多字节序列吞并换行的**计数方法伪差**，不作行数依据。
- 该交付**未运行任何测试/编译**；交付事实不构成通过。

### 10.2 oracle 二审：NEEDS REVISION（两项静态残余）

- 【父会话记录】oracle 会话 `ses_de2b73b88ffe6BzLBb9umzEPjv` 完整复审 6C 及累计链，判 **NEEDS REVISION**；两项静态发现，**均为此前同类残余，非运行失败**：
  1. **ops 日志基线缺口**（RC08 / SD3-AC06）：展开前 ops 日志长度基线未与清理后比较。
  2. **fast_valid 边界缺口**（VREQ5 / SD3-AC07a / 07c）：目标逐记录 `at==full`、`at==deadline`、`elapsed==200ms` 未分别受测。
- 本会话未重读上述行号/条目原文核对缺口内容（明细以 oracle 会话记录为准，本文仅转记）。

### 10.3 watchdog STOP 与用户最新决定：批准两处修正（推荐）

- 【父会话记录】watchdog（同会话 `ses_de35af54cffeMmen04X4l7tkxL`）判 **STOP**：两项均为此前同类残余，非运行失败；**旧预算/旧 STOP 全部保留**。
- 【父会话记录】用户随后明确选择"**批准两处修正（推荐）**"：**单独再授权同一 test-writer 会话 `ses_ddf0befbdffeXIxwsoKQN4gZCW` 一次新写入**，只改 `b3_tests.rs` 两处：
  1. **D1**：marker 前保存 ops_before，清理后断言长度不减；
  2. **fast_valid**：固定有效 FULL 和另两个目标，逐一构造上述 3 个等于边界并拒绝。
- 约束（不得扩大解释）：**保留原断言和八个测试名**；**不改生产/规格/其他文件**；**不编译**；随后 **oracle 完整复审 ＋ watchdog 编译门**。

### 10.4 状态不变量

- **授权前候选 6C 处于静止，不能当作通过**；source review 二审 NEEDS REVISION 即尚未通过；不杜撰任何测试执行（本会话与上述各方均未运行 cargo/测试/编译的证据记录仅限本节实测范围）。
- 编译/生产/Green 仍全部关闭；历史 STOP（旧 Native 1/1、旧最小闭合 1/1 等）原样保留、不重置；首次新周期 1/1 已耗，两处修正为**单独再授权的一次新写入**（预算按该授权记账，本节不断言其份额数值）。
- 交付判定与后续门禁由 oracle 复审、watchdog 编译门作出；父会话进行后续门禁调度。

### 10.5 本节写入与验证（验证所有者实测）

- 写入前基线【实测 2026-11-28】：
  - 本文件追加前 28,492 B，SHA256 `CD15CE66F47648104023091CE2732C14374C0BA9B8F8882E0D3CA75746762E50`；
  - `git status --porcelain` 共 99 条。
- `b3_tests.rs` 静止核验【实测，见 §10.1】：哈希与行数均与交付值一致；该核验为**授权前静止时点观测**——两处修正写入派发后，本节静止断言即失效，后续观测仅为时点快照。
- 非写域保护文件写入前时点观测（均与既有记载一致）：`region_border.rs` C57D892E…、`commands.rs` 63E536B6…、PRD 70F3CC4B…、SDD CE69895B…、计划 4D3173F3…、正式复审 08E09099…、恢复提案 DF853407…、009A 证据 76791C55…（字节计数亦逐一一致）。

### 验证记录（2026-11-28 实测追加）

- 追加范围：仅在 §9 末尾追加 §10（含 §10.1–§10.5 与本验证记录）；既有 1–209 行内容未改写、未删除。
- 追加后复测【实测 2026-11-28】：`b3_tests.rs` 仍为 `6C374F1D…0DF24` / 104,289 B / UTF-8 计数 2,849 行（授权前静止时点二次核验，前后一致）；上列 8 个非写域保护文件哈希与字节计数与写入前观测完全一致；git status 仍 99 条。
- 读回：写入后已完整读回追加段（§10 起），内容与预期一致；追加前本文件 28,492 B / `CD15CE66…762E50`，追加后文件自身最终哈希由读回验证方读取时计算，本节不写自引用哈希。
- 本会话未读取 `b3_tests.rs` 内容作行为判断（仅哈希/字节/行数元数据核验）、未运行 cargo/编译/测试/构建/运行时；除本文件追加外未写入任何路径；本节不产生任何通过、测试执行或编译证据，不得把 6C 静止候选当通过。

## 11. 2026-11-28 追加：第二次有界 pass 交付（3623，第二次写入已耗）、oracle 静态 NEEDS REVISION（DeadlineWitness Clone）、watchdog STOP 与"批准一行修正（推荐）"

- 证据类别声明（本节）：作者交付事实、oracle 结论、watchdog STOP 与用户决定均为**【父会话记录】**（本会话未读取相关 transcript，仅如实转记）；文件哈希、字节数、行数与 git 状态为**【实测 2026-11-28】**。本节为**只读状态转记**：仅追加本节，未修改任何测试、生产代码、规格或既有文档，未运行 cargo/编译/测试/构建/运行时。
- 写窗状态：第二次交付已完成、第三次写入尚未派发，3623 候选当前**静止**，本会话对其作时点哈希核验（见 §11.5）；仍不读取内容作行为判断。

### 11.1 第二次独立有界 pass 交付（第二次授权写入已耗）

- 【父会话记录】作者会话 `ses_ddf0befbdffeXIxwsoKQN4gZCW` 第二次独立有界 pass 实际交付 `b3_tests.rs`：SHA256 `3623BF1FB13BEE9646EDA3784DA7367808DEA1973A92BE5D614BF84ED11D5272`，2,883 行，两处共 34 行插入（§10.3 的 D1 与 fast_valid 两处修正）；**第二次授权写入已耗**。
- 【实测 2026-11-28，静止时点核验】当前 `src-tauri/src/region_border/b3_tests.rs`：SHA256 ＝ `3623BF1F…11D5272`，105,992 B——**与交付值逐字节一致** ✔；UTF-8 感知计数（.NET `ReadAllLines(UTF8)`）＝ **2,883 行** ✔（行数沿用 §10.1 的 UTF-8 计数口径，不用 ANSI 伪差值）。
- 该交付**未运行编译/测试**；交付事实不构成通过。

### 11.2 oracle 静态复审：NEEDS REVISION（DeadlineWitness Clone）

- 【父会话记录】oracle 会话 `ses_de2b73b88ffe6BzLBb9umzEPjv` 对 3623 静态复审判 **NEEDS REVISION**：
  - 唯一静态发现：测试专用 `DeadlineWitness` **未实现 `Clone`**，但存在 :1990 / :1995 / :2004 三次调用（静态推断的阻断点）；
  - **D1 与三边界语义已满足**——§10.3 两处修正的语义目标已达成；
  - **明确标注：该发现不是实测编译结果**——属静态审阅推断，不构成编译证据，亦**不得宣称"执行错误"**（从未运行）。

### 11.3 watchdog STOP 与用户最新决定：批准一行修正（推荐）

- 【父会话记录】watchdog（同会话 `ses_de35af54cffeMmen04X4l7tkxL`）**独立确认**该静态阻断并判 **STOP**；**两次写预算不重置**（已耗保持已耗，§10.1/§11.1 记账不变）。
- 【父会话记录】用户随后通过 question 明确选择"**批准一行修正（推荐）**"，作为**第三次独立写入**，唯一授权内容：在**测试专用 `DeadlineWitness` 定义前加一行 `#[derive(Clone)]`**。
- 约束（不得扩大解释）：**不得改其他行**；**不得改测试/断言、生产/规格**；**不跑编译**；由**同一 test-writer**（`ses_ddf0befbdffeXIxwsoKQN4gZCW`）执行；执行后 **oracle 独立复审**，**watchdog 决定后续编译门**。

### 11.4 状态不变量

- **Green/运行仍关闭**；历史 STOP 原样保留；3623 候选在第三次写入派发前**处于静止、不能当通过**；source review 三审 NEEDS REVISION 即**尚未通过**；不杜撰任何编译/测试执行。
- 后续门禁由父会话调度（同一 test-writer 一行修正 → oracle 独立复审 → watchdog 编译门）。

### 11.5 本节写入与验证（验证所有者实测）

- 写入前基线【实测 2026-11-28】：
  - 本文件追加前 34,201 B，SHA256 `3310C4DF017931C2315DA60004B25D7630B3EE44F93BD1CC09878A285EEFB0F6`；
  - `git status --porcelain` 共 99 条。
- `b3_tests.rs` 静止核验【实测，见 §11.1】：哈希/字节/行数均与第二次交付值一致；该核验为**第三次写入派发前静止时点观测**——一行修正写入派发后，本节静止断言即失效，后续观测仅为时点快照。
- 非写域保护文件写入前时点观测（均与既有记载一致）：`region_border.rs` C57D892E…、`commands.rs` 63E536B6…、PRD 70F3CC4B…、SDD CE69895B…、计划 4D3173F3…、正式复审 08E09099…、恢复提案 DF853407…、009A 证据 76791C55…（字节计数亦逐一一致）。

### 验证记录（2026-11-28 实测追加）

- 追加范围：仅在 §10 末尾追加 §11（含 §11.1–§11.5 与本验证记录）；既有 1–258 行内容未改写、未删除。
- 追加后复测【实测 2026-11-28】：`b3_tests.rs` 仍为 `3623BF1F…11D5272` / 105,992 B / UTF-8 计数 2,883 行（第三次写入派发前静止时点二次核验，写前写后一致）；上列 8 个非写域保护文件哈希与字节计数与写入前观测完全一致；git status 仍 99 条。
- 读回：写入后已完整读回追加段（§11 起），内容与预期一致；追加前本文件 34,201 B / `3310C4DF…EFB0F6`，追加后文件自身最终哈希由读回验证方读取时计算，本节不写自引用哈希。
- 本会话未读取 `b3_tests.rs` 内容作行为判断（仅哈希/字节/行数元数据核验）、未运行 cargo/编译/测试/构建/运行时；除本文件追加外未写入任何路径；本节不产生任何通过、编译或测试执行证据，不得把 3623 静止候选当通过，亦不得把 oracle 静态发现当作实测编译结果。

## 12. 2026-11-28 追加：第三次授权写入交付（CC0D）、oracle 源码 APPROVED（仅源码）与 watchdog GO（compile-Red 门恰一次）

- 证据类别声明（本节）：交付事实、oracle APPROVED、watchdog GO 与门命令/预期均为**【父会话记录】**（本会话未读取相关 transcript，仅如实转记）；文件哈希、字节数、行数与 git 状态为**【实测 2026-11-28】**。本节为**只读状态转记**：仅追加本节，未修改任何测试、生产代码、规格或既有文档，未执行 cargo/rustc/测试/编译。**本节不写门已执行**——门在本节写入时尚未运行，其后由 Red 作者恰好一次执行。
- 写窗状态：第三次交付完成、门执行前 CC0D 候选**静止**，本会话对其作时点哈希核验（见 §12.6）；仍不读取内容作行为判断。

### 12.1 第三次授权写入交付（三次写预算已耗）

- 【父会话记录】test-writer 会话 `ses_ddf0befbdffeXIxwsoKQN4gZCW` 第三次授权写入实际交付 `b3_tests.rs`：SHA256 `CC0D7A57FFCED271C5A57ED8EC44FFDE14EE8B3A1BA6954189D661697EED97FF`，106,009 B，2,884 行；相对 3623（`3623BF1F…`）**仅在测试专用 `DeadlineWitness` 定义前加一行 `#[derive(Clone)]`**——恰为 §11.3 授权范围。
- 【实测 2026-11-28，静止时点核验】当前 `src-tauri/src/region_border/b3_tests.rs`：SHA256 ＝ `CC0D7A57…D97FF`，106,009 B——**与交付值逐字节一致** ✔；UTF-8 感知计数（.NET `ReadAllLines(UTF8)`）＝ **2,884 行** ✔（行数沿用 UTF-8 口径）。
- 【父会话记录】预算记账：**三次授权写预算均已耗**（§10.1、§11.1、本节），保留不重置；旧 STOP 原样保留。

### 12.2 oracle 源码 APPROVED（仅源码，不是运行/Green）

- 【父会话记录】oracle 会话 `ses_de2b73b88ffe6BzLBb9umzEPjv` 对 CC0D 源码复审判 **APPROVED**——**仅源码层面**；**不是运行/Green**，不开放任何运行时/真实运行；S1/S2 仍 SOURCE ONLY/PENDING。

### 12.3 watchdog GO：compile-Red 门（Red 作者恰好一次）

- 【父会话记录】watchdog 会话 `ses_de35af54cffeMmen04X4l7tkxL` 判 **GO**，**仅放行 Red 作者在仓库根目录恰好一次**执行，**flags 不可变、不可重试**：
  - `cargo test -p screen-rec --lib region_border::b3_tests`
- 详细预期【父会话记录】：
  - **exit 非零、0 tests**（compile-Red 预期失败，不产生任何通过证据）；
  - **只允许**两类错误、且必须指向 `b3_tests.rs`：**E0432**（缺失 `NativeSnapshot` / `NativeTokenSnapshot`）与 **E0599**（`RegionBorderManager`/`Arc` 缺 `snapshot` / `preflight` / `commit_if_shown`）；
  - **无 clone/其他错误**；错误**数量不固定**；
  - **预期外错误或环境错误** → 门失败或基础设施阻断，**不能自动修补**。
- 该门只判**当前混合工作树**；**任何其他文件错误不得豁免**。

### 12.4 工作树状态与先行证据边界

- 【实测 2026-11-28】`src-tauri/src/commands.rs` 当前 SHA256 `63E536B64E43466F7968E747573DE227B0936887720B40DA702F84DC1988D72E`——**非 007 旧冻结值 `0BD18171…`**（漂移结论同 §3，不变）。
- 【父会话记录】009A 同工作树 2026-11-27 探针当时 44 errors 均在 `b3_tests.rs` 且其后其他源码无变动——该探针是**先行证据，不是现时复验**；门判定只看 Red 作者本次运行的实际输出。

### 12.5 状态不变量

- **本节不写门已执行、不预写任何结果**；门执行与结果记录由 Red 作者运行后如实产生。
- 旧 STOP（旧 Native 1/1、旧最小闭合 1/1 等）保留；三次写预算已耗、不重置；S1/S2 仍 SOURCE ONLY/PENDING；**Green/真实运行关闭**；oracle APPROVED 不改变上述任何边界。
- 后续门禁调度由父会话负责。

### 12.6 本节写入与验证（验证所有者实测）

- 写入前基线【实测 2026-11-28】：
  - 本文件追加前 39,544 B，SHA256 `088C1BF802858E65B167157BDF38AABA729F3704AD111D68692AF3A819632C1A`；
  - `git status --porcelain` 共 99 条。
- `b3_tests.rs` 静止核验【实测，见 §12.1】：哈希/字节/行数均与第三次交付值一致；该核验为**门执行前静止时点观测**——门运行（或任何后续写入）后，本节静止断言即失效，后续观测仅为时点快照。
- 非写域保护文件写入前时点观测（均与既有记载一致）：`region_border.rs` C57D892E…、`commands.rs` 63E536B6…、PRD 70F3CC4B…、SDD CE69895B…、计划 4D3173F3…、正式复审 08E09099…、恢复提案 DF853407…、009A 证据 76791C55…（字节计数亦逐一一致）。

### 验证记录（2026-11-28 实测追加）

- 追加范围：仅在 §11 末尾追加 §12（含 §12.1–§12.6 与本验证记录）；既有 1–302 行内容未改写、未删除。
- 追加后复测【实测 2026-11-28】：`b3_tests.rs` 仍为 `CC0D7A57…D97FF` / 106,009 B / UTF-8 计数 2,884 行（门执行前静止时点二次核验，写前写后一致）；上列 8 个非写域保护文件哈希与字节计数与写入前观测完全一致；git status 仍 99 条。
- 读回：写入后已完整读回追加段（§12 起），内容与预期一致；追加前本文件 39,544 B / `088C1BF8…32C1A`，追加后文件自身最终哈希由读回验证方读取时计算，本节不写自引用哈希。
- 本会话未执行 cargo/rustc/测试/编译/构建/运行时，未读取 `b3_tests.rs` 内容作行为判断（仅哈希/字节/行数元数据核验）；除本文件追加外未写入任何路径；**本节不写门已执行、不预写门结果**；不产生任何通过或编译证据；S1/S2 仍 SOURCE ONLY/PENDING，Green/真实运行关闭。

## 13. 2026-11-28 追加：compile-Red 门唯一执行证据独立核实（exit 101 / 44 错误 / 0 tests / invalidate 缺口）与"确认修订口径（推荐）"

- 证据类别声明（本节）：compile-Red 门证据（唯一命令、cwd、工具链版本、exit、stdout/stderr、错误细分、门前后保护哈希与 git 状态）为**【实测】**——本会话以只读方式独立读取原始证据目录、复算 stderr 计数并核对仓库现状；口径裁决与用户决定为**【父会话记录】**；作者会话问答为**【子会话记录，父会话当时未亲见】**。本会话未执行 cargo/rustc/编译/测试（仅读取既有证据文件与仓库元数据）。
- 原始证据目录（完整路径，本会话逐文件实测读取）：`C:\Users\elvis\AppData\Local\Temp\opencode\screenrec-007-b3-compile-red-20261128\`——`run-summary.txt`、`exitcode.txt`、`stdout.txt`、`stderr.txt`、`error-inventory.txt`、`pre-run.txt`、`post-run.txt`、`git-status-pre.txt`/`git-status-post.txt`（两者同哈希 `4AAF4904…`）、`protected-hashes-pre.txt`/`protected-hashes-post.txt`（两者同哈希 `EE3363C9…`）、`cargo-version.txt`、`rustc-version.txt`、`SHA256SUMS.txt`、`SHA256SUMS-derived.txt`。

### 13.1 唯一执行事实【实测】

- 唯一命令：`cargo test -p screen-rec --lib region_border::b3_tests`（flags 与 §12.3 授权一致；单次执行、无重试）；程序 `C:\Users\elvis\.cargo\bin\cargo.exe`。
- cwd：`C:\Users\elvis\Documents\From MSI\git_repository\Screen_rec`（仓库根）。
- 时间：start `2026-11-28T13:53:31.0797361Z` → end `2026-11-28T13:53:48.5932583Z`（elapsed 17,515 ms）；捕获方式（run-summary 自述）：stdout/stderr 分离管道逐字节复制，无解码合并、无额外 flags、无环境变更。
- 工具链：cargo `1.99.0 (5f94df478 2026-08-27)`；rustc `1.99.0 (b940084d7 2026-09-28)`。
- **exit 101**（exitcode.txt 实测＝101）；`stdout.txt` 0 B（SHA256 `E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855`，空文件）→ **0 tests**；`stderr.txt` 17,976 B / **SHA256 `0B08186BFB4CF9B212A7CAABC1D87CC60584DD21B43FB1385D4CDDD3B4979571`**（本会话实测，与父会话给定一致）。
- stderr 末行【实测】："could not compile `screen-rec` (lib test) due to 44 previous errors; 1 warning emitted"。

### 13.2 错误细分【实测独立复算，与 error-inventory.txt 一致】

- coded errors 合计 **44**（E0432=1 ＋ E0599=43）；stdout 为空 → **0 tests**，无测试执行标记。
- **E0432×1**：`b3_tests.rs:22:52` unresolved imports `super::NativeSnapshot`, `super::NativeTokenSnapshot`。
- **E0599×43** 按符号：`snapshot`=21、`preflight`=12、`commit_if_shown`=6、**`invalidate`=4**（位于 `b3_tests.rs` 2521 / 2613 / 2648 / 2841 行）。
- 本会话对原始 stderr 复算：`error[E0432]`=1、`error[E0599]`=43；44 条 `-->` 定位行**全部指向 `src-tauri\src\region_border\b3_tests.rs`**；唯一非错误定位行是警告 `--> src-tauri\src\region_border.rs:2819:16`（unused import）——**警告在 region_border.rs，非错误**；无 clone/其他文件错误。

### 13.3 口径裁决：原 §12.3 三方法清单遗漏 invalidate → 原口径不通过；规格/计划已批准 invalidate

- 【实测】本文 §12.3 原口径只允许 E0599 的 `snapshot`/`preflight`/`commit_if_shown`，**未列 `invalidate`**；本次运行出现 4 条 invalidate E0599 → **按原口径，本次门不通过**（该结论保留、不改写）。
- 【实测】`specs/007-region-recording-controls.md:81–92`（§3.3.1 "B3 policy bridge 与原子准入"）代码块（84–89 行）明确列出 `invalidate`/`snapshot`/`preflight`/`commit_if_shown` 四个批准的 crate-private bridge 方法；`docs/reviews/007-b3-implementation-plan-2026-11-11.md:34` 亦列 `pub(crate) fn invalidate(&self, token: BorderToken);`——即 **invalidate 缺失错误属于已批准规格范围内**，§12.3 预期清单系遗漏。
- 【实测】009A 旧探针（`docs/evidence/009a/stage2-screen-rec-lib-compile-2026-11-26.txt`）**不是本次门的证据**；本次证据仅为上述证据目录原始文件。

### 13.4 作者会话问答登记（仅登记）

- 【子会话记录，父会话当时未亲见】作者会话记录中曾有提问及相应答复（与口径/方法清单相关）；父会话当时未亲见该问答，本会话亦未读取作者会话 transcript——本文仅登记其存在，不引述内容、不据以作任何判断。

### 13.5 用户最新决定：确认修订口径（推荐）

- 【父会话记录】用户刚在 question 中明确选择"**确认修订口径（推荐）**"：
  - **仅为本次已执行结果**接受 invalidate 缺失错误属于已批准规格范围；**不重跑**；**原口径失败保留**；
  - 修订口径下本次 compile-Red 预期符合；**需 watchdog 独立复核后定论**；
  - **这不是测试/行为通过**；**无 Green/生产/真实运行授权**。
- 状态不变量【父会话记录】：S1/S2 仍 SOURCE ONLY/PENDING；009A 混合树与 commands.rs 漂移**未豁免**；三次写预算/旧 STOP **不重置**。

### 13.6 门执行前后保护源码哈希与 git 状态【实测，与证据文件核对一致】

- pre-run（`2026-11-28T13:53:28.8218460Z`）/post-run（`2026-11-28T13:53:48.6026026Z`）【实测，读自证据文件】：`b3_tests.rs` = `CC0D7A57FFCED271C5A57ED8EC44FFDE14EE8B3A1BA6954189D661697EED97FF`（106,009 B）前后一致；git HEAD = `73fb65adc8e2c7a62d43e5b6800fe3ccc3cd6ce1`（本会话 `git rev-parse HEAD` 实测同值）前后一致；`git status --porcelain` 前后均 **99 条**（only_in_pre=0、only_in_post=0）；`protected_hash_lines_changed`=0（pre/post 哈希文件同哈希，门未改动任何保护文件）。
- 本会话当前复测【实测】与 post-run 一致：`b3_tests.rs` CC0D…、`region_border.rs` C57D892E…、`commands.rs` 63E536B6…（漂移未豁免）、SDD `CE69895B…`、PRD `70F3CC4B…`、计划 `4D3173F3…`、正式复审 `08E09099…`、恢复提案 `DF853407…`、009A 证据 `76791C55…`；本文件在门执行时即 `8F8EE0E0…`/45,314 B（门未改动本文件，本会话追加前实测同值）。
- 门时快照还含 `lib.rs`/`build.rs`/`tauri.conf.json`/`Cargo.toml`（src-tauri 与根）/`Cargo.lock`（pre/post 一致，值见 `protected-hashes-pre.txt`），本节未逐一复测全量，其门时前后一致性以证据文件记载为准【实测读取的记载，非本会话重算】。

### 13.7 独立核验结论

- 本会话独立核验与父会话给定信息**全部一致**（唯一命令、cwd、工具链版本、exit 101、44 错误/0 tests、stderr 哈希、错误细分、门前后哈希与 git 状态）；**无不符项，未触发停止条件**。
- 定性【实测＋父会话记录】：按原 §12.3 口径门**不通过**（invalidate 4 条不在允许清单）；修订口径下预期符合，**结论待 watchdog 独立复核后定论**；父会话随后派 watchdog。
- 本次门执行**不构成测试/行为通过**；无 Green/生产/真实运行授权；不杜撰任何通过证据。

### 验证记录（2026-11-28 实测追加）

- 追加范围：仅在 §12 末尾追加 §13（含 §13.1–§13.7 与本验证记录）；既有 1–354 行内容未改写、未删除。
- 追加后复测【实测 2026-11-28】：`b3_tests.rs` 仍为 `CC0D7A57…D97FF` / 106,009 B / UTF-8 计数 2,884 行；上列 8 个保护文件哈希与字节计数与写入前观测完全一致；git status 仍 99 条；HEAD 仍 `73fb65adc8e2c7a62d43e5b6800fe3ccc3cd6ce1`——与门 post-run 记录一致，门后至今无源码变动。
- 读回：写入后已完整读回追加段（§13 起），内容与预期一致；追加前本文件 45,314 B / `8F8EE0E0…`（恰为门 pre/post 记录值，门未改动本文件），追加后文件自身最终哈希由读回验证方读取时计算，本节不写自引用哈希。
- 本会话独立核验与父会话给定信息无不符项；未执行 cargo/rustc/编译/测试/构建/运行时（仅只读读取证据文件、仓库元数据与本文档写入）；除本文件追加外未写入任何路径；本节按原口径记录门**不通过**、修订口径结论待 watchdog 复核定论，不产生任何通过或 Green 证据。

## 14. 2026-11-28 最终裁决：compile-Red 按修订口径判通过（仅此一次结果适用；原口径失败保留）

- 证据类别声明（本节）：watchdog GO 与用户决定为**【父会话记录】**（本会话未读取 watchdog transcript，仅如实转记）；门执行事实与全部哈希为**【实测】**——均已在 §13 独立核验，本节引用之，不新增任何执行。
- **裁决**【父会话记录】：watchdog（会话 `ses_de35af54cffeMmen04X4l7tkxL`）返回 **GO**——按 §12.3 **原口径该门不通过**（4 处 `invalidate` 未列入允许清单，**原失败结论不改写**）；根据用户本会话明确确认，**仅此一次结果适用修订口径**（`specs/007-region-recording-controls.md:84` 已批准 `invalidate`），单次 compile-Red **判通过**。
- 通过所依据的唯一执行事实【实测，详见 §13】：恰一次 `cargo test -p screen-rec --lib region_border::b3_tests`、exit **101**、**44 errors 全部位于 `b3_tests.rs`**、**0 tests**（E0432 两 DTO＝1；E0599 `snapshot`＝21 / `preflight`＝12 / `commit_if_shown`＝6 / `invalidate`＝4）；原始 stderr SHA256 `0B08186BFB4CF9B212A7CAABC1D87CC60584DD21B43FB1385D4CDDD3B4979571`；当前测试文件哈希 `CC0D7A57FFCED271C5A57ED8EC44FFDE14EE8B3A1BA6954189D661697EED97FF`（106,009 B / 2,884 行）。
- 边界（不得扩大解释）【父会话记录】：
  - **不能重跑**；本裁决仅适用本次唯一执行；**混合工作树非纯 007**，`commands.rs` 009A 漂移**未豁免**；
  - **8 tests 从未执行**——本裁决**不是测试/行为通过**（compile-Red 仅为预期失败的编译门）；
  - S1/S2 仍 **SOURCE ONLY/PENDING**；**三次写预算与旧 STOP 保留**、不重置；
  - **未授予 Green/生产/真实运行/提交**；后续需**另行用户授权及方案评审**。

### 验证记录（2026-11-28 实测追加）

- 追加范围：仅在 §13 末尾追加 §14（含本验证记录）；既有 1–412 行内容未改写、未删除。追加前本文件 53,678 B / `4EE0ED2100A7F9DBEFD9FCE581745B45A18FB4314700941BA106AD5BDB7B25EB`；最终哈希由读回验证方读取时计算，本节不写自引用哈希。
- 追加后复测【实测】：`b3_tests.rs` 仍 `CC0D7A57…D97FF` / 106,009 B / 2,884 行；其余保护文件（region_border.rs C57D892E…、commands.rs 63E536B6…、PRD/SDD/计划/正式复审/恢复提案/009A 证据）与写入前观测一致；git status 仍 99 条。读回 §14 与预期一致。
- 本会话未运行 cargo/编译/测试；未修改其他文件；本节不新增任何执行，裁决所引执行事实全部来自 §13 已核验证据。
