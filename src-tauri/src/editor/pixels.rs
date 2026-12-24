use super::replace;
use crate::detector::{Fill, Hit, Settings};
use font8x8::{UnicodeFonts, BASIC_FONTS};
use image::{Rgba, RgbaImage};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
pub type Pt = (i32, i32);
impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub fn full(im: &RgbaImage) -> Self {
        Self::new(0, 0, im.width() as i32, im.height() as i32)
    }
    pub fn between(a: Pt, b: Pt) -> Self {
        Self::new(
            a.0.min(b.0),
            a.1.min(b.1),
            (a.0 - b.0).abs(),
            (a.1 - b.1).abs(),
        )
    }
    pub fn right(self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(self) -> i32 {
        self.y + self.h
    }
    pub fn contains(self, p: Pt) -> bool {
        p.0 >= self.x && p.1 >= self.y && p.0 < self.right() && p.1 < self.bottom()
    }
    pub fn clip(self, r: Self) -> Self {
        let (x, y) = (self.x.max(r.x), self.y.max(r.y));
        Self::new(
            x,
            y,
            (self.right().min(r.right()) - x).max(0),
            (self.bottom().min(r.bottom()) - y).max(0),
        )
    }
    /// The parts of this rectangle outside `r`, as up to four bands.
    fn minus(self, r: Self) -> impl Iterator<Item = Self> {
        let c = r.clip(self);
        let bands = if c.w == 0 || c.h == 0 {
            [self, Self::default(), Self::default(), Self::default()]
        } else {
            [
                Self::new(self.x, self.y, self.w, c.y - self.y),
                Self::new(self.x, c.bottom(), self.w, self.bottom() - c.bottom()),
                Self::new(self.x, c.y, c.x - self.x, c.h),
                Self::new(c.right(), c.y, self.right() - c.right(), c.h),
            ]
        };
        bands.into_iter().filter(|b| b.w > 0 && b.h > 0)
    }
    pub fn moved(self, d: Pt) -> Self {
        Self::new(self.x + d.0, self.y + d.1, self.w, self.h)
    }
    pub fn corners(self) -> [Pt; 4] {
        [
            (self.x, self.y),
            (self.right(), self.y),
            (self.x, self.bottom()),
            (self.right(), self.bottom()),
        ]
    }
    pub fn clamp(self, p: Pt) -> Pt {
        (
            p.0.clamp(self.x, self.right()),
            p.1.clamp(self.y, self.bottom()),
        )
    }
}
#[derive(Clone)]
pub struct Mask {
    pub r: Rect,
    pub kind: &'static str,
    pub enabled: bool,
    pub strict: bool,
    pub fill: Option<Fill>,
}
impl Mask {
    /// Masks the person added, by drawing or by searching, rather than the detector.
    pub fn added(&self) -> bool {
        matches!(self.kind, "MANUAL" | "MATCH")
    }
}
impl From<Hit> for Mask {
    fn from(h: Hit) -> Self {
        Self {
            r: Rect::new(h.x, h.y, h.width, h.height),
            kind: h.kind,
            enabled: true,
            strict: h.strict,
            fill: h.fill,
        }
    }
}
#[derive(Clone)]
pub struct Stroke {
    pub a: Pt,
    pub b: Pt,
    pub arrow: bool,
    pub color: u32,
}
#[derive(Clone)]
pub struct Edits {
    pub crop: Rect,
    pub masks: Vec<Mask>,
    pub lines: Vec<Stroke>,
    /// What the last scan masked, before any mask was moved, resized or revealed.
    pub found: Vec<Mask>,
}
impl Edits {
    pub fn new(im: &RgbaImage, hits: Vec<Hit>) -> Self {
        let found: Vec<_> = hits.into_iter().map(Mask::from).collect();
        Self {
            crop: Rect::full(im),
            masks: found.clone(),
            lines: vec![],
            found,
        }
    }
    /// Replaces the automatic masks with new scan results.
    pub fn redetect(&mut self, hits: Vec<Hit>) {
        self.found = hits.into_iter().map(Mask::from).collect();
        self.masks.retain(Mask::added);
        self.masks.extend(self.found.iter().cloned());
    }
    /// Kinds of the detected secrets that the export would show, in whole or in part.
    pub fn uncovered(&self, s: &Settings) -> Vec<&'static str> {
        self.found
            .iter()
            .filter(|hit| (!hit.strict || s.strict) && !self.covers(hit.r, s))
            .map(|hit| hit.kind)
            .collect()
    }
    /// Whether enabled masks, alone or together, hide all of `r` that is inside the crop.
    pub fn covers(&self, r: Rect, s: &Settings) -> bool {
        let mut bare = vec![r.clip(self.crop)];
        bare.retain(|r| r.w > 0 && r.h > 0);
        // Any mask counts as cover, so a manual one can stand in for the original.
        for m in &self.masks {
            if m.enabled && (!m.strict || s.strict) {
                bare = bare.into_iter().flat_map(|b| b.minus(m.r)).collect();
            }
        }
        bare.is_empty()
    }
    pub fn visible(&self, i: usize, s: &Settings) -> bool {
        let m = &self.masks[i];
        let r = m.r.clip(self.crop);
        r.w > 0 && r.h > 0 && (!m.strict || s.strict)
    }
}

