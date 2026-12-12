//! macOS VideoToolbox hardware H.264 encoder.
//!
//! Encodes BGRA frames through Apple's VideoToolbox `VTCompressionSession`
//! (wrapped by the `videotoolbox` crate). BGRA input is copied into an
//! `IOSurface`, hardware-encoded to H.264, and the AVCC bitstream is converted
//! to Annex-B for the RTP pipeline. Falls back to OpenH264 (software) when
//! VideoToolbox is unavailable, orchestrated by `FallbackEncoder` in
//! `encoder/mod.rs`.

use super::EncoderConfig;
use anyhow::{anyhow, Result};

#[cfg(target_os = "macos")]
use super::{EncodedPacket, VideoCodec, VideoEncoder};
#[cfg(target_os = "macos")]
use tracing::{debug, info};

// ─────────────────────────────────────────────────────────────────────────────
// macOS implementation
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(target_os = "macos")]
use apple_cf::cm::CMTime;
#[cfg(target_os = "macos")]
use apple_cf::iosurface::{IOSurface, IOSurfaceLockOptions};
#[cfg(target_os = "macos")]
use videotoolbox::prelude::*;

#[cfg(target_os = "macos")]
pub struct VtHardwareEncoder {
    session: CompressionSession,
    config: EncoderConfig,
    frame_count: u64,
    force_keyframe: bool,
    width: u32,
    height: u32,
}

#[cfg(target_os = "macos")]
impl VtHardwareEncoder {
    pub fn new(config: EncoderConfig) -> Result<Self> {
        let session = CompressionSession::builder(config.width, config.height, Codec::H264)
            .with_real_time(true)
            .with_average_bit_rate(config.bitrate_bps)
            .with_expected_frame_rate(config.fps as f32)
            .with_max_keyframe_interval(config.keyframe_interval.max(1))
            .build()
            .map_err(|e| anyhow!("VideoToolbox: compression session creation failed: {e}"))?;
        info!(
            width = config.width,
            height = config.height,
            fps = config.fps,
            bitrate_bps = config.bitrate_bps,
            "VideoToolbox H.264 encoder initialised"
        );
        Ok(Self {
            session,
            config,
            frame_count: 0,
            force_keyframe: true,
            width: config.width,
            height: config.height,
        })
    }

    pub fn name(&self) -> &str {
        "VideoToolbox"
    }

    fn reinit(&mut self) -> Result<()> {
        let cfg = self.config.clone();
        self.session = CompressionSession::builder(cfg.width, cfg.height, Codec::H264)
            .with_real_time(true)
            .with_average_bit_rate(cfg.bitrate_bps)
            .with_expected_frame_rate(cfg.fps as f32)
            .with_max_keyframe_interval(cfg.keyframe_interval.max(1))
            .build()
            .map_err(|e| anyhow!("VideoToolbox: reinit failed: {e}"))?;
        self.frame_count = 0;
        self.force_keyframe = true;
        debug!(
            width = cfg.width,
            height = cfg.height,
            "VideoToolbox encoder reinitialised"
        );
        Ok(())
    }

    /// Copy BGRA pixels into a freshly created `IOSurface` for VideoToolbox.
    fn bgra_to_iosurface(bgra: &[u8], w: u32, h: u32) -> Result<IOSurface> {
        let bytes_per_row = (w * 4) as u32;
        let surface = IOSurface::create(w, h, u32::from_be_bytes(*b"BGRA"), bytes_per_row)
            .ok_or_else(|| anyhow!("VideoToolbox: IOSurface::create returned None"))?;
        let mut guard = surface
            .lock(IOSurfaceLockOptions::empty())
            .map_err(|e| anyhow!("VideoToolbox: IOSurface lock failed: {e}"))?;
        let dst = unsafe {
            guard
                .as_mut_slice()
                .ok_or_else(|| anyhow!("VideoToolbox: IOSurface slice failed"))?
        };
        let row_w = (w as usize) * 4;
        for row in 0..h as usize {
            let src = &bgra[row * row_w..(row + 1) * row_w];
            let start = row * bytes_per_row as usize;
            let end = start + row_w;
            if end <= dst.len() {
                dst[start..end].copy_from_slice(src);
            }
        }
        drop(guard);
        Ok(surface)
    }

