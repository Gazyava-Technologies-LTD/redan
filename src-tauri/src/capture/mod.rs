use image::RgbaImage;
use std::sync::atomic::AtomicBool;
use xcap::{Monitor, Window};
#[cfg(target_os = "linux")]
mod wayland;

pub fn is_wayland() -> bool {
    cfg!(target_os = "linux")
        && (std::env::var("XDG_SESSION_TYPE").is_ok_and(|v| v.eq_ignore_ascii_case("wayland"))
            || std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
            || std::env::var_os("WAYLAND_SOCKET").is_some())
}

#[derive(Clone)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub id: Option<u32>,
}
pub struct Display {
    pub pixels: RgbaImage,
    pub windows: Vec<Area>,
    pub bounds: Area,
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

pub fn grab(mode: &str, cancel: &AtomicBool) -> Result<Vec<Display>, String> {
    #[cfg(target_os = "linux")]
    if is_wayland() {
        let frame = crate::runtime()
            .block_on(wayland::grab(mode, cancel))
            .map_err(str::to_owned)?;
        return Ok(frame
            .into_iter()
            .map(|pixels| {
                let bounds = Area {
                    x: 0,
                    y: 0,
                    width: pixels.width(),
                    height: pixels.height(),
                    id: None,
                };
                Display {
                    pixels,
                    windows: vec![],
                    bounds,
                }
            })
            .collect());
    }
    let _ = (mode, cancel);
    screens().map_err(|e| e.to_string())
}
pub fn select(display: &Display, area: Area) -> Result<RgbaImage, Error> {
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
