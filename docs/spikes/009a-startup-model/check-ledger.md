# 009A 启动契约模型：检查账 v2 修订稿

Created: 2026-11-25  
Status: v1 独立复核 NEEDS REVISION；v2 复核候选（实现门关闭）。  
机器可读期望：同目录 `expected/` 下的 `arbiter.json`、`ui.json`、`enc.json`、`admission.json`、`supply.json`、`map.json`。期望值只来自下列来源，不从模型实现推导。

## 0. 约定

- **来源标注**
  - `conv§n` = 契约模型 v1（`docs/reviews/009a-startup-contract-convergence-2026-11-24.md`）第 n 节；`Xn` = 其 §13 反例编号。
  - `DR-n` = 契约模型方案审核第 n 项（`design-review-contract-model-NEEDS-REVISION.md` §阻断与主要缺口）。
  - `NR-P0-n` = SDD v4 正式评审新发现 P0 第 n 条（`formal-review-version4-NEEDS-REVISION.md` §3）。
  - `V4-…` = SDD v4 已闭合裁决（不得回退）。
  - `✥ path:line` = 只读源码观察。
- **DR-1 优先于 conv§3.1**：conv§3.1 规定事件携带"实际完成时刻"，DR-1 判定不可实现。本账一律以**登记时刻**为事件时间，模型输入没有"物理完成时刻"字段。
- **六类**：可穷举 / 脚本场景 / 静态清单 / 仅文档 / 需真实运行 / 需编译。
- **数字默认值**：PH-02 = 75 s；PH-03 路 = 3 s、批 = 6 s；PH-04 = 8 s；PH-05 = 5 s；fps = 30；admit 时刻 = 0。
- 每条检查的可观察结果以 JSON 为准；本文件定义接口与规则，JSON 引用规则编号。

## 1. 来源索引与追溯（AC-1）

| 来源 | 对应检查 | 类别 |
|---|---|---|
| DR-1 TIME 原子登记 | I4, I8；T1–T7；MX4, MX5, MX7, MX8；F1–F4 | 可穷举 + 脚本 |
| DR-2 区域谓词拆分、ContentSize 与 TryGetNextFrame 边界 | O7, O8, O9, O13–O18；F4 | 脚本 + 可穷举 |
| DR-3 B-ready 原子、PH-05 局部 | T1, T2, P3, MX8；H3a–H3i；F2b | 可穷举 + 脚本 |
| DR-4 探测 typed、I/O 优先、清理不覆盖、EXACT 首败即止 | E1–E12；ENC 真值表 24 行 | 可穷举 + 脚本 |
| DR-5 D 供数顺序 | S1–S11 | 脚本 |
| DR-6 D 站点 typed 结果 | X13（13 站点）；MAP 清单 | 脚本 + 静态清单 |
| DR-7 OWN 整批回滚 | I6；T5, X14 | 可穷举 + 脚本 |
| DR-8 UI 重查独立、正例保留 | U 系列；UI 穷举 U1–U6 | 可穷举 + 脚本 |
| DR-9 独立截图 CDP 入口 | D-3 | 仅文档 / 需真实运行 |
| DR-10 测试补项 | 分散到上述各项；逐项映射见 §8 | — |
| NR-P0-1 首个匹配观察的登记点 | O1, O2, O3, O17；I5；F1 | 脚本 + 可穷举 |
| NR-P0-2 PH-03 同刻与迟到就绪 | T1, P1–P7；MX8 | 脚本 |
| NR-P0-3 UI 选择实例、档位、取消复位 | U-X7, U-X8, U-X9, U-S3 | 脚本 + 可穷举 |
| NR-P0-4 EXACT 未定义 | E2, E3, E10, E11 | 脚本 |
| NR-P0-5 D 站点码冲突 | X13；MAP 清单 §7 | 脚本 + 静态清单 |
| NR-P0-6 清理与整批回滚互斥 | X14；I6 | 脚本 + 可穷举 |
| NR-P0-7 首个 CFR 种子与 001 时间轴 | S3、S5、S6、S9；R-1 内容同步 | 脚本 / 需真实运行 |
| V4-START-01 准入优先级与 GEO-04 | AD 真值表 | 可穷举 |
| conv§11 OUT 按阶段产物保证 | I1, I2；M1, M3, M4 | 可穷举 + 脚本 |

## 2. 仲裁器接口契约（规范性）

模型模块零 `import`。两个纯函数，输入相同则输出相同：

```
createBatch(cfg) -> state
register(state, event, now) -> { state, out }     // state 视为不可变，返回新 state
snapshot(state) -> 公共快照                       // 只读视图，供不变量与期望比较
```

### 2.1 配置 `cfg`

