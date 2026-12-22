use crate::Preferences;
use arboard::{Clipboard, ImageData};
use std::{borrow::Cow, path::PathBuf, sync::Mutex};
use tauri::ipc::{InvokeBody, Request};
#[derive(Default)]
pub struct ClipboardOwner(pub(crate) Mutex<Option<Clipboard>>);

pub fn raw<'a>(request: &'a Request<'_>) -> Result<&'a [u8], String> {
    if let InvokeBody::Raw(bytes) = request.body() {
        Ok(bytes)
    } else {
        Err("Expected binary pixels".into())
    }
}
fn decode(bytes: &[u8]) -> Result<image::RgbaImage, String> {
    image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map(|i| i.into_rgba8())
        .map_err(|_| "Invalid PNG".into())
}
#[tauri::command]
pub async fn copy_png(
    app: tauri::AppHandle,
    request: Request<'_>,
    state: tauri::State<'_, ClipboardOwner>,
) -> Result<(), String> {
    let pixels = decode(raw(&request)?)?;
    #[cfg(not(target_os = "linux"))]
    let _ = app;
    #[cfg(target_os = "linux")]
    if crate::capture::is_wayland() {
        return tauri::async_runtime::spawn_blocking(move || {
            crate::wayland_clipboard::Selection(&app).write(pixels)
        })
        .await
        .map_err(|_| "Clipboard unavailable")?
        .map_err(|_| "Could not copy image".into());
    }
    let mut owner = state.0.lock().unwrap();
    if owner.is_none() {
        *owner = Some(Clipboard::new().map_err(|_| "Clipboard unavailable")?)
    }
    owner
        .as_mut()
        .unwrap()
        .set_image(ImageData {
            width: pixels.width() as usize,
            height: pixels.height() as usize,
            bytes: Cow::Owned(pixels.into_raw()),
        })
        .map_err(|_| "Could not copy image".into())
}
#[tauri::command]
pub async fn choose_folder() -> Result<Option<String>, String> {
    Ok(rfd::AsyncFileDialog::new()
        .pick_folder()
        .await
        .map(|f| f.path().to_string_lossy().into_owned()))
}
#[tauri::command]
pub async fn save_png(
    request: Request<'_>,
    state: tauri::State<'_, Preferences>,
) -> Result<bool, String> {
    let folder = state.0.lock().unwrap().folder.clone();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let name = format!("Redan-{stamp}.png");
    let path = if folder.is_empty() {
        let Some(file) = rfd::AsyncFileDialog::new()
            .set_file_name(name)
            .add_filter("PNG", &["png"])
            .save_file()
            .await
        else {
            return Ok(false);
        };
        let path = file.path().to_path_buf();
        if !path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("png"))
        {
            return Err("Choose a .png file".into());
        }
        path
    } else {
        PathBuf::from(&folder).join(name)
    };
    let pixels = decode(raw(&request)?)?;
    // Re-encode plain pixels. No text chunks, source file metadata or editor layers.
    let file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .create_new(!folder.is_empty())
        .open(path)
        .map_err(|_| "Could not open destination")?;
    encode(file, &pixels)?;
    Ok(true)
}
fn encode(writer: impl std::io::Write, pixels: &image::RgbaImage) -> Result<(), String> {
    use image::ImageEncoder;
    image::codecs::png::PngEncoder::new(writer)
        .write_image(
            pixels,
            pixels.width(),
            pixels.height(),
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|_| "PNG write failed".into())
}
#[test]
fn png_roundtrip_drops_extra_data() {
    let mut pixels = decode(include_bytes!("../../tests/email.png")).unwrap();
    for (x, y, pixel) in pixels.enumerate_pixels_mut() {
        if (10..460).contains(&x) && (20..100).contains(&y) {
            *pixel = image::Rgba([0, 0, 0, 255]);
        }
    }
    let mut input = vec![];
    encode(&mut input, &pixels).unwrap();
    input.extend(b"untrusted metadata");
    let clipboard = decode(&input).unwrap();
    assert_eq!(clipboard, pixels);
    let mut saved = vec![];
    encode(&mut saved, &clipboard).unwrap();
    assert_eq!(decode(&saved).unwrap(), pixels);
    assert!(!saved.windows(9).any(|v| v == b"untrusted"));
}
