# 007 Windows 适配器单一可信存储修正方案（CLOSED — compile/source only）

- 日期：2026-11-11
- 状态：**CLOSED — 仅编译/源码门**。唯一交付及 --no-run 已完成，父会话与独立完整源码复核通过，watchdog 最终 GO；证据见 single-slot-green 报告及 source-review §15–16。预算 **1/1 已消耗**，本计划不再授予修补/编译/运行权限；旧 Rev2 STOP 保留，不代表 Windows 运行验收。
- 用户授权原文：问：“是否批准改用‘单一可信存储’的简化方案？先重新审查，通过后仅允许一次实现；验证失败即停止。” 答：**“单一存储方案（推荐）”**。本文件是该新方向的 clean replacement，不是 Rev2 双槽计划的第三层补丁，也不重开已 CLOSED 的 B2。
- 历史 STOP：watchdog `ses_e4b1e98c9ffeExjc1a54xICxmh` 在 cap 处 STOP Rev2：先读 userdata 再 `SetWindowLongPtrW(UD)` 清除不是 compare-and-clear；外部 writer 可在两步之间替换，导致在发现 mismatch 前覆盖 foreign；install 路径也有竞态。Oracle 承认此前 APPROVED 对保证的表述过强；不再修补 Rev2。旧方案文件 `docs/reviews/007-windows-adapter-reclamation-plan-2026-11-11.md` 已标 **HISTORICAL/STOP**，其 Rev1/Rev2 历史保留但不得实现。
- 实施前首次 Native 源码基线、**已被拒收**：254,412 B，SHA256 `72A9A87CBDD34757856262DC9071881F2B2E306A9E35C5D6B7F63502F906E746`。唯一修正后源码为 260,459 B / `0B2F8679…DC65410`；预算 **1/1 已消耗**，不自动追加。
- Oracle 最初的只读建议是本方向来源，不曾单独授权实现；目前双方已正式批准包含 unwind-ordering 的方案，watchdog 新方向检查点已 GO。

**MUST 映射**：1→§3；2→§4；3→§5；4→§6；5→§7；6→§8。

## 1. 冻结不变量（不得改写）

| 项目 | 冻结值 |
|---|---|
| 已闭合策略代码 | 52,199 B，SHA256 `935E71BBE2356FFFAD12C5136F6FA68C8F82AB7C95ADAEE0FF9BD204541C2704`，完整连续子串 |
| 冻结测试后缀 | 139,506 B，SHA256 `6FB2D16C54B12D39E916015F78DA0453176D69EEA702DDB4A388BE514149102A`，逐字节 |
| L2 fixture `src-tauri/tests/region_border_windows.rs` | 45,872 B，SHA256 `135C891F078BE7046A9E40AA8C71A312566A10B1749EFFAD6C98343102E791CB` |
| icon | SHA256 `7A75…208D`（父会话冻结；本轮不重算） |
| manager 公共签名 / `BorderNative` trait / pipeline 接口 | 8 / 9 / 3，不变 |
| 依赖/Cargo/feature/Cargo.lock | 不变（不加 Wdk/feature；无新 Rust 字段/actor/queue/public API） |

- 只改 `#[cfg(windows)] mod windows_backend` 私有实现；不新增生产测试钩子、兼容 shim、第二状态机或生命周期框架。
- 单一可信存储是 **Win32 私有窗口扩展槽 NativeStorage**，不是新的 Rust 所有权框架；不新增 `WindowResources`/`NativeState`/`CreateContext` 的 Rust 字段。若实现发现既有字段无法表达，必须停下修订本方案，不得隐式扩维。

## 2. 方向：一个 class-owned canonical slot；完全移除 GWLP_USERDATA

- 唯一可信指针存储：`WNDCLASSW.cbWndExtra = size_of::<*const WindowSignals>() as i32`；私有索引 `CANONICAL_SLOT = WINDOW_LONG_PTR_INDEX(0)`。
- canonical slot 存**同一个唯一 `R_win`** 的 raw；不增加第二个强引用；类独占，只由本类的 owner-serialized 代码写入。
- **完全移除 `GWLP_USERDATA`**：后端零 read/write/deref/identity condition/fallback；`DefWindowProc` 不需要我们的 userdata。删除相关 import/用法；不存在“UD 外部 writer”参与判定的路径。任意 UD writer 因此**无关**（我们从不访问），不声称对 UD 有任何序列化保证。
- 私有 slot 的任意损坏在既有 bounded failure model 之外（class-owned、无外国写者）；我们不伪造 CAS 保证：install/detach 用 `SetLastError(0)` + `SetWindowLongPtrW` + `GetLastError` + readback 的 checked 序列，串行化来自“仅本类代码、仅 owner 线程”。
- `CreateContext` 既有 `raw_userdata` 私有字段**复用**，文档明确它是**单一 `R_win` raw**（历史字段名可保留；若为清晰改成私有 `raw_window_ref` 也不新增字段）；`attached` = canonical installation **confirmed**。无额外 Rust 字段。

