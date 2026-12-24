//! Fictional stand-ins for detected values. The same value always gets the same
//! stand-in within one image. Only its length and public format (a provider
//! prefix or URI scheme) carry over, never any of its secret characters.
use super::{numeric, Word};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    net::IpAddr,
    ops::Range,
};

/// Placeholder text and where to draw it, in pixels from the mask's top left corner.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fill {
    pub text: String,
    pub em: f32,
    pub x: f32,
    pub baseline: f32,
}
const PREFIXES: [&str; 23] = [
    "github_pat_",
    "sk-proj-",
    "sk-ant-",
    "sk_live_",
    "sk_test_",
    "pk_live_",
    "pk_test_",
    "rk_live_",
    "rk_test_",
    "glpat-",
    "xoxb-",
    "xoxp-",
    "xoxa-",
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "AIza",
    "AKIA",
    "ASIA",
    "SG.",
    "sk-",
];
const SCHEMES: [&str; 9] = [
    "postgresql",
    "postgres",
    "mysql",
    "mongodb+srv",
    "mongodb",
    "rediss",
    "redis",
    "https",
    "http",
];

/// Characters that OCR confuses compare equal, so two readings of one value share a stand-in.
fn fold(text: &str) -> String {
    numeric(text)
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '_' | '‐' | '‑' | '–' | '—' => '-',
            'L' | 'i' => '1',
            _ => c.to_ascii_lowercase(),
        })
        .collect()
}
fn key(text: &str, kind: &str) -> String {
    let mut k = fold(text);
    if kind == "CARD" {
        k.retain(|c| c.is_ascii_digit())
    }
    k
}
fn unquote(text: &str) -> (&str, &str, &str) {
    let core = text.trim_start_matches(['"', '\'']);
    let open = &text[..text.len() - core.len()];
    let inner = core.trim_end_matches(['"', '\'', ',', ';']);
    (open, inner, &core[inner.len()..])
}
fn random(n: usize, len: usize, alphabet: &[u8]) -> String {
    let mut state = (n as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            alphabet[(state >> 32) as usize % alphabet.len()] as char
        })
        .collect()
}
const MIXED: &[u8] = b"abcdefghijkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
/// Long values end in EXAMPLE so that a reader can tell they are not a leaked key.
fn token(n: usize, len: usize) -> String {
    if len < 14 {
        format!("example{n}")
    } else {
        random(n, len - 7, MIXED) + "EXAMPLE"
    }
}
fn numbered(name: &str, n: usize) -> String {
    if n == 1 {
        name.into()
    } else {
        format!("{name}{n}")
    }
}
fn ip(v6: bool, n: usize) -> String {
    // Documentation ranges from RFC 5737 and RFC 3849.
    if v6 {
        return format!("2001:db8::{n:x}");
    }
    let host = (n - 1) % 254 + 1;
    match (n - 1) / 254 {
        0 => format!("192.0.2.{host}"),
        1 => format!("198.51.100.{host}"),
        2 => format!("203.0.113.{host}"),
        // Reserved, never routed.
        _ => std::net::Ipv4Addr::from(0xf000_0000 + n as u32).to_string(),
    }
}
fn card(value: &str, n: usize) -> String {
    const TEST: [&str; 5] = [
        "4242424242424242",
        "5555555555554444",
        "4000056655665556",
        "5105105105105100",
        "4111111111111111",
    ];
    let digits = TEST
        .get(n - 1)
        .map_or_else(|| format!("{n:016}"), |s| s.to_string());
    let gap = value.trim().chars().find(|c| matches!(c, ' ' | '-'));
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && i % 4 == 0 {
            out.extend(gap)
        }
        out.push(d)
    }
    out
}
/// The address in `user@10.0.0.7` or `redis://user:pass@10.0.0.7:6379`.
fn host(value: &str) -> Option<String> {
    let (_, tail) = value.rsplit_once('@')?;
    let end = tail.find([':', '/']).unwrap_or(tail.len());
    let ip = numeric(tail[..end].trim());
    ip.parse::<std::net::Ipv4Addr>().is_ok().then_some(ip)
}
fn invent(value: &str, kind: &str, host: Option<&str>, n: usize) -> String {
    let folded = fold(value);
    let len = folded.chars().count();
    match kind {
        "EMAIL" => return numbered("user", n) + "@" + host.unwrap_or("example.com"),
        "LOGIN" if value.contains('@') => {
            return numbered("user", n) + "@example.com|password";
        }
        "CARD" => return card(value, n),
        "PATH" => return numbered("user", n),
        "PEM" => return token(n, len),
        "IP" => return ip(value.contains(':'), n),
        _ => {}
    }
    if let Ok(parsed) = value.parse::<IpAddr>() {
        return ip(parsed.is_ipv6(), n);
    }
    if let Some((scheme, _)) = folded.split_once("://") {
        if let Some(s) = SCHEMES.iter().find(|s| fold(s) == scheme) {
            return if s.starts_with("http") {
                format!("{s}://{}.example.com", numbered("app", n))
            } else {
                let name = numbered("db", n) + ".example.com";
                match host {
                    Some(ip) => format!("{s}://{}:password@{ip}/app", numbered("user", n)),
                    None => format!("{s}://user:password@{name}/app"),
                }
            };
        }
    }
    let parts: Vec<_> = folded.split('.').map(|p| p.chars().count()).collect();
    if folded.starts_with("eyj") && parts.len() == 3 {
        let part = |i: usize| random(n + i, parts[i].saturating_sub(3).max(4), MIXED);
        return format!("eyJ{}.eyJ{}.{}", part(0), part(1), token(n, parts[2]));
    }
    if let Some(p) = PREFIXES.iter().find(|p| folded.starts_with(&fold(p))) {
        let rest = len - p.len();
        return if p.starts_with('A') && *p != "AIza" {
            let body = random(n, rest.max(16) - 7, b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567");
            format!("{p}{body}EXAMPLE")
        } else {
            format!("{p}{}", token(n, rest))
        };
    }
    if kind == "CUSTOM" {
        return if folded.contains('@') {
            numbered("user", n) + "@example.com"
        } else if value.contains('.') && !value.contains(' ') {
            numbered("host", n) + ".example.com"
        } else {
            numbered("Example", n)
        };
    }
    token(n, len)
}
/// One stand-in per `(value, kind)`, in order.
pub fn assign(values: &[(String, &'static str)]) -> Vec<String> {
    // A stand-in must never equal a real value elsewhere in the same image.
    let mut taken: HashSet<_> = values.iter().map(|(v, k)| key(unquote(v).1, k)).collect();
    taken.extend(values.iter().filter_map(|(v, _)| host(v)));
    let mut known: HashMap<String, String> = HashMap::new();
    let mut pick = |core: &str, kind: &str, host: Option<&str>| {
        known
            .entry(key(core, kind))
            .or_insert_with(|| {
                (1..)
                    .map(|n| invent(core, kind, host, n))
                    .find(|s| taken.insert(key(s, kind)))
                    .unwrap()
            })
            .clone()
    };
    values
        .iter()
        .map(|(value, kind)| {
            if *kind == "PEM" {
                let upper = value.to_uppercase();
                for edge in ["BEGIN", "END"] {
                    if upper.contains(edge) && upper.contains("PRIVATE") {
                        return format!("-----{edge} PRIVATE KEY-----");
                    }
                }
            }
            let (open, core, close) = unquote(value);
            // An address inside a login or database URL matches the same address on its own.
            let ip = host(core).map(|ip| pick(&ip, "IP", None));
            let text = pick(core, kind, ip.as_deref());
            format!("{open}{text}{close}")
        })
        .collect()
}

/// Share of the font size a character reaches above and below the baseline.
fn extent(text: &str) -> (f32, f32) {
    text.chars().fold((0.55, 0.), |(up, down): (f32, f32), c| {
        let (u, d) = match c {
            'g' | 'p' | 'q' | 'y' | ',' | ';' => (0.55, 0.21),
            'j' | '@' | 'Q' => (0.74, 0.21),
            '/' | '\\' | '|' | '(' | ')' | '[' | ']' | '{' | '}' => (0.83, 0.11),
            '_' => (0., 0.1),
            'a' | 'c' | 'e' | 'm'..='o' | 'r' | 's' | 'u'..='x' | 'z' => (0.55, 0.),
            '.' | ':' | '-' | '=' | '+' | '~' => (0., 0.),
            _ => (0.73, 0.),
        };
        (up.max(u), down.max(d))
    })
}
/// Font size and baseline of the longest word under `range`.
pub fn metrics(offsets: &[(Range<usize>, &Word)], range: &Range<usize>) -> Option<(f32, f32)> {
    let (_, w) = offsets
        .iter()
        .filter(|(r, _)| r.start < range.end && r.end > range.start)
        .max_by_key(|(r, _)| r.end.min(range.end) - r.start.max(range.start))?;
    let (up, down) = extent(&w.text);
    let tall = w.height / (up + down);
    // The character pitch is the better measure when the text is monospaced.
    let wide = w.width / w.text.chars().count() as f32 / super::PITCH;
    let em = if (wide / tall - 1.).abs() < 0.2 {
        wide
    } else {
        tall
    };
    Some((em, w.y + w.height - down * em))
}

#[test]
fn stand_ins_are_consistent_and_fictional() {
    let v = |s: &str, k| (s.to_owned(), k);
    let out = assign(&[
        v("bob@corp.io", "EMAIL"),
        v("10.0.0.7", "IP"),
        v("Bob @ corp.io", "EMAIL"),
        v("amy@corp.io", "EMAIL"),
        v("IO.0.0.7", "IP"),
        v("10.0.0.8", "IP"),
        v("fe80::1", "IP"),
        v("4929-1234-5678-9012", "CARD"),
        v("sam", "PATH"),
        v("postgres://root:hunter2@10.1.1.1/prod", "URI"),
        v("deploy@10.0.0.8", "EMAIL"),
        v("Acme", "CUSTOM"),
        v("build.corp.local", "CUSTOM"),
        v("-----BEGIN RSA PRIVATE KEY-----", "PEM"),
    ]);
    assert_eq!(
        out,
        [
            "user@example.com",
            "192.0.2.1",
            "user@example.com",
            "user2@example.com",
            "192.0.2.1",
            "192.0.2.2",
            "2001:db8::1",
            "4242-4242-4242-4242",
            "user",
            "postgres://user:password@192.0.2.3/app",
            "user@192.0.2.2",
            "Example",
            "host.example.com",
            "-----BEGIN PRIVATE KEY-----",
        ]
    );
}
#[test]
fn stand_in_keys_keep_only_prefix_and_length() {
    let secret = "sk-ant-Zq81LmWx07TtRv55KpQz";
    let v = [
        (format!("\"{secret}\""), "ENV"),
        (secret.to_owned(), "API KEY"),
        ("ghp_Zq81LmWx07TtRv55KpQz".to_owned(), "API KEY"),
        ("hunter2".to_owned(), "ENV"),
        ("AKIAQWERTYUIOPASDFGH".to_owned(), "API KEY"),
        ("eyJhbGciOi.eyJzdWIiOi.c2lnbmF0dXJlc2ln".to_owned(), "JWT"),
    ];
    let out = assign(&v);
    assert_eq!(out[0], format!("\"{}\"", out[1]));
    assert!(out[1].starts_with("sk-ant-") && out[1].ends_with("EXAMPLE"));
    assert_eq!(out[1].len(), secret.len());
    assert!(out[2].starts_with("ghp_") && out[2].len() == v[2].0.len());
    assert_eq!(out[3], "example1");
    assert!(out[4].starts_with("AKIA") && out[4].len() == 20);
    assert_eq!(out[5].matches(".").count(), 2);
    // The rest never depends on the secret, only on its length.
    let other = assign(&[("sk-ant-aaaaaaaaaaaaaaaaaaaa".to_owned(), "API KEY")]);
    assert_eq!(other[0], out[1]);
}
#[test]
fn stand_ins_never_collide() {
    let values: Vec<_> = (0..800)
        .flat_map(|i| {
            [
                (format!("p{}@corp.io", i % 200), "EMAIL"),
                (format!("10.0.{}.{}", i / 250, i % 250), "IP"),
                (format!("49291234{:08}", i % 200), "CARD"),
                (format!("pw{}", i % 200), "ENV"),
                (format!("ghp_{:020}", i % 200), "API KEY"),
            ]
        })
        // Real values that look like stand-ins must not be handed to anything else.
        .chain([
            ("user@example.com".to_owned(), "EMAIL"),
            ("192.0.2.1".to_owned(), "IP"),
        ])
        .collect();
    let out = assign(&values);
    // 800 addresses, 200 of each other kind, and the two that are already in use.
    assert_eq!(out.iter().collect::<HashSet<_>>().len(), 1602);
    assert!(!out
        .iter()
        .any(|s| s == "user@example.com" || s == "192.0.2.1"));
}
