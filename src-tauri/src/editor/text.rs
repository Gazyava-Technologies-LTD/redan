//! Cursor and selection for the Settings text fields. Offsets are byte positions in the value.
use gpui::Keystroke;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

/// Fields are one row high, so a line break is drawn as a gap.
const BREAK: &str = "   ";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Caret {
    anchor: usize,
    pub head: usize,
}
fn back(text: &str, i: usize) -> usize {
    i - text[..i].graphemes(true).next_back().map_or(0, str::len)
}
fn forward(text: &str, i: usize) -> usize {
    i + text[i..].graphemes(true).next().map_or(0, str::len)
}
fn line(text: &str, i: usize) -> Range<usize> {
    text[..i].rfind('\n').map_or(0, |n| n + 1)..text[i..].find('\n').map_or(text.len(), |n| i + n)
}
fn class(c: char) -> u8 {
    match c {
        '\n' => 0,
        c if c.is_whitespace() => 1,
        c if c.is_alphanumeric() || c == '_' => 2,
        _ => 3,
    }
}
/// Length of the first run of same-class characters, after any leading whitespace.
fn word(chars: impl Iterator<Item = char>) -> usize {
    let mut found = None;
    chars
        .take_while(|&c| {
            let c = class(c);
            match found {
                Some(kind) => c == kind,
                None => {
                    if c > 1 {
                        found = Some(c)
                    }
                    true
                }
            }
        })
        .map(char::len_utf8)
        .sum()
}
fn word_back(text: &str, i: usize) -> usize {
    i - word(text[..i].chars().rev())
}
fn word_forward(text: &str, i: usize) -> usize {
    i + word(text[i..].chars())
}
/// The start of the line above or below, keeping the column where that line is long enough.
fn vertical(text: &str, i: usize, down: bool) -> usize {
    let here = line(text, i);
    let target = if down {
        if here.end == text.len() {
            return text.len();
        }
        line(text, here.end + 1)
    } else {
        if here.start == 0 {
            return 0;
        }
        line(text, here.start - 1)
    };
    let column = text[here.start..i].graphemes(true).count();
    let kept: usize = text[target.clone()]
        .graphemes(true)
        .take(column)
        .map(str::len)
        .sum();
    target.start + kept
}
pub fn shown(text: &str) -> String {
    text.replace('\n', BREAK)
}
pub fn to_shown(text: &str, i: usize) -> usize {
    i + text[..i].matches('\n').count() * (BREAK.len() - 1)
}
/// Maps an offset in the drawn text to the nearest cursor position in the value.
pub fn from_shown(text: &str, at: usize) -> usize {
    let mut seen = 0;
    for (i, g) in text.grapheme_indices(true) {
        let len = if g == "\n" { BREAK.len() } else { g.len() };
        if at < seen + len.div_ceil(2) {
            return i;
        }
        seen += len;
    }
    text.len()
}

