# 007 Windows 真实边框适配器 Green 报告（仅编译/链接证明）

- 日期：2026-11-11
- 角色：executor-backup（追加实现 lane；仅生产模块追加 + 本报告）
- 依据：`docs/reviews/007-windows-adapter-plan-2026-11-11.md`（plan-reviewer **APPROVED**，§6 采纳全部风险提示）；已闭合 B2 策略 22/22（watchdog GO、源码审查 APPROVED，旧 STOP 历史不变）；已批准 `specs/007-region-recording-controls.md` §3.2/3.3、REQ-4/5/6/7/8。
- 结论先行：一次内聚追加交付完成。唯一命令
  `cargo test -p screen-rec --test region_border_windows --no-run`
  **exit 0，Finished test profile（24.43s）**，生成 integration test 可执行文件；**未执行任何二进制/测试**。本报告仅为**编译/链接**证据，**不是**运行时 Green，不证明原生排除/像素/焦点/穿透/清理。

> **历史状态 / superseded（2026-11-11 后续）**：本报告只保留首次 Native 交付的**编译/链接事实**。父会话及独立审查均未接受首次源码；watchdog 随后 **STOP Rev2 双关联计划**。用户已批准单一存储新方向，`docs/reviews/007-windows-adapter-single-slot-plan-2026-11-11.md` 尚待审查，**未授权当前实现**；旧 `docs/reviews/007-windows-adapter-reclamation-plan-2026-11-11.md` 为 **HISTORICAL/STOP**。下方 §5 的 PASS 自检为**历史自检**，已被 `docs/reviews/007-windows-adapter-source-review-2026-11-11.md` 的 findings 取代，不是当前验收；§4 的实际命令/退出码/日志与 §2 冻结哈希按历史原样保留。

## 1. 写入范围

| 文件 | 动作 |
|---|---|
| `src-tauri/src/region_border.rs` | 更新模块头 42–44 的“未实现”说明；在已闭合策略代码**之后**、冻结测试锚点**之前**追加 `#[cfg(windows)]` 私有 `windows_backend` 与 `WindowsBorderNative` 重导出 |
| `docs/milestones/007-windows-adapter-green.md` | 本报告（新增） |

- 未改：策略代码、测试后缀、integration L2 文件、`lib.rs`、Cargo/依赖/feature、B3/UI/pipeline、manifests、安装器、用户应用。
- 其余 dirty/untracked 文件全部是既有基线（含本阶段批准的 plan 文档），**未清理、未触碰**。
- 未提交、未推送、未安装、未启动应用、未运行任何窗口/WGC/桌面/测试二进制。

## 2. 基线冻结与完整性（实测）

| 工件 | 字节 | SHA256 |
|---|---:|---|
| 已闭合策略代码（baseline） | 52,199 | `935E71BBE2356FFFAD12C5136F6FA68C8F82AB7C95ADAEE0FF9BD204541C2704` |
| 上述策略代码在安装文件中的位置 | 字节偏移 **4,169** 起 | **完整连续子串，逐字节未变** |
| 冻结测试后缀 | 139,506 | `6FB2D16C54B12D39E916015F78DA0453176D69EEA702DDB4A388BE514149102A` |
| `src-tauri/tests/region_border_windows.rs`（L2 fixture） | 45,872 | `135C891F078BE7046A9E40AA8C71A312566A10B1749EFFAD6C98343102E791CB`（未改） |
| 安装后整文件 | 254,412 | `72A9A87CBDD34757856262DC9071881F2B2E306A9E35C5D6B7F63502F906E746` |
| 安装后生产前缀（头 + 策略 + 后端） | 114,906 | `B648B346D65D204CF9D774F4D3F099340D9A57900C3BEBEC02AC305AB947E88C` |
| 追加后端 | 58,538 | `83E982FE9B156498161FEDA71B9058655DE240E89A62D65677035AB79089D614` |

- 测试锚点正则 `(?m)^#\[cfg\(test\)\]\r?\nmod tests \{`：安装文件中**恰 1 处**；物理行 **2,691**；模块文档/注释中的行内引用不构成第二锚点。
- 整文件相对“闭合 full-source”的 diff：**恰好 2 个 hunk**（模块头 42–44 三行替换；策略 `Drop` 之后插入后端），**无策略代码或测试后缀 hunk**；`+1358/−3`。
- 22 个策略测试函数与 integration L2 fixture 未改；22/22 的既有运行证据可复用（本阶段未重跑，避免弱重复证据）。本阶段无 `cargo check`（按方案不需要较弱重复证据）。

