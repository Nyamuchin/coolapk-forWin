//! 酷安 API 客户端核心层：不依赖 Tauri、不依赖任何窗口系统。
//!
//! 模块间通过 `super::` 互相引用，保持与原始 `coolapk/` 目录一致的相对布局，
//! 因此源码可以整体搬运而无需改写引用路径。

pub mod auth;
pub mod client;
pub mod credential_store;
pub mod http_session;
pub mod network_proxy;
mod native_device;
pub(crate) mod shuzilm;
pub mod video_upload;
pub mod apk_download;
