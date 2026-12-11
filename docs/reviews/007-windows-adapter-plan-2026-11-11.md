# 007 真实 Windows 边框适配器：实施与证据方案

- 日期：2026-11-11
- 状态：**历史 APPROVED；当前因首次源码交付 NEEDS REVISION 而暂停，不再提供实现授权**。初审批准仅涵盖一次追加实现与 compile/link gate；后续 userdata 指针来源缺口使既有安全方案不足，修正方案见 `007-windows-adapter-reclamation-plan-2026-11-11.md`，仍待重新审查。闭合 B2 与原产品批准不受影响。
- 依据：已批准 `specs/007-region-recording-controls.md` §3.2/3.3，REQ-4/5/6/7/8。是原功能计划下一阶段，不是已关闭 B2 失败循环的续修。
- 前置：B2 策略层 22/22，watchdog GO、源码契约 APPROVED；`docs/test-fix/2026-11-11-007-b2-lifecycle.md` 保留旧 STOP 历史。
- 本阶段只有实现及**编译/链接证明**；不能据此宣称窗口运行、像素排除、焦点/穿透或整体功能验收。

## 1. 范围与现有证据

仅在 `src-tauri/src/region_border.rs` 冻结测试之前追加 Windows 私有后端和必要的 `WindowsBorderNative` 重导出，并更新模块头“未实现”的说明。既有策略代码、8 个 manager 签名、9 方法 trait、3 个管线接口均不改。`WindowsBorderNative::new() -> Self` 是既有 L2 的缺失接口（`src-tauri/tests/region_border_windows.rs:83,852`）。不做 B3/lib 接线、UI、依赖/feature、manifest、安装器或录屏交互。

父会话已保存闭合策略基线 `screenrec-007-b2-policy-closed-20261111/`：从 `use std::collections::HashMap;` 到测试锚点前的代码 52,199 bytes，SHA256 `935E71BBE2356FFFAD12C5136F6FA68C8F82AB7C95ADAEE0FF9BD204541C2704`。此代码必须作为完整原始子串保留；只加后端，不借机修策略。测试后缀 139,506 bytes，SHA256 `6FB2D16C54B12D39E916015F78DA0453176D69EEA702DDB4A388BE514149102A`，22 个函数与现有 L2 文件不改。

explorer 的本地只读核对：锁定 windows 0.62.2；实际 feature 并集已有 Foundation、Gdi、Dwm、WindowsAndMessaging、HiDpi、LibraryLoader、SystemInformation 等，未编译新代码。直接依赖见 `src-tauri/Cargo.toml:26–30`，其余经既有 workspace/tauri 依赖统一。RtlGetVersion 的静态 Wdk 绑定未启用，**按既有规格动态解析，不加 Wdk feature**。未来依赖升级改变 feature 并集的风险只记录，不在本阶段调整 Cargo。

`lib.rs:24–25` 仍是 cfg(test) 模块，正常 cargo check 不能证明后端；既有 integration target 用 #[path] 编入模块，先前 Red 只缺 WindowsBorderNative。该目标的原生 L2 全部 ignored；本阶段绝不执行它们。

## 2. 所有权决策

采纳 oracle 的最小 TLS 方案，而非 explorer 描述的整数句柄惯例：

```text
WindowsBorderNative { unique adapter_id, owner: Option<ThreadId> }
  new：只分配普通 ID，无 Win32 调用、句柄或消息队列
  首次 trait 调用绑定线程，之后每次调用先检查同一 owner

thread_local RefCell<HashMap<AdapterId, NativeState>>
  NativeState：该适配器独有类名/注册信息、opaque key → typed WindowResources
  WindowResources：typed HWND/GDI、物理矩形、期望可见性、Rc<WindowSignals>
```

- Bootstrap 自动满足 Send，不给 HWND/GDI 包装添加 unsafe Send/Sync，不把拥有资源的句柄强转整数以绕过类型限制。NativeWindow 是生成的查找 key，不是 HWND cast。
- 同线程多个适配器仍按 ID 隔离，不共享类名/资源；每次相关原生操作用短生命周期线程 DPI guard，结束时恢复旧上下文，不做进程级 DPI 修改。
- 错线程 fallible 方法返回 NativeError；不可返回 Err 的 wait_wakeup 遇到所有权/等待失效可在 extern callback **之外** panic，进入既有 owner-death 路径。不得静默重绑线程。
- 错线程 Drop 不调用任何 Win32；owner-thread Drop/TLS teardown 仅 best-effort，不制造显式清理确认。
- 所有可能回调的原生调用：短借用 TLS 取本地 typed handles/strong refs → 释放借用 → Win32 调用 → 重新借用记账。特别禁止持 RefCell 可变借用创建/销毁/DispatchMessage。

