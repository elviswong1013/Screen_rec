# 007 B3 Actor Green 检查点

用户答复「可以，按照建议推进」。本次仅授权不同于 Red 作者的执行者修改 `src-tauri/src/region_border.rs` 的 Actor 策略部分；不改测试，不重跑 Red，不接桌面层，不提交。本记录由父会话维护，不属于 Actor 的代码写域。

方案复审 `ses_ddc9ae86cffeaQX76hdpOXCwlM`：APPROVED；开工检查 `ses_ddc9ae866ffe6nbn9hb0m2Fky0`：有条件 GO。开工前已保存原文件 `C57D892E…D8033909` 及 674 个工作树文件的 SHA-256，tracked diff SHA-256 为 `c8c44e20d34dbb914731028fda19b5156471215684b85b79afc859bccf0242e1`。证据目录：`%TEMP%/opencode/screenrec-007-actor-green-a06d74022b3847d8a2e59ed98b069e03`。原测试 `CC0D7A57…EED97FF` 不变；Windows 后端、旧 22 尾段及其余非写域文件以实施前字节为准。009A 的 `commands.rs`、`route.rs` 漂移只保护，不作 007 独立基线。

验收要求：`cargo test -p screen-rec --lib region_border::b3_tests` 与 `cargo test -p screen-rec --lib region_border::tests` 各一次，须分别实际运行并通过 8/8、22/22，exit 0、无失败或忽略。完整比较实施前后原文件，不以 git status 代替；独立审阅 S1（准入不重置周期锚点）及 S2（已有根因、晚到探测原文、独立清理错误和销毁后历史）。未达到这些要求前不记 Green；不作真机、生产接线或整体 007 验收。
## 执行与范围核对（非最终验收）

- Actor：`ses_ddc8f7f67ffeTuZ3cenWy3xfD8`，非 Red 作者 `ses_ddf0befbdffeXIxwsoKQN4gZCW`。策略实现后 `region_border.rs` 为 `643DCA36…B90F1F`。
- 上述证据目录中 `green-b3-tests.*` 和 `green-old-tests.*` 保存两组原始输出、退出码和 cwd。cargo/rustc 1.99.0：B3 实跑 **8/8**，旧组实跑 **22/22**，均 exit 0、0 failed、0 ignored。检查范围是当前混合树、FakeNative，不是实际桌面或独立 007 候选。
- Watchdog 只读复核：`region_border.green-U0.diff`（`2A77131D…`）的 14 个 hunk 均在策略前缀；204,118 B 冻结后缀（`3358AD93…`）字节不变。实施前 674 个文件中，除策略目标外的 673 个全部匹配，冻结的 8 项测试未改。HEAD `73fb65a`，tracked binary diff 不变，未暂存、未提交。独立源码裁决另记，不用上述计数代替。
## 独立源码裁决：NEEDS REVISION

审阅 `ses_ddc860cbaffeY0lyIzyv73uXt3`：S1、S2 均 **SOURCE PASS**。准入不重置周期锚点；各探测入口保留原始诊断，既有根因与后续原文、独立清理失败在销毁后仍保留。不是公共路径复现或真机证据。

未通过项是同一绝对截止的两个检查位置：当前 `region_border.rs:1462–1474` 取锁后未在投递前复查，已过期请求可能占用有界队列；`:1005–1022` 在构造完整快照前查时钟，未在发送成功回执前复查。调用方仍会拒绝过期成功，并未观察到过期启动。这是源码审查发现，不是上述两组测试的失败。Actor Green 不关闭，不进入 Desktop Red。两组各一次的运行预算已用完；修正和修正后复测待授权，未提交。
## 经授权的两处修正与复测

用户选择「修正并复测（推荐）」。原执行者仅在入队前和构造快照后的成功回执前复查同一个截止时间，没有增加重试。最终候选 SHA-256：`4591634ED8638B4C2149E7ABB7200E6F330159A47DC9C183F2C5D98B8E7A59A6`。本轮与首轮证据分开保存在上述目录的 `deadline-fix/`：B3 实跑 8/8、旧组实跑 22/22，均 exit 0、无失败或忽略。此为执行结果，两个截止边界仍需独立源码复核，不作硬实时保证。
原审阅者对 `4591634E…A59A6` 的裁决：**APPROVED，S1/S2 仍为 SOURCE PASS**。`region_border.rs:1469–1487` 在全局门检查、通道准备后且投递前复查同一截止；`:1005–1029` 在完整快照构造后、锁外发送前仅将过期成功改为超时，既有错误不被覆盖。调用方的收后复查和同锁提交仲裁不变。这证明检查位置正确，不声称线程调度是硬实时的。
