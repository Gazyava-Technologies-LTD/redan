use crate::{
    detector::{Detector, Settings},
    ocr::{Local, OcrProvider},
};
use arboard::{Clipboard, ImageData};
use image::{Rgba, RgbaImage};
use std::sync::Mutex;
static OWNER: Mutex<Option<Clipboard>> = Mutex::new(None);
trait Images {
    fn read(&mut self) -> Result<RgbaImage, &'static str>;
    fn replace(&mut self, frame: RgbaImage) -> Result<(), &'static str>;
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
    clipboard: &mut (impl Images + ?Sized),
    ocr: &impl OcrProvider,
    settings: &Settings,
) -> Result<usize, &'static str> {
    let original = clipboard.read()?;
    let lines = ocr.recognize(&original).map_err(|_| "ocr")?;
    let detector = Detector::new(settings).map_err(|_| "rules")?;
    let mut hits = detector.codes(&original);
    if hits.is_empty() && lines.iter().flatten().all(|w| w.text.trim().is_empty()) {
        return Err("unreadable");
    }
    hits.extend(detector.scan(&lines));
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

fn with_clipboard<T>(
    f: impl FnOnce(&mut dyn Images) -> Result<T, &'static str>,
) -> Result<T, &'static str> {
    #[cfg(target_os = "linux")]
    if crate::capture::is_wayland() {
        return f(&mut Wayland);
    }
    let mut owner = OWNER.lock().unwrap();
    if owner.is_none() {
        *owner = Some(Clipboard::new().map_err(|_| "failed")?)
    }
    f(owner.as_mut().unwrap())
}
#[cfg(target_os = "linux")]
struct Wayland;
#[cfg(target_os = "linux")]
impl Images for Wayland {
    fn read(&mut self) -> Result<RgbaImage, &'static str> {
        let p = std::process::Command::new("wl-paste")
            .args(["--no-newline", "--type", "image/png"])
            .output()
            .map_err(|_| "wl")?;
        if !p.status.success() {
            return Err("empty");
        }
        crate::output::decode(&p.stdout).map_err(|_| "empty")
    }
    fn replace(&mut self, frame: RgbaImage) -> Result<(), &'static str> {
        use std::process::{Command, Stdio};
        // wl-copy spools stdin. Constrain its staging directory to Linux shared memory.
        if !std::path::Path::new("/dev/shm").is_dir() {
            return Err("wl");
        }
        let mut p = Command::new("wl-copy")
            .env("TMPDIR", "/dev/shm")
            .args(["--type", "image/png"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "wl")?;
        let written = crate::output::encode(p.stdin.take().unwrap(), &frame);
        if !p.wait().is_ok_and(|s| s.success()) || written.is_err() {
            return Err("failed");
        }
        Ok(())
    }
}
pub fn paste() -> Result<RgbaImage, &'static str> {
    with_clipboard(|c| c.read())
}
pub fn copy(im: RgbaImage) -> Result<(), &'static str> {
    with_clipboard(|c| c.replace(im))
}
pub fn sanitize(s: &Settings) -> Result<usize, &'static str> {
    with_clipboard(|c| apply(c, &Local, s))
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
    fn qr_code_without_text() {
        let code = qrcode::QrCode::new("WIFI:T:WPA;S:Home;P:hunter2;;").unwrap();
        let (n, cells) = (code.width() as u32, code.to_colors());
        let image = RgbaImage::from_fn((n + 8) * 4, (n + 8) * 4, |x, y| {
            let (i, j) = ((x / 4).wrapping_sub(4), (y / 4).wrapping_sub(4));
            let dark = i < n && j < n && cells[(j * n + i) as usize] == qrcode::Color::Dark;
            Rgba(if dark { [0, 0, 0, 255] } else { [255; 4] })
        });
        let mut c = sample();
        c.image = image;
        let off = Settings {
            qr: false,
            ..Settings::default()
        };
        assert_eq!(apply(&mut c, &Text(""), &off), Err("unreadable"));
        assert_eq!(c.writes, 0);
        assert_eq!(apply(&mut c, &Text(""), &Settings::default()), Ok(1));
        for (x, y) in (16..16 + n * 4).flat_map(|x| (16..16 + n * 4).map(move |y| (x, y))) {
            assert_eq!(c.image.get_pixel(x, y).0, [0, 0, 0, 255]);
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
