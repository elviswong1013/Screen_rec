# 009A v8：单条提交轨迹

v7 的失败终局组合轨迹已通过独立终验。本文与 `expected-v8/commit.json` 是下一条收窄轨迹：**只验证提交成功**。v4–v7 文件保持冻结。

## 范围

沿用 v6/v7 的供数前缀：D 阶段已持有 `dir`，另有独立在途资源 `pipe`；依次经过视频连接、种子、合格新帧、音频连接、音频激活、部分重叠音频包。夹具声明该路已 D_READY，因此**不新增 `rready` 事件**；未就绪提交不在本阶段。

在 10110ms 登记一个 `commit` 输入，随后一次 `advance`。提交后的停止扫描、发布与收尾属 v9，不在本阶段。

不包含未就绪提交、槽位冲突、提交后停止/发布、真实 WGC/FFmpeg、真实调度、内容同步或 AC-10 之外的验证。`init.dReady=true` 只声明 10110ms 提交时就绪，不是初始运行状态；独立在途的 `pipe` 不是 D_READY 所需输入。

## 观测协议

沿用被动接收器。模型只发出连接请求、媒体写入、停止、失败返回；本阶段新增**成功回执接收器** `onStartOk(routeIds)`，检查器用当前逻辑时刻记录 `okReply=[[时间,routeIds], …]`（只追加的累计数组）。`routeIds` 的 `"r0"` 是夹具对路 0 的投影。模型不得读取 case ID、未来事件或期望；成功回执时间由检查器时钟记录，不能由模型补写。检查器在 `onStartOk` 被调用的当刻读取模型快照，须同时满足 `committed=true`、`admission=free`、启动侧 `held/pending/outstanding` 均空、`routeHeld=["dir"]`、`routePending=["pipe"]`；任一不满足该步失败。

每次只送一个输入，立即采样，首错后不再送后续输入。每一步都比较 `terminal`、`admission`、`held`、`pending`、`outstanding`、`stopHeld`、`returns`、`okReply`、`committed`、`routeHeld` 与 `routePending`。

## 提交语义

- `commit` 成功：`committed=true`，`admission=free`；启动事务资源移交到已提交的路，不再计入启动侧回收：启动侧 `held/pending/outstanding` 均为空，`routeHeld=["dir"]`、`routePending=["pipe"]`。直接丢弃 `dir` 和 `pipe` 不能通过。
- 成功回执恰一次，累计数组为 `[[10110,["r0"]]]`；失败通道 `returns` 保持空；`terminal` 保持 null。
- 提交后媒体内容不再变化；后续 `advance` 不产生新回执或返回。
- 提交前各步的供数、裁切、在途资源语义与 v6/v7 相同。

## 验收条件

| 编号 | 必须实际观察到的结果 |
|---|---|
| V8-1 供数与裁切 | 种子 S 不写；F 覆盖视频 `[0,4)`；首次实际视频写后恰请求一次 a0；激活后 `[0,4800)` 零值静音，包尾段为 49…96。 |
| V8-2 成功回执恰一次 | commit 步 `okReply=[[10110,["r0"]]]`；advance 步不变；此前各步为空；回执当刻完整提交态成立。 |
| V8-3 无失败终局 | 全程 `terminal=null`、`returns=[]`、`stopHeld=[]`。 |
| V8-4 准入释放 | commit 前 `admission=held`、`outstanding=["dir","pipe"]`；commit 后 `admission=free`、启动侧 `held/pending/outstanding` 均空、`committed=true`、`routeHeld=["dir"]`、`routePending=["pipe"]`。 |
| V8-5 回归与确定性 | 既有八条轨迹仍全 PASS；两次运行 `raw/report-v8.json` 逐字节相同；三项负对照均 exit 1：不发 `onStartOk` 在 commit 步 `okReply` 分歧；提交不移交资源在 commit 步 `routeHeld/routePending` 或 `admission` 分歧；先发 `onStartOk`、步末再释放准入并移交资源，在 commit 步 `admission` 或 `routeHeld/routePending` 当刻分歧。 |

## 停止条件

先保留最短失败前缀并修实现，不改期望。若检查账本身允许相反实现，停止该例并报告最短冲突轨迹。语义复核失败只允许一次有界修订；再次失败即停止。