### 2.1 所有权账本（ownership ledger，不用通用数值计数）

| 阶段 | 强引用/责任 |
|---|---|
| 稳定运行时 | `R_res`（`WindowResources.signals`）+ 唯一 `R_win`（canonical raw）；slot 是 raw 镜像，不另计 |
| attach | creator `signals` + `CreateContext` clone + `R_win` 一次 `Rc::into_raw`；成功登记后 context clone 释放，稳定为 `R_res + R_win` |
| WM_NCDESTROY | explicit destroy 时另有 `R_snapshot`；`R_tmp` 由 canonical `increment_strong_count`+`from_raw` 建立（保护性，不是 `R_win`）；确认 detach 后 `claim` 释放 `R_win` 一次，Default 后释放 `R_tmp` |
| failed/partial attach | creator/context/raw；无关联可证且窗口已不存在 → 回收 `R_win`；否则 hidden 记录或 fail closed 保留 `R_win` |
| Drop | 只在 positive OldGone 时 claim/release；身份/存在不确定时 `R_res` 释放但 `R_win` 仍存活（window-owned） |

## 3. MUST1 — Attachment / ownership transfer（精确）

1. `R_win = Rc::into_raw(Rc::clone(&context.signals))` **一次**；context 记录 `hwnd`、raw、并先把 `signals.window_ref_outstanding = true`（在任何 install 尝试前）。context 只在 `CreateWindowExW` 调用期间存活，不把 context 指针存入 slot。
2. checked install canonical（slot 初始 0）：
   - `SetLastError(ERROR_SUCCESS)`；`prev = SetWindowLongPtrW(hwnd, CANONICAL_SLOT, raw)`；`err = GetLastError()`；`after = checked_read(hwnd, CANONICAL_SLOT)`。
   - 成功 = `prev == 0 && err == ERROR_SUCCESS && after succeeded && after.value == raw`；任何偏差（含 0/旧值不明）→ 不确认。checked_read 在 Get 前清 last-error，并区分有效零与 API 失败；该规则也用于所有身份读取和 clear 的读回。
3. 确认成功 → `attached=true`，返回 DefWindowProc，创建继续；成功后记录 `R_res` 与唯一 `R_win`。
4. 未确认/partial → `attached=false`，**不 drop `R_win`**，返回 0 中止；责任保留，交由 §6 的 Err/异常路径。**canonical 仍可能持有 raw 时不得 claim**。
5. 不伪造 compare-and-swap：canonical 的写入边界是本类私有窗口扩展和 owner 线程；外部 UD writer 无关（从不访问）。checked 序列只用于检测 install/clear 的实际结果与身份，不声称跨线程原子 CAS。

## 4. MUST2 — WM_NCDESTROY（canonical only）

```text
WM_NCDESTROY:
  canon = checked_read(CANONICAL_SLOT)     // SetLastError(0) + GetWindowLongPtrW + GetLastError
  if canon read failed OR canon 确认 0:
      return DefWindowProcW(...)           // 不 fallback 任何 userdata；owner 后续凭 saved raw + positive OldGone 回收
  // canon 非空：trusted private slot，代表唯一 R_win（class-owned 契约）
  Rc::increment_strong_count(canon)
  let rtmp = Rc::from_raw(canon)           // distinct protective ref; NOT R_win
  rtmp.destroyed.set(true); rtmp.needs_recheck.set(true)
  let cleared = checked_clear(CANONICAL_SLOT, canon)
  // checked_clear: SetLastError(0); prev=SetWindowLongPtrW(slot,0); err=GetLastError();
  //                after=checked_read(slot); success =
  //                prev == canon as isize && prev != 0 && err == 0
  //                && after succeeded && after.value == 0
  let claimed = cleared && rtmp.window_ref_outstanding.replace(false)
  let result = DefWindowProcW(...)         // rtmp held through default + nested callbacks
  if claimed { drop(Rc::from_raw(canon)) } // R_win released once, AFTER default
  drop(rtmp)                               // then protective ref dropped
  return result
```

