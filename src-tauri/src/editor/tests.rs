use super::*;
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
