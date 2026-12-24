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
