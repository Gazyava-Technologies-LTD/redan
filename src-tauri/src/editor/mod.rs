mod icons;
pub mod pixels;
mod replace;
#[cfg(test)]
mod tests;
mod text;
mod ui;
use crate::{
    detector::{self, Detector, Fill, Hit, OcrLine, Rules, Word},
    update, Bus, Event, Settings,
};
use gpui::{prelude::*, *};
use image::RgbaImage;
use pixels::{Edits, Mask, Pt, Rect, Stroke};
use std::{borrow::Cow, sync::Arc};

pub struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(icons::get(path).map(|svg| Cow::Borrowed(svg.as_bytes())))
    }
    fn list(&self, _: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(vec![])
    }
}
pub fn texture(mut pixels: RgbaImage) -> Arc<RenderImage> {
    for p in pixels.pixels_mut() {
        p.0.swap(0, 2)
    }
    Arc::new(RenderImage::new([image::Frame::new(pixels)]))
}
pub fn sample() -> (RgbaImage, Vec<Hit>) {
    let im = image::load_from_memory(include_bytes!("../sample.png"))
        .unwrap()
        .into_rgba8();
    let hits = [
        (325, 258, 454, "API KEY", "sk-RqvU5dTnW8xKbqEXAMPLE", 32.),
        (325, 398, 268, "IP", "192.0.2.1", 31.),
        (399, 584, 268, "EMAIL", "user@example.com", 31.),
    ]
    .into_iter()
    .map(|(x, y, width, kind, text, baseline)| Hit {
        x,
        y,
        width,
        height: 40,
        kind,
        strict: false,
        fill: Some(Fill {
            text: text.into(),
            em: 31.,
            x: 3.,
            baseline,
        }),
    })
    .collect();
    (im, hits)
}
/// The text in the sample image, which is set in a fixed-width font and never goes through OCR.
fn sample_lines() -> Vec<OcrLine> {
    const ADVANCE: f32 = 18.6;
    [
        "// Production configuration",
        "export const config = {",
        "  apiUrl: 'https://api.orbit.dev',",
        "  apiKey: 'sk-demo-1234567890abcdef',",
        "",
        "  database: {",
        "    host: '192.168.100.24',",
        "    port: 5432,",
        "  },",
        "",
        "  adminEmail: 'alex@orbit.dev',",
        "  debug: false,",
        "};",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, line)| {
        let text = line.trim_start();
        vec![Word {
            text: text.into(),
            x: 125. + (line.len() - text.len()) as f32 * ADVANCE,
            y: 122. + i as f32 * 46.5,
            width: text.len() as f32 * ADVANCE,
            height: 34.,
        }]
    })
    .collect()
}
#[derive(Clone, Copy)]
enum Drag {
    Draw(Pt),
    Move(usize, Pt),
    Resize(usize, Pt),
    Pan(f32, f32),
}
#[derive(Clone, Copy)]
struct View {
    x: f32,
    y: f32,
    z: f32,
}
impl View {
    fn pixel(&self, p: Point<Pixels>) -> Pt {
        (
            ((f32::from(p.x) - self.x) / self.z).round() as i32,
            ((f32::from(p.y) - self.y) / self.z).round() as i32,
        )
    }
}
pub struct Editor {
    pub tx: Bus,
    pub focus: FocusHandle,
    pub cfg: Settings,
    pub note: String,
    pub panel: String,
    pub image: Arc<RgbaImage>,
    pub busy: bool,
    pub demo: bool,
    pub error: bool,
    pub update: update::State,
    /// Recognized text of the current image. Kept in memory only, for the find bar.
    pub lines: Vec<OcrLine>,
    finding: bool,
    query: String,
    history: Vec<Edits>,
    index: usize,
    preview: Arc<RenderImage>,
    active: Option<usize>,
    tool: String,
    zoom: f32,
    pan: (f32, f32),
    drag: Option<Drag>,
    pending: Option<Rect>,
    side: bool,
    field: String,
    caret: text::Caret,
    /// How far the active field's text is shifted left to keep the cursor in view.
    scroll: Pixels,
    selecting: bool,
    draft: Settings,
    hover: String,
    zoom_scale: f32,
}
impl Editor {
    pub fn new(tx: Bus, cfg: Settings, cx: &mut App) -> Self {
        let (im, hits) = sample();
        let edits = Edits::new(&im, hits);
        let preview = texture(pixels::render(&im, &edits, &cfg));
        Self {
            tx,
            focus: cx.focus_handle(),
            draft: cfg.clone(),
            cfg,
            note: "Local OCR".into(),
            panel: String::new(),
            image: Arc::new(im),
            busy: false,
            demo: true,
            error: false,
            update: Default::default(),
            lines: sample_lines(),
            finding: false,
            query: String::new(),
            history: vec![edits],
            index: 0,
            preview,
            active: None,
            tool: "Select".into(),
            zoom: 0.,
            pan: (0., 0.),
            drag: None,
            pending: None,
            side: true,
            field: String::new(),
            caret: Default::default(),
            scroll: px(0.),
            selecting: false,
            hover: String::new(),
            zoom_scale: 1.,
        }
    }
    #[cfg(feature = "preview")]
    pub fn demo_state(&mut self, state: &str, cx: &mut Context<Self>) {
        self.reset();
        self.cfg = Settings::default();
        match state {
            "crop" => {
                self.cfg.theme = "Gruvbox".into();
                self.tool = "Crop".into();
                self.pending = Some(Rect::new(84, 335, 836, 193));
            }
            "editor-light" => {
                self.cfg.theme = "Light".into();
                self.cfg.style = "Pill".into();
            }
            "redactions" => {
                self.cfg.theme = "Catppuccin".into();
                self.cfg.style = "Pill".into();
                self.cfg.frame = true;
                self.cfg.pad = 52;
                self.cfg.bg = 5;
                self.active = Some(0);
            }
            "find" => {
                self.finding = true;
                self.field = "Find".into();
                self.query = "orbit".into();
                self.caret = text::Caret::at(self.query.len());
            }
            "settings" => {
                self.close_find();
                self.draft = self.cfg.clone();
                self.note.clear();
                self.panel = "Settings".into();
            }
            _ => {}
        }
        self.refresh(cx);
    }
    #[cfg(feature = "preview")]
    pub fn exercise(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        assert!(self.focus.is_focused(w));
        let v = View {
            x: 40.,
            y: 60.,
            z: 0.5,
        };
        self.command("Redact", w, cx);
        self.down(point(px(50.), px(90.)), v);
        self.up(point(px(140.), px(110.)), v, cx);
        assert_eq!(
            self.edits().masks.last().unwrap().r,
            Rect::new(20, 60, 180, 40)
        );
        self.command("Undo", w, cx);
        assert_eq!(self.edits().masks.len(), 3);
        self.command("Redo", w, cx);
        assert_eq!(self.edits().masks.len(), 4);
        self.command("Crop", w, cx);
        self.down(point(px(40.), px(60.)), v);
        self.up(point(px(240.), px(210.)), v, cx);
        self.command("Apply", w, cx);
        assert_eq!(self.edits().crop, Rect::new(0, 0, 400, 300));
        self.command("Find", w, cx);
        self.query = "apiurl".into();
        self.command("Mask matches", w, cx);
        assert_eq!(self.edits().masks.last().unwrap().kind, "MATCH");
        self.command("Settings", w, cx);
        self.click_field("Regex patterns", 0, 1, false);
        for keys in "a c left b home shift-right d".split(' ') {
            let mut keystroke = Keystroke::parse(keys).unwrap();
            if keys.len() == 1 {
                keystroke.key_char = Some(keys.into())
            }
            let e = KeyDownEvent {
                keystroke,
                is_held: false,
                prefer_character_input: false,
            };
            self.key(&e, w, cx);
        }
        assert_eq!(self.draft.patterns, "dbc");
        self.command("Cancel", w, cx);
        let (image, hits) = sample();
        self.load(Arc::new(image), hits, true, None, cx);
    }
    pub fn load(
        &mut self,
        image: Arc<RgbaImage>,
        hits: Vec<Hit>,
        demo: bool,
        err: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.history = vec![Edits::new(&image, hits)];
        self.index = 0;
        self.busy = false;
        self.demo = demo;
        self.error = err.is_some();
        self.note = err.unwrap_or_else(|| "Local OCR".into());
        self.image = image;
        self.lines = if demo { sample_lines() } else { vec![] };
        self.query.clear();
        self.close_find();
        self.panel.clear();
        self.reset();
        self.refresh(cx);
    }
    pub fn rescan(&mut self, hits: Vec<Hit>, err: Option<String>, cx: &mut Context<Self>) {
        self.busy = false;
        self.error = err.is_some();
        if let Some(why) = err {
            // Without new hits, the existing masks are the only cover for detected secrets.
            self.note = why;
            self.refresh(cx);
            return;
        }
        let mut e = self.edits().clone();
        e.redetect(hits);
        self.history = vec![e];
        self.index = 0;
        self.note = "Local OCR".into();
        self.reset();
        self.refresh(cx);
    }
    /// Use new settings. Returns whether the image needs a new scan.
    pub fn configure(&mut self, next: Settings, note: String, cx: &mut Context<Self>) -> bool {
        let scan = !self.demo && !self.cfg.same_scan(&next);
        self.cfg = next;
        self.panel.clear();
        if !self.finding {
            self.field.clear();
        }
        self.note = note;
        // The selected mask may be one that only strict mode shows.
        self.active = None;
        self.busy = scan;
        self.refresh(cx);
        scan
    }
    fn send(&self, e: Event) {
        let _ = self.tx.try_send(e);
    }
    fn edits(&self) -> &Edits {
        &self.history[self.index]
    }
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let preview = texture(pixels::render(&self.image, self.edits(), &self.cfg));
        cx.drop_image(std::mem::replace(&mut self.preview, preview), None);
        cx.notify();
    }
    fn reset(&mut self) {
        self.zoom = 0.;
        self.pan = (0., 0.);
        self.drag = None;
        self.active = None;
        self.pending = None;
        self.tool = "Select".into()
    }
    fn commit(&mut self, e: Edits, cx: &mut Context<Self>) {
        self.history.truncate(self.index + 1);
        self.history.push(e);
        if self.history.len() > 100 {
            self.history.remove(0);
        }
        self.index = self.history.len() - 1;
        self.pending = None;
        self.refresh(cx);
    }
    fn save_pref(&mut self) {
        if let Err(e) = crate::integration::save(&self.cfg) {
            self.note = e.to_string();
        }
    }
    /// What to confirm before the image leaves the editor, if anything.
    fn export_warning(&self) -> Option<String> {
        let kinds = self.edits().uncovered(&self.cfg);
        let mut names = kinds.clone();
        names.sort_unstable();
        names.dedup();
        let names = names.join(", ");
        let bare = match kinds.len() {
            0 => None,
            1 => Some(format!("1 detected item is not fully covered: {names}.")),
            n => Some(format!(
                "{n} detected items are not fully covered: {names}."
            )),
        };
        match (self.error, bare) {
            (false, None) => None,
            (false, Some(bare)) => Some(format!("{bare}\n\nExport anyway?")),
            (true, bare) => Some(format!(
                "{}Detection failed. Have you checked and masked this image manually?",
                bare.map_or(String::new(), |b| b + "\n\n")
            )),
        }
    }
    fn toggle(&mut self, i: usize, cx: &mut Context<Self>) {
        let mut e = self.edits().clone();
        if let Some(m) = e.masks.get_mut(i) {
            m.enabled = !m.enabled;
            self.commit(e, cx)
        }
    }
    fn focus_mask(&mut self, i: usize) {
        self.active = Some(i);
        self.tool = "Select".into();
        self.pending = None;
        let r = self.edits().masks[i].r;
        let v = self.edits().crop;
        self.zoom = 1.8;
        self.pan = (
            ((v.x + v.w / 2 - r.x - r.w / 2) as f32) * self.zoom,
            ((v.y + v.h / 2 - r.y - r.h / 2) as f32) * self.zoom,
        );
    }
    fn close_find(&mut self) {
        self.finding = false;
        self.field.clear()
    }
    /// Occurrences of the find bar's text inside the crop.
    fn matches(&self) -> Vec<Mask> {
        if !self.finding || self.busy {
            return vec![];
        }
        let crop = self.edits().crop;
        detector::find(&self.lines, &self.query, self.cfg.bleed)
            .into_iter()
            .map(Mask::from)
            .filter(|m| {
                let r = m.r.clip(crop);
                r.w > 0 && r.h > 0
            })
            .collect()
    }
    fn mask_matches(&mut self, cx: &mut Context<Self>) {
        let mut e = self.edits().clone();
        let mut n = 0;
        for m in self.matches() {
            if e.covers(m.r, &self.cfg) {
                continue;
            }
            n += 1;
            // Restore a match that was masked before and then revealed.
            match e.masks.iter_mut().find(|old| old.added() && old.r == m.r) {
                Some(old) => old.enabled = true,
                None => e.masks.push(m),
            }
        }
        if n > 0 {
            self.note = format!("Masked {n} {}", if n == 1 { "match" } else { "matches" });
            self.commit(e, cx)
        }
    }
    fn edit_draft_profiles(&mut self, f: impl FnOnce(&mut Settings) -> Result<(), String>) {
        self.note = f(&mut self.draft).err().unwrap_or_default();
        // The name field now belongs to another profile, or is gone.
        self.field.clear();
    }
    fn edit_draft(&mut self, change: impl FnOnce(&mut Rules)) {
        self.edit_draft_profiles(|s| s.edit_rules(change))
    }
    fn field_value(&mut self) -> Option<&mut String> {
        match self.field.as_str() {
            "Capture shortcut" => Some(&mut self.draft.shortcut),
            "Clipboard shortcut" => Some(&mut self.draft.sanitize_shortcut),
            "Private terms" => Some(&mut self.draft.literals),
            "Regex patterns" => Some(&mut self.draft.patterns),
            "Find" => Some(&mut self.query),
            "Profile name" => self.draft.active_custom().map(|c| &mut c.name),
            _ => None,
        }
    }
    fn click_field(&mut self, name: &str, at: usize, clicks: usize, extend: bool) {
        let extend = extend && self.field == name;
        if self.field != name {
            self.field = name.into();
            self.scroll = px(0.);
        }
        let mut caret = self.caret;
        if let Some(v) = self.field_value() {
            let i = text::from_shown(v, at);
            match clicks {
                2 => caret = text::Caret::word_at(v, i),
                n if n > 2 => caret = text::Caret::all(v),
                _ => caret.go(i, extend),
            }
        }
        self.caret = caret;
        self.selecting = clicks == 1;
    }
    fn drag_field(&mut self, at: usize) {
        let mut caret = self.caret;
        if let Some(v) = self.field_value() {
            caret.go(text::from_shown(v, at), true)
        }
        self.caret = caret;
    }
    fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        let ctrl = k.modifiers.control || k.modifiers.platform;
        let key = k.key.as_str();
        if key == "escape" {
            self.command("Cancel", window, cx);
            return;
        }
        let find = self.field == "Find";
        if find && key == "enter" {
            self.command("Mask matches", window, cx);
            return;
        }
        // The find bar leaves the editor's own shortcuts working.
        let shortcut = find
            && ctrl
            && !k.modifiers.alt
            && matches!(key, "f" | "z" | "y" | "o" | "s" | "0" | "1" | ",");
        if self.panel == "Settings" || (find && !shortcut) {
            let mut caret = self.caret;
            if let Some(v) = self.field_value() {
                match key {
                    "v" if ctrl && !k.modifiers.alt => {
                        if let Some(t) = cx.read_from_clipboard().and_then(|v| v.text()) {
                            let t = t.replace("\r\n", "\n");
                            caret.insert(v, &if find { t.replace('\n', " ") } else { t })
                        }
                    }
                    "c" | "x" if ctrl && !k.modifiers.alt => {
                        let r = caret.range();
                        if !r.is_empty() {
                            cx.write_to_clipboard(ClipboardItem::new_string(v[r].to_owned()));
                            if key == "x" {
                                caret.insert(v, "")
                            }
                        }
                    }
                    _ => caret.key(v, k, cfg!(target_os = "macos")),
                }
                self.caret = caret;
                cx.notify();
            }
            return;
        }
        let cmd = if ctrl {
            match key {
                "z" if k.modifiers.shift => "Redo",
                "z" => "Undo",
                "y" => "Redo",
                "v" => "Paste",
                "o" => "Open",
                "s" => "Save",
                "f" => "Find",
                "c" => "Copy",
                "0" => "Fit",
                "1" => "Actual",
                "," => "Settings",
                _ => return,
            }
        } else {
            match key {
                "enter" if self.tool == "Crop" => "Apply",
                "enter" => "Copy",
                "backspace" | "delete" => "Delete",
                "v" => "Select",
                "h" => "Pan",
                "c" => "Crop",
                "r" => "Redact",
                "a" => "Arrow",
                "b" => "Box",
                _ => return,
            }
        };
        self.command(cmd, window, cx)
    }
    pub(crate) fn command(&mut self, cmd: &str, w: &mut Window, cx: &mut Context<Self>) {
        let mut e = self.edits().clone();
        let mut persist = false;
        let mut render = false;
        self.hover.clear();
        if ["Capture", "Profile"].contains(&self.panel.as_str()) && self.panel != cmd {
            self.panel.clear()
        }
        match cmd {
            "Select" | "Pan" | "Crop" | "Redact" | "Arrow" | "Box" => {
                self.tool = cmd.into();
                self.pending = None;
                self.active = None;
                self.drag = None;
                self.field.clear();
                self.panel.clear()
            }
            "Find" => {
                if self.busy {
                    self.note = "Finish the scan before searching".into()
                } else {
                    self.panel.clear();
                    self.finding = true;
                    self.field = cmd.into();
                    self.scroll = px(0.);
                    self.caret = text::Caret::all(&self.query)
                }
            }
            "Close find" => self.close_find(),
            "Mask matches" => self.mask_matches(cx),
            "Cancel" => {
                self.panel.clear();
                self.tool = "Select".into();
                self.pending = None;
                self.active = None;
                self.drag = None;
                self.close_find()
            }
            "Delete" => {
                if let Some(i) = self.active.take() {
                    if e.masks[i].added() {
                        e.masks.remove(i);
                        self.commit(e, cx)
                    } else {
                        self.toggle(i, cx)
                    }
                }
            }
            "Undo" | "Redo" => {
                if cmd == "Undo" {
                    self.index = self.index.saturating_sub(1)
                } else {
                    self.index = (self.index + 1).min(self.history.len() - 1)
                }
                self.reset();
                render = true
            }
            "Apply" => {
                if let Some(r) = self.pending.filter(|r| r.w > 1 && r.h > 1) {
                    e.crop = r;
                    self.reset();
                    self.commit(e, cx)
                }
            }
            "Capture" | "Profile" => {
                if self.panel == cmd {
                    self.panel.clear()
                } else {
                    self.panel = cmd.into()
                }
            }
            "Region" => self.send(Event::Capture("region")),
            "Window" => self.send(Event::Capture("window")),
            "Screen" => self.send(Event::Capture("screen")),
            "Sanitize" => self.send(Event::Sanitize),
            "Open" => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                    .pick_file()
                {
                    self.file(path)
                }
            }
            "Paste" => match crate::sanitize::paste() {
                Ok(im) => self.send(Event::Load(im)),
                Err(why) => self.note = crate::clipboard_message(why).into(),
            },
            "Save" | "Copy" => {
                if self.busy || self.tool == "Crop" {
                    self.note = "Finish the crop or scan before exporting".into();
                    cx.notify();
                    return;
                }
                if let Some(question) = self.export_warning() {
                    let answer = rfd::MessageDialog::new()
                        .set_level(rfd::MessageLevel::Warning)
                        .set_title("Check redactions")
                        .set_description(question)
                        .set_buttons(rfd::MessageButtons::YesNo)
                        .show();
                    if answer != rfd::MessageDialogResult::Yes {
                        return;
                    }
                }
                let out = pixels::render(&self.image, &e, &self.cfg);
                if cmd == "Copy" {
                    match crate::sanitize::copy(out) {
                        Ok(()) => {
                            self.note = "Copied".into();
                            self.send(Event::Dismiss)
                        }
                        Err(why) => self.note = crate::clipboard_message(why).into(),
                    }
                } else {
                    self.note = match crate::output::save(out, self.cfg.folder.clone()) {
                        Ok(true) => "PNG saved".into(),
                        Ok(false) => "Save cancelled".into(),
                        Err(s) => s,
                    };
                }
            }
            // Buttons on screen together need different ids to be clickable.
            "Settings" | "Edit profiles" | "Show update" => {
                self.note.clear();
                self.panel = "Settings".into();
                self.draft = self.cfg.clone();
                self.close_find()
            }
            "Folder" => {
                if let Some(f) = rfd::FileDialog::new().pick_folder() {
                    self.draft.folder = f.to_string_lossy().into_owned()
                }
            }
            "Ask each time" => self.draft.folder.clear(),
            "Save settings" => {
                let checked = self.draft.check_names();
                if let Err(s) = checked.and_then(|_| Detector::new(&self.draft).map(|_| ())) {
                    self.note = s;
                    cx.notify();
                    return;
                }
                self.send(Event::Configure(Box::new(self.draft.clone())));
            }
            "Daily checks" => self.draft.check_updates ^= true,
            "Check for updates" => self.send(Event::Check),
            "Download update" => self.send(Event::Download),
            "Restart to update" => {
                let discard = self.demo
                    || rfd::MessageDialog::new()
                        .set_level(rfd::MessageLevel::Warning)
                        .set_title("Restart Redan")
                        .set_description(
                            "The open image will be discarded.\n\nUpdate and restart anyway?",
                        )
                        .set_buttons(rfd::MessageButtons::YesNo)
                        .show()
                        == rfd::MessageDialogResult::Yes;
                if discard {
                    self.send(Event::Install)
                }
            }
            "View release" => {
                if let update::State::Available(release) = &self.update {
                    cx.open_url(&release.page())
                }
            }
            "Global capture" => self.draft.shortcut_enabled ^= true,
            "Global sanitize" => self.draft.sanitize_enabled ^= true,
            "Email" => self.edit_draft(|r| r.email ^= true),
            "IPv4" => self.edit_draft(|r| r.ipv4 ^= true),
            "IPv6" => self.edit_draft(|r| r.ipv6 ^= true),
            "Cards" => self.edit_draft(|r| r.cards ^= true),
            "QR codes" => self.edit_draft(|r| r.qr ^= true),
            "Paths" => self.edit_draft(|r| r.paths ^= true),
            "IDs" => self.edit_draft(|r| r.identifiers ^= true),
            "New profile" => self.edit_draft_profiles(Settings::add_custom),
            "Delete profile" => self.edit_draft_profiles(|s| {
                s.delete_custom();
                Ok(())
            }),
            "More bleed" => self.draft.bleed = (self.draft.bleed + 1).min(12),
            "Less bleed" => self.draft.bleed = self.draft.bleed.saturating_sub(1),
            "Theme" => {
                let i = ui::THEMES
                    .iter()
                    .position(|t| *t == self.cfg.theme)
                    .unwrap_or(0);
                self.cfg.theme = ui::THEMES[(i + 1) % ui::THEMES.len()].into();
                persist = true
            }
            "Inspector" => self.side ^= true,
            "Strict" => {
                self.cfg.strict ^= true;
                self.cfg.remember();
                persist = true;
                render = true;
                self.active = None
            }
            "Blackout" | "Pill" | "Mosaic" | "Replace" => {
                self.cfg.style = cmd.into();
                persist = true;
                render = true
            }
            "Labels" => {
                self.cfg.labels ^= true;
                persist = true;
                render = true
            }
            "Frame" => {
                self.cfg.frame ^= true;
                self.cfg.frame_configured = true;
                persist = true;
                render = true
            }
            "Background" => {
                self.cfg.bg = (self.cfg.bg + 1) % 15;
                persist = true;
                render = true
            }
            "Pad-" | "Pad+" | "Corners-" | "Corners+" | "Shadow-" | "Shadow+" => {
                let (v, step, max) = if cmd.starts_with("Pad") {
                    (&mut self.cfg.pad, 8, 240)
                } else if cmd.starts_with("Corners") {
                    (&mut self.cfg.radius, 2, 80)
                } else {
                    (&mut self.cfg.shadow, 5, 100)
                };
                *v = if cmd.ends_with('+') {
                    (*v + step).min(max)
                } else {
                    v.saturating_sub(step)
                };
                persist = true;
                render = true
            }
            "Ink" => {
                let colors = ["#f8997b", "#86b7fa", "#93d8a0", "#ff565e", "#ffffff"];
                let i = colors
                    .iter()
                    .position(|s| *s == self.cfg.stroke)
                    .unwrap_or(0);
                self.cfg.stroke = colors[(i + 1) % colors.len()].into();
                persist = true
            }
            "Actual" => {
                self.pan = (0., 0.);
                self.zoom = 1. / w.scale_factor()
            }
            "Fit" => {
                self.pan = (0., 0.);
                self.zoom = 0.
            }
            "+" | "-" => self.change_zoom(if cmd == "+" { 1.2 } else { 1. / 1.2 }),
            "Minimize" => w.minimize_window(),
            // On Windows the system handles this button, see `ui.rs`.
            "Maximize" if cfg!(target_os = "windows") => {}
            "Maximize" => w.zoom_window(),
            "Close" => self.send(Event::Dismiss),
            "Quit" => self.send(Event::Quit),
            _ => {
                if let Some((op, n)) = cmd.split_once(':') {
                    if let Ok(i) = n.parse::<usize>() {
                        if op == "profile" {
                            if self.busy {
                                self.note = "Finish the scan before switching profiles".into()
                            } else if let Some((p, _)) = self.cfg.profiles().get(i) {
                                self.send(Event::Profile(*p))
                            }
                        } else if op == "preset" {
                            if let Some((p, _)) = self.draft.profiles().get(i).copied() {
                                self.edit_draft_profiles(|s| {
                                    s.choose(p);
                                    Ok(())
                                })
                            }
                        } else if i < e.masks.len() {
                            if op == "eye" {
                                self.toggle(i, cx)
                            } else {
                                self.focus_mask(i)
                            }
                        }
                    }
                }
            }
        }
        if persist {
            self.save_pref()
        }
        if render {
            self.refresh(cx)
        }
        cx.notify()
    }
    fn file(&mut self, path: std::path::PathBuf) {
        match std::fs::read(path)
            .map_err(|_| "Cannot open image".into())
            .and_then(|bytes| crate::output::decode(&bytes))
        {
            Ok(im) => self.send(Event::Load(im)),
            Err(e) => self.note = e,
        }
    }
    fn change_zoom(&mut self, f: f32) {
        let old = self.zoom_scale.max(0.001);
        self.zoom = (old * f).clamp(0.01, 8.0);
        self.pan.0 *= self.zoom / old;
        self.pan.1 *= self.zoom / old;
    }
    fn down(&mut self, p: Point<Pixels>, v: View) {
        self.field.clear();
        let pos = v.pixel(p);
        let view = self.edits().crop;
        if self.tool == "Pan" {
            self.drag = Some(Drag::Pan(
                f32::from(p.x) - self.pan.0,
                f32::from(p.y) - self.pan.1,
            ));
            return;
        }
        if self.tool == "Select" {
            let found = (0..self.edits().masks.len()).rev().find(|&i| {
                self.edits().visible(i, &self.cfg) && self.edits().masks[i].r.contains(pos)
            });
            if let Some(i) = self.active {
                let pts = self.edits().masks[i].r.clip(view).corners();
                if let Some(k) = pts
                    .iter()
                    .position(|a| ((a.0 - pos.0).abs().max((a.1 - pos.1).abs()) as f32) * v.z <= 7.)
                {
                    self.drag = Some(Drag::Resize(i, pts[3 - k]));
                    return;
                }
            }
            self.active = found;
            self.drag = found.map(|i| Drag::Move(i, pos));
        } else {
            self.drag = Some(Drag::Draw(view.clamp(pos)));
            self.pending = None
        }
    }
    fn motion(&mut self, p: Point<Pixels>, v: View) {
        let view = self.edits().crop;
        let b = view.clamp(v.pixel(p));
        self.pending = match self.drag {
            Some(Drag::Pan(x, y)) => {
                self.pan = (f32::from(p.x) - x, f32::from(p.y) - y);
                None
            }
            Some(Drag::Draw(a) | Drag::Resize(_, a)) => Some(Rect::between(a, b)),
            Some(Drag::Move(i, a)) => {
                let r = self.edits().masks[i].r.clip(view);
                Some(r.moved((
                    (b.0 - a.0).clamp(view.x - r.x, view.right() - r.right()),
                    (b.1 - a.1).clamp(view.y - r.y, view.bottom() - r.bottom()),
                )))
            }
            None => return,
        };
    }
    fn up(&mut self, p: Point<Pixels>, v: View, cx: &mut Context<Self>) {
        self.motion(p, v);
        let drag = self.drag.take();
        let Some(r) = self.pending.take() else { return };
        let mut e = self.edits().clone();
        match drag {
            Some(Drag::Draw(a)) => {
                if r.w.max(r.h) < 3 {
                    return;
                }
                match self.tool.as_str() {
                    "Crop" if r.w > 1 && r.h > 1 => {
                        self.pending = Some(r);
                        return;
                    }
                    "Redact" if r.w > 1 && r.h > 1 => {
                        self.active = Some(e.masks.len());
                        e.masks.push(Mask {
                            r,
                            kind: "MANUAL",
                            enabled: true,
                            strict: false,
                            fill: None,
                        });
                        self.tool = "Select".into()
                    }
                    "Arrow" | "Box" => e.lines.push(Stroke {
                        a,
                        b: e.crop.clamp(v.pixel(p)),
                        arrow: self.tool == "Arrow",
                        color: u32::from_str_radix(self.cfg.stroke.trim_start_matches('#'), 16)
                            .unwrap_or(0xff565e),
                    }),
                    _ => return,
                }
            }
            Some(Drag::Move(i, _)) | Some(Drag::Resize(i, _)) if r.w > 1 && r.h > 1 => {
                if e.masks[i].r.clip(e.crop) == r {
                    return;
                }
                e.masks[i].r = r;
            }
            _ => return,
        }
        self.commit(e, cx)
    }
}
