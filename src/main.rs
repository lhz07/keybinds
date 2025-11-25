use std::{
    collections::HashMap,
    io::{Read, Write},
    path::Path,
    process::Stdio,
    sync::Arc,
};

use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager};
use keybinds::{AppInfo, Config, is_app_running};
use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;

fn main() {
    let home = std::env::home_dir().unwrap();
    let folder_path = home.join("keybind_util");
    std::fs::create_dir_all(&folder_path).unwrap();
    let config_path = Path::new(&folder_path).join("config.toml");
    if !config_path.exists() {
        std::fs::write(&config_path, "").unwrap();
    }
    let config = std::fs::read_to_string(&config_path).unwrap();
    let config: HashMap<String, Config> = toml::from_str(&config).unwrap();
    println!("{:?}", config);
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
                key_map.insert(key.key.id, action);
                keys.push(key.key.id);
            }
        }
        if let Some(op) = conf.open {
            let app_info = AppInfo {
                name: app,
                localized_name: op.localized_name,
            };
            let info = Arc::new(app_info);
            for key in keys {
                open_map.insert(key, info.clone());
            }
        }
    }
    std::thread::spawn(move || {
        let mut file = std::fs::File::create(home.join("hotkey_log.txt")).unwrap();
        file.write_all(format!("{:?}\n", std::env::current_dir()).as_bytes())
            .unwrap();
        file.write_all(b"open\n").unwrap();
        let rx = GlobalHotKeyEvent::receiver();
        while let Ok(ev) = rx.recv() {
            if ev.state == global_hotkey::HotKeyState::Pressed {
                // check if the app is running
                if let Some(op) = open_map.get(&ev.id)
                    && !is_app_running(&op.localized_name)
                {
                    // launch the app
                    println!("App {} is not running, launch it", op.localized_name);
                    std::process::Command::new("open")
                        .arg("-a")
                        .arg(&op.name)
                        .spawn()
                        .unwrap();
                    // skip the rest action
                    continue;
                }
                // get the action from key_map
                if let Some(action) = key_map.get(&ev.id) {
                    let mut process = std::process::Command::new("osascript")
                        .arg("-e")
                        .arg(action)
                        .stdout(Stdio::piped())
                        .stderr(Stdio::piped())
                        .spawn()
                        .unwrap();
                    let mut stdout = process.stdout.take().unwrap();
                    let mut stderr = process.stderr.take().unwrap();
                    let mut buf = String::new();
                    stdout.read_to_string(&mut buf).unwrap();
                    stderr.read_to_string(&mut buf).unwrap();
                    println!("{}", buf);
                    file.write_all(buf.as_bytes()).unwrap();
                    file.write_all(b"\n").unwrap();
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
}