| 字段 | 含义 | 默认 |
|---|---|---|
| `routes[i].kind` | `window` / `monitor` / `region` | 必填 |
| `routes[i].expected` | Start 携带的 `{w,h}`，或 `null` | `null` |
| `routes[i].parent`、`routes[i].crop` | 区域基线：父整帧原生尺寸、`{x,y,w,h}` | 区域必填 |
| `routes[i].audio` | 音轨数 | 0 |
| `routes[i].fps` | 仅供数模块使用 | 30 |
| `startAt` | `B` 或 `D` | `B` |
| `dReady` | 仅 `startAt:'D'`：是否已全路 D_READY | `true` |
| `deadlines` | `{ph02, route, batch, probe, connect}` | 75, 3, 6, 8, 5 |
| `dispatch[i]` | 第 i 路 dispatch 时刻，只用于定位期限 | 0 |

**初始状态**

- `startAt:'B'`：阶段 B；无观察；`bready` 全 false；获取物 = 每路一个捕获会话 `cap{i}`；`files_created = probe_artifacts = published_media = 0`；`recipe_written = false`；准入 `held`。
- `startAt:'D'`：已有观察（整帧 1920×1080，区域取 crop），全路 B-ready。`dReady:true` 表示视频与全部请求音轨均已供数，T0=0；`false` 表示每路尚无 T0、没有供数或连接，必须从头握手。夹具资源为 `cap0..n-1,probe0,dir0,pipe0`；目录/管道等计数是夹具资源记账，不是 Windows 文件创建证据。

### 2.2 事件

| `t` | 字段 | 含义 |
|---|---|---|
| `frame` | `r`,`w`,`h` | 窗口/显示器可信帧（两轴为正） |
| `frame` | `r`,`pw`,`ph` | 区域可信帧的父整帧原生尺寸 |
| `unreadable` | `r` | 不能取得可信元数据 |
| `readerr` | `r` | 真实取帧/读取错误 |
| `closed` | `r` | Item `Closed` |
| `watch` | `r`,`fact` | `enum_failed` / `key_missing` / `geometry_changed` |
| `openfail` | `r`,`kind` | `consent` / `target` / `failed` |
| `freezerej` | `r` | 冻结构造被 GEO-01 拒绝 |
| `seedfail` | `r` | 几何种子分配/转换失败 |
| `ready` | `r` | readback 完成 → B-ready 登记 |
| `acquire` | `kind`,`r?` | `probe` / `dir` / `pipe` / `sidecar` / `final` |
| `probestart`、`probeok` | — | 探测开始 / 成功结束 |
| `cfail` | `code`,`ridx` | C 阶段批次级失败（来自 ENC 模块） |
| `cpassed` | — | C 探测全部通过 → D |
| `t0` | `r` | 视频管道连接完成，记录该路 T0 |
| `vframe` | `r`,`ts` | T0 后到达的帧；`ts` 可为 `null` |
| `connstart`、`connected` | `r`,`k` | 第 k 条音轨开始连接 / 连接完成 |
| `rready` | `r` | 该路 D_READY 事实 |
| `dfail` | `r`,`site` | D 站点失败，站点名见 §3 R16 |
| `cancel` | — | Stop 在未提交批次登记取消 |
| `commit` | `conflict?` | 进入提交临界区 |
| `publish`、`finalize` | `r` | 槽状态发布 / 该路媒体收尾 |
| `startreturn` | — | Start 调用返回 |
| `release` | `id` | 某获取物证实释放 |
| `tick` | — | 纯期限采样 |

### 2.3 输出 `out`

| 字段 | 出现条件 |
|---|---|
| `reply` | `commit` 成功：`{ok:true, route_ids}`；`startreturn` 且有未提交终局：`{ok:false, code, route_indexes, rows?, cleanup_pending}`；其余 `null` |
| `requested` | 仅 `cancel` 事件：本次扫描纳入的已提交槽 id，升序 |
| `published` | 仅提交后的 `publish`：`{r, state}`，`state` ∈ `recording` / `stopping` |
| `rejected` | 事件被拒的原因码；无则 `null` |
| `dropped` | 帧被丢弃的原因：`no_ts` / `pre_t0` / `not_first`；无则 `null` |
| `route_local` | 提交后的源事实：`{r, code}` |

原因码全集：`barrier`、`wrong_stage`、`no_observation`、`already_ready`、`already_t0`、`no_t0`、`duplicate`、`not_started`、`not_ready`、`not_committed`、`not_terminal`、`already_committed`、`already_returned`、`terminal`、`post_commit`。

### 2.4 公共快照

