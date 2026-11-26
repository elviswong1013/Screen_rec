# 009A 阶段 1 独立语义复核记录

- 日期：2026-11-26。
- 复核角色：`plan-reviewer`。
- 复核会话：`ses_de9649915ffenTlZ4l5IN3JsvA`。
- 结论：**APPROVED**。
- 范围：仅已批准后续方案的阶段 1 四点文档收口，不是 SDD 正式评审，不授权阶段 2 实现。

## 四点结论

1. **提交准入与资源移交**：START-03 只规定可观察结果，不固定锁内步骤顺序。Stop 首次能扫描到新槽时，停止责任已随路移交；唯一成功回执发出时，移交完成且准入已释放。
2. **提交后扫描与发布**：START-05 与 T-S10 一致，`requested` 以入槽为准；停止后发布反映当前槽位，不晚发旧 `recording`。
3. **收尾恰一次**：同一路成功收尾计数为 `0 → 1 → 1`，重复 finalize 不叠加。
4. **接收器复制参数**：`onPublish` 与 `onStopScan` 先复制 `routeIds` 再记录；回调后修改原数组、历史日志不变是待 TDD 验证的断言，不冒充 spike 已证结果。

## 证据边界

- v8 仅验证已就绪夹具成功提交时的回执、准入与资源归属；v9 仅验证提交后 publish/stopAll/finalize。
- 未达 D_READY 拒绝提交、提交后批次取消或期限到期、真实锁内调度、双通知未送达窗口、T-S07 多路回收均未声称由 spike 十条轨迹验证。
- 原基线为 59/61；用户明确批准两份文档例外后，更新基线为 61/61。例外记录：`docs/evidence/009a/baseline-exception-approval-2026-11-26.md`。
- 原 spike 计划的“只新增两个目录”适用于 spike 本身；本阶段 `docs/evidence/009a/` 文件是后续文档收口的审计证据，不是产品实现。

## 复核时证据

- SDD：`specs/009a-source-aspect-output.md`，98121 bytes，SHA-256 `4D80469147468775AE735592D1E7CC2EE49E72F9D19ACD75DEE13D39D23F3196`。
- 迁移提案：`docs/reviews/009a-milestone-a-contract-migration-proposal-2026-11-24.md`，60194 bytes，SHA-256 `AFE53ECCC747428F05A607DFFC6C7F7A6F9D4B7E6E5AB2F696A1A47BF28DC8ED`。
- `check.mjs` 连续两次 10 PASS，报告 SHA-256 `D31A95B4C22EDD0A153F17C692908B2EBA705800EA85F5B5313FC94BAE748FD0`。
- 树摘要：624 paths，SHA-256 `4329E15A5489C81BFB2F50147565022679CC2DA4F67209DCF14DDC5042AA5DE5`。
