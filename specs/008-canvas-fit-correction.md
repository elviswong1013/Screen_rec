# 008 - 固定画布等比 fit 与背景合成修正（A 阶段 SDD）

Status: Superseded（由 009A 随录制源比例输出替代，`crates/sr-capture/src/canvas.rs` 已退役；008-B 网页内容区规格见 `specs/008b-browser-viewport-recording.md`）
Version: 2 (Superseded by 009A)
Created: 2026-11-13
Updated: 2026-12-16
PRD: `docs/prd/008-browser-viewport-recording.md`
Scope: 仅 008-A（既有窗口/显示器固定画布）；008-B 网页内容区探测与裁剪不在本规格。
Approval: 同一 008 fresh reviewer 对实际 revision 2 正式复审 APPROVED，前轮四项全部关闭；用户明确选择“批准SDD及2像素例外（推荐）”，批准 REQ-1..8、四组测试/冻结规则及所有投影 <2px 的 min2/AC-1 例外。经 watchdog 检查点后可进入 A 的 TDD，不授权真实录制/安装/依赖/007 修改。
Review status: 2026-11-13 实际 rev2 已正式 APPROVED，见 docs/reviews/008-canvas-fit-review-2026-11-13.md。008 与 007 目标不同，本审核不恢复或替代暂停的 007。watchdog 已关闭 artifact 缺失 WARN；其状态文字一致性 WARN 按要求仅更新元数据，不改技术契约，后续检查点仍须复核。
Revision 2 dispositions: (1) 区分 focused converter Green 与 final product acceptance，全工作区 007 阻断或 required real checks 未跑即 BLOCKED/unverified；(2) 按 `fast_image_resize 5.5.0` 只保留源缓冲 insufficient-length 的既有 panic，不新增精确等长校验/尾随字节拒绝，不改依赖或生产校验；(3) 仅扩充现有四个测试的场景矩阵与上下边距案例，测试数量不增长；(4) 同文件 Red 只追加、Green 只改生产前缀，测试后缀字节冻结。

## 1. 背景与目标

- 既有固定画布路径在 `crates/sr-capture/src/canvas.rs:68–70` 用 `floor(min(cw/sw, ch/sh)*2)/2` 将缩放比例粗量化为 0.5 的倍数；比例不是 0.5 的整数倍时会产生额外缩小与黑边。本次删除该量化，改为连续比例对应的整数几何。
- 同一路径在 `canvas.rs:100–113` 只覆盖当前 fit 区，未在 fit 几何变化时清除旧内容；源尺寸/纵横比变化后，新内容外的画布可能残留上一帧。本次仅在 fit 几何变化时重置背景。
- 目标：在既有固定输出画布语义下满足 AC-1（正确 fit）、AC-2（无旧帧残留），并保持 AC-8 的既有录制行为不回归。不把纵横比不同造成的合理黑边当作缺陷，不拉伸、不裁切铺满。
- 仍由既有 CPU 路径 `CanvasConverter` 完成 `fast_image_resize` 缩放、BGRA 画布合成与既有 `bgra_to_nv12`；不引入 GPU 路径、新模块、新结构或新依赖。
- 源码观察不等于本次运行复现：本稿不声称已录制验证、真机 resize 验证或性能验证。

## 2. 需求（REQ）

