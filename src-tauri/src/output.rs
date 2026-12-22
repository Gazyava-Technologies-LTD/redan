use std::path::PathBuf;
pub fn decode(bytes: &[u8]) -> Result<image::RgbaImage, String> {
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| "Unreadable image")?;
    if !matches!(
        reader.format(),
        Some(image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::WebP)
    ) {
        return Err("Choose a PNG, JPEG or WebP image".into());
    }
    let (w, h) = reader.into_dimensions().map_err(|_| "Unreadable image")?;
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 50_000_000 {
        return Err("Image exceeds 50 megapixels".into());
    }
    image::load_from_memory(bytes)
        .map(|p| p.into_rgba8())
        .map_err(|_| "Unreadable image".into())
}
pub fn save(pixels: image::RgbaImage, folder: String) -> Result<bool, String> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let name = format!("Redan-{stamp}.png");
    let path = if folder.is_empty() {
        let Some(file) = rfd::FileDialog::new()
            .set_file_name(name)
            .add_filter("PNG", &["png"])
            .save_file()
        else {
            return Ok(false);
        };
        let path = file;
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
pub fn encode(writer: impl std::io::Write, pixels: &image::RgbaImage) -> Result<(), String> {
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
