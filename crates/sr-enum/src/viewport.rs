//! 008-B：纯 Windows UIA 网页内容区（viewport）解析器。
//!
//! 规则经阶段 1 真机探测验证（docs/evidence/008b/stage1-uia-probe-result.json）：
//! 在目标窗口子树中查找 `ControlType == Document`、`ProcessId == window_pid`、
//! `IsOffscreen == false`、非空矩形位于 DWM 扩展框内（±2px 容差）且无 `Document` 祖先的节点；
//! 仅当候选 **恰为 1 个** 时返回相对 DWM 扩展框的精确物理裁剪几何，绝不猜测顶部高度或退回整窗。

use ::windows::Win32::Foundation::{HWND, RECT};
use ::windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use ::windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use ::windows::Win32::System::Variant::VARIANT;
use ::windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, IUIAutomationElement, TreeScope_Descendants,
    UIA_ControlTypePropertyId, UIA_DocumentControlTypeId,
};
use ::windows::Win32::UI::WindowsAndMessaging::{
    GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible,
};

/// 网页内容区最小边长（与 009A P1 区域下限一致）。
pub const VIEWPORT_MIN_AXIS: u32 = 64;
/// UIA 边界相对 DWM 扩展框允许的像素容差（对齐实测 1–2px 边框抗锯齿）。
const DWM_CONTAIN_TOLERANCE: i32 = 2;

/// 网页内容区冻结几何（相对窗口 DWM 扩展框 / WGC 窗口帧左上角）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewportGeometry {
    pub rel_x: u32,
    pub rel_y: u32,
    pub width: u32,
    pub height: u32,
    pub frame_width: u32,
    pub frame_height: u32,
}

/// 纯函数：将物理屏幕坐标 `(L, T, R, B)` 的 DWM 框与 UIA Document 框换算为窗口内裁剪几何。
pub fn compute_viewport_geometry(
    dwm: (i32, i32, i32, i32),
    uia: (i32, i32, i32, i32),
) -> Result<ViewportGeometry, String> {
    let (dl, dt, dr, db) = dwm;
    let (ul, ut, ur, ub) = uia;
    if dr <= dl || db <= dt {
        return Err(format!("窗口 DWM 框尺寸无效：({dl},{dt})..({dr},{db})"));
    }
    if ur <= ul || ub <= ut {
        return Err(format!("网页内容区矩形为空：({ul},{ut})..({ur},{ub})"));
    }
    if ul < dl - DWM_CONTAIN_TOLERANCE
        || ut < dt - DWM_CONTAIN_TOLERANCE
        || ur > dr + DWM_CONTAIN_TOLERANCE
        || ub > db + DWM_CONTAIN_TOLERANCE
    {
        return Err(format!(
            "网页内容区超出窗口 DWM 边界（uia=({ul},{ut})..({ur},{ub}) dwm=({dl},{dt})..({dr},{db})）"
        ));
    }
    let frame_w = (dr - dl) as u32;
    let frame_h = (db - dt) as u32;
    let start_x = (ul.max(dl) - dl) as u32;
    let start_y = (ut.max(dt) - dt) as u32;
    let end_x = (ur.min(dr) - dl) as u32;
    let end_y = (ub.min(db) - dt) as u32;
    let width = end_x.saturating_sub(start_x);
    let height = end_y.saturating_sub(start_y);
    if width < VIEWPORT_MIN_AXIS || height < VIEWPORT_MIN_AXIS {
        return Err(format!(
            "网页内容区尺寸过小（{width}×{height}，要求 ≥{VIEWPORT_MIN_AXIS}×{VIEWPORT_MIN_AXIS}）"
        ));
    }
    Ok(ViewportGeometry {
        rel_x: start_x,
        rel_y: start_y,
        width,
        height,
        frame_width: frame_w,
        frame_height: frame_h,
    })
}

