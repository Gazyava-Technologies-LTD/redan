//! Offset-based matching. Hits carry only geometry, category names and fictional placeholders,
//! never the matched text.
mod login;
mod placeholder;
mod profiles;
mod qr;
mod rules;
#[cfg(test)]
mod tests;
use image::RgbaImage;
pub use login::UNREAD;
pub use placeholder::Fill;
pub use profiles::{Custom, Profile, Rules};
use regex::{Regex, RegexBuilder};
use rules::numeric;
use serde::{Deserialize, Serialize};
use std::ops::Range;

#[derive(Clone, Debug, Deserialize)]
pub struct Word {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
pub type OcrLine = Vec<Word>;
/// Width of a character in the placeholder font, and in most monospaced fonts, per font size.
pub const PITCH: f32 = 0.6;

#[derive(Deserialize, Serialize, Clone, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub email: bool,
    pub ipv4: bool,
    pub ipv6: bool,
    pub cards: bool,
    pub qr: bool,
    pub paths: bool,
    pub identifiers: bool,
    pub literals: String,
    pub patterns: String,
    pub bleed: u32,
    pub shortcut: String,
    pub style: String,
    pub folder: String,
    pub theme: String,
    pub shortcut_enabled: bool,
    pub sanitize_shortcut: String,
    pub sanitize_enabled: bool,
    pub strict: bool,
    pub frame: bool,
    pub frame_configured: bool,
    pub pad: u32,
    pub radius: u32,
    pub shadow: u32,
    pub bg: u32,
    pub labels: bool,
    pub stroke: String,
    pub profile: Profile,
    pub custom: Vec<Custom>,
    /// Look for a new version once a day. Off by default, so Redan stays offline.
    pub check_updates: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            email: true,
            ipv4: true,
            ipv6: true,
            cards: true,
            qr: true,
            paths: true,
            identifiers: false,
            literals: String::new(),
            patterns: String::new(),
            bleed: 3,
            shortcut: "CommandOrControl+Shift+S".into(),
            style: "Blackout".into(),
            folder: String::new(),
            theme: "Carbon".into(),
            shortcut_enabled: true,
            sanitize_shortcut: "CommandOrControl+Alt+Shift+V".into(),
            sanitize_enabled: true,
            strict: false,
            frame: false,
            frame_configured: false,
            pad: 120,
            radius: 26,
            shadow: 58,
            bg: 8,
            labels: true,
            stroke: "#ff565e".into(),
            profile: Profile::Personal,
            custom: vec![],
            check_updates: false,
        }
    }
}
#[derive(Debug, Serialize)]
pub struct Hit {
    pub kind: &'static str,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub strict: bool,
    /// What the Replace style draws. Never holds any of the original text.
    pub fill: Option<Fill>,
}
type Span = (Range<usize>, &'static str);
type Offsets<'a> = Vec<(Range<usize>, &'a Word)>;
/// Narrowest gap that is always a space, in average character widths. OCR also splits
/// one value into words at gaps up to this wide, mostly next to punctuation.
const SPACE: f32 = 1.05;
/// Average character width of a line.
fn pitch(words: &[Word]) -> f32 {
    let mut each: Vec<_> = words
        .iter()
        .enumerate()
        .map(|(i, w)| {
            // A box that runs into the next word is wider than its text.
            let room = words.get(i + 1).map_or(0., |next| next.x - w.x);
            let width = if room > 0. {
                w.width.min(room)
            } else {
                w.width
            };
            let count = w.text.chars().count();
            (width / count as f32, count)
        })
        .collect();
    each.sort_by(|a, b| a.0.total_cmp(&b.0));
    let half = each.iter().map(|(_, n)| n).sum::<usize>() / 2;
    let mut seen = 0;
    each.iter()
        .find(|(_, n)| {
            seen += n;
            seen > half
        })
        .map_or(0., |(width, _)| *width)
}
/// Drops empty words and trims boxes that Tesseract stretched over the words after them,
/// because positions inside a word are worked out from its width.
fn tidy(words: &OcrLine) -> OcrLine {
    let mut words: OcrLine = words
        .iter()
        .filter(|w| !w.text.is_empty())
        .cloned()
        .collect();
    let pitch = pitch(&words);
    for i in 1..words.len() {
        let next = words[i].x;
        let w = &mut words[i - 1];
        let room = next - w.x;
        if room > 0. && w.width - room > pitch * 0.5 {
            let expected = w.text.chars().count() as f32 * pitch;
            w.width = expected.max(room - pitch * SPACE).min(room);
        }
    }
    words
}
/// The line without the gaps that OCR may have put inside a value, and the original offset
/// of each byte. `None` when there are no such gaps.
fn mend(text: &str, offsets: &Offsets, pitch: f32) -> Option<(String, Vec<usize>)> {
    let joint = |c: char| ".@:/_-+=%".contains(c);
    let (mut out, mut origin) = (String::new(), vec![]);
    let mut previous: Option<&Word> = None;
    for (range, w) in offsets {
        // The password in a URL can hold any character, so join letters there too.
        let token = out.rsplit(' ').next().unwrap_or_default();
        let url = token.contains("://");
        // The same goes for the start of a host name.
        let host = token
            .split_once('@')
            .is_some_and(|(user, host)| !user.is_empty() && !host.contains('.'));
        let domain = token.contains('@') && token.ends_with(|c: char| c.is_lowercase());
        let split = previous.is_some_and(|p| {
            let gap = w.x - p.x - p.width;
            gap >= -pitch
                && gap < pitch * SPACE
                && (url
                    || host && gap < pitch * 0.55
                    || domain && gap < pitch * 0.45 && !login::separator(&w.text)
                    || p.text.ends_with(joint)
                    || w.text.starts_with(joint))
        });
        let start = match origin.last() {
            Some(last) if !split => last + 1,
            _ => range.start,
        };
        out.push_str(&text[start..range.end]);
        origin.extend(start..range.end);
        previous = Some(w);
    }
    (out.len() < text.len()).then_some((out, origin))
}
/// Turns a non-empty range of mended text back into a range of the original line.
fn restore(origin: &[usize], range: Range<usize>) -> Range<usize> {
    origin[range.start]..origin[range.end - 1] + 1
}
/// Whether the second line starts right below the first, whatever order OCR lists them in.
fn under(above: &OcrLine, below: &OcrLine) -> bool {
    let tallest = |l: &OcrLine| {
        let all = l.iter().map(|w| (w.height, w.y));
        all.max_by(|a, b| a.0.total_cmp(&b.0))
    };
    let (Some((h, y)), Some((h2, y2))) = (tallest(above), tallest(below)) else {
        return false;
    };
    let height = h.max(h2);
    (above[0].x - below[0].x).abs() <= height * 2.
        && (0.35 * height..2.6 * height).contains(&(y2 - y))
}
/// Puts lines that wrap into each other in order, because OCR can list the second one first
/// or a line of another column in between.
fn arrange(lines: Vec<OcrLine>) -> Vec<OcrLine> {
    let mut left: Vec<_> = lines.into_iter().filter(|l| !l.is_empty()).collect();
    let nearest = |lines: &[OcrLine], from: &OcrLine, down: bool| {
        let next =
            lines.iter().enumerate().filter(
                |(_, l)| {
                    if down {
                        under(from, l)
                    } else {
                        under(l, from)
                    }
                },
            );
        next.min_by(|(_, a), (_, b)| {
            let distance = |l: &OcrLine| (l[0].y - from[0].y).abs();
            distance(a).total_cmp(&distance(b))
        })
        .map(|(i, _)| i)
    };
    let mut out = vec![];
    while !left.is_empty() {
        let mut top = 0;
        while let Some(i) = nearest(&left, &left[top], false) {
            top = i;
        }
        let mut next = Some(top);
        while let Some(i) = next {
            let line = left.remove(i);
            next = nearest(&left, &line, true);
            out.push(line);
        }
    }
    out
}
/// Joins the words of a line, keeping the byte range each one occupies.
fn join(words: &OcrLine) -> (String, Offsets<'_>) {
    let mut text = String::new();
    let mut offsets = vec![];
    let mut previous: Option<&Word> = None;
    for w in words {
        // Do not insert whitespace in a token split by the OCR engine.
        if previous.is_some_and(|prior| {
            let gap = w.x - prior.x - prior.width;
            gap < -1. || gap > prior.height.min(w.height) * 0.18
        }) {
            text.push(' ')
        }
        previous = Some(w);
        let start = text.len();
        text.push_str(&w.text);
        offsets.push((start..text.len(), w));
    }
    (text, offsets)
}
/// Boxes a byte range of joined text, grown by the bleed.
fn boxed(
    text: &str,
    offsets: &Offsets,
    range: &Range<usize>,
    kind: &'static str,
    bleed: u32,
) -> Option<Hit> {
    let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, 0f32, 0f32);
    for (bytes, w) in offsets {
        let a = bytes.start.max(range.start);
        let z = bytes.end.min(range.end);
        if z <= a {
            continue;
        }
        // Regex offsets are bytes. Count Unicode scalars within the OCR word.
        let unit = w.width / w.text.chars().count() as f32;
        l = l.min(w.x + unit * text[bytes.start..a].chars().count() as f32);
        r = r.max(w.x + unit * text[bytes.start..z].chars().count() as f32);
        t = t.min(w.y);
        b = b.max(w.y + w.height);
    }
    (r > l && b > t).then(|| {
        let p = bleed.min(12) as i32;
        let (x, y) = (l.floor() as i32 - p, t.floor() as i32 - p);
        Hit {
            kind,
            x,
            y,
            width: r.ceil() as i32 + p - x,
            height: b.ceil() as i32 + p - y,
            strict: kind == "TOKEN",
            fill: None,
        }
    })
}
/// Every occurrence of a plain-text term, ignoring case and how words are spaced.
pub fn find(lines: &[OcrLine], term: &str, bleed: u32) -> Vec<Hit> {
    let words: Vec<_> = term.split_whitespace().map(regex::escape).collect();
    if words.is_empty() {
        return vec![];
    }
    let Ok(re) = RegexBuilder::new(&words.join(r"\s*"))
        .size_limit(1024 * 1024)
        .case_insensitive(true)
        .build()
    else {
        return vec![];
    };
    let mut out = vec![];
    for words in lines.iter().map(tidy) {
        let (text, offsets) = join(&words);
        let mut found: Vec<_> = re.find_iter(&text).map(|m| m.range()).collect();
        if let Some((mended, origin)) = mend(&text, &offsets, pitch(&words)) {
            for m in re.find_iter(&mended) {
                let range = restore(&origin, m.range());
                if !found
                    .iter()
                    .any(|f| f.start < range.end && f.end > range.start)
                {
                    found.push(range)
                }
            }
            found.sort_by_key(|r| r.start);
        }
        out.extend(
            found
                .iter()
                .filter_map(|r| boxed(&text, &offsets, r, "MATCH", bleed)),
        )
    }
    out
}
pub struct Detector<'a> {
    settings: &'a Settings,
    custom: Vec<Regex>,
}
impl<'a> Detector<'a> {
    pub fn new(settings: &'a Settings) -> Result<Self, String> {
        let mut custom = vec![];
        for (source, literal) in [(&settings.literals, true), (&settings.patterns, false)] {
            if source.len() > 16384 {
                return Err("Blocklist exceeds 16 KiB".into());
            }
            for (i, line) in source.lines().enumerate() {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                if custom.len() >= 128 {
                    return Err("Use at most 128 blocklist rules".into());
                }
                let pattern = if literal {
                    regex::escape(line)
                } else {
                    line.to_owned()
                };
                let re = RegexBuilder::new(&pattern)
                    .size_limit(1024 * 1024)
                    .case_insensitive(literal)
                    .build()
                    .map_err(|_| format!("Invalid or overly complex pattern on line {}", i + 1))?;
                if re.is_match("") {
                    return Err(format!("Pattern on line {} matches empty text", i + 1));
                }
                custom.push(re);
            }
        }
        Ok(Self { settings, custom })
    }
    /// QR codes, which OCR cannot report.
    pub fn codes(&self, image: &RgbaImage) -> Vec<Hit> {
        if self.settings.qr {
            qr::find(image, self.settings.bleed)
        } else {
            vec![]
        }
    }
    pub fn scan(&self, lines: &[OcrLine]) -> Vec<Hit> {
        let mut out: Vec<Hit> = vec![];
        let mut values = vec![];
        let mut pem = false;
        let mut wrap: Option<(&Word, &str, bool, f32)> = None;
        let unread = |line: &OcrLine| line.iter().all(|w| w.text.starts_with(UNREAD));
        let lines = arrange(lines.iter().map(tidy).collect());
        for words in &lines {
            if unread(words) {
                continue;
            }
            let (text, offsets) = join(words);
            let pitch = pitch(words);
            let mended = mend(&text, &offsets, pitch);
            let was_pem = pem;
            let mut spans = rules::find(&text, self.settings, &mut pem);
            if let Some((mended, origin)) = &mended {
                let found = rules::find(mended, self.settings, &mut { was_pem });
                spans.extend(found.into_iter().map(|(r, k)| (restore(origin, r), k)));
            }
            // Retry only provider keys across short OCR word gaps. Replacing
            // each gap by a single byte keeps the original word coordinates.
            let mut joined = None;
            for pair in offsets.windows(2) {
                let ((a, left), (b, right)) = (&pair[0], &pair[1]);
                let gap = right.x - left.x - left.width;
                if a.end < b.start
                    && gap >= -left.height * 0.4
                    && gap <= left.height.max(right.height) * 0.65
                {
                    joined
                        .get_or_insert_with(|| text.clone())
                        .replace_range(a.end..b.start, "-");
                }
            }
            if let Some(joined) = joined {
                for m in rules::provider().find_iter(&joined) {
                    if text[m.range()].contains(' ') {
                        spans.push((m.range(), "API KEY"))
                    }
                }
            }
            for re in &self.custom {
                spans.extend(re.find_iter(&text).map(|m| (m.range(), "CUSTOM")));
                if let Some((mended, origin)) = &mended {
                    let found = re.find_iter(mended);
                    spans.extend(found.map(|m| (restore(origin, m.range()), "CUSTOM")))
                }
            }
            // Windows OCR can skip the login in a database URL and return only its two ends.
            for (i, pair) in offsets.windows(2).enumerate() {
                let ((a, left), (b, right)) = (&pair[0], &pair[1]);
                if right.x - left.x - left.width < pitch * 3.
                    || !right.text.contains(['.', ':', '/', '@'])
                {
                    continue;
                }
                if let Some(start) = rules::database(&left.text) {
                    let rest = offsets[i + 1..].windows(2);
                    let end = rest
                        .take_while(|p| p[1].1.x - p[0].1.x - p[0].1.width < pitch * SPACE)
                        .last()
                        .map_or(b.end, |p| p[1].0.end);
                    spans.push((a.start + start..end, "URI"))
                }
            }
            // A credential may also be split between letters, where the gap alone does not
            // tell. Prose is mostly lowercase, so take only words that look like a fragment.
            for (range, kind) in &mut spans {
                if !matches!(*kind, "AUTH" | "JWT" | "API KEY" | "URI") {
                    continue;
                }
                for pair in offsets.windows(2) {
                    let ((a, left), (b, right)) = (&pair[0], &pair[1]);
                    if a.end == range.end
                        && right.x - left.x - left.width < pitch * SPACE
                        && !right.text.chars().all(|c| c.is_lowercase())
                    {
                        range.end = b.end
                    }
                }
            }
            let addresses = rules::addresses(&text, mended.as_ref());
            let above_key = !addresses.is_empty()
                && lines.iter().any(|next| {
                    let (_, offsets) = join(next);
                    under(words, next) && login::row(&offsets, self::pitch(next)).is_some()
                });
            let logins = login::find(
                &text,
                &offsets,
                pitch,
                &addresses,
                self.settings.email,
                above_key,
            );
            let mut cut = login::cut(&text, &addresses);
            let mut row = !logins.is_empty();
            spans.extend(logins.into_iter().map(|r| (r, "LOGIN")));
            for (range, _) in spans.iter_mut().filter(|(_, k)| *k == "EMAIL") {
                for pair in offsets.windows(2).rev() {
                    let ((a, left), (b, right)) = (&pair[0], &pair[1]);
                    // No space is this narrow.
                    if b.start == range.start
                        && right.x - left.x - left.width < pitch * 0.4
                        && left.text.ends_with(char::is_alphanumeric)
                    {
                        range.start = a.start
                    }
                }
            }
            // Geometrically adjacent wrapped rows get independent boxes.
            // A terminating quote, unrelated paragraph or new assignment stops the run.
            let first = offsets[0].1;
            let last = offsets.last().unwrap().1;
            let tallest = words
                .iter()
                .max_by(|a, b| a.height.total_cmp(&b.height))
                .unwrap_or(first);
            let mut indent = 0.;
            if let Some((prev, kind, explicit, start)) = wrap.take() {
                // The end of a password can be a few short letters.
                let high = if kind == "LOGIN" { tallest } else { first };
                let line_height = high.height.max(prev.height);
                let dy = high.y - prev.y;
                if dy > 0.35 * line_height
                    && dy <= 2.6 * line_height
                    && first.x <= prev.x + prev.width + line_height
                    && (high.height - prev.height).abs() <= 0.5 * line_height
                {
                    let range = if kind == "LOGIN" {
                        login::continuation(&offsets, pitch, explicit)
                    } else {
                        rules::continuation(&text, explicit)
                    };
                    if let Some(range) = range {
                        row |= kind == "LOGIN";
                        // The first letters of the row may be missing.
                        if kind == "LOGIN" && range.start == 0 && first.x - start < pitch * 4. {
                            indent = (first.x - start).max(0.)
                        }
                        spans.push((range, kind))
                    }
                }
            }
            let keys = login::keys(&offsets, pitch, 20);
            // The end of the password can come before the key.
            let address = |l: &OcrLine| l.iter().any(|w| w.text.contains('@'));
            if let Some(range) = login::row(&offsets, pitch) {
                if lines.iter().any(|l| address(l) && under(l, words)) {
                    spans.push((range, "LOGIN"))
                }
            }
            // The row above a key can be the login it belongs to, too garbled to read.
            if keys.first().is_some_and(|k| k.start == 0) {
                let above = lines.iter().filter(|line| {
                    let width = |all: bool| -> f32 {
                        let words = line.iter();
                        let some = words.filter(|w| all || w.text.starts_with(UNREAD));
                        some.map(|w| w.width).sum()
                    };
                    width(false) > width(true) * 0.5
                });
                for line in above {
                    let w = &line[0];
                    let dy = first.y + first.height / 2. - w.y - w.height / 2.;
                    if dy > 0.
                        && dy <= 2.6 * first.height.max(w.height)
                        && (first.x - w.x).abs() <= first.height
                    {
                        let (text, offsets) = join(line);
                        let bleed = self.settings.bleed;
                        if let Some(hit) = boxed(&text, &offsets, &(0..text.len()), "LOGIN", bleed)
                        {
                            values.push((text, "LOGIN"));
                            out.push(hit)
                        }
                    }
                }
            }
            spans.extend(keys.into_iter().map(|r| (r, "2FA KEY")));
            let tail = text.trim_end_matches(['\\', ' ']);
            cut |= row
                && spans
                    .iter()
                    .any(|(r, k)| *k == "LOGIN" && r.end >= tail.len());
            if cut {
                wrap = Some((tallest, "LOGIN", !row, first.x - indent))
            } else if let Some((_, kind)) = spans.iter().find(|(r, k)| {
                matches!(*k, "ENV" | "AUTH" | "JWT" | "API KEY" | "URI") && r.end >= tail.len()
            }) {
                if !tail.ends_with(['"', '\'', ';', ',', ')', ']', '}']) {
                    wrap = Some((last, *kind, text.ends_with('\\'), first.x))
                }
            } else if let Some(kind) = rules::continuation_prefix(tail) {
                if kind == "API KEY" {
                    let start = tail.rfind([' ', '=', '"', '\'']).map_or(0, |p| p + 1);
                    spans.push((start..tail.len(), kind));
                }
                wrap = Some((last, kind, true, first.x));
            }
            spans.sort_by_key(|(r, _)| (r.start, std::cmp::Reverse(r.end)));
            let mut merged: Vec<Span> = vec![];
            for (r, k) in spans {
                if let Some((last, kind)) = merged.last_mut() {
                    if last.end > r.start {
                        if k == "LOGIN" {
                            *kind = k
                        }
                        last.end = last.end.max(r.end);
                        continue;
                    }
                }
                merged.push((r, k))
            }
            let ids = self.settings.identifiers;
            let mut strict = rules::entropy(&text, ids);
            if let Some((mended, origin)) = &mended {
                for (range, kind) in rules::entropy(mended, ids) {
                    let range = restore(origin, range);
                    strict.retain(|(r, _)| r.end <= range.start || r.start >= range.end);
                    strict.push((range, kind))
                }
            }
            for (range, kind) in merged.iter().chain(strict.iter().filter(|(r, _)| {
                !merged
                    .iter()
                    .any(|(m, _)| m.start <= r.start && m.end >= r.end)
            })) {
                let bleed = self.settings.bleed;
                let Some(mut hit) = boxed(&text, &offsets, range, kind, bleed) else {
                    continue;
                };
                if range.start == 0 {
                    let indent = indent.ceil() as i32;
                    hit.x -= indent;
                    hit.width += indent;
                }
                hit.fill = placeholder::metrics(&offsets, range).map(|(em, baseline)| Fill {
                    text: String::new(),
                    em,
                    x: bleed.min(12) as f32,
                    baseline: baseline - hit.y as f32,
                });
                values.push((text[range.clone()].to_owned(), *kind));
                out.push(hit)
            }
        }
        for (hit, text) in out.iter_mut().zip(placeholder::assign(&values)) {
            if let Some(f) = &mut hit.fill {
                f.text = text
            }
        }
        out
    }
}
