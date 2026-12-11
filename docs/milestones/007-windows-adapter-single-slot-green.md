# 007 Windows 适配器单一可信存储 Green 报告（仅编译/链接 + 源码清单）

- 日期：2026-11-11
- 角色：executor-backup（既有 Native backend 作者；本次仅 `#[cfg(windows)] mod windows_backend` 私有实现 + 本报告）
- 授权链：用户批准“单一可信存储”（原文答“单一存储方案（推荐）”）；同一 plan-reviewer 与 oracle 已对含 §6.1 unwind-ordering 的完整方案 **APPROVED — plan only**；watchdog `ses_e4b1e98c9ffeExjc1a54xICxmh` 最终 **GO**，确认未来 Native 修正预算 **0/1 未消耗**，本 pass 为**唯一一次**。旧 Rev2 STOP/旧 B2 CLOSED 均不变；首次源码 `72A9…E746` 仍为拒收历史，不实现双槽草案。
- 结论先行：**唯一** compile/link 命令 exit 0，`Finished test profile`（2.35s）；**未执行任何 binary/测试**。本报告只是编译/链接与源码审计清单，不是运行时/原生验收，也不是最终 approval/acceptance。

## 1. 唯一编译/链接证据

| 项目 | 实际值 |
|---|---|
| 命令 | `cargo test -p screen-rec --test region_border_windows --no-run` |
| 工作目录 | `C:\Users\elvis\Documents\From MSI\git_repository\Screen_rec` |
| 退出码 | **0** |
| 结果 | `Finished test profile [unoptimized + debuginfo] target(s) in 2.35s`（进程总耗时 2,445ms） |
| 可执行文件 | `target\debug\deps\region_border_windows-5aa63f413e7d7651.exe`，8,249,344 B，SHA256 `D8FD5D709239CE1E9DE07A20463399C8C50E3C2B466830B37641C774ABED771A` |
| 执行 binary | **否**（`--no-run`；零测试/桌面/WGC/L2/安装器执行） |
| 原始日志（UTF-8，.NET 双 `ReadToEndAsync`） | `C:\Users\elvis\AppData\Local\Temp\opencode\screenrec-007-windows-single-slot-green-20261111\{compile-link.stdout.log,compile-link.stderr.log,compile-link.meta.txt,integrity-precompile.json,source-delivered.rs}` |

警告（非错误）：`screen-rec` (lib) 既有 `region.rs: is_closing` dead_code；冻结测试后缀既有 `Caller.token`（已知延期）。**无新增警告**；`TranslateMessage` 的机械 `let _ =` 已按既有有条件许可随本 pass 处理（不再产生 must_use 警告）。未做 blanket allow，未改 `Caller.token`/`is_closing`。

## 2. 不可变边界（编译前/后一致）

| 工件 | 字节 | SHA256 |
|---|---:|---|
| 交付后源码 `region_border.rs` | 260,459 | `0B2F8679F2DC9EEC97DC56835624C8101792EA974C239F009F4AA4B77DC65410` |
| 已闭合 policy（父基线） | 52,199 | `935E71BBE2356FFFAD12C5136F6FA68C8F82AB7C95ADAEE0FF9BD204541C2704` — 在源码 byte **4,169** 起为完整连续子串 |
| 冻结测试后缀 | 139,506 | `6FB2D16C54B12D39E916015F78DA0453176D69EEA702DDB4A388BE514149102A` — 逐字节 |
| L2 fixture `src-tauri/tests/region_border_windows.rs` | 45,872 | `135C891F078BE7046A9E40AA8C71A312566A10B1749EFFAD6C98343102E791CB` |
| icon | — | `7A7530EC6F04B1DC07E049257053352771F3F18CC9C96765328F4ED2D83D208D` |
| 首次 Native 源码（历史拒收） | 254,412 | `72A9A87CBDD34757856262DC9071881F2B2E306A9E35C5D6B7F63502F906E746` |
| 测试锚点 | — | 正则恰 1 处；测试后缀逐字节不变 |

- 与首次源码的 diff：`+276/−147`（34 hunks，全部在 `windows_backend` 与其附着的 backend 文档注释；header/reexport/closed policy/test suffix 未变）。
- header 字节与首次源码逐字节相同；测试后缀 tail 逐字节相同；policy 连续子串哈希不变。
- manager 8 公共签名、native trait 9 方法、pipeline 3 接口、Cargo/依赖/feature 均未变；未新增 Rust struct 字段、actor、queue、timer、reaper、hook、公共 API、测试或依赖。

## 3. 实现锚点（交付后源码行号）

| 内容 | 行 |
|---|---|
| `CANONICAL_SLOT`（私有 window-extra offset 0） | L1416 |
| `WNDCLASSW.cbWndExtra = size_of::<*const WindowSignals>()` | L1566 |
| `own_class_locals`（短 TLS 借用复制类名/HINSTANCE） | L1627 |
| `own_window_is_live` | L1641 |
| `insert_window` | L1592 |
| `create_hidden_border_impl`（hidden 记录 + owner-Fault；无 hidden Ok） | L1869 |
| `set_exclusion_impl`；bitmap 先登记 | L2001 / L2043 |
| `destroy_impl`（positive OldGone 优先；同谓词后判） | L2191 / L2222 |
| `pump_messages`；`let _ = TranslateMessage` | L2251 / L2265 |
| `impl Drop`；`if std::thread::panicking()` 首动作 | L2389 / L2392 |
| `checked_read_canonical` / `checked_install_canonical` / `checked_clear_canonical` | L2501 / L2513 / L2523 |
| `class_matches`（GetClassNameW + GetClassLongPtrW GCLP_HMODULE） | L2534 |
| `canonical_matches` / `window_is_live` | L2557 / L2562 |
| `WM_NCCREATE`（into_raw 一次 L2592；outstanding L2594；checked install L2595） | L2584 |
| `WM_NCDESTROY`（Rtmp L2615；checked clear L2619；claim L2620；Default 后释放 Rwin L2624） | L2606 |
| `with_canonical_signals` | L2664 |

