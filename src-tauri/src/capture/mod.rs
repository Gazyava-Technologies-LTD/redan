use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use xcap::{Monitor, Window};

#[cfg(target_os = "linux")]
mod wayland;

pub fn is_wayland() -> bool {
    cfg!(target_os = "linux")
        && (std::env::var("XDG_SESSION_TYPE").is_ok_and(|v| v.eq_ignore_ascii_case("wayland"))
            || std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
            || std::env::var_os("WAYLAND_SOCKET").is_some())
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Area {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    id: Option<u32>,
}
struct Display {
    pixels: RgbaImage,
    windows: Vec<Area>,
    bounds: Area,
}
#[derive(Default)]
pub struct Session {
    active: AtomicBool,
    cancelled: AtomicBool,
    lifecycle: Mutex<()>,
    restore: AtomicBool,
    displays: Mutex<HashMap<String, Display>>,
    result: Mutex<Option<tauri::ipc::Response>>,
    scan: Mutex<Option<(u32, crate::ScanTask)>>,
}
type Error = Box<dyn std::error::Error>;
fn screens() -> Result<Vec<Display>, Error> {
    // Exercise the real overlay and IPC without exposing a developer's desktop.
    #[cfg(debug_assertions)]
    if option_env!("REDAN_TEST_DISPLAY") == Some("1") {
        let pixels =
            image::load_from_memory(include_bytes!("../../../tests/email.png"))?.into_rgba8();
        let bounds = Area {
            x: 60,
            y: 60,
            width: pixels.width(),
            height: pixels.height(),
            id: None,
        };
        return Ok(vec![Display {
            pixels,
            windows: vec![],
            bounds,
        }]);
    }
    let windows: Vec<_> = Window::all()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|w| {
            if w.is_minimized().ok()? || w.pid().ok()? == std::process::id() {
                return None;
            }
            Some(Area {
                x: w.x().ok()?,
                y: w.y().ok()?,
                width: w.width().ok()?,
                height: w.height().ok()?,
                id: Some(w.id().ok()?),
            })
        })
        .collect();
    let mut result = vec![];
    for m in Monitor::all()? {
        let bounds = Area {
            x: m.x()?,
            y: m.y()?,
            width: m.width()?,
            height: m.height()?,
            id: None,
        };
        let pixels = m.capture_image()?;
        let sx = pixels.width() as f64 / bounds.width as f64;
        let sy = pixels.height() as f64 / bounds.height as f64;
        let local = windows
            .iter()
            .map(|w| Area {
                x: ((w.x - bounds.x) as f64 * sx).round() as i32,
                y: ((w.y - bounds.y) as f64 * sy).round() as i32,
                width: (w.width as f64 * sx).round() as u32,
                height: (w.height as f64 * sy).round() as u32,
                id: w.id,
            })
            .collect();
        result.push(Display {
            pixels,
            windows: local,
            bounds,
        });
    }
    if result.is_empty() {
        return Err("No display found".into());
    }
    Ok(result)
}
fn start(app: &AppHandle, mode: &str) -> Result<(), Error> {
    let session = app.state::<Session>();
    let editor = app.get_webview_window("main").unwrap();
    session.restore.store(
        editor.is_visible()? && !editor.is_minimized()?,
        Ordering::Relaxed,
    );
    editor.hide()?;
    std::thread::sleep(std::time::Duration::from_millis(135));
    #[cfg(target_os = "linux")]
    if is_wayland() && !(cfg!(debug_assertions) && option_env!("REDAN_TEST_DISPLAY") == Some("1")) {
        let frame = tauri::async_runtime::block_on(wayland::grab(mode, &session.cancelled))?;
        let Some(pixels) = frame.filter(|_| !session.cancelled.load(Ordering::Acquire)) else {
            close(app, false);
            return Ok(());
        };
        if mode != "region" {
            deliver(app, pixels);
            close(app, true);
            return Ok(());
        }
        // Wayland chooses the output for a fullscreen window. Fit the frozen
        // source inside it even if the shared monitor has a different aspect.
        let bounds = Area {
            x: 0,
            y: 0,
            width: pixels.width(),
            height: pixels.height(),
            id: None,
        };
        session.displays.lock().unwrap().insert(
            "overlay-0".into(),
            Display {
                pixels,
                bounds,
                windows: Vec::new(),
            },
        );
        WebviewWindowBuilder::new(
            app,
            "overlay-0",
            WebviewUrl::App("index.html?mode=region&portal=1".into()),
        )
        .title("Redan Capture")
        .visible(false)
        .decorations(false)
        .fullscreen(true)
        .skip_taskbar(true)
        .incognito(true)
        .build()?;
        return Ok(());
    }
    for (index, display) in screens()?.into_iter().enumerate() {
        let label = format!("overlay-{index}");
        let b = display.bounds.clone();
        session
            .displays
            .lock()
            .unwrap()
            .insert(label.clone(), display);
        let window = WebviewWindowBuilder::new(
            app,
            label,
            WebviewUrl::App(format!("index.html?mode={mode}").into()),
        )
        .title("Redan Capture")
        .visible(false)
        .decorations(false)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .incognito(true)
        .build()?;
        #[cfg(target_os = "macos")]
        {
            window.set_position(tauri::LogicalPosition::new(b.x as f64, b.y as f64))?;
            window.set_size(tauri::LogicalSize::new(b.width as f64, b.height as f64))?;
        }
        #[cfg(not(target_os = "macos"))]
        {
            window.set_position(tauri::PhysicalPosition::new(b.x, b.y))?;
            window.set_size(tauri::PhysicalSize::new(b.width, b.height))?;
        }
    }
    Ok(())
}
pub fn cancel_if_active(app: &AppHandle) -> bool {
    if !app.state::<Session>().active.load(Ordering::Acquire) {
        return false;
    }
    app.state::<Session>()
        .cancelled
        .store(true, Ordering::Release);
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || end(&handle));
    true
}
pub fn end(app: &AppHandle) {
    let session = app.state::<Session>();
    let _lock = session.lifecycle.lock().unwrap();
    if session.active.load(Ordering::Acquire) {
        close(app, false)
    }
}
fn close(app: &AppHandle, show: bool) {
    let session = app.state::<Session>();
    session.displays.lock().unwrap().clear();
    for (label, w) in app.webview_windows() {
        if label.starts_with("overlay-") {
            let _ = w.destroy();
        }
    }
    if show || session.restore.load(Ordering::Relaxed) {
        crate::show(app);
    }
    session.active.store(false, Ordering::Release);
}
#[tauri::command]
pub async fn capture(app: AppHandle, mode: String) -> Result<(), String> {
    if !matches!(mode.as_str(), "region" | "window" | "screen") {
        return Err("Unknown capture mode".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let session = app.state::<Session>();
        let _lock = session.lifecycle.lock().unwrap();
        if session.active.swap(true, Ordering::AcqRel) {
            return Ok(());
        }
        session.cancelled.store(false, Ordering::Release);
        start(&app, &mode).map_err(|e| {
            close(&app, true);
            e.to_string()
        })
    })
    .await
    .map_err(|e| e.to_string())?
}
fn pack(pixels: &RgbaImage) -> tauri::ipc::Response {
    let mut data = Vec::with_capacity(pixels.len() + 8);
    data.extend(pixels.width().to_le_bytes());
    data.extend(pixels.height().to_le_bytes());
    data.extend(pixels.as_raw());
    tauri::ipc::Response::new(data)
}
#[tauri::command]
pub fn frame(
    window: WebviewWindow,
    state: tauri::State<Session>,
) -> Result<tauri::ipc::Response, String> {
    if window.label() == "main" {
        return state
            .result
            .lock()
            .unwrap()
            .take()
            .ok_or("No captured image".into());
    }
    state
        .displays
        .lock()
        .unwrap()
        .get(window.label())
        .map(|d| pack(&d.pixels))
        .ok_or("Display unavailable".into())
}
#[tauri::command]
pub async fn detections(
    state: tauri::State<'_, Session>,
    capture_id: u32,
) -> Result<Vec<crate::Hit>, String> {
    let task = state
        .scan
        .lock()
        .unwrap()
        .take_if(|(id, _)| *id == capture_id)
        .map(|(_, task)| task)
        .ok_or("Scan unavailable")?;
    task.await.map_err(|e| e.to_string())?
}
#[tauri::command]
pub fn change_mode(app: AppHandle, mode: String) -> Result<(), String> {
    if !matches!(mode.as_str(), "region" | "window" | "screen") {
        return Err("Unknown mode".into());
    }
    app.emit("capture-mode", mode).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn reveal(window: WebviewWindow, state: tauri::State<Session>) -> Result<Vec<Area>, String> {
    let areas = state
        .displays
        .lock()
        .unwrap()
        .get(window.label())
        .ok_or("No display")?
        .windows
        .clone();
    window.show().map_err(|e| e.to_string())?;
    let _ = window.set_focus();
    Ok(areas)
}
fn select(display: &Display, area: Area) -> Result<RgbaImage, Error> {
    if let Some(id) = area.id {
        if !display.windows.iter().any(|a| a.id == Some(id)) {
            return Err("Unknown window".into());
        }
        let w = Window::all()?
            .into_iter()
            .find(|w| w.id().ok() == Some(id))
            .ok_or("Window closed")?;
        return Ok(w.capture_image()?);
    }
    let (x, y) = (area.x.max(0) as u32, area.y.max(0) as u32);
    let width = area.width.min(display.pixels.width().saturating_sub(x));
    let height = area.height.min(display.pixels.height().saturating_sub(y));
    if width == 0 || height == 0 {
        return Err("Empty selection".into());
    }
    Ok(image::imageops::crop_imm(&display.pixels, x, y, width, height).to_image())
}
#[test]
fn crop_retina_with_negative_origin() {
    let display = Display {
        pixels: RgbaImage::from_fn(200, 100, |x, y| image::Rgba([x as u8, y as u8, 0, 255])),
        windows: vec![],
        bounds: Area {
            x: -100,
            y: -50,
            width: 100,
            height: 50,
            id: None,
        },
    };
    let crop = select(
        &display,
        Area {
            x: 137,
            y: 20,
            width: 80,
            height: 45,
            id: None,
        },
    )
    .unwrap();
    assert_eq!(crop.dimensions(), (63, 45));
    assert_eq!(crop.get_pixel(0, 0).0, [137, 20, 0, 255]);
    assert_eq!(crop.get_pixel(62, 44).0, [199, 64, 0, 255]);
}
fn deliver(app: &AppHandle, frame: RgbaImage) {
    let state = app.state::<Session>();
    let settings = app.state::<crate::Preferences>().0.lock().unwrap().clone();
    *state.result.lock().unwrap() = Some(pack(&frame));
    static SEQUENCE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
    let id = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    *state.scan.lock().unwrap() = Some((id, crate::recognize(frame, settings)));
    let _ = app.emit_to("main", "captured", id);
}
#[tauri::command]
pub async fn finish(
    app: AppHandle,
    window: WebviewWindow,
    area: Option<Area>,
) -> Result<(), String> {
    let label = window.label().to_owned();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Session>();
        let _lock = state.lifecycle.lock().unwrap();
        let selected = area.is_some();
        let display = {
            let mut displays = state.displays.lock().unwrap();
            let Some(d) = displays.remove(&label) else {
                return;
            };
            displays.clear();
            d
        };
        if let Some(a) = area {
            match select(&display, a) {
                Ok(frame) => deliver(&app, frame),
                Err(_) => {
                    let _ = app.emit_to("main", "action", "captureError");
                }
            }
        }
        close(&app, selected)
    })
    .await
    .map_err(|e| e.to_string())
}
