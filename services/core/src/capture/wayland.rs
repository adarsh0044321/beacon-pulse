//! Wayland screen capture via xdg-desktop-portal ScreenCast + PipeWire.
//!
//! On Wayland compositors (GNOME, KDE Plasma, Sway, ...) clients cannot read
//! the screen directly. Instead the user grants access through the
//! `org.freedesktop.portal.ScreenCast` D-Bus portal, which hands back a
//! PipeWire node. Frames are dequeued from PipeWire, converted to packed BGRA,
//! and emitted through the shared [`CapturedFrame`] pipeline (OpenH264 / VA-API
//! encoder downstream, unchanged).
//!
//! Build with `--features wayland-pipewire` on Linux to enable the real
//! backend. Without it, `WaylandCapture::start` returns an error and capture
//! selection falls through to other backends.

use anyhow::Result;

use super::{CaptureBackend, CapturedFrame, WindowCapture};

// ─────────────────────────────────────────────────────────────────────────────
// Session detection (pure, testable, platform independent)
// ─────────────────────────────────────────────────────────────────────────────

/// True when this process is running inside a Wayland session.
///
/// Checks `XDG_SESSION_TYPE=wayland` or a `WAYLAND_DISPLAY` socket name,
/// matching how toolkits (GTK, Qt, SDL) detect Wayland. `XDG_SESSION_TYPE=x11`
/// forces X11 even if `WAYLAND_DISPLAY` leaks into the environment.
pub fn is_wayland() -> bool {
    let session_type = std::env::var("XDG_SESSION_TYPE")
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let wayland_display = std::env::var("WAYLAND_DISPLAY").unwrap_or_default();

    if session_type == "x11" || session_type == "tty" {
        return false;
    }
    session_type == "wayland" || !wayland_display.trim().is_empty()
}

// ─────────────────────────────────────────────────────────────────────────────
// Pixel format conversion (pure, testable)
// ─────────────────────────────────────────────────────────────────────────────

/// Raw video formats we can convert to packed BGRA.
///
/// These map onto the PipeWire `VideoFormat` values we advertise to the
/// compositor when negotiating the stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PwVideoFormat {
    /// B, G, R, A byte order (alpha premultiplied or not — passed through).
    Bgra,
    /// B, G, R, padding — alpha forced opaque.
    Bgrx,
    /// R, G, B, A byte order.
    Rgba,
    /// R, G, B, padding — alpha forced opaque.
    Rgbx,
    /// R, G, B 24-bit.
    Rgb,
    /// B, G, R 24-bit.
    Bgr,
    /// Anything we did not negotiate.
    Unknown,
}

impl PwVideoFormat {
    fn bytes_per_pixel(self) -> usize {
        match self {
            PwVideoFormat::Bgra
            | PwVideoFormat::Bgrx
            | PwVideoFormat::Rgba
            | PwVideoFormat::Rgbx => 4,
            PwVideoFormat::Rgb | PwVideoFormat::Bgr => 3,
            PwVideoFormat::Unknown => 4,
        }
    }
}

