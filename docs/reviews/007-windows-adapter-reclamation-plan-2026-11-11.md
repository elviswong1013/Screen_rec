# 007 Windows 适配器回收语义修正方案（HISTORICAL / STOP；原 Rev2 Draft）

> **HISTORICAL / STOP（2026-11-11 后续；不得实现）**：watchdog `ses_e4b1e98c9ffeExjc1a54xICxmh` 在 cap 处 STOP Rev2：先读 userdata 再 `SetWindowLongPtrW(UD)` 清除不是 compare-and-clear；外部 writer 可在两步之间替换，导致发现 mismatch 前覆盖 foreign，install 路径也有竞态。Oracle 承认此前 APPROVED 的保证表述过强。用户已授权改用“单一可信存储”简化方向；新计划为 `docs/reviews/007-windows-adapter-single-slot-plan-2026-11-11.md`。**本文件下方 Rev1/Rev2 历史保留，仅作记录，不再作为实现依据。**

- 日期：2026-11-11
- 状态：**HISTORICAL / STOP（原 Rev2 Draft；已被 single-slot 方向取代；不授权实现）**。首次 Native 后端 compile/link PASS，但源码 gate **未接受**；watchdog **WARN**，plan-reviewer / oracle 对首次交付及旧草案均 NEEDS REVISION。Rev2 双槽假设随后被 watchdog 在 cap 处 STOP（UD read-then-Set 竞态）；下方内容仅保留 Rev1/Rev2 历史，不再等待审查或作为实现依据；新方向见 `docs/reviews/007-windows-adapter-single-slot-plan-2026-11-11.md`。
- 前置历史：`docs/reviews/007-windows-adapter-source-review-2026-11-11.md`（A–D findings）、`docs/reviews/007-windows-adapter-plan-2026-11-11.md` §2/§3/§4、`docs/milestones/007-windows-adapter-green.md`（历史 compile 证据）。旧 B2 STOP/闭合不重开。
- **一次未来生产修正预算尚未批准、尚未消耗**；失败即 STOP/watchdog，不自动 patch-run。本方案不执行命令、不构建、不跑测试、不改生产/测试/Cargo/依赖。
- 当前首次源码未变：254,412 B，SHA256 `72A9A87CBDD34757856262DC9071881F2B2E306A9E35C5D6B7F63502F906E746`。

## 0. Revision 历史与本次 delta

**Rev1（已被本 Rev2 取代的 A 指针方案）**：曾以 `GWLP_USERDATA` 的 raw 作为 WM_NCDESTROY 的 `Rc::from_raw`/`increment_strong_count` 唯一指针来源，`with_signals` 也直接 deref 任意非空 userdata。oracle 指出该建议不完整：**支持 userdata 身份丢失/替换时，replacement 指针可能无效；保留原始 `R_win` 并不能使 replacement 变成有效指针**。因此 Rev1 的 A 方案作废，历史保留于此。

**Rev2 delta（本文件）**：

1. 新增**私有窗口扩展槽**作为 canonical pointer provenance（§2）；回调只读 canonical 槽，userdata 只作身份比较，永不 deref。
2. 明确 attachment/failed-attach/detach-fail/Drop/reuse 映射与 Rc 计数（§2.5）。
3. WM_NCDESTROY 改为两个原始关联（canonical 槽 + userdata）分别 checked detach，确认后才 claim/release 唯一 `R_win`（§3）。
4. 两处一致性修正：DestroyWindow 之后统一使用 `positive OldGone` 谓词（§4）；pre-key matrix 为权威，活跃 DestroyWindow 必须同时有 canonical/UD 身份且 `!oldSig.destroyed`，成功返回异常行同样禁止仅凭 HWND 数值销毁（§6）。
5. 保留已接受的决策：C（bitmap 在 bits 判空前登记）、B（仅正面 OldGone 才回收）、D（BootstrapReusable）；不扩大范围。

## 1. 冻结范围与 NativeStorage 边界

| 项目 | 冻结值 |
|---|---|
| 已闭合策略代码 | 52,199 B，SHA256 `935E71BBE2356FFFAD12C5136F6FA68C8F82AB7C95ADAEE0FF9BD204541C2704`，完整连续原始子串 |
| 冻结测试后缀 | 139,506 B，SHA256 `6FB2D16C54B12D39E916015F78DA0453176D69EEA702DDB4A388BE514149102A`，逐字节不变 |
| L2 fixture `src-tauri/tests/region_border_windows.rs` | 45,872 B，SHA256 `135C891F078BE7046A9E40AA8C71A312566A10B1749EFFAD6C98343102E791CB`，不变 |
| 当前首次源码 | 254,412 B，SHA256 `72A9A87C…E746`（本方案不改） |
| manager 公共签名 / `BorderNative` trait / pipeline 接口 | 8 / 9 / 3，不变 |
| 依赖/Cargo/feature/Cargo.lock | 不变（不加 Wdk/feature） |

