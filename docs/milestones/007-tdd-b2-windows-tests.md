# 007 TDD-B2-Windows/L2 测试报告（边框交互/光标像素用例；REQ-3/4/5/6 + §5 L2）

- 日期: 2026-11-10
- 规格: specs/007-region-recording-controls.md §5（REQ-4/5 桌面交互用例、REQ-3 光标像素、REQ-6 撤下）+ §7 任务 3 的 L2 侧。
- 角色: Test Writer（B2-Windows/L2 TEST-ONLY 线）。只写测试：无生产实现、无 Cargo/依赖/feature 变更、无 lib/commands/route 改动、无提交。
- **当前仅编译验证；交互/L2 一律未运行**（测试会短暂占用显示器 0 与真实指针，须父会话安排安全执行时段后显式 `--ignored` 执行；运行权限与证据归父会话）。
- 原始日志: `C:\Users\elvis\AppData\Local\Temp\opencode\007-b2-windows\red1-screenrec-check.log`、`red2-region-video-cursor-check.log`。

## 1. 交付物

| 文件 | 性质 | 内容 |
|---|---|---|
| `src-tauri/tests/region_border_windows.rs` | **新增**（~900 行，全部 `#[ignore]`） | `it_region_border_excluded_and_nonactivating`（REQ-4/5，§5 点名）、`it_region_border_existing_and_later_routes`（REQ-5/6，§5 点名）+ 完整夹具（棋盘图案窗口/GDI CAPTUREBLT 独立捕获/真实输入回执计数/锁定 ffmpeg 解码/真实边框驱动） |
| `tests/sr-itests/tests/region_video.rs` | **追加**（append-only，既有内容零改动） | `it_region_cursor_pixels_on_off`（REQ-3，§5 点名；验证性用例，非新行为 Red）+ 指针守卫/CURSOR_SHOWING/指针盒偏离计数（新导入全部就地全限定） |
| `docs/milestones/007-tdd-b2-windows-tests.md` | 新增 | 本报告 |

`region_border.rs` 生产模块**未触碰**（policy Green 已由主执行者落地完整 API：全部类型/`BorderNative`/`RegionBorderManager` 8 方法）。

## 2. 用例证据链（specs/007 §5「桌面独立观察，不以同一路被排除的捕获自证」）

> **oracle 裁决（已返回并执行）**：GDI `BitBlt(CAPTUREBLT)` **不是**物理桌面可见性的
> 权威证明——它虽包含 layered 窗口，但不保证绕过 `WDA_EXCLUDEFROMCAPTURE`。
> 物理可见性改为**操作员辅助确认（operator-assisted，非自动证明）**：显示后限时
> 120s 在控制台逐字输入 `VISIBLE <run-id>`，dispose 后输入 `GONE <同 run-id>`；
> stdin EOF/超时 → **BLOCKED**（绝不把无输入当通过）；显式 `NOT <run-id>` → **FAIL**。
> 检查点名/耗时/回答以 `[operator-ack]` 前缀打印为 ack 日志。建议运行时辅以手机
> 拍照/录像（含夹具与 run-id）；不给生产边框加任何文字。affinity 全程保持开启；
> GDI 观测降级为**可选诊断输出**（排除期不作判定）；边框前的 GDI 图案可见性前置
> 检查仍有效（与排除无关）。**自动解码像素检查全部保留且必需。**