`stage`（`B`/`C`/`D`/`COMMITTED`/`ABORTED`/`IDLE`）、`committed`、`terminal`、`observations[i] = {dims:[w,h]|null}`、`bready`、`rready`、`vsupply`、`products{files_created, probe_artifacts, published_media, recipe_written}`、`acquisitions[{id, owner, kind, released}]`、`outstanding`、`admission`（`held`/`free`）、`slots[{id, state}]`。

`terminal = {code, route_indexes, rows|null, source, stage}`；`source` ∈ `event` / `ph02` / `batch` / `route` / `ph04` / `ph05`，`stage` 为终局写入时批次所处阶段。

## 3. 裁决规则

| # | 规则 | 来源 |
|---|---|---|
| R1 | 每次 `register` 是一次原子登记。`now` 是登记时刻；模型不接收任何完成时刻。 | DR-1 |
| R2 | 已提交走 R14；已有终局走 R15；否则先采样 R3/R4。若本登记写入期限终局，同一登记的剩余处理走 R15；没有到期才接纳当前启动事实。 | conv§3.2, DR-1 |
| R3 | PH-02 自准入 75s；B 路自 dispatch 3s，批自首次 dispatch 6s；C 每个探针自开始 8s，总计自预检开始 48s，候选清理计在总计内；D 的**视频及各音轨**连接均从对应 connect 开始计 5s。`deadline <= now` 即到期，先取最早绝对时刻，同刻全局 > 阶段/批次 > 路；C 两个局部同刻均为 ERR-08。D 按批内路序、输入顺序发起连接，合法轨迹最多一项 PH-05 在途，不以遍历下标打破并列。 | V4:344–347,441–445；conv§5；DR-3 |
| R4 | 期限终局：PH-02 → `E_START_TIMEOUT`/None；批 → `E_START_TIMEOUT`/全部未 B-ready 路升序；路 → `E_START_TIMEOUT`/同刻到期且未 B-ready 的路升序；PH-04 → `E_ENCODER_PROBE_TIMEOUT`/None；PH-05 → `E_START_FAILED`/[r]。终局记录含 `source` 与当时阶段。 | conv§5, DR-3 |
| R5 | 触发期限的事件不作为成功或新失败：只参与清理、停止扫描或返回。迟到的 B-ready、连接成功、探测成功只作清理输入。 | conv§3.2, NR-P0-2 |
| R6 | `cancel` 且终局槽为空 → `E_START_CANCELLED`/None，`requested = []`。后到的取消不改终局。 | conv§3.2, X5 |
| R7 | `frame`：区域先过守卫（`pw,ph` 等于父基线且 crop 在界内），失败 → `E_TARGET_LOST`/[r]。通过后登记观察：窗口/显示器取 `w,h`，区域取 crop 的 `w,h`。登记不等 B-ready。 | conv§4.1, NR-P0-1, DR-2 |
| R8 | 首个观察登记时：仅当 `expected` 非空且不等于观察尺寸 → `E_START_SIZE_MISMATCH`/None，并封存 rows。其后（提交前）：窗口/显示器新正尺寸不同于已登记 → 同上，rows 用新尺寸；尺寸相同 → 无事。 | conv§4.1, §4.3 |
| R9 | rows 与请求 routes 同序同长：已登记的路 `{observed:true,w,h}`，未登记的路 `{observed:false, reason:'E_MEASUREMENT_UNAVAILABLE'}`。封存后不再变。 | conv§4.2, X1, X2 |
| R10 | `ready` r：需要该路已有观察，且尚未 B-ready；登记 B-ready 与撤销该路期限在同一登记内完成。全路 B-ready → 阶段 C。 | DR-3 |
| R11 | 守卫表：`closed` → `E_TARGET_LOST`/[r]；`watch` 的 `key_missing`、`geometry_changed` → 同，`enum_failed` → 无事；`readerr` → `E_CAPTURE_FAILED`/[r]；`openfail`：`consent` → `E_CONSENT_DENIED`，`target` → `E_TARGET_LOST`，`failed` → `E_CAPTURE_FAILED`，均 [r]；`freezerej` → `E_RESOLUTION_UNSUPPORTED`/[r]；`seedfail` → `E_CAPTURE_FAILED`/[r]；`unreadable` → 无事，不撤销已有观察或 B-ready。`freezerej`、`seedfail`、`ready` 在该路无观察时拒绝 `no_observation`。 | conv§4.3, §8, DR-2 |
| R12 | 屏障：`acquire probe` 仅阶段 C；其余 `acquire` 仅阶段 D；阶段 B 一律拒绝 `barrier`。`commit` 仅阶段 D 且全路 `rready`，否则拒绝 `not_ready`。 | conv§2.1, §11 |
| R13 | `commit` 成功：全部槽插入为 `recording`，`recipe_written = true`，准入释放，`reply = {ok:true, route_ids}`。`conflict:true` → `E_INTERNAL`/None，零插入。 | V4-提交, conv§8 |
| R14 | 提交后：`cancel` 仅纳入仍可停止的槽并置 `stopping`；`publish` 取槽当前状态。`Closed` 或区域守卫失败仅停所属路，`E_TARGET_LOST`；窗口/显示器**异比例**帧仅停所属路，`E_SOURCE_ASPECT_CHANGED`。同比例恢复与低于冻结输出按既有 NAT-05/06，未携带冻结输出的夹具不判此分支。`finalize` 只计一次；启动事务不再进入批终局。 | V4:337,354,378–381；conv§4.3、X6 |
| R15 | 已有或刚写终局：`ready`、`frame`、失败及其他完成通知作迟到事实，不接受进展，`rejected=null`，不改终局；主动的 `commit/acquire/publish/finalize` 拒绝 `terminal`。`cancel` 扫描可停的已提交槽（空世界 `[]`）。释放证明按 ID 幂等登记，最后一个证明立即释放准入；清理错误本身不更改证明状态。`startreturn` 只返回一次，以当下 outstanding 决定 `cleanup_pending`。PH-06 是最长 2 秒而非必须等待 2 秒，时间起点是首次失败信号，不随清理事件重置。 | conv§9, X14, NR-P0-6；V4:445 |
| R16 | D 站点均带当前路：[端点失效、环回不可用、采集失败] 分别为 `E_TARGET_LOST`、`E_LOOPBACK_UNAVAILABLE`、`E_CAPTURE_FAILED`；连接失败、建目录/写清单/建管/spawn 录制进程为 `E_START_FAILED`；音频写线程、route worker 创建失败为 `E_INTERNAL`。首写、提前退出、CFR 线程见 OPEN-D，不能计入已定码。 | conv§8, DR-6, X13 |
| R17 | `cfail` 仅阶段 C：终局码与下标原样透传。 | conv§6.3 |
| R18 | `videoConnectStart` 启动 PH-05；`t0` 是视频已连上的登记并在同一登记撤销期限。既有脚本首条 `t0` 可视为进入时瞬时连上。`vframe` 依次判无 T0、无 ts、早于 T0、已开始视频供数；`not_first` 仅表示不再触发启动，不声称媒体运行期丢帧。音轨 `connstart→connected→supplying`，`connected` 撤销该轨 PH-05；`supplying` 才开放下一轨。`rready` 必须视频与全部请求轨都开始供数。仅对照 H3i/S2b 允许先等音频。 | conv§7, DR-5；V4:347,444 |