## 3. 新增后端结构（安装文件行号）

| 内容 | 锚点 |
|---|---|
| `#[cfg(windows)] mod windows_backend` | L1351 |
| `WindowSignals`（destroyed / needs_recheck / system_event / window_ref_outstanding Cell） | L1418 |
| `CreateContext`（临时 creator Rc + 观察 HWND/attach/raw） | L1431 |
| `GdiResources`（screen DC / mem DC / DIB / 旧选中对象） | L1442 |
| `WindowResources`（HWND/rect/expected_visible/信号 Rc/raw/GDI/tombstone） | L1460 |
| `NativeState`（唯一类名/类注册/HINSTANCE/opaque key 映射） | L1477 |
| `pub(crate) struct WindowsBorderNative`（普通 adapter_id + owner ThreadId） | L1498 |
| `ensure_class`（唯一类注册/复用） | L1540 |
| `insert_window`（成功后立即登记并返回 opaque key） | L1587 |
| `cleanup_gdi_tls` / `reclaim_window_ref` / `finish_class_if_last` | L1699 / L1722 / L1748 |
| `query_build_impl` / `is_composition_enabled_impl` | L1809 / L1830 |
| `create_hidden_border_impl` | L1837 |
| `set_exclusion_impl`（隐藏 DIB/上传 → WDA 0x11） | L1945 |
| `get_exclusion_impl` / `show_no_activate_impl` / `health_snapshot_impl` / `destroy_impl` | L2034 / L2048 / L2086 / L2135 |
| `pump_messages` / `take_pending_wake` / `wait_wakeup_impl` | L2184 / L2206 / L2241 |
| `impl Drop for WindowsBorderNative` | L2322 |
| `window_is_live` / `border_wndproc` / `with_signals` | L2431 / L2448 / L2536 |
| `validate_spec` / `pixel_bytes` / `rect_from` / `fill_bgra` / `cleanup_gdi` | L2545 / L2570 / L2582 / L2600 / L2627 |
| `map_signal` / `wide_null` / `OsVersionInfoW` / `RtlGetVersionFn` | L2662 / L2670 / L2677 / L2686 |
| `pub(crate) use windows_backend::WindowsBorderNative;` | L2690 |

### 3.1 线程/所有权

- `new()` 只分配普通 `AtomicU64` adapter ID，**无 Win32/句柄/消息队列**；首次 fallible trait 调用绑定 owner `ThreadId`，之后跨线程返回 `NativeError`（拒绝静默重绑）；`wait_wakeup` 跨线程或等待失效在 callback 之外 panic，进入既有 owner-death；错线程 Drop 直接返回，**不触碰 Win32**。
- 资源只存于 owner 线程 `thread_local! RefCell<HashMap<AdapterId, NativeState>>`；`NativeWindow` 是生成的查找 key，**不是 HWND cast**；无 `unsafe impl Send/Sync`、无整数句柄所有权捷径、无额外 actor/队列/timer。
- 单适配器唯一类名（`SR007_BORDER_ADAPTER_{adapter_id}`），多适配器彼此隔离；owner-thread Drop/TLS teardown 仅 best-effort，不制造显式清理确认。

### 3.2 回调生命周期

- WndProc 只访问独立 `Rc<WindowSignals>` 的 `Cell`，**不借 TLS、不进 manager、不等待、不跨 extern 边界 unwind**；无 `unwrap`/`expect`/索引/分配格式。
- `CreateContext` 仅在 `CreateWindowExW` 调用期间存活；WM_NCCREATE 克隆 creator Rc，`Rc::into_raw` 装入 `GWLP_USERDATA`，并用 `SetLastError(0)` + `GetLastError` 正确判 `SetWindowLongPtrW` 失败；userdata 不保留临时 context 指针。
- 窗口独立持有 window-owned Rc 强引用；`window_ref_outstanding` Cell 一次性 claim。WM_NCDESTROY 取临时 strong ref、标记 destroyed/重查、清 userdata、claim 并释放一次，临时 ref 保持到 `DefWindowProcW` 结束。
- 创建失败但曾附着：以已观察 HWND 的 `IsWindow` 正/反确认；不存在则回收 outstanding 引用后干净 Err；仍存在则保留 NativeState 登记并在 callback 外 panic（fail closed），绝不普通 Err 隐藏现场。成功返回却未附着且窗口仍在、或 key 登记失败，同样 fail closed。
- 显式 `DestroyWindow` 未确认或 Drop 仍存活时：window ref/userdata 分配保留，后续 WM_NCDESTROY 可独立回收；Drop 不声称已清理。

