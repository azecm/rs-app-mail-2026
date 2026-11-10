#[cfg(target_os = "freebsd")]
pub const FRONTEND_PATH: &str = "client-egui/release";
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub const FRONTEND_PATH: &str = "client-leptos/dist";
