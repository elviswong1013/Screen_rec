# 009A v9：提交后停止扫描与发布

v8 的单条提交轨迹已通过独立终验。本文与 `expected-v9/stop-publish.json` 是下一条收窄轨迹：**只验证提交后的停止扫描、发布与收尾**。v4–v8 文件保持冻结。

## 范围

沿用 v8 的前 8 步（视频连接、种子、合格新帧、音频连接、音频激活、部分重叠音频包、提交、推进）。提交后依次登记：`publish`、`stopAll`、`publish`、`stopAll`、`finalize`、`finalize`、`advance`。单路 `r0`，不再扩展多路。

不包含提交前停止、真实 WGC/FFmpeg、真实调度或内容同步；回归与确定性按 V9-5 验收，不因本行排除。

## 观测协议

沿用被动接收器。模型只发出连接请求、媒体写入、停止、失败返回、成功回执；本阶段新增两个观测通道：

- `published`：模型在 `publish` 输入时调用 `onPublish(routeIds, state)`，检查器记录 `[当前时刻, routeIds, state]`。`state` 只能来自模型自身的槽位状态，不得由 case ID 或输入名推断。
- `requested`：模型在 `stopAll` 输入时调用 `onStopScan(routeIds)`，检查器记录 `[当前时刻, routeIds]`。扫描范围只包含**仍为 recording** 的已提交槽；已 stopping 或未提交的路不得进入。

`publishedMedia` 由模型内部计数并在快照中导出；`finalize` 只把计数从 0 变 1 一次，重复登记不叠加。`slot` 为模型内部状态，随快照导出；这里的 `slot` 指本路生命周期状态，与帧槽索引无关。

两个日志由检查器按当前逻辑时刻独占、追加并复制参数；`routeIds` 必须是数组。每次 `stopAll` 恰回调一次，即使结果为空也追加 `[10115,[]]`；日志不得被模型快照覆盖或补写。

模型不得读取 case ID、未来事件或期望；每次只送一个输入，立即采样，首错后不再送后续输入。

## 语义

- 提交后槽位应为 `recording`；现有 JSON 自第 9 步起断言 `slot`，提交时点的槽位由驱动在第 7–8 步直接断言，不依赖第 9 步回读。`admission=free`、`terminal=null`、`routeHeld=["dir"]`、`routePending=["pipe"]` 保持不变。
- `publish` 反映**当前**槽位状态，不得晚发旧状态：第一次为 `recording`，`stopAll` 之后的第二次为 `stopping`。
- `stopAll` 只把仍为 `recording` 的槽置 `stopping`，并在同一登记内发出扫描结果；重复 `stopAll` 对已 `stopping` 的槽返回空扫描，不重复计入 `requested`。
- `finalize` 使 `publishedMedia` 从 0 变 1，恰一次；重复登记不叠加。
- 全程 `terminal=null`、`returns=[]`、`stopHeld=[]`；`okReply` 第 1–6 步为空，第 7 步 `commit` 起恒为 `[[10110,["r0"]]]`，提交后启动侧不再回收。

## 验收条件

| 编号 | 必须实际观察到的结果 |
|---|---|
| V9-1 发布反映当前状态 | 第一次 `publish` 为 `[10112,["r0"],"recording"]`；`stopAll` 后第二次为 `[10114,["r0"],"stopping"]`；不得出现晚发的旧 `recording`。 |
| V9-2 扫描只含可停槽 | 第一次 `stopAll` 的 `requested` 含 `["r0"]`；第二次扫描的**本次结果**为空数组，累计日志追加 `[10115,[]]`；`slot` 变为 `stopping` 后不再变回。 |
| V9-3 收尾恰一次 | 首个 `finalize` 后 `publishedMedia=1`；重复登记仍为 1。 |
| V9-4 提交态不变 | 从第 7 步 `commit` 完成起：`committed=true`、`admission=free`、启动侧 `held/pending/outstanding` 为空、`routeHeld=["dir"]`、`routePending=["pipe"]`、`terminal=null`、`returns=[]`；提交前 `okReply=[]`，提交后保留唯一成功回执。 |
| V9-5 回归与确定性 | 既有九条轨迹仍全 PASS；两次运行 `raw/report-v9.json` 逐字节相同；三项负对照均 exit 1。 |

## 负对照

1. `stopAll` 后 `publish` 仍报 `recording`：commit 后的第二次 `publish` 应失败。
2. 重复 `finalize` 使 `publishedMedia` 叠加为 2：第二个 `finalize` 步应失败。
3. `stopAll` 把已 `stopping` 的槽再次计入扫描：第二个 `stopAll` 步的 `requested` 应失败。

## 停止条件

先保留最短失败前缀并修实现，不改期望。若检查账本身允许相反实现，停止该例并报告最短冲突轨迹。语义复核失败只允许一次有界修订；再次失败即停止。

## 预算与形状映射

- `check.mjs` 在 v8 终验时为 277 行，是 v9 实现前的既成事实，合并了原 `checks/` 职责。本阶段**修订上限为 ≤350 行**；若 v9 完成后仍超出，立即停止并报告。`model.mjs` 维持 ≤450 行。
- 本阶段新增观测与基线检查账的形状映射在此声明：`requested` 对应基线提交后 `cancel` 的 `out.requested`，在驱动侧加时刻后追加到日志；`published` 对应基线 `out.published={r,state}`，投影为 `[时刻,["r0"],state]`；`publishedMedia` 与 `slot` 来自模型快照，分别对应基线 `products.published_media` 与 `slots` 中 `r0` 的 `state`。本阶段不改基线规范形状，只在驱动侧把单步输出加上时刻后累计成日志。