### 3.3 九方法

| 方法 | 实现要点 |
|---|---|
| `query_build` | 动态 `GetModuleHandleW(ntdll.dll)` + `GetProcAddress(RtlGetVersion)`；局部 `#[repr(C)] OsVersionInfoW`（Wdk feature 未启用、未加依赖/feature）；初始化 size=276、检查 NTSTATUS，返回真实 build |
| `is_composition_enabled` | `DwmIsCompositionEnabled`，失败透传 |
| `create_hidden_border` | 验证固定 style/EX/border_px/hollow 与坐标/字节算术；注册唯一类；隐藏 `WS_POPUP` + 精确 `0x080800A8` 创建；**立即登记**并返回 opaque key；不显示、不提前 affinity |
| `set_exclusion` | 窗口须仍隐藏；`GetDC`→`CreateCompatibleDC`→32bpp 顶向下预乘 BGRA DIB（内部全透明、2px `#4f7cff` 环带）→`UpdateLayeredWindow`→`SetWindowDisplayAffinity(0x11)`；每项获取后立即登记；上传后释放临时 GDI，失败保留剩余字段 |
| `get_exclusion` | 身份/存活检查后 `GetWindowDisplayAffinity`，精确 0x11 由既有策略仲裁 |
| `show_no_activate` | `ShowWindow(SW_SHOWNOACTIVATE)`（BOOL 仅此前可见性，不判失败）+ `SetWindowPos(HWND_TOPMOST, SWP_NOACTIVATE|SWP_NOOWNERZORDER)`；核对 `IsWindowVisible` 与物理矩形；无 focus/pointer API |
| `health_snapshot` | 身份/存在；确认消失 `window_alive=false`；比较期望 visibility（意外隐藏/显示→Err）；普通样式去掉合法 `WS_VISIBLE` 后精确 `WS_POPUP`，EX 精确；物理矩形；DWM；affinity |
| `destroy` | 身份检查后才 DestroyWindow；窗口不存在或身份已失效（HWND 复用）视为本窗口结束；确认消失后才回收 window ref；GDI 逐项清理；最后一个窗口 `UnregisterClassW` 失败保留无 HWND/GDI tombstone 并 Err 供策略重试 |
| `wait_wakeup` | 有界消息泵（上限 64 条/轮，零预算也非阻塞泵一次）+ `MsgWaitForMultipleObjectsEx(QS_ALLINPUT, MWMO_INPUTAVAILABLE)`；DWM/DISPLAY/DPI 映射既有 `SystemEvent`；style/position/意外 NC destroy 合并为私有重查标志并复用 System wake（variant 无语义，非声称真实显示切换）；不加定时器/线程；意外 `WM_QUIT`/等待失败在 callback 外 panic |

### 3.4 DPI / GDI / 类清理

- 每次相关原生调用使用短生命周期 PMv2 线程 DPI guard，结束恢复此前 context；不改进程级 DPI、不自动采用 `WM_DPICHANGED` 建议矩形（该消息直接返回 0 并标记重查）。
- GDI 获取顺序与登记：screen DC → mem DC → DIB → SelectObject 旧对象；释放顺序：恢复旧选中 → 删 bitmap → 删 mem DC → ReleaseDC。任一步失败立即保留剩余所有权，不提前清字段；上传成功后才释放绘图临时资源。
- 类按适配器共享；非最后窗口只移除自身记录；最后窗口 unregister 失败保留类注册与 tombstone，重试只做剩余类清理，不触碰过期 HWND/重复删对象；全部确认才移除最后记录。

### 3.5 原生 API / 资源分配-清理清单（源码级）

