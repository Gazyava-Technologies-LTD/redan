use super::*;
use crate::detector::Word;
use ::windows::{
    core::{Error, Result},
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};
use image::GrayImage;

/// Reads one image, enlarged `scale` times, and returns words in its own coordinates.
fn read(engine: &OcrEngine, image: &GrayImage, scale: f64) -> Result<Vec<OcrLine>> {
    let (w, h) = image.dimensions();
    let scaled;
    let mut pixels = image;
    if scale != 1. {
        scaled = image::imageops::resize(
            image,
            ((w as f64 * scale) as u32).max(1),
            ((h as f64 * scale) as u32).max(1),
            image::imageops::FilterType::Triangle,
        );
        pixels = &scaled;
    }
    let (sx, sy) = (
        w as f32 / pixels.width() as f32,
        h as f32 / pixels.height() as f32,
    );
    let writer = DataWriter::new()?;
    writer.WriteBytes(pixels)?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &writer.DetachBuffer()?,
        BitmapPixelFormat::Gray8,
        pixels.width() as i32,
        pixels.height() as i32,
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
fn read_all(image: &RgbaImage) -> Result<Vec<OcrLine>> {
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
    let max = OcrEngine::MaxImageDimension()? as f64;
    let gray = image::imageops::grayscale(image);
    let (w, h) = gray.dimensions();
    // The engine leaves out less at twice the size of screen text. Larger captures are slow,
    // and usually have larger text.
    let small = w as u64 * h as u64 <= 2560 * 1440;
    let scale = (max / w.max(h) as f64).min(if small { 2. } else { 1. });
    let mut lines = read(&engine, &gray, scale)?;
    gaps::fill(&gray, &mut lines, |area, scale| {
        // The engine needs some room around the text, and at least 40 pixels each way.
        const ROOM: u32 = 5;
        let (x, y) = (area.x.saturating_sub(ROOM), area.y.saturating_sub(ROOM));
        let right = (area.x + area.width + ROOM).min(w);
        let bottom = (area.y + area.height + ROOM).min(h);
        let part = image::imageops::crop_imm(&gray, x, y, right - x, bottom - y).to_image();
        let mut framed = GrayImage::from_pixel(
            part.width() + 2 * ROOM,
            part.height() + 2 * ROOM,
            *part.get_pixel(0, 0),
        );
        image::imageops::replace(&mut framed, &part, ROOM as i64, ROOM as i64);
        let scale = (max / framed.width() as f64).min(scale as f64);
        let mut lines = read(&engine, &framed, scale)?;
        for word in lines.iter_mut().flatten() {
            word.x += x as f32 - ROOM as f32;
            word.y += y as f32 - ROOM as f32;
        }
        Ok::<_, Error>(lines)
    })?;
    Ok(lines)
}
impl OcrProvider for Local {
    fn recognize(&self, image: &RgbaImage) -> std::result::Result<Vec<OcrLine>, String> {
        // Balance the WinRT apartment on the same blocking worker thread.
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }
            .map_err(|_| "Cannot initialize Windows OCR")?;
        let result = read_all(image);
        unsafe { RoUninitialize() };
        result.map_err(|_| "Windows OCR failed. Check installed OCR language packs.".into())
    }
}