pub const BACKS: [(&str, u32, u32); 15] = [
    ("Iris", 0x7262fa, 0xffb8d2),
    ("Ocean", 0x0758d6, 0x95f0fe),
    ("Lagoon", 0x0b797e, 0xaff2c8),
    ("Sunset", 0xed5366, 0xffdb93),
    ("Petal", 0xa754ed, 0xffccd4),
    ("Dusk", 0x242250, 0x8c9afa),
    ("Clear", 0, 0),
    ("Snow", 0xffffff, 0xffffff),
    ("Mist", 0xc1c9df, 0xe3e9f5),
    ("Slate", 0x72809a, 0x72809a),
    ("Ink", 0x282a39, 0x282a39),
    ("Black", 0x090a0f, 0x090a0f),
    ("Gruvbox", 0x282828, 0xfabd2f),
    ("Mocha", 0x313244, 0xf5c2e7),
    ("Nord", 0x2e3440, 0x88c0d0),
];
pub fn color(v: u32) -> Rgba<u8> {
    Rgba([(v >> 16) as u8, (v >> 8) as u8, v as u8, 255])
}
pub fn padding(s: &Settings) -> i32 {
    if s.frame {
        s.pad.min(240) as i32
    } else {
        0
    }
}
pub fn fill(im: &mut RgbaImage, r: Rect, c: Rgba<u8>) {
    let r = r.clip(Rect::full(im));
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            im.put_pixel(x as u32, y as u32, c)
        }
    }
}
fn mask(im: &mut RgbaImage, rect: Rect, name: &str, s: &Settings) {
    let r = rect.clip(Rect::full(im));
    if r.w == 0 || r.h == 0 {
        return;
    }
    match s.style.as_str() {
        "Mosaic" => {
            let k = (rect.h / 3).clamp(4, 36);
            for y in r.y..r.bottom() {
                for x in r.x..r.right() {
                    let n = (((x / k) as u32).wrapping_mul(2654435761)
                        ^ ((y / k) as u32).wrapping_mul(1597334677))
                        >> 25;
                    let b = n as u8 + 24;
                    im.put_pixel(x as u32, y as u32, Rgba([b, b, b + 8, 255]));
                }
            }
        }
        "Pill" => {
            fill(im, r, color(0x343545));
            let scale = (r.h / 12).min(r.w / (name.len() as i32 * 8 + 2)).min(5);
            if s.labels && scale > 0 {
                let mut x = r.x + (r.w - 8 * scale * name.len() as i32) / 2;
                let y = r.y + (r.h - 8 * scale) / 2;
                for ch in name.chars() {
                    if let Some(rows) = BASIC_FONTS.get(ch) {
                        for (j, row) in rows.iter().enumerate() {
                            for i in 0..8 {
                                if row & (1 << i) != 0 {
                                    fill(
                                        im,
                                        Rect::new(
                                            x + i * scale,
                                            y + j as i32 * scale,
                                            scale,
                                            scale,
                                        ),
                                        color(0xf3f4fc),
                                    );
                                }
                            }
                        }
                    }
                    x += scale * 8;
                }
            }
        }
        _ => fill(im, r, color(0)),
    }
}
fn line(im: &mut RgbaImage, a: Pt, b: Pt, k: i32, c: Rgba<u8>) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let n = dx.abs().max(dy.abs()).max(1);
    for i in 0..=n {
        let z = i as f64 / n as f64;
        fill(
            im,
            Rect::new(
                a.0 + (z * dx as f64).round() as i32 - k / 2,
                a.1 + (z * dy as f64).round() as i32 - k / 2,
                k,
                k,
            ),
            c,
        );
    }
}
pub fn render(im: &RgbaImage, e: &Edits, s: &Settings) -> RgbaImage {
    let r = e.crop;
    let mut out =
        image::imageops::crop_imm(im, r.x as u32, r.y as u32, r.w as u32, r.h as u32).to_image();
    let shown = || {
        e.masks
            .iter()
            .filter(|m| m.enabled && (!m.strict || s.strict))
            .map(|m| (m.r.moved((-r.x, -r.y)), m))
    };
    // Placeholders go on last. Masks without one, such as manual ones, stay black.
    let mut texts = vec![];
    if s.style == "Replace" {
        let rects: Vec<_> = shown().map(|(at, _)| at).collect();
        texts.extend(shown().filter_map(|(at, m)| {
            let f = m.fill.as_ref()?;
            Some((at, f, replace::backdrop(&out, at, &rects)))
        }));
    }
    for (at, m) in shown() {
        mask(&mut out, at, m.kind, s)
    }
    for (at, f, bg) in texts {
        replace::draw(&mut out, at, f, bg)
    }
    let k = (r.w.max(r.h) / 220).clamp(2, 20);
    for l in &e.lines {
        let a = (l.a.0 - r.x, l.a.1 - r.y);
        let b = (l.b.0 - r.x, l.b.1 - r.y);
        let c = color(l.color);
        if l.arrow {
            line(&mut out, a, b, k, c);
            let angle = ((a.1 - b.1) as f32).atan2((a.0 - b.0) as f32);
            for z in [-0.53, 0.53] {
                let t = angle + z;
                line(
                    &mut out,
                    b,
                    (
                        b.0 + (t.cos() * k as f32 * 4.) as i32,
                        b.1 + (t.sin() * k as f32 * 4.) as i32,
                    ),
                    k,
                    c,
                )
            }
        } else {
            for pt in [(a.0, b.1), (b.0, a.1)] {
                line(&mut out, a, pt, k, c);
                line(&mut out, b, pt, k, c)
            }
        }
    }
    if !s.frame {
        return out;
    }
    let p = padding(s);
    let rad = (s.radius.min(80) as i32).min(r.w / 2).min(r.h / 2);
    let (w, h) = ((r.w + p * 2) as u32, (r.h + p * 2) as u32);
    let (_, lo, hi) = BACKS.get(s.bg as usize).unwrap_or(&BACKS[8]);
    let (lo, hi) = (color(*lo), color(*hi));
    RgbaImage::from_fn(w, h, |x, y| {
        let (u, v) = (x as i32 - p, y as i32 - p);
        let dist = |i: i32, len: i32| (rad - i - 1).max(i - (len - rad)).max(0);
        let dx = dist(u, r.w);
        let dy = dist(v, r.h);
        if u >= 0 && v >= 0 && u < r.w && v < r.h && dx * dx + dy * dy <= rad * rad {
            return *out.get_pixel(u as u32, v as u32);
        }
        let t = (x as f32 / w as f32 + 1. - y as f32 / h as f32) / 2.;
        let dy = dist(v - p / 6, r.h);
        let d = (((dx * dx + dy * dy) as f32).sqrt() - rad as f32).max(0.);
        let alpha = s.shadow.min(100) as f32 / 110.
            * (1. - d / (p.max(1) as f32 * 0.8)).clamp(0., 1.).powi(2);
        if s.bg == 6 {
            return Rgba([0, 0, 0, (255. * alpha) as u8]);
        }
        let mut c = lo;
        for i in 0..3 {
            c[i] = ((lo[i] as f32 * (1. - t) + hi[i] as f32 * t) * (1. - alpha)) as u8
        }
        c
    })
}

#[test]
fn pixels_are_overwritten_before_compositing() {
    let mut s = Settings {
        frame: true,
        pad: 16,
        ..Settings::default()
    };
    let a = RgbaImage::from_pixel(216, 97, color(0xff0000));
    let mut b = a.clone();
    let mut e = Edits::new(&a, vec![]);
    let r = Rect::new(18, 10, 173, 47);
    fill(&mut b, r, color(0x12ff00));
    e.masks.push(Mask {
        r,
        kind: "API KEY",
        enabled: true,
        strict: false,
        fill: Some(Fill {
            text: "sk-EXAMPLE".into(),
            em: 24.,
            x: 3.,
            baseline: 30.,
        }),
    });
    e.crop = Rect::new(21, 11, 172, 57);
    for style in ["Blackout", "Pill", "Mosaic", "Replace"] {
        s.style = style.into();
        let result = render(&a, &e, &s);
        assert_eq!(result.dimensions(), (204, 89));
        assert_eq!(result, render(&b, &e, &s));
    }
    s.frame = false;
    e.masks[0].enabled = false;
    assert_ne!(render(&a, &e, &s), render(&b, &e, &s));
}