| 资源/API | 获取 | 确认释放/清理 | 失败保留 |
|---|---|---|---|
| 窗口 HWND | `CreateWindowExW`（隐藏） | `DestroyWindow` + WM_NCDESTROY；确认 `IsWindow=false` 或身份失效（HWND 复用） | 未确认则保留记录/userdata，`destroy` Err |
| 窗口类 | `RegisterClassW`（每适配器唯一名） | 最后一个窗口确认后 `UnregisterClassW` | 失败保留类注册 + 无 HWND/GDI tombstone |
| WindowSignals Rc | 资源登记 creator Rc + WM_NCCREATE `Rc::into_raw`（GWLP_USERDATA） | 确认消失后 `Rc::from_raw` 一次性 claim；WM_NCDESTROY 独立回收 | `DestroyWindow`/Drop 仍存活时不释放 userdata 分配 |
| 屏幕 DC | `GetDC(None)` | `ReleaseDC(None, …)` | 失败保留字段；`destroy` 重试 |
| 内存 DC | `CreateCompatibleDC(Some(screen_dc))` | `DeleteDC` | 失败保留字段 |
| 32bpp DIB | `CreateDIBSection`（顶向下、预乘 BGRA） | 先恢复旧选中，再 `DeleteObject` | 恢复失败则不删 bitmap；保留全部字段 |
| GDI 旧选中对象 | `SelectObject(mem_dc, bitmap)` | `SelectObject(mem_dc, old_obj)` 恢复 | 失败保留 old/mem/bitmap |
| 分层内容 | `UpdateLayeredWindow(ULW_ALPHA)` | 上传后释放绘图临时资源 | 上传/释放失败保留剩余字段，`destroy` 重试 |
| 捕获排除 | `SetWindowDisplayAffinity(0x11)` | 随窗口销毁；`GetWindowDisplayAffinity` 只读校验 | 失败保留窗口/资源，策略统一销毁 |
| DPI 上下文 | `GetThreadDpiAwarenessContext` + `SetThreadDpiAwarenessContext(PMv2)` | guard Drop 恢复此前 context | 获取/设置失败返回 NativeError |
| 版本查询 | `GetModuleHandleW(ntdll.dll)` + `GetProcAddress(RtlGetVersion)` | 无持有资源（HMODULE 系统模块） | 失败返回 NativeError，不猜版本 |
| 消息队列 | 首次 `PeekMessageW` 隐式创建（new 不创建） | 线程退出由系统回收；无额外线程/timer | 等待失败/WM_QUIT panic 进 owner-death |
| 像素/焦点/穿透/WGC | — | — | **未运行，留待后续 L2/真机验收** |

## 4. 验证（唯一命令，实测 UTF-8 原始日志）

- 命令：`cargo test -p screen-rec --test region_border_windows --no-run`
- 工作目录：`C:\Users\elvis\Documents\From MSI\git_repository\Screen_rec`
- **退出码：0**；`Finished test profile [unoptimized + debuginfo] target(s) in 24.43s`（进程总耗时 24,525ms）
- 产物：`target\debug\deps\region_border_windows-5aa63f413e7d7651.exe`，8,240,640 B，SHA256 `1CFC5EFCBA8A8F17DC22AD01DA99479C8C4970C709057308A389B232C37BD337`（仅编译/链接；**未执行**）
- 原始日志（UTF-8；.NET `ProcessStartInfo` 双 `ReadToEndAsync` + 实际退出码）：
  `C:\Users\elvis\AppData\Local\Temp\opencode\screenrec-007-windows-adapter-green-20261111\`
  - `compile-link.stdout.log`（空）
  - `compile-link.stderr.log`（原始构建输出）
  - `compile-link.meta.txt`（命令行/工作目录/时间/退出码）
  - `integrity-precompile.json`（安装后、编译前 SHA 冻结）
  - `backend-addition.rs` / `candidate-full.rs`（交付源与装配结果）
- 警告（不构成编译/链接失败）：
  1. `screen-rec` (lib) 既有 `region.rs: is_closing` dead_code（非本模块，基线）；
  2. 冻结测试后缀的既有 `Caller.token`（已知延期，未改、未 blanket allow）；
  3. **新增**：`unused BOOL that must be used`，`TranslateMessage(&msg)`（L2198）。`TranslateMessage` 的 BOOL 是“是否翻译字符”的非错误返回值，本实现有意忽略；仅为 `#[must_use]` 警告。按本阶段“一次编译/链接、不自动补丁重跑”预算**未现场修改**；记录为后续机械清理候选（`let _ = TranslateMessage(&msg);`），不影响本次通过。
- 未运行：任何测试二进制/ignored L2/默认测试/22 项策略重跑/桌面/WGC/窗口应用/安装/杀进程；未做全 workspace/fmt/`cargo check` 弱重复。

