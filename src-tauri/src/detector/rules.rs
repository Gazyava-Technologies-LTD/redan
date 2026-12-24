use super::{Settings, Span};
use regex::Regex;
use std::{net::IpAddr, ops::Range, sync::LazyLock};

macro_rules! re {
    ($p:expr) => {{
        static R: LazyLock<Regex> = LazyLock::new(|| Regex::new($p).unwrap());
        &*R
    }};
}
fn luhn(text: &str) -> bool {
    let digits: Vec<_> = text.chars().filter_map(|c| c.to_digit(10)).collect();
    (13..=19).contains(&digits.len())
        && !digits.iter().all(|d| *d == digits[0])
        && digits
            .iter()
            .rev()
            .enumerate()
            .map(|(i, &d)| {
                if i % 2 == 0 {
                    d
                } else if d >= 5 {
                    2 * d - 9
                } else {
                    2 * d
                }
            })
            .sum::<u32>()
            % 10
            == 0
}
pub fn provider() -> &'static Regex {
    re!(
        r#"(?i)(?:(?:\b[s5]k[-‐‑–—]|[spr]k_(?:live|test)_|gh[pou5sr][_-]|g[i1l]thub[_-]pat[_-]|g[l1i]pat-|x[o0]x[bpa]-|A[Il1]za|SG\.)[^\s"'`,;:()\[\]{}<>]{4,}|\b[s5pr]k[_ ]{0,3}(?:[l1I|]{1,2}ive|test)[_ ]{0,3}[a-z0-9]{16,}|(?:AK[I1l]A|A[S5][I1l]A)[\w]{16,})"#
    )
}
// Recover numeric OCR confusions only inside structured, validated candidates.
// Match in the original string so a multibyte glyph never changes geometry.
pub fn numeric(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            'O' | 'o' | 'Ø' | 'ø' => '0',
            'l' | 'I' | '|' => '1',
            'S' | 's' => '5',
            _ => c,
        })
        .collect()
}
/// Where a database URL starts in a word that ends before its host.
pub fn database(word: &str) -> Option<usize> {
    re!(r"(?i)\b(?:postgres(?:ql)?|mysql|mongodb(?:\+srv)?|rediss?):[^\s@]*$")
        .find(word)
        .map(|m| m.start())
}
pub fn continuation_prefix(text: &str) -> Option<&'static str> {
    if re!(r"(?i)(?:\b[s5]k-|gh[pousr]_|glpat-|github_pat_|xox[bpa]-|AIza|eyJ)[\w./+-]*$")
        .is_match(text)
    {
        return Some("API KEY");
    }
    if re!(r#"(?i)(?:KEY|PASSWORD|SECRET|TOKEN|DATABASE_URL)["']?\s*[:=]\s*["']?$"#).is_match(text)
    {
        return Some("ENV");
    }
    if re!(r"(?i)\b(?:Bearer|Basic)\s*$").is_match(text) {
        return Some("AUTH");
    }
    None
}
pub fn continuation(text: &str, explicit: bool) -> Option<Range<usize>> {
    let m = re!(r#"^[\w./+|=-]+"#).find(text)?;
    let s = m.as_str();
    let rest = &text[m.end()..];
    if !rest.is_empty() && !rest.starts_with(['"', '\'', ',', ';', ')', ']', '}', ' ']) {
        return None;
    }
    // A wrapped key may end in a short alphabetic fragment on its own row.
    // For a row containing prose require stronger evidence before extending.
    if s.trim_end_matches('=').contains('=')
        || rest.trim_start().starts_with(['=', ':'])
        || (!explicit
            && rest.starts_with(' ')
            && !s.chars().any(|c| c.is_numeric() || "_./+-".contains(c))
            && (s.len() < 12 || !s.chars().any(|c| c.is_uppercase())))
    {
        return None;
    }
    Some(m.range())
}
fn email() -> &'static Regex {
    // OCR can turn an l into a bullet.
    re!(r"(?i)[\w.%+|•-]+\s*@\s*[\w•-]+(?:\s*\.\s*[\w•-]+)+")
}
/// Every email address on a line, also read without the gaps that OCR adds.
pub fn addresses(text: &str, mended: Option<&(String, Vec<usize>)>) -> Vec<Range<usize>> {
    let mut out: Vec<_> = email().find_iter(text).map(|m| m.range()).collect();
    if let Some((mended, origin)) = mended {
        for m in email().find_iter(mended) {
            let range = super::restore(origin, m.range());
            out.retain(|r| r.end <= range.start || r.start >= range.end);
            out.push(range)
        }
        out.sort_by_key(|r| r.start)
    }
    out
}
pub fn find(text: &str, s: &Settings, pem: &mut bool) -> Vec<Span> {
    let mut out = vec![];
    if *pem || re!(r"(?i)-+\s*BEGIN\s+.*PRIVATE\s*KEY").is_match(text) {
        *pem = !re!(r"(?i)-+\s*END\s+.*PRIVATE\s*KEY").is_match(text);
        return vec![(0..text.len(), "PEM")];
    }
    let env = re!(
        r#"(?i)\b(?:[\w.-]*(?:KEY|SECRET|TOKEN|PASSWORD|PASSWD|PASSPHRASE|CREDENTIALS?|ACCESS_CODE)|DATABASE_URL|DB_URL|REDIS_URL)["']?\s*[:=]\s*("[^"]+"|'[^']+'|[^\s,;]+)"#
    );
    for c in env.captures_iter(text) {
        let v = c.get(1).unwrap();
        let mut end = v.end();
        // Some engines split a long credential into many words.
        if !v.as_str().starts_with(['"', '\'']) && text[end..].starts_with(' ') {
            let tail = &text[end..];
            end += tail.find(" #").unwrap_or(tail.len());
        }
        out.push((v.start()..end, "ENV"))
    }
    let mut add = |re: &Regex, kind| out.extend(re.find_iter(text).map(|m| (m.range(), kind)));
    // OCR will sometimes read digits as Ø or punctuation. Once a prefix
    // identifies a key, stop at a field boundary, never at an unknown glyph.
    add(provider(), "API KEY");
    add(
        re!(r"(?i)(?:[a-z0-9_-]{20,30}\.[a-z0-9_-]{6}\.[a-z0-9_-]{20,}|\d{6,12}:[a-z0-9_-]{25,})"),
        "API KEY",
    );
    add(re!(r"eyJ[\w-]+\s*\.\s*eyJ[\w-]+\s*\.\s*[\w-]+"), "JWT");
    add(re!(r#"eyJ[^\s"'`,;<>]{16,}"#), "JWT");
    // Any scheme, because OCR misreads the name. Only an address with a login matches.
    add(
        re!(r#"(?i)\b[a-z][a-z0-9+]*:{1,2}//[^/\s@]*:[^/\s]+@[^\s"']+"#),
        "URI",
    );
    // Vision reads the colons as quotes and dots, and a slash as a letter.
    add(
        re!(
            r#"(?i)\b(?:postgres(?:ql)?|mysql|mongodb(?:\+srv)?|rediss?)\s?[:;.,'’]{1,3}\s?(?:/[/l1I|]?|[l1I|]/)\s?[^\s@]*\s?[^\s@]*@[^\s"]+"#
        ),
        "URI",
    );
    if s.email {
        add(email(), "EMAIL")
    }
    for c in
        re!(r#"(?i)\b(?:Authorization\s*:\s*)?(?:Bearer|Basic)\s+([a-z0-9_./+=~-][^\s"'`,;<>]*)"#)
            .captures_iter(text)
    {
        out.push((c.get(1).unwrap().range(), "AUTH"))
    }
    if s.paths {
        for c in re!(r#"(?i)(?:[a-z]:\\Users\\|/(?:Users|home)/)([^/\\:"<>|\r\n]+?)(?:[/\\]|$)"#)
            .captures_iter(text)
        {
            out.push((c.get(1).unwrap().range(), "PATH"))
        }
    }
    if s.cards {
        for m in re!(r"\b(?:[0-9OoØølI|Ss][ -]?){12,18}[0-9OoØølI|Ss]\b").find_iter(text) {
            if m.as_str().bytes().filter(u8::is_ascii_digit).count() >= 9
                && luhn(&numeric(m.as_str()))
            {
                out.push((m.range(), "CARD"))
            }
        }
    }
    if s.ipv4 {
        for m in re!(r"\b(?:[0-9OoØølI|Ss]{1,3}\.){3}[0-9OoØølI|Ss]{1,3}\b").find_iter(text) {
            if m.as_str().bytes().filter(u8::is_ascii_digit).count() >= 3
                && numeric(m.as_str()).parse::<std::net::Ipv4Addr>().is_ok()
            {
                out.push((m.range(), "IP"))
            }
        }
    }
    if s.ipv4 || s.ipv6 {
        for m in re!(r"[a-fA-F0-9:.]{2,}").find_iter(text) {
            let candidate = m.as_str().trim_matches('.');
            let ip = if candidate.matches(':').count() == 1 {
                candidate.trim_start_matches(':').split(':').next().unwrap()
            } else {
                candidate
            };
            if let Ok(parsed) = ip.parse::<IpAddr>() {
                if (parsed.is_ipv4() && s.ipv4) || (parsed.is_ipv6() && s.ipv6) {
                    let start = m.start() + m.as_str().find(ip).unwrap();
                    out.push((start..start + ip.len(), "IP"))
                }
            }
        }
    }
    out
}
pub fn entropy(text: &str, ids: bool) -> Vec<Span> {
    re!(r"[A-Za-z0-9_+/-]{20,}={0,2}")
        .find_iter(text)
        .filter(|m| {
            let token = m.as_str();
            if !ids
                && re!(r"(?i)^(?:[0-9a-f]{40}|[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12})$")
                    .is_match(token)
            {
                return false;
            }
            let mut counts = [0usize; 128];
            for b in token.bytes() {
                counts[b as usize] += 1
            }
            counts
                .into_iter()
                .filter(|&n| n > 0)
                .map(|n| {
                    let p = n as f64 / token.len() as f64;
                    -p * p.log2()
                })
                .sum::<f64>()
                >= 3.5
        })
        .map(|m| (m.range(), "TOKEN"))
        .collect()
}
