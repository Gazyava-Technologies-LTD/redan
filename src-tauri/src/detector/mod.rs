//! Offset-based matching. Hits carry only geometry, category names and fictional placeholders,
//! never the matched text.
mod placeholder;
mod profiles;
mod qr;
mod rules;
#[cfg(test)]
mod tests;
use image::RgbaImage;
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
/// Joins the words of a line, keeping the byte range each one occupies.
fn join(words: &OcrLine) -> (String, Offsets<'_>) {
    let mut text = String::new();
    let mut offsets = vec![];
    let mut previous: Option<&Word> = None;
    for w in words.iter().filter(|w| !w.text.is_empty()) {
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
    for (text, offsets) in lines.iter().map(join) {
        out.extend(
            re.find_iter(&text)
                .filter_map(|m| boxed(&text, &offsets, &m.range(), "MATCH", bleed)),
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
        let mut wrap: Option<(&Word, &str, bool)> = None;
        for words in lines {
            let (text, offsets) = join(words);
            if text.is_empty() {
                continue;
            }
            let mut spans = rules::find(&text, self.settings, &mut pem);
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
                spans.extend(re.find_iter(&text).map(|m| (m.range(), "CUSTOM")))
            }
            // Geometrically adjacent wrapped rows get independent boxes.
            // A terminating quote, unrelated paragraph or new assignment stops the run.
            let first = offsets[0].1;
            let last = offsets.last().unwrap().1;
            if let Some((prev, kind, explicit)) = wrap.take() {
                let line_height = first.height.max(prev.height);
                let dy = first.y - prev.y;
                if dy > 0.35 * line_height
                    && dy <= 2.6 * line_height
                    && first.x <= prev.x + prev.width + line_height
                    && (first.height - prev.height).abs() <= 0.5 * line_height
                {
                    if let Some(range) = rules::continuation(&text, explicit) {
                        spans.push((range, kind))
                    }
                }
            }
            let tail = text.trim_end_matches(['\\', ' ']);
            if let Some((_, kind)) = spans.iter().find(|(r, k)| {
                matches!(*k, "ENV" | "AUTH" | "JWT" | "API KEY" | "URI") && r.end >= tail.len()
            }) {
                if !tail.ends_with(['"', '\'', ';', ',', ')', ']', '}']) {
                    wrap = Some((last, *kind, text.ends_with('\\')))
                }
            } else if let Some(kind) = rules::continuation_prefix(tail) {
                if kind == "API KEY" {
                    let start = tail.rfind([' ', '=', '"', '\'']).map_or(0, |p| p + 1);
                    spans.push((start..tail.len(), kind));
                }
                wrap = Some((last, kind, true));
            }
            spans.sort_by_key(|(r, _)| (r.start, std::cmp::Reverse(r.end)));
            let mut merged: Vec<Span> = vec![];
            for (r, k) in spans {
                if let Some((last, _)) = merged.last_mut() {
                    if last.end > r.start {
                        last.end = last.end.max(r.end);
                        continue;
                    }
                }
                merged.push((r, k))
            }
            let strict = rules::entropy(&text, self.settings.identifiers);
            for (range, kind) in merged.iter().chain(strict.iter().filter(|(r, _)| {
                !merged
                    .iter()
                    .any(|(m, _)| m.start <= r.start && m.end >= r.end)
            })) {
                let bleed = self.settings.bleed;
                let Some(mut hit) = boxed(&text, &offsets, range, kind, bleed) else {
                    continue;
                };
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
