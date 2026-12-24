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
/// Values that OCR splits into several words at this text size are covered end to end.
#[test]
#[ignore = "requires a local OCR engine and English language support"]
fn native_ocr_split_values() {
    let frame = image::load_from_memory(include_bytes!("../../../tests/split.png"))
        .unwrap()
        .into_rgba8();
    let lines = Local.recognize(&frame).unwrap();
    let hits = crate::detector::Detector::new(&Default::default())
        .unwrap()
        .scan(&lines);
    // Where each value starts and ends in the image, one per row.
    for (row, (from, to)) in [(87, 289), (20, 221), (45, 465), (79, 591), (96, 213)]
        .into_iter()
        .enumerate()
    {
        let y = 25 + row as i32 * 30;
        let hits: Vec<_> = hits
            .iter()
            .filter(|h| (h.y..h.y + h.height).contains(&y))
            .collect();
        assert!(
            (from + 2..to - 2).all(|x| hits.iter().any(|h| (h.x..h.x + h.width).contains(&x))),
            "row {row}: {hits:?} {lines:?}"
        );
    }
}