/// Convert a captured video frame to packed BGRA (B,G,R,A byte order, the
/// `CapturedFrame` layout). Returns `None` when the buffer is too small or the
/// format is unsupported.
///
/// * `src` — mapped PipeWire buffer bytes
/// * `src_offset` — byte offset of the first pixel (`spa_chunk.offset`)
/// * `stride` — bytes per source row (`spa_chunk.stride`); `0` or negative
///   values fall back to `width * bytes_per_pixel`. Negative strides
///   (bottom-up) are not reconstructed; screen casts are top-down.
/// * `format` — negotiated source pixel format
pub fn convert_to_bgra(
    src: &[u8],
    width: usize,
    height: usize,
    stride: i32,
    src_offset: usize,
    format: PwVideoFormat,
) -> Option<Vec<u8>> {
    if width == 0 || height == 0 {
        return None;
    }
    if format == PwVideoFormat::Unknown {
        return None;
    }

    let src_bpp = format.bytes_per_pixel();
    let src_row_bytes = width.checked_mul(src_bpp)?;
    let stride = if stride <= 0 {
        src_row_bytes
    } else {
        stride as usize
    };
    if stride < src_row_bytes {
        return None;
    }

    let needed = src_offset
        .checked_add((height - 1).checked_mul(stride)?)?
        .checked_add(src_row_bytes)?;
    if src.len() < needed {
        return None;
    }

    let mut out = vec![0u8; width.checked_mul(height)?.checked_mul(4)?];

    for y in 0..height {
        let src_row = src_offset + y * stride;
        let dst_row = y * width * 4;
        for x in 0..width {
            let s = src_row + x * src_bpp;
            let d = dst_row + x * 4;
            match format {
                PwVideoFormat::Bgra => {
                    out[d] = src[s];
                    out[d + 1] = src[s + 1];
                    out[d + 2] = src[s + 2];
                    out[d + 3] = src[s + 3];
                }
                PwVideoFormat::Bgrx => {
                    out[d] = src[s];
                    out[d + 1] = src[s + 1];
                    out[d + 2] = src[s + 2];
                    out[d + 3] = 255;
                }
                PwVideoFormat::Rgba => {
                    out[d] = src[s + 2];
                    out[d + 1] = src[s + 1];
                    out[d + 2] = src[s];
                    out[d + 3] = src[s + 3];
                }
                PwVideoFormat::Rgbx => {
                    out[d] = src[s + 2];
                    out[d + 1] = src[s + 1];
                    out[d + 2] = src[s];
                    out[d + 3] = 255;
                }
                PwVideoFormat::Rgb => {
                    out[d] = src[s + 2];
                    out[d + 1] = src[s + 1];
                    out[d + 2] = src[s];
                    out[d + 3] = 255;
                }
                PwVideoFormat::Bgr => {
                    out[d] = src[s];
                    out[d + 1] = src[s + 1];
                    out[d + 2] = src[s + 2];
                    out[d + 3] = 255;
                }
                PwVideoFormat::Unknown => return None,
            }
        }
    }

    Some(out)
}

// ─────────────────────────────────────────────────────────────────────────────
// Real implementation — Linux + `wayland-pipewire`
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(all(target_os = "linux", feature = "wayland-pipewire"))]
mod imp {
    use super::*;
    use anyhow::{anyhow, Context};
    use ashpd::desktop::{
        screencast::{
            CursorMode, Screencast, SelectSourcesOptions, SourceType, Stream as ScreencastStream,
        },
        PersistMode, Session,
    };
    use crossbeam_channel::{bounded, Receiver, Sender, TrySendError};
    use pipewire as pw;
    use pw::spa;
    use pw::spa::param::video::VideoInfoRaw;
    use std::os::fd::OwnedFd;
    use std::sync::mpsc;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    /// How long `start` waits for portal + PipeWire negotiation to settle
    /// before giving up. Source selection inside the portal dialog is user
    /// paced; once `Start` returns we expect PipeWire setup to be quick.
    const PORTAL_START_TIMEOUT: Duration = Duration::from_secs(120);
    /// Frames buffered between PipeWire and the encoder; excess frames drop.
    const FRAME_QUEUE_CAP: usize = 4;

    pub struct WaylandCapture {
        frame_rx: Option<Receiver<CapturedFrame>>,
        stop_tx: Option<pw::channel::Sender<()>>,
        worker: Option<std::thread::JoinHandle<()>>,
        running: bool,
        /// Last known stream dimensions (updated per frame; informational).
        width: u32,
        height: u32,
    }

    impl WaylandCapture {
        pub fn new() -> Self {
            Self {
                frame_rx: None,
                stop_tx: None,
                worker: None,
                running: false,
                width: 0,
                height: 0,
            }
        }
    }