**输入域与夹具协议**：ID、`rejected` 字符串、`null`、计数器、秒记谱、数组排列及局部状态名均为可观察接口约定，不计作产品要求。有效输入按非递减登记时刻，路号须存在；未 dispatch 的路不交付事实。先完成 R2，再按阶段处理：B 处理开会话/冻结/种子/ready；C 处理探测；D 处理逐输入握手；所有未提交阶段都允许取消、tick、已订阅的可信失效。重复 ready 已就绪 → `already_ready`；其余阶段不适用的请求不改变状态。获取动作与取得证明不同，清理时到达的已登记在途取得物不能漏清。正常释放可在终局前发生，但不能提前释放准入。X14 的 `cleanupTrace` 是模型输出，检查器断言两段集合（段内顺序只为夹具展示）：所有本批 stop 都早于首个 observe；集合都恰好覆盖健康兄弟与失败路，不含 external；不由检查器合成输出。

## 4. 安全不变量（对穷举族的每一步求值）

| # | 定义 | 来源 |
|---|---|---|
| I1 | 未提交 ⇒ `published_media = 0` 且 `recipe_written = false` | conv§11 |
| I2 | 终局时阶段为 B ⇒ `files_created = 0`、`probe_artifacts = 0`，且所有获取物的 kind 都是捕获会话 | conv§11, NR-P1-1 |
| I3 | `committed` 只能由 false 变 true 一次；为 true 后 `terminal` 恒为 null、槽数恒等于路数、阶段恒为 `COMMITTED` | conv§2.1, X6 |
| I4 | `terminal` 的 `code`、`route_indexes`、`rows`、`source`、`stage` 一经写入不变（未提交期间） | conv§3.1, DR-1 |
| I5 | 若终局由 `frame` r 触发且码为 `E_START_SIZE_MISMATCH`：`rows[r].observed = true` 且尺寸等于该帧；封存那一刻，`rows[i].observed = false` 当且仅当路 i 尚无观察；`rows` 长度等于路数 | conv§4.2, NR-P0-1 |
| I6 | 准入空闲 **当且仅当** 已提交，或已失败且本批最后一个在途获取物已证实释放。检查器从获取登记与释放证明独立记数；清理报错既不是释放证明，也不自动等同于仍持有。 | conv§9.5, NR-P0-6 |
| I7 | 每个终局恰有一个码。事件触发的终局：码与下标等于事件映射；期限触发的终局等于 R4，其中路/批期限的下标集合必须等于检查器按配置独立算出的集合。`route_indexes` 非空时升序、无重复、在范围内 | conv§5, §8, NR-P0-2 |
| I8 | 期限触发的终局写入后，任何迟到的 `ready`、`connected`、`probeok`、`rready`、`commit` 都不改变终局、阶段（清理推进除外）与将返回的 `reply` | conv§3.2, NR-P0-2 |