- 只允许改 `#[cfg(windows)] mod windows_backend` 的**私有实现**；不新增 public helper API、生产测试钩子、兼容 shim、第二状态机、actor、队列或 timer。
- **NativeStorage 声明（与“no new Rust framework”一致）**：§2 的 canonical slot 是 Win32 的**每窗口扩展字节**（`WNDCLASSW.cbWndExtra` + 私有索引 0），属于既有窗口类/opaque key 内的 native storage；它**不是**新的 Rust 资源对象/registry/TLS 映射/公共 API/生命周期框架，不新增 `WindowResources`/`NativeState` 的 Rust 字段。若实现需要新增 Rust 字段，必须先停下修改本方案，不能在实现中隐式扩围。
- `TranslateMessage` 的 `let _ =` 机械项：watchdog 已**有条件**许可其并入未来获批的内聚交付；它不是 A–D 的一部分，不单独形成一轮；当前不写代码。

## 2. 阻塞项：canonical pointer provenance（私有窗口扩展槽）

### 2.1 问题边界

- 已支持 **userdata 身份丢失/任意替换**：`GWLP_USERDATA` 可能被写成 foreign/无效值，或与原 raw 不同。
- 因此 **任何回调都不得 deref userdata**，也不得把 userdata 当成 `Rc::increment_strong_count`/`Rc::from_raw` 的指针来源。原 `with_signals`（约 L2536）直接 deref 任意非空 userdata 必须被替换。
- 仅保留原始 `R_win` 并不能使 replacement userdata 变有效；只能避免原引用泄漏，不能证明 replacement 可读。

### 2.2 唯一 `R_win` + 两个 raw 关联

- `R_res`：`WindowResources.signals` 的一个强引用。
- `R_win`：**恰好一个**强引用，在 WM_NCCREATE 用 `Rc::into_raw(Rc::clone(&context.signals))` 创建一次；由**两个 raw 关联**共同表示：
  1. canonical 私有窗口扩展槽（class-owned，见 2.3）；
  2. `GWLP_USERDATA`（历史/身份比较，永不 deref）。
- 两个关联都只是同一个 `R_win` 的 raw 镜像，**不各自增加强引用**；不得为每个关联 invent 第二个 strong ref。
- `window_ref_outstanding` 语义（保留父会话预审澄清）：表示 `R_win` **尚未被 claim/释放（unclaimed）**，**不是**“userdata 仍 attached”或“两个关联都还在”。它可以为 true 而一个/两个关联已丢失/替换；只有确认回收或确认无原始关联后才置 false。
- `WindowResources.window_ref_raw` 保存同一个 canonical raw；`signals_ptr` 也是同一地址；不新增字段。
- 维护不变量：**canonical 槽非空 ⇒ `R_win` 仍 outstanding（unclaimed）**；`outstanding=false` ⇒ canonical/userdata 预期已清除/foreign。合法路径须先确认解除 canonical 再 claim；该不变量遭任意私有存储破坏的情形不提供恢复保证，也不要求回调在 deref 前通过同一不可信指针读取 Cell 来自证。

### 2.3 Canonical slot（class-owned，显式写定）

- 注册类时设置：
  - `WNDCLASSW.cbWndExtra = size_of::<*const WindowSignals>() as i32`（x64 为 8）；
  - 私有索引 `const CANONICAL_SLOT: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX(0);`（需私有导入 `WINDOW_LONG_PTR_INDEX`）。
- 该类独占该 pointer-sized slot；所有本类窗口由 Windows 初始化为 0。无其他代码使用该 window-extra 字节。
- 读取/读回的零值也可能是 API 失败：私有 checked_read 在调用前 SetLastError(0)，按返回值及 GetLastError 区分有效零与失败；读失败是“不确定”，不得当作空槽、foreign 或原始关联已解除。回调读 canonical 失败则不 deref/不 fallback；读 userdata 失败则保留原引用及 canonical。该规则也用于 attachment/rollback、身份判定与 checked_clear 的读回。
- Slot 存 canonical `*const WindowSignals`，代表**同一个既有 `R_win`**，不增加计数。
- `WNDCLASSW.cbWndExtra` 为既有字段，不改变 opaque key、类名、公共 API、Rust struct。
- 明确失败模型：**该私有 slot 的任意损坏在 failure model 之外**（class-owned，无外国写者）；install/detach 仍做 checked old value/`GetLastError`/readback。**userdata 的任意替换在支持范围内**，但只读比较，不 deref、不覆盖 foreign replacement。

