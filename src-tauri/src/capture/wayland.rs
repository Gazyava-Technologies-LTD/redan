//! One consented ScreenCast source. The Screenshot portal can persist a PNG,
//! so we use a temporary PipeWire session and never request a restore token.
use ashpd::desktop::{
    screencast::{Screencast, SelectSourcesOptions, SourceType},
    ResponseError, Session,
};
use gstreamer::{self as gst, prelude::*};
use gstreamer_video::{VideoFrameExt, VideoFrameRef, VideoInfo};
use image::RgbaImage;
use std::{
    os::fd::{AsRawFd, OwnedFd},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

const PORTAL: &str =
    "Wayland capture needs a ScreenCast portal and PipeWire. Check your desktop portal settings.";
const STREAM: &str = "No frame received. Check PipeWire and the GStreamer PipeWire plugin.";

fn copy_frame(sample: &gst::Sample) -> Option<RgbaImage> {
    let info = VideoInfo::from_caps(sample.caps()?).ok()?;
    let (w, h) = (info.width(), info.height());
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 50_000_000 {
        return None;
    }
    let frame = VideoFrameRef::from_buffer_ref_readable(sample.buffer()?, &info).ok()?;
    let stride = usize::try_from(frame.plane_stride()[0]).ok()?;
    let data = frame.plane_data(0).ok()?;
    let row = w as usize * 4;
    if stride < row || data.len() < stride.checked_mul(h as usize)? {
        return None;
    }
    let mut image = RgbaImage::new(w, h);
    for (src, dst) in data.chunks_exact(stride).zip(image.chunks_exact_mut(row)) {
        dst.copy_from_slice(&src[..row]);
    }
    Some(image)
}

fn pull(source: &str, cancel: &AtomicBool) -> Result<Option<RgbaImage>, &'static str> {
    gst::init().map_err(|_| STREAM)?;
    let description = format!("{source} ! videoconvert ! video/x-raw,format=RGBA ! appsink name=frame max-buffers=1 drop=true sync=false");
    let pipeline = gst::parse::launch(&description)
        .map_err(|_| STREAM)?
        .downcast::<gst::Pipeline>()
        .map_err(|_| STREAM)?;
    let sink = pipeline
        .by_name("frame")
        .ok_or(STREAM)?
        .downcast::<gstreamer_app::AppSink>()
        .map_err(|_| STREAM)?;
    let result = (|| {
        pipeline
            .set_state(gst::State::Playing)
            .map_err(|_| STREAM)?;
        let deadline = Instant::now() + Duration::from_secs(10);
        while !cancel.load(Ordering::Acquire) {
            if let Some(sample) = sink.try_pull_sample(gst::ClockTime::from_mseconds(100)) {
                return copy_frame(&sample)
                    .map(Some)
                    .ok_or("Unsupported or oversized Wayland frame");
            }
            if sink.is_eos() || Instant::now() >= deadline {
                return Err(STREAM);
            }
        }
        Ok(None)
    })();
    let _ = pipeline.set_state(gst::State::Null);
    result
}

async fn choose(
    proxy: &Screencast,
    session: &Session<Screencast>,
    source: SourceType,
) -> ashpd::Result<Option<(OwnedFd, u32)>> {
    proxy
        .select_sources(
            session,
            SelectSourcesOptions::default()
                .set_sources(source)
                .set_multiple(false),
        )
        .await?
        .response()?;
    let selected = proxy
        .start(session, None, Default::default())
        .await?
        .response()?;
    let Some(stream) = selected.streams().first() else {
        return Ok(None);
    };
    let fd = proxy
        .open_pipe_wire_remote(session, Default::default())
        .await?;
    Ok(Some((fd, stream.pipe_wire_node_id())))
}

async fn cancelled(flag: &AtomicBool) {
    while !flag.load(Ordering::Acquire) {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

pub async fn grab(mode: &str, cancel: &AtomicBool) -> Result<Option<RgbaImage>, &'static str> {
    let proxy = Screencast::new().await.map_err(|_| PORTAL)?;
    let available = proxy.available_source_types().await.map_err(|_| PORTAL)?;
    let source = if mode == "window" {
        SourceType::WINDOW
    } else {
        SourceType::MONITOR
    };
    if !available.contains(source) {
        return Err("Your desktop cannot share that source. Try a region on a shared display.");
    }
    let session = proxy
        .create_session(Default::default())
        .await
        .map_err(|_| PORTAL)?;
    let choice = tokio::select! {
        result = choose(&proxy, &session, source) => result,
        _ = cancelled(cancel) => Ok(None),
        _ = tokio::time::sleep(Duration::from_secs(120)) => Ok(None),
    };
    let result = match choice {
        Ok(Some((fd, node))) => {
            // Keep the restricted portal descriptor alive until the pipeline is stopped.
            pull(
                &format!(
                    "pipewiresrc fd={} path={node} num-buffers=1",
                    fd.as_raw_fd()
                ),
                cancel,
            )
        }
        Ok(None) | Err(ashpd::Error::Response(ResponseError::Cancelled)) => Ok(None),
        Err(_) => Err(PORTAL),
    };
    let _ = session.close().await;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raw_frame_and_cancellation() {
        let src =
            "videotestsrc pattern=red num-buffers=1 ! video/x-raw,width=317,height=121,format=RGBA";
        let image = pull(src, &AtomicBool::new(false)).unwrap().unwrap();
        assert_eq!(image.dimensions(), (317, 121));
        assert_eq!(image.get_pixel(316, 120).0, [255, 0, 0, 255]);
        assert!(pull(src, &AtomicBool::new(true)).unwrap().is_none());
    }

    #[test]
    #[ignore = "requires the isolated CI compositor"]
    fn wayland_portal() {
        assert_eq!(std::env::var("REDAN_HEADLESS_TEST").as_deref(), Ok("1"));
        let frame = crate::runtime()
            .block_on(grab("screen", &AtomicBool::new(false)))
            .unwrap()
            .unwrap();
        assert_eq!(frame.dimensions(), (1280, 720));
        let [r, g, b, _] = frame.get_pixel(640, 360).0;
        assert!(
            g > 160 && r < 80 && b < 80,
            "expected the synthetic green output"
        );
    }
}
