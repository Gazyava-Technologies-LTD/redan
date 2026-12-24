use super::*;
use crate::detector::Profile;
pub(super) const THEMES: [&str; 6] = [
    "Carbon",
    "Graphite",
    "Gruvbox",
    "Catppuccin",
    "Nord",
    "Light",
];
#[derive(Clone, Copy)]
struct Palette {
    base: u32,
    panel: u32,
    line: u32,
    fg: u32,
    muted: u32,
    accent: u32,
    blue: u32,
}
fn palette(theme: &str) -> Palette {
    let [base, panel, line, fg, muted, accent, blue] = match theme {
        "Gruvbox" => [
            0x1d2021, 0x282828, 0x504945, 0xebdbb2, 0xbdae93, 0xfe8019, 0x83a598,
        ],
        "Catppuccin" => [
            0x181825, 0x1e1e2e, 0x45475a, 0xcdd6f4, 0xa6adc8, 0xf5c2e7, 0x89b4fa,
        ],
        "Nord" => [
            0x242933, 0x2e3440, 0x434c5e, 0xeceff4, 0xb8c6d9, 0xebcb8b, 0x88c0d0,
        ],
        "Graphite" => [
            0x111113, 0x202023, 0x37373e, 0xe9eaef, 0xb4b4bd, 0x93c4ff, 0xbcb4ff,
        ],
        "Light" => [
            0xeff1f4, 0xffffff, 0xcfd4db, 0x252932, 0x505967, 0xbc4826, 0x2051a1,
        ],
        _ => [
            0x121417, 0x191c20, 0x30353c, 0xe0e7ee, 0xabb6c3, 0xf8997b, 0x9cc5fb,
        ],
    };
    Palette {
        base,
        panel,
        line,
        fg,
        muted,
        accent,
        blue,
    }
}
fn row() -> Div {
    div().flex().items_center().flex_none().gap(px(3.))
}
fn col() -> Div {
    div().flex().flex_col()
}
fn space() -> Div {
    div().flex_1()
}
/// Lets the user move the window by dragging this area, and maximize or restore
/// it with a double click.
fn movable(area: Div) -> Div {
    // `start_window_move` does nothing on Windows, where the system moves the
    // window itself once it knows which area is the title bar.
    if cfg!(target_os = "windows") {
        return area.window_control_area(WindowControlArea::Drag);
    }
    area.on_mouse_down(MouseButton::Left, |ev, w, _| {
        if ev.click_count == 2 {
            w.zoom_window()
        } else {
            w.start_window_move()
        }
    })
}
fn icon(name: &'static str) -> Svg {
    svg().path(name).size(px(14.)).flex_none()
}
fn mono() -> Div {
    div().font_family(if cfg!(windows) {
        "Consolas"
    } else if cfg!(target_os = "macos") {
        "Menlo"
    } else {
        "monospace"
    })
}
fn separator(p: Palette) -> Div {
    div().bg(rgb(p.line)).h(px(16.)).w(px(1.)).mx(px(5.))
}
impl Editor {
    fn button(
        &self,
        id: &str,
        sym: &'static str,
        label: &str,
        on: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(&self.cfg.theme);
        let cmd = id.to_owned();
        let hint = match id {
            "eye" => "Toggle mask",
            "Replace" => "Swap values for placeholders",
            "+" => "Zoom in",
            "-" => "Zoom out",
            "Actual" => "Actual pixels",
            "Theme" => "Cycle theme",
            "Inspector" => "Toggle redactions",
            "Fit" => "Fit to window",
            "Ink" => "Change annotation color",
            "Find" => "Find and redact",
            _ if id.starts_with("eye:") => "Toggle mask",
            _ if id.starts_with("focus:") => "Inspect mask",
            _ if id.starts_with("profile:") || id.starts_with("preset:") => "Switch profile",
            "Profile" => "Switch redaction profile",
            _ => id,
        }
        .to_owned();
        let ink = if id == "Ink" {
            u32::from_str_radix(self.cfg.stroke.trim_start_matches('#'), 16).unwrap_or(p.accent)
        } else if on {
            p.accent
        } else if label.is_empty() {
            p.muted
        } else {
            p.fg
        };
        row()
            .id(SharedString::from(cmd.clone()))
            .justify_center()
            .h(px(25.))
            .gap(px(6.))
            .rounded(px(3.))
            .px(px(if label.is_empty() { 7. } else { 8. }))
            .cursor_pointer()
            .text_color(rgb(ink))
            .when(on, |b| {
                b.bg(rgb(p.base)).border_1().border_color(rgb(p.accent))
            })
            .hover(move |b| b.bg(rgb(p.line)))
            .when(!sym.is_empty(), |b| b.child(icon(sym).text_color(rgb(ink))))
            .when(!label.is_empty(), |b| b.child(label.to_owned()))
            .on_hover(cx.listener(move |this, over, _, cx| {
                this.hover = if *over { hint.clone() } else { String::new() };
                cx.notify()
            }))
            .on_click(cx.listener(move |this, _, w, cx| this.command(&cmd, w, cx)))
    }
    fn inspector(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let e = self.edits();
        let s = &self.cfg;
        let section = || {
            col()
                .p(px(12.))
                .gap(px(8.))
                .border_t_1()
                .border_color(rgb(p.line))
                .flex_none()
        };
        let mut list = col().gap(px(2.)).flex_none();
        let mut n = 0;
        let mut count = 0;
        for (i, m) in e.masks.iter().enumerate().filter(|(i, _)| e.visible(*i, s)) {
            n += 1;
            count += usize::from(m.enabled);
            list = list.child(
                row()
                    .child(mono().text_color(rgb(p.muted)).child(format!("{n:02}")))
                    .child(
                        self.button(
                            &format!("focus:{i}"),
                            "",
                            m.kind,
                            self.active == Some(i),
                            cx,
                        )
                        .text_size(px(11.))
                        .when(!m.enabled, |b| b.line_through()),
                    )
                    .child(space())
                    .child(self.button(
                        &format!("eye:{i}"),
                        if m.enabled { "EyeOff" } else { "Eye" },
                        "",
                        !m.enabled,
                        cx,
                    )),
            );
        }
        let mut panel = col()
            .w(px(226.))
            .h_full()
            .flex_none()
            .bg(rgb(p.panel))
            .border_l_1()
            .border_color(rgb(p.line))
            .child(
                row()
                    .h(px(32.))
                    .px(px(12.))
                    .child("Redactions")
                    .child(space())
                    .child(icon("ShieldCheck").text_color(rgb(p.muted))),
            );
        let mut content = col()
            .id("scroll-review")
            .overflow_y_scroll()
            .flex_1()
            .child(
                section()
                    .child(
                        row()
                            .gap(px(9.))
                            .child(
                                mono()
                                    .text_size(px(24.))
                                    .line_height(px(30.))
                                    .child(format!("{count:02}")),
                            )
                            .child(icon("MoveUpRight").text_color(rgb(p.accent)))
                            .child(if count == 1 {
                                "area masked"
                            } else {
                                "areas masked"
                            }),
                    )
                    .child(list),
            )
            .child(
                section()
                    .child(row().child("Strict mode").child(space()).child(self.button(
                        "Strict",
                        "",
                        if s.strict { "On" } else { "Off" },
                        s.strict,
                        cx,
                    )))
                    .child("Mask style")
                    .child(col().bg(rgb(p.base)).rounded(px(3.)).children(
                        [["Blackout", "Pill"], ["Mosaic", "Replace"]].map(|pair| {
                            row().children(
                                pair.map(|v| self.button(v, "", v, s.style == v, cx).flex_1()),
                            )
                        }),
                    ))
                    .when(s.style == "Pill", |c| {
                        c.child(self.button("Labels", "Check", "Show labels", s.labels, cx))
                    }),
            );
        let mut frame = section().child(row().child("Frame").child(space()).child(self.button(
            "Frame",
            "",
            if s.frame { "On" } else { "Off" },
            s.frame,
            cx,
        )));
        if s.frame {
            let (name, color, _) = pixels::BACKS[s.bg as usize % 15];
            frame = frame.child(
                row()
                    .child("Background")
                    .child(space())
                    .child(div().size(px(12.)).rounded(px(2.)).bg(rgb(color)))
                    .child(self.button("Background", "", name, false, cx)),
            );
            for (t, v) in [("Pad", s.pad), ("Corners", s.radius), ("Shadow", s.shadow)] {
                frame = frame.child(
                    row()
                        .child(t)
                        .child(space())
                        .child(self.button(&format!("{t}-"), "Minus", "", false, cx))
                        .child(mono().w(px(30.)).text_center().child(v.to_string()))
                        .child(self.button(&format!("{t}+"), "Plus", "", false, cx)),
                );
            }
        }
        content = content.child(frame);
        panel = panel.child(content);
        panel
    }
    fn text_field(
        &self,
        name: &'static str,
        value: &str,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        const INSET: Pixels = px(8.);
        let editing = self.field == name;
        let caret = self.caret;
        let (shown, color) = if value.is_empty() && !editing {
            let hint = if name == "Find" { "Find…" } else { "Add…" };
            (hint.to_owned(), p.muted)
        } else {
            (text::shown(value), p.fg)
        };
        let marks = editing.then(|| {
            let r = caret.range();
            [r.start, r.end, caret.head].map(|i| text::to_shown(value, i))
        });
        let view = cx.entity();
        let input = canvas(
            {
                let view = view.clone();
                move |b, w, cx| {
                    let style = w.text_style();
                    let run = TextRun {
                        len: shown.len(),
                        font: style.font(),
                        color: rgb(color).into(),
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    let size = style.font_size.to_pixels(w.rem_size());
                    let line = w.text_system().shape_line(shown.into(), size, &[run], None);
                    let marks = marks.map(|m| m.map(|i| line.x_for_index(i)));
                    let scroll = marks.map_or(px(0.), |[_, _, head]| {
                        // Leave room for the cursor itself after the last character.
                        let room = b.size.width - INSET * 2. - px(2.);
                        view.update(cx, |this, _| {
                            this.scroll = this
                                .scroll
                                .min(line.width() - room)
                                .min(head)
                                .max(head - room)
                                .max(px(0.));
                            this.scroll
                        })
                    });
                    (
                        line,
                        marks,
                        scroll,
                        w.insert_hitbox(b, HitboxBehavior::Normal),
                    )
                }
            },
            move |b, (line, marks, scroll, hitbox), w, cx| {
                w.set_cursor_style(CursorStyle::IBeam, &hitbox);
                let height = w.line_height();
                let origin = point(
                    b.left() + INSET - scroll,
                    b.top() + (b.size.height - height) / 2.,
                );
                let inner = Bounds::from_corners(
                    point(b.left() + INSET, b.top()),
                    point(b.right() - INSET, b.bottom()),
                );
                w.with_content_mask(Some(ContentMask { bounds: inner }), |w| {
                    let bar =
                        |x, width| Bounds::new(origin + point(x, px(0.)), size(width, height));
                    if let Some([start, end, _]) = marks {
                        w.paint_quad(fill(bar(start, end - start), rgba((p.blue << 8) | 80)));
                    }
                    let _ = line.paint(origin, height, TextAlign::Left, None, w, cx);
                    if let Some([_, _, head]) = marks {
                        w.paint_quad(fill(bar(head, px(1.)), rgb(p.accent)));
                    }
                });
                let index = move |x: Pixels| line.closest_index_for_x(x - origin.x);
                w.on_mouse_event({
                    let (view, index) = (view.clone(), index.clone());
                    move |e: &MouseDownEvent, phase, w, cx| {
                        if phase.bubble()
                            && e.button == MouseButton::Left
                            && hitbox.is_hovered_at(e.position, w)
                        {
                            view.update(cx, |this, cx| {
                                let at = index(e.position.x);
                                this.click_field(name, at, e.click_count, e.modifiers.shift);
                                cx.notify()
                            })
                        }
                    }
                });
                if editing {
                    w.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                        if phase.bubble() {
                            view.update(cx, |this, cx| {
                                this.selecting &= e.pressed_button == Some(MouseButton::Left);
                                if this.selecting {
                                    this.drag_field(index(e.position.x));
                                    cx.notify()
                                }
                            })
                        }
                    });
                }
            },
        );
        div()
            .flex_none()
            .w(px(308.))
            .h(px(25.))
            .rounded(px(3.))
            .bg(rgb(p.base))
            .border_1()
            .border_color(rgb(if editing { p.accent } else { p.base }))
            .child(input.size_full())
    }
    fn find_bar(
        &self,
        total: usize,
        left: usize,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let status = if self.lines.is_empty() {
            "No text to search".into()
        } else if self.query.trim().is_empty() {
            String::new()
        } else if total == 0 {
            "No matches".into()
        } else if left == 0 {
            format!("{total} masked")
        } else if left < total {
            format!("{left} of {total} unmasked")
        } else if total == 1 {
            "1 match".into()
        } else {
            format!("{total} matches")
        };
        row()
            .absolute()
            .top(px(8.))
            .right(px(8.))
            .p(px(6.))
            .gap(px(6.))
            .bg(rgb(p.panel))
            .border_1()
            .border_color(rgb(p.line))
            .rounded(px(4.))
            // Drags that started on the image still need the move and release events.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.text_field("Find", &self.query, p, cx).w(px(180.)))
            .child(div().w(px(118.)).text_color(rgb(p.muted)).child(status))
            .child(self.button("Mask matches", "", "Mask all", left > 0, cx))
            .child(self.button("Close find", "X", "", false, cx))
    }
    /// The version, the update checks and the next step of an update.
    fn updates(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        use update::State;
        let status = match &self.update {
            State::Idle => "Checks ask GitHub for the latest version".into(),
            State::Checking => "Checking…".into(),
            State::Current => "Redan is up to date".into(),
            State::Available(r) => format!("Redan {} is available", r.version),
            State::Downloading(r, percent) => format!("Downloading {} · {percent}%", r.version),
            State::Ready(file) => format!("Redan {} is verified and ready", file.version),
            State::Installing => "Installing…".into(),
            State::Failed(why) => why.clone(),
        };
        let failed = matches!(self.update, State::Failed(_));
        let mut next = row().child(
            div()
                .flex_1()
                .text_color(rgb(if failed { p.accent } else { p.muted }))
                .child(status),
        );
        match &self.update {
            State::Available(release) => {
                next = next.child(self.button("View release", "", "View release", false, cx));
                if release.installable() {
                    next =
                        next.child(self.button("Download update", "Download", "Download", true, cx))
                }
            }
            State::Ready(_) => {
                next = next.child(self.button(
                    "Restart to update",
                    "Check",
                    "Restart to update",
                    true,
                    cx,
                ))
            }
            _ => {}
        }
        col()
            .flex_none()
            .gap(px(8.))
            .child(
                row()
                    .child(concat!("Redan ", env!("CARGO_PKG_VERSION")))
                    .child(space())
                    .child(self.button(
                        "Daily checks",
                        if self.draft.check_updates {
                            "Check"
                        } else {
                            ""
                        },
                        "Check daily",
                        self.draft.check_updates,
                        cx,
                    ))
                    .child(self.button("Check for updates", "", "Check for updates", false, cx)),
            )
            .child(next)
    }
    /// What the button in the footer says while there is an update to act on.
    fn update_hint(&self) -> Option<String> {
        match &self.update {
            update::State::Available(r) => Some(format!("Get {}", r.version)),
            update::State::Downloading(_, percent) => Some(format!("{percent}%")),
            update::State::Ready(_) => Some("Restart to update".into()),
            _ => None,
        }
    }
    fn settings(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let s = &self.draft;
        let custom = match s.profile {
            Profile::Custom(i) => s.custom.get(i).map(|c| c.name.clone()),
            _ => None,
        };
        let mut c = col()
            .gap(px(12.))
            .p(px(18.))
            .bg(rgb(p.panel))
            .border_1()
            .border_color(rgb(p.line))
            .rounded(px(5.))
            .w(px(512.))
            .max_h(relative(0.94))
            .id("settings-pane")
            .overflow_y_scroll()
            .child(
                row()
                    .child(mono().text_size(px(16.)).child("Settings"))
                    .child(space())
                    .child(self.button("Cancel", "X", "", false, cx)),
            )
            .child(
                row()
                    .child("Screenshot folder")
                    .child(space())
                    .child(self.button("Folder", "FolderOpen", "Choose", false, cx))
                    .child(self.button(
                        "Ask each time",
                        "",
                        "Ask each time",
                        s.folder.is_empty(),
                        cx,
                    )),
            )
            .child(
                div()
                    .truncate()
                    .text_color(rgb(p.muted))
                    .child(if s.folder.is_empty() {
                        "Show the save dialog".to_owned()
                    } else {
                        s.folder.clone()
                    }),
            )
            .child(
                row()
                    .child(self.button(
                        "Global capture",
                        "Scan",
                        "Global capture",
                        s.shortcut_enabled,
                        cx,
                    ))
                    .child(self.button(
                        "Global sanitize",
                        "Zap",
                        "Global sanitize",
                        s.sanitize_enabled,
                        cx,
                    )),
            );
        for (t, val) in [
            ("Capture shortcut", &s.shortcut),
            ("Clipboard shortcut", &s.sanitize_shortcut),
            ("Private terms", &s.literals),
            ("Regex patterns", &s.patterns),
        ] {
            c = c.child(
                row()
                    .child(t)
                    .child(space())
                    .child(self.text_field(t, val, p, cx)),
            );
        }
        c.child(
            div()
                .text_color(rgb(p.muted))
                .child("One term or pattern per line. Use Ctrl or Cmd + A to select all."),
        )
        .child(
            row()
                .flex_wrap()
                .child(div().mr(px(5.)).child("Profile"))
                .children(s.profiles().into_iter().enumerate().map(|(i, (id, name))| {
                    self.button(&format!("preset:{i}"), "", name, id == s.profile, cx)
                }))
                .child(self.button("New profile", "Plus", "New", false, cx)),
        )
        .child(
            row().flex_wrap().children(
                [
                    ("Email", s.email),
                    ("IPv4", s.ipv4),
                    ("IPv6", s.ipv6),
                    ("Cards", s.cards),
                    ("QR codes", s.qr),
                    ("Paths", s.paths),
                    ("IDs", s.identifiers),
                ]
                .map(|(t, b)| self.button(t, if b { "Check" } else { "" }, t, b, cx)),
            ),
        )
        .children(custom.map(|name| {
            row()
                .child("Profile name")
                .child(space())
                .child(self.button("Delete profile", "Trash2", "", false, cx))
                .child(self.text_field("Profile name", &name, p, cx))
        }))
        .child(
            row()
                .child("Mask bleed")
                .child(space())
                .child(self.button("Less bleed", "Minus", "", false, cx))
                .child(format!("{} px", s.bleed))
                .child(self.button("More bleed", "Plus", "", false, cx)),
        )
        .child(self.updates(p, cx))
        .when(!self.note.is_empty() && self.panel == "Settings", |ui| {
            ui.child(div().text_color(rgb(p.accent)).child(self.note.clone()))
        })
        .child(
            row()
                .child(self.button("Quit", "", "Quit Redan", false, cx))
                .child(space())
                .child(self.button("Save settings", "Check", "Save settings", true, cx)),
        )
    }
}