## 4. 源码审计清单（source/compile PASS；运行未证明）

| # | 契约 | 结果 | 证据/说明 |
|---:|---|---|---|
| 1 | **零 GWLP_USERDATA** read/write/deref/compare/fallback/import | **PASS（源码）** | 全文件 grep `GWLP_USERDATA` = NONE；`with_canonical_signals` 只读私有槽；无 UD fallback |
| 2 | 唯一 `R_win` raw 一次；`R_res`/creator；context raw + outstanding **先于** checked install；无 alias force clones；无新字段 | **PASS（源码）** | L2592 `Rc::into_raw` 一次；L2594 outstanding；`raw_window_ref` 复用既有字段；无新增 struct 字段 |
| 3 | checked canonical install/read/clear：SetLastError 0/GetLastError/old identity/readback；0 歧义区分 | **PASS（源码）** | L2501/L2513/L2523；install 确认 0/err/readback；clear 确认 old==raw/err/readback 0 |
| 4 | WM_NCDESTROY：canonical only → 独立 Rtmp increment/fromraw → destroyed/recheck → checked clear → 仅 confirmed claim → Default 持 Rtmp → Rwin 物理释放 **AFTER** Default → Rtmp drop；无 TLS/alloc/waits/unwind/native cleanup reentry | **PASS（源码）** | L2606–L2627；`Rc::into_raw` 不在 callback 偷 Rwin；canonical 空/读错直接 DefProc，无 UD fallback |
| 5 | Owner 先证明正确 class/module 再解读 extra；locals 在 TLS 外；GetClassNameW 精确长度 + GetClassLongPtrW(GCLP_HMODULE)；class mismatch 不活跃 | **PASS（源码）** | L1627/L1641/L2534/L2562；无 foreign active；class/module 双匹配后才 canonical |
| 6 | OldGone FIRST = `destroyed || !IsWindow`；DestroyWindow 后同一谓词；活跃销毁需 class+canonical+!destroyed（+IsWindow）；仅 HWND 数值不销毁 | **PASS（源码）** | L2191/L2222; health/set/get/show/Drop 一致；identity 不确定 Err 保留 |
| 7 | pre-key 普通 Err 只允许 known OldGone + Rwin 已回收/无关联；可能存活/未确认/Ok anomaly **先 insert_window hidden 记录再 panic**；policy 永不得 key/hidden Ok/Show；Rres+Rwin 保留 | **PASS（源码）** | L1869；hidden 记录 L1913/L1978；ordinary Err 仅无窗口/NC OldGone；panic 在 callback 外；无新 marker |
| 8 | §6.1 unwinding Drop **首动作** `thread::panicking()` 返回；不访问/移除 TLS、不做 native/GDI/class、不 claim raw；TLS 后续只释放 Rust 容器/Rres；普通 Drop 独立 best-effort | **PASS（源码）** | L2392 首语句；normal Drop L2389–L2460；未新增 Drop cleanup impl；OS/线程退出清理未知，不假确认 |
| 9 | DIB bitmap 成功返回后**先登记**再判 bits null；统一 cleanup；无 ignored Delete 吞失败 | **PASS（源码）** | L2043 在 bits null 前；`cleanup_gdi` 保留失败字段；无 `let _ = DeleteObject` 路径 |
| 10 | BootstrapReusable / ClassTombstone 既有语义保留；最后窗口 unregister 失败保留 naked key/class 重试；非新框架 | **PASS（源码，沿用）** | `ensure_class`/`finish_class_if_last`；未改其协议 |
| 11 | 无新增 Rust struct 字段/actor/queue/timer/reaper/hook/公共 API/测试/依赖；只新增私有 const/helper/import | **PASS（源码/编译）** | 仅 backend 私有；Cargo 未改 |
| 12 | 运行/原生正确性（像素、焦点、穿透、WGC 排除、真实清理） | **未运行（本 gate 不授权）** | `--no-run`；无 binary |

## 5. 边界与后续门

- 本报告只证明 **compile/link + 源码结构**；不证明 Rc 运行时、Windows HWND/GDI/class 实际回收、物理可见性、非激活、穿透、WGC 排除或 affinity 真机行为。**不得**据此宣称 feature/runtime complete 或整体 007 验收。
- 未执行：binary/默认测试/旧 22 重跑/fake 22/ignored L2/桌面/WGC/窗口应用/workspace/fmt/check/installer；未提交/推送。
- 规格仍 **Approved**；B3、真实 L2、最终 acceptor 仍未完成。父会话必须阅读**全部新后端 + 实际 diff + 日志/哈希**；独立 whole-backend reviewer 与 watchdog 检查点 mandatory；本报告是源码审计清单，**不是**最终 approval/acceptance。

## 6. 变更文件

- `src-tauri/src/region_border.rs` — **仅** `#[cfg(windows)] mod windows_backend` 私有实现及其附着 backend 文档注释；header/reexport/closed policy/tests suffix 不变。
- `docs/milestones/007-windows-adapter-single-slot-green.md` — 本报告。

无其他文件改动；无提交、无推送。