    fn now_us() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_micros() as u64
    }

    fn source_type_for(target: &crate::CaptureTarget) -> SourceType {
        match target {
            crate::CaptureTarget::Window(_)
            | crate::CaptureTarget::MultiWindow(_)
            | crate::CaptureTarget::DualWindow(_, _) => SourceType::WINDOW | SourceType::MONITOR,
            crate::CaptureTarget::Display(_) | crate::CaptureTarget::MultiDisplay(_) => {
                SourceType::MONITOR
            }
        }
    }

    fn pw_format_to_ours(format: spa::param::video::VideoFormat) -> PwVideoFormat {
        use spa::param::video::VideoFormat as V;
        if format == V::BGRA {
            PwVideoFormat::Bgra
        } else if format == V::BGRx {
            PwVideoFormat::Bgrx
        } else if format == V::RGBA {
            PwVideoFormat::Rgba
        } else if format == V::RGBx {
            PwVideoFormat::Rgbx
        } else if format == V::RGB {
            PwVideoFormat::Rgb
        } else if format == V::BGR {
            PwVideoFormat::Bgr
        } else {
            PwVideoFormat::Unknown
        }
    }

    /// Negotiate an xdg-desktop-portal ScreenCast session and return the
    /// session handle, the first PipeWire node id, and a PipeWire remote fd.
    async fn open_portal(
        sources: SourceType,
    ) -> Result<(Session<Screencast>, ScreencastStream, OwnedFd)> {
        let proxy = Screencast::new()
            .await
            .context("connect to xdg-desktop-portal ScreenCast")?;
        let session = proxy
            .create_session(Default::default())
            .await
            .context("create screencast session")?;

        proxy
            .select_sources(
                &session,
                SelectSourcesOptions::default()
                    .set_cursor_mode(CursorMode::EMBEDDED)
                    .set_sources(sources)
                    .set_multiple(false)
                    .set_persist_mode(PersistMode::DoNot),
            )
            .await
            .context("select screencast sources")?;

        let response = proxy
            .start(&session, None, Default::default())
            .await
            .context("start screencast session")?
            .response()
            .context("screencast request cancelled or rejected by user")?;

        let stream = response
            .streams()
            .first()
            .ok_or_else(|| anyhow!("no screencast stream returned by portal"))?
            .clone();

        let fd = proxy
            .open_pipe_wire_remote(&session, Default::default())
            .await
            .context("open PipeWire remote")?;

        Ok((session, stream, fd))
    }

    struct UserData {
        format: VideoInfoRaw,
    }

    fn build_format_params() -> Option<Vec<u8>> {
        let obj = pw::spa::pod::object!(
            pw::spa::utils::SpaTypes::ObjectParamFormat,
            pw::spa::param::ParamType::EnumFormat,
            pw::spa::pod::property!(
                pw::spa::param::format::FormatProperties::MediaType,
                Id,
                pw::spa::param::format::MediaType::Video
            ),
            pw::spa::pod::property!(
                pw::spa::param::format::FormatProperties::MediaSubtype,
                Id,
                pw::spa::param::format::MediaSubtype::Raw
            ),
            pw::spa::pod::property!(
                pw::spa::param::format::FormatProperties::VideoFormat,
                Choice,
                Enum,
                Id,
                spa::param::video::VideoFormat::BGRA,
                spa::param::video::VideoFormat::BGRA,
                spa::param::video::VideoFormat::BGRx,
                spa::param::video::VideoFormat::RGBA,
                spa::param::video::VideoFormat::RGBx,
                spa::param::video::VideoFormat::RGB,
                spa::param::video::VideoFormat::BGR,
            ),
            pw::spa::pod::property!(
                pw::spa::param::format::FormatProperties::VideoSize,
                Choice,
                Range,
                Rectangle,
                pw::spa::utils::Rectangle {
                    width: 1920,
                    height: 1080
                },
                pw::spa::utils::Rectangle {
                    width: 1,
                    height: 1
                },
                pw::spa::utils::Rectangle {
                    width: 8192,
                    height: 8192
                }
            ),
            pw::spa::pod::property!(
                pw::spa::param::format::FormatProperties::VideoFramerate,
                Choice,
                Range,
                Fraction,
                pw::spa::utils::Fraction { num: 60, denom: 1 },
                pw::spa::utils::Fraction { num: 0, denom: 1 },
                pw::spa::utils::Fraction {
                    num: 1000,
                    denom: 1
                }
            ),
        );

        let serialized = pw::spa::pod::serialize::PodSerializer::serialize(
            std::io::Cursor::new(Vec::new()),
            &pw::spa::pod::Value::Object(obj),
        )
        .ok()?
        .0
        .into_inner();

        Some(serialized)
    }

    /// PipeWire + portal worker. Runs `mainloop.run()` until told to quit.
    fn run_worker(
        target: crate::CaptureTarget,
        frame_tx: Sender<CapturedFrame>,
        pw_stop_rx: pw::channel::Receiver<()>,
        ready_tx: mpsc::Sender<Result<(), String>>,
    ) {
        let ready_err = |msg: String| {
            let _ = ready_tx.send(Err(msg));
        };

        // Portal negotiation (async D-Bus) on a private single-thread runtime.
        let rt = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(e) => return ready_err(format!("tokio runtime: {e}")),
        };

        let sources = source_type_for(&target);
        let (_session, portal_stream, fd) = match rt.block_on(open_portal(sources)) {
            Ok(v) => v,
            Err(e) => return ready_err(format!("{e:#}")),
        };
        let node_id = portal_stream.pipe_wire_node_id();

        // PipeWire setup.
        pw::init();
        let mainloop = match pw::main_loop::MainLoopRc::new(None) {
            Ok(m) => m,
            Err(e) => return ready_err(format!("PipeWire mainloop: {e}")),
        };
        let context = match pw::context::ContextRc::new(&mainloop, None) {
            Ok(c) => c,
            Err(e) => return ready_err(format!("PipeWire context: {e}")),
        };
        let core = match context.connect_fd_rc(fd, None) {
            Ok(c) => c,
            Err(e) => return ready_err(format!("PipeWire connect_fd: {e}")),
        };

        let stream = match pw::stream::StreamRc::new(
            core.clone(),
            "beacon-wayland-capture",
            pw::properties::properties! {
                *pw::keys::MEDIA_TYPE => "Video",
                *pw::keys::MEDIA_CATEGORY => "Capture",
                *pw::keys::MEDIA_ROLE => "Screen",
            },
        ) {
            Ok(s) => s,
            Err(e) => return ready_err(format!("PipeWire stream: {e}")),
        };

        let _stop_receiver = pw_stop_rx.attach(mainloop.loop_(), {
            let mainloop = mainloop.clone();
            move |_| mainloop.quit()
        });

        let _listener = match stream
            .add_local_listener_with_user_data(UserData {
                format: VideoInfoRaw::default(),
            })
            .param_changed(|_, user_data, id, param| {
                let Some(param) = param else {
                    return;
                };
                if id != pw::spa::param::ParamType::Format.as_raw() {
                    return;
                }

                let (media_type, media_subtype) =
                    match pw::spa::param::format_utils::parse_format(param) {
                        Ok(v) => v,
                        Err(_) => return,
                    };
                if media_type != pw::spa::param::format::MediaType::Video
                    || media_subtype != pw::spa::param::format::MediaSubtype::Raw
                {
                    return;
                }

                if user_data.format.parse(param).is_err() {
                    return;
                }
            })
            .process(move |stream, user_data| {
                let mut buffer = match stream.dequeue_buffer() {
                    Some(b) => b,
                    None => return,
                };
                let datas = buffer.datas_mut();
                if datas.is_empty() {
                    return;
                }
                let data = &mut datas[0];

                let (chunk_offset, chunk_stride) = {
                    let chunk = data.chunk();
                    (chunk.offset() as usize, chunk.stride())
                };

                let size = user_data.format.size();
                let width = size.width as usize;
                let height = size.height as usize;
                if width == 0 || height == 0 {
                    return;
                }

                let format = pw_format_to_ours(user_data.format.format());
                if format == PwVideoFormat::Unknown {
                    return;
                }

                let mapped = match data.data() {
                    Some(m) => m,
                    None => return,
                };

                let Some(bgra) =
                    convert_to_bgra(mapped, width, height, chunk_stride, chunk_offset, format)
                else {
                    return;
                };

                let frame = CapturedFrame {
                    data: bgra,
                    width: size.width,
                    height: size.height,
                    timestamp_us: now_us(),
                    source: CaptureBackend::WaylandPipeWire,
                    is_stale: false,
                };

                match frame_tx.try_send(frame) {
                    Ok(()) => {}
                    Err(TrySendError::Full(_)) => {} // encoder behind; drop frame
                    Err(TrySendError::Disconnected(_)) => {}
                }
            })
            .register()
        {
            Ok(l) => l,
            Err(e) => return ready_err(format!("PipeWire listener: {e}")),
        };

        let serialized = match build_format_params() {
            Some(s) => s,
            None => return ready_err("failed to serialize PipeWire format params".to_string()),
        };
        let pod = match spa::pod::Pod::from_bytes(&serialized) {
            Some(p) => p,
            None => return ready_err("failed to build PipeWire format pod".to_string()),
        };
        let mut params = [pod];

        if let Err(e) = stream.connect(
            spa::utils::Direction::Input,
            Some(node_id),
            pw::stream::StreamFlags::AUTOCONNECT | pw::stream::StreamFlags::MAP_BUFFERS,
            &mut params,
        ) {
            return ready_err(format!("PipeWire stream connect: {e}"));
        }

        let _ = ready_tx.send(Ok(()));
        mainloop.run();
    }

    impl WindowCapture for WaylandCapture {
        fn start(&mut self, target: crate::CaptureTarget) -> Result<()> {
            self.stop();

            if !is_wayland() {
                return Err(anyhow!(
                    "Wayland session not detected (XDG_SESSION_TYPE/WAYLAND_DISPLAY); \
                     PipeWire portal capture is only used on Wayland"
                ));
            }

            let (frame_tx, frame_rx) = bounded::<CapturedFrame>(FRAME_QUEUE_CAP);
            let (pw_stop_tx, pw_stop_rx) = pw::channel::channel::<()>();
            let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();

            let worker = std::thread::Builder::new()
                .name("beacon-wayland-pipewire".to_string())
                .spawn(move || run_worker(target, frame_tx, pw_stop_rx, ready_tx))
                .context("spawn Wayland PipeWire worker thread")?;

            match ready_rx.recv_timeout(PORTAL_START_TIMEOUT) {
                Ok(Ok(())) => {
                    self.frame_rx = Some(frame_rx);
                    self.stop_tx = Some(pw_stop_tx);
                    self.worker = Some(worker);
                    self.running = true;
                    Ok(())
                }
                Ok(Err(msg)) => {
                    let _ = pw_stop_tx.send(());
                    let _ = worker.join();
                    Err(anyhow!("Wayland PipeWire capture failed to start: {msg}"))
                }
                Err(_) => {
                    let _ = pw_stop_tx.send(());
                    let _ = worker.join();
                    Err(anyhow!(
                        "timed out waiting for Wayland screencast negotiation"
                    ))
                }
            }
        }

        fn next_frame(&mut self) -> Result<Option<CapturedFrame>> {
            if !self.running {
                return Ok(None);
            }
            let Some(rx) = &self.frame_rx else {
                return Ok(None);
            };

            // Return the freshest queued frame; drop older ones.
            let mut latest: Option<CapturedFrame> = None;
            while let Ok(frame) = rx.try_recv() {
                latest = Some(frame);
            }

            if let Some(ref f) = latest {
                self.width = f.width;
                self.height = f.height;
            }

            Ok(latest)
        }

        fn stop(&mut self) {
            if let Some(stop_tx) = self.stop_tx.take() {
                let _ = stop_tx.send(());
            }
            if let Some(worker) = self.worker.take() {
                let _ = worker.join();
            }
            self.frame_rx = None;
            self.running = false;
        }

        fn resize_hint(&mut self, _width: u32, _height: u32) {
            // The compositor/PipeWire renegotiates stream size; nothing to do.
        }

        fn backend(&self) -> CaptureBackend {
            CaptureBackend::WaylandPipeWire
        }

        fn set_scale(&mut self, _scale: f32) {}
    }

    #[cfg(test)]
    mod imp_tests {
        use super::*;

        #[test]
        fn format_params_serialize() {
            let serialized = build_format_params().expect("serialize format params");
            let pod = spa::pod::Pod::from_bytes(&serialized).expect("pod from bytes");
            let _ = pod;
            assert!(!serialized.is_empty());
        }

        #[test]
        fn pipewire_formats_map_to_ours() {
            use spa::param::video::VideoFormat as V;
            assert_eq!(pw_format_to_ours(V::BGRA), PwVideoFormat::Bgra);
            assert_eq!(pw_format_to_ours(V::BGRx), PwVideoFormat::Bgrx);
            assert_eq!(pw_format_to_ours(V::RGBA), PwVideoFormat::Rgba);
            assert_eq!(pw_format_to_ours(V::RGBx), PwVideoFormat::Rgbx);
            assert_eq!(pw_format_to_ours(V::RGB), PwVideoFormat::Rgb);
            assert_eq!(pw_format_to_ours(V::BGR), PwVideoFormat::Bgr);
            assert_eq!(pw_format_to_ours(V::I420), PwVideoFormat::Unknown);
        }

        #[test]
        fn source_types_match_target_kind() {
            assert_eq!(
                source_type_for(&crate::CaptureTarget::Display(0)),
                SourceType::MONITOR
            );
            assert!(source_type_for(&crate::CaptureTarget::Window(0)).contains(SourceType::WINDOW));
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Fallback stub (non-Linux or feature disabled)
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(not(all(target_os = "linux", feature = "wayland-pipewire")))]
pub struct WaylandCapture;

#[cfg(not(all(target_os = "linux", feature = "wayland-pipewire")))]
impl WaylandCapture {
    pub fn new() -> Self {
        Self
    }
}

#[cfg(not(all(target_os = "linux", feature = "wayland-pipewire")))]
impl WindowCapture for WaylandCapture {
    fn start(&mut self, _target: crate::CaptureTarget) -> Result<()> {
        anyhow::bail!(
            "Wayland/PipeWire capture support not built; rebuild with `--features wayland-pipewire` on Linux"
        )
    }
    fn next_frame(&mut self) -> Result<Option<CapturedFrame>> {
        Ok(None)
    }
    fn stop(&mut self) {}
    fn resize_hint(&mut self, _width: u32, _height: u32) {}
    fn backend(&self) -> CaptureBackend {
        CaptureBackend::WaylandPipeWire
    }
}

#[cfg(all(target_os = "linux", feature = "wayland-pipewire"))]
pub use imp::WaylandCapture;

// ─────────────────────────────────────────────────────────────────────────────
// Tests
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    // ── conversion ──────────────────────────────────────────────────────────

    #[test]
    fn bgra_passthrough_tight_stride() {
        let src = vec![
            1, 2, 3, 4, 5, 6, 7, 8, // row 0
            9, 10, 11, 12, 13, 14, 15, 16, // row 1
        ];
        let out = convert_to_bgra(&src, 2, 2, 8, 0, PwVideoFormat::Bgra).unwrap();
        assert_eq!(out, src);
    }

    #[test]
    fn bgra_respects_stride_padding() {
        // 1px wide, 2 rows, stride 8 (4 px padding bytes per row)
        let src = vec![
            1, 2, 3, 4, 99, 99, 99, 99, // row 0 + pad
            5, 6, 7, 8, 99, 99, 99, 99, // row 1 + pad
        ];
        let out = convert_to_bgra(&src, 1, 2, 8, 0, PwVideoFormat::Bgra).unwrap();
        assert_eq!(out, vec![1, 2, 3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn bgrx_forces_opaque_alpha() {
        let src = vec![10, 20, 30, 0, 40, 50, 60, 0];
        let out = convert_to_bgra(&src, 2, 1, 8, 0, PwVideoFormat::Bgrx).unwrap();
        assert_eq!(out, vec![10, 20, 30, 255, 40, 50, 60, 255]);
    }

    #[test]
    fn rgba_swaps_red_and_blue() {
        // R=1 G=2 B=3 A=4  →  B=3 G=2 R=1 A=4
        let src = vec![1, 2, 3, 4];
        let out = convert_to_bgra(&src, 1, 1, 4, 0, PwVideoFormat::Rgba).unwrap();
        assert_eq!(out, vec![3, 2, 1, 4]);
    }

    #[test]
    fn rgbx_swaps_red_and_blue_and_forces_alpha() {
        let src = vec![1, 2, 3, 77];
        let out = convert_to_bgra(&src, 1, 1, 4, 0, PwVideoFormat::Rgbx).unwrap();
        assert_eq!(out, vec![3, 2, 1, 255]);
    }

    #[test]
    fn rgb24_expands_to_bgra() {
        // R=1 G=2 B=3 → B=3 G=2 R=1 A=255
        let src = vec![1, 2, 3, 4, 5, 6];
        let out = convert_to_bgra(&src, 2, 1, 6, 0, PwVideoFormat::Rgb).unwrap();
        assert_eq!(out, vec![3, 2, 1, 255, 6, 5, 4, 255]);
    }

    #[test]
    fn bgr24_expands_to_bgra() {
        let src = vec![1, 2, 3];
        let out = convert_to_bgra(&src, 1, 1, 3, 0, PwVideoFormat::Bgr).unwrap();
        assert_eq!(out, vec![1, 2, 3, 255]);
    }

    #[test]
    fn source_offset_is_honored() {
        let mut src = vec![0xAA; 8];
        src.extend_from_slice(&[1, 2, 3, 4]);
        let out = convert_to_bgra(&src, 1, 1, 4, 8, PwVideoFormat::Bgra).unwrap();
        assert_eq!(out, vec![1, 2, 3, 4]);
    }

    #[test]
    fn zero_stride_falls_back_to_tight() {
        let src = vec![1, 2, 3, 4, 5, 6, 7, 8];
        let out = convert_to_bgra(&src, 2, 1, 0, 0, PwVideoFormat::Bgra).unwrap();
        assert_eq!(out, src);
    }

    #[test]
    fn rejects_short_buffer() {
        let src = vec![1, 2, 3];
        assert!(convert_to_bgra(&src, 1, 1, 4, 0, PwVideoFormat::Bgra).is_none());
    }

    #[test]
    fn rejects_stride_smaller_than_row() {
        let src = vec![1, 2, 3, 4];
        assert!(convert_to_bgra(&src, 1, 1, 3, 0, PwVideoFormat::Bgra).is_none());
    }

    #[test]
    fn rejects_unknown_format_and_empty_dimensions() {
        let src = vec![1, 2, 3, 4];
        assert!(convert_to_bgra(&src, 1, 1, 4, 0, PwVideoFormat::Unknown).is_none());
        assert!(convert_to_bgra(&src, 0, 1, 4, 0, PwVideoFormat::Bgra).is_none());
        assert!(convert_to_bgra(&src, 1, 0, 4, 0, PwVideoFormat::Bgra).is_none());
    }

    // ── session detection ───────────────────────────────────────────────────

    fn restore_env(key: &str, value: Option<String>) {
        match value {
            Some(v) => std::env::set_var(key, v),
            None => std::env::remove_var(key),
        }
    }

    fn with_env(session_type: Option<&str>, wayland_display: Option<&str>, f: impl FnOnce()) {
        // Serialize env mutation across tests in this module.
        static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());

        let old_type = std::env::var("XDG_SESSION_TYPE").ok();
        let old_display = std::env::var("WAYLAND_DISPLAY").ok();

        match session_type {
            Some(v) => std::env::set_var("XDG_SESSION_TYPE", v),
            None => std::env::remove_var("XDG_SESSION_TYPE"),
        }
        match wayland_display {
            Some(v) => std::env::set_var("WAYLAND_DISPLAY", v),
            None => std::env::remove_var("WAYLAND_DISPLAY"),
        }

        f();

        restore_env("XDG_SESSION_TYPE", old_type);
        restore_env("WAYLAND_DISPLAY", old_display);
    }

    #[test]
    fn detects_wayland_session_type() {
        with_env(Some("wayland"), None, || assert!(is_wayland()));
    }

    #[test]
    fn detects_wayland_display_socket() {
        with_env(None, Some("wayland-0"), || assert!(is_wayland()));
        with_env(Some(""), Some("wayland-0"), || assert!(is_wayland()));
    }

    #[test]
    fn x11_session_type_wins_over_stray_wayland_display() {
        with_env(Some("x11"), Some("wayland-0"), || assert!(!is_wayland()));
    }

    #[test]
    fn tty_without_wayland_display_is_not_wayland() {
        with_env(Some("tty"), None, || assert!(!is_wayland()));
    }

    #[test]
    fn plain_x11_is_not_wayland() {
        with_env(Some("x11"), None, || assert!(!is_wayland()));
        with_env(None, None, || assert!(!is_wayland()));
    }

    #[test]
    fn session_type_matching_is_case_insensitive() {
        with_env(Some("Wayland"), None, || assert!(is_wayland()));
    }
}