- **REQ-1 精确 fit**：有效正尺寸源帧与构造后的固定画布（偶数且 ≥2）之间，按源比例等比 fit，使内容尽量占满画布；除偶数像素对齐与 REQ-3 的 2px 最小例外外，不引入 0.5 倍数量化或其他额外缩小。至少一维等于对应画布维，另一维按整数比例向下取偶；不得拉伸、裁切或改走区域路径。
- **REQ-2 连续几何与轴选择**：fit 计算使用 `u64` 交叉积选择限制轴：`sw*ch >= sh*cw` 时宽限制，`fit_w=cw`，`fit_h=floor(cw*sh/sw)`；否则高限制，`fit_h=ch`，`fit_w=floor(ch*sw/sh)`（相等取宽限制）。随后两维 `& !1` 向下取偶，再 `max(2)`、`min(cw/ch)`；结果必须满足 `2 <= fit_w <= cw`、`2 <= fit_h <= ch`。任何正 `u32` 源/画布维的乘积在 `u64` 内安全，不得使用 `f64` 比例、`s` 或 `floor(r*2)/2` 路径。
- **REQ-3 极小投影的 2px 例外**：当非限制轴的精确投影 <2 像素（整数向下取偶后为 0）时，沿用既有 `max(2)` 最小 clamp；此时允许该轴偏离精确纵横比，仅承诺内容不丢、fit 在画布内且限制轴仍按画布填充。不得把该例外宣称为完美保持比例，也不得因此放宽常规矩阵的 bbox 断言。
- **REQ-4 几何变化清背景**：对每一有效帧，复用既有 `rebuilt` 判定（`fitted` 为 `None`，或其 `width/height` 与当前 `fit_w/fit_h` 不等）；当且仅当 `rebuilt` 为真时，在写入当前内容前把整个 `canvas_bgra` 重置为 studio black `RGBA(16,16,16,255)`，再复制当前 fit 区。几何未变时不得每帧清背景；`(fit_w,fit_h)` 已决定中心 offset，固定 offset 不变。无需新增字段/结构或单独清边距。
- **REQ-5 零尺寸与恢复**：`convert` 收到 `src_w==0 || src_h==0`（含 `0x0`、`0xH`、`Wx0`）时，保持既有行为：返回整张画布 NV12 黑帧（Y=16，U=V=128），不读取源内容、不修改 `canvas_bgra`/`fitted`/fit 几何。WGC 回调对零尺寸帧在进入 converter 前直接跳过、不出帧，是另一条既有契约，本次不改；不得把二者合并或借本需求修改补帧语义。
- **REQ-6 同几何重复更新**：连续有效帧的 fit 尺寸相同时（即使源尺寸不同但比例得到同一 `(fit_w,fit_h)`），不得清背景，缩放结果须完整覆盖当前 fit 区并反映最新源内容；画布尺寸、NV12 长度保持固定，边距仍为背景，不得残留上一有效帧内容。
- **REQ-7 兼容与资源**：保留既有 `CanvasConverter::{new,canvas_size,convert}` 签名、BGRA→NV12 转换、RGB16 黑边、中心 floor offset、固定输出画布/FPS/格式及既有失败语义。只改 `crates/sr-capture/src/canvas.rs` 的生产实现；不改 WGC、RegionConverter/区域精确尺寸路径、route/pipeline/音频/分段/收尾/恢复参数，不新增依赖、Cargo feature、配置或持久化字段。复用既有 `canvas_bgra`、`nv12`、`fitted` 缓冲；不得新增每帧整帧分配；既有 `bgra.to_vec()` 分配不在本切片处理范围，不得宣称已移除。
- **REQ-8 边界与既有错误契约**：保留构造器向下取偶及正尺寸断言、无效画布断言，以及 `fast_image_resize 5.5.0` 的 `Image::from_vec_u8` 在源缓冲长度**不足**时才触发的既有 `expect("源帧尺寸与字节长度不符")` panic；不新增精确等长校验，不拒绝尾随字节（trailing bytes 维持原行为），不做更广的输入加固或 API 改错。奇数源、极端纵横比、极小画布、零尺寸、重复/连续切换均按本规格确定行为；无可回滚的数据/配置/清单变更。

AC 追溯：AC-1 → REQ-1/2/3；AC-2 → REQ-4/5/6；AC-8 → REQ-7/8。AC-3..7 属 B 或后续阶段，本规格不映射、不实现。

## 3. 架构、接口与算法

### 3.1 范围与接口

