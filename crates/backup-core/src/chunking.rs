use blake3::Hasher;
use fastcdc::v2020::FastCDC;

use crate::{
    Result,
    types::{ChunkDescriptor, CompressionKind},
};

const MIN_COMPRESSION_SAVINGS_BYTES: usize = 4 * 1024;
const MIN_COMPRESSION_SAVINGS_PERCENT: f64 = 0.05;
const ZSTD_LEVEL: i32 = 3;

#[derive(Debug, Clone, Copy)]
pub struct ChunkingConfig {
    pub min_size: u32,
    pub avg_size: u32,
    pub max_size: u32,
}

impl Default for ChunkingConfig {
    fn default() -> Self {
        Self {
            min_size: 256 * 1024,
            avg_size: 1024 * 1024,
            max_size: 4 * 1024 * 1024,
        }
    }
}

pub fn chunk_bytes(bytes: &[u8], config: ChunkingConfig) -> Result<Vec<ChunkDescriptor>> {
    if config.min_size == 0
        || config.min_size > config.avg_size
        || config.avg_size > config.max_size
    {
        return Err(crate::BackupError::InvalidContract(
            "chunk sizes must satisfy 0 < min_size <= avg_size <= max_size".to_owned(),
        ));
    }

    Ok(
        FastCDC::new(bytes, config.min_size, config.avg_size, config.max_size)
            .map(|entry| {
                let chunk = &bytes[entry.offset..entry.offset + entry.length];
                let (chunk_id, digest) = chunk_identity(chunk);
                ChunkDescriptor {
                    chunk_id,
                    offset: entry.offset as u64,
                    length: entry.length as u64,
                    digest,
                    nonce: Vec::new(),
                    compression: CompressionKind::None,
                }
            })
            .collect(),
    )
}

pub fn chunk_identity(bytes: &[u8]) -> (String, Vec<u8>) {
    let mut hasher = Hasher::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    (digest.to_hex().to_string(), digest.as_bytes().to_vec())
}

pub fn maybe_compress(bytes: &[u8]) -> Result<(CompressionKind, Vec<u8>)> {
    let compressed = zstd::bulk::compress(bytes, ZSTD_LEVEL)?;
    let saved_bytes = bytes.len().saturating_sub(compressed.len());
    let saved_percent = if bytes.is_empty() {
        0.0
    } else {
        saved_bytes as f64 / bytes.len() as f64
    };

    if saved_bytes >= MIN_COMPRESSION_SAVINGS_BYTES
        && saved_percent >= MIN_COMPRESSION_SAVINGS_PERCENT
    {
        Ok((CompressionKind::Zstd, compressed))
    } else {
        Ok((CompressionKind::None, bytes.to_vec()))
    }
}

pub fn decompress_payload(
    compression: CompressionKind,
    payload: &[u8],
    plaintext_bytes: usize,
) -> Result<Vec<u8>> {
    match compression {
        CompressionKind::None => Ok(payload.to_vec()),
        CompressionKind::Zstd => Ok(zstd::bulk::decompress(payload, plaintext_bytes)?),
    }
}

#[cfg(test)]
mod tests {
    use super::{ChunkingConfig, chunk_bytes, chunk_identity, decompress_payload, maybe_compress};
    use crate::types::CompressionKind;

    #[test]
    fn chunks_are_deterministic() {
        let payload = vec![b'a'; 512 * 1024];
        let first = chunk_bytes(&payload, ChunkingConfig::default()).unwrap();
        let second = chunk_bytes(&payload, ChunkingConfig::default()).unwrap();
        assert_eq!(first, second);
        assert!(!first.is_empty());
    }

    #[test]
    fn chunking_rejects_invalid_size_ranges() {
        let payload = b"data";
        let invalid = [
            ChunkingConfig {
                min_size: 0,
                avg_size: 1,
                max_size: 1,
            },
            ChunkingConfig {
                min_size: 8,
                avg_size: 4,
                max_size: 16,
            },
            ChunkingConfig {
                min_size: 4,
                avg_size: 16,
                max_size: 8,
            },
        ];

        for config in invalid {
            assert!(chunk_bytes(payload, config).is_err());
        }
    }

    #[test]
    fn chunk_identity_is_stable() {
        let payload = b"hello chunk";
        let first = chunk_identity(payload);
        let second = chunk_identity(payload);
        assert_eq!(first, second);
    }

    #[test]
    fn compression_falls_back_when_not_beneficial() {
        let mut state = 0x1234_5678_u32;
        let payload: Vec<u8> = (0..32_768)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (state >> 16) as u8
            })
            .collect();
        let (compression, stored) = maybe_compress(&payload).unwrap();
        assert_eq!(compression, CompressionKind::None);
        assert_eq!(stored, payload);
    }

    #[test]
    fn compression_round_trips_when_beneficial() {
        let payload = vec![b'x'; 128 * 1024];
        let (compression, stored) = maybe_compress(&payload).unwrap();
        assert_eq!(compression, CompressionKind::Zstd);
        let restored = decompress_payload(compression, &stored, payload.len()).unwrap();
        assert_eq!(restored, payload);
    }
}
