use crate::{
    capture::{Area, Display},
    editor::{pixels::Rect, texture},
    Bus, Event,
};
use gpui::{prelude::*, *};
use std::sync::Arc;
pub struct Snip {
    focus: FocusHandle,
    display: Display,
    image: Arc<RenderImage>,
    tx: Bus,
    mode: &'static str,
    start: Option<(i32, i32)>,
    selection: Option<Area>,
}
pub async fn open(
    screens: Vec<Display>,
    mode: &'static str,
    bus: Bus,
    cx: &mut AsyncApp,
) -> Vec<WindowHandle<Snip>> {
    let displays = cx.update(|cx| cx.displays());
    let mut windows = vec![];
    for (i, screen) in screens.into_iter().enumerate() {
        let Some(monitor) = displays
            .iter()
            .find(|m| {
                let origin = m.bounds().origin;
                let s = screen.bounds.width as f32 / f32::from(m.bounds().size.width);
                (f32::from(origin.x) * s).round() as i32 == screen.bounds.x
                    && (f32::from(origin.y) * s).round() as i32 == screen.bounds.y
            })
            .or_else(|| displays.get(i))
        else {
            continue;
        };
        let tx = bus.clone();
        let result = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Fullscreen(monitor.bounds())),
                    display_id: Some(monitor.id()),
                    titlebar: None,
                    // Keeps the overlay above the other windows and off the taskbar.
                    #[cfg(target_os = "windows")]
                    kind: WindowKind::PopUp,
                    ..Default::default()
                },
                move |w, cx| {
                    let focus = cx.focus_handle();
                    w.focus(&focus, cx);
                    let cancel = tx.clone();
                    w.on_window_should_close(cx, move |_, _| {
                        let _ = cancel.try_send(Event::Cancel);
                        false
                    });
                    cx.new(|_| Snip {
                        focus,
                        mode,
                        image: texture(screen.pixels.clone()),
                        display: screen,
                        tx,
                        start: None,
                        selection: None,
                    })
                },
            )
            .await;
        if let Ok(h) = result {
            windows.push(h)
        }
    }
    // A shortcut or tray click leaves another app in front, so the overlay has to
    // ask for the keyboard. With several displays, the one under the pointer gets it.
    #[cfg(target_os = "windows")]
    {
        let mut front = windows.first().copied();
        for h in &windows {
            let hovered = h.update(cx, |_, w, _| {
                Bounds::new(Point::default(), w.viewport_size()).contains(&w.mouse_position())
            });
            if hovered.unwrap_or(false) {
                front = Some(*h)
            }
        }
        if let Some(h) = front {
            let _ = h.update(cx, |_, w, _| w.activate_window());
        }
    }
    windows
}
impl Snip {
    fn update_area(&mut self, x: i32, y: i32) {
        self.selection = match self.mode {
            "window" => self
                .display
                .windows
                .iter()
                .find(|a| Rect::new(a.x, a.y, a.width as i32, a.height as i32).contains((x, y)))
                .cloned(),
            "screen" => Some(Area {
                x: 0,
                y: 0,
                width: self.display.pixels.width(),
                height: self.display.pixels.height(),
                id: None,
            }),
            _ => self.start.map(|a| {
                let r = Rect::between(a, (x, y));
                Area {
                    x: r.x,
                    y: r.y,
                    width: r.w as u32,
                    height: r.h as u32,
                    id: None,
                }
            }),
        };
    }
    fn cancel(&self) {
        let _ = self.tx.try_send(Event::Cancel);
    }
}
impl Render for Snip {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = w.viewport_size();
        let (sw, sh) = (f32::from(size.width), f32::from(size.height));
        let (iw, ih) = (
            self.display.pixels.width() as f32,
            self.display.pixels.height() as f32,
        );
        let z = (sw / iw).min(sh / ih);
        let (lx, ly) = ((sw - iw * z) * 0.5, (sh - ih * z) * 0.5);
        let pos = move |p: Point<Pixels>| {
            (
                ((f32::from(p.x) - lx) / z).round().clamp(0., iw) as i32,
                ((f32::from(p.y) - ly) / z).round().clamp(0., ih) as i32,
            )
        };
        let mut root = div()
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(rgb(0x121417))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, _| {
                if e.keystroke.key == "escape" {
                    this.cancel()
                } else if e.keystroke.key == "enter" {
                    let _ = this.tx.try_send(Event::Load(this.display.pixels.clone()));
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, _| this.cancel()),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    let (x, y) = pos(e.position);
                    this.start = Some((x, y));
                    this.update_area(x, y);
                    cx.notify()
                }),
            )
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                let (x, y) = pos(e.position);
                this.update_area(x, y);
                cx.notify()
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseUpEvent, _, cx| {
                    if this.start.is_none() {
                        return;
                    }
                    let (x, y) = pos(e.position);
                    this.update_area(x, y);
                    this.start = None;
                    if let Some(a) = this
                        .selection
                        .take()
                        .filter(|a| a.width > 1 && a.height > 1)
                    {
                        match crate::capture::select(&this.display, a) {
                            Ok(im) => {
                                let _ = this.tx.try_send(Event::Load(im));
                            }
                            Err(_) => this.cancel(),
                        }
                    }
                    cx.notify()
                }),
            )
            .child(
                img(self.image.clone())
                    .absolute()
                    .left(px(lx))
                    .top(px(ly))
                    .w(px(iw * z))
                    .h(px(ih * z)),
            );
        let (x, y, r, b) = self.selection.as_ref().map_or((0., 0., 0., 0.), |a| {
            let x = lx + a.x as f32 * z;
            let y = ly + a.y as f32 * z;
            (x, y, x + a.width as f32 * z, y + a.height as f32 * z)
        });
        let area = |x: f32, y: f32, r: f32, b: f32| {
            div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px((r - x).max(0.)))
                .h(px((b - y).max(0.)))
        };
        for (x, y, r, b) in [
            (0., 0., sw, y),
            (0., b, sw, sh),
            (0., y, x, b),
            (r, y, sw, b),
        ] {
            root = root.child(area(x, y, r, b).bg(rgba(0x06081175)))
        }
        if r > x && b > y {
            root = root.child(area(x, y, r, b).border_1().border_color(rgb(0xf8997b)))
        }
        if self.start.is_none() {
            let mut bar = div()
                .flex()
                .absolute()
                .top(px(20.))
                .left(px((sw - 320.) / 2.))
                .bg(rgb(0x191c20))
                .rounded(px(5.))
                .p(px(5.))
                .text_size(px(13.))
                .text_color(rgb(0xe0e7ee))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
            for (id, label) in [
                ("region", "Region"),
                ("window", "Window"),
                ("screen", "Screen"),
                ("cancel", "Esc  ×"),
            ] {
                if crate::capture::is_wayland() && id == "window" {
                    continue;
                }
                bar = bar.child(
                    div()
                        .id(id)
                        .cursor_pointer()
                        .px(px(12.))
                        .py(px(7.))
                        .rounded(px(3.))
                        .when(self.mode == id, |b| {
                            b.bg(rgb(0x30353c)).text_color(rgb(0xf8997b))
                        })
                        .hover(|b| b.bg(rgb(0x30353c)))
                        .child(label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if id == "cancel" {
                                this.cancel()
                            } else {
                                this.mode = id;
                                this.selection = None;
                                cx.notify()
                            }
                        })),
                );
            }
            root = root.child(bar);
        }
        root
    }
}