**最小反例与预算**：每个时间模式共享相同长度层，先短后长，确定性字母序；固定前缀也计入深度。每条父前缀只扩展一次，每一次 `register`（包括被拒的登记）都计一步；根/设置步另计，不从根重放每个叶。F1 四个时间模式的非空前缀为 `4×(10+100+1000+10000+100000)=444440`；若改成重放导致超过 200 万步，即停该族。遇无法解释的首个反例即保存最短轨迹并停该族，不为凑失败数继续。

## 5. 检查清单

### 5.1 仲裁器脚本场景（`arbiter.scenarios`）

| 组 | ID | 来源 | 验证点 |
|---|---|---|---|
| 期限仲裁 | T1, T2, T3, T4, T5, T6, T7 | DR-1, DR-3, X4, NR-P0-2 | 等号期限、未唤醒由无关登记采样、全局先行、释放与准入 |
| PH-03 集合 | P1–P7 | X3, NR-P0-2 | 批与路同刻、错时 dispatch、迟到就绪 |
| 观察 | O1–O18，含 O15b/O16b | NR-P0-1, DR-2 | X1, X2、封存、GEO 次序、区域守卫、RegionWatch、错误边界 |
| 屏障与产物 | M1–M11，含 M9b；D-OBS、PH04-TOTAL | conv§11, conv§8 | 屏障、零文件、提交守卫、就绪守卫、冲突零插入、PH-04 |
| 取消/提交/发布 | X5, X6, X6b, X6c, X13（10 个已定站点；另 3 个为 OPEN-D）, X14, POST1 | X5, X6, X13, X14，NAT-04 | 空槽取消、提交后不回滚、不晚发旧状态、健康兄弟回滚 |
| PH-05 | H3a–H3i | DR-3 | 局部五秒直接失败、全局先到/同刻 |
| 顺序矩阵 | MX1a–MX8c | DR-1, DR-10 | 九对竞态两种次序各自的唯一结果（第九对复用 X6 系列） |

### 5.2 穷举族（`arbiter.families`）

| 族 | 配置 | 字母表大小 / 最大长度 | 时间模式 |
|---|---|---|---|
| F1 | B2：两路窗口，r1 带预期 | 10 / 5 | 全 1；全 3；全 7；从 1 递增 |
| F2 | D2：D 阶段已就绪 | 8 / 4 | 全 10；全 75；从 10 递增 |
| F2b | D1A：一路一带音轨，8 s 时已开始连接 | 5 / 4 | 全 12.999；全 13；全 13.001；从 8 递增 |
| F3 | P3：三路，dispatch 0/3/3；固定先登记 r0 匹配并于 2 就绪 | 8 / 5（加前缀共 7） | 全 3、5.999、6、6.001；从 3 递增；另用 BATCH-DISTINCT 区分两集合 |
| F4 | BR2：区域 + 带预期窗口 | 10 / 4 | 全 1；全 7；从 1 递增 |

每个族对每一步求值 I1–I8。F3 另加 R4 的下标集合精确比对（I7）。

### 5.3 其他模块

| 模块 | 检查 | 类别 |
|---|---|---|
| 供数 `supply` | S1–S11、S2b、Q1-POS/ZERO；日志与 SA–SF | 脚本 |
| UI `ui` | U-X7、U-X8、U-X9、U-POS、U-R1–R3、U-S1–S6、responseOwnershipCases；穷举 U1–U6 | 脚本 + 可穷举 |
| 编码 `enc` | 6 条分区，24×4 组候选输入按 domain 区分；E1–E14（E8/E8b、E11a/b）、gateCases | 可穷举 + 脚本 |
| 准入 `admission` | 桌面 2⁵×2²、托盘 2³×2 全组合 | 可穷举 |
| 站点 `map` | 56 处提及清单 + 引用面交叉核对 | 静态清单 |

## 6. 其他模块接口

### 6.1 供数 `runSupply(sc) -> { log, outcome }`

`sc = { t0, seed?, frames:[{arrive,ts}], audio:[{dur,activation?}], fps, ph02?, order? }`。`log` 为 `[at, ev, args?]`，`ev` ∈ `t0`、`vframe`、`connstart`、`connected`、`supplying`、`rready`。