### it_region_border_excluded_and_nonactivating（REQ-4/5）
1. **物理可见性（操作员辅助）**：显示后操作员目视物理显示器确认 `VISIBLE <run-id>`；dispose 后确认 `GONE <run-id>`（焦点比对与确认严格分离，见 3）；
2. **WGC 排除（自动）**：整屏路（canvas=显示器物理 1:1）成品解码多帧：边框前对照帧（映射正确性）+ 边框期间两帧——环带 ≥90% 棋盘、黑帧 ≤2%、内部 ≥95%（无色框/黑框/空洞）；
3. **无激活（自动）**：显示后**立即**比对 `GetForegroundWindow()`；操作员确认在焦点测量区间**之外**；确认后**重锚定**前台，再执行自有点击/拖拽并比对（非样式位判据）；
4. **穿透输入（自动）**：`WindowFromPoint` 命中图案窗口（跳过 layered 边框）+ 真实 `mouse_event` 点击/拖拽由图案窗口 `WM_LBUTTONDOWN`/按住移动回执计数确认；
5. **撤下（REQ-6）**：dispose 确认（Destroyed）+ 操作员 `GONE` 确认；GDI 仅诊断输出。

### it_region_border_existing_and_later_routes（REQ-5/6）
边框显示**前**已开始的整屏路 + 显示**后**才开始的**重叠区域路**（选区=边框矩形）双路并存；操作员在路 B 启动前与双路期收尾两次确认 `VISIBLE`（覆盖"后启动路录制期间边框可见"），dispose 后 `GONE`；两路成品各自多帧环带=棋盘（早已开始/之后开始两类 WGC 路径都被排除）；GDI 仅诊断。

### it_region_cursor_pixels_on_off（REQ-3，region_video.rs 追加）
纯红图案 + 已知真实指针位置（选区中央，录制中复位并验证未出选区）；**每段解码两帧**
（均取指针入位后的稳定期，同一断言逐帧施加）：cursor=on 成品指针盒（±12px）内偏离像素
≥8（指针形状出现）；cursor=off 偏离 ≤2（无指针像素；**不是**"两段视频非黑"弱判据）；
桌面指针全程 `CURSOR_SHOWING`（未被隐藏）；指针位置守卫 Drop 恢复。**验证性用例**：
既有 cursor 通路已工作，后续可能直接通过，不构成新行为 Red。

## 3. 期望的真实适配器 API（Green/桌面实现者下一步；`src-tauri/src/region_border.rs` 内）

```rust
/// 真实 Windows 适配器（非公共桌面应用面；pub 或 pub(crate) 皆可——
/// L2 测试经 #[path = "../src/region_border.rs"] 并入自身测试 crate 编译，
/// pub(crate) 在该 crate 内可见）。
pub struct WindowsBorderNative { /* 适配器自有状态（如 per-monitor DPI 上下文） */ }

impl WindowsBorderNative {
    /// 空构造、不失败：build(≥19041)/DWM/affinity 能力统一在 prepare 阶段逐项检查。
    pub fn new() -> Self;
}

impl BorderNative for WindowsBorderNative {
    // 全部 9 个方法的真实 Win32 实现：
    // query_build(RtlGetVersion) / is_composition_enabled(DwmIsCompositionEnabled) /
    // create_hidden_border(WS_POPUP+五扩展样式+UpdateLayeredWindow 空心 1–2px) /
    // set_exclusion(WDA_EXCLUDEFROMCAPTURE) / get_exclusion(精确 0x11) /
    // show_no_activate(SW_SHOWNOACTIVATE/SWP_NOACTIVATE) / destroy / health_snapshot /
    // wait_wakeup(WM_TIMER + WM_DWMCOMPOSITIONCHANGED/WM_DISPLAYCHANGE/WM_DPICHANGED)
}
```

测试经 `RegionBorderManager::spawn(WindowsBorderNative::new(), BorderConfig::default())` 驱动真实边框，prepare 返回 `Unavailable` 时以"环境能力或生产回归"显式 panic（运行时由父会话裁决），**无任何 fake Win32 后端**。

## 4. 编译验证（Red 状态；未运行任何用例）

