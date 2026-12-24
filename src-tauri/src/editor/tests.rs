use super::*;
use crate::detector::Profile;
// `gpui::*` also exports a `test` macro, and `#[gpui::test]` expands to a plain `#[test]`.
use core::prelude::v1::test;

fn hit(x: i32) -> Hit {
    Hit {
        x,
        y: 10,
        width: 20,
        height: 10,
        kind: "EMAIL",
        strict: false,
        fill: None,
    }
}
/// A scanned white capture with one automatic mask, one manual mask, and one step to undo.
fn edited(cx: &mut TestAppContext) -> Entity<Editor> {
    let (tx, _) = async_channel::unbounded();
    let view = cx.update(|cx| cx.new(|cx| Editor::new(tx, Settings::default(), cx)));
    view.update(cx, |v, cx| {
        let image = RgbaImage::from_pixel(100, 60, image::Rgba([255; 4]));
        v.load(Arc::new(image), vec![hit(10)], false, None, cx);
        let mut e = v.edits().clone();
        e.masks.push(Mask {
            r: Rect::new(60, 10, 20, 10),
            kind: "MANUAL",
            enabled: true,
            strict: false,
            fill: None,
        });
        v.commit(e, cx);
        v.busy = true;
    });
    view
}
fn rects(v: &Editor) -> Vec<Rect> {
    v.edits().masks.iter().map(|m| m.r).collect()
}

#[gpui::test]
fn failed_rescan_keeps_masks_and_history(cx: &mut TestAppContext) {
    edited(cx).update(cx, |v, cx| {
        let before = rects(v);
        assert_eq!(before.len(), 2);
        v.rescan(vec![], Some("OCR failed".into()), cx);
        assert_eq!(rects(v), before);
        let out = pixels::render(&v.image, v.edits(), &Settings::default());
        assert_ne!(out.get_pixel(20, 15).0, [255; 4]);
        assert_eq!((v.history.len(), v.index), (2, 1));
        // The new rules never ran, so export must still ask for a manual check.
        assert!(v.error && !v.busy);
        assert_eq!(v.note, "OCR failed");
    });
}

#[gpui::test]
fn successful_rescan_replaces_automatic_masks(cx: &mut TestAppContext) {
    edited(cx).update(cx, |v, cx| {
        v.rescan(vec![hit(30)], None, cx);
        assert_eq!(
            rects(v),
            [Rect::new(60, 10, 20, 10), Rect::new(30, 10, 20, 10)]
        );
        assert_eq!((v.history.len(), v.index), (1, 0));
        assert!(!v.error && !v.busy);
    });
}

/// The export warning after changing the masks of `edited`, whose hit is at (10, 10, 20, 10).
fn warning(
    cx: &mut TestAppContext,
    change: impl FnOnce(&mut Editor, &mut Edits),
) -> Option<String> {
    edited(cx).update(cx, |v, cx| {
        let mut e = v.edits().clone();
        change(v, &mut e);
        v.commit(e, cx);
        v.export_warning()
    })
}

#[gpui::test]
fn export_warns_about_revealed_or_moved_masks(cx: &mut TestAppContext) {
    let revealed = warning(cx, |_, e| e.masks[0].enabled = false).unwrap();
    assert!(revealed.contains("1 detected item is not fully covered: EMAIL."));
    assert!(warning(cx, |_, e| e.masks[0].r.x += 5).is_some());
    assert!(warning(cx, |_, e| e.masks[0].r.w -= 5).is_some());
    let both = warning(cx, |v, e| {
        v.error = true;
        e.masks[0].enabled = false
    })
    .unwrap();
    assert!(both.contains("EMAIL") && both.contains("Detection failed"));
}

#[gpui::test]
fn export_does_not_warn_about_covered_secrets(cx: &mut TestAppContext) {
    assert_eq!(warning(cx, |_, _| {}), None);
    // Growing the mask, cropping the secret away and hiding a manual mask expose nothing found.
    assert_eq!(
        warning(cx, |_, e| e.masks[0].r = Rect::new(5, 5, 40, 20)),
        None
    );
    let crop = |_: &mut Editor, e: &mut Edits| {
        e.masks[0].enabled = false;
        e.crop = Rect::new(40, 0, 60, 60)
    };
    assert_eq!(warning(cx, crop), None);
    assert_eq!(warning(cx, |_, e| e.masks[1].enabled = false), None);
    // Two masks that only cover the secret together.
    let split = |_: &mut Editor, e: &mut Edits| {
        e.masks[0].r = Rect::new(10, 10, 12, 10);
        e.masks[1].r = Rect::new(20, 8, 12, 14)
    };
    assert_eq!(warning(cx, split), None);
}

#[gpui::test]
fn export_check_follows_strict_mode_undo_and_rescans(cx: &mut TestAppContext) {
    let strict = |on| {
        move |v: &mut Editor, e: &mut Edits| {
            v.cfg.strict = on;
            e.found[0].strict = true;
            e.masks[0].strict = true;
            e.masks[0].enabled = false
        }
    };
    assert_eq!(warning(cx, strict(false)), None);
    assert!(warning(cx, strict(true)).is_some());
    edited(cx).update(cx, |v, cx| {
        v.toggle(0, cx);
        assert!(v.export_warning().is_some());
        v.index -= 1;
        assert_eq!(v.export_warning(), None);
        v.index += 1;
        v.rescan(vec![hit(30)], None, cx);
        assert_eq!(v.export_warning(), None);
        v.toggle(1, cx);
        assert!(v.export_warning().is_some());
    });
}

