//! Draws placeholder text over a mask. Colors come from around the mask, never from under it.
use super::pixels::{color, fill, Rect};
use crate::detector::{Fill, PITCH};
use ab_glyph::{point, Font, FontRef, PxScale};
use image::{Rgba, RgbaImage};
use std::{collections::HashMap, sync::LazyLock};

// Printable ASCII from JetBrains Mono 2.304. See fonts/OFL.txt.
static FONT: LazyLock<FontRef> = LazyLock::new(|| {
    FontRef::try_from_slice(include_bytes!("fonts/JetBrainsMono-ASCII.ttf")).unwrap()
});
/// Ascender and descender of the letters in FONT, as a share of the font size.
const UP: f32 = 0.74;
const DOWN: f32 = 0.18;

/// The most common color just outside `r`, ignoring pixels under any mask in `masks`.
pub fn backdrop(im: &RgbaImage, r: Rect, masks: &[Rect]) -> Rgba<u8> {
    let around = Rect::new(r.x - 2, r.y - 2, r.w + 4, r.h + 4).clip(Rect::full(im));
    let mut seen: HashMap<[u8; 3], ([u32; 3], u32)> = HashMap::new();
    let mut add = |x: i32, y: i32| {
        if masks.iter().any(|m| m.contains((x, y))) {
            return;
        }
        let p = im.get_pixel(x as u32, y as u32).0;
        let (sum, n) = seen.entry([p[0] >> 4, p[1] >> 4, p[2] >> 4]).or_default();
        for i in 0..3 {
            sum[i] += p[i] as u32
        }
        *n += 1;
    };
    for y in around.y..around.bottom() {
        if y < r.y || y >= r.bottom() {
            (around.x..around.right()).for_each(|x| add(x, y));
        } else {
            (around.x..r.x.min(around.right())).for_each(|x| add(x, y));
            (r.right().max(around.x)..around.right()).for_each(|x| add(x, y));
        }
    }
    // Break ties by color. HashMap order changes between runs.
    seen.iter()
        .max_by_key(|(k, (_, n))| (*n, **k))
        .map_or(color(0), |(_, (sum, n))| {
            let [r, g, b] = sum.map(|v| (v / n) as u8);
            Rgba([r, g, b, 255])
        })
}
pub fn draw(im: &mut RgbaImage, r: Rect, f: &Fill, bg: Rgba<u8>) {
    fill(im, r, bg);
    let light = bg[0] as u32 * 299 + bg[1] as u32 * 587 + bg[2] as u32 * 114 > 140_000;
    let ink = color(if light { 0x20242c } else { 0xe6e8ee });
    let area = r.clip(Rect::full(im));
    let (w, h) = (r.w as f32, r.h as f32);
    // The mask may have been resized since the scan. Shrink to stay inside it.
    let inset = f.x.min(w / 8.);
    let em =
        f.em.min((w - inset * 2.) / (PITCH * f.text.len().max(1) as f32))
            .min(h / (UP + DOWN));
    let base = f.baseline.min(h - DOWN * em).max(UP * em);
    let units = FONT.units_per_em().unwrap_or(1000.);
    let scale = PxScale::from(em * FONT.height_unscaled() / units);
    for (i, ch) in f.text.chars().enumerate() {
        let at = point(
            r.x as f32 + inset + i as f32 * PITCH * em,
            r.y as f32 + base,
        );
        let glyph = FONT.glyph_id(ch).with_scale_and_position(scale, at);
        let Some(outline) = FONT.outline_glyph(glyph) else {
            continue;
        };
        let min = outline.px_bounds().min;
        outline.draw(|x, y, c| {
            let p = (min.x as i32 + x as i32, min.y as i32 + y as i32);
            if area.contains(p) {
                let px = im.get_pixel_mut(p.0 as u32, p.1 as u32);
                let c = c.clamp(0., 1.);
                for k in 0..3 {
                    px[k] = (px[k] as f32 * (1. - c) + ink[k] as f32 * c).round() as u8
                }
            }
        });
    }
}

#[test]
fn placeholders_fit_the_mask_and_match_the_background() {
    let bg = color(0x1c1d26);
    let mut im = RgbaImage::from_pixel(300, 60, bg);
    let r = Rect::new(20, 10, 200, 30);
    fill(&mut im, r, color(0xff0000));
    let other = Rect::new(20, 40, 200, 10);
    fill(&mut im, other, color(0x00ff00));
    // Pixels under any mask must not influence the result.
    assert_eq!(backdrop(&im, r, &[r, other]), bg);
    let before = im.clone();
    let f = Fill {
        text: "user@example.com".into(),
        em: 90.,
        x: 3.,
        baseline: 80.,
    };
    draw(&mut im, r, &f, bg);
    let inked = |x: i32, y: i32| *im.get_pixel(x as u32, y as u32) != bg;
    for (x, y, p) in im.enumerate_pixels() {
        let at = (x as i32, y as i32);
        if r.contains(at) {
            assert_ne!(p.0, [255, 0, 0, 255]);
        } else {
            assert_eq!(p, before.get_pixel(x, y));
        }
    }
    assert!((r.x..r.right()).any(|x| (r.y..r.bottom()).any(|y| inked(x, y))));
    // The text was shrunk to fit, so nothing touches the mask's edges.
    assert!((r.y..r.bottom()).all(|y| !inked(r.x, y) && !inked(r.right() - 1, y)));
}
