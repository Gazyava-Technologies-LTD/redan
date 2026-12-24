#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod capture;
mod detector;
mod editor;
mod integration;
mod ocr;
mod output;
mod sanitize;
mod snip;
mod update;
#[cfg(target_os = "linux")]
mod wayland_shortcuts;
use detector::{Detector, Hit, OcrLine, Profile, Settings};
use editor::Editor;
use global_hotkey::hotkey::HotKey as Shortcut;
use gpui::{prelude::*, *};
use image::RgbaImage;
use ocr::OcrProvider;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};

type Bus = async_channel::Sender<Event>;
enum Event {
    Open,
    Settings,
    Key(u32),
    Quit,
    Dismiss,
    Load(RgbaImage),
    Capture(&'static str),
    Sanitize,
    Note(String),
    Configure(Box<Settings>),
    Profile(Profile),
    Grabbed(u64, &'static str, Result<Vec<capture::Display>, String>),
    Cancel,
    Scanned(
        u64,
        Arc<RgbaImage>,
        bool,
        /// QR codes, which are masked even if text recognition fails.
        Vec<Hit>,
        Result<(Vec<OcrLine>, Vec<Hit>), String>,
    ),
    Sanitized(String),
    /// Check for updates and show the result in Settings.
    Check,
    /// The daily check, which only speaks up when it finds something.
    CheckQuietly,
    Download,
    Install,
    Update(update::State),
    Restart(std::process::Command),
}

#[cfg(target_os = "linux")]
fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    RT.get_or_init(|| tokio::runtime::Runtime::new().unwrap())
}
fn clipboard_message(why: &str) -> &'static str {
    match why {
        "empty" => "No image on the clipboard",
        "wl" => "Install wl-clipboard for Wayland",
        "large" => "Image too large",
        "changed" => "Clipboard changed. No image replaced.",
        "ocr" | "unreadable" => "OCR failed. Clipboard unchanged.",
        "rules" => "Check your detection rules.",
        _ => "Clipboard unavailable",
    }
}
fn scan(tx: Bus, id: u64, image: Arc<RgbaImage>, rescan: bool, cfg: Settings) {
    thread::spawn(move || {
        let detector = Detector::new(&cfg);
        let codes = detector.as_ref().map_or(vec![], |d| d.codes(&image));
        let result = ocr::Local.recognize(&image).and_then(|lines| {
            let blank = lines.iter().flatten().all(|w| w.text.trim().is_empty());
            if blank && codes.is_empty() {
                return Err("No readable text · Review manually".into());
            }
            let hits = detector?.scan(&lines);
            Ok((lines, hits))
        });
        let _ = tx.try_send(Event::Scanned(id, image, rescan, codes, result));
    });
}
/// Check for updates in the background.
fn check(tx: Bus, quiet: bool) {
    thread::spawn(move || {
        let state = match update::check() {
            Ok(Some(release)) => update::State::Available(release),
            _ if quiet => return,
            Ok(None) => update::State::Current,
            Err(why) => update::State::Failed(why),
        };
        let _ = tx.try_send(Event::Update(state));
    });
}
fn download(tx: Bus, release: update::Release) {
    thread::spawn(move || {
        let progress = |percent| {
            let state = update::State::Downloading(release.clone(), percent);
            let _ = tx.try_send(Event::Update(state));
        };
        let state = match update::download(&release, progress) {
            Ok(file) => update::State::Ready(Arc::new(file)),
            Err(why) => update::State::Failed(why),
        };
        let _ = tx.try_send(Event::Update(state));
    });
}
fn install(tx: Bus, file: Arc<update::Download>) {
    thread::spawn(move || {
        let _ = tx.try_send(match update::install(&file) {
            Ok(next) => Event::Restart(next),
            Err(why) => Event::Update(update::State::Failed(why)),
        });
    });
}
async fn show(
    cx: &mut AsyncApp,
    editor: Entity<Editor>,
    tx: Bus,
) -> anyhow::Result<WindowHandle<Editor>> {
    let bounds = cx.update(|cx| Bounds::centered(None, size(px(1090.), px(702.)), cx));
    cx.open_window(
        WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some("Redan".into()),
                appears_transparent: true,
                ..Default::default()
            }),
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(600.), px(500.))),
            app_id: Some("app.redan.desktop".into()),
            ..Default::default()
        },
        move |w, cx| {
            w.on_window_should_close(cx, move |_, _| {
                let _ = tx.try_send(Event::Dismiss);
                false
            });
            w.focus(&editor.read(cx).focus.clone(), cx);
            editor
        },
    )
    .await
}