### 2.4 回调与身份读取

- `with_signals` 替换为 `with_canonical_signals`：只 `GetWindowLongPtrW(hwnd, CANONICAL_SLOT)`；非空则在该闭包调用内 `&*raw` 执行；空则不做任何 userdata fallback。
- WM_DPICHANGED / WM_DWMCOMPOSITIONCHANGED / WM_DISPLAYCHANGE / WM_STYLECHANGED / WM_WINDOWPOSCHANGED 均只经 canonical；无 TLS/分配/panic/unwind。
- 非破坏性 owner 操作（set_exclusion/get_exclusion/show/health）用 **canonical 身份**：`GetWindowLongPtrW(hwnd, CANONICAL_SLOT) == signals_ptr && !destroyed && IsWindow`；userdata 不 deref，可在需要时做只读身份比较。
- 活跃 `DestroyWindow` 的身份前置条件见 §4/§6：canonical 与 userdata 都必须等于记录的 canonical raw，且 `!signals.destroyed`；不满足则不做活跃销毁。
- `WM_NCCREATE` 安装协议见 2.5；`WM_NCDESTROY` 协议见 §3。

### 2.5 Attachment / failed attach / detach fail / Drop / reuse 映射与计数

**CreateContext 既有字段语义（不新增字段）**：

| 字段 | Rev2 语义 |
|---|---|
| `signals` | creator `Rc`（resource/creator 侧） |
| `hwnd` | WM_NCCREATE 观察到的 HWND |
| `attached` | **两个关联都 checked 成功**（仅成功 create 用）；partial/uncertain 为 false |
| `raw_userdata` | **单一 `R_win` raw**（不再特指 userdata）；只在 `Rc::into_raw` 后非空 |
| `signals.window_ref_outstanding` | `R_win` 责任/未 claim；在任何 install 尝试前置 true |

- **正常 attach**：`Rc::into_raw` 一次 → canonical 槽 checked install → userdata checked install → 两者均成功才 `attached=true`，返回 DefWindowProc；成功后 `R_res + R_win = 2`（两个 raw 只是镜像）。
- **NativeContext 生命周期**：`CreateContext` 只在 `CreateWindowExW` 调用期间存活（安全栈/Box 生命周期）；`R_win` raw 仅创建一次；不得把 context 指针存入 userdata/canonical slot。`CreateContext` 字段按上表复用，**不新增字段**；若实现发现既有字段不足以表达，必须先停下修订本方案，不能隐式扩围。
- **partial/uncertain attach**：任一 install 未确认即 `attached=false`，返回 0 中止创建；**不在 callback 内 drop R_win**。`outstanding=true` + raw 保留；CreateWindowExW 的 Err/异常路径负责：正面无窗口/两关联均不指向 raw → 才回收；任一原始关联可能仍指向 raw → 保留并 fail closed（需要的 hidden 记录用既有 key/字段）。
- **failed attach reclaim**：仅当“两关联均 checked detach”**或**“正面 OldGone（`IsWindow==false`/无窗口）”才 `Rc::from_raw(raw)` drop；raw 空但 outstanding 仍真 → fail closed，不假装回收。**不得**留下未跟踪的潜在窗口：窗口存在且身份/关联不确定时保留责任并 fail closed，绝不以普通 Err 隐藏。
- **detach fail**：任何原始关联的 clear/readback/old value/`GetLastError` 不确定 → 不 claim、不释放；若 userdata detach 不确定，优先保留 canonical 槽可用（供同一 `R_win` 的默认处理/嵌套回调），直到正面确认清理。绝不 overwrite/deref foreign userdata。
- **Drop**：只在正面 OldGone 时 claim/release；身份不确定或窗口仍存在时 retain `R_win`（`R_res` 释放后 allocation 仍由 window-owned `R_win` 保留）；不制造显式确认。
- **reuse**：新窗口的 canonical 槽为 0；不重用旧 window slot/raw；opaque key 单调；类 BootstrapReusable 见 §6。

**失败 attach / 回滚精确判定（CreateWindowExW Err，或 Ok 但非双关联异常）**：

