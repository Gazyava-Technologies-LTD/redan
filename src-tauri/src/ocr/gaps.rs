//! Finds text that the OCR engine left out. Windows OCR drops whole rows and parts of rows
//! without an error, mostly long ones with symbols in them, and reads most of them when
//! it gets the same pixels again on their own.
use crate::detector::{OcrLine, Word, UNREAD};
use image::GrayImage;

/// Smallest brightness step between neighboring pixels that counts as part of a glyph.
const STEP: u8 = 36;
/// Widest space inside a row, in pixels.
const SPACE: usize = 12;
const TALLEST: usize = 64;
/// Most areas to read again, so that a photo does not hold up the scan.
const MOST: usize = 48;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}
/// Areas shaped like text where OCR returned nothing, widest first.
pub fn find(image: &GrayImage, lines: &[OcrLine]) -> Vec<Area> {
    let (w, h) = (image.width() as usize, image.height() as usize);
    if w < 2 || h == 0 {
        return vec![];
    }
    let mut ink = vec![false; w * h];
    for (row, marks) in image.as_raw().chunks_exact(w).zip(ink.chunks_exact_mut(w)) {
        for (pair, mark) in row.windows(2).zip(marks) {
            *mark = pair[0].abs_diff(pair[1]) >= STEP;
        }
    }
    // Borders of boxes and columns, which would tie rows together.
    for x in 0..w {
        let mut start = 0;
        for y in 0..=h {
            if y < h && ink[y * w + x] {
                continue;
            }
            if y - start > TALLEST {
                (start..y).for_each(|y| ink[y * w + x] = false);
            }
            start = y + 1;
        }
    }
    for word in lines.iter().flatten() {
        let clamp = |v: f32, max: usize| (v.max(0.) as usize).min(max);
        let (left, right) = (clamp(word.x - 3., w), clamp(word.x + word.width + 3., w));
        for y in clamp(word.y - 3., h)..clamp(word.y + word.height + 3., h) {
            ink[y * w + left..y * w + right.max(left)].fill(false);
        }
    }
    // Join ink along each row, then join rows that touch.
    let mut areas: Vec<(usize, usize, usize, usize)> = vec![];
    let mut owner: Vec<usize> = vec![];
    fn root(owner: &mut [usize], mut i: usize) -> usize {
        while owner[i] != i {
            owner[i] = owner[owner[i]];
            i = owner[i];
        }
        i
    }
    let mut above: Vec<(usize, usize, usize)> = vec![];
    for (y, row) in ink.chunks_exact(w).enumerate() {
        let mut runs: Vec<(usize, usize, usize)> = vec![];
        for x in (0..w).filter(|&x| row[x]) {
            match runs.last_mut() {
                Some(run) if x - run.1 <= SPACE => run.1 = x,
                _ => runs.push((x, x, 0)),
            }
        }
        let mut first = 0;
        for run in &mut runs {
            run.2 = areas.len();
            owner.push(run.2);
            areas.push((run.0, y, run.1, y));
            while first < above.len() && above[first].1 < run.0 {
                first += 1;
            }
            for prior in above[first..].iter().take_while(|p| p.0 <= run.1) {
                let (a, b) = (root(&mut owner, prior.2), root(&mut owner, run.2));
                if a != b {
                    let (p, q) = (areas[a], areas[b]);
                    areas[a] = (p.0.min(q.0), p.1.min(q.1), p.2.max(q.2), p.3.max(q.3));
                    owner[b] = a;
                }
            }
        }
        above = runs;
    }
    let mut out: Vec<_> = (0..areas.len())
        .filter(|&i| owner[i] == i)
        .map(|i| areas[i])
        .map(|(l, t, r, b)| Area {
            x: l as u32,
            y: t as u32,
            width: (r - l + 2).min(w - l) as u32,
            height: (b - t + 1) as u32,
        })
        .filter(|a| {
            (6..=TALLEST as u32).contains(&a.height) && a.width >= 24 && a.width >= a.height * 2
        })
        .collect();
    out.sort_by_key(|a| std::cmp::Reverse(a.width));
    out.truncate(MOST);
    out
}
/// Reads each area again with `read`, which gets the area and how much to enlarge it, and
/// adds what it finds to `lines`. An area that stays unreadable is added as [`UNREAD`].
pub fn fill<E>(
    image: &GrayImage,
    lines: &mut Vec<OcrLine>,
    mut read: impl FnMut(Area, u32) -> Result<Vec<OcrLine>, E>,
) -> Result<(), E> {
    // Without any text there is nothing to tell a login from a drawing.
    if lines.iter().all(Vec::is_empty) {
        return Ok(());
    }
    let known: OcrLine = lines.iter().flatten().cloned().collect();
    // The same pixels as a word that was already read, from the edge of the area.
    let repeated = |w: &Word| {
        known.iter().any(|k| {
            let across = (w.x + w.width).min(k.x + k.width) - w.x.max(k.x);
            let down = (w.y + w.height).min(k.y + k.height) - w.y.max(k.y);
            across > w.width * 0.5 && down > 0.
        })
    };
    for area in find(image, lines) {
        let mut best = (0., vec![]);
        for scale in [2, 3, 4] {
            let mut found = read(area, scale)?;
            found
                .iter_mut()
                .for_each(|line| line.retain(|w| !repeated(w)));
            let width: f32 = found.iter().flatten().map(|w| w.width).sum();
            if width > best.0 {
                best = (width, found);
            }
            if best.0 >= area.width as f32 * 0.8 {
                break;
            }
        }
        if best.0 < area.width as f32 * 0.4 {
            best.1 = vec![];
        }
        for line in best.1 {
            insert(lines, line);
        }
    }
    // What is still missing, either whole rows or a part of a row with an address.
    for area in find(image, lines) {
        let count = (area.width as f32 / area.height as f32 * 1.6) as usize;
        let word = vec![Word {
            text: UNREAD.to_string().repeat(count.max(1)),
            x: area.x as f32,
            y: area.y as f32,
            width: area.width as f32,
            height: area.height as f32,
        }];
        let after_address = lines
            .iter()
            .any(|l| l.iter().any(|w| w.text.contains('@')) && beside(l, &word));
        if after_address || area.width >= area.height * 6 {
            insert(lines, word);
        }
    }
    rejoin(lines);
    for line in lines.iter_mut() {
        underscores(image, line);
    }
    Ok(())
}
/// Adds the underscores between words, which Windows OCR reads as spaces.
fn underscores(image: &GrayImage, line: &mut OcrLine) {
    let (w, h) = image.dimensions();
    let mut found = vec![];
    for (i, pair) in line.windows(2).enumerate() {
        let (left, right) = (&pair[0], &pair[1]);
        let start = left.x + left.width;
        let gap = right.x - start;
        if gap < left.height * 0.4 || gap > left.height * 2. || left.x < 0. || left.y < 0. {
            continue;
        }
        // Whether most pixels of a stretch are much darker or lighter than those above.
        let drawn = |from: f32, to: f32, y: u32| {
            let (from, to) = (from as u32, (to as u32).min(w));
            let marked = (from..to).filter(|&x| {
                let [a, b] = [y - 1, y].map(|y| image.get_pixel(x, y)[0]);
                a.abs_diff(b) >= STEP
            });
            to > from && marked.count() as u32 * 10 >= (to - from) * 9
        };
        let middle = (left.y + left.height * 0.6) as u32 + 1;
        let bottom = ((left.y + left.height * 1.4) as u32).min(h);
        let is_underscore = (middle..bottom).any(|y| {
            drawn(start + gap * 0.3, start + gap * 0.7, y)
                // An underlined link continues below its words.
                && !drawn(left.x + left.width * 0.2, left.x + left.width * 0.8, y)
        });
        if is_underscore {
            found.push((
                i + 1,
                Word {
                    text: "_".into(),
                    x: start + gap * 0.1,
                    width: gap * 0.8,
                    ..left.clone()
                },
            ));
        }
    }
    for (i, word) in found.into_iter().rev() {
        line.insert(i, word);
    }
}
fn bounds(line: &[Word]) -> (f32, f32, f32, f32) {
    line.iter().fold(
        (f32::MAX, f32::MAX, f32::MIN, f32::MIN),
        |(l, t, r, b), w| {
            (
                l.min(w.x),
                t.min(w.y),
                r.max(w.x + w.width),
                b.max(w.y + w.height),
            )
        },
    )
}
/// Whether two pieces are next to each other on one row.
fn beside(one: &[Word], other: &[Word]) -> bool {
    if one.is_empty() || other.is_empty() {
        return false;
    }
    let ((l, t, r, b), (l2, t2, r2, b2)) = (bounds(one), bounds(other));
    let (tall, short) = ((b - t).max(b2 - t2), (b - t).min(b2 - t2));
    b.min(b2) - t.max(t2) > short * 0.6 && tall < short * 2.2 && l.max(l2) - r.min(r2) < tall
}
/// Joins rows that the engine returned in pieces.
fn rejoin(lines: &mut Vec<OcrLine>) {
    let mut i = 0;
    while i < lines.len() {
        match (i + 1..lines.len()).find(|&j| beside(&lines[i], &lines[j])) {
            Some(j) => {
                let piece = lines.remove(j);
                lines[i].extend(piece);
                lines[i].sort_by(|a, b| a.x.total_cmp(&b.x));
            }
            None => i += 1,
        }
    }
}
/// Adds words to the row they are on, or as a new line above the next one in the column.
fn insert(lines: &mut Vec<OcrLine>, words: OcrLine) {
    if words.is_empty() {
        return;
    }
    let (l, t, r, b) = bounds(&words);
    let row = lines.iter_mut().find(|line| beside(line, &words));
    if let Some(row) = row {
        row.extend(words);
        row.sort_by(|a, b| a.x.total_cmp(&b.x));
        return;
    }
    let below = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| !line.is_empty())
        .filter_map(|(i, line)| {
            let (l2, t2, r2, _) = bounds(line);
            (t2 >= (t + b) / 2. && l2 < r && r2 > l).then_some((i, t2))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    lines.insert(below.map_or(lines.len(), |(i, _)| i), words);
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Draws bars that have the size and spacing of letters.
    fn draw(image: &mut GrayImage, x: u32, y: u32, letters: u32) {
        for i in 0..letters {
            for dy in 0..11 {
                for dx in 0..3 {
                    image.put_pixel(x + i * 8 + dx, y + dy, image::Luma([20]));
                }
            }
        }
    }
    fn word(text: &str, x: f32, y: f32) -> Word {
        Word {
            text: text.into(),
            x,
            y,
            width: text.len() as f32 * 8.,
            height: 11.,
        }
    }
    fn page() -> GrayImage {
        let mut image = GrayImage::from_pixel(400, 120, image::Luma([240]));
        draw(&mut image, 20, 20, 20);
        draw(&mut image, 20, 42, 30);
        draw(&mut image, 20, 64, 20);
        // A border close to the text.
        (0..120).for_each(|y| image.put_pixel(10, y, image::Luma([20])));
        image
    }
    const READ: &str = "aaaaaaaaaaaaaaaaaaaa";
    #[test]
    fn finds_the_row_that_was_left_out() {
        let lines = vec![vec![word(READ, 20., 20.)], vec![word(READ, 20., 64.)]];
        let found = find(&page(), &lines);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].y, found[0].height), (42, 11));
        assert!(found[0].x.abs_diff(20) < 2 && found[0].width.abs_diff(235) < 4);
        assert_eq!(find(&page(), &[]).len(), 3);
        assert!(find(&GrayImage::new(1, 1), &[]).is_empty());
    }
    #[test]
    fn recovered_text_goes_where_it_belongs() {
        let mut lines = vec![
            vec![word(READ, 20., 20.)],
            vec![word("bbbbbbbbbb", 20., 42.)],
            vec![word(READ, 20., 64.)],
        ];
        let mut tried = vec![];
        fill(&page(), &mut lines, |a, scale| {
            tried.push(scale);
            let text = "c".repeat(a.width as usize / 8);
            Ok::<_, ()>(if scale == 3 {
                vec![vec![word(&text, a.x as f32, a.y as f32)]]
            } else {
                vec![]
            })
        })
        .unwrap();
        assert_eq!(tried, [2, 3]);
        assert_eq!((lines.len(), lines[1].len()), (3, 2));
        assert_eq!(lines[1][0].text, "bbbbbbbbbb");
    }
    #[test]
    fn words_are_not_read_twice() {
        let mut lines = vec![vec![word("bbbbbbbbbb", 20., 42.)]];
        fill(&page(), &mut lines, |a, _| {
            let edge = word("b", 90., a.y as f32);
            let rest = word(&"c".repeat(a.width as usize / 8), a.x as f32, a.y as f32);
            Ok::<_, ()>(vec![vec![edge, rest]])
        })
        .unwrap();
        let row = lines.iter().find(|l| l[0].text == "bbbbbbbbbb").unwrap();
        assert_eq!(row.len(), 2, "{row:?}");
    }
    #[test]
    fn rows_in_pieces_are_joined() {
        let mut lines = vec![
            vec![word("aaaa", 20., 20.)],
            vec![word("bbbb", 20., 42.)],
            vec![word("cccc", 56., 20.)],
            // Another column.
            vec![word("dddd", 120., 20.)],
        ];
        rejoin(&mut lines);
        let texts: Vec<Vec<_>> = lines
            .iter()
            .map(|l| l.iter().map(|w| w.text.as_str()).collect())
            .collect();
        assert_eq!(texts, [vec!["aaaa", "cccc"], vec!["bbbb"], vec!["dddd"]]);
    }
    #[test]
    fn underscores_between_words() {
        let mut image = GrayImage::from_pixel(200, 40, image::Luma([240]));
        let words = || vec![word("orrin", 20., 10.), word("vale", 70., 10.)];
        let texts = |image: &GrayImage| {
            let mut line = words();
            underscores(image, &mut line);
            line.into_iter().map(|w| w.text).collect::<Vec<_>>()
        };
        assert_eq!(texts(&image), ["orrin", "vale"]);
        (60..70).for_each(|x| image.put_pixel(x, 22, image::Luma([20])));
        assert_eq!(texts(&image), ["orrin", "_", "vale"]);
        (20..102).for_each(|x| image.put_pixel(x, 22, image::Luma([20])));
        assert_eq!(texts(&image), ["orrin", "vale"]);
    }
    #[test]
    fn unreadable_rows_are_marked_in_order() {
        let mut lines = vec![vec![word(READ, 20., 20.)], vec![word(READ, 20., 64.)]];
        fill(&page(), &mut lines, |_, _| Ok::<_, ()>(vec![])).unwrap();
        assert_eq!(lines.len(), 3);
        assert!(lines[1][0].text.starts_with(UNREAD));
        // A picture without text has nothing to add.
        let mut none = vec![];
        fill(&page(), &mut none, |_, _| Ok::<_, ()>(vec![])).unwrap();
        assert!(none.is_empty());
    }
}