fn main() {
    gpui_platform::application()
        .with_assets(editor::Assets)
        .run(|cx| {
            cx.set_quit_mode(QuitMode::Explicit);
            let (tx, rx) = async_channel::unbounded();
            let preview = cfg!(feature = "preview") && std::env::args().any(|s| s == "--preview");
            let cfg = if preview {
                Settings::default()
            } else {
                let mut cfg: Settings = std::fs::read(integration::config_path())
                    .ok()
                    .and_then(|b| serde_json::from_slice(&b).ok())
                    .unwrap_or_default();
                cfg.settle();
                cfg
            };
            let view = cx.new(|cx| Editor::new(tx.clone(), cfg, cx));
            cx.spawn(async move |cx: &mut AsyncApp| {
                #[cfg(feature = "preview")]
                if preview {
                    let h = show(cx, view, tx).await.unwrap();
                    h.update(cx, |v, w, cx| v.exercise(w, cx)).unwrap();
                    for state in [
                        "editor-dark",
                        "editor-light",
                        "crop",
                        "redactions",
                        "find",
                        "settings",
                    ] {
                        h.update(cx, |v, _, cx| v.demo_state(state, cx)).unwrap();
                        cx.background_executor()
                            .timer(Duration::from_millis(550))
                            .await;
                        h.update(cx, |_, w, _| {
                            w.render_to_image()
                                .unwrap()
                                .save(format!("{state}.png"))
                                .unwrap()
                        })
                        .unwrap();
                    }
                    cx.update(|cx| cx.quit());
                    return;
                }
                let _tray = integration::tray(tx.clone());
                let mut keys = integration::Keys::new(tx.clone());
                let mut window: Option<WindowHandle<Editor>> = None;
                let mut overlays: Vec<WindowHandle<snip::Snip>> = vec![];
                let mut cancel = Arc::new(AtomicBool::new(false));
                let (mut capturing, mut restore, mut sanitizing) = (false, false, false);
                let mut generation = 0;
                let _ = tx.try_send(Event::Open);
                let bus = tx.clone();
                thread::spawn(move || {
                    // After an update, the old version may still be closing.
                    thread::sleep(Duration::from_secs(5));
                    update::clean();
                    while bus.try_send(Event::CheckQuietly).is_ok() {
                        thread::sleep(Duration::from_secs(24 * 60 * 60));
                    }
                });
                if let Err(msg) = keys.apply(&cx.update(|a| view.read(a).cfg.clone())) {
                    let _ = tx.try_send(Event::Note(msg));
                }
                while let Ok(mut event) = rx.recv().await {
                    let cfg = cx.update(|a| view.read(a).cfg.clone());
                    if let Event::Key(id) = event {
                        event = if cfg.shortcut.parse::<Shortcut>().is_ok_and(|k| k.id() == id) {
                            Event::Capture("region")
                        } else {
                            Event::Sanitize
                        }
                    }
                    if capturing && matches!(event, Event::Capture(_)) {
                        event = Event::Cancel;
                    }
                    if capturing
                        && matches!(
                            event,
                            Event::Cancel | Event::Open | Event::Settings | Event::Load(_)
                        )
                    {
                        cancel.store(true, Ordering::Release);
                        capturing = false;
                        generation += 1;
                        for h in overlays.drain(..) {
                            let _ = h.update(cx, |_, w, _| w.remove_window());
                        }
                    }
                    match event {
                        Event::Quit => {
                            cx.update(|a| a.quit());
                            break;
                        }
                        Event::Open | Event::Settings => {
                            if window.is_none() {
                                match show(cx, view.clone(), tx.clone()).await {
                                    Ok(h) => window = Some(h),
                                    Err(e) => {
                                        eprintln!("Cannot open Redan: {e}");
                                        cx.update(|a| a.quit());
                                        break;
                                    }
                                }
                            }
                            let _ = window.unwrap().update(cx, |v, w, cx| {
                                w.activate_window();
                                if matches!(event, Event::Settings) {
                                    v.command("Settings", w, cx)
                                }
                            });
                        }
                        Event::Dismiss => {
                            generation += 1;
                            if let Some(h) = window.take() {
                                let _ = h.update(cx, |_, w, _| w.remove_window());
                            }
                            cx.update(|a| {
                                view.update(a, |v, cx| {
                                    let (im, hits) = editor::sample();
                                    v.load(Arc::new(im), hits, true, None, cx)
                                })
                            });
                        }
                        Event::Cancel => {
                            if restore {
                                let _ = tx.try_send(Event::Open);
                            }
                        }
                        Event::Capture(mode) => {
                            if cx.update(|a| view.read(a).busy) {
                                continue;
                            }
                            restore = window.is_some();
                            if let Some(h) = window.take() {
                                let _ = h.update(cx, |_, w, _| w.remove_window());
                            }
                            capturing = true;
                            generation += 1;
                            let id = generation;
                            cancel = Arc::default();
                            let stop = cancel.clone();
                            let bus = tx.clone();
                            thread::spawn(move || {
                                thread::sleep(Duration::from_millis(160));
                                if !stop.load(Ordering::Acquire) {
                                    let _ = bus.try_send(Event::Grabbed(
                                        id,
                                        mode,
                                        capture::grab(mode, &stop),
                                    ));
                                }
                            });
                        }
                        Event::Grabbed(id, mode, r) if id == generation && capturing => match r {
                            Ok(mut ds)
                                if capture::is_wayland() && mode != "region" && !ds.is_empty() =>
                            {
                                let _ = tx.try_send(Event::Load(ds.remove(0).pixels));
                            }
                            Ok(ds) if !ds.is_empty() => {
                                overlays = snip::open(ds, mode, tx.clone(), cx).await;
                                if overlays.is_empty() {
                                    let _ = tx.try_send(Event::Cancel);
                                }
                            }
                            Ok(_) => {
                                let _ = tx.try_send(Event::Cancel);
                            }
                            Err(msg) => {
                                let _ = tx.try_send(Event::Open);
                                let _ = tx.try_send(Event::Note(msg));
                            }
                        },
                        Event::Load(image) => {
                            generation += 1;
                            cx.update(|a| {
                                view.update(a, |v, cx| {
                                    v.busy = true;
                                    v.panel.clear();
                                    v.note = "Scanning…".into();
                                    cx.notify()
                                })
                            });
                            scan(tx.clone(), generation, Arc::new(image), false, cfg);
                            let _ = tx.try_send(Event::Open);
                        }
                        Event::Scanned(id, image, rescan, codes, result) if id == generation => {
                            let (found, err) = match result {
                                Ok(found) => (Some(found), None),
                                Err(e) => (None, Some(e)),
                            };
                            let (lines, text) = found.unzip();
                            let mut hits = codes;
                            hits.extend(text.unwrap_or_default());
                            cx.update(|a| {
                                view.update(a, |v, cx| {
                                    if rescan {
                                        v.rescan(hits, err, cx)
                                    } else {
                                        v.load(image, hits, false, err, cx)
                                    }
                                    if let Some(lines) = lines {
                                        v.lines = lines
                                    }
                                })
                            });
                        }
                        Event::Sanitize if !sanitizing => {
                            sanitizing = true;
                            let bus = tx.clone();
                            thread::spawn(move || {
                                let note = match sanitize::sanitize(&cfg) {
                                    Ok(0) => "No matches · Clipboard unchanged".into(),
                                    Ok(n) => format!("Clipboard · {n} masked"),
                                    Err(e) => clipboard_message(e).into(),
                                };
                                let _ = bus.try_send(Event::Sanitized(note));
                            });
                        }
                        Event::Sanitized(note) => {
                            sanitizing = false;
                            let _ = tx.try_send(Event::Note(note));
                            if window.is_none() && !capturing {
                                let _ = tx.try_send(Event::Open);
                            }
                        }
                        Event::Note(note) => cx.update(|a| {
                            view.update(a, |v, cx| {
                                v.note = note;
                                cx.notify()
                            })
                        }),
                        Event::Configure(next) => {
                            let next = *next;
                            if cx.update(|a| view.read(a).busy) {
                                continue;
                            }
                            if let Err(e) = keys.apply(&next) {
                                let _ = tx.try_send(Event::Note(e));
                                continue;
                            }
                            if integration::save(&next).is_err() {
                                let _ = keys.apply(&cfg);
                                let _ = tx.try_send(Event::Note("Could not save settings".into()));
                                continue;
                            }
                            if next.check_updates && !cfg.check_updates {
                                let _ = tx.try_send(Event::CheckQuietly);
                            }
                            cx.update(|a| {
                                view.update(a, |v, cx| {
                                    if v.configure(next.clone(), "Settings saved".into(), cx) {
                                        generation += 1;
                                        scan(tx.clone(), generation, v.image.clone(), true, next)
                                    }
                                })
                            });
                        }
                        // Leaves the shortcuts alone, so a taken one cannot block switching.
                        Event::Profile(profile) => {
                            if cx.update(|a| view.read(a).busy) {
                                continue;
                            }
                            let mut next = cfg;
                            next.choose(profile);
                            if integration::save(&next).is_err() {
                                let _ = tx.try_send(Event::Note("Could not save settings".into()));
                                continue;
                            }
                            cx.update(|a| {
                                view.update(a, |v, cx| {
                                    let note = format!("{} profile", next.profile_name());
                                    if v.configure(next.clone(), note, cx) {
                                        generation += 1;
                                        scan(tx.clone(), generation, v.image.clone(), true, next)
                                    }
                                })
                            });
                        }
                        Event::Check => {
                            // The tray sends this too, so open the panel that shows the result.
                            if cx.update(|a| view.read(a).panel != "Settings") {
                                let _ = tx.try_send(Event::Settings);
                            }
                            if !cx.update(|a| view.read(a).update.busy()) {
                                let _ = tx.try_send(Event::Update(update::State::Checking));
                                check(tx.clone(), false);
                            }
                        }
                        Event::CheckQuietly => {
                            if cfg.check_updates && !cx.update(|a| view.read(a).update.busy()) {
                                check(tx.clone(), true);
                            }
                        }
                        Event::Download => {
                            let state = cx.update(|a| view.read(a).update.clone());
                            if let update::State::Available(release) = state {
                                let state = update::State::Downloading(release.clone(), 0);
                                let _ = tx.try_send(Event::Update(state));
                                download(tx.clone(), release);
                            }
                        }
                        Event::Install => {
                            let state = cx.update(|a| view.read(a).update.clone());
                            if let update::State::Ready(file) = state {
                                let _ = tx.try_send(Event::Update(update::State::Installing));
                                install(tx.clone(), file);
                            }
                        }
                        Event::Update(state) => cx.update(|a| {
                            view.update(a, |v, cx| {
                                v.update = state;
                                cx.notify()
                            })
                        }),
                        Event::Restart(mut next) => {
                            keys.release();
                            if next.spawn().is_ok() {
                                cx.update(|a| a.quit());
                                break;
                            }
                            let why = "Could not start the update. Quit Redan and open it again.";
                            let state = update::State::Failed(why.into());
                            let _ = tx.try_send(Event::Update(state));
                        }
                        _ => {}
                    }
                }
            })
            .detach();
        });
}