```
cargo check -p screen-rec --test region_border_windows
```
```text
error[E0432]: unresolved import `region_border::WindowsBorderNative`
  --> src-tauri\tests\region_border_windows.rs:74:70
74 | use region_border::{BorderConfig, PhysicalRect, RegionBorderManager, WindowsBorderNative};
   |                                                                      ^^^^^^^^^^^^ no `WindowsBorderNative` in `region_border`
error: could not compile `screen-rec` (test "region_border_windows") due to 1 previous error
```
**唯一错误** = 缺失真实适配器（本线 Red）。夹具其余全部编译通过（含全部 Win32 调用/管线配置/解码辅助；唯一 warning 为 lib 既有 `region.rs is_closing`，与本线无关）。policy 生产 API 并存编译正常——`#[path]` 并入的冻结策略测试在本 target 下也一并编译通过。

```
cargo check -p sr-itests --test region_video   →   Finished（追加的 cursor 用例编译通过，0 错误）
```

## 5. 环境与方法约束（诚实性声明）

- 全部 `#[ignore]`；环境缺失（非交互会话/显示器不足/图案被遮挡/工具缺失/WGC 拒绝）→ **BLOCKED panic**，绝不静默 skip，不用空 ignore 凑绿。
- 显示器物理坐标用 `sr_enum` DEVMODE 地面真值（非写死环境变量）；进程内 per-monitor-v2 DPI；几何全程物理像素；负坐标/混 DPI 组合本线未覆盖（需对应硬件，记录为限制）。
- 像素判据为**采样**：环带 ≥90% 棋盘（±55 通道容差）、黑帧 ≤2%；区域边缘取在 32px 棋盘格**中央**（外扩 80px 图案窗口），规避 4:2:0 色度在 1–2px 环带上的渗色误判。
- 依赖零新增：windows 0.62 特性经 screen-rec 依赖图统一（sr-enum/sr-shot/windows-capture 提供 Gdi/HiDpi/WindowsAndMessaging/Input_KeyboardAndMouse/LibraryLoader/Dwm；已用 `cargo tree -e features` 核实）；ffmpeg/ffprobe 为锁定 n8.1；管线启动走既有 `sr_pipeline::route` 公共 API；图案窗口/收尾等模式对齐 `region_video.rs` 既有实现。
- 测试只操作自己创建的窗口；真实指针仅在图案窗口内短暂移动/点击；指针位置保存恢复；不改全局指针方案；不抢用户窗口（前台锚点只读比较）。
- 边框路 keep_segments=true（保留段供像素证据复核）；cursor 用例沿用本文件 keep=false 惯例。

## 6. 运行命令（父会话安排安全时段 + **外部可交互控制台**后；当前禁止执行）

```text
cargo test -p screen-rec --test region_border_windows -- --ignored --nocapture --test-threads=1
cargo test -p sr-itests --test region_video it_region_cursor_pixels_on_off -- --ignored --nocapture --test-threads=1
```

物理可见性证明为**操作员辅助**（`VISIBLE`/`GONE <run-id>` 控制台确认 + 建议
拍照/录像），**非自动证明**；stdin 非交互（EOF）时用例 1/2 记 BLOCKED，不算通过。

注：第一个命令的 target 因 `#[path]` 并入同时包含 9 个策略单测（纯 std、确定性，随 Green 通过）+ 2 个 L2 用例；`--ignored --test-threads=1` 下串行执行。

## 7. 复核修订（父会话整文件 review 后的一次性夹具修正；三文件均属本线）

编译期 Red 会掩盖夹具缺陷——父会话逐行审出 8 项，本轮一次性修正（仅测试夹具，断言强度不放宽，生产/依赖零改动）：

