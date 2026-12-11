# 008-A：固定画布修正的局部 Green

日期：2026-11-18
状态：converter Green；独立验收总裁决 REJECTED（完整验收 BLOCKED），SDD 保持 Approved，非 Implemented。

## 范围与变更

- 批准来源：PRD 008 v2、SDD 008 rev2 正式 APPROVED；用户明确批准 SDD 与所有短边投影 <2px 的 2px 最小例外。
- 唯一生产文件 `crates/sr-capture/src/canvas.rs`：67–81 使用 u64 交叉积/整数除法选择最大 fit，最后按像素取偶/最小 2px；92–97 在既有 rebuilt 分支重置 BGRA 背景。API、零尺寸分支、颜色转换、区域路径与管线不变。
- Red 作者 executor-backup `ses_e2c37baeaffeVoAbiPPbk8r6DJ`；不同 Green 作者 executor `ses_e1568a2e7ffe91IEPfCDHarvfn`。Red 四个测试纯追加；Green 只改生产前缀，未改测试。
- 已复核源码及完整差异，无新增依赖/配置/结构/业务 helper、无死分支遗留、无 UI/网页内容区实现。没有安装包、应用操作、真实录制或提交。

## 实际执行证据

日志目录为 approved Temp 下 `screenrec-008-a-green-20261118`，不提交日志。

| 检查 | 实际结果 |
|---|---|
| Red `cargo test -p sr-capture -- --nocapture` | exit 101，5 个既有 region 通过、4 个新 canvas 像素断言失败；见 `screenrec-008-a-red-20261113/test2.*`，非编译失败 |
| Green 同一聚焦命令，仅一次 | exit 0；lib 9 passed（4 canvas + 5 region），pacer_cfr 1 passed，doc-tests 0，合计 10 passed/0 failed/0 ignored；`test.stdout.log`、`test.stderr.log`、`test.exit.txt` |
| scoped rustfmt check | 生产 tuple 按格式要求调整后通过；测试冻结不变。Green 之前完成格式调整 |
| `git diff --check -- crates/sr-capture/src/canvas.rs` | 父会话执行，exit 0 |
| `cargo fmt --all -- --check` | 父会话执行一次，exit 1；实际输出为 007 root/b3_tests 与既有 region_video WIP 的格式差异，并有无法解析 `src-tauri/src/b3_tests.rs` 的错误；未修改这些文件。见 `screenrec-008-a-final-20261118/format.*` |
| `cargo test --workspace` | **未执行/BLOCKED**：workspace 包含 src-tauri，lib 的 cfg(test) 加载暂停中的 region_border；当前 007 未获独立源码验收/编译放行。不得为取得全仓结果越过该限制 |
| 真实 resize L2、编码成品像素/边距 | **未执行/未验证**：当前无应用/真实录制授权；聚焦 converter 测试不能替代 |
| UI、音轨、性能 | 本切片无改动，未做运行验证；不作新性能或成品行为声明 |

## 冻结与保护

- 当前 canvas 19864B，SHA256 `2442177445E5E48DDEE8C541B1C9FC3DB26F4FE9F098E650383718D790D4C5F8`。
- 新生产前缀 7789B，SHA256 `0433FB38C2AA65FA28A8A2375FF2D45A71DF539622888EA759A819B39DF55CDF`。
- 最后 12075B 测试后缀 SHA256 `4BD7702574D4C3A365C7B09A7D122A2D0E147245FE21B0E74687FFFAD6D34FFA`；父会话独立复算并与 Red frozen suffix 逐字节比较一致。
- 007 root `C57D892E…D8033909`、B3 tests `87FAEDF5…BF03B` 未变。其他用户 WIP 保留，不全仓格式化/清理/回退。
- 父会话已读回 Green 生产前缀、完整累计 diff、原始 stdout/stderr/exit 与哈希；复用有效结果，不重复 Red 或 Green。

## REQ 与下一门

- REQ-1/2/3：11 行独立硬编码几何矩阵的实际 NV12 内容、bbox、边距；REQ-4：左右/上下旧内容清除；REQ-5：三种零尺寸及同/异几何恢复；REQ-6：同几何连续更新及 NV12 缓冲复用冒烟。
- REQ-7/8：上述四测试、既有 crate 回归及源码/范围差异核对；错误行为、公开接口不变。全仓与真机场景不冒充通过。
- 已完成同一 008 watchdog 的 Green 后/acceptor 前检查点，GO 仅只读验收；acceptor `ses_e153987e8ffeXJo2Bxk7ZcJYlW` 总裁决 REJECTED（完整验收 BLOCKED），局部技术范围通过、无源码/测试缺陷。其独立核对源/冻结/实际日志，未重复执行；任何局部通过均不豁免全仓、真实回归或媒体证据，也不恢复 007。
- 浏览器工具栏排除仍属于 008-B，尚未实现；本修复不证明用户截图中全部黑边已消失，也不改写旧媒体。