/// 实时解析指定窗口的唯一可见顶层网页内容区几何（零退回整窗）。
pub fn resolve_browser_viewport(hwnd: u64) -> Result<ViewportGeometry, String> {
    if hwnd == 0 {
        return Err("无效窗口句柄（hwnd=0）".into());
    }
    let raw = HWND(hwnd as usize as *mut core::ffi::c_void);
    unsafe {
        if !IsWindow(Some(raw)).as_bool() {
            return Err(format!("窗口已失效（hwnd={hwnd:#x}）"));
        }
        if !IsWindowVisible(raw).as_bool() || IsIconic(raw).as_bool() {
            return Err("目标窗口当前不可见或已最小化，无法确定网页内容区".into());
        }
        let mut window_pid: u32 = 0;
        GetWindowThreadProcessId(raw, Some(&mut window_pid));
        if window_pid == 0 {
            return Err("无法解析目标窗口所属进程".into());
        }
        let mut dwm_rect = RECT::default();
        DwmGetWindowAttribute(
            raw,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut dwm_rect as *mut RECT as *mut core::ffi::c_void,
            std::mem::size_of::<RECT>() as u32,
        )
        .map_err(|e| format!("读取窗口 DWM 边界失败：{e}"))?;
        let dwm = (dwm_rect.left, dwm_rect.top, dwm_rect.right, dwm_rect.bottom);

        // 幂等初始化当前线程 COM（若已按 STA/MTA 初始化则返回 RPC_E_CHANGED_MODE，继续复用）。
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);

        let automation: IUIAutomation =
            CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("初始化 Windows UIA 失败：{e}"))?;
        let root = automation
            .ElementFromHandle(raw)
            .map_err(|e| format!("UIA 绑定窗口失败：{e}"))?;
        let doc_cond = automation
            .CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_DocumentControlTypeId.0 as i32),
            )
            .map_err(|e| format!("创建 UIA Document 条件失败：{e}"))?;
        let docs = root
            .FindAll(TreeScope_Descendants, &doc_cond)
            .map_err(|e| format!("枚举 UIA Document 失败：{e}"))?;
        let walker = automation
            .RawViewWalker()
            .map_err(|e| format!("获取 UIA RawViewWalker 失败：{e}"))?;

        let count = docs.Length().unwrap_or(0);
        let mut candidates = Vec::new();
        for i in 0..count {
            let Ok(el) = docs.GetElement(i) else { continue };
            if el.CurrentProcessId().unwrap_or(0) as u32 != window_pid {
                continue;
            }
            if el.CurrentIsOffscreen().map(|b| b.as_bool()).unwrap_or(true) {
                continue;
            }
            let Ok(rc) = el.CurrentBoundingRectangle() else {
                continue;
            };
            let uia = (rc.left, rc.top, rc.right, rc.bottom);
            let Ok(geom) = compute_viewport_geometry(dwm, uia) else {
                continue;
            };
            if has_document_ancestor(&automation, &walker, &root, &el) {
                continue;
            }
            candidates.push(geom);
        }

        match candidates.len() {
            1 => Ok(candidates[0]),
            0 => Err("未检测到可见网页内容区（请确认目标为受支持的浏览器窗口且未最小化）".into()),
            n => Err(format!(
                "检测到 {n} 个可见网页内容区候选，存在歧义，拒绝猜测"
            )),
        }
    }
}

unsafe fn has_document_ancestor(
    automation: &IUIAutomation,
    walker: &::windows::Win32::UI::Accessibility::IUIAutomationTreeWalker,
    root: &IUIAutomationElement,
    el: &IUIAutomationElement,
) -> bool {
    let mut cur = walker.GetParentElement(el).ok();
    while let Some(parent) = cur {
        if automation
            .CompareElements(&parent, root)
            .map(|b| b.as_bool())
            .unwrap_or(false)
        {
            break;
        }
        if parent.CurrentControlType().ok() == Some(UIA_DocumentControlTypeId) {
            return true;
        }
        cur = walker.GetParentElement(&parent).ok();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_008b_viewport_geometry_exact_and_tolerance() {
        // 对齐 Chrome 159 @ 150% DPI 实测数据（stage1-uia-probe-result.json S1）
        let g = compute_viewport_geometry((24, 15, 1904, 2064), (26, 146, 1903, 2063)).unwrap();
        assert_eq!(
            g,
            ViewportGeometry {
                rel_x: 2,
                rel_y: 131,
                width: 1877,
                height: 1917,
                frame_width: 1880,
                frame_height: 2049,
            }
        );

        // 允许 ±2px 边框容差并钳制到 DWM 帧边界内
        let g2 = compute_viewport_geometry((100, 100, 900, 700), (98, 220, 902, 701)).unwrap();
        assert_eq!(g2.rel_x, 0);
        assert_eq!(g2.rel_y, 120);
        assert_eq!(g2.width, 800);
        assert_eq!(g2.height, 480);
    }

    #[test]
    fn unit_008b_viewport_geometry_rejects_oob_small_and_zero_hwnd() {
        // 超出 ±2px 容差拒绝
        assert!(compute_viewport_geometry((100, 100, 900, 700), (95, 220, 900, 700)).is_err());
        // 小于 64×64 拒绝
        assert!(compute_viewport_geometry((0, 0, 800, 600), (10, 120, 70, 200)).is_err());
        // hwnd=0 拒绝
        assert!(resolve_browser_viewport(0).is_err());
    }
}
