use std::fs;

use base64::{Engine as _, engine::general_purpose::STANDARD_NO_PAD};
use camino::Utf8PathBuf;
use rusqlite::{Transaction, params};
use serde::Deserialize;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use crate::{
    BackupError, Result,
    types::{
        BackupScope, BackupScopeKind, ChunkDescriptor, CompressionKind, DeviceIdentity, FileEntry,
        RepositoryConfig, RepositorySystemState, SnapshotManifest,
    },
};

use super::{RepositoryPaths, bootstrap::SYSTEM_DIR, store};

pub(super) fn import_legacy_repository_state(
    paths: &RepositoryPaths,
) -> Result<Option<RepositorySystemState>> {
    let state_path = paths.legacy_state_path();
    if !std::path::Path::new(state_path.as_str()).exists() {
        return Ok(None);
    }

    let contents = fs::read_to_string(state_path.as_str())?;
    let state = serde_json::from_str::<LegacyRepositorySystemState>(&contents)?;
    Ok(Some(RepositorySystemState {
        repository_id: state.repository_id,
        created_at: state.created_at,
        config: RepositoryConfig {
            volume_guid: state.config.volume_guid,
            drive_label: state.config.drive_label,
            repository_root: paths.root.clone(),
            max_repository_bytes: state.config.max_repository_bytes,
            telemetry_opt_in: state.config.telemetry_opt_in,
        },
    }))
}

pub(super) fn import_legacy_snapshot_manifests(
    connection: &Transaction<'_>,
    paths: &RepositoryPaths,
    fallback_repository_id: &str,
) -> Result<()> {
    let root = std::path::Path::new(paths.root.as_str());
    if !root.exists() {
        return Ok(());
    }

    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
            continue;
        };
        if name == SYSTEM_DIR {
            continue;
        }
        let snapshots_dir = path.join("snapshots");
        if !snapshots_dir.exists() {
            continue;
        }

        for manifest_entry in fs::read_dir(&snapshots_dir)? {
            let manifest_entry = manifest_entry?;
            if manifest_entry.file_type()?.is_dir()
                || manifest_entry
                    .path()
                    .extension()
                    .and_then(|ext| ext.to_str())
                    != Some("json")
            {
                continue;
            }
            let contents = fs::read_to_string(manifest_entry.path())?;
            let manifest = serde_json::from_str::<LegacySnapshotManifest>(&contents)?
                .into_snapshot_manifest(fallback_repository_id)?;
            connection.execute(
                "INSERT OR IGNORE INTO devices (
                   device_id, display_name, device_slug, platform, certificate_fingerprint
                 ) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    &manifest.device.device_id,
                    &manifest.device.display_name,
                    &manifest.device.device_slug,
                    &manifest.device.platform,
                    manifest.device.certificate_fingerprint.clone(),
                ],
            )?;
            connection.execute(
                "INSERT OR IGNORE INTO snapshots (
                   snapshot_id, repository_id, device_id, scopes_json, total_bytes, created_at_ms,
                   manifest_version, signature
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    &manifest.snapshot_id,
                    &manifest.repository_id,
                    &manifest.device.device_id,
                    store::serialize_json(&manifest.scopes)?,
                    manifest.total_bytes,
                    store::to_epoch_millis(manifest.created_at),
                    manifest.manifest_version,
                    manifest.signature.clone(),
                ],
            )?;

            for chunk in &manifest.chunks {
                connection.execute(
                    "INSERT OR IGNORE INTO chunks (
                       chunk_id, offset_bytes, length_bytes, digest, nonce, compression
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        &chunk.chunk_id,
                        chunk.offset,
                        chunk.length,
                        chunk.digest.clone(),
                        chunk.nonce.clone(),
                        chunk.compression as i64,
                    ],
                )?;
            }

            for (index, file) in manifest.files.iter().enumerate() {
                connection.execute(
                    "INSERT OR IGNORE INTO snapshot_files (
                       snapshot_id, relative_path, original_size, file_index
                     ) VALUES (?1, ?2, ?3, ?4)",
                    params![
                        &manifest.snapshot_id,
                        file.relative_path.as_str(),
                        file.original_size,
                        index as i64,
                    ],
                )?;
                for (ordinal, chunk_id) in file.chunk_ids.iter().enumerate() {
                    connection.execute(
                        "INSERT OR IGNORE INTO snapshot_file_chunks (
                           snapshot_id, relative_path, chunk_id, ordinal
                         ) VALUES (?1, ?2, ?3, ?4)",
                        params![
                            &manifest.snapshot_id,
                            file.relative_path.as_str(),
                            chunk_id,
                            ordinal as i64,
                        ],
                    )?;
                }
            }
        }
    }

    Ok(())
}

#[derive(Debug, Deserialize)]
struct LegacyRepositorySystemState {
    repository_id: String,
    #[serde(deserialize_with = "deserialize_rfc3339")]
    created_at: OffsetDateTime,
    config: LegacyRepositoryConfig,
}

#[derive(Debug, Deserialize)]
struct LegacyRepositoryConfig {
    volume_guid: String,
    drive_label: Option<String>,
    max_repository_bytes: Option<u64>,
    telemetry_opt_in: bool,
}