/// A capture whose text reads "Orbit" at x 10 and x 60, with "orbit" typed in the find bar.
fn searched(cx: &mut TestAppContext) -> WindowHandle<Editor> {
    let (tx, _) = async_channel::unbounded();
    let window = cx.add_window(|_, cx| Editor::new(tx, Settings::default(), cx));
    window
        .update(cx, |v, w, cx| {
            let image = RgbaImage::from_pixel(100, 60, image::Rgba([255; 4]));
            v.load(Arc::new(image), vec![], false, None, cx);
            v.lines = vec![[10., 60.]
                .map(|x| Word {
                    text: "Orbit".into(),
                    x,
                    y: 10.,
                    width: 25.,
                    height: 10.,
                })
                .into()];
            press(v, "ctrl-f o r b i t", w, cx);
            assert_eq!((v.query.as_str(), v.matches().len()), ("orbit", 2));
        })
        .unwrap();
    window
}
fn press(v: &mut Editor, keys: &'static str, w: &mut Window, cx: &mut Context<Editor>) {
    for key in keys.split(' ') {
        let mut keystroke = Keystroke::parse(key).unwrap();
        if key.len() == 1 {
            keystroke.key_char = Some(key.into())
        }
        let e = KeyDownEvent {
            keystroke,
            is_held: false,
            prefer_character_input: false,
        };
        v.key(&e, w, cx)
    }
}
fn enabled(v: &Editor) -> Vec<bool> {
    v.edits().masks.iter().map(|m| m.enabled).collect()
}

#[gpui::test]
fn find_masks_every_match_in_one_step(cx: &mut TestAppContext) {
    searched(cx)
        .update(cx, |v, w, cx| {
            press(v, "enter", w, cx);
            assert_eq!(
                rects(v),
                [Rect::new(7, 7, 31, 16), Rect::new(57, 7, 31, 16)]
            );
            let out = pixels::render(&v.image, v.edits(), &v.cfg);
            assert_eq!(out.get_pixel(12, 12).0, [0, 0, 0, 255]);
            assert_eq!(out.get_pixel(62, 12).0, [0, 0, 0, 255]);
            // Nothing is left to mask, so a second Enter adds no undo step and does not copy.
            press(v, "enter", w, cx);
            assert_eq!(v.history.len(), 2);
            press(v, "ctrl-z", w, cx);
            assert!(rects(v).is_empty() && v.finding);
            press(v, "ctrl-y", w, cx);
            assert_eq!(enabled(v), [true, true]);
            press(v, "escape", w, cx);
            assert!(!v.finding && v.field.is_empty());
        })
        .unwrap();
}

#[gpui::test]
fn found_masks_can_be_restored_and_survive_a_rescan(cx: &mut TestAppContext) {
    searched(cx)
        .update(cx, |v, w, cx| {
            press(v, "enter", w, cx);
            v.command("eye:0", w, cx);
            assert_eq!(enabled(v), [false, true]);
            press(v, "enter", w, cx);
            assert_eq!(enabled(v), [true, true]);
            v.rescan(vec![], None, cx);
            assert_eq!(rects(v).len(), 2);
            v.active = Some(0);
            v.command("Delete", w, cx);
            assert_eq!(rects(v), [Rect::new(57, 7, 31, 16)]);
        })
        .unwrap();
}

#[gpui::test]
fn find_skips_cropped_and_covered_text(cx: &mut TestAppContext) {
    searched(cx)
        .update(cx, |v, w, cx| {
            let mut e = v.edits().clone();
            e.crop = Rect::new(0, 0, 50, 60);
            e.masks.push(hit(0).into());
            e.masks[0].r = Rect::new(0, 0, 50, 30);
            v.commit(e, cx);
            assert_eq!(v.matches().len(), 1);
            press(v, "enter", w, cx);
            assert_eq!((rects(v).len(), v.history.len()), (1, 2));
            // A new image starts with an empty find bar and none of the old text.
            let image = v.image.clone();
            v.load(image, vec![], false, None, cx);
            assert!(v.lines.is_empty() && v.query.is_empty() && !v.finding);
        })
        .unwrap();
}

#[gpui::test]
fn sample_text_lines_up_with_its_masks(cx: &mut TestAppContext) {
    let (tx, _) = async_channel::unbounded();
    let view = cx.update(|cx| cx.new(|cx| Editor::new(tx, Settings::default(), cx)));
    view.update(cx, |v, _| {
        v.finding = true;
        for (i, term) in [
            "sk-demo-1234567890abcdef",
            "192.168.100.24",
            "alex@orbit.dev",
        ]
        .into_iter()
        .enumerate()
        {
            v.query = term.into();
            let (found, mask) = (v.matches()[0].r, v.edits().masks[i].r);
            let near = |a: i32, b: i32| (a - b).abs() <= 10;
            assert!(
                near(found.x, mask.x) && near(found.y, mask.y) && near(found.right(), mask.right()),
                "{term}: {found:?} {mask:?}"
            );
        }
    });
}

#[gpui::test]
fn switching_profiles_rescans_only_when_detectors_change(cx: &mut TestAppContext) {
    edited(cx).update(cx, |v, cx| {
        v.busy = false;
        let before = rects(v);
        let mut next = v.cfg.clone();
        next.choose(Profile::Streaming);
        assert!(v.configure(next.clone(), String::new(), cx));
        // Export stays blocked, and the old masks stay up, until the scan returns.
        assert!(v.busy && v.cfg.strict);
        assert_eq!(rects(v), before);
        v.busy = false;
        next.strict = false;
        assert!(!v.configure(next, String::new(), cx));
        assert!(!v.busy);
    });
}