- 唯一生产改动点：`crates/sr-capture/src/canvas.rs` 内的 `CanvasConverter`。保留 `new`、`canvas_size`、`convert` 三个既有公共入口；内部字段类型与布局不新增业务概念。
- `new` 已经 `& !1` 后断言正数，故 `canvas_w/canvas_h` 均为偶数且 ≥2；本规格不改变该断言。源尺寸由既有 WGC 紧凑 BGRA 帧提供，可奇可偶；零尺寸在 REQ-5 分支处理。
- `fast_image_resize`（Bilinear/U8x4）、`Image`/`Resizer` 用法、`bgra_to_nv12`、RGB16 studio black 和 NV12 布局均不变。

### 3.2 fit 几何算法（精确、可复现）

```text
cw = canvas_w; ch = canvas_h; sw = src_w; sh = src_h   // cw/ch 偶数 >=2, sw/sh >0
if u64(sw) * u64(ch) >= u64(sh) * u64(cw):            // 宽为限制轴；相等取宽
    fit_w = cw
    fit_h = (u64(cw) * u64(sh) / u64(sw)) as u32
else:                                                   // 高为限制轴
    fit_h = ch
    fit_w = (u64(ch) * u64(sw) / u64(sh)) as u32
fit_w = (fit_w & !1).max(2).min(cw)
fit_h = (fit_h & !1).max(2).min(ch)
off_x = (cw - fit_w) / 2
off_y = (ch - fit_h) / 2
```

- 交叉积先判定限制轴；只在选中的限制轴上直接填满画布对应维，另一轴做一次整数除法（向下取整），再向下取偶。禁止先算 `min(rw,rh)` 浮点比例再乘源尺寸。
- 两乘积均 ≤ `(2^32-1)^2 < 2^64`，正 `u32` 输入不会溢出；除法前已由 REQ-5 排除零源尺寸。限制轴的除法结果理论上不超过另一画布维，转换回 `u32` 后仍显式 `min` 保证 fit。
- `max(2)` 是唯一允许的极小例外；`min(cw/ch)` 保证“必须在画布内”。除 2px 例外外，限制轴精确填满，非限制轴因整数向下取整与向下取偶，相对连续比例最多相差不到 2 像素。

### 3.3 背景清理与合成

- 现有流程保留：先按实际源构造 `src_img`，计算 `rebuilt`；fit 尺寸变化时重建 `fitted` 目标缓冲；执行 Bilinear resize；把 `fitted` 的 fit 行复制到 `canvas_bgra` 的居中区域；最后整张 `bgra_to_nv12`。
- 新增顺序为：`rebuilt` 为真 → 先把全部 `canvas_bgra` 像素写成 `[16,16,16,255]` → 再 resize/复制当前 fit 区。首帧 `None` 也会走一次全画布清背景（初始值本就为黑，属于语义一致的 no-op 成本）。
- `rebuilt` 为假时完全不清背景；同一 fit 尺寸下源内容覆盖整个 fit 区，边距保持此前已建立的背景。`fit_w/fit_h` 不变即 offset 不变，故无需跟踪 offset 是否变化。
- 不单独清 `nv12`：每个有效帧的 `bgra_to_nv12` 都重写全部 Y/U/V；`canvas_bgra` 才是黑边合成源。零尺寸分支直接重写 NV12 后返回，故不得在其前执行清画布。

### 3.4 缓冲与性能边界

- `canvas_bgra`、`nv12` 在构造时一次性分配；`fitted` 仅在 fit 尺寸变化时重建。几何变化时的全画布清背景是内存写，不新增整帧分配；无每帧清背景、无每帧新整帧缓冲。
- 不承诺 60fps、吞吐或每帧延迟；本次不写基准测试、不做内存剖析，也不以现有 S1 数据冒充本改动性能证据。`bgra.to_vec()` 的既有分配保持原样，仅记录为范围外。

### 3.5 WGC、区域与固定画布边界

