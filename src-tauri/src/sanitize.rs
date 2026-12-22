//! One-shot image-in, image-out operation. No clipboard listener or disk staging.
use crate::{
    detector::{Detector, Settings},
    ocr::{Local, OcrProvider},
    output::ClipboardOwner,
    Preferences,
};
use arboard::{Clipboard, ImageData};
use image::{Rgba, RgbaImage};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

trait Images {
    fn read(&mut self) -> Result<RgbaImage, &'static str>;
    fn replace(&mut self, frame: RgbaImage) -> Result<(), &'static str>;
}
#[cfg(target_os = "linux")]
impl Images for crate::wayland_clipboard::Selection<'_> {
    fn read(&mut self) -> Result<RgbaImage, &'static str> {
        crate::wayland_clipboard::Selection::read(self)
    }
    fn replace(&mut self, frame: RgbaImage) -> Result<(), &'static str> {
        self.write(frame)
    }
}
impl Images for Clipboard {
    fn read(&mut self) -> Result<RgbaImage, &'static str> {
        let image = self.get_image().map_err(|_| "empty")?;
        if image.width.saturating_mul(image.height) > 50_000_000 {
            return Err("large");
        }
        RgbaImage::from_raw(
            image.width as u32,
            image.height as u32,
            image.bytes.into_owned(),
        )
        .ok_or("empty")
    }
    fn replace(&mut self, frame: RgbaImage) -> Result<(), &'static str> {
        self.set_image(ImageData {
            width: frame.width() as usize,
            height: frame.height() as usize,
            bytes: frame.into_raw().into(),
        })
        .map_err(|_| "failed")
    }
}

fn apply(
    clipboard: &mut impl Images,
    ocr: &impl OcrProvider,
    settings: &Settings,
) -> Result<usize, &'static str> {
    let original = clipboard.read()?;
    let lines = ocr.recognize(&original).map_err(|_| "ocr")?;
    if lines.iter().flatten().all(|w| w.text.trim().is_empty()) {
        return Err("unreadable");
    }
    let hits = Detector::new(settings).map_err(|_| "rules")?.scan(&lines);
    let mut count = 0;
    let mut output = original.clone();
    for hit in hits.into_iter().filter(|h| !h.strict || settings.strict) {
        let right = (hit.x + hit.width).clamp(0, output.width() as i32);
        let bottom = (hit.y + hit.height).clamp(0, output.height() as i32);
        if hit.x.max(0) >= right || hit.y.max(0) >= bottom {
            return Err("ocr");
        }
        for y in hit.y.max(0)..bottom {
            for x in hit.x.max(0)..right {
                output.put_pixel(x as u32, y as u32, Rgba([0, 0, 0, 255]));
            }
        }
        count += 1;
    }
    if count > 0 {
        // Other applications may have changed the clipboard while OCR was running.
        if clipboard.read().as_ref() != Ok(&original) {
            return Err("changed");
        }
        clipboard.replace(output)?;
    }
    Ok(count)
}
static BUSY: AtomicBool = AtomicBool::new(false);
fn run(app: &AppHandle) -> Result<usize, &'static str> {
    let settings = app.state::<Preferences>().0.lock().unwrap().clone();
    #[cfg(target_os = "linux")]
    if crate::capture::is_wayland() {
        return apply(
            &mut crate::wayland_clipboard::Selection(app),
            &Local,
            &settings,
        );
    }
    let owner = app.state::<ClipboardOwner>();
    let mut slot = owner.0.lock().unwrap();
    if slot.is_none() {
        *slot = Some(Clipboard::new().map_err(|_| "failed")?)
    }
    apply(slot.as_mut().unwrap(), &Local, &settings)
}

