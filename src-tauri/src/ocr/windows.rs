use super::*;
use crate::detector::Word;
use ::windows::{
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};

fn read(image: &RgbaImage) -> ::windows::core::Result<Vec<OcrLine>> {
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
    let max = OcrEngine::MaxImageDimension()?;
    let (w, h) = image.dimensions();
    let mut gray = image::imageops::grayscale(image);
    // Magnify small snippets for the recognizer only. Transform every word
    // back to original image coordinates with the actual per-axis ratios.
    let scale = (max as f64 / w.max(h) as f64).min(if w.max(h) <= 1200 { 2.0 } else { 1.0 });
    if scale != 1. {
        gray = image::imageops::resize(
            &gray,
            ((w as f64 * scale) as u32).max(1),
            ((h as f64 * scale) as u32).max(1),
            image::imageops::FilterType::Triangle,
        );
    }
    let (sx, sy) = (
        w as f32 / gray.width() as f32,
        h as f32 / gray.height() as f32,
    );
    let writer = DataWriter::new()?;
    writer.WriteBytes(&gray)?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &writer.DetachBuffer()?,
        BitmapPixelFormat::Gray8,
        gray.width() as i32,
        gray.height() as i32,
    )?;
    let result = engine.RecognizeAsync(&bitmap)?.join()?;
    let mut lines = Vec::new();
    for line in result.Lines()? {
        let mut words = vec![];
        for item in line.Words()? {
            let rect = item.BoundingRect()?;
            words.push(Word {
                text: item.Text()?.to_string(),
                x: rect.X * sx,
                y: rect.Y * sy,
                width: rect.Width * sx,
                height: rect.Height * sy,
            })
        }
        lines.push(words);
    }
    Ok(lines)
}
impl OcrProvider for Local {
    fn recognize(&self, image: &RgbaImage) -> Result<Vec<OcrLine>, String> {
        // Balance the WinRT apartment on the same blocking worker thread.
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }
            .map_err(|_| "Cannot initialize Windows OCR")?;
        let result = read(image);
        unsafe { RoUninitialize() };
        result.map_err(|_| "Windows OCR failed. Check installed OCR language packs.".into())
    }
}