协调器顺序（DR-5）。JSON 的十进制秒仅为记谱；输入和期望日志的每个时间各自先转为整数毫秒，再做差、槽映射及仲裁。正例 T0 均对齐帧槽，不据此裁定非对齐边界。夹具 `activation` 是连接完成到首次供数的延迟，默认零；两次登记即便同刻，仍有先后。

1. `t0` 时刻发出 `t0`。
2. 等合格帧：`ts !== null && ts >= t0`。同一时刻成批到达的帧按 `ts` 升序取最早的一个，不按回调顺序。
3. 首个合格新帧：发出 `vframe {ts,fill}`。当前对齐夹具的空槽数 = `floor((ts_ms-t0_ms)*fps/1000)`；断言补写前缀与新帧自身的槽不重合。`seed` 即使带有效时间戳也永不入媒体。
4. 此后才开始第 0 条音轨：`connstart` 后经过 `dur` 登记 `connected`，再经过 `activation` 登记 `supplying`；下一轨只能在上轨 `supplying` 之后开始。S6 以 48kHz 的半开样本区间核对此前的静音槽。
5. 视频和每条请求音轨都开始供数后才发出 `rready`；零音轨只需视频。

SA–SF 用 `supply.json:properties`；主设计要求记录存在、次数与日志序号齐全，不能通过省略全部日志使先后关系平凡成立。S2b 的前提是对端在视频开始供数前不会打开音频输入，是单列对照。

**对照模式** `order:'naive'`：T0 一到就启动 a0 的连接期限，不等首个合格帧。它不是设计，只用来呈现互等的后果（S2b）。已接受的帧之后到达的更早时间戳帧按既有迟到规则丢弃，不产生第二个 `vframe`（S11）。

**集成**：把日志按登记时刻回放进仲裁器；结局为终局时再登记一次 `tick`。期望见 `supply.json` 的 `integration`。

### 6.2 UI `createUi(cfg)`、`uiEvent(state, ev) -> { state, out }`

公共状态：`tier`、`planKey`（= tier + 有序目标键）、`selInsts`（有序选择实例 id，从 1 起）、`displayQueryId`（从 0 起）、`rows`、`busy`、`pendingVid`（挂起的校验请求 vid，从 1 起）、`refusedKeys`、`invokeCount`、`appliedCount`。`cfg = { tier, rows, noticeConfirmed? }`；初始选择由场景的 `selected` 给出。

`out = { invoke:{planKey, selInsts, queryId, tier}|null, notice, rowsReplaced:bool }`；`notice` ∈ `confirm`、`requery`、`mismatch`、`refused`、`error`、`null`。`appliedCount` 在回执的计划实例仍等于 invoke 快照时递增（包括静默的取消）；被丢弃的回执不计数。

| 事件 | 规则 | 来源 |
|---|---|---|
| `select{key}` | 未选中才追加新实例；已选中无事 | conv§10.1 |
| `remove{key}` | 移除该选择。之后同键重选是新实例 | conv§10.1, X7 |
| `tier{tier}` | 改档。告知签名含 tier，旧确认失效 | conv§10.2-2, X8 |
| `ack` | 把当前展示的告知记为已确认；以 `ack` 开始的脚本前置即“当前签名的告知已展示”。 | conv§10.2-1；夹具前置 |
| `click` | 需要告知且未确认当前签名 → 只展示告知（`confirm`），不进入忙碌。已在忙碌 → 无事。否则进入忙碌，冻结快照 `{planKey, selInsts, queryId, sig, rows}` 并发出独立校验请求（新 vid）。**不改** `planKey`、`selInsts`、`displayQueryId` | DR-8, NR-P0-3 |
| `vresp{vid, rows}` | 只处理当前挂起的 vid。身份（planKey、selInsts、queryId、sig）未变且行全同 → 发出 invoke。身份未变但行不同 → 以新行替换显示行，`notice = requery`，退出忙碌，复位确认，不 invoke。身份已变 → 丢弃，不改行，退出忙碌，复位确认，不 invoke | DR-8, X7 |
| `sresp{ok, code, rows, ridx}` | 只消费对应的未答复 invoke；旧/重复响应不结束其他调用。成功按实例删除「快照中已启动 ∩ 当前仍存在」，即使当前计划键已变，也不删后来新增或重选的实例。按行失败另判当前计划实例：一致才贴 ERR-05 行或标 ERR-07 的下标；不一致则丢弃。取消静默且不改行，其他错误只提示。消费本次调用后都退出忙碌并复位确认，包括成功。 | V4:423–425；conv§10.3, X9 |
| `refresh{...}` | 发出新查询实例：`displayQueryId` 递增，旧计划实例即刻失效 | conv§10.1 |
| `planresp{queryId, rows}` | 仅当 `queryId` 等于当前 `displayQueryId` 才替换显示行 | conv§10.1 |

