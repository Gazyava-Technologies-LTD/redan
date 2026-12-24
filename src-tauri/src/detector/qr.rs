//! QR code location. A code is masked whether or not it can be read, so nothing is
//! decoded: three corner squares in the right arrangement are enough.
use super::Hit;
use image::RgbaImage;

/// Any code whose light and dark modules differ by more than one step is separated.
const LEVELS: [u8; 6] = [32, 68, 104, 140, 176, 212];
/// Fainter codes than this are hard to scan with a phone.
const CONTRAST: u8 = 24;

/// Brightness as it appears on a white page.
struct Luma {
    pixels: Vec<u8>,
    width: i32,
    height: i32,
}
impl Luma {
    fn new(im: &RgbaImage) -> Self {
        let pixels = im.pixels().map(|p| {
            let [r, g, b, a] = p.0.map(u32::from);
            (((299 * r + 587 * g + 114 * b) / 1000 * a) / 255 + 255 - a) as u8
        });
        Self {
            pixels: pixels.collect(),
            width: im.width() as i32,
            height: im.height() as i32,
        }
    }
    fn dark(&self, x: i32, y: i32, level: u8) -> Option<bool> {
        let inside = x >= 0 && y >= 0 && x < self.width && y < self.height;
        inside.then(|| self.pixels[(y * self.width + x) as usize] < level)
    }
    /// The runs crossing a corner square through a point in its center: where the
    /// middle of the square lies relative to that point, and the square's width.
    fn cross(&self, (x, y): (f32, f32), (dx, dy): (f32, f32), level: u8) -> Option<(f32, i32)> {
        let at = |i: i32| {
            let (x, y) = (x + dx * i as f32, y + dy * i as f32);
            self.dark(x.round() as i32, y.round() as i32, level)
        };
        let color = at(0)?;
        let mut runs = [0; 5];
        let mut ends = [0; 2];
        for (end, sign) in ends.iter_mut().zip([-1, 1]) {
            // The center pixel is counted once, on the way back.
            let mut i = i32::from(sign > 0);
            for ring in 0..3 {
                while at(sign * i) == Some(color ^ (ring == 1)) {
                    runs[(2 + sign * ring) as usize] += 1;
                    i += 1;
                }
            }
            *end = sign * (i - 1);
        }
        corner_square(runs).then(|| ((ends[0] + ends[1]) as f32 / 2., runs.iter().sum()))
    }
}
/// Corner squares read 1:1:3:1:1 along any line through the center.
fn corner_square(runs: [i32; 5]) -> bool {
    let total: i32 = runs.iter().sum();
    let unit = total as f32 / 7.;
    total >= 7
        && runs.iter().zip([1., 1., 3., 1., 1.]).all(|(&run, n)| {
            run > 0 && (run as f32 - n * unit).abs() <= unit * if n > 1. { 1.5 } else { 0.6 }
        })
}

#[derive(Clone, Copy)]
struct Corner {
    x: f32,
    y: f32,
    width: f32,
    dark: bool,
    level: u8,
}
fn corners(luma: &Luma) -> Vec<Corner> {
    let mut found: Vec<Corner> = vec![];
    for level in LEVELS {
        for y in 0..luma.height {
            let row = &luma.pixels[(y * luma.width) as usize..][..luma.width as usize];
            let mut runs = [0; 5];
            let mut start = 0;
            for x in 1..=row.len() {
                let dark = row[x - 1] < level;
                if x < row.len() && (row[x] < level) == dark {
                    continue;
                }
                runs.rotate_left(1);
                runs[4] = (x - start) as i32;
                start = x;
                if !corner_square(runs) {
                    continue;
                }
                let cx = (x as i32 - runs[4] - runs[3] - runs[2] / 2 - 1) as f32;
                let Some((dy, tall)) = luma.cross((cx, y as f32), (0., 1.), level) else {
                    continue;
                };
                let cy = y as f32 + dy;
                let Some((dx, wide)) = luma.cross((cx, cy), (1., 0.), level) else {
                    continue;
                };
                if tall.max(wide) as f32 > tall.min(wide) as f32 * 1.4 + 1. {
                    continue;
                }
                // Compression noise forms patterns too, but only faint ones.
                let gap = x - (runs[4] + runs[3] / 2 + 1) as usize;
                if row[gap].abs_diff(row[cx as usize]) < CONTRAST {
                    continue;
                }
                let c = Corner {
                    x: cx + dx,
                    y: cy,
                    width: (wide + tall) as f32 / 2.,
                    dark,
                    level,
                };
                if !found.iter().any(|f| {
                    f.dark == dark && (f.x - c.x).abs().max((f.y - c.y).abs()) < c.width / 7. + 1.
                }) {
                    found.push(c)
                }
            }
        }
    }
    found
}