1. **音源**（关键）：管线既有语义**拒绝零音源区域路**（region_video 基线 TargetInvalid）。三处配置（Windows 整屏路/区域路、cursor 用例）`vec![]`/`Vec::new()` → `vec![AudioSourceSpec::System]`——不借测试放松生产行为；端点缺失时按既有 `LoopbackUnavailable → BLOCKED`。
2. **工具路径**：本测试 crate 清单目录 = `repo/src-tauri`，锁定工具在 `repo/tools`——`../../tools`（错误，指向仓库外）→ `../tools`；已非交互核实 `../tools/ffmpeg/ffmpeg-n8.1-*/bin` 存在、`../../tools` 不存在。
3. **棋盘绘制相位**：`pattern_wndproc` 的 `cx/cy` 是窗口**本地**坐标，原实现再减世界原点（双重偏移）。改为本地相位 `(cx/CELL + cy/CELL)&1`（与 `expected_checker` 世界坐标减原点一致）；**COL_B COLORREF 修正**：`(30,40,235)` 应为 `0x00EB281E`（原 `0xEB001E` 绿通道 0）。
4. **输入守卫**：L2 用例移动/点击真实指针但无恢复——新增 `InputGuard`（RAII：记录指针位置；panic/离开路径释放**本测试自持**左键并复位指针；只作用于自己合成的输入）。
5. **图案窗口显示**：`ShowWindow(SW_SHOW)` 可能激活抢前台，破坏前台锚点——改 `SW_SHOWNOACTIVATE`；从不调用任何置前台 API。
6. **受控时长一致性**（第二 L2：休眠 1.0+2.6=3.6s 却断言 A≥4.5）：双路期休眠改 3.6s、A 下限 4.6s/B 下限 3.0s；边框期帧取值一律 >边框可见上界（3.5s/3.6s），**不依赖启动快慢**，像素断言不变。
7. **REQ-3 多帧**（specs/007 §5:110）：cursor on/off 原各只解码 1 帧 → 每段 2 帧（指针入位后稳定期），同一 ≥8/≤2 断言逐帧施加。
8. **报告更正**：适配器 trait 共 **9** 个方法（原误写 8）；GDI CAPTUREBLT 验证方法当时标注不确定性（裁决中；断言与策略未删改）——裁决已由第 9 项落地。
9. **oracle 裁决落地（同一轮夹具修正内执行）**：CAPTUREBLT **不是**物理可见性权威证明——用例 1/2 中"显示后/双路期/撤框后"的 GDI 出现/消失**判定门**全部替换为操作员目视确认：`operator_ack(checkpoint, run_id, keyword, 120s)`（STDIN 控制台；逐字匹配 `VISIBLE|GONE <run-id>` 防盲回车；`NOT` → FAIL；EOF/超时/不可解析 → BLOCKED；`[operator-ack]` 日志含检查点/耗时/回答）。焦点纪律：显示后立即比对 → 再确认 → 确认后重锚定前台 → 自有输入 → 再比对；用例 2 在路 B 启动前与双路期收尾两次 `VISIBLE`、dispose 后 `GONE`。affinity 全程不变；自动解码像素断言全部保留；边框前 GDI 图案前置检查保留；排除期 GDI 降级为 `gdi_border_diagnostic`（仅打印）。运行需父会话另安排**外部可交互控制台**（stdin EOF 绝不作为通过）。

修正后复核（均重跑并保存 UTF-8 日志于原路径）：
- `cargo check -p screen-rec --test region_border_windows` → **唯一错误仍为** `E0432: WindowsBorderNative`（本线预期 adapter Red；无本文件警告，lib 仅既有 `region.rs is_closing`）；
- `cargo check -p sr-itests --test region_video` → `Finished`（0 错误）；
- `region_video.rs` 既有 1..1417 行零改动（本线追加内容全部 ≥1419 行）。

## 8. 限制与移交

- **未运行**：一切像素/焦点/穿透证据待安全时段执行后由父会话持有；不得据本报告宣称任何 L2 通过。
- 负坐标/150% DPI/多显示器混合场景：需对应硬件，本线未编码（spec §5 要求"有对应屏幕时"）——后续按需补。
- `WindowsBorderNative` 实现完成后重跑 §4 两条命令确认转绿（编译层），再进入运行阶段。
- 图标哈希核对不变：`7A7530EC…D208D`；`git status` 本线新增/修改仅 §1 三处。