pub fn start(app: AppHandle) {
    if BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    tauri::async_runtime::spawn_blocking(move || {
        let code = match run(&app) {
            Ok(count) => count.to_string(),
            Err(code) => code.to_owned(),
        };
        BUSY.store(false, Ordering::Release);
        if app
            .get_webview_window("main")
            .is_some_and(|w| w.is_focused().unwrap_or(false))
        {
            let _ = app.emit_to("main", "sanitize-result", code);
            return;
        }
        // Only a status code or mask count leaves the native command.
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let url = WebviewUrl::App(format!("index.html?notice={code}").into());
        if let Ok(notice) = WebviewWindowBuilder::new(&app, format!("notice-{id}"), url)
            .title("Redan Clipboard")
            .decorations(false)
            .resizable(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .focusable(false)
            .focused(false)
            .incognito(true)
            .inner_size(410., 56.)
            .center()
            .build()
        {
            std::thread::sleep(std::time::Duration::from_secs(3));
            let _ = notice.destroy();
        }
    });
}
#[tauri::command]
pub fn sanitize(app: AppHandle) {
    start(app)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detector::{OcrLine, Word};
    struct TestClipboard {
        image: RgbaImage,
        reads: u8,
        writes: u8,
        change: bool,
    }
    impl Images for TestClipboard {
        fn read(&mut self) -> Result<RgbaImage, &'static str> {
            self.reads += 1;
            if self.change && self.reads == 2 {
                self.image.put_pixel(1, 1, Rgba([0, 0, 0, 0]))
            }
            Ok(self.image.clone())
        }
        fn replace(&mut self, img: RgbaImage) -> Result<(), &'static str> {
            self.writes += 1;
            self.image = img;
            Ok(())
        }
    }
    struct Text(&'static str);
    impl OcrProvider for Text {
        fn recognize(&self, _: &RgbaImage) -> Result<Vec<OcrLine>, String> {
            if self.0 == "error" {
                return Err("failed".into());
            }
            Ok(vec![vec![Word {
                x: 0.,
                y: 2.,
                width: 20.,
                height: 8.,
                text: self.0.into(),
            }]])
        }
    }
    fn sample() -> TestClipboard {
        TestClipboard {
            image: RgbaImage::from_pixel(40, 24, Rgba([243, 141, 10, 200])),
            reads: 0,
            writes: 0,
            change: false,
        }
    }
    #[test]
    fn one_shot() {
        let mut c = sample();
        assert_eq!(
            apply(&mut c, &Text("sk-ant-testabc"), &Settings::default()),
            Ok(1)
        );
        assert_eq!(c.writes, 1);
        assert_eq!(c.image.dimensions(), (40, 24));
        assert_eq!(c.image.get_pixel(22, 12).0, [0, 0, 0, 255]);
        assert_eq!(c.image.get_pixel(23, 12).0, [243, 141, 10, 200]);
    }
    #[test]
    fn strict_preference() {
        let token = Text("0aQ3tFn9sYx4u7x+d/eAfB2K");
        let mut c = sample();
        assert_eq!(apply(&mut c, &token, &Settings::default()), Ok(0));
        assert_eq!(c.writes, 0);
        let strict = Settings {
            strict: true,
            ..Settings::default()
        };
        assert_eq!(apply(&mut c, &token, &strict), Ok(1));
        assert_eq!(c.writes, 1);
    }
    #[test]
    fn no_overwrite() {
        for t in ["error", "", "ordinary text", "sk-ant-testabc"] {
            let mut c = sample();
            c.change = true;
            let result = apply(&mut c, &Text(t), &Settings::default());
            assert_eq!(c.writes, 0);
            if t.starts_with("sk-") {
                assert_eq!(result, Err("changed"))
            }
        }
    }
    #[test]
    #[ignore = "requires installed OCR"]
    fn real_ocr_in_memory() {
        let mut c = sample();
        c.image = image::load_from_memory(include_bytes!("../../tests/email.png"))
            .unwrap()
            .into_rgba8();
        let original = c.image.clone();
        assert_eq!(apply(&mut c, &Local, &Settings::default()), Ok(1));
        for (x, y, pixel) in original.enumerate_pixels() {
            if pixel[0] < 180 {
                assert_eq!(c.image.get_pixel(x, y).0, [0, 0, 0, 255])
            }
        }
    }
}