- `wgc.rs` 的零尺寸/最小化占位帧在调用 converter 前 `return Ok(())`；该“无帧/跳过”契约保持不变。只有直接调用 `CanvasConverter::convert` 且源维为 0 时才走 REQ-5 黑帧返回，二者不可互相替代。
- `RegionConverter` 走裁后同尺寸 NV12，不经过 `CanvasConverter` 的缩放/黑边逻辑；本规格不改变区域实际尺寸、取偶规则或 route 选择。`specs/001-screen-recorder.md` REQ-13 的固定输出画布/FPS/格式与重建语义保留。
- 源帧奇数尺寸、非 16:9、超宽/超高、极小画布都按整数算法处理；不因本次修改扩大输入校验或改变源帧读取错误处理。

## 4. 错误与边界路径

| 场景 | 规定行为 |
|---|---|
| 画布 0/1 或取偶后为 0 | 保留既有构造器断言 panic；不新增可恢复错误或配置迁移 |
| 源为 `0x0`/`0xH`/`Wx0` | 返回全画布 NV12 黑帧（Y=16/U=V=128）；不修改画布内容与 fit 状态 |
| 源为正奇数宽/高 | 正常计算；fit 两维向下取偶，中心 offset 为整数 floor |
| 极宽/极高，短边精确投影 <2px | 短边 clamp 到 2px；记录为 REQ-3 例外，不宣称精确比例 |
| 源缓冲长度不足（`fast_image_resize 5.5.0` insufficient-length 检查） | 保留既有 `Image::from_vec_u8(...).expect(...)` panic；不新增精确等长校验、不拒绝 trailing bytes，不新增宽恕路径 |
| 首次有效帧 | `rebuilt=true`，清背景后写入；初始黑画布不被破坏 |
| fit 几何变化（含 full→宽/高/另一比例） | 清全画布背景后写入当前 fit；旧 fit 区不得残留 |
| fit 几何相同、源尺寸或内容变化 | 不清背景，完整覆盖当前 fit 区；边距保持背景 |
| 零尺寸后恢复相同几何 | 零帧不改变 fit/画布状态；恢复帧覆盖内容，边距不得出现旧内容 |
| 零尺寸后恢复不同几何 | 由 `rebuilt=true` 清背景，旧边距/旧内容不得残留 |
| WGC 零尺寸/最小化占位帧 | 回调层直接跳过，不出帧、不调用 converter；保持既有契约 |
| 区域捕获 | 仍走 RegionConverter 精确尺寸路径，不应用本规格的 fit/黑边行为 |
| 回滚/兼容 | 仅源码级回退即可；无配置、清单或用户媒体迁移；旧成品不被改写 |

## 5. 测试计划（REQ → 具名测试）

本规格只写测试计划，不编写测试、不改断言、不运行命令。四个具名测试固定在 `crates/sr-capture/src/canvas.rs` 末尾的 `#[cfg(test)] mod tests`，不新增测试名/测试文件/Cargo 配置，也不新造测试专用 seam 或框架。Red 由既有测试编写角色执行；若当前角色配额/可用性受限，由编排者按既有工作流处理，本规格不指定替代模型、不强制新增作者权限。

- **同文件冻结**：Red 只允许在 `canvas.rs` 末尾追加 `#[cfg(test)] mod tests`，其前生产前缀必须逐字节不变；测试格式化须在冻结前完成，Red 记录原生产前缀的 SHA-256、测试后缀的 SHA-256/字节长度及预期失败行为。Green 必须由不同作者只修改生产前缀，冻结的测试后缀逐字节不变，禁止编辑/忽略/删除测试或断言。
- **执行边界**：每个 Red/Green lane 只跑 focused `cargo test -p sr-capture`，不跑全 workspace；父编排汇合后统一执行一次全工作区，必要复跑允许。上述约束不新增测试框架/文件，也不改变原生产接口。

| REQ | 具名测试/证据 |
|---|---|
| REQ-1 | `unit_canvas_scale_pixel_geometry` |
| REQ-2 | `unit_canvas_scale_pixel_geometry` |
| REQ-3 | `unit_canvas_scale_pixel_geometry`（极小/极端行） |
| REQ-4 | `unit_canvas_fit_margins_cleared_after_change` |
| REQ-5 | `unit_canvas_zero_size_then_restore_no_stale` |
| REQ-6 | `unit_canvas_same_geometry_updates_pixels` |
| REQ-7 | 四个具名单测 + `cargo test -p sr-capture` + 生产 diff/source review |
| REQ-8 | `unit_canvas_scale_pixel_geometry`（odd/extreme）、`unit_canvas_zero_size_then_restore_no_stale`（empty/zero）；断言/panic 的“不变”另需 diff review |

