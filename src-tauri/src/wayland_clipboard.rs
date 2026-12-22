//! GTK owns the Wayland selection on the event thread. Do not fall back to
//! XWayland or start a background clipboard watcher.
use gtk::{
    gdk,
    gdk_pixbuf::{Colorspace, Pixbuf},
    Clipboard,
};
use image::RgbaImage;
use std::{sync::mpsc, time::Duration};
use tauri::AppHandle;

pub struct Selection<'a>(pub &'a AppHandle);

impl Selection<'_> {
    pub fn read(&self) -> Result<RgbaImage, &'static str> {
        let (send, recv) = mpsc::channel();
        self.0
            .run_on_main_thread(move || {
                Clipboard::get(&gdk::SELECTION_CLIPBOARD).request_image(move |_, image| {
                    let _ = send.send(image.cloned().ok_or("empty").and_then(rgba));
                });
            })
            .map_err(|_| "failed")?;
        recv.recv_timeout(Duration::from_secs(5))
            .map_err(|_| "failed")?
    }

    pub fn write(&self, image: RgbaImage) -> Result<(), &'static str> {
        let (send, recv) = mpsc::channel();
        self.0
            .run_on_main_thread(move || {
                let (w, h) = image.dimensions();
                let pixbuf = Pixbuf::from_mut_slice(
                    image.into_raw(),
                    Colorspace::Rgb,
                    true,
                    8,
                    w as i32,
                    h as i32,
                    (w * 4) as i32,
                );
                Clipboard::get(&gdk::SELECTION_CLIPBOARD).set_image(&pixbuf);
                let _ = send.send(());
            })
            .map_err(|_| "failed")?;
        recv.recv().map_err(|_| "failed")
    }
}

fn rgba(image: Pixbuf) -> Result<RgbaImage, &'static str> {
    let (w, h) = (image.width() as u32, image.height() as u32);
    if u64::from(w) * u64::from(h) > 50_000_000 {
        return Err("large");
    }
    let pixels = if image.has_alpha() {
        image
    } else {
        image.add_alpha(false, 0, 0, 0).map_err(|_| "failed")?
    };
    let data = pixels.read_pixel_bytes();
    let row = w as usize * 4;
    let mut bytes = Vec::with_capacity(row * h as usize);
    for src in data.chunks(pixels.rowstride() as usize).take(h as usize) {
        bytes.extend_from_slice(src.get(..row).ok_or("failed")?);
    }
    RgbaImage::from_raw(w, h, bytes).ok_or("failed")
}
