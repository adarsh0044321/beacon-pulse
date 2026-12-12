//! macOS ScreenCaptureKit capture backend.
//!
//! Captures displays and windows via Apple's ScreenCaptureKit (macOS 12.3+).
//! Frames are delivered as BGRA `CVPixelBuffer`s through the `SCStreamOutput`
//! callback and copied into CPU memory, matching the CPU BGRA path used by the
//! DDA / PrintWindow backends on Windows.
//!
//! The synchronous `SCStream` API is used so this backend implements the
//! synchronous `WindowCapture` trait: the output handler stores the latest
//! frame in a shared slot and `next_frame()` drains it.

use super::{CaptureBackend, CapturedFrame, WindowCapture};
use anyhow::{anyhow, Result};

#[cfg(target_os = "macos")]
use std::sync::{Arc, Mutex};
#[cfg(target_os = "macos")]
use std::time::{SystemTime, UNIX_EPOCH};

/// Frame slot shared between the SCStream output callback and `next_frame`.
#[cfg(target_os = "macos")]
type FrameSlot = Arc<Mutex<Option<CapturedFrame>>>;

// ─────────────────────────────────────────────────────────────────────────────
// macOS implementation
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(target_os = "macos")]
use screencapturekit::prelude::*;

#[cfg(target_os = "macos")]
pub struct ScreenCaptureKitCapture {
    stream: Option<SCStream>,
    target: Option<crate::CaptureTarget>,
    latest: FrameSlot,
    width: u32,
    height: u32,
    scale: f32,
}

#[cfg(target_os = "macos")]
impl ScreenCaptureKitCapture {
    pub fn new() -> Self {
        Self {
            stream: None,
            target: None,
            latest: Arc::new(Mutex::new(None)),
            width: 1920,
            height: 1080,
            scale: 1.0,
        }
    }

    fn start(&mut self, target: crate::CaptureTarget) -> Result<()> {
        let content = SCShareableContent::get()
            .map_err(|e| anyhow!("ScreenCaptureKit: failed to enumerate shareable content: {e}"))?;

        let filter = match &target {
            crate::CaptureTarget::Window(hwnd) => {
                let wanted = *hwnd as u32;
                let window = content
                    .windows()
                    .into_iter()
                    .find(|w| w.window_id() == wanted)
                    .ok_or_else(|| anyhow!("ScreenCaptureKit: window id {hwnd} not shareable"))?;
                SCContentFilter::create()
                    .with_window(&window)
                    .build()
                    .map_err(|e| anyhow!("ScreenCaptureKit: content filter build failed: {e}"))?
            }
            crate::CaptureTarget::Display(hmonitor) => {
                let wanted = *hmonitor as u32;
                let display = content
                    .displays()
                    .into_iter()
                    .find(|d| d.display_id() == wanted)
                    .ok_or_else(|| {
                        anyhow!("ScreenCaptureKit: display id {hmonitor} not shareable")
                    })?;
                SCContentFilter::create()
                    .with_display(&display)
                    .build()
                    .map_err(|e| anyhow!("ScreenCaptureKit: content filter build failed: {e}"))?
            }
            _ => {
                return Err(anyhow!(
                    "ScreenCaptureKit: only Window and Display targets are supported"
                ))
            }
        };

        let config = SCStreamConfiguration::new()
            .with_width(self.width)
            .with_height(self.height)
            .with_pixel_format(PixelFormat::BGRA)
            .with_shows_cursor(true)
            .with_minimum_frame_interval(&CMTime::new(1, 60));

        let latest = self.latest.clone();
        let mut stream = SCStream::new(&filter, &config)
            .map_err(|e| anyhow!("ScreenCaptureKit: stream creation failed: {e}"))?;
        stream
            .add_output_handler(
                move |sample: CMSampleBuffer, _of_type: SCStreamOutputType| {
                    let Some(pb) = sample.pixel_buffer() else {
                        return;
                    };
                    let Ok(guard) = pb.lock(CVPixelBufferLockFlags::READ_ONLY) else {
                        return;
                    };
                    let pixels = match unsafe { guard.as_slice() } {
                        Some(p) => p,
                        None => return,
                    };
                    let w = guard.width();
                    let h = guard.height();
                    let row_bytes = guard.bytes_per_row() as usize;

                    // Copy row-by-row to handle stride != width * 4.
                    let mut data = Vec::with_capacity((w * h * 4) as usize);
                    for row in 0..h {
                        let start = (row as usize) * row_bytes;
                        let end = start + (w as usize) * 4;
                        if end <= pixels.len() {
                            data.extend_from_slice(&pixels[start..end]);
                        }
                    }

                    let ts = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_micros() as u64;

                    let frame = CapturedFrame {
                        data,
                        width: w,
                        height: h,
                        timestamp_us: ts,
                        source: CaptureBackend::ScreenCaptureKit,
                        is_stale: false,
                    };
                    if let Ok(mut slot) = latest.lock() {
                        *slot = Some(frame);
                    }
                },
                SCStreamOutputType::Screen,
            )
            .map_err(|e| anyhow!("ScreenCaptureKit: output handler registration failed: {e}"))?;

        stream
            .start_capture()
            .map_err(|e| anyhow!("ScreenCaptureKit: start_capture failed: {e}"))?;

        self.target = Some(target);
        self.stream = Some(stream);
        Ok(())
    }
}

#[cfg(target_os = "macos")]
impl WindowCapture for ScreenCaptureKitCapture {
    fn start(&mut self, target: crate::CaptureTarget) -> Result<()> {
        self.start(target)
    }

    fn next_frame(&mut self) -> Result<Option<CapturedFrame>> {
        let raw = match self.latest.lock() {
            Ok(mut g) => g.take(),
            Err(_) => None,
        };
        Ok(raw)
    }

    fn stop(&mut self) {
        if let Some(mut stream) = self.stream.take() {
            let _ = stream.stop_capture();
        }
        self.target = None;
        let _ = self.latest.lock().map(|mut g| *g = None);
    }

    fn resize_hint(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
    }

    fn backend(&self) -> CaptureBackend {
        CaptureBackend::ScreenCaptureKit
    }

    fn set_scale(&mut self, _scale: f32) {
        self.scale = _scale;
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Non-macOS stub
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(not(target_os = "macos"))]
pub struct ScreenCaptureKitCapture;

#[cfg(not(target_os = "macos"))]
impl ScreenCaptureKitCapture {
    pub fn new() -> Self {
        Self
    }
}

#[cfg(not(target_os = "macos"))]
impl WindowCapture for ScreenCaptureKitCapture {
    fn start(&mut self, _target: crate::CaptureTarget) -> Result<()> {
        Err(anyhow!("ScreenCaptureKit is macOS-only"))
    }
    fn next_frame(&mut self) -> Result<Option<CapturedFrame>> {
        Ok(None)
    }
    fn stop(&mut self) {}
    fn resize_hint(&mut self, _w: u32, _h: u32) {}
    fn backend(&self) -> CaptureBackend {
        CaptureBackend::ScreenCaptureKit
    }
    fn set_scale(&mut self, _scale: f32) {}
}