### 5.1 `unit_canvas_scale_pixel_geometry`

使用固定画布与纯色源（源 luma 明显高于 studio black 16），分别调用 `convert`；用独立硬编码表断言实际 NV12 Y 平面的内容 bbox 与 offset，**不得调用待实现的生产 fit helper 生成期望值**，也不得只断言“输出非全黑”。

| 源 | 画布 | 期望 fit | 期望 offset (x,y) |
|---|---|---|---|
| 1920x1080 | 2560x1440 | 2560x1440 | (0,0) |
| 1920x1080 | 1600x900 | 1600x900 | (0,0) |
| 640x480 | 1280x720 | 960x720 | (160,0) |
| 620x420 | 1920x1080 | 1594x1080 | (163,0) |
| 3840x2160 | 1280x720 | 1280x720 | (0,0) |
| 1080x1920 | 1920x1080 | 606x1080 | (657,0) |
| 1919x1079 | 1920x1080 | 1920x1078 | (0,1) |
| 100000x2 | 1920x1080 | 1920x2 | (0,539) |
| 2x100000 | 1920x1080 | 2x1080 | (959,0) |
| 3x2 | 2x2 | 2x2 | (0,0) |
| 2x3 | 2x2 | 2x2 | (0,0) |

- 断言 `canvas_size()` 恒为配置画布；Y 平面中 `Y != 16` 的最小/最大行列（或等价阈值，阈值必须由独立常量定义）精确等于 expected rectangle，不得接受只比较宽高。
- 对 expected rectangle 之外的 Y 像素断言为 16；U/V 背景只在距内容边界 ≥2 像素的边距带内抽样断言 128（避开 NV12 2×2 色度下采样边界混合）。矩形外全零/全 16 的检查不能替代 bbox。
- 上表同时覆盖放大、非 16:9、下采样 <0.5、竖屏、奇数源及短边 <2 的 REQ-3 例外；原 9 行全部保留。`100000x2`/`2x100000` 行覆盖极端比例；`3x2`/`2x3` 行分别覆盖宽/高限制轴在 2x2 画布上，非限制轴精确投影为 `4/3`（整数 1）后 clamp 为 2 的情形。新增只扩充本测试的矩阵行，不新增测试名或测试数量，不声称完美比例。

### 5.2 `unit_canvas_fit_margins_cleared_after_change`

- 画布 1280x720；按 full(1280x720, 图案 A) → 宽(640x480, B) → 高(720x1280, C) → full(1280x720, D) 连续转换，图案 A/B/C/D 使用互异且可区分的纯色/简单图案，所有内容 luma 明显高于背景。该序列的 B/C 均填满高度，只检验左右边距。
- 每一步用独立期望几何断言实际 bbox：A=(0,0,1280,720)，B=(160,0,960,720)，C=(438,0,404,720)，D=(0,0,1280,720)。
- full→B 后，左右边距（原 A 内容处）Y=16、U/V 安全带=128；B→C 后，左右边距（含原 B 内容处）同为背景；C→full 后 bbox 覆盖整张画布。任何旧图案颜色出现在新边距即失败，覆盖“旧帧残留”和 full→宽/高振荡。
- 同一测试追加 full(1280x720, 图案 E) → 横条(1280x360, F) → full(1280x720, 图案 G，可选回退) 以覆盖上下边距：F 的 bbox=(0,180,1280,360)；full→F 后 `y<180` 与 `y>=540` 的旧 full 内容必须清除为 Y=16，边距内 U/V 安全带=128；回 full 后 bbox 覆盖整张画布。E/F/G 互异，且不削弱原 A/B/C/D 场景。

### 5.3 `unit_canvas_zero_size_then_restore_no_stale`

