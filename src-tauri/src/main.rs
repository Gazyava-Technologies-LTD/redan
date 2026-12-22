#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod capture;
mod detector;
mod ocr;
mod output;
mod sanitize;
#[cfg(target_os = "linux")]
mod wayland_clipboard;
#[cfg(target_os = "linux")]
mod wayland_shortcuts;
fn bind(app: &AppHandle, key: &str, clipboard: bool) -> Result<(), String> {
    app.global_shortcut()
        .on_shortcut(key, move |app, _, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            if clipboard {
                sanitize::start(app.clone())
            } else if !capture::cancel_if_active(app) {
                action(app, "region")
            }
        })
        .map_err(|_| "Shortcut unavailable. Try another combination.".to_string())
}
use detector::{Detector, Hit, Settings};
use ocr::OcrProvider;
use std::sync::Mutex;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

struct Preferences(Mutex<Settings>);
fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}
fn action(app: &AppHandle, mode: &str) {
    if app.get_webview_window("overlay-0").is_some() {
        return;
    }
    if mode == "settings" || mode == "open" {
        show(app)
    }
    let _ = app.emit_to("main", "action", mode);
}
#[tauri::command]
fn preferences(state: tauri::State<Preferences>, app: AppHandle) -> (Settings, bool, bool, bool) {
    let s = state.0.lock().unwrap().clone();
    #[cfg(target_os = "linux")]
    if capture::is_wayland() {
        wayland_shortcuts::update(&app, &s);
        return (s, false, false, true);
    }
    let registered = app.global_shortcut().is_registered(s.shortcut.as_str());
    let clipboard = app
        .global_shortcut()
        .is_registered(s.sanitize_shortcut.as_str());
    (s, registered, clipboard, false)
}
fn config_path(app: &AppHandle) -> std::path::PathBuf {
    #[cfg(debug_assertions)]
    if option_env!("REDAN_TEST_DISPLAY") == Some("1") {
        return std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.temp/preferences.json");
    }
    app.path()
        .app_config_dir()
        .expect("app configuration folder")
        .join("preferences.json")
}
#[tauri::command]
async fn configure(
    app: AppHandle,
    state: tauri::State<'_, Preferences>,
    settings: Settings,
) -> Result<(), String> {
    Detector::new(&settings)?;
    if settings.shortcut_enabled
        && settings.sanitize_enabled
        && settings.shortcut.parse::<Shortcut>().ok()
            == settings.sanitize_shortcut.parse::<Shortcut>().ok()
    {
        return Err("Choose different shortcuts for capture and clipboard.".into());
    }
    let mut old = state.0.lock().unwrap();
    let keys = (!capture::is_wayland()).then(|| app.global_shortcut());
    let mut added = Vec::new();
    let mut remove = Vec::new();
    for (prev, enabled, next, on, clipboard) in [
        (
            &old.shortcut,
            old.shortcut_enabled,
            &settings.shortcut,
            settings.shortcut_enabled,
            false,
        ),
        (
            &old.sanitize_shortcut,
            old.sanitize_enabled,
            &settings.sanitize_shortcut,
            settings.sanitize_enabled,
            true,
        ),
    ] {
        let Some(keys) = keys else {
            if on && next.parse::<Shortcut>().is_err() {
                return Err("Invalid shortcut combination".into());
            }
            continue;
        };
        if on && (!enabled || prev != next) {
            if let Err(error) = bind(&app, next, clipboard) {
                for key in added {
                    let _ = keys.unregister(key);
                }
                return Err(error);
            }
            added.push(next.as_str());
        }
        if enabled && (!on || prev != next) && keys.is_registered(prev.as_str()) {
            remove.push(prev.as_str())
        }
    }
    let file = config_path(&app);
    let tmp = file.with_extension("tmp");
    let result = std::fs::create_dir_all(file.parent().unwrap())
        .and_then(|_| std::fs::write(&tmp, serde_json::to_vec_pretty(&settings)?))
        .and_then(|_| std::fs::rename(tmp, file));
    if result.is_err() {
        if let Some(keys) = keys {
            for key in added {
                let _ = keys.unregister(key);
            }
        }
        return Err("Cannot save preferences".into());
    }
    if let Some(keys) = keys {
        for key in remove {
            let _ = keys.unregister(key);
        }
    }
    #[cfg(target_os = "linux")]
    if capture::is_wayland()
        && (old.shortcut != settings.shortcut
            || old.shortcut_enabled != settings.shortcut_enabled
            || old.sanitize_shortcut != settings.sanitize_shortcut
            || old.sanitize_enabled != settings.sanitize_enabled)
    {
        wayland_shortcuts::update(&app, &settings);
    }
    *old = settings;
    Ok(())
}
#[tauri::command]
async fn scan(
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, Preferences>,
) -> Result<Vec<Hit>, String> {
    let data = output::raw(&request)?;
    if data.len() < 8 {
        return Err("Missing pixels".into());
    }
    let w = u32::from_le_bytes(data[0..4].try_into().unwrap());
    let h = u32::from_le_bytes(data[4..8].try_into().unwrap());
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) != ((data.len() - 8) / 4) as u64 {
        return Err("Invalid dimensions".into());
    }
    let image = image::RgbaImage::from_raw(w, h, data[8..].to_vec()).ok_or("Missing image data")?;
    let settings = state.0.lock().unwrap().clone();
    recognize(image, settings)
        .await
        .map_err(|e| e.to_string())?
}
type ScanTask = tauri::async_runtime::JoinHandle<Result<Vec<Hit>, String>>;
fn recognize(image: image::RgbaImage, s: Settings) -> ScanTask {
    tauri::async_runtime::spawn_blocking(move || {
        let lines = ocr::Local.recognize(&image)?;
        Ok(Detector::new(&s)?.scan(&lines))
    })
}
#[tauri::command]
fn dismiss(window: tauri::WebviewWindow) {
    let _ = window.hide();
}
fn main() {
    let mut builder = tauri::Builder::default();
    if !capture::is_wayland() {
        builder = builder.plugin(tauri_plugin_global_shortcut::Builder::new().build());
    }
    #[cfg(target_os = "linux")]
    let builder = builder.manage(wayland_shortcuts::Bindings::default());
    builder
        .manage(capture::Session::default())
        .manage(output::ClipboardOwner::default())
        .setup(|app| {
            let saved: Option<Settings> = std::fs::read(config_path(app.handle()))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok());
            let first_run = saved.is_none();
            let mut settings = saved.unwrap_or_default();

            if !capture::is_wayland()
                && settings.shortcut_enabled
                && bind(app.handle(), &settings.shortcut, false).is_err()
                && first_run
            {
                for shortcut in [
                    "CommandOrControl+Alt+Shift+S",
                    "CommandOrControl+Alt+Shift+R",
                ] {
                    if bind(app.handle(), shortcut, false).is_ok() {
                        settings.shortcut = shortcut.to_owned();
                        break;
                    }
                }
            }
            if !capture::is_wayland() && settings.sanitize_enabled {
                let _ = bind(app.handle(), &settings.sanitize_shortcut, true);
            }
            app.manage(Preferences(Mutex::new(settings)));
            let menu = Menu::new(app)?;
            for (id, title) in [
                ("open", "Show Redan"),
                ("region", "Capture Region"),
                ("window", "Capture Window"),
                ("screen", "Capture Screen"),
                ("sanitize", "Sanitize Clipboard Image"),
                ("settings", "Settings"),
                ("quit", "Quit"),
            ] {
                menu.append(&MenuItem::with_id(app, id, title, true, None::<&str>)?)?;
            }
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Redan")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, e| {
                    if matches!(
                        e,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        action(tray.app_handle(), "region")
                    }
                })
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "sanitize" => sanitize::start(app.clone()),
                    "quit" => app.exit(0),
                    mode => action(app, mode),
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|w, e| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                if w.label() == "main" {
                    api.prevent_close();
                    let _ = w.hide();
                    let _ = w.emit("discard", ());
                } else if w.label().starts_with("overlay-") {
                    api.prevent_close();
                    let app = w.app_handle().clone();
                    tauri::async_runtime::spawn_blocking(move || capture::end(&app));
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            sanitize::sanitize,
            capture::capture,
            capture::frame,
            capture::detections,
            capture::reveal,
            capture::change_mode,
            capture::finish,
            output::copy_png,
            output::choose_folder,
            output::save_png,
            scan,
            preferences,
            configure,
            dismiss
        ])
        .run(tauri::generate_context!())
        .expect("Failed to launch Redan");
}
