use crate::detector::OcrLine;
use image::RgbaImage;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;
pub struct Local;
pub trait OcrProvider {
    fn recognize(&self, image: &RgbaImage) -> Result<Vec<OcrLine>, String>;
}
#[test]
#[ignore = "requires a local OCR engine and English language support"]
fn native_ocr() {
    let frame = image::load_from_memory(include_bytes!("../../../tests/email.png"))
        .unwrap()
        .into_rgba8();
    let lines = Local.recognize(&frame).unwrap();
    let hits = crate::detector::Detector::new(&Default::default())
        .unwrap()
        .scan(&lines);
    assert!(
        hits.iter().any(|h| h.kind == "EMAIL" && h.width > 100),
        "{lines:?}"
    );
}
