//! Optional LZ4/Zstd compression helpers for control-channel payloads.
//!
//! File chunks and directory listings can be sent either raw (base64-encoded
//! by the sender) or compressed. The presence of a codec is signalled per
//! message via the optional `codec` field, so older peers that never send a
//! codec keep working unchanged.

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::{Deserialize, Serialize};

/// Compression codecs supported for control-channel payloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CompressionCodec {
    Zstd,
    Lz4,
}

impl CompressionCodec {
    /// Parse a codec name as used on the wire ("zstd" / "lz4").
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "zstd" => Some(CompressionCodec::Zstd),
            "lz4" => Some(CompressionCodec::Lz4),
            _ => None,
        }
    }

    /// Wire name of this codec.
    pub fn as_str(&self) -> &'static str {
        match self {
            CompressionCodec::Zstd => "zstd",
            CompressionCodec::Lz4 => "lz4",
        }
    }
}

/// Compress `data` with the given codec.
pub fn compress(data: &[u8], codec: CompressionCodec) -> Vec<u8> {
    match codec {
        CompressionCodec::Zstd => zstd::encode_all(data, 3).unwrap_or_else(|_| data.to_vec()),
        CompressionCodec::Lz4 => lz4_flex::compress_prepend_size(data),
    }
}

/// Decompress `data` with the given codec. Returns an error when the payload
/// is not a valid compressed frame.
pub fn decompress(data: &[u8], codec: CompressionCodec) -> Result<Vec<u8>, String> {
    match codec {
        CompressionCodec::Zstd => {
            zstd::decode_all(data).map_err(|e| format!("zstd decompress failed: {}", e))
        }
        CompressionCodec::Lz4 => lz4_flex::decompress_size_prepended(data)
            .map_err(|e| format!("lz4 decompress failed: {}", e)),
    }
}

/// Detect the codec of a compressed payload. Only zstd frames carry a magic
/// number; lz4 frames are detected via the negotiated codec instead.
pub fn detect_codec(data: &[u8]) -> Option<CompressionCodec> {
    if data.len() >= 4 && data[0] == 0x28 && data[1] == 0xB5 && data[2] == 0x2F && data[3] == 0xFD {
        return Some(CompressionCodec::Zstd);
    }
    None
}

/// Decode a base64-encoded chunk payload. When `codec` is set the payload is
/// expected to be compressed with that codec; otherwise zstd frames are
/// auto-detected and raw payloads are returned as-is.
pub fn decode_payload(data: &str, codec: Option<&str>) -> Result<Vec<u8>, String> {
    let bytes = B64
        .decode(data)
        .map_err(|e| format!("base64 decode failed: {}", e))?;
    match codec.and_then(CompressionCodec::parse) {
        Some(codec) => decompress(&bytes, codec),
        None => match detect_codec(&bytes) {
            Some(codec) => decompress(&bytes, codec),
            None => Ok(bytes),
        },
    }
}

/// Encode raw chunk `data` as base64, optionally compressing it first.
/// Returns the encoded string and, when compression was applied, the codec
/// name that must be sent alongside it.
pub fn encode_payload(data: &[u8], codec: Option<CompressionCodec>) -> (String, Option<String>) {
    match codec {
        Some(codec) => {
            let compressed = compress(data, codec);
            let encoded = B64.encode(&compressed);
            (encoded, Some(codec.as_str().to_string()))
        }
        None => (B64.encode(data), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let text = "beacon pulse log line\n".repeat(200);
        text.into_bytes()
    }

    #[test]
    fn zstd_roundtrip() {
        let data = sample();
        let compressed = compress(&data, CompressionCodec::Zstd);
        assert!(compressed.len() < data.len());
        assert_eq!(
            decompress(&compressed, CompressionCodec::Zstd).unwrap(),
            data
        );
    }

    #[test]
    fn lz4_roundtrip() {
        let data = sample();
        let compressed = compress(&data, CompressionCodec::Lz4);
        assert_eq!(
            decompress(&compressed, CompressionCodec::Lz4).unwrap(),
            data
        );
    }

    #[test]
    fn decode_payload_raw() {
        let data = B64.encode(b"hello");
        let bytes = decode_payload(&data, None).unwrap();
        assert_eq!(bytes, b"hello".to_vec());
    }

    #[test]
    fn decode_payload_compressed_zstd() {
        let data = sample();
        let (encoded, codec) = encode_payload(&data, Some(CompressionCodec::Zstd));
        assert_eq!(codec.as_deref(), Some("zstd"));
        let bytes = decode_payload(&encoded, codec.as_deref()).unwrap();
        assert_eq!(bytes, data);
    }

    #[test]
    fn decode_payload_autodetects_zstd_frame() {
        let data = sample();
        let compressed = compress(&data, CompressionCodec::Zstd);
        let encoded = B64.encode(&compressed);
        let bytes = decode_payload(&encoded, None).expect("decodable");
        assert_eq!(bytes, data);
    }

    #[test]
    fn parse_codec_names() {
        assert_eq!(
            CompressionCodec::parse("zstd"),
            Some(CompressionCodec::Zstd)
        );
        assert_eq!(CompressionCodec::parse("LZ4"), Some(CompressionCodec::Lz4));
        assert_eq!(CompressionCodec::parse("bogus"), None);
    }

    #[test]
    fn detect_zstd_magic() {
        let compressed = compress(b"abc", CompressionCodec::Zstd);
        assert_eq!(detect_codec(&compressed), Some(CompressionCodec::Zstd));
    }

    #[test]
    fn decompress_invalid_errors() {
        assert!(decompress(b"not-zstd", CompressionCodec::Zstd).is_err());
    }
}
