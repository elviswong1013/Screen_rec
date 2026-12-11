//! sr-capture：WGC 会话、源时间戳帧槽节奏器、随源比例缩放+NV12、管道写入。
//!
//! 职责（specs/001-screen-recorder.md §3.2 + 009A）：
//!
//! - [`aspect`]：随源比例几何计算、量化容差（<2px）与 P3 恢复幕次纯状态机；
//! - [`converter`]：统一全图 BGRA→NV12 转换器（无固定画布、无黑边 compose）；
//! - [`pacer`]：帧槽节奏器纯逻辑（槽位=源时间戳纯函数，REQ-10）；
//! - [`wgc`]：单路 WGC 捕获（原生 ContentSize 首帧权威 + 运行期比例/P2/P3 守卫）；
//! - [`pipe`]：命名管道视频写（§3.3：Rust=服务端、8MiB、外置超时连接、阻塞写=背压）。

pub mod aspect;
pub mod converter;
pub mod pacer;
pub mod pipe;
pub mod region;
pub mod wgc;