- 先建立宽几何（640x480，图案 A），调用 `convert(&[],0,0)`；断言返回值 Y 全 16、U/V 全 128、canvas_size 不变。再对 `(0,H)`、`(W,0)` 至少各验证一次零尺寸分支（可复用同一断言 helper）。
- 零帧后恢复相同 640x480（图案 B）：断言 bbox=(160,0,960,720)，内容为 B，边距为背景；不得因零帧后 `fitted` 不变而出现旧内容；内容区由恢复帧覆盖，边距保持背景。
- 再零帧后恢复不同几何 720x1280（图案 C）：断言 bbox=(438,0,404,720)，原宽内容/边距处为背景。覆盖“零→同几何/不同几何”且不以全黑输出掩盖旧边距。

### 5.4 `unit_canvas_same_geometry_updates_pixels`

- 画布 1280x720；640x480 图案 A → 800x600 图案 B（二者均得 960x720，几何相同）→ 800x600 图案 C。断言三次 bbox 均为 (160,0,960,720)，内容依次反映 A/B/C，边距始终背景；源尺寸变化但 fit 不变时不得残留 A。
- 断言每次返回切片长度恒为 `1280*720*3/2`、canvas_size 不变；连续调用记录 `as_ptr()` 作为 NV12 缓冲复用冒烟证据，但不把它夸大为分配器级“零分配证明”，也不新增测试 API。`fitted`/`canvas_bgra` 的内部复用由代码审查配合 §3.4 验证。

### 5.5 L2 与真实录制

- 既有 `it_window_resize_canvas_stable` 及其固定画布断言保持不变，是最终产品验收前必须执行的既有真实 resize 回归；未来仅在交互式安全时段按 §6 的串行命令运行。它只证明固定尺寸/FPS/解码/非全黑，不能证明 bbox，也不能证明边距无残留。
- 额外真实成品 bbox/边距断言可以后置；复用既有 L2 测试/harness，不要求现在新增 L2 框架或测试文件。后置期间不得声称实际编码成品 bbox 或无残留正确，只有解码后的媒体像素/边距证据才可支持该声明。
- 纯 converter L1 Green 与最终产品验收分层：focused `sr-capture` 测试可先 Green，scoped acceptor 可评估该范围证据，但不得豁免全工作区、既有真实回归或媒体证据要求。最终产品 Acceptance/Implemented 只在全工作区通过、required real checks 完成且相关实际成品声明有媒体证据后成立；否则记 BLOCKED/unverified。

## 6. 验证命令、预期与证据边界（本稿未执行）

以下为未来 TDD/汇合阶段的命令合同，**不是本 SDD 的执行结果**；本稿未运行 cargo、build、test、fmt、录制或安装。

- **最终验收前必需**：四个 focused 测试及 crate 聚焦套件、格式检查、全工作区测试、既有真实 resize L2 回归。全工作区被 007 缺失接口阻断或任一 required real check 未跑，均记 `BLOCKED/unverified`，不得 full acceptance/Implemented、不得以 focused 结果或源码审查替代、不得修 007。
- **可选/可后置**：追加真实成品 bbox/边距断言；现在不要求新增 L2 框架/测试文件。其后置不豁免上述必需检查，只是禁止在拿到媒体证据前声称实际编码成品 bbox/无残留正确。
- **lane 边界**：Red/Green 各自只跑 focused `cargo test -p sr-capture` 与 scoped 格式检查，不跑全 workspace；父编排汇合后统一一次全工作区，必要复跑允许。未来 L2 仅在安全时段显式运行，不自动启动应用/录制/安装/提交。