    /// Convert AVCC length-prefixed NAL units to Annex-B (`00 00 00 01`
    /// start codes).
    fn avcc_to_annex_b(data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut i = 0;
        while i + 4 <= data.len() {
            let len = u32::from_be_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as usize;
            i += 4;
            if i + len > data.len() {
                break;
            }
            out.extend_from_slice(&[0u8, 0, 0, 1]);
            out.extend_from_slice(&data[i..i + len]);
            i += len;
        }
        out
    }

    fn has_idr(data: &[u8]) -> bool {
        let len = data.len();
        if len < 4 {
            return false;
        }
        let mut i = 0;
        while i + 3 < len {
            if data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
                let nal_type = data[i + 3] & 0x1F;
                if nal_type == 5 {
                    return true;
                }
            }
            i += 1;
        }
        false
    }
}

#[cfg(target_os = "macos")]
impl VideoEncoder for VtHardwareEncoder {
    fn encode_bgra(
        &mut self,
        bgra: &[u8],
        width: u32,
        height: u32,
        timestamp_us: u64,
    ) -> Result<Option<EncodedPacket>> {
        if width != self.width || height != self.height {
            self.width = width;
            self.height = height;
            self.config.width = width;
            self.config.height = height;
            self.reinit()?;
        }

        if self.force_keyframe {
            self.reinit()?;
            self.force_keyframe = false;
        }

        let surface = Self::bgra_to_iosurface(bgra, width, height)?;
        let encoded = self
            .session
            .encode(&surface, CMTime::new(timestamp_us as i64, 1_000_000))
            .map_err(|e| anyhow!("VideoToolbox: encode failed: {e}"))?;

        let data = Self::avcc_to_annex_b(&encoded.data);
        if data.is_empty() {
            return Ok(None);
        }

        let is_keyframe = Self::has_idr(&data);
        self.frame_count += 1;

        debug!(
            frame = self.frame_count,
            is_keyframe,
            bytes = data.len(),
            "VideoToolbox frame encoded"
        );

        Ok(Some(EncodedPacket {
            data,
            timestamp_us,
            is_keyframe,
            width,
            height,
            display_id: 0,
        }))
    }

    fn request_keyframe(&mut self) {
        self.force_keyframe = true;
    }

    fn set_bitrate(&mut self, bps: u32) {
        self.config.bitrate_bps = bps;
        let _ = self.reinit();
    }

    fn set_fps(&mut self, fps: u32) {
        self.config.fps = fps;
        self.config.keyframe_interval = fps;
        let _ = self.reinit();
    }

    fn codec(&self) -> VideoCodec {
        VideoCodec::H264
    }
}

#[cfg(target_os = "macos")]
// SAFETY: VideoToolbox sessions are Send but not Sync; access is single-threaded
// via &mut self, matching the MfHardwareEncoder discipline.
unsafe impl Send for VtHardwareEncoder {}

// ─────────────────────────────────────────────────────────────────────────────
// Non-macOS stub
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(not(target_os = "macos"))]
pub struct VtHardwareEncoder;

#[cfg(not(target_os = "macos"))]
impl VtHardwareEncoder {
    pub fn new(_config: EncoderConfig) -> Result<Self> {
        Err(anyhow!("VideoToolbox is macOS-only"))
    }
    pub fn name(&self) -> &str {
        "VideoToolbox"
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn test_avcc_to_annex_b_single_nal() {
        let avcc = [0u8, 0, 0, 5, 1, 2, 3, 4, 5];
        let annex = VtHardwareEncoder::avcc_to_annex_b(&avcc);
        assert_eq!(annex, [0, 0, 0, 1, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn test_avcc_to_annex_b_two_nals() {
        let avcc = [0, 0, 0, 3, 1, 2, 3, 0, 0, 0, 2, 4, 5];
        let annex = VtHardwareEncoder::avcc_to_annex_b(&avcc);
        assert_eq!(annex, [0, 0, 0, 1, 1, 2, 3, 0, 0, 0, 1, 4, 5]);
    }

    #[test]
    fn test_has_idr() {
        let idr = [0, 0, 0, 1, 0x60, 1, 2, 3];
        assert!(VtHardwareEncoder::has_idr(&idr));
        let non_idr = [0, 0, 0, 1, 0x41, 1, 2, 3];
        assert!(!VtHardwareEncoder::has_idr(&non_idr));
    }
}