UI 不变量（检查器在公共状态上求值）：

- **U1** `click` 与身份已变的 `vresp` 不改变 `planKey`、`selInsts`、`displayQueryId`。
- **U2** 发出 invoke ⇒ 其快照的 planKey、selInsts、queryId、tier 与检查器在发起校验的那次 `click` 之后记录的值相等，且期间未被任何事件改变；该 `vresp` 的行与记录的行全同。
- **U3** 按行失败产生的行或拒绝标记差分只准出现在当前计划实例等于 invoke 快照时；检查器保留独立的行副本逐字段比对。成功走 U4。
- **U4** 成功回执移除的实例集合 = invoke 快照的选择实例 ∩ 当前仍存在的实例。
- **U5** 一次实际点击至多 invoke 一次；消费相符的最终响应后退忙、复位确认；无主、重复及较旧调用的响应不得改变当前忙碌/确认。挂起的校验成功 invoke 后保持忙碌直到 Start 回执。
- **U6** 校验期间实际改变档位、选择实例或显示查询实例才使快照失效；设置相同档位、重复选择、删除不存在的目标均为无变化。旧确认不跨档位。

穷举：13 个事件模板、长度 ≤ 4。生成时深拷贝输入；无 pending 的 `$pending` 永不算匹配。`$diff` 切换当前被选行的 status（已 unsupported 则改回 ready）。重查相等只比同序被选行的 status/source_w/source_h；检查器在真实新 click 保存快照，以有序目标及 tier 独立构造键，不信任被测键。成功/取消后的复位用下一点击观测。JSON 中 R0/RD/R3 为夹具界面行的投影；ERR-05 完整 API-04 序列化形状 V4:240–254,269–278 另列需编译/真实 IPC。

### 6.3 编码 `createEnc(cfg) -> { state, out }`、`probe(state, outcome) -> { state, out }`

`cfg = { mode:'explicit'|'auto', name?, chain?, requests:[{route, tuple}], cache?, cachePolicy? }`。`requests` 按请求顺序给出每路的生产元组；模型按完整元组去重，保持首次出现次序，并记录使用该元组的路。Auto 默认候选链 `h264_nvenc, h264_qsv, h264_amf, h264_mf`。`cachePolicy`：`order_only` 只把缓存候选排到最前；`selected` 把缓存候选直接视为已选定、跳过通用初始化。

`outcome = { exit:'zero'|'nonzero'|null, io, timeout, tool_missing, cleanup_error }`。  
`out = { terminal:{code, route_indexes}|null, selected, next:{phase, candidate, routes}|null, cleanup_error, done, invalid }`。

判定域见 `enc.json:domain`。先走登记时间期限门（全局/局部）；未到期时工具定位失败即宿主 I/O；已启动进程的必需 I/O 与退出并见取 I/O。只有单独的非零退出按阶段分流。Auto 的通用非零必须等清理证实、期限仍允许才启动下一候选。不可同时发生的定位/进程事实、空输入和空请求只检验夹具，不算错误码分类通过。未定的 H8 两种策略只比较，不用两套输出证明任一策略正确。

真值表对 24 种结果组合 × 4 种阶段设置（显式通用、Auto 还有候选、Auto 最后候选、EXACT）全枚举。

码名：ERR-06 `E_ENCODER_SELECTION_UNAVAILABLE`、ERR-07 `E_ENCODER_PARAMETERS_REFUSED`、ERR-08 `E_ENCODER_PROBE_TIMEOUT`、ERR-09 `E_ENCODER_LAUNCH_IO`。

### 6.4 准入 `admit(world, req)`

桌面次序（V4:303–308,471）：先沿用既有逐路校验的首错（含显示器/区域零音源），再物理下限、量化下限、解析/边界、在途、未证实清理、登记。`invalid_config` 和零音源同时置位不用于推断旧校验组内部总优先级。被拒的请求登记/dispatch/文件/配方副作用均为零。核心区域零音源保持 `E_TARGET_LOST`。

托盘次序：`active_published` → `E_ALREADY_RECORDING`；`in_flight` → `E_START_IN_PROGRESS`；`cleanup_held` → `E_CLEANUP_PENDING`；无配方 → `E_NO_TARGET`；否则 `OK`。托盘请求不携带桌面校验字段。

v1 计数：桌面 2⁵×2²=128（不枚举 `has_recipe`），托盘 2⁴=16，共 144。该数只描述输入组合，不证明各既有校验之间有规范定义的总优先级。

