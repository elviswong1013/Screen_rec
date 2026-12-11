//! 后台子进程构造（M19 后台无窗口）：生产代码拉起子进程（ffmpeg/ffprobe/cmd/
//! certutil）的统一入口。
//!
//! Windows 上 [`std::process::Command`] 默认让控制台程序为子进程分配并显示
//! **控制台窗口**；录制/收尾/恢复/合并/探测期间弹窗且可能抢前台。本模块提供
//! [`background_command`]：在 Windows 上设置 `CREATE_NO_WINDOW`（0x0800_0000）
//! 创建标志，子进程不创建控制台窗口；非 Windows 为无操作（`Command::new` 等价）。
//!
//! 边界与限制：
//! - 仅控制**控制台窗口的创建**；args、stdio、环境变量、超时、退出码语义完全
//!   由调用方按原样设置，本助手不做任何额外注入。
//! - 不阻止**无关第三方应用**自行把自己切到前台——`CREATE_NO_WINDOW` 只作用于
//!   由此助手创建的子进程，对系统内其他进程的前台行为无约束。

use std::process::Command;

/// Windows `CREATE_NO_WINDOW`：控制台子进程不分配/显示控制台窗口。
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 构造后台子进程命令（`Command::new` 的替代品；仅补创建标志，不改其他语义）。
///
/// Windows：应用 `CREATE_NO_WINDOW`（不创建/显示控制台窗口，降低录制与收尾
/// 期间的弹窗/抢前台风险）。非 Windows：无操作等价。
pub fn background_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 助手是 `Command::new` 的即插即用替代：program 原样保留，且不注入任何
    /// 额外 args/env（stdio/环境由调用方设置）。注：CREATE_NO_WINDOW 标志在
    /// 写入后无法经稳定 API 读回，本测试不冒充「无窗口」证明；窗口抑制由
    /// 真机验收确认。
    #[test]
    fn helper_is_a_drop_in_command_new() {
        let cmd = background_command("ffmpeg.exe");
        assert_eq!(cmd.get_program().to_string_lossy(), "ffmpeg.exe");
        assert_eq!(cmd.get_args().count(), 0);
        assert_eq!(cmd.get_envs().count(), 0);
    }
}
