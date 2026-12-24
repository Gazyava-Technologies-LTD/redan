use crate::{capture, Bus, Event, Settings, Shortcut};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::{path::PathBuf, sync::Mutex};
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem},
    TrayIcon, TrayIconBuilder, TrayIconEvent,
};

pub fn config_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_default()
        .join("app.redan.desktop")
        .join("preferences.json")
}
pub fn save(s: &Settings) -> anyhow::Result<()> {
    let path = config_path();
    std::fs::create_dir_all(path.parent().unwrap())?;
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&temp, serde_json::to_vec_pretty(s)?)?;
    std::fs::rename(temp, path)?;
    Ok(())
}
fn make_tray(bus: Bus) -> anyhow::Result<TrayIcon> {
    let menu = Menu::new();
    for (id, title) in [
        ("show", "Show Redan"),
        ("region", "Capture region"),
        ("window", "Capture window"),
        ("screen", "Capture screen"),
        ("safe", "Sanitize clipboard image"),
        ("prefs", "Settings"),
        ("update", "Check for updates"),
        ("quit", "Quit Redan"),
    ] {
        menu.append(&MenuItem::with_id(id, title, true, None))?;
    }
    let b = bus.clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
        let _ = b.try_send(match e.id.0.as_str() {
            "region" => Event::Capture("region"),
            "window" => Event::Capture("window"),
            "screen" => Event::Capture("screen"),
            "safe" => Event::Sanitize,
            "prefs" => Event::Settings,
            "update" => Event::Check,
            "quit" => Event::Quit,
            _ => Event::Open,
        });
    })));
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        if matches!(
            e,
            TrayIconEvent::Click {
                button: tray_icon::MouseButton::Left,
                button_state: tray_icon::MouseButtonState::Up,
                ..
            }
        ) {
            let _ = bus.try_send(Event::Capture("region"));
        }
    }));
    let icon = image::load_from_memory(include_bytes!("../icons/32x32.png"))?.into_rgba8();
    Ok(TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("Redan")
        .with_icon(tray_icon::Icon::from_rgba(icon.into_raw(), 32, 32)?)
        .build()?)
}
pub fn tray(bus: Bus) -> Option<TrayIcon> {
    #[cfg(target_os = "linux")]
    {
        std::thread::spawn(move || {
            if gtk::init().is_ok() {
                if let Ok(_tray) = make_tray(bus) {
                    gtk::main()
                }
            }
        });
        None
    }
    #[cfg(not(target_os = "linux"))]
    {
        make_tray(bus).ok()
    }
}
pub struct Keys {
    manager: Option<GlobalHotKeyManager>,
    keys: std::sync::Arc<Mutex<Vec<Shortcut>>>,
    #[cfg(target_os = "linux")]
    bus: Bus,
    #[cfg(target_os = "linux")]
    portal: crate::wayland_shortcuts::Bindings,
}
impl Keys {
    pub fn new(bus: Bus) -> Self {
        let keys = std::sync::Arc::new(Mutex::new(Vec::<Shortcut>::new()));
        let b = bus.clone();
        let registered = keys.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
            if e.state == HotKeyState::Pressed
                && registered.lock().unwrap().iter().any(|k| k.id() == e.id)
            {
                let _ = b.try_send(Event::Key(e.id));
            }
        }));
        Self {
            manager: if capture::is_wayland() {
                None
            } else {
                GlobalHotKeyManager::new().ok()
            },
            keys,
            #[cfg(target_os = "linux")]
            bus,
            #[cfg(target_os = "linux")]
            portal: Default::default(),
        }
    }
    /// Give the shortcuts up, so a new version can register them while this one quits.
    pub fn release(&self) {
        if let Some(manager) = &self.manager {
            let _ = manager.unregister_all(&self.keys.lock().unwrap());
        }
    }
    pub fn apply(&mut self, s: &Settings) -> Result<(), String> {
        let mut requested = Vec::new();
        for (on, key) in [
            (s.shortcut_enabled, &s.shortcut),
            (s.sanitize_enabled, &s.sanitize_shortcut),
        ] {
            if on {
                let k = key.parse::<Shortcut>().map_err(|_| "Invalid shortcut")?;
                if requested.contains(&k) {
                    return Err("Choose two different shortcuts".into());
                }
                requested.push(k);
            }
        }
        #[cfg(target_os = "linux")]
        if capture::is_wayland() {
            crate::wayland_shortcuts::update(&self.portal, &self.bus, s);
            return Ok(());
        }
        let Some(manager) = &self.manager else {
            return Err("Global shortcuts unavailable".into());
        };
        let mut old = self.keys.lock().unwrap();
        let mut next = Vec::new();
        for k in requested {
            if old.contains(&k) || manager.register(k).is_ok() {
                next.push(k)
            } else {
                for new in next.iter().filter(|n| !old.contains(n)) {
                    let _ = manager.unregister(*new);
                }
                return Err(format!("Shortcut unavailable · {k}"));
            }
        }
        for k in old.iter().filter(|k| !next.contains(k)) {
            let _ = manager.unregister(*k);
        }
        *old = next;
        Ok(())
    }
}