| 阶段/范围 | 命令（工作区根目录） | 预期/证据 |
|---|---|---|
| Red | `cargo test -p sr-capture unit_canvas_scale_pixel_geometry` 等四个具名过滤 | 先红且红在几何/旧边距/覆盖语义，不得先改测试或放宽期望；记录实际失败输出 |
| Green 聚焦 | 同上四个命令 | 四个测试各通过；随后 `cargo test -p sr-capture` 全部通过，既有 sr-capture 测试无回归 |
| scoped converter 验收 | 上述聚焦测试 + `rustfmt --edition 2021 --check crates/sr-capture/src/canvas.rs` | 只能评估纯 converter Green 范围；不得豁免最终验收必需项 |
| 文件格式（改动期） | scoped `rustfmt --edition 2021 --check crates/sr-capture/src/canvas.rs` | 0 diff；测试后缀冻结后不得再格式化 |
| 全仓格式（仅一次汇合） | `cargo fmt --all -- --check` | 0 diff；失败时只格式化本切片触碰文件后复跑 |
| 全工作区（父编排一次） | `cargo test --workspace` | 必须通过；若被 007 缺失接口阻断，记 `BLOCKED/NOT PASS` 及错误，无 full acceptance/Implemented，不得用 `-p sr-capture` 冒充全仓，也不得在 008 修 007 |
| 既有真实 resize（最终必需） | `cargo test -p sr-itests --test sync it_window_resize_canvas_stable -- --ignored --nocapture --test-threads=1` | 必须在安全交互时段串行执行；只证明固定尺寸/FPS/解码/非全黑，不证明 bbox/无残留；未跑即 BLOCKED/unverified |
| 追加真实 bbox（可选/后置） | 复用上述既有 L2 命令追加断言，不新建框架 | 可后置；未获媒体证据前不得声称实际编码成品 bbox/无残留正确 |

- 证据上限：本 SDD 和计划中的 L1 单测只能证明 `CanvasConverter` 的输入/输出像素行为，不能证明真实 WGC resize、编码成品、零尺寸无帧补帧、UI、DPI 或性能。无真实 resize 媒体证据时不得宣称 AC-2 的真机成品场景已通过。
- 全工作区失败若来自 007 的已知缺失接口，只记录阻断与影响范围；不修改 007 测试/后端，不把 007 的 WIP 计入本切片。

## 7. Out of scope

- 008-B 的网页 viewport 探测、UIA/Accessibility、浏览器工具栏排除、DPI、窗口跟随、几何失效停止、目标选择与动态编码尺寸/清单。
- UI、Designer（N/A，无界面改动）、Node/前端 runner、真实录制操作、用户数据/产物删除、安装包、提交或推送。
- `wgc.rs`、`region.rs`、`sr-pipeline`、音频、FPS/分段/收尾/恢复参数，以及固定输出画布的尺寸选择/启动冻结/格式语义的修改。
- 新增依赖/Cargo feature、GPU 缩放、测试专用分配 API、`bgra.to_vec()` 去分配、性能基准或 60fps 承诺。
- 007 的 root C57 / test87F 暂停 WIP、其测试与后端；不借用 007 的授权/审核结论。

## 8. 待审问题与门

- **Q-1（已获用户明确接受）**：用户选择“批准SDD及2像素例外（推荐）”，接受所有非限制轴投影 <2px 的 min2 偏差，含极端比例与极小画布；PRD v2 AC-1 已同步澄清。例：`100000x2 -> 1920x1080` 投影 0.0384px 最终为 2px，`3x2 -> 2x2` 也适用；常规矩阵仍只允许不到 2px 的取偶误差，不得放宽其他断言。
- **Q-2（流程）**：本 revision 正式复审 APPROVED 且用户已批准 SDD/Q-1，下一步经 watchdog 检查点进入 A 的 TDD。Red 测试必须先落盘并确认失败原因，再进入 Green；不得编辑/弱化既有或新增测试来取绿。最终实现完成仍须独立 acceptor 验收，不能以本 SDD 代替。
- **Q-3（阻断规则，不可豁免）**：若全工作区因 007 缺失 API 失败，008 只能记 `BLOCKED/NOT PASS`；不得由编排者选择局部验收/豁免，不得以 focused 证据替代全仓，也不得修 007。只有全工作区与 required real checks 通过后才可谈 full acceptance/Implemented；可选真实 bbox 后置期间不得声称实际编码成品正确。