## 3. 窗口回调生命周期（必审）

WndProc 只访问独立 WindowSignals 的 Cell 状态（已销毁/待复查等），不借 TLS、不进 manager/pipeline、不等待、不跨 extern 边界 unwind。采用独立的 **window-owned Rc strong reference**，不能只靠资源记录持有 Rc。

1. 创建调用的临时 context 持 creator Rc，并记录 WM_NCCREATE 观察到的 HWND；仅在 CreateWindowExW 调用期间存活。
2. WM_NCCREATE 从 context 克隆 Rc，以 into_raw 转为 window reference，安装到 GWLP_USERDATA。正确清零/读取 last error 判断 SetWindowLongPtrW 失败，不能把旧值零视为失败；userdata 不保留临时 context 指针。
3. Signals 的 owner-thread Cell 记录 window reference 是否尚未释放，防止 callback 与外部 cleanup 双释放。附着失败要回收尚未转移的 raw Rc；尚未附着的创建失败仅释放 creator 资源。
4. WM_NCDESTROY 先临时取得保护 signals 的 strong ref，标记销毁，清除 userdata；确认解除关联后，claim 标志并只释放一次 window reference，临时 strong ref 保持到默认处理结束。
5. 创建失败但曾附着时，必须依据已观察 HWND/signals 确认其不存在或已 detachment，才回收 window ref；不能盲目 from_raw。正面确认不存在可回收仍 outstanding 的引用。
6. 显式 DestroyWindow 或 Drop 未能确认销毁时，window reference 保持 callback 分配存活；后续 WM_NCDESTROY 可独立回收，不依赖已被丢弃的资源表。异常情况下可能保留到进程结束，**不叫已清理**。

如果 CreateWindowEx 返回失败后还有未确认存活窗口/资源，既有 create 返回类型无法交还其 opaque key：不能以普通干净 Err 隐藏现场。保留 NativeState 资源/引用，在 callback 之外通过现有 owner-failure 路径 fail closed；不新增协议或从其他线程销毁。reviewer 必须核对创建失败前后各引用的唯一转移与回收者。

## 4. 九方法实现契约

| 方法 | 行为 |
|---|---|
| query_build | 绑定/check owner；GetModuleHandleW(ntdll.dll) + GetProcAddress(RtlGetVersion)，局部 ABI 类型转换，正确初始化 OSVERSIONINFOW 大小并检查 NTSTATUS；返回真实 build，不猜版本 |
| is_composition_enabled | DwmIsCompositionEnabled；失败透传 NativeError |
| create_hidden_border | 检查尺寸、坐标相加/分配算术；注册唯一类；隐藏创建 WS_POPUP + 精确扩展样式；立即登记 typed 资源并返回 opaque key，不显示、不提前 affinity |
| set_exclusion | 在 policy 已持有 opaque key 后完成隐藏绘图资源分配/上传，再 SetWindowDisplayAffinity(0x11)；任何失败可由 policy 统一销毁，不隐藏已创建窗口 |
| get_exclusion | GetWindowDisplayAffinity；失败明确返回，精确 0x11 由现有 policy 仲裁 |
| show_no_activate | checked SetWindowPos(HWND_TOPMOST, SWP_NOACTIVATE 等) 非激活显示并核对 postconditions；若使用 ShowWindow，不能将“此前可见性”BOOL 误判为失败 |
| health_snapshot | 查询本窗口存在/身份、样式、物理矩形、DWM、affinity；确认消失返回 window_alive=false；不自动修复 |
| destroy | owner 确认目标窗口消失及相关资源释放；失败保留剩余所有权，成功才移除记录；支持现有 policy 重试 |
| wait_wakeup | 有界 native 消息泵和 message-aware wait；零预算非阻塞泵消息；只返回既有 NativeWake/SystemEvent，不增加调度线程 |

### 几何、画面、样式

- 既有 designer 值：`ui/styles.css:17` #4f7cff；BORDER_PX=2；顶向下 32bpp premultiplied BGRA，内部 (0,0,0,0)，不透明环带 (255,124,79,255)。不重做视觉设计。
- 物理坐标逐字段使用，允许负原点；per-monitor V2 线程 DPI guard 不做第二次缩放，不自动接受 WM_DPICHANGED 建议矩形。
- 普通 style 验证允许显示后的合法 WS_VISIBLE 位，并单独对照期望 visibility；意外隐藏必须不健康。扩展样式精确 0x080800A8，affinity 精确 0x11。
- 不调用生产 foreground/focus/pointer API，不临时关闭 affinity 验证可见性。