- 只读 canonical；**零 UD 读写**；canonical 0 的 checked read 若 `GetLastError` 非零或身份不明 → 视为不确定，不 deref/不 claim（仍调用 DefWindowProcW，保留责任）。
- clear/read 不确定 → 不 claim，保留 `R_win`/outstanding；owner 稍后按 `signals.destroyed || !IsWindow` 的 positive OldGone 凭记录 saved raw 回收。`signals.destroyed` 在 canonical 存在时设置；callback 不返回前 outer 不运行（同 owner、无 manager/native 清理重入；default 嵌套只碰 Cell）。
- WndProc 内无 TLS/等待/分配/panic/unwind；无 Native cleanup 重入；`R_tmp` 保护 Default 与嵌套回调。canonical 为空时不得回退 UD；无 `destroyed` 标记时 outer 只能依赖 `IsWindow==false`。

## 5. MUST3 — Owner 身份：先证明正确窗口类，再解读扩展字节

- 复用 `NativeState.class_name`/`hinstance`；在**短 TLS 借用内复制为 locals**，释放借用后再调用 Win32。
- 对可能复用的 HWND，先查询：
  - `GetClassNameW(hwnd, &mut [u16; 256])`，精确比较长度/UTF-16 与保存类名；
  - `GetClassLongPtrW(hwnd, GCLP_HMODULE)`，比较保存的 `hinstance`（module handle）。
- 只有在 **class + module 精确匹配**后，才允许解释该 HWND 的 window-extra；其他类的窗口 extra=0 不能当作可信 canonical。
- 自有窗口判定：class match + checked canonical read == `signals_ptr`（保存的同一 allocation）+ `!signals.destroyed`（+ `IsWindow`）。**UD 完全不读**。只有此证明允许本窗口的 active `DestroyWindow`。
- `positive OldGone` FIRST = `signals.destroyed || !IsWindow`；DestroyWindow 之后使用**同一**谓词；绝不仅凭 observed HWND 数值/数值相同做活跃销毁。
- `window_is_live`/health/set_exclusion/show/get_exclusion 一致使用 own-class + canonical；class mismatch/身份不明 → 返回 not-live/Err，不做任何 foreign active 操作。Callback provenance 由本类 `CreateWindowExW`/WndProc 契约保证。

## 6. MUST4 — Pre-key creation Err / partial attach / Ok anomaly（精确交接）

- 复用既有 `CreateContext` 字段与 `NativeState.windows`/`insert_window`，不新增字段/API。
- **ordinary Err 只允许**：已知 OldGone（`signals.destroyed` 或 `observed==0` 或 `IsWindow==false`）**且** `R_win` 已回收/无原始关联。若 `outstanding/raw` 不一致无法回收 → fail closed，不普通 Err。
- 窗口可能存在/未确认（partial/uncertain attach）：
  1. 用既有 `insert_window` 登记 hidden key（`hwnd`/`signals` Rc/`signals_ptr`/raw/outstanding；`expected_visible=false`；不交给 policy）；
  2. 在 callback 外 panic，进入既有 owner-Fault/owner-death；manager 失效并阻止新 admission/Show；policy 从未得到 key，不会 Show；
   3. adapter 的 **unwinding Drop 必须按 §6.1 早退**，不得先做原生清理而延迟 owner-Fault；记录留在 owner TLS，未确认 `R_win` 保留。普通 Drop 的 best-effort 清理不得套用于此分支。
  - 该路径仍是既有 TLS/key/记录，无新 Rust 字段；若既有记录无法表示（例如 key 溢出），fail closed，不 invent 字段/API。
- **拒绝 hidden Ok**：policy 在 create Ok 后会立即进入 set_exclusion/show 路径；不能在不改 policy/API 的前提下保证在 Show 前失败。因此采用上述私有 owner-Fault 路径（更安全，仍跟踪并阻断 admission）。
- `CreateWindowExW Ok` 异常：仅当 canonical install **confirmed**（`attached=true`）且 raw 有效才正常返回 key；否则按上面 hidden 记录 + owner-Fault 处理，**绝不返回 Ok/Show**。
- 所有 native 调用在 TLS 借用之外；callback 不借 TLS。

### 6.1 Integration ordering（watchdog 唯一有界 DOC delta；双方已批准方案）