```text
observed = context.hwnd
raw      = context.raw_userdata      // single R_win raw, or null
outstanding = context.signals.window_ref_outstanding.get()

if outstanding == false:
    // R_win 已 claim/释放；raw/slots 不得再作为有效指针使用
    // 若窗口不存在，或 signals.destroyed（已知 OldGone）：普通 Err（类保留）；
    // 若窗口仍存在且 !destroyed：不活跃销毁、不 from_raw；fail closed（不普通 Err）
else if observed == 0 OR !IsWindow(observed):
    // 正面无窗口：可回收 R_win
    if raw.is_null(): fail closed
    else: outstanding=false; drop(Rc::from_raw(raw)); ordinary Err (class retained)
else:
    // 窗口存在：只读两个关联，不 deref
    canon = GetWindowLongPtrW(hwnd, CANONICAL_SLOT) as *const WindowSignals
    ud    = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowSignals
    canon_ours = canon == raw
    ud_ours    = ud == raw
    if signals.destroyed.get():
        // 已知 OldGone（NC 已处理）：原始窗口已结束；可回收 saved R_win
        // regardless slots；不活跃销毁可能已复用的 HWND；普通 Err
        if outstanding && !raw.is_null():
            outstanding=false; drop(Rc::from_raw(raw))
        // ordinary Err (class retained)
    else if canon_ours && ud_ours:
        // §6 活跃销毁唯一允许分支：canonical+UD 双身份且 !OldSig（已由上一分支排除）
        DestroyWindow(hwnd)
        // 关键一致：与 §4 同一 positive OldGone 谓词，不以 IsWindow 一刀切
        if signals.destroyed.get() OR !IsWindow(hwnd):
            // 正面 absence：outstanding/raw 有效则回收；普通 Err（类保留）
        else:
            // 未确认：保留 R_win/记录；fail closed；不普通 Err
    else if !canon_ours && !ud_ours:
        // 没有任何原始关联指向 raw：可回收 R_win（若 outstanding+raw 有效）
        // 但窗口无身份；无活跃销毁；fail closed（不普通 Err）
    else:
        // partial identity / UD foreign：禁止活跃销毁
        // 对 canon_ours/ud_ours 的关联逐一 checked_clear；foreign/非 raw 的关联
        // 不 deref、不覆盖
        all_original_detached = (每个 ours 关联都 confirmed detach)
        if all_original_detached && outstanding:
            outstanding=false; drop(Rc::from_raw(raw))   // R_win 唯一释放
        else:
            // 任一原始关联不确定/仍 ours：保留 R_win；可用既有 key 插入 hidden
            // 记录后 fail closed；绝不普通 Err、绝不遗留未跟踪潜在窗口
        // 窗口仍存在且无完整双身份：fail closed
```

- 普通 create Err **只**在 `outstanding==false` 且窗口已不存在，或正面无窗口/两关联均不指向 raw **且**窗口不存在时；窗口仍存在时一律 fail closed（可保留 hidden 记录），不以普通 Err 隐藏。
- 活跃 `DestroyWindow`（成功返回异常/Err 路径）严格按 §6 矩阵：canonical/UD 双身份都等于 raw 且 `!signals.destroyed`；否则不销毁。`observed` HWND 数值本身永远不是身份。
- `outstanding==false` 时 raw/slots 可能已失效：不得 deref/from_raw；只允许 fail closed/普通 Err（窗口已不存在）。

**计数（normal/default 路径）**：

| 时点 | 计数 | 说明 |
|---|---:|---|
| 运行时稳定 | 2 | `R_res` + `R_win`；两个 raw 关联不另计 |
| WM_NCDESTROY 入口（explicit destroy） | 3 | + `R_snapshot`（destroy 快照） |
| + protective `R_tmp`（canonical 已知有效） | 4 | `R_tmp` 是额外保护，不是 `R_win` |
| 两关联 confirmed detach + claim 后 | 2 | 释放 `R_win`/`R_tmp`；余 `R_res`+`R_snapshot` |
| 快照/记录释放后 | 1 → 0 | `R_res` → 移除记录 |
| detach 不确定 | 4 → 3 | 保留 `R_win`；稍后正面 OldGone 回收 |
| partial attach，无关联可证 | 1（仅 `R_win`） | 回收后 0；不新增 Rust 字段 |
| partial attach，有原始关联 | `R_res`(若有 hidden 记录)+`R_win` | 保留；fail closed |

## 3. A — WM_NCDESTROY：canonical 保护引用、双关联 checked detach、确认后 claim

### 3.1 当前问题（source review A，Rev1 已作废）

- 直接以 userdata 的 `Rc::from_raw` 当临时保护；未确认 detachment 即 claim/释放。
- 忽略 clear 返回值/`GetLastError`/旧值/身份；userdata replacement 可能无效。
- 默认处理期间持有被“偷回”的 window ref 不等于独立保护引用。