impl Caret {
    pub fn at(i: usize) -> Self {
        Self { anchor: i, head: i }
    }
    pub fn all(text: &str) -> Self {
        Self {
            anchor: 0,
            head: text.len(),
        }
    }
    pub fn word_at(text: &str, i: usize) -> Self {
        let Some(kind) = text[i..].chars().next().map(class).filter(|k| *k > 0) else {
            return Self {
                anchor: word_back(text, i).max(line(text, i).start),
                head: i,
            };
        };
        let run = |c: &char| class(*c) == kind;
        let len = |n: usize, c: char| n + c.len_utf8();
        Self {
            anchor: i - text[..i].chars().rev().take_while(run).fold(0, len),
            head: i + text[i..].chars().take_while(run).fold(0, len),
        }
    }
    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }
    pub fn go(&mut self, i: usize, extend: bool) {
        self.head = i;
        if !extend {
            self.anchor = i
        }
    }
    pub fn insert(&mut self, text: &mut String, new: &str) {
        let r = self.range();
        text.replace_range(r.clone(), new);
        *self = Self::at(r.start + new.len());
    }
    /// Applies a cursor or editing key. The clipboard is left to the caller.
    pub fn key(&mut self, text: &mut String, k: &Keystroke, mac: bool) {
        let m = k.modifiers;
        let ctrl = m.control || m.platform;
        let by_word = if mac { m.alt } else { m.control };
        let by_line = mac && m.platform;
        let r = self.range();
        let i = self.head;
        let left = |i| match () {
            _ if by_line => line(text, i).start,
            _ if by_word => word_back(text, i),
            _ => back(text, i),
        };
        let right = |i| match () {
            _ if by_line => line(text, i).end,
            _ if by_word => word_forward(text, i),
            _ => forward(text, i),
        };
        let plain = !m.shift && !by_word && !by_line && !r.is_empty();
        let target = match k.key.as_str() {
            "a" if ctrl && !m.alt => {
                *self = Self::all(text);
                return;
            }
            "backspace" | "delete" => {
                let cut = match k.key.as_str() {
                    _ if !r.is_empty() => r,
                    "backspace" => left(i)..i,
                    _ => i..right(i),
                };
                *self = Self {
                    anchor: cut.start,
                    head: cut.end,
                };
                self.insert(text, "");
                return;
            }
            "enter" => {
                self.insert(text, "\n");
                return;
            }
            "left" if plain => r.start,
            "right" if plain => r.end,
            "left" => left(i),
            "right" => right(i),
            "home" if ctrl => 0,
            "end" if ctrl => text.len(),
            "up" if by_line => 0,
            "down" if by_line => text.len(),
            "home" => line(text, i).start,
            "end" => line(text, i).end,
            "up" => vertical(text, i, false),
            "down" => vertical(text, i, true),
            _ => {
                // Windows reports AltGr, which many layouts need for \ [ ] { }, as Ctrl+Alt.
                let alt_gr = cfg!(windows) && m.control && m.alt;
                if let Some(c) = k.key_char.as_deref().filter(|_| !ctrl || alt_gr) {
                    if !c.chars().any(char::is_control) {
                        self.insert(text, c)
                    }
                }
                return;
            }
        };
        self.go(target, m.shift)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Modifiers;

    /// Builds a field from text where `|` is the cursor and `^` the other end of a selection.
    fn field(s: &str) -> (String, Caret) {
        let text = s.replace(['|', '^'], "");
        let head = s.find('|').unwrap();
        let anchor = s.find('^').unwrap_or(head);
        let caret = Caret {
            head: head - usize::from(anchor < head),
            anchor: anchor - usize::from(head < anchor),
        };
        (text, caret)
    }
    fn show((text, c): &(String, Caret)) -> String {
        let mut s = text.clone();
        s.insert(c.head, '|');
        if c.anchor != c.head {
            s.insert(c.anchor + usize::from(c.anchor > c.head), '^');
        }
        s
    }
    fn press(start: &str, keys: &str, mac: bool) -> String {
        let mut f = field(start);
        for key in keys.split(' ') {
            let mut parts: Vec<_> = key.split('-').collect();
            let key = parts.pop().unwrap();
            let on = |m| parts.contains(&m);
            let k = Keystroke {
                modifiers: Modifiers {
                    control: on("ctrl"),
                    alt: on("alt"),
                    shift: on("shift"),
                    platform: on("cmd"),
                    ..Default::default()
                },
                key: key.into(),
                key_char: (key.chars().count() == 1).then(|| key.into()),
            };
            f.1.key(&mut f.0, &k, mac);
        }
        show(&f)
    }
    #[track_caller]
    fn check(start: &str, keys: &str, end: &str) {
        assert_eq!(press(start, keys, false), end, "{start:?} after {keys}");
    }

    #[test]
    fn edits_in_the_middle() {
        check("ab|cd", "x", "abx|cd");
        check("ab|cd", "backspace", "a|cd");
        check("ab|cd", "delete", "ab|d");
        check("ab|cd", "enter", "ab\n|cd");
        check("|ab", "backspace", "|ab");
        check("ab|", "delete", "ab|");
        check(r"\d{3|}", r"left 1 , right", r"\d{1,3|}");
        check("foo bar|", "ctrl-backspace", "foo |");
        check("foo| bar", "ctrl-delete", "foo|");
    }
    #[test]
    fn moves_the_cursor() {
        check("ab|", "left left left", "|ab");
        check("|ab", "right right right", "ab|");
        check("one\ntw|o\nthree", "home", "one\n|two\nthree");
        check("one\n|two\nthree", "end", "one\ntwo|\nthree");
        check("one\ntw|o", "ctrl-home", "|one\ntwo");
        check("o|ne\ntwo", "ctrl-end", "one\ntwo|");
        check("three\nab\nlong|", "up", "three\nab|\nlong");
        check("thr|ee\nab\nlong", "down down", "three\nab\nlo|ng");
        check("o|ne", "up", "|one");
        check("o|ne", "down", "one|");
        check("one two_3.x|", "ctrl-left ctrl-left", "one two_3|.x");
        check("|one two", "ctrl-right ctrl-right", "one two|");
    }
    #[test]
    fn selects_and_replaces() {
        check("a|bcd", "shift-right shift-right", "a^bc|d");
        check("a^bc|d", "x", "ax|d");
        check("a^bc|d", "backspace", "a|d");
        check("a|bc^d", "delete", "a|d");
        check("a^bc|d", "left", "a|bcd");
        check("a|bc^d", "right", "abc|d");
        check("ab\nc|d", "shift-home", "ab\n|c^d");
        check("ab|c", "ctrl-a", "^abc|");
        check("ab|c", "ctrl-a x", "x|");
        check("|", "ctrl-a", "|");
        check("a|b", "ctrl-k", "a|b");
    }
    #[test]
    fn keeps_whole_characters() {
        check("жe\u{301}👩‍💻|", "left", "жe\u{301}|👩‍💻");
        check("жe\u{301}👩‍💻|", "backspace backspace", "ж|");
        check("|жы", "right delete", "ж|");
    }
    #[test]
    fn uses_mac_modifiers() {
        assert_eq!(press("a\nfoo bar|", "alt-left", true), "a\nfoo |bar");
        assert_eq!(press("a\nfoo bar|", "cmd-left", true), "a\n|foo bar");
        assert_eq!(press("a\nf|oo", "cmd-shift-up", true), "|a\nf^oo");
        assert_eq!(press("a\nf|oo", "cmd-a", true), "^a\nfoo|");
    }
    #[test]
    fn maps_clicks_across_line_breaks() {
        let text = "ab\nжd";
        assert_eq!(shown(text), "ab   жd");
        for i in [0, 1, 2, 3, 5, 6] {
            assert_eq!(from_shown(text, to_shown(text, i)), i);
        }
        assert_eq!(from_shown(text, 3), 2);
        assert_eq!(from_shown(text, 4), 3);
        assert_eq!(from_shown(text, 99), text.len());
    }
    #[test]
    fn double_click_selects_a_word() {
        let select = |s: &str| {
            let (text, c) = field(s);
            let c = Caret::word_at(&text, c.head);
            show(&(text, c))
        };
        assert_eq!(select("foo b|ar.x"), "foo ^bar|.x");
        assert_eq!(select("foo bar|"), "foo ^bar|");
        assert_eq!(select("one\n|"), "one\n|");
    }
}
