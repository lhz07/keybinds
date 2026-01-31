use block2::RcBlock;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager};
use keybinds::{AppInfo, Config, PatchNSAppleScript, PrintDict, is_app_running};
use objc2::{AnyThread, MainThreadMarker, rc::Retained};
use objc2_app_kit::{NSApplication, NSWorkspace, NSWorkspaceOpenConfiguration};
use objc2_foundation::{NSAppleScript, NSError, NSString, NSURL};
use std::{collections::HashMap, io::Write, path::Path, process::ExitCode, sync::Arc};

fn main() -> ExitCode {
    let home = std::env::home_dir().unwrap();
    let folder_path = home.join(".config/keybind_util");
    std::fs::create_dir_all(&folder_path).unwrap();
    let config_path = Path::new(&folder_path).join("config.toml");
    if !config_path.exists() {
        std::fs::write(&config_path, "").unwrap();
    }
    let config = std::fs::read_to_string(&config_path).unwrap();
    let config: HashMap<String, Config> = match toml::from_str(&config) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Can not parse config file, error: {e}");
            return ExitCode::FAILURE;
        }
    };
    println!("{}", config_path.display());
    println!("{:?}", config);
    std::thread::spawn(move || {
        let manager = GlobalHotKeyManager::new().unwrap();
        let mut key_map = HashMap::new();
        let mut open_map = HashMap::new();
        for (app, conf) in config {
            let mut keys = Vec::new();
            for key in conf.keybinds {
                if let Err(e) = manager.register(key.key) {
                    eprintln!("Can not register key, error: {e}");
                } else {
                    println!("Registered key for app {}: {:?}", app, key.key);
                    let action = key.action;
                    // compile apple script
                    let op = || -> Result<Retained<NSAppleScript>, String> {
                        let script = NSAppleScript::alloc();
                        let script =
                            NSAppleScript::initWithSource(script, &NSString::from_str(&action))
                                .ok_or_else(|| "Can not init script".to_string())?;
                        let mut error = None;
                        unsafe { script.compileAndReturnError(Some(&mut error)) };
                        if let Some(err) = error {
                            return Err(format!(
                                "Can not compile script, error: {:#?}",
                                err.display()
                            ));
                        }
                        Ok(script)
                    };
                    match op() {
                        Ok(script) => {
                            key_map.insert(key.key.id, script);
                            keys.push(key.key.id);
                        }
                        Err(e) => {
                            eprintln!("{e}");
                        }
                    }
                }
            }
            if let Some(op) = conf.open {
                let url = NSURL::fileURLWithPath(&NSString::from_str(&op.path));
                let app_info = AppInfo {
                    name: app,
                    localized_name: op.localized_name,
                    path: url,
                };
                let info = Arc::new(app_info);
                for key in keys {
                    open_map.insert(key, info.clone());
                }
            }
        }
        let mut file = std::fs::File::create(home.join("hotkey_log.txt")).unwrap();
        file.write_all(format!("{:?}\n", std::env::current_dir()).as_bytes())
            .unwrap();
        file.write_all(b"open\n").unwrap();
        let rx = GlobalHotKeyEvent::receiver();
        let conf = NSWorkspaceOpenConfiguration::new();
        let block = RcBlock::new(|_, error: *mut NSError| unsafe {
            if !error.is_null() {
                eprintln!("can not open app, error: {}", *error);
            }
        });
        while let Ok(ev) = rx.recv() {
            if ev.state == global_hotkey::HotKeyState::Pressed {
                // check if the app is running
                if let Some(op) = open_map.get(&ev.id)
                    && !is_app_running(&op.localized_name)
                {
                    // launch the app
                    println!("App {} is not running, launch it", op.localized_name);
                    let work_space = NSWorkspace::sharedWorkspace();
                    work_space.openApplicationAtURL_configuration_completionHandler(
                        &op.path,
                        &conf,
                        Some(&block),
                    );
                    // skip the rest action
                    continue;
                }
                // get the action from key_map
                if let Some(action) = key_map.get(&ev.id) {
                    let mut err = None;
                    action.execute_and_return_error(Some(&mut err));
                    if let Some(dict) = err {
                        let buf = format!("sctipt execute error: {:#?}", dict.display());
                        println!("{}", buf);
                        file.write_all(buf.as_bytes()).unwrap();
                        file.write_all(b"\n").unwrap();
                    }
                }
            }
            file.write_all(format!("Hotkey event: {:?}\n", ev).as_bytes())
                .unwrap();
            println!("Hotkey event: {:?}", ev);
        }
    });
    // on macOS, `EventLoop` must be created on the main thread!
    let mtm = unsafe { MainThreadMarker::new_unchecked() };
    // Initialize the application.
    let app = NSApplication::sharedApplication(mtm);
    app.run();
    ExitCode::SUCCESS
}