### 3.2 精确协议（未来实现映射）

```text
WM_NCDESTROY:
  canon_read = checked_read(hwnd, CANONICAL_SLOT)
  if canon_read failed OR canon_read.value == 0:
      // 不得 fallback 到 userdata；owner 记录在正面 absence 后回收 saved raw
      return DefWindowProcW(...)

  canon = canon_read.value as *const WindowSignals
  // 1) 保护性额外强引用：canonical 已知有效（class-owned；代表同一 R_win）
  unsafe { Rc::increment_strong_count(canon) }
  let protective = unsafe { Rc::from_raw(canon) }   // owns the +1, NOT R_win
  protective.destroyed.set(true)
  protective.needs_recheck.set(true)

  // 2) 读 userdata 仅作身份比较；绝不 deref
  ud_read = checked_read(hwnd, GWLP_USERDATA)
  let ud_is_ours = ud_read succeeded && ud_read.value as pointer == canon

  // 3) 双关联 checked detach；UD 不确定时先保留 canonical
  let ud_detached = if ud_read failed { false }
      else if ud_is_ours { checked_clear(GWLP_USERDATA, canon) } else { true }
  let canon_detached = if ud_detached { checked_clear(CANONICAL_SLOT, canon) } else { false }

  // checked_clear(slot, expected):
  //   SetLastError(ERROR_SUCCESS);
  //   prev = SetWindowLongPtrW(hwnd, slot, 0);
  //   err = GetLastError();
  //   after = checked_read(hwnd, slot);
  //   success = prev == expected as isize && prev != 0 && err == ERROR_SUCCESS
  //             && after succeeded && after.value == 0
  //   任一不符 => false（保留该关联责任）

  // 4) 只有两个原始关联都确认 detach 才 claim
  let claimed = ud_detached && canon_detached
      && protective.window_ref_outstanding.replace(false)

  // 5) protective 保持到默认处理与嵌套回调结束
  let result = DefWindowProcW(...)
  if claimed {
      // 唯一一次释放 R_win；protective/R_res 仍保证 allocation 存活
      unsafe { drop(Rc::from_raw(canon)) }
  }
  drop(protective)
  return result
```

- **canonical 指针缺失**：不 deref/回退 userdata；直接 DefWindowProc；owner 在 `IsWindow==false`/NC 返回后的正面 absence 用记录里的 saved raw 回收。若 `destroyed` 未置 true，outer 只能凭 `IsWindow==false` 判 OldGone。
- **userdata 是 foreign/无效 replacement**：`ud != canon` → 不是原始 userdata 关联；**不 deref、不覆盖**；只 checked detach canonical。canonical detach 确认后可 claim/release `R_win`（此时唯一原始关联已解除；window 正在结束）。但**不可**把 UD mismatch 本身当作旧窗口已消失的正面证明（§4/§6）。
- **userdata 是原始（== canon）**：先 checked clear UD；若失败 → **不清 canonical**（保留可用指针），不 claim；若成功 → checked clear canonical；两者都成功才 claim。
- **canonical clear 失败**：保留 canonical（clear 失败可能仍持有 raw），不 claim；outer 正面 OldGone 后凭记录 saved raw 回收。
- **两个关联都确认 detach** → claim；`DefWindowProcW` 后 `Rc::from_raw(canon)` 释放 `R_win` 一次；`R_tmp` 保持到默认处理结束。
- **不支持 fallback**：canonical 空时绝不把 UD 当指针；callback 只读 canonical，UD 只比较。
- **无 TLS/分配/panic/unwind**：`increment_strong_count` 溢出 abort（非 unwind）；`from_raw`/Cell/DefWindowProc 无 Rust unwind；`R_tmp` 保护默认处理。

### 3.3 信任 `signals.destroyed` 的边界

- `destroyed` 在 canonical 存在时、`DefWindowProcW` 之前设置；表示“NC destroy 已开始/旧窗口不再可复用”，不表示 callback 已返回。
- outer `destroy_impl`/Drop 同 owner 线程；callback 未返回前不能运行 outer 清理，除非重入 manager/native 清理。WndProc 只碰 canonical Cell 与 DefWindowProc；嵌套消息仍只进 Cell 分支；其他线程不调用 native 清理。故 outer 观察到 `destroyed` 时 callback 已返回，可作正面 OldGone。
- 若 canonical 缺失（无法安全标记）则 `destroyed` 可能未置；outer 必须依赖 `IsWindow==false`；不得用 UD mismatch 代替。
- 已知 OldGone（`signals.destroyed` 或 `IsWindow==false`）允许 owner 凭记录 saved raw 回收，**不依赖** slot 是否仍可用；因为原始窗口已结束。

