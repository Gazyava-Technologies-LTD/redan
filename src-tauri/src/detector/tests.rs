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
