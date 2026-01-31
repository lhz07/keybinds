use global_hotkey::hotkey::HotKey;
use objc2::{msg_send, rc::Retained, runtime::AnyObject};
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSAppleEventDescriptor, NSAppleScript, NSDictionary, NSString, NSURL};
use serde::Deserialize;
use std::{collections::HashMap, ffi::CStr};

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
    pub path: String,
}

pub struct AppInfo {
    pub localized_name: String,
    pub path: Retained<NSURL>,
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

pub trait PatchNSAppleScript {
    fn execute_and_return_error(
        &self,
        error_info: Option<&mut Option<Retained<NSDictionary<NSString, AnyObject>>>>,
    ) -> Option<Retained<NSAppleEventDescriptor>>;
}

impl PatchNSAppleScript for NSAppleScript {
    fn execute_and_return_error(
        &self,
        error_info: Option<&mut Option<Retained<NSDictionary<NSString, AnyObject>>>>,
    ) -> Option<Retained<NSAppleEventDescriptor>> {
        unsafe { msg_send![self, executeAndReturnError:error_info] }
    }
}

pub trait PrintDict {
    fn display(&self) -> HashMap<String, String>;
}

impl PrintDict for NSDictionary<NSString, AnyObject> {
    fn display(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        for (key, val) in self.allKeys().iter().zip(self.allValues().iter()) {
            let desc: Retained<NSString> = unsafe { msg_send![&val, description] };
            map.insert(key.to_string(), desc.to_string());
        }
        map
    }
}