- 当前 `region_border.rs:1041–1046`：catch_unwind 内的 worker_loop 拥有 boxed adapter；panic 展开先执行 adapter Drop，之后才运行 handle_owner_death。不能把“发起 panic”当作“已公布 dead/失效 registry”。
- **Unwinding Drop**：首先检查 `std::thread::panicking()`；为 true 时立即返回，不移除/访问适配器资源 TLS，不调用 DestroyWindow、GDI、类或其他原生清理，不 claim/release 未确认的 raw `R_win`，不制造任何清理确认。无需、也不得修改冻结 policy 来提前公布故障。
- **保留链**：NativeState/windows/资源记录留在既有线程 TLS，`R_win` 保持 callback signals 分配有效；bootstrap Rust 字段自行释放不代表原生资源已清理。catch_unwind 返回后，由既有 handle_owner_death 先失效 token、设置 dead 并发布 fault；该发布不得被适配器 unwind 清理阻塞。
- **TLS / 线程退出**：后续 TLS 析构仅释放现有 Rust 容器与 resource/creator 引用，不主动 claim callback-owned raw，不添加 NativeState/WindowResources 析构清理。callback 独立于 TLS、可由尚 outstanding 的 `R_win` 保持；Windows 在线程/进程退出时的原生回收及回调时机不在此 gate 得到证明。不得因此标 ConfirmedDestroyed；未确认资源仍为故障/清理未知。
- **普通非 panic Drop**：保持 owner-thread best-effort 路径，按 §5 的类/身份/OldGone 清理自己的窗口、GDI、类；失败不得伪造确认或释放仍有原始关联的 `R_win`。错线程 Drop 不进行原生操作。普通路径与 unwind 路径分别审阅。
- 这是同一单槽假设的一次文档校正，不增加字段/API/reaper/actor/hook/测试/依赖，不重开 B2。复用既有 whole-backend 审阅，对 prepare/show/health/dispose/shutdown/panic→Drop→fault 的跨层顺序做一次有界核对，不继续逐字段修补。
- 本 delta 后须同一 plan-reviewer 与 oracle 均 APPROVED；任一仍 NEEDS REVISION 或需要 policy/API/字段/架构变更，立即 STOP 回用户，不自动追加方案或实现次数。

## 7. MUST5 — GDI 与 BootstrapReusable（保留已接受项）

- C（已接受）：`CreateDIBSection` 成功返回 bitmap 后**先**登记 `gdi.bitmap`，再判 `bits.is_null()`；bits=null 返回 Err，交由统一 `cleanup_gdi` 恢复/删除；不 `let _ = DeleteObject` 吞掉清理失败；SelectObject invalid/部分状态保留所有权。
- D（已接受）：BootstrapReusable 适配器类保留用于复用；普通 create Err 只在正面窗口不存在且无原始关联；ClassTombstone 仅用于最后一个窗口 `UnregisterClassW` 失败——保留 `class_registered`/类名/HINSTANCE 与无 HWND/GDI 的 tombstone/key，重试只做类清理；不是新框架。
- A/B 其余已接受语义保留：单槽、single owner、positive OldGone、active destroy 双条件（class+canonical+!destroyed），无 foreign destroy。
- 机械 `TranslateMessage let _` 不属本方案；仅在既有 watchdog 条件许可下随未来获批交付处理，不单独成轮。

## 8. MUST6 — 唯一交付的有界验证（仅获准编译/链接）

| 项目 | 计划 |
|---|---|
| 唯一命令 | `cargo test -p screen-rec --test region_border_windows --no-run`（compile/link only；UTF-8 双 `ReadToEndAsync`、实际退出码/原始日志） |
| 源码 gate | 父会话 + 独立 reviewer 阅读**整个**新后端/完整 diff；结构性证明**零 `GWLP_USERDATA` 访问**、唯一 `R_win` 一次所有权转移、canonical checked install/clear、exact claim、class identity |
| 不可变 | policy 52,199 B/`935E…2704` 连续；tests 139,506 B/`6FB2…102A` 逐字节；L2 `135C…91CB`；icon `7A75…208D`；8/9/3 与依赖不变 |
| 禁止 | 执行 binary、fake/22 重跑、ignored L2、桌面/WGC、workspace/fmt/installer |
| 失败 | STOP/watchdog；不自动 append pass、不扩维、不重开 B2 |

- 本方案不声称 Rc/Windows 运行时/真机清理正确；compile/source 通过也不是原生运行验收。B3/真实 L2/最终 acceptor 仍 pending；规格仍 Approved。

## 9. 审查门与未决

- 同一 plan-reviewer 与 oracle 已独立 **APPROVED**，watchdog 新方向检查点 **GO**；因此唯一一次实现可启动。之后仍须完整新后端/diff、编译原始日志和不变量证明的独立源码 gate；失败不得自动重试。
- 首次 whole-backend 源码仍 NEEDS REVISION；同会话对本单槽替代方案（含 §6.1）已 APPROVED，不把方案批准混同于首次源码通过。
- **方案阻塞已由双方复核关闭**：§6.1 的 unwind-before-Fault 契约和有界跨层核对均 APPROVED。未来实现仍未证明；若既有字段不能表达 hidden 记录或 unwind 保留链，停止而非扩围。不得据此宣称首次源码已接受。
- 本文件是已闭合的 clean replacement，不重开旧 B2；正文保留当时批准的实现与验证契约，不再授予追加执行权限。后续 B3 须独立规划和审核；本门通过不代表功能完成。
