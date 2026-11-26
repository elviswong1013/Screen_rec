# 009A R13 评审与批准记录

## 正式整体评审发现

正式整体评审对 R12 给出 NEEDS REVISION，要求修订以下九项：

1. D 阶段不得把 B 种子写入成品，T0 与供数开放边界必须唯一。
2. 首帧观察必须有确定登记点，早于比较、冻结和 readback。
3. START-05 必须有唯一到期时刻、优先级和下标集合。
4. D 阶段失败站点、错误码与 `route_indexes` 必须闭合。
5. 编码器 EXACT 元组和选定边界必须定义，旧别名迁移范围必须明确。
6. UI 确认与回执必须统一计划键、选择实例、查询实例和 tier 签名。
7. OWN-04/PH-06 释放证明与 002 REQ-17 回滚等待口径必须闭合。
8. A 截图正向回归必须有独立授权入口，Node/CDP/GUI 证据不得混用。
9. 历史复核工件与当前送审工件必须区分。

R13 复审继续要求：首个合格新帧先于 a0；事件时取仲裁登记时刻；PH-04/05 只定义期限起止、由 START-05 统一选择，C 完成转入 D 撤销总期限，ERR-08 只由仍生效 PH-04 产生；补目录/清单/首写/CFR 与 D 前置校验站点（EndpointInvalid/其他校验/System 默认端点三分）；C 阶段 I/O 与非零退出优先级；UI 普通刷新先匹配计划键与有序选择实例、重查按原发出序号晋升、同键重选后旧刷新在新查询在途时先到也不贴行且不推进实例、校验失败与结构化 StartFailure 分流、ERR-17 静默；002 以取得自有录制 sidecar 为两分支前置且均无迟到成品，外部占位固定在第一路同一预留成品路径并复核哨兵字节；CDP 截图场景可独立选择。

## 用户批准记录

- T0：用户在 OpenCode `question` 中选择“供数门开放（推荐）”。
- 到期仲裁：用户选择“范围类别优先（推荐）”。
- 基线例外：用户选择“批准两份文档例外（推荐）”，另见 `baseline-exception-approval-2026-11-26.md`。
- SDD 尺寸：用户选择“批准尺寸豁免（推荐）”，允许 R13 超过 97,690 B。

## 冻结快照

- `r13-specs-009a-source-aspect-output.md`：112603 bytes，SHA-256 `B927366E6AE48E26537786E8BFD52CDFD303D6720A26C3AB569BAC75BB1A838A`。
- `r13-migration-proposal.md`：64164 bytes，SHA-256 `71E9AD316EEBB468F8AC2C54A1EE289A366265B2E584A5EB32E986B60CC226C5`。

快照与当前 `specs/009a-source-aspect-output.md`、`docs/reviews/009a-milestone-a-contract-migration-proposal-2026-11-24.md` 逐字节一致。后续复审应以该冻结版本为准；任何后续修改都必须重新生成快照和摘要。