## 4. B — 只有正面 OldGone 才回收；DestroyWindow 后同一谓词

### 4.1 统一谓词

```text
positive_old_gone(hwnd, signals):
    hwnd is None
    OR signals.destroyed.get()
    OR !IsWindow(Some(hwnd)).as_bool()
```

- 仅此谓词允许：清记录 HWND、`reclaim_window_ref`（`replace(false)` + raw 非空 + `Rc::from_raw(raw)` drop）、继续 GDI/类收尾。
- `identity mismatch + IsWindow true + destroyed false` **不是** OldGone：保留全部所有权/记录，返回 Err（policy DestroyErr），不触碰外国 HWND。
- `destroyed=true` 且 `IsWindow=true` 仍是正面 OldGone（§3.3），可清/claim；**不得**再次对可能复用的 HWND 做活跃销毁。

### 4.2 `destroy_impl` 流程（一致修正）

```text
snapshot (tombstone/hwnd/signals/ptr)
if tombstone: finish_class_if_last
if hwnd Some:
    signals = snapshot.signals else Err keep all
    if positive_old_gone(hwnd, signals):
        with_window_mut: res.hwnd = None
    else:
        canon = GetWindowLongPtrW(hwnd, CANONICAL_SLOT) as *const WindowSignals
        ud    = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowSignals
        identity_ok = canon == signals_ptr && ud == signals_ptr
        if identity_ok && !signals.destroyed.get():
            DestroyWindow(hwnd)                  // canonical+UD identity proven
            // 关键一致：用与上面相同的谓词重判，不因 IsWindow==true 就盲目 Err
            if positive_old_gone(hwnd, signals):
                with_window_mut: res.hwnd = None
            else:
                return Err("DestroyWindow 未确认（保留所有权）")
        else:
            // identity 不确定（含 UD replacement）或 destroyed：不做活跃销毁
            return Err("原生窗口身份不明/未确认（保留所有权；等待正面消失）")
reclaim_window_ref(key)                          // only after positive OldGone / hwnd None
cleanup_gdi_tls(key)
finish_class_if_last(key)
```

- 修正点：DestroyWindow 之后不再“IsWindow true → Err”一刀切；统一按 `positive OldGone`（`destroyed` OR `IsWindow==false`）判定。若 NC 已处理但 HWND 数值被复用（`IsWindow` true, `destroyed` true），视为正面 OldGone，**不再触碰该 HWND**。
- 活跃销毁前置：**canonical + userdata 都等于记录 raw**（canonical 为 trusted，UD 只读身份）+ `!destroyed`。UD replacement 时不做活跃销毁；不覆盖/不 deref。
- Err 时 policy 的 `attempt_token_cleanup` 保留 live/`PendingCleanup`/`cleanup_failure`，25ms 有界重试；后续 `IsWindow==false` 或 NC 信号可收敛。
- 不对 identity 不确定的 HWND 调用 `DestroyWindow`/`SetWindowLongPtr`/`GetWindowRect` 等活跃操作；仅允许 `IsWindow`/canonical/UD 只读比较。

### 4.3 `Drop` 一致流程

```text
for each non-tombstone res:
    if signals is None:
        positive = hwnd None OR !IsWindow(hwnd)
        // no claim/release readable; GDI best-effort
    else:
        positive = hwnd None OR signals.destroyed OR !IsWindow(hwnd)
    if !positive AND identity(canonical && ud) == signals_ptr:
        DestroyWindow(hwnd)                     // both identities proven, !destroyed
        positive = signals.destroyed OR !IsWindow(hwnd) OR hwnd None
    if positive:
        if let Some(signals) = signals {
            if signals.window_ref_outstanding.replace(false) && raw non null:
                from_raw(raw) drop              // R_win 唯一释放
        }
    else:
        // identity uncertain / destroy unconfirmed: retain R_win; no claim/release
    cleanup_gdi(res.gdi) best-effort
unregister class best-effort
```

- Drop 不等待/不 join/不显式确认；身份不确定或 `DestroyWindow` 未确认时保留 `R_win`（`R_res` 释放后 allocation 仍由 window-owned `R_win` 保留）；GDI 清理只触碰本适配器 GDI。
- 绝不以 observed HWND 数值或 UD mismatch 推导 OldGone/释放。

## 5. C — CreateDIBSection：先登记 bitmap，再判 bits

