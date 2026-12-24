use super::*;
fn word(s: &str, x: f32) -> Word {
    Word {
        text: s.into(),
        x,
        y: 10.,
        width: s.chars().count() as f32 * 10.,
        height: 16.,
    }
}
fn scan(s: &str) -> Vec<Hit> {
    Detector::new(&Settings::default())
        .unwrap()
        .scan(&[vec![word(s, 0.)]])
}
#[test]
fn slice() {
    let hits = scan("API_KEY=sk_live_abc123");
    assert_eq!(hits.len(), 1);
    let h = &hits[0];
    assert_eq!((h.x, h.y, h.width, h.height), (77, 7, 146, 22));
    assert_eq!(scan("🌐 /home/sam/tmp")[0].x, 77);
    assert_eq!(scan(r"C:\Users\Jane Doe\test")[0].width, 86);
}
#[test]
fn multiword() {
    let h = Detector::new(&Settings::default()).unwrap().scan(&[vec![
        word("DATABASE_URL", 0.),
        word("=", 130.),
        word("secret", 150.),
        word("part", 220.),
    ]]);
    assert_eq!((h[0].x, h[0].width), (147, 116));
}
#[test]
fn fragments() {
    let h = Detector::new(&Settings::default()).unwrap().scan(&[vec![
        word("ghp", 0.),
        word("_", 31.),
        word("1234abcdef", 42.),
    ]]);
    assert_eq!((h.len(), h[0].x, h[0].width), (1, -3, 148));
}
/// Lays words out on one line, each after a gap in characters.
fn split(words: &[(&str, f32)]) -> OcrLine {
    let mut x = 0.;
    words
        .iter()
        .map(|(s, gap)| {
            let w = word(s, x + gap * 10.);
            x = w.x + w.width;
            w
        })
        .collect()
}
#[test]
fn values_split_by_ocr_are_covered_whole() {
    // Word breaks and gaps as Tesseract reports them. The first word is not part of the value.
    let cases: [(&[(&str, f32)], &str); 10] = [
        (
            &[("to", 0.), ("maya.", 1.3), ("Lindqvist@orbit.dev", 0.5)],
            "EMAIL",
        ),
        (
            &[
                ("to", 0.),
                ("maya", 1.3),
                (".lindqvist", 0.7),
                ("@orbit", 0.6),
                (".dev", 0.9),
            ],
            "EMAIL",
        ),
        (
            &[
                ("db", 0.),
                ("postgres:", 1.3),
                ("//admin:hunter2pass@db", 0.8),
                (".orbit.dev", 0.7),
            ],
            "URI",
        ),
        (
            &[
                ("db", 0.),
                ("postgres://admin:hunter", 1.3),
                ("2pass@db.orbit.dev", 0.7),
            ],
            "URI",
        ),
        (
            &[
                ("db", 0.),
                ("Pedis:", 1.3),
                ("//:s3cr3tpw@10.0.4.17:", 0.6),
                ("6379/0", 0.6),
            ],
            "URI",
        ),
        (
            &[
                ("x", 0.),
                ("eyJhbGciOi.eyJzdWIiOi.", 1.3),
                ("dBj", 0.5),
                ("ftJeZ4C", 0.6),
            ],
            "JWT",
        ),
        (
            &[("x", 0.), ("eyJhbGci|i.eyJzdWIiOi.dBj}tJeZ4C", 1.3)],
            "JWT",
        ),
        (
            &[("x", 0.), ("sk_live", 1.3), ("51HxQ2mKz8VbNcRt4LpW", 0.1)],
            "API KEY",
        ),
        (
            &[("x", 0.), ("ghp_x7Kd92LmQp4RtVw8", 1.3), ("1ZsYb3Nc", 0.6)],
            "API KEY",
        ),
        (&[("ip", 0.), ("192.168.", 1.3), ("14.27", 0.6)], "IP"),
    ];
    for (words, kind) in cases {
        let mut line = split(words);
        let end = line.last().map_or(0., |w| w.x + w.width) as i32;
        line.push(word("next", end as f32 + 13.));
        let hits = Detector::new(&Settings::default()).unwrap().scan(&[line]);
        assert_eq!(hits.len(), 1, "{words:?} {hits:?}");
        let h = &hits[0];
        let start = words[0].0.len() as i32 * 10 + 13;
        assert_eq!(
            (h.kind, h.x, h.x + h.width),
            (kind, start - 3, end + 3),
            "{words:?}"
        );
    }
}
/// The first pixel and the last one that each row's masks cover, without the bleed.
fn covered(rows: &[OcrLine], s: &Settings) -> Vec<Option<(i32, i32)>> {
    let mut lines = rows.to_vec();
    for (i, w) in lines
        .iter_mut()
        .enumerate()
        .flat_map(|(i, l)| l.iter_mut().map(move |w| (i, w)))
    {
        w.y = 10. + i as f32 * 22.;
    }
    let hits = Detector::new(s).unwrap().scan(&lines);
    let shown: Vec<_> = hits.iter().filter(|h| !h.strict).collect();
    (0..rows.len() as i32)
        .map(|i| {
            let row = shown.iter().filter(|h| h.y == 7 + i * 22);
            row.map(|h| (h.x + 3, h.x + h.width - 3))
                .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
        })
        .collect()
}
fn width(row: &OcrLine) -> i32 {
    row.last().map_or(0, |w| (w.x + w.width) as i32)
}
#[test]
fn logins_are_covered_whole() {
    // Words and gaps as Windows OCR returns them for `email|password|key`, where the key
    // wraps. A wide gap is text that it left out.
    type Row<'a> = &'a [(&'a str, f32)];
    let rows: [(Row, Row); 11] = [
        (
            &[("marlow.finch7q@example.com|TQ5rW4pEs*uQ*423|", 0.)],
            &[("DCMPB5U4MOS7AF5R2FQUOSBEGZGSYEBA", 0.)],
        ),
        (
            &[("tessa.qui1140@example.comlgqYPt!#CLoexapF%l", 0.)],
            &[("M4M12YHZ2NARTBNLZGCJN4QAVSYEEFNP", 0.)],
        ),
        (
            &[("marlowfinch7q@exampleI_devlTQ5rW4pEs*uQ*4231", 0.)],
            &[("DCMPB5U4MOS7AF5R2FQUOSBEGZGSYEBA", 0.)],
        ),
        (
            &[
                ("ma", 0.),
                ("rlow.", 0.3),
                ("finch7q@o", 0.5),
                ("rbitmail", 0.3),
                (".", 0.4),
                ("dev", 0.4),
                ("I", 0.4),
                ("TQ5", 0.4),
                ("rW4pEs*uQ*423", 0.3),
                ("ID", 0.5),
            ],
            &[("CMPB5U4t0S7AF5R2FQUOSBEGZGSYEBA", 0.)],
        ),
        (
            &[
                ("dovie", 0.),
                (".", 0.4),
                ("sandor6k@example.com", 0.5),
                ("I", 0.4),
                ("!", 8.8),
                ("qF%T%hM", 0.5),
                ("I", 0.4),
                ("KZO", 0.5),
            ],
            &[("F2Y145MAYV5UNGHNPYFTUQBWFC4V2", 0.)],
        ),
        (
            &[
                ("j", 0.),
                ("unip.harrow3e@example.org", 0.5),
                ("I", 0.5),
                ("I", 16.9),
                ("XCI", 0.4),
            ],
            &[("VWF6E2B7AYYAEFFHQ2VY545FBTF6B", 0.)],
        ),
        (
            &[
                ("rbit.", 0.),
                ("dev", 0.4),
                ("I", 0.4),
                ("uM9tUnvj", 0.5),
                ("uyf*5$Vo", 0.4),
                ("I", 0.4),
                ("DGGCQPZ", 0.4),
            ],
            &[("Q27SLE106ERNNBER24PDCLSX1", 0.)],
        ),
        (
            &[
                ("pellam.crest9a@example.net", 0.),
                ("I", 0.5),
                ("xq9AKw54XRkXG$g", 0.4),
            ],
            &[("HI", 0.), ("UN117WCERKH46RN2Y7U4UECRCRWTBIZ5", 0.4)],
        ),
        (
            &[
                ("o", 0.),
                (")rrin", -0.3),
                ("_", 0.2),
                ("vale82@or", 0.2),
                ("bit.", -0.3),
                ("dev", 0.4),
                ("I", 0.4),
                ("uM9tUnvjuyf*5$Vo", 0.4),
            ],
            &[("DGGCQPZQ27SLE106ERNNBER24PDCLSX1", 0.)],
        ),
        (
            &[("amy@example.com", 0.), ("|", 1.), ("Hunter2!pass", 1.)],
            &[("KZOF", 0.), ("2YI45MAYV5UNGHNPYFTUQBWFC4V2", 0.2)],
        ),
        (
            &[("\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}", 0.)],
            &[("KZOF2Y145MAYV5UNGHNPYFTUQBWFC4V2", 0.)],
        ),
    ];
    for (login, key) in rows {
        let next = split(&[("Thanks", 0.), ("for", 1.1), ("buying", 1.1)]);
        let rows = [split(login), split(key), next];
        let found = covered(&rows, &Settings::default());
        let whole = |row| Some((0, width(row)));
        assert_eq!(found, [whole(&rows[0]), whole(&rows[1]), None], "{login:?}");
    }
}
#[test]
fn logins_without_a_key() {
    for text in [
        "bob@corp.io:hunter2",
        "bob@corp.io|qwerty",
        "bob@corp.io;Pa55word",
        "bob@corp.io:pass/w0rd|JBSWY3DPEHPK3PXP",
    ] {
        let row = split(&[("login", 0.), (text, 1.1), ("works", 1.1)]);
        let end = 61 + text.len() as i32 * 10;
        let found = covered(&[row], &Settings::default());
        assert_eq!(found, [Some((61, end))], "{text}");
    }
    // The password stays covered in a profile that shows email addresses.
    let s = Settings {
        email: false,
        ..Settings::default()
    };
    let found = covered(&[split(&[("bob@corp.io:hunter2", 0.)])], &s);
    assert_eq!(found, [Some((110, 190))]);
}
#[test]
fn text_like_a_login_stays_visible() {
    let s = Settings {
        email: false,
        ipv4: false,
        ..Settings::default()
    };
    for text in [
        "git@github.com:acme/app.git",
        "scp notes.txt bob@corp.io:~/notes",
        "root@web1.corp.io:/etc# ls",
        "ssh bob@corp.io:2222",
        "https://bob@corp.io:8443/a",
        "bob@corp.io, amy@corp.io; joe@corp.io.",
        "bob@corp.io;amy@corp.io",
        "<bob@corp.io>: 550 unknown user",
        "mailto:bob@corp.io?subject=Hello",
        "Write to bob@corp.io I think that works",
        "bob@corp.io | www.corp.io | +380 44 123 4567",
        "bob@corp.io | LinkedIn | Kyiv office 4B",
        "npm i @acme/kit@1.2.3 | tee install.log",
        "uses: actions/checkout@f0447bf06aa65bf41cbcb8dc59be1676534b620c",
        "IBAN UA213223130000026007233566001",
        "GB29 NWBK 6016 1331 9268 19",
        "MD5 D41D8CD98F00B204E9800998ECF8427E",
        "id 01ARZ3NDEKTSV4RRFFQ69G5FAV",
        "MAX_UPLOAD_SIZE_IN_BYTES_2026",
        "INVOICE 2026 PAYMENT DUE 31 DECEMBER",
        "| id | GPT4oMini2 | yes |",
    ] {
        let words: Vec<_> = text.split(' ').map(|w| (w, 1.1)).collect();
        let rows = [split(&words), split(&[("OK", 0.), ("thanks", 1.1)])];
        assert_eq!(covered(&rows, &s), [None, None], "{text}");
        // In proportional text the spaces are narrower than in monospaced text.
        let words: Vec<_> = text.split(' ').map(|w| (w, 0.7)).collect();
        assert_eq!(covered(&[split(&words)], &s), [None], "{text}");
    }
    // Text that could not be read is only covered next to a key.
    let unread = "\u{fffd}".repeat(20);
    let rows = [split(&[(&unread, 0.)]), split(&[("Thanks", 0.)])];
    assert_eq!(covered(&rows, &Settings::default()), [None, None]);
}
#[test]
fn words_near_an_address_stay_visible() {
    let line = split(&[
        ("Done.", 0.),
        ("bob@corp.io", 1.4),
        ("or", 1.2),
        ("-", 1.5),
        ("amy@corp.io", 1.5),
        ("now", 1.2),
    ]);
    let hits = Detector::new(&Settings::default()).unwrap().scan(&[line]);
    let boxes: Vec<_> = hits.iter().map(|h| (h.x, h.width)).collect();
    assert_eq!(boxes, [(61, 116), (243, 116)]);
}
#[test]
fn boxes_stretched_over_the_next_word() {
    // Tesseract sometimes reports the first word as wide as the rest of the line.
    let line = vec![
        Word {
            width: 400.,
            ..word("URL=postgres:", 0.)
        },
        word("//admin:", 136.),
        word("hunter2@db.dev", 222.),
    ];
    let hits = Detector::new(&Settings::default()).unwrap().scan(&[line]);
    assert_eq!(hits.len(), 1);
    assert!((37..=42).contains(&hits[0].x), "{hits:?}");
    assert_eq!(hits[0].x + hits[0].width, 365);
}
#[test]
fn database_login_that_ocr_skipped() {
    // What Windows OCR returned for postgres://admin:hunter2pass@db.orbit.dev:5432/app.
    let at = |text: &str, x, width| Word {
        width,
        ..word(text, x)
    };
    let mut line = vec![
        at("db", 20.5, 15.),
        at("postgres:", 45.5, 72.),
        at(".orbit.", 308.5, 53.),
        at("dev:5432/app", 365.5, 99.),
        at("0k", 474.5, 15.5),
    ];
    let hits = Detector::new(&Settings::default())
        .unwrap()
        .scan(&[line.clone()]);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!((hits[0].kind, hits[0].x, hits[0].width), ("URI", 42, 426));
    // A name and a value in separate columns are not a URL.
    line[2].text = "running".into();
    line.truncate(3);
    assert!(Detector::new(&Settings::default())
        .unwrap()
        .scan(&[line])
        .is_empty());
}
#[test]
fn database_url_with_misread_punctuation() {
    // What Vision returned for postgres://admin:hunter2pass@db.orbit.dev:5432/app.
    let line = [
        ("b", 29., 6.),
        ("postgres'.", 46., 71.),
        ("/l", 123., 12.),
        ("admin'.", 139., 46.),
        ("hunter2pass@db.", 189., 122.),
        ("orbit.", 315., 46.),
        ("dev.'", 366., 29.),
        ("5432/app", 399., 65.),
        ("ok", 475., 15.),
    ]
    .map(|(text, x, width)| Word {
        width,
        ..word(text, x)
    });
    let hits = Detector::new(&Settings::default())
        .unwrap()
        .scan(&[line.to_vec()]);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!((hits[0].kind, hits[0].x, hits[0].width), ("URI", 43, 424));
}
#[test]
fn custom_terms_split_by_ocr() {
    let lines = [split(&[("to", 0.), ("maya.", 1.3), ("lindqvist", 0.6)])];
    let s = Settings {
        literals: "maya.lindqvist".into(),
        ..Default::default()
    };
    let hits = Detector::new(&s).unwrap().scan(&lines);
    assert_eq!((hits.len(), hits[0].kind), (1, "CUSTOM"));
    let hits = find(&lines, "maya.lindqvist", 0);
    assert_eq!((hits.len(), hits[0].x, hits[0].width), (1, 33, 146));
}
#[test]
fn cards() {
    assert!(scan("4111 1111 1111 1112").is_empty());
    assert_eq!(scan("4111-1111-1111-1111")[0].kind, "CARD")
}
#[test]
fn providers() {
    for p in [
        "sk-",
        "sk-ant-",
        "sk_live_",
        "pk_live_",
        "rk_live_",
        "ghp_",
        "gho_",
        "ghu_",
        "ghs_",
        "github_pat_",
        "glpat-",
        "AKIA",
        "ASIA",
        "xoxb-",
        "xoxp-",
        "xoxa-",
        "AIza",
        "SG.",
    ] {
        assert_eq!(
            scan(&format!("{p}A234567890123456"))[0].kind,
            "API KEY",
            "{p}"
        )
    }
    for t in [
        "123456789:abcdefghijklmnopqrstuvwxyz1234",
        "abcdefghijklmnopqrstuv.abcdef.abcdefghijklmnopqrstuv",
        "eyJabc.eyJdef.ghi",
        "Authorization: Bearer abc",
        "Basic Zm9vOmJhcg==",
        "postgres://u:p@localhost/db",
        "mongodb+srv://u:p@x",
        "redis://:password@host",
        "mysql://user:pw@host",
    ] {
        assert!(!scan(t).is_empty(), "{t}")
    }
}
#[test]
fn pem() {
    let lines = [
        "-----BEGIN RSA PRIVATE KEY-----",
        "foo",
        "-----END RSA PRIVATE KEY-----",
        "ok",
    ]
    .map(|s| vec![word(s, 0.)]);
    assert_eq!(
        Detector::new(&Settings::default())
            .unwrap()
            .scan(&lines)
            .len(),
        3
    )
}
#[test]
fn pii() {
    let text = "a@example.org 127.0.0.1:8000 [2001:db8::1] /Users/paul/dev";
    assert_eq!(scan(text).len(), 4);
    assert!(scan("999.1.2.3").is_empty());
    let config = Settings {
        email: false,
        ipv4: false,
        ipv6: false,
        paths: false,
        cards: false,
        ..Default::default()
    };
    assert!(Detector::new(&config)
        .unwrap()
        .scan(&[vec![word(text, 0.)]])
        .is_empty())
}
#[test]
fn custom() {
    let mut s = Settings {
        literals: "Acme+".into(),
        patterns: r"\w+\.corp\.local".into(),
        ..Default::default()
    };
    assert_eq!(
        Detector::new(&s)
            .unwrap()
            .scan(&[vec![word("acme+ dev.corp.local", 0.)]])
            .len(),
        2
    );
    s.patterns = "[".into();
    assert!(Detector::new(&s).is_err())
}
#[test]
fn strict() {
    assert!(scan("abcdef0123456789abcdef0123456789abcdef01 550e8400-e29b-41d4-a716-446655440000 aaaaaaaaaaaaaaaaaaaaaaaaa").is_empty());
    assert!(scan("0aQ3tFn9sYx4u7x+d/eAfB2K")[0].strict);
    assert_eq!(
        rules::entropy("abcdef0123456789abcdef0123456789abcdef01", true).len(),
        1
    )
}
#[test]
fn ocr_substitutions_do_not_expose_suffixes() {
    for glyph in ["Ø", "ø", "|", "•", "0"] {
        let key = format!("sk-ant-32{glyph}1357902468135790");
        let hits = scan(&format!("'{key}', next"));
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].x, hits[0].width), (7, 266));
    }
    let parts = vec![
        word("Key", 0.),
        word("sk-ant-32", 36.),
        word("Ø1357902468135790", 132.),
    ];
    let h = Detector::new(&Settings::default()).unwrap().scan(&[parts]);
    assert_eq!((h.len(), h[0].width), (1, 272));
}
#[test]
fn ocr_numeric_correction() {
    for (s, k) in [
        ("5k-ant-1lo03D5aaa", "API KEY"),
        ("A1zaSyC20_o1YZ", "API KEY"),
        ("I92.168.O.1", "IP"),
        ("4I11 1111 1111 1111", "CARD"),
    ] {
        assert_eq!(scan(s)[0].kind, k);
    }
    assert!(scan("I92.168.999.1").is_empty());
    assert!(scan("4I11 1111 1111 1112").is_empty());
}
#[test]
fn wrapped_credentials() {
    for key in [
        "sk-ant-abcdef1234",
        "API_TOKEN=",
        "Authorization: Bearer",
        "ghp_",
        "eyJabc.eyJaaa.",
    ] {
        let lines = [key, "U49u5p-QWii42T", "048444end", "next=value"]
            .into_iter()
            .enumerate()
            .map(|(i, t)| {
                vec![Word {
                    y: i as f32 * 22.,
                    ..word(t, 4.)
                }]
            })
            .collect::<Vec<_>>();
        let hits = Detector::new(&Settings::default()).unwrap().scan(&lines);
        assert!(
            hits.iter().any(|h| h.y == 19 && h.width == 146),
            "{key} {hits:?}"
        );
        assert_eq!(hits.last().unwrap().y, 41, "{key}");
    }
}
#[test]
fn wrapped_alphabetic_suffix() {
    let lines = ["ghp_abcd", "efghijkl", "xyz", "next = value"]
        .into_iter()
        .enumerate()
        .map(|(i, t)| {
            vec![Word {
                y: i as f32 * 20.,
                ..word(t, 5.)
            }]
        })
        .collect::<Vec<_>>();
    let hits = Detector::new(&Settings::default()).unwrap().scan(&lines);
    assert_eq!(hits.len(), 3);
    assert_eq!((hits[2].y, hits[2].width), (37, 36));
}
#[test]
fn legacy_preferences() {
    let old: Settings =
        serde_json::from_str(r#"{"theme":"Nord","shortcutEnabled":false,"folder":"Screenshots"}"#)
            .unwrap();
    assert_eq!(old.theme, "Nord");
    assert!(!old.shortcut_enabled && old.sanitize_enabled && !old.frame);
    assert_eq!(old.folder, "Screenshots");
    assert_eq!(old.sanitize_shortcut, Settings::default().sanitize_shortcut);
}
#[test]
fn unrelated_rows_are_excluded() {
    let lines = [
        vec![word("sk-live-ABC12345", 0.)],
        vec![Word {
            y: 32.,
            ..word("ordinary text", 0.)
        }],
        vec![Word {
            y: 210.,
            ..word("0909xxx", 0.)
        }],
    ];
    assert_eq!(
        Detector::new(&Settings::default())
            .unwrap()
            .scan(&lines)
            .len(),
        1
    )
}
#[test]
fn finds_every_occurrence() {
    let lines = [
        vec![word("Orbit", 0.), word("api.orbit.dev", 70.)],
        vec![],
        vec![word("Zoë", 0.), word("Lee", 40.), word("ZOËLEE", 100.)],
        vec![word("or", 0.), word("bit", 21.)],
    ];
    let boxes = |term| -> Vec<_> {
        find(&lines, term, 0)
            .iter()
            .map(|h| (h.kind, h.x, h.width))
            .collect()
    };
    assert_eq!(
        boxes("orbit"),
        [("MATCH", 0, 50), ("MATCH", 110, 50), ("MATCH", 0, 51)]
    );
    assert_eq!(boxes(" zoë  lee "), [("MATCH", 0, 70), ("MATCH", 100, 60)]);
    // Punctuation is literal, and an empty term matches nothing.
    assert_eq!(boxes("t.d"), [("MATCH", 150, 30)]);
    assert!(boxes(".*").is_empty() && boxes(" ").is_empty());
}
#[test]
fn hits_carry_placeholders_without_the_original() {
    let lines = ["mail bob@corp.io", "from 10.1.2.3", "cc bob@corp.io"]
        .map(|s| s.split(' ').map(str::to_owned).collect::<Vec<_>>())
        .into_iter()
        .enumerate()
        .map(|(row, words)| {
            let mut x = 0.;
            words
                .iter()
                .map(|s| {
                    let w = Word {
                        y: row as f32 * 60.,
                        ..word(s, x)
                    };
                    x += w.width + 10.;
                    w
                })
                .collect()
        })
        .collect::<Vec<_>>();
    let hits = Detector::new(&Settings::default()).unwrap().scan(&lines);
    let text: Vec<_> = hits
        .iter()
        .map(|h| h.fill.as_ref().unwrap().text.as_str())
        .collect();
    assert_eq!(text, ["user@example.com", "192.0.2.1", "user@example.com"]);
    assert_eq!(hits[0].fill, hits[2].fill);
    assert!(!format!("{hits:?}").contains("corp"));
}
fn found(s: &Settings, text: &str) -> Vec<&'static str> {
    let hits = Detector::new(s).unwrap().scan(&[vec![word(text, 0.)]]);
    let shown = hits.iter().filter(|h| !h.strict || s.strict);
    shown.map(|h| h.kind).collect()
}
#[test]
fn presets() {
    let text =
        "a@example.org 127.0.0.1 card 4111-1111-1111-1111 0aQ3tFn9sYx4u7x+d/eAfB2K sk-ant-testabc";
    let mut s = Settings::default();
    for (profile, kinds) in [
        (Profile::Developer, vec!["EMAIL", "IP", "API KEY"]),
        (Profile::Personal, vec!["EMAIL", "IP", "CARD", "API KEY"]),
        (
            Profile::Streaming,
            vec!["EMAIL", "IP", "CARD", "API KEY", "TOKEN"],
        ),
    ] {
        s.choose(profile);
        assert_eq!(found(&s, text), kinds, "{profile:?}");
    }
    assert!(!s.same_scan(&Settings::default()));
    let strict = Settings {
        strict: true,
        ..Settings::default()
    };
    assert!(strict.same_scan(&Settings::default()));
}
#[test]
fn every_profile_masks_credentials_and_private_terms() {
    let mut s = Settings {
        literals: "Acme".into(),
        ..Default::default()
    };
    s.add_custom().unwrap();
    s.edit_rules(|r| {
        *r = Rules {
            email: false,
            ipv4: false,
            ipv6: false,
            cards: false,
            qr: false,
            paths: false,
            identifiers: false,
            strict: false,
        }
    })
    .unwrap();
    for (profile, _) in s.clone().profiles() {
        s.choose(profile);
        assert_eq!(found(&s, "Acme sk-ant-testabc"), ["CUSTOM", "API KEY"]);
    }
}
#[test]
fn changing_a_preset_starts_a_custom_profile() {
    let mut s = Settings::default();
    s.edit_rules(|r| r.email = false).unwrap();
    assert_eq!(
        (s.profile, s.profile_name()),
        (Profile::Custom(0), "Custom")
    );
    s.edit_rules(|r| r.paths = false).unwrap();
    assert_eq!(s.custom.len(), 1);
    s.choose(Profile::Streaming);
    assert!(s.email && s.paths && s.strict);
    // Strict mode can be switched off without leaving the preset.
    s.strict = false;
    s.remember();
    assert_eq!(s.profile, Profile::Streaming);
    s.edit_rules(|r| r.cards = false).unwrap();
    assert_eq!(s.profile_name(), "Custom 2");
    s.choose(Profile::Custom(0));
    assert!(!s.email && !s.paths && s.cards);
    s.delete_custom();
    assert_eq!((s.profile, s.custom.len()), (Profile::Personal, 1));
    assert!(s.email && s.paths);
    while s.add_custom().is_ok() {}
    assert_eq!(s.custom.len(), 8);
    s.choose(Profile::Personal);
    assert!(s.edit_rules(|r| r.email = false).is_err());
    assert!(s.email);
}
#[test]
fn profile_names() {
    let mut s = Settings::default();
    s.add_custom().unwrap();
    for (name, ok) in [
        ("  Work \n laptop ", true),
        (" ", false),
        ("streaming", false),
        ("abcdefghijklmnopqrstuvwxyz", false),
    ] {
        s.custom[0].name = name.into();
        assert_eq!(s.check_names().is_ok(), ok, "{name}");
        if ok {
            assert_eq!(s.custom[0].name, "Work laptop");
        }
    }
}
#[test]
fn preferences_without_profiles_keep_their_detectors() {
    let load = |json: &str| {
        let mut s: Settings = serde_json::from_str(json).unwrap();
        s.settle();
        s
    };
    assert_eq!(load("{}").profile, Profile::Personal);
    let s = load(r#"{"strict":true}"#);
    assert!(s.strict && s.profile == Profile::Personal);
    assert_eq!(load(r#"{"cards":false}"#).profile, Profile::Developer);
    let s = load(r#"{"email":false,"identifiers":true}"#);
    assert_eq!(s.profile_name(), "Custom");
    assert!(!s.email && s.identifiers && s.custom[0].rules == s.rules());
    let again = load(&serde_json::to_string(&s).unwrap());
    assert!(again == s);
    // A profile that no longer exists must not change what is detected.
    let s = load(r#"{"paths":false,"profile":{"Custom":4}}"#);
    assert!(!s.paths && s.profile == Profile::Custom(0));
    // Detectors that a saved profile does not list stay on.
    let s = load(r#"{"custom":[{"name":"Old","rules":{"email":false}}]}"#);
    assert!(!s.custom[0].rules.email && s.custom[0].rules.paths);
}

/// Draws a code with its quiet zone, `unit` pixels per module, in the given shades.
fn draw_code(im: &mut RgbaImage, at: (u32, u32), unit: u32, ink: [u8; 3], paper: [u8; 3]) -> u32 {
    let code = qrcode::QrCode::new("WIFI:T:WPA;S:Home;P:hunter2-hunter2;;").unwrap();
    let (n, cells) = (code.width() as u32, code.to_colors());
    for y in 0..(n + 8) * unit {
        for x in 0..(n + 8) * unit {
            let (i, j) = ((x / unit).wrapping_sub(4), (y / unit).wrapping_sub(4));
            let dark = i < n && j < n && cells[(j * n + i) as usize] == qrcode::Color::Dark;
            let [r, g, b] = if dark { ink } else { paper };
            im.put_pixel(at.0 + x, at.1 + y, image::Rgba([r, g, b, 255]));
        }
    }
    n * unit
}
fn codes(im: &RgbaImage) -> Vec<Hit> {
    let mut found = Detector::new(&Settings::default()).unwrap().codes(im);
    found.sort_by_key(|h| (h.y, h.x));
    found
}
fn page() -> RgbaImage {
    RgbaImage::from_pixel(420, 420, image::Rgba([90, 90, 90, 255]))
}
/// Covers the code, and nothing past its quiet zone.
fn frames(hit: &Hit, at: (u32, u32), unit: u32, size: u32) -> bool {
    let quiet = 4 * unit as i32;
    let inside = |start: i32, len: i32, at: u32| {
        let first = at as i32 + quiet;
        let last = first + size as i32;
        (first - quiet..=first).contains(&start) && (last..=last + quiet).contains(&(start + len))
    };
    hit.kind == "QR CODE" && inside(hit.x, hit.width, at.0) && inside(hit.y, hit.height, at.1)
}
#[test]
fn qr_codes_in_any_shade() {
    for (ink, paper) in [
        ([0; 3], [255; 3]),
        ([235; 3], [20; 3]),
        ([88, 101, 242], [255; 3]),
        ([150; 3], [235; 3]),
        ([60; 3], [18; 3]),
    ] {
        for unit in [2, 3, 8] {
            let mut im = page();
            let size = draw_code(&mut im, (31, 47), unit, ink, paper);
            let found = codes(&im);
            assert_eq!(found.len(), 1, "{ink:?} on {paper:?} at {unit}: {found:?}");
            assert!(frames(&found[0], (31, 47), unit, size), "{found:?}");
        }
    }
}
#[test]
fn qr_code_that_cannot_be_read() {
    let mut im = page();
    let size = draw_code(&mut im, (10, 10), 6, [0; 3], [255; 3]);
    let middle = 10 + 4 * 6 + size / 2;
    for y in middle - 30..middle + 30 {
        for x in middle - 30..middle + 30 {
            im.put_pixel(x, y, image::Rgba([255, 0, 0, 255]));
        }
    }
    let found = codes(&im);
    assert!(
        found.len() == 1 && frames(&found[0], (10, 10), 6, size),
        "{found:?}"
    );
}
#[test]
fn neighboring_qr_codes_are_separate() {
    let mut im = page();
    let mut spots = vec![];
    for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let step = (qrcode::QrCode::new("WIFI:T:WPA;S:Home;P:hunter2-hunter2;;")
            .unwrap()
            .width()
            + 8) as u32
            * 4;
        let at = (20 + i * step, 20 + j * step);
        spots.push((at, draw_code(&mut im, at, 4, [0; 3], [255; 3])));
    }
    let found = codes(&im);
    assert_eq!(found.len(), 4, "{found:?}");
    for (hit, (at, size)) in found.iter().zip(spots) {
        assert!(frames(hit, at, 4, size), "{found:?}");
    }
}
#[test]
fn shapes_like_qr_corners_are_ignored() {
    // Selected checkboxes, evenly spaced, have the same outline as corner squares.
    let mut im = RgbaImage::from_pixel(400, 400, image::Rgba([255; 4]));
    for (row, col) in (0..5).flat_map(|r| (0..5).map(move |c| (r, c))) {
        for (y, x) in (0..21u32).flat_map(|y| (0..21u32).map(move |x| (y, x))) {
            let ring = y.abs_diff(10).max(x.abs_diff(10));
            if !(5..=7).contains(&ring) {
                im.put_pixel(
                    20 + col * 80 + x,
                    20 + row * 80 + y,
                    image::Rgba([0, 0, 0, 255]),
                );
            }
        }
    }
    assert!(codes(&im).is_empty());
    assert!(codes(&RgbaImage::new(1, 1)).is_empty());
    assert!(codes(&RgbaImage::new(0, 0)).is_empty());
}
#[test]
fn qr_codes_can_be_turned_off() {
    let mut im = page();
    draw_code(&mut im, (0, 0), 4, [0; 3], [255; 3]);
    let off = Settings {
        qr: false,
        ..Settings::default()
    };
    assert!(Detector::new(&off).unwrap().codes(&im).is_empty());
    // Preferences saved before this setting existed leave it on.
    assert!(serde_json::from_str::<Settings>("{}").unwrap().qr);
}