impl Render for Editor {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(&self.cfg.theme);
        let size = w.viewport_size();
        let width = f32::from(size.width);
        let side = self.side && width >= 790.;
        let aw = width - if side { 226. } else { 0. };
        let ah = f32::from(size.height) - 144.;
        let pad = pixels::padding(&self.cfg);
        let r = self.edits().crop;
        let (iw, ih) = (r.w + 2 * pad, r.h + 2 * pad);
        let d = w.scale_factor();
        let z = if self.zoom == 0. {
            ((aw - 36.) / iw as f32)
                .min((ah - 36.) / ih as f32)
                .min(1. / d)
                .max(0.001)
        } else {
            self.zoom
        };
        self.zoom_scale = z;
        let (sw, sh) = (iw as f32 * z, ih as f32 * z);
        let left = (((aw - sw) * 0.5 + self.pan.0) * d).round() / d;
        let top = (((ah - sh) * 0.5 + self.pan.1) * d).round() / d;
        let v = View {
            x: left + (pad - r.x) as f32 * z,
            y: 60. + top + (pad - r.y) as f32 * z,
            z,
        };
        let bar = || {
            row()
                .bg(rgb(p.panel))
                .px(px(7.))
                .border_b_1()
                .border_color(rgb(p.line))
        };
        let logo = |unit: f32| {
            col().gap(px(unit)).children([6., 4.5, 6.].map(|len| {
                div()
                    .rounded(px(unit / 3.))
                    .w(px(unit * len))
                    .h(px(unit))
                    .bg(rgb(p.accent))
            }))
        };
        let mut title = bar()
            .h(px(28.))
            .when(cfg!(target_os = "macos"), |b| b.pl(px(82.)))
            .child(
                movable(row())
                    .flex_1()
                    .gap(px(8.))
                    .h_full()
                    .child(logo(2.))
                    .child(mono().child("Redan"))
                    .child(mono().text_color(rgb(p.muted)).child("/ editor")),
            );
        for (id, ic) in [
            ("Settings", "Settings"),
            ("Theme", "SunMoon"),
            ("Inspector", "PanelRight"),
            ("Minimize", "Minus"),
            ("Maximize", "Square"),
            ("Close", "X"),
        ] {
            if cfg!(target_os = "macos") && id == "Minimize" {
                break;
            }
            let mut button = self.button(id, ic, "", false, cx);
            // `zoom_window` can only maximize on Windows. The system button also restores.
            if cfg!(target_os = "windows") && id == "Maximize" {
                button = button.window_control_area(WindowControlArea::Max);
            }
            title = title.child(button);
        }
        let mut tools = bar()
            .h(px(32.))
            .child(self.button("Undo", "Undo2", "", false, cx))
            .child(self.button("Redo", "Redo2", "", false, cx))
            .child(separator(p));
        for (id, ic) in [
            ("Select", "MousePointer2"),
            ("Pan", "Hand"),
            ("Crop", "Crop"),
            ("Redact", "RectangleHorizontal"),
            ("Arrow", "MoveUpRight"),
            ("Box", "Square"),
        ] {
            tools = tools.child(self.button(id, ic, "", self.tool == id, cx));
        }
        tools = tools.child(self.button("Find", "Search", "", self.finding, cx));
        if self.tool == "Crop" {
            tools = tools
                .child(self.button("Apply", "Check", "", false, cx))
                .child(self.button("Cancel", "X", "", false, cx))
        }
        if self.tool == "Box" || self.tool == "Arrow" {
            tools = tools.child(self.button("Ink", "Pencil", "", false, cx));
        }
        tools = tools.child(space());
        for (id, ic) in [
            ("Open", "FolderOpen"),
            ("Paste", "Clipboard"),
            ("Save", "Download"),
        ] {
            tools = tools.child(self.button(id, ic, if aw > 610. { id } else { "" }, false, cx));
        }
        let mut canvas = div()
            .relative()
            .w(px(aw))
            .h(px(ah))
            .overflow_hidden()
            .bg(rgb(p.base));
        if !self.busy {
            canvas = canvas
                .child(
                    img(self.preview.clone())
                        .absolute()
                        .left(px(left))
                        .top(px(top))
                        .w(px(sw))
                        .h(px(sh)),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                        this.down(e.position, v);
                        cx.notify()
                    }),
                )
                .on_mouse_down(
                    MouseButton::Middle,
                    cx.listener(|this, e: &MouseDownEvent, _, cx| {
                        this.drag = Some(Drag::Pan(
                            f32::from(e.position.x) - this.pan.0,
                            f32::from(e.position.y) - this.pan.1,
                        ));
                        cx.notify()
                    }),
                )
                .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| {
                    this.change_zoom(if e.delta.pixel_delta(px(20.)).y > px(0.) {
                        1.1
                    } else {
                        1. / 1.1
                    });
                    cx.notify()
                }));
            for (i, m) in self.edits().masks.iter().enumerate() {
                if !m.enabled && self.edits().visible(i, &self.cfg) {
                    let rect = m.r.clip(r);
                    canvas = canvas.child(
                        div()
                            .absolute()
                            .left(px(v.x + rect.x as f32 * z))
                            .top(px(v.y - 60. + rect.y as f32 * z))
                            .w(px(rect.w as f32 * z))
                            .h(px(rect.h as f32 * z))
                            .border_1()
                            .border_color(rgb(0xff574e)),
                    );
                }
            }
            let mut matches = self.matches();
            let total = matches.len();
            matches.retain(|m| !self.edits().covers(m.r, &self.cfg));
            for m in &matches {
                let rect = m.r.clip(r);
                canvas = canvas.child(
                    div()
                        .absolute()
                        .left(px(v.x + rect.x as f32 * z))
                        .top(px(v.y - 60. + rect.y as f32 * z))
                        .w(px(rect.w as f32 * z))
                        .h(px(rect.h as f32 * z))
                        .bg(rgba((p.blue << 8) | 60))
                        .border_1()
                        .border_color(rgb(p.blue)),
                );
            }
            if let Some(rect) = self
                .pending
                .or_else(|| self.active.map(|i| self.edits().masks[i].r.clip(r)))
            {
                let x = v.x + rect.x as f32 * z;
                let y = v.y - 60. + rect.y as f32 * z;
                let (a, b) = (rect.w as f32 * z, rect.h as f32 * z);
                if self.tool == "Crop" {
                    for (sx, sy, w, h) in [
                        (0., 0., aw, y),
                        (0., y + b, aw, ah - y - b),
                        (0., y, x, b),
                        (x + a, y, aw - x - a, b),
                    ] {
                        canvas = canvas.child(
                            div()
                                .absolute()
                                .left(px(sx))
                                .top(px(sy))
                                .w(px(w.max(0.)))
                                .h(px(h.max(0.)))
                                .bg(rgba(0x06081196)),
                        );
                    }
                }
                canvas = canvas.child(
                    div()
                        .absolute()
                        .left(px(x))
                        .top(px(y))
                        .w(px(a))
                        .h(px(b))
                        .border_1()
                        .border_color(rgb(p.accent)),
                );
                for (dx, dy) in [(0., 0.), (a, 0.), (a, b), (0., b)] {
                    canvas = canvas.child(
                        div()
                            .absolute()
                            .left(px(x + dx - 3.))
                            .top(px(y + dy - 3.))
                            .size(px(6.))
                            .bg(rgb(p.accent)),
                    )
                }
            }
            if self.finding {
                canvas = canvas.child(self.find_bar(total, matches.len(), p, cx));
            }
        } else {
            canvas = canvas
                .flex()
                .items_center()
                .justify_center()
                .child("Scanning locally…")
        }
        let status = bar()
            .h(px(24.))
            .border_t_1()
            .pl(px(12.))
            .gap(px(7.))
            .child(icon("Lock").size(px(12.)).text_color(rgb(p.muted)))
            .child(
                div()
                    .truncate()
                    .when(self.error, |b| b.text_color(rgb(p.accent)))
                    .child(if !self.hover.is_empty() && !self.error {
                        self.hover.clone()
                    } else {
                        self.note.clone()
                    }),
            )
            .child(space())
            .child(
                mono()
                    .text_color(rgb(p.muted))
                    .child(format!("{iw} × {ih} px")),
            )
            .child(separator(p))
            .child(self.button("-", "Minus", "", false, cx))
            .child(self.button("Actual", "", &format!("{:.0}%", z * d * 100.), false, cx))
            .child(self.button("+", "Plus", "", false, cx))
            .child(self.button("Fit", "Maximize", "", false, cx));
        let footer = row()
            .h(px(60.))
            .px(px(14.))
            .gap(px(10.))
            .child(
                row()
                    .justify_center()
                    .size(px(37.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(p.line))
                    .bg(rgb(p.panel))
                    .child(logo(3.5)),
            )
            .child(
                col()
                    .gap(px(2.))
                    .child(
                        mono()
                            .text_size(px(14.))
                            .child(format!("Redan · {}", self.cfg.theme)),
                    )
                    .child(div().text_color(rgb(p.muted)).child(if self.demo {
                        "Sample image"
                    } else {
                        "Screenshot"
                    })),
            )
            .child(space())
            .children(self.update_hint().map(|hint| {
                let hint = if width >= 790. { hint.as_str() } else { "" };
                self.button("Show update", "Download", hint, true, cx)
                    .h(px(32.))
                    .px(px(12.))
            }))
            .child(
                self.button(
                    "Profile",
                    "ShieldCheck",
                    if width >= 700. {
                        self.cfg.profile_name()
                    } else {
                        ""
                    },
                    false,
                    cx,
                )
                .child(icon("ChevronDown").text_color(rgb(p.muted)))
                .border_1()
                .border_color(rgb(p.line))
                .h(px(32.))
                .px(px(12.)),
            )
            .child(
                self.button("Capture", "Scan", "Capture", false, cx)
                    .child(icon("ChevronDown").text_color(rgb(p.muted)))
                    .border_1()
                    .border_color(rgb(p.line))
                    .h(px(32.))
                    .px(px(12.)),
            )
            .child(
                self.button("Copy", "Copy", "Copy image", false, cx)
                    .text_size(px(14.))
                    .bg(rgba((p.blue << 8) | 29))
                    .border_1()
                    .border_color(rgba((p.blue << 8) | 96))
                    .h(px(32.))
                    .px(px(12.))
                    .child(
                        mono()
                            .px(px(4.))
                            .rounded(px(2.))
                            .border_1()
                            .border_color(rgba((p.blue << 8) | 96))
                            .text_size(px(11.))
                            .child(if cfg!(target_os = "macos") {
                                "⌘ C"
                            } else {
                                "Ctrl C"
                            }),
                    ),
            );
        let mut root = col()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .size_full()
            .relative()
            .bg(rgb(p.base))
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(rgb(p.fg))
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                if this.drag.is_some() {
                    this.motion(e.position, v);
                    cx.notify()
                }
            }))
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(|this, _, _, cx| {
                    this.drag = None;
                    cx.notify()
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseUpEvent, _, cx| {
                    if this.drag.is_some() {
                        this.up(e.position, v, cx);
                        cx.notify()
                    }
                }),
            )
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                if let Some(path) = paths.paths().first() {
                    this.file(path.clone());
                    cx.notify()
                }
            }))
            .child(title)
            .child(
                row()
                    .gap(px(0.))
                    .h(px(ah + 32.))
                    .child(col().w(px(aw)).child(tools).child(canvas))
                    .when(side, |b| b.child(self.inspector(p, cx))),
            )
            .child(status)
            .child(footer);
        if !self.panel.is_empty() {
            let mut shade = div()
                .absolute()
                .inset_0()
                .bg(rgba(0x00000072))
                .flex()
                .items_center()
                .justify_center()
                .occlude()
                // The shade covers the title bar, so keep the window movable above it.
                .child(
                    movable(div())
                        .absolute()
                        .top_0()
                        .left_0()
                        .w_full()
                        .h(px(28.)),
                );
            if self.panel == "Settings" {
                shade = shade.child(self.settings(p, cx))
            } else {
                let menu = col()
                    .absolute()
                    .bottom(px(54.))
                    .gap(px(4.))
                    .bg(rgb(p.panel))
                    .p(px(6.))
                    .border_1()
                    .border_color(rgb(p.line))
                    .rounded(px(4.))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
                let menu = if self.panel == "Profile" {
                    menu.right(px(329.))
                        .children(self.cfg.profiles().into_iter().enumerate().map(
                            |(i, (id, name))| {
                                let on = id == self.cfg.profile;
                                self.button(&format!("profile:{i}"), "", name, on, cx)
                                    .justify_start()
                            },
                        ))
                        .child(
                            self.button("Edit profiles", "Settings", "Edit profiles", false, cx)
                                .justify_start(),
                        )
                } else {
                    menu.right(px(174.)).children(
                        [
                            ("Region", "Scan"),
                            ("Window", "AppWindow"),
                            ("Screen", "Monitor"),
                            ("Sanitize", "Zap"),
                        ]
                        .map(|(id, ic)| {
                            self.button(
                                id,
                                ic,
                                if id == "Sanitize" {
                                    "Sanitize clipboard"
                                } else {
                                    id
                                },
                                false,
                                cx,
                            )
                            .justify_start()
                        }),
                    )
                };
                shade = shade
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.panel.clear();
                            cx.notify()
                        }),
                    )
                    .child(menu)
            }
            root = root.child(shade);
        }
        root
    }
}