## 5. 源码契约自检（历史；已被 2026-11-11 源码 findings 取代，非当前验收）

> **Superseded**：下表 PASS 均为首次交付者自检，父会话及独立源码 gate **未通过**。首次 findings 为 A（WM_NCDESTROY 未确认解除 userdata 即释放/偷取 window ref）、B（identity mismatch 被当作旧窗口已消失）、C（DIB bits=null 前未先登记 bitmap）、D（pre-key 类注册残余语义需明确）；审查历史及后续阻塞见 source-review，新方向见 `docs/reviews/007-windows-adapter-single-slot-plan-2026-11-11.md`（旧 reclamation-plan 已 **HISTORICAL/STOP**）。生产修补获批前，不得把本表当作当前契约。

| 方案要求 | 历史自检结果（superseded；非当前验收） | 证据 |
|---|---|---|
| TLS Send bootstrap、new 无 Win32、owner 绑定/检查、错线程 Err/Drop 无 Win32 | **PASS（源码/编译）** | L1498、owner 检查、`Drop` L2322 |
| opaque key 非 HWND；typed HWND/GDI 在 owner TLS；无 unsafe Send/Sync | **PASS（源码）** | L1460、L1498、无 `unsafe impl` |
| 回调只碰独立 Rc Cell；GWLP_USERDATA 独立强引用；NC destroy 一次性 claim；临时 ref 到 DefaultProc 结束 | **PASS（源码）** | L1418、L1431、L2448–L2536 |
| 创建失败曾附着：确认不存在/保留登记 fail closed，不普通 Err 隐藏 | **PASS（源码）** | L1837–L1944 |
| 九方法契约（见 §3.3） | **PASS（源码/编译）** | L1809–L2320 |
| 隐藏创建先返回 key，DIB/DC 只在 set_exclusion；WDA 在 upload 之后 | **PASS（源码）** | L1837、L1945 |
| 每次 GDI 获取先登记；恢复旧选中→删 bitmap→删 DC→ReleaseDC；失败保所有权 | **PASS（源码）** | L1945、L2627 |
| 最后窗口 unregister 失败保留 tombstone/类注册并 Err；重试只做剩余清理 | **PASS（源码）** | L1748、L2135 |
| 每调用 PMv2 DPI guard 恢复；负物理坐标；不采用 WM_DPICHANGED 建议矩形 | **PASS（源码）** | L2402、L1945、L2048、L2086、WM_DPICHANGED 分支 |
| 非激活 show（SWP_NOACTIVATE；ShowWindow 返回此前可见性不判错）；无 focus/pointer API | **PASS（源码）** | L2048 |
| 健康：合法 WS_VISIBLE 例外、期望 visibility 单独检查、精确 EX/rect/DWM/affinity；确认消失 alive=false | **PASS（源码）** | L2086 |
| 有界消息泵；三个具名消息映射；style/pos/意外销毁合并重查；无 timer/线程；无每窗口 WM_QUIT | **PASS（源码）** | L2184–L2320、L2448 |
| 多适配器唯一类/ID 隔离 | **PASS（源码）** | L1540、L1477 |
| 真实 Windows 像素/焦点/穿透/WGC 排除/运行清理 | **未运行（本阶段不授权）** | `--no-run`，未执行 binary |

## 6. 边界与不外推

1. 成功链接**不满足** REQ-4/5 的真机验收；原生窗口像素、物理可见性、焦点不变、鼠标穿透、WGC 排除、真实 affinity/DWM 行为、GDI/HWND 实际清理均未证明。
2. 策略 22/22 证据复用自闭合阶段（代码/测试字节未变）；本阶段未重跑；完整 workspace 由父会话在所有写者汇合后执行。
3. `docs/test-fix/2026-11-11-007-b2-lifecycle.md` 的旧 STOP 与历史不变；本报告不重开 B2。
4. 规格仍为 **Approved（未改 Implemented）**；B3 接线、L2 交互、最终 acceptor 均未完成。父会话必须阅读全部新增后端、完整 diff 与实际日志并独立源码复核，不以链接成功代替。

## 7. 变更文件

- `src-tauri/src/region_border.rs`（仅头部 42–44 说明 + 冻结测试前追加后端；策略代码 52,199 B 连续子串与测试后缀 139,506 B 逐字节未变）
- `docs/milestones/007-windows-adapter-green.md`（本报告）

无其他文件改动；无提交、无推送。
