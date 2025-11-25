use global_hotkey::hotkey::HotKey;
use objc2_app_kit::NSWorkspace;
use serde::Deserialize;
use std::ffi::CStr;

#[derive(Debug, Deserialize)]
pub struct Keybind {
    pub key: HotKey,
    /// apple script
    pub action: String,
}

#[derive(Debug, Deserialize)]
pub struct Config {
    pub open: Option<OpenOptions>,
    pub keybinds: Vec<Keybind>,
}

#[derive(Debug, Deserialize)]
pub struct OpenOptions {
    pub localized_name: String,
}

pub struct AppInfo {
    pub localized_name: String,
    pub name: String,
}

pub fn is_app_running(app_name: &str) -> bool {
    let workspace = NSWorkspace::sharedWorkspace();
    let apps = workspace.runningApplications();
    for app in apps.iter() {
        let app = app.localizedName().unwrap_or_default();
        if unsafe { CStr::from_ptr(app.UTF8String()).to_bytes() == app_name.as_bytes() } {
            // app is already running
            return true;
        }
    }
    false
}
