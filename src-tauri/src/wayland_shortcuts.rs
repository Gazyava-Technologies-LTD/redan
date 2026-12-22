//! The compositor owns global bindings. The saved combinations are suggestions.
use crate::{Bus, Event, Settings, Shortcut};
use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
use futures_util::StreamExt;
use std::sync::Mutex;

use tokio::sync::oneshot;

#[derive(Default)]
pub struct Bindings(Mutex<Option<oneshot::Sender<()>>>);

fn trigger(key: &str) -> Option<String> {
    let hotkey = key.parse::<Shortcut>().ok()?.into_string();
    let mut parts: Vec<_> = hotkey.split('+').collect();
    let code = parts.pop()?;
    let mut result = String::new();
    for part in parts {
        result.push_str(match part {
            "control" => "CTRL+",
            "alt" => "ALT+",
            "shift" => "SHIFT+",
            "super" => "LOGO+",
            _ => return None,
        });
    }
    if let Some(letter) = code.strip_prefix("Key") {
        result.push_str(&letter.to_ascii_lowercase());
    } else {
        result.push_str(match code {
            "Enter" => "Return",
            "Space" => "space",
            "PrintScreen" => "Print",
            "Backspace" => "BackSpace",
            _ => code
                .strip_prefix("Digit")
                .or_else(|| code.strip_prefix("Arrow"))
                .unwrap_or(code),
        });
    }
    Some(result)
}

pub fn update(slot: &Bindings, app: &Bus, settings: &Settings) {
    let mut bindings = Vec::new();
    for (enabled, id, label, key) in [
        (
            settings.shortcut_enabled,
            "capture",
            "Capture a region",
            &settings.shortcut,
        ),
        (
            settings.sanitize_enabled,
            "sanitize",
            "Sanitize clipboard image",
            &settings.sanitize_shortcut,
        ),
    ] {
        if enabled {
            bindings.push(NewShortcut::new(id, label).preferred_trigger(trigger(key).as_deref()));
        }
    }

    let mut previous = slot.0.lock().unwrap();
    // Dropping the previous sender closes that portal session.
    previous.take();
    if bindings.is_empty() {
        return;
    }
    let (tx, rx) = oneshot::channel();
    *previous = Some(tx);
    let handle = app.clone();
    crate::runtime().spawn(async move {
        if !listen(&handle, bindings, rx).await.unwrap_or(false) {
            let _ = handle.try_send(Event::Note(
                "Desktop shortcuts unavailable · Use Capture".into(),
            ));
        }
    });
}

async fn listen(
    app: &Bus,
    bindings: Vec<NewShortcut>,
    stop: oneshot::Receiver<()>,
) -> ashpd::Result<bool> {
    let portal = GlobalShortcuts::new().await?;
    let session = portal.create_session(Default::default()).await?;
    let run = async {
        let mut events = portal.receive_activated().await?;
        let mut closed = session.receive_closed().await?;
        let assigned = portal
            .bind_shortcuts(&session, &bindings, None, Default::default())
            .await?
            .response()?;
        if assigned.shortcuts().is_empty() {
            return Ok(false);
        }
        loop {
            tokio::select! {
                _ = closed.next()=> return Ok(false),
                event=events.next()=> match event {
                    None=>return Ok(false),
                    Some(event)=>match event.shortcut_id(){
                        "capture"=>{let _=app.try_send(Event::Capture("region"));},
                        "sanitize"=>{let _=app.try_send(Event::Sanitize);},
                        _=>{}
                    }
                }
            }
        }
    };
    let result = tokio::select! { result=run=>result, _=stop=>Ok(true) };
    let _ = session.close().await;
    result
}

#[test]
fn portal_accelerators() {
    assert_eq!(
        trigger("CommandOrControl+Shift+S").as_deref(),
        Some("SHIFT+CTRL+s")
    );
    assert_eq!(
        trigger("Ctrl+Alt+Shift+V").as_deref(),
        Some("SHIFT+CTRL+ALT+v")
    );
    assert_eq!(trigger("Super+Enter").as_deref(), Some("LOGO+Return"));
}