#[derive(Debug, Deserialize)]
struct LegacySnapshotManifest {
    snapshot_id: String,
    repository_id: Option<String>,
    device: LegacyDeviceIdentity,
    scopes: Vec<LegacyBackupScope>,
    files: Vec<LegacyFileEntry>,
    chunks: Vec<LegacyChunkDescriptor>,
    total_bytes: u64,
    #[serde(deserialize_with = "deserialize_rfc3339")]
    created_at: OffsetDateTime,
    manifest_version: u16,
    signature_b64: Option<String>,
}

impl LegacySnapshotManifest {
    fn into_snapshot_manifest(self, fallback_repository_id: &str) -> Result<SnapshotManifest> {
        Ok(SnapshotManifest {
            snapshot_id: self.snapshot_id,
            repository_id: self
                .repository_id
                .unwrap_or_else(|| fallback_repository_id.to_owned()),
            device: self.device.into_device_identity(),
            scopes: self
                .scopes
                .into_iter()
                .map(LegacyBackupScope::into_backup_scope)
                .collect(),
            files: self
                .files
                .into_iter()
                .map(LegacyFileEntry::into_file_entry)
                .collect(),
            chunks: self
                .chunks
                .into_iter()
                .map(LegacyChunkDescriptor::into_chunk_descriptor)
                .collect::<Result<Vec<_>>>()?,
            total_bytes: self.total_bytes,
            created_at: self.created_at,
            manifest_version: u32::from(self.manifest_version),
            signature: self
                .signature_b64
                .map(|value| STANDARD_NO_PAD.decode(value))
                .transpose()
                .map_err(|error| {
                    BackupError::InvalidContract(format!("invalid legacy signature: {error}"))
                })?,
        })
    }
}

#[derive(Debug, Deserialize)]
struct LegacyDeviceIdentity {
    device_id: String,
    display_name: String,
    device_slug: String,
    platform: String,
    certificate_fingerprint: Option<String>,
}

impl LegacyDeviceIdentity {
    fn into_device_identity(self) -> DeviceIdentity {
        DeviceIdentity {
            device_id: self.device_id,
            display_name: self.display_name,
            device_slug: self.device_slug,
            platform: self.platform,
            certificate_fingerprint: self
                .certificate_fingerprint
                .and_then(|value| STANDARD_NO_PAD.decode(value).ok()),
        }
    }
}

#[derive(Debug, Deserialize)]
struct LegacyBackupScope {
    kind: LegacyBackupScopeKind,
    include_patterns: Vec<String>,
    exclude_patterns: Vec<String>,
}

impl LegacyBackupScope {
    fn into_backup_scope(self) -> BackupScope {
        BackupScope {
            kind: match self.kind {
                LegacyBackupScopeKind::Photos => BackupScopeKind::Photos,
                LegacyBackupScopeKind::Videos => BackupScopeKind::Videos,
                LegacyBackupScopeKind::Music | LegacyBackupScopeKind::Audio => {
                    BackupScopeKind::Audio
                }
                LegacyBackupScopeKind::Documents => BackupScopeKind::Documents,
                LegacyBackupScopeKind::Downloads => BackupScopeKind::Downloads,
                LegacyBackupScopeKind::CustomFolders => BackupScopeKind::CustomFolders,
                LegacyBackupScopeKind::AllSharedStorage => BackupScopeKind::AllSharedStorage,
            },
            include_patterns: self.include_patterns,
            exclude_patterns: self.exclude_patterns,
        }
    }
}

#[derive(Debug, Deserialize)]
enum LegacyBackupScopeKind {
    Photos,
    Videos,
    Music,
    Audio,
    Documents,
    Downloads,
    CustomFolders,
    AllSharedStorage,
}

#[derive(Debug, Deserialize)]
struct LegacyFileEntry {
    relative_path: Utf8PathBuf,
    original_size: u64,
    chunk_ids: Vec<String>,
}

impl LegacyFileEntry {
    fn into_file_entry(self) -> FileEntry {
        FileEntry {
            relative_path: self.relative_path,
            original_size: self.original_size,
            chunk_ids: self.chunk_ids,
        }
    }
}

#[derive(Debug, Deserialize)]
struct LegacyChunkDescriptor {
    chunk_id: String,
    offset: u64,
    length: u64,
    digest_hex: String,
    nonce_b64: String,
    compression: String,
}

impl LegacyChunkDescriptor {
    fn into_chunk_descriptor(self) -> Result<ChunkDescriptor> {
        Ok(ChunkDescriptor {
            chunk_id: self.chunk_id,
            offset: self.offset,
            length: self.length,
            digest: hex::decode(self.digest_hex).map_err(|error| {
                BackupError::InvalidContract(format!("invalid legacy chunk digest: {error}"))
            })?,
            nonce: STANDARD_NO_PAD.decode(self.nonce_b64).map_err(|error| {
                BackupError::InvalidContract(format!("invalid legacy nonce: {error}"))
            })?,
            compression: if self.compression.eq_ignore_ascii_case("zstd") {
                CompressionKind::Zstd
            } else {
                CompressionKind::None
            },
        })
    }
}

fn deserialize_rfc3339<'de, D>(deserializer: D) -> std::result::Result<OffsetDateTime, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = String::deserialize(deserializer)?;
    OffsetDateTime::parse(&value, &Rfc3339).map_err(serde::de::Error::custom)
}