### GDI 与类清理

- 为避免窗口已创建、后续绘图分配失败却无法交还 handle，DIB/DC/上传放在 set_exclusion；每次资源成功获取后先记 ownership 再做下一项可失败操作。
- SelectObject 保存旧对象；释放先恢复选择，再删 bitmap/DC、ReleaseDC。上传后可释放绘图临时资源，释放失败保留字段供 destroy 重试，不能吞掉或提前清字段。
- WM_NCDESTROY 的特定 signals + userdata 身份避免 HWND 复用后误毁其他窗口。确认窗口已不存在则不永久报 DestroyWindow 失败；身份不确定也不假称确认。
- 类按适配器共享：其他窗口仍用类时，某窗口可确认自身释放。最后一个窗口 unregister 失败则保留无 HWND/GDI 的 resource tombstone 与类注册，destroy 返回 Err；重试只做剩余清理，不触碰过期 HWND/重复删对象。全部确认后才移除最后记录。
- 创建前后失败若无法回滚尚无可交还 key 的残余资源，依第 3 节 fail closed，不伪称干净回滚。

### 消息/健康触发

现有 policy 已拥有健康周期，不加 SetTimer/新线程作为第二调度器。每次 wait_wakeup 先消费 signals，有限条数/时间地泵消息，最多等剩余 budget，再有限泵消息；任何 Dispatch 前都释放 TLS 借用。

三个已有系统消息映射对应 SystemEvent；style/position/unexpected destroy 用私有合并复查标志，复用既有 System wake 表示“要求重查”，说明不是声称真的发生显示器切换。现有 policy 不区分具体 variant，允许合并而不建第二事件协议。正常销毁一个窗口不 PostQuitMessage；意外 WM_QUIT/等待失败在 callback 外交 owner-failure，不悄悄无限吞掉。

## 5. 实施与验证预算

1. plan-reviewer 必须先批准 TLS/回调引用生命周期、隐藏绘图分阶段和清理失败记账；无产品决策重新开启。绑定/feature 真有缺口须停下咨询，不能偷偷加 Cargo feature。
2. 复用持有当前 policy 上下文的 executor-backup 实施一次完整后端交付；仅新增后端及自有报告，不改闭合策略原始代码、冻结测试或 L2 夹具。格式化仅新增后端/生产前缀的临时提取副本，不整文件格式化。
3. 唯一主要命令：`cargo test -p screen-rec --test region_border_windows --no-run`，同时编译并链接真实 adapter、现有 integration 夹具及 22 个策略测试，**不执行**任何窗口/WGC/测试二进制。不需再跑 cargo check 取重复的较弱证据。
4. 不重复运行已闭合 policy 22 项：其代码、输入及测试保持原字节，复用仍有效的运行证据；本阶段的新代码只有 compile/link 证据。最终完整 workspace 仍由父会话在所有写者汇合后执行，不能借复用免除。
5. 交付一次实现后，编译/链接失败立即记录库存，交 watchdog 决定 STOP/REVISE，不自动逐错误 patch-run；不得扩围依赖、API或借此再改策略。若只是源格式可先在交付前格式化，不把失败编译藏为“静态”重复实现。
6. 捕获原生 UTF-8 stdout/stderr、命令/退出码、冻结/闭合代码完整性；父会话阅读全部新增后端、完整差异及实际日志。源码必须逐项核对 TLS/owner、callback lifetime/borrow、每个资源获取/释放、精确 affinity、非激活、消息预算/故障和 style 例外。
7. watchdog 检查点及独立源码复核后，才可进入 B3/运行验证。成功链接不满足 REQ-4/5 的真机验收；该项留在 pending，不标 Implemented。

不运行 ignored L2、截图/操纵桌面、鼠标、当前 app、installer；不提交/推送。未来 L2 须另行安排安全用户时段与操作员控制台，已有 VISIBLE/GONE 观察不可用时必须 BLOCKED。

## 6. 审查结论与采纳

- plan-reviewer：APPROVED，无必改项；明确批准 TLS Send bootstrap、独立 window-owned Rc、key 登记后绘图、class tombstone、可见性感知健康与有界消息泵、compile-only 证据路径。
- 采纳全部风险提示：HIGH 为回调 UAF/双释放/重入借用以及部分创建/GDI/类清理的虚假确认；MEDIUM 为 DPI 恢复、身份/visibility、零预算消息泵。交付后逐项源码复核，不能用成功链接代替。
- 原 B2 closure/历史 STOP 不变；本次若验证失败进入 watchdog，不自动追加 patch-run。生产适配器、B3、L2 及完整验收仍未完成。