- 保留已接受修正：`CreateDIBSection` 返回 `Ok(bitmap)` 后**立即** `gdi.bitmap = Some(bitmap)`，然后才 `if bits.is_null()`。
- bits=null：返回 Err，不 `DeleteObject`；bitmap/mem/screen 留在登记中由统一 `cleanup_gdi` 恢复/删除；删除失败保留字段并 Err，不静默丢失。
- `SelectObject` invalid：不登记 old；bitmap/mem/screen 已登记；统一清理尝试；若因 bitmap 仍选中而 DeleteObject 失败，保留并 Err。
- `cleanup_gdi` 防御：仅对 Some 字段调用 SelectObject/DeleteObject/DeleteDC/ReleaseDC；`old_obj` Some 但 `mem_dc` None → Err 保留；不删除 null 句柄。资源登记顺序：screen DC → mem DC → DIB（bits 判空前）→ old object。无新 API/fixture。

## 6. D — pre-key 类语义：BootstrapReusable（已接受）+ HWND reuse 权威矩阵

### 6.1 决策

- 保留 **BootstrapReusable**：类注册是适配器级 bootstrap，不捕获 HWND/GDI/window-owned Rc；干净 pre-key create 失败（正面窗口不存在、window ref 已回收/无原始关联）可普通 Err 并保留类供复用。
- 普通 Err **只**在正面窗口不存在时；任何仍存在的 pre-key HWND/身份不确定/关联不确定 → 保留 hidden key/资源（可登记时）并 fail closed，不以普通 Err 隐藏。
- 类保留到最后一个窗口记录移除且 `UnregisterClassW` 成功，或 owner Drop best-effort；ClassTombstone 语义不变。`Destroyed` 不等于 Bootstrap 全部释放。
- 任何活跃 `DestroyWindow`（含成功返回异常/Err 路径）必须满足 §6.2 的 canonical+UD 双身份与 `!signals.destroyed`；observed HWND 数值本身永远不是身份，不得据此销毁。

### 6.2 权威矩阵（所有 prose 以此为准；HWND reuse 规则）

| 现场 | 判定 | 结果 | 类保留 |
|---|---|---|---|
| `RegisterClassW` 失败 | — | 普通 Err | 否 |
| Create Err；`observed==0` | 无窗口 | `outstanding=true` 且 raw 有效 → `replace(false)`+`from_raw` 回收后普通 Err；raw 空/不一致 → fail closed；`outstanding=false` → 普通 Err | 是 |
| Create Err；attached；`IsWindow(observed)==false` | 正面不存在 | `outstanding=true` 且 raw 有效 → 回收后普通 Err；`outstanding=false` → 普通 Err；raw 空 → fail closed | 是 |
| Create Err；`observed!=0`；`IsWindow(observed)==true` | 不确认 | 若 `signals.destroyed` → 已知 OldGone，回收 saved raw 后普通 Err，不做活跃销毁；否则**仅当 canonical==raw && userdata==raw** 才尝试 `DestroyWindow`，之后按同一 `positive OldGone`（`destroyed OR IsWindow==false`）→ 回收/普通 Err；`IsWindow` true 且 !destroyed → 保留 + fail closed；身份不双匹配 → **不销毁**、保留相关所有权 + fail closed；绝不凭 observed HWND 数值销毁 | 是 |
| Create Err；`IsWindow==false` 但 `outstanding==true` 且 raw 空/不一致 | 无法正面回收 | fail closed（不普通 Err） | 是 |
| Create **Ok** 但未双关联/raw 空（成功返回异常） | 不确认 | 若 `signals.destroyed` → 已知 OldGone，回收 saved raw 后普通 Err；否则**禁止无条件 Destroy**；仅双身份且 `!destroyed` 才可活跃销毁，之后按 `destroyed OR IsWindow==false` 判 positive；否则保留/fail closed；不得以 observed HWND 数值销毁 | 是 |
| 成功 create | 双关联 checked 成功 | opaque key | 是 |
| 既有 HWND 被复用 | 仅数值相同不构成身份 | 身份双匹配失败 → 不活跃销毁；保留/等待正面 absent | 是 |

