//! Logins written on one line, such as `email|password|2FA key`, and 2FA keys on their own.
//! OCR rarely returns these whole. It reads `|` as I, l or 1, breaks a password at its
//! symbols or leaves part of it out, and long lines wrap in the middle of a value.
use super::{Offsets, Word, SPACE};
use regex::Regex;
use std::{ops::Range, sync::LazyLock};

/// Stands for text that is visible in the image but that OCR could not read.
pub const UNREAD: char = '\u{fffd}';
/// Widest gap, in average character widths, that OCR leaves inside one monospaced value.
const TIGHT: f32 = 0.65;
/// A wider gap than this is text that OCR left out, not a space.
const HOLE: f32 = 3.;
/// Longest text that OCR may leave out of a login.
const LONGEST: f32 = 24.;

pub fn separator(word: &str) -> bool {
    matches!(word, "|" | "I" | "l" | "1" | "¦")
}
fn symbol(c: char) -> bool {
    "!#$%&*^~+=?@".contains(c)
}
/// Letters mixed with digits or symbols, which a word of prose rarely has.
fn odd(text: &str) -> bool {
    text.contains(UNREAD)
        || text.chars().count() >= 3
            && text.chars().any(char::is_alphabetic)
            && text.chars().any(|c| c.is_ascii_digit() || symbol(c))
}
/// Capitals after lowercase letters, which no word and no domain has.
fn mixed(text: &str) -> bool {
    text.chars()
        .zip(text.chars().skip(1))
        .any(|(a, b)| a.is_lowercase() && b.is_uppercase())
}
/// A symbol between letters, as in a piece of a password.
fn broken(text: &str) -> bool {
    text.trim_matches(|c: char| !c.is_alphanumeric())
        .contains(|c| symbol(c) && c != '@' && c != '=' && c != '&')
        && text.chars().any(char::is_alphabetic)
        && !text.contains(['/', '\\', ' '])
}
/// Looks like a generated password without any other hint.
fn random(text: &str) -> bool {
    let class = |c: char| match c {
        c if c.is_lowercase() => 0,
        c if c.is_uppercase() => 1,
        c if c.is_ascii_digit() => 2,
        _ => 3,
    };
    let classes: Vec<_> = text.chars().map(class).collect();
    classes.len() >= 8
        && !text.contains(['/', '\\', ' '])
        && (0..3).all(|c| classes.contains(&c))
        && classes.windows(2).filter(|p| p[0] != p[1]).count()
            >= if text.contains(symbol) { 4 } else { 5 }
}
/// Text that is surely not a word right after an address, where a password would be.
fn password(text: &str) -> bool {
    text.contains(UNREAD) || random(text) || broken(text) || text.len() >= 8 && odd(text)
}
/// Not a lowercase word, so it can be a piece of a key.
fn fragment(text: &str) -> bool {
    text.chars().any(char::is_alphanumeric) && !text.chars().all(char::is_lowercase)
}
/// Part of a 2FA key. OCR reads some of its letters as digits, and I as l.
fn keylike(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == 'l')
}
/// A base32 key, which has 16, 26, 32 or more characters, or most of one that wraps.
fn key(text: &str, shortest: usize) -> bool {
    // One or two letters may be misread in a long key.
    let strays = if text.len() >= 20 { 2 } else { 0 };
    let slashes = usize::from(text.len() >= 28);
    let count = |f: fn(char) -> bool| text.chars().filter(|&c| f(c)).count();
    let upper = count(|c| c.is_ascii_uppercase());
    let mut distinct: Vec<_> = text.chars().collect();
    distinct.sort_unstable();
    distinct.dedup();
    text.len() >= shortest
        && text.is_ascii()
        && count(|c| c.is_ascii_lowercase() && c != 'l') <= strays
        && count(|c| c == 'l') <= 5
        && count(|c| c == '/') <= slashes
        && count(|c| !c.is_ascii_alphanumeric() && c != '/') == 0
        && count(|c| c.is_ascii_digit()) >= if text.len() >= 28 { 1 } else { 2 }
        // Account and serial numbers are mostly digits.
        && upper * 2 > text.len()
        && distinct.len() >= 8
        // Hashes in capitals.
        && text.chars().any(|c| c.is_ascii_uppercase() && c > 'F')
        // ULIDs, which are identifiers.
        && !(text.len() == 26 && text.starts_with("01"))
}
fn gap(left: &Word, right: &Word) -> f32 {
    right.x - left.x - left.width
}
/// Every 2FA key on a line.
pub fn keys(offsets: &Offsets, pitch: f32, shortest: usize) -> Vec<Range<usize>> {
    static RUN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z0-9_+/.-]+").unwrap());
    let mut out = vec![];
    let mut i = 0;
    while i < offsets.len() {
        let (first, word) = &offsets[i];
        let mut text = word.text.clone();
        let mut end = i;
        while keylike(&text)
            && offsets.get(end + 1).is_some_and(|(_, next)| {
                let gap = gap(offsets[end].1, next);
                let long = text.len().min(next.text.len()) >= 6;
                gap < pitch * if long { TIGHT } else { 0.4 } && keylike(&next.text)
            })
        {
            end += 1;
            text += &offsets[end].1.text;
        }
        if end > i {
            if key(&text, shortest) {
                out.push(first.start..offsets[end].0.end);
            }
        } else {
            for m in RUN
                .find_iter(&text)
                .filter(|m| key(m.as_str().trim_end_matches(['/', '.', '-']), shortest))
            {
                // A letter misread as a bracket cuts the key short.
                let rest = &text[m.end()..];
                let rest = &rest[..rest.find(' ').unwrap_or(rest.len())];
                let more = rest.chars().skip(1).filter(|c| c.is_alphanumeric()).count() >= 2
                    && !rest.starts_with(['|', ',', ';', ':', '"', '\'', ')']);
                let length = m.end() + if more { rest.len() } else { 0 };
                out.push(first.start + m.start()..first.start + length);
            }
        }
        // Pieces with a misread letter do not look like a part of the key on their own.
        if let Some(found) = out.last_mut().filter(|r| r.end == offsets[end].0.end) {
            while let Some((range, next)) = offsets.get(end + 1) {
                if gap(offsets[end].1, next) >= pitch * TIGHT || !fragment(&next.text) {
                    break;
                }
                end += 1;
                found.end = range.end;
            }
        }
        if let Some(found) = out.last_mut().filter(|r| r.start == offsets[i].0.start) {
            let mut start = i;
            while start > 0
                && gap(offsets[start - 1].1, offsets[start].1) < pitch * 0.4
                && fragment(&offsets[start - 1].1.text)
            {
                start -= 1;
            }
            found.start = offsets[start].0.start;
            // `rest of a password|key`, in one word or in three.
            if start > 0 && separator(&offsets[start - 1].1.text) {
                let near = |i: usize| gap(offsets[i - 1].1, offsets[i].1) < pitch * TIGHT;
                if near(start) {
                    start -= 1;
                    if start > 0 && near(start) {
                        start -= 1;
                    }
                    found.start = offsets[start].0.start;
                }
            }
        } else if let Some(found) = out.last_mut().filter(|r| r.end > offsets[i].0.start) {
            let before = &word.text[..found.start.saturating_sub(first.start)];
            if before.ends_with('|') && !before.contains(' ') {
                found.start = first.start;
            }
        }
        i = end + 1;
    }
    out
}
/// The start of a line up to the end of its first key, when nothing but the end of a
/// password comes before the key.
pub fn row(offsets: &Offsets, pitch: f32) -> Option<Range<usize>> {
    let keys = keys(offsets, pitch, 20);
    let key = keys.first()?;
    let before = offsets.partition_point(|(r, _)| r.end <= key.start);
    let near = |i: usize| {
        gap(offsets[i].1, offsets[i + 1].1) < pitch * TIGHT && !offsets[i].1.text.ends_with(':')
    };
    (before <= 2 && (0..before).all(near)).then(|| offsets[0].0.start..key.end)
}
/// Whether the text right after an address, with no space between, is a password.
fn attached(before: &str, rest: &str) -> bool {
    let Some(first) = rest.chars().next() else {
        return false;
    };
    if first == '|' && rest.len() > 1 {
        return true;
    }
    // Lists, quotes, brackets, link parameters and paths.
    if ",.)>]}\"'’»”/\\?&=<(-_@".contains(first)
        || rest.chars().filter(|c| c.is_alphanumeric()).count() < 3
        || before.rsplit(' ').next().is_some_and(|w| w.contains("://"))
    {
        return false;
    }
    if first == ':' {
        // Ports, and the remote paths of ssh, scp and git.
        let value = &rest[1..];
        let port = value.len() <= 5 && value.bytes().all(|b| b.is_ascii_digit());
        return !port
            && !value.starts_with(['~', '/', ':'])
            && !value.ends_with(".git")
            && (!value.contains('/') || value.contains('|'));
    }
    // Another address in the same list.
    !(first == ';' && rest.contains('@') && rest.contains('.'))
}
/// The password that OCR ran into the last part of the address, `|` having become a letter.
fn fused(address: &str) -> Option<usize> {
    let start = address.rfind('.')? + 1;
    let end = &address[start..];
    (end.len() >= 5 && (mixed(end) || end.contains(|c: char| c.is_ascii_digit()))).then_some(start)
}
/// The login on a line, given where its email addresses are. The range starts at the
/// address when `whole` is set, and after it otherwise.
pub fn find(
    text: &str,
    offsets: &Offsets,
    pitch: f32,
    addresses: &[Range<usize>],
    whole: bool,
    above_key: bool,
) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = vec![];
    for address in addresses {
        if out.last().is_some_and(|r| r.end >= address.end) {
            continue;
        }
        let Some(at) = offsets
            .iter()
            .position(|(r, _)| r.start < address.end && r.end >= address.end)
        else {
            continue;
        };
        let mut last = extend(offsets, at, pitch);
        let rest = &text[address.end..offsets[at].0.end];
        let space = rest.find(' ');
        let rest = &rest[..space.unwrap_or(rest.len())];
        let found = &text[address.clone()];
        let within = fused(found);
        let start = if within.is_some() || attached(&text[..address.end], rest) {
            address.start + within.unwrap_or(found.len())
        } else if match rest {
            "" => space.is_none() && follows(offsets, at, pitch),
            "|" => offsets.get(at + 1).is_some_and(|(_, next)| {
                gap(offsets[at].1, next) < pitch * SPACE
                    && (odd(&next.text) || broken(&next.text) || mixed(&next.text))
            }),
            _ => false,
        } {
            offsets[at + 1].0.start
        } else if above_key
            && address.end == addresses[addresses.len() - 1].end
            && text[address.end..].trim() != ""
        {
            // The key on the next line says what the rest of this one is.
            last = extend_to_end(offsets, at, pitch);
            address.end
        } else {
            continue;
        };
        let start = if whole {
            let mut first = offsets.partition_point(|(r, _)| r.end <= address.start);
            let word = offsets[first].0.start;
            let mut start = address.start;
            let before = &text[word..start];
            // A letter misread as a bracket or as another @.
            if !before.contains(' ') && (before.chars().count() <= 2 || before.ends_with('@')) {
                start = word;
            }
            // The start of the address may have been split off.
            while start == offsets[first].0.start && first > 0 && {
                let gap = gap(offsets[first - 1].1, offsets[first].1);
                // Too narrow for a space, or too wide because letters are missing.
                gap < pitch * 0.55 || (1.5 * pitch..HOLE * pitch).contains(&gap)
            } {
                first -= 1;
                start = offsets[first].0.start;
            }
            start
        } else {
            start
        };
        out.push(match space {
            Some(n) => start..address.end + n,
            None => start..offsets[last].0.end,
        });
    }
    for (i, (range, word)) in offsets.iter().enumerate() {
        if out
            .iter()
            .any(|r| r.start < range.end && r.end > range.start)
        {
            continue;
        }
        // An address whose dots were misread, run into the password.
        let run_on = word.text.split_once('@').is_some_and(|(user, host)| {
            user.len() >= 2 && host.len() >= 12 && !host.contains(':') && random(host)
        });
        // The address was not read at all, only `|password|` after it.
        let bare = separator(&word.text)
            && field(offsets, i, pitch).is_some_and(|(value, end)| {
                let next = offsets.get(end + 1);
                next.is_some_and(|(_, w)| separator(&w.text)) && random(&value)
            });
        if run_on || bare {
            let mut first = i;
            // What is left of the address, with the part that OCR left out.
            while first > 0 {
                let gap = gap(offsets[first - 1].1, offsets[first].1);
                if gap >= pitch * TIGHT && !(HOLE * pitch..LONGEST * pitch).contains(&gap) {
                    break;
                }
                first -= 1;
            }
            out.push(offsets[first].0.start..offsets[extend(offsets, i, pitch)].0.end);
        }
    }
    out
}
/// The words after a separator, up to the next one or to a gap, and the last of them.
fn field(offsets: &Offsets, separator_at: usize, pitch: f32) -> Option<(String, usize)> {
    let mut value = String::new();
    let mut end = separator_at;
    while let Some((_, next)) = offsets.get(end + 1) {
        if gap(offsets[end].1, next) >= pitch * TIGHT || separator(&next.text) {
            break;
        }
        value += &next.text;
        end += 1;
    }
    (end > separator_at).then_some((value, end))
}
/// Whether the words after `at`, the end of an address, are a password.
fn follows(offsets: &Offsets, at: usize, pitch: f32) -> bool {
    let Some((_, next)) = offsets.get(at + 1) else {
        return false;
    };
    let near = gap(offsets[at].1, next);
    if !separator(&next.text) {
        // The separator was left out, or read as part of the password.
        return near < pitch * HOLE && (random(&next.text) || next.text.contains(UNREAD))
            || field(offsets, at, pitch).is_some_and(|(value, _)| password(&value));
    }
    let Some((_, value)) = offsets.get(at + 2) else {
        return false;
    };
    let after = gap(next, value);
    if near >= pitch * TIGHT || after >= pitch * TIGHT {
        // With spaces around it, `|` also separates the parts of a signature.
        return (near < pitch * TIGHT && after > pitch * HOLE)
            || random(&value.text)
            || key(&value.text, 16);
    }
    field(offsets, at + 1, pitch).is_some_and(|(value, end)| {
        odd(&value)
            // The rest of the password is on the next line.
            || end + 1 == offsets.len() && value.contains(symbol)
            || offsets
                .get(end + 1)
                .is_some_and(|(_, w)| separator(&w.text))
    })
}
/// The last word of a login that includes the word `at`.
fn extend(offsets: &Offsets, mut at: usize, pitch: f32) -> usize {
    while let Some((_, next)) = offsets.get(at + 1) {
        let here = &offsets[at].1.text;
        let gap = gap(offsets[at].1, next);
        let after = offsets.get(at + 2).map(|(_, w)| &w.text);
        let goes_on = gap < pitch * TIGHT
            // The last separator, and the start of a key that wraps.
            || gap < pitch * SPACE
                && separator(&next.text)
                && after.is_none_or(|w| keylike(w) || odd(w))
            || gap < pitch * HOLE && after.is_none() && keylike(&next.text)
            || gap < pitch * HOLE
                && (separator(here)
                    || next.text == "|"
                    || random(&next.text)
                    || broken(&next.text)
                    || odd(&next.text) && next.text.contains(symbol))
            || (HOLE * pitch..LONGEST * pitch).contains(&gap)
                && (separator(here)
                    || keylike(&next.text)
                    || separator(&next.text)
                    || odd(&next.text));
        if !goes_on {
            break;
        }
        at += 1;
    }
    at
}
/// The last word that is not in another column.
fn extend_to_end(offsets: &Offsets, mut at: usize, pitch: f32) -> usize {
    while offsets
        .get(at + 1)
        .is_some_and(|(_, next)| gap(offsets[at].1, next) < pitch * LONGEST)
    {
        at += 1;
    }
    at
}
/// Whether a line stops at the separator after an address, so that the password wraps.
pub fn cut(text: &str, addresses: &[Range<usize>]) -> bool {
    addresses
        .last()
        .is_some_and(|a| matches!(text[a.end..].trim(), "|" | "I" | "¦"))
}
/// The rest of a login that continues on this line.
pub fn continuation(offsets: &Offsets, pitch: f32, expected: bool) -> Option<Range<usize>> {
    let (first, word) = offsets.first()?;
    if let Some(key) = keys(offsets, pitch, 12).first() {
        // The end of the password may come before the key.
        let before = offsets.iter().filter(|(r, _)| r.end <= key.start).count();
        if before <= 2 {
            return Some(first.start..key.end.max(offsets[before].0.end));
        }
    }
    let alone = offsets.len() == 1 || gap(word, offsets[1].1) >= pitch * SPACE;
    let part = word.text.len() >= 2 && keylike(&word.text) && alone;
    let capitals = word.text.chars().filter(char::is_ascii_uppercase).count();
    let part = part || word.text.len() >= 12 && capitals * 2 > word.text.len();
    let part = part || random(&word.text) || broken(&word.text);
    (part || word.text.contains('|') && odd(&word.text) || expected && odd(&word.text))
        .then(|| first.start..offsets[extend(offsets, 0, pitch)].0.end)
}
