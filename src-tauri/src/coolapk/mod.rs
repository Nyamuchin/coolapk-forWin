// 接口层已抽到独立 crate `coolapk-core`（零 Tauri 依赖），
// 这里只做路径转发，保持 `crate::coolapk::client::…` 等既有写法不变。
pub mod auth {
    pub use coolapk_core::auth::*;
}
pub mod client {
    pub use coolapk_core::client::*;
}
pub mod http_session {
    pub use coolapk_core::http_session::*;
}
pub mod network_proxy {
    pub use coolapk_core::network_proxy::*;
}
pub mod video_upload {
    pub use coolapk_core::video_upload::*;
}
pub mod apk_download {
    pub use coolapk_core::apk_download::*;
}

pub mod android_notifications;
pub mod commands;
#[cfg(windows)]
mod equipment_cookie_windows;
pub mod desktop_update;