## 7. MAP 静态清单

- **范围**：`crates/sr-pipeline/src/route.rs` 生产段（`#[cfg(test)]` 之前，✥ 第 3199 行起为测试段）所有 `RouteError::<变体>` 提及，共 56 处（构造 53、匹配模式 3）。
- **做法**：检查器重新扫描并比对 (行号, 变体) 多重集合。`A-migrate` 是 typed 分流改码，`A-payload` 是既有码的新结构化载荷，另列回滚、设计运行期、纯音频。旧代码没有批次下标。自动化只能确认命中、引用与清单完备性；逐站点语义需独立审查。运行期分类指设计归宿，不证明旧 worker 一定在批提交后才运行。
- **交叉核对**：对三个完整记号按文件逐记号计数，排除两 spike 子目录与忽略的生成物。静态取证域为补录基线的 621 个 git 可见文件：29 文件/48 命中，V=28/R=4/U=16。16 个 itests 的 V/R 共 23 处；它们的几何 fixture 文件虽已列入 §8.3，但该表不是旧错误断言迁移证明，报告应逐处附实际行号与对应 fixture 行或“未规定此错误站点”。
- `route.rs` 哈希与基线不符时，本项报告 `BLOCKED_SOURCE_CHANGED`，不计通过也不计失败。

## 8. 六类归档

| 类别 | 项目 |
|---|---|
| 可穷举 | F1–F4 及 I1–I8；ENC 真值表；准入真值表；UI 穷举 U1–U6 |
| 脚本场景 | §5.1 全部；S1–S11；U 系列；E1–E12 |
| 静态清单 | MAP 56 处；引用面交叉核对 |
| 仅文档 | D-1 `E_START_CANCELLED` 的文案与静默呈现（设计稿）；D-2 ERR-05 设计稿文案；D-3 独立截图 CDP 入口须含共用启动、导航、overlay 初始化（DR-9）；D-4 `specs/001` 历史实测原文不改 |
| 需真实运行 | R-1 ≤150 ms 内容同步验收；R-2 真实 WGC 帧时间戳与 ContentSize 行为；R-3 补槽的视觉结果；R-4 sidecar/ffmpeg 对 EXACT 元组的真实接受性；R-5 浏览器 CDP 场景 |
| 需编译 | C-1 Rust 变体改名对 16 个 itests 文件（23 处）与 007 阻断文件 `region_border_windows.rs:583` 的编译影响；C-2 `commands.rs:1613-1614` 映射修改后的单测 `:2261-2262`；C-3 `crates/sr-core/src/error.rs` 独立码表是否需要同步 |

DR-10 逐项映射：完成与登记错序 → MX4/5/7/8、I4/I8；期限等号 → T1、H3b；未唤醒 → T3；同刻不同集合 → P1–P7；健康兄弟与外部资源 → X14、I6；首帧失配"从未创建" → O1 + I2；探测退出与 I/O 并见 → E6；D 供数顺序 → S2、S6；预屏障数据 → S3；补槽只计一次 → S1、S9；无竞争 UI 正例 → U-POS；独立截图初始化 → D-3（仅文档）。

## 9. 开放裁决（模型只呈现差别，不替用户选）

**OPEN-D（DR-6）**：最短区分输入是「D，当前路 0，空终局槽、所有期限未到 → 首写失败 / 录制 sidecar 启动后提前退出 / 创建 CFR 线程失败」（三个独立的单登记）。三者均须留下唯一 typed 首因并带 `[0]`；DR-6 只点名这些站点，没有指定这三处具体码。现有终局不被清理结果覆盖。在有外部裁决前，报告为“下标可检查，确切码待裁决”，不可借用相邻站点码计通过。

| # | 问题 | 检查 |
|---|---|---|
| H8 | 进程级编码器缓存读作"已选定"还是"仅排序提示"（✥ `sidecar.rs:188-213` 现状直接短路） | E8 / E8b |
| Q1 | `wgc.rs:147` 的回退值是数字 0，与保留缺失值不同。若本路 T0>0，持续只有回退帧则等到 PH-02；T0=0 时，单凭 `ts>=T0` 无法区分回退与真实 0。模型不决定缺失时采用何种时钟。 | S4、Q1-POS、Q1-ZERO |
| Q2 | 区域实际尺寸被拒的既有码是 `E_ENCODER_UNAVAILABLE`（✥ `commands.rs:1614`、`route.rs:209`），新设计为 `E_ENCODER_PARAMETERS_REFUSED`；属既有可达路径的码变更 | MAP 交叉核对 |
| Q3 | 核心层区域零音源的 `route_indexes`：按路还是批级 None（✥ `route.rs:1976-1981` 在 `start_route_impl` 内） | MAP:1978、AD-CORE |