- **仅当矩阵双身份分支允许的 `DestroyWindow`** 后按同一 `positive OldGone`（`signals.destroyed OR IsWindow==false`）才按正面不存在：outstanding/raw 有效则 `replace(false)`+`from_raw(raw)` 回收；raw 空则 fail closed；WM_NCDESTROY 已 claim（outstanding=false）不重复。身份不双匹配时不得进入活跃销毁/回收路径。
- 已知 `signals.destroyed`（NC 已处理）时即使 HWND 数值仍 `IsWindow=true`（可能复用）也视为 OldGone：owner 回收 saved raw，不活跃销毁；不以 IsWindow true 一刀切保留。
- 普通 Err 只在 §6.2 的正面不存在行；任何仍存在的窗口/身份不双匹配 → 保留/fail closed；prose 不得省略双身份 + `!destroyed`，也不得以 observed HWND 数值代替身份。
- pre-key 无 GDI（set_exclusion 在 key 之后）；不得声称未发生的 GDI 残余。
- 以上矩阵为**权威**：§6.1 prose、Rev1 历史及实现注释都不得省略“双身份 + !destroyed”活跃销毁前置或把 observed HWND 数值当身份。

## 7. 未来内聚交付改动点与验证

### 7.1 仅私有改动

1. `WNDCLASSW` 注册：`cbWndExtra = size_of::<*const WindowSignals>()`；新增私有 `CANONICAL_SLOT`（索引 0）与 `with_canonical_signals`；不新增 Rust 字段。
2. `WM_NCCREATE`：按 §2.5 一次 `Rc::into_raw`，checked 安装 canonical+userdata，partial/uncertain 保留责任；`CreateContext` 语义按表澄清，不新增字段。
3. `WM_NCDESTROY`：按 §3.2；双关联 checked detach、canonical fallback 禁止、确认后 claim。
4. `destroy_impl`/`Drop`：按 §4 同一 `positive OldGone` 谓词；活跃销毁要求 canonical+UD 双身份 + !destroyed；identity 不确定保留。
5. `set_exclusion_impl`/`cleanup_gdi`：按 §5（C）。
6. `create_hidden_border_impl`/`ensure_class`：按 §6（D）；matrix 权威；类注释明确 BootstrapReusable 与 unregister 时机。
7. 可选机械项：`TranslateMessage let _` 按既有 watchdog 有条件许可，随未来获批交付处理；不单独一轮；当前不写。

- 不新增 public API/公开 helper/测试夹具/生产钩子/第二 key/生命周期框架；8/9/3、依赖/feature/Cargo 不变；只格式化新增/改动后端片段，不整文件格式化。

### 7.2 唯一验证映射（未来）

| 项目 | 计划 |
|---|---|
| 命令 | `cargo test -p screen-rec --test region_border_windows --no-run`（compile/link；UTF-8 双 `ReadToEndAsync`、实际退出码、原始日志） |
| 源码 | 父会话 + 独立 reviewer 阅读完整新后端/diff；逐条核对 canonical slot 独占、Rc 计数/claim、双关联 detach、identity/OldGone、DIB 登记、BootstrapReusable |
| 不可变 | policy 52,199 B/`935E…2704` 连续；tests 139,506 B/`6FB2…102A` 逐字节；L2 `135C…91CB`；8/9/3/依赖不变；diff 仅允许私有 A–D 改动（+可选获准 `TranslateMessage let _`） |
| 禁止 | binary、默认/22 重跑、ignored L2、桌面/WGC、完整 workspace/fmt；22 证据复用 |
| 失败 | STOP/watchdog；不自动 patch-run、不扩围、不重开 B2 |

- 本方案不证明 Rc/Windows 运行时/真机回收；compile/source 通过也不是原生运行验收。B3/真实 L2/最终 acceptor 仍 pending；规格仍 Approved。

## 8. 审查门与未决

- 需要：同一 plan-reviewer 对 whole backend + 本 Rev2 复核 **APPROVED**；oracle 独立复核 **APPROVED**；watchdog 下一检查点复核 WARN 后，才可进入唯一一次未来生产修正。
- 首次 whole-backend 审查已收到 NEEDS REVISION；现在需要同一会话重审 Rev2，不将旧审查或方向建议视为批准。父会话送审前另明确 checked_read 的有效零/失败区分，以及私有存储破坏不变量的故障模型边界；尚无生产改动。
- **未决技术问题：无。** 本 Rev2 已明确：canonical 私有扩展槽、唯一 `R_win` 两个 raw 关联、attachment/rollback、双关联 detach、活跃销毁双身份、`positive OldGone` 统一谓词、pre-key matrix 权威、BootstrapReusable/C/B 保留。新增私有 slot 是**实现前显式写定**的设计，不是隐式设计变更；若 reviewer 要求替换，需先修订本 Draft。
- 当前只写本 Draft（及必要时既有 milestone 历史注记）；不修改生产/测试/Cargo/B3/依赖，不执行构建/测试/桌面操作，不派发子代理。