struct Code {
    /// The share of cells that match, in the corner squares or on the alternating
    /// lines between them, whichever is lower.
    score: f32,
    corners: [Corner; 3],
    /// Left, top, right and bottom.
    bounds: [f32; 4],
}
impl Code {
    /// The first corner square is the one between the other two.
    fn new(luma: &Luma, [a, b, c]: [Corner; 3]) -> Option<Self> {
        let (u, v) = ((b.x - a.x, b.y - a.y), (c.x - a.x, c.y - a.y));
        let (lu, lv) = (u.0.hypot(u.1), v.0.hypot(v.1));
        // Measured along the sides of the code, a corner square is 7 modules wide
        // however the code is turned.
        let mut widths = vec![];
        for s in [a, b, c] {
            for d in [(u.0 / lu, u.1 / lu), (v.0 / lv, v.1 / lv)] {
                widths.extend(luma.cross((s.x, s.y), d, s.level).map(|c| c.1));
            }
        }
        // Tiny slanted squares are too jagged to measure every time.
        if widths.is_empty() {
            return None;
        }
        let width = widths.iter().sum::<i32>() as f32 / widths.len() as f32;
        let modules = (lu + lv) * 3.5 / width;
        let guess = ((modules - 14.) / 4.).round() as i32;
        // Positions count modules from the center of `a` along both sides.
        let ink = |size: i32, i: i32, j: i32| {
            let (i, j) = (i as f32 / size as f32, j as f32 / size as f32);
            let x = (a.x + u.0 * i + v.0 * j).round() as i32;
            let y = (a.y + u.1 * i + v.1 * j).round() as i32;
            luma.dark(x, y, a.level) == Some(a.dark)
        };
        // Widths in whole pixels only give an approximate size.
        let spread = 1 + guess / 6;
        let (timing, size) = (guess - spread..=guess + spread)
            .filter(|n| (0..40).contains(n))
            .map(|n| {
                let size = 14 + 4 * n;
                let hits: i32 = (5..=size - 5)
                    .map(|i| {
                        i32::from(ink(size, i, 3) == (i % 2 == 1))
                            + i32::from(ink(size, 3, i) == (i % 2 == 1))
                    })
                    .sum();
                (hits as f32 / (2 * (size - 9)) as f32, size)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))?;
        if timing < 0.7 {
            return None;
        }
        let mut hits = 0;
        for (x, y) in [(0, 0), (size, 0), (0, size)] {
            for (i, j) in (-3i32..=3).flat_map(|i| (-3i32..=3).map(move |j| (i, j))) {
                // The outermost cells are missing from rounded squares.
                if i.abs() + j.abs() != 6 {
                    hits += i32::from(ink(size, x + i, y + j) == (i.abs().max(j.abs()) != 2));
                }
            }
        }
        let squares = hits as f32 / 135.;
        if squares < 0.75 {
            return None;
        }
        // Buttons and icons can resemble corner squares, but have no data around them.
        let (mut cells, mut inked, mut changes) = (0, 0, 0);
        for j in -3..=size + 3 {
            for i in -3..=size + 3 {
                if (i < 5 && j < 5) || (i > size - 5 && j < 5) || (i < 5 && j > size - 5) {
                    continue;
                }
                let now = ink(size, i, j);
                cells += 1;
                inked += i32::from(now);
                changes += i32::from(now != ink(size, i - 1, j));
                changes += i32::from(now != ink(size, i, j - 1));
            }
        }
        let share = |n: i32| n as f32 / cells as f32;
        if !(0.2..=0.8).contains(&share(inked)) || share(changes) < 0.3 {
            return None;
        }
        // Corner squares end 3.5 modules past their centers. One more covers soft edges.
        let over = 4.5 / size as f32;
        let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for (i, j) in [(0., 0.), (1., 0.), (0., 1.), (1., 1.)] {
            let (i, j) = (i + (i * 2. - 1.) * over, j + (j * 2. - 1.) * over);
            let x = a.x + u.0 * i + v.0 * j;
            let y = a.y + u.1 * i + v.1 * j;
            bounds = [
                bounds[0].min(x),
                bounds[1].min(y),
                bounds[2].max(x),
                bounds[3].max(y),
            ];
        }
        Some(Self {
            score: timing.min(squares),
            corners: [a, b, c],
            bounds,
        })
    }
    fn covers(&self, c: &Corner) -> bool {
        let [l, t, r, b] = self.bounds;
        c.x > l && c.x < r && c.y > t && c.y < b
    }
}

pub fn find(image: &RgbaImage, bleed: u32) -> Vec<Hit> {
    let luma = Luma::new(image);
    let corners = corners(&luma);
    let mut trios = vec![];
    for (i, a) in corners.iter().enumerate() {
        let near: Vec<_> = corners
            .iter()
            .enumerate()
            .filter(|(j, b)| {
                *j != i && b.dark == a.dark && (b.width - a.width).abs() <= a.width * 0.25 + 1.
            })
            .map(|(_, b)| (b, b.x - a.x, b.y - a.y, (b.x - a.x).hypot(b.y - a.y)))
            .filter(|(.., length)| *length > a.width)
            .collect();
        for (j, (b, ux, uy, lu)) in near.iter().enumerate() {
            for (c, vx, vy, lv) in &near[j + 1..] {
                // Two sides of about the same length that meet at a right angle.
                if (lu - lv).abs() <= lu.max(*lv) * 0.15
                    && (ux * vx + uy * vy).abs() <= lu * lv * 0.17
                {
                    trios.push((lu + lv, [*a, **b, **c]))
                }
            }
        }
    }
    // The data in a dense code is full of near matches. Finding the whole code first
    // saves checking them.
    trios.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut codes: Vec<Code> = vec![];
    for (_, trio) in trios {
        let sure = |c| codes.iter().any(|k| k.score > 0.9 && k.covers(c));
        if !trio.iter().all(sure) {
            codes.extend(Code::new(&luma, trio))
        }
    }
    // Neighboring codes can lend each other corners. Best matches go first, and a
    // later one counts only if it reaches a corner square that is still uncovered.
    codes.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut kept: Vec<Code> = vec![];
    for code in codes {
        if !code
            .corners
            .iter()
            .all(|c| kept.iter().any(|k| k.covers(c)))
        {
            kept.push(code)
        }
    }
    let p = bleed.min(12) as i32;
    kept.iter()
        .map(|code| {
            let [l, t, r, b] = code.bounds;
            let (x, y) = (l.floor() as i32 - p, t.floor() as i32 - p);
            Hit {
                kind: "QR CODE",
                x,
                y,
                width: r.ceil() as i32 + p - x,
                height: b.ceil() as i32 + p - y,
                strict: false,
                fill: None,
            }
        })
        .collect()
}
