use backup_protocol::backupdevice::v1 as proto;
use camino::Utf8PathBuf;
use prost_types::Timestamp;
use time::OffsetDateTime;

use crate::{
    BackupError, Result,
    types::{
        BackupScope, BackupScopeKind, BackupSession, BackupSessionState, ChunkDescriptor,
        CompressionKind, DeviceIdentity, DevicePolicy, FileEntry, IdlePolicy, IntegrityFinding,
        IntegrityFindingKind, IntegrityScanMode, IntegrityScanReport, PairingRecord,
        RemoteEndpointRecord, RepositoryConfig, RepositoryHealthReport, RepositoryHealthState,
        RepositorySummary, RestoreJob, RestoreJobStatus, RetentionOutcome, RetentionPolicy,
        SnapshotManifest,
    },
};

fn empty_string_as_none(value: String) -> Option<String> {
    if value.trim().is_empty() {
        None
    } else {
        Some(value)
    }
}

fn none_as_empty_string(value: &Option<String>) -> String {
    value.clone().unwrap_or_default()
}

fn optional_bytes(bytes: Vec<u8>) -> Option<Vec<u8>> {
    if bytes.is_empty() { None } else { Some(bytes) }
}

fn bytes_or_empty(bytes: &Option<Vec<u8>>) -> Vec<u8> {
    bytes.clone().unwrap_or_default()
}

fn timestamp_from_datetime(value: OffsetDateTime) -> Timestamp {
    Timestamp {
        seconds: value.unix_timestamp(),
        nanos: value.nanosecond() as i32,
    }
}

fn datetime_from_timestamp(
    value: Option<Timestamp>,
    field: &'static str,
) -> Result<OffsetDateTime> {
    let timestamp =
        value.ok_or_else(|| BackupError::Contract(format!("missing timestamp field {field}")))?;
    OffsetDateTime::from_unix_timestamp(timestamp.seconds)
        .map(|datetime| datetime + time::Duration::nanoseconds(i64::from(timestamp.nanos)))
        .map_err(|error| BackupError::Contract(format!("invalid timestamp for {field}: {error}")))
}

impl From<BackupScopeKind> for proto::BackupScopeKind {
    fn from(value: BackupScopeKind) -> Self {
        match value {
            BackupScopeKind::Photos => Self::Photos,
            BackupScopeKind::Videos => Self::Videos,
            BackupScopeKind::Audio => Self::Audio,
            BackupScopeKind::Documents => Self::Documents,
            BackupScopeKind::Downloads => Self::Downloads,
            BackupScopeKind::CustomFolders => Self::CustomFolders,
            BackupScopeKind::AllSharedStorage => Self::AllSharedStorage,
        }
    }
}

impl TryFrom<i32> for BackupScopeKind {
    type Error = BackupError;

    fn try_from(value: i32) -> Result<Self> {
        match proto::BackupScopeKind::try_from(value)
            .map_err(|_| BackupError::Contract(format!("invalid backup scope kind {value}")))?
        {
            proto::BackupScopeKind::Photos => Ok(Self::Photos),
            proto::BackupScopeKind::Videos => Ok(Self::Videos),
            proto::BackupScopeKind::Audio => Ok(Self::Audio),
            proto::BackupScopeKind::Documents => Ok(Self::Documents),
            proto::BackupScopeKind::Downloads => Ok(Self::Downloads),
            proto::BackupScopeKind::CustomFolders => Ok(Self::CustomFolders),
            proto::BackupScopeKind::AllSharedStorage => Ok(Self::AllSharedStorage),
            proto::BackupScopeKind::Unspecified => Err(BackupError::Contract(
                "backup scope kind cannot be unspecified".to_owned(),
            )),
        }
    }
}

impl From<CompressionKind> for proto::CompressionKind {
    fn from(value: CompressionKind) -> Self {
        match value {
            CompressionKind::None => Self::None,
            CompressionKind::Zstd => Self::Zstd,
        }
    }
}

impl TryFrom<i32> for CompressionKind {
    type Error = BackupError;

    fn try_from(value: i32) -> Result<Self> {
        match proto::CompressionKind::try_from(value)
            .map_err(|_| BackupError::Contract(format!("invalid compression kind {value}")))?
        {
            proto::CompressionKind::None => Ok(Self::None),
            proto::CompressionKind::Zstd => Ok(Self::Zstd),
            proto::CompressionKind::Unspecified => Err(BackupError::Contract(
                "compression kind cannot be unspecified".to_owned(),
            )),
        }
    }
}

impl From<BackupSessionState> for proto::BackupSessionState {
    fn from(value: BackupSessionState) -> Self {
        match value {
            BackupSessionState::Open => Self::Open,
            BackupSessionState::Committed => Self::Committed,
            BackupSessionState::Canceled => Self::Canceled,
        }
    }
}

impl TryFrom<i32> for BackupSessionState {
    type Error = BackupError;

    fn try_from(value: i32) -> Result<Self> {
        match proto::BackupSessionState::try_from(value)
            .map_err(|_| BackupError::Contract(format!("invalid backup session state {value}")))?
        {
            proto::BackupSessionState::Open => Ok(Self::Open),
            proto::BackupSessionState::Committed => Ok(Self::Committed),
            proto::BackupSessionState::Canceled => Ok(Self::Canceled),
            proto::BackupSessionState::Unspecified => Err(BackupError::Contract(
                "backup session state cannot be unspecified".to_owned(),
            )),
        }
    }
}

impl From<RestoreJobStatus> for proto::RestoreJobStatus {
    fn from(value: RestoreJobStatus) -> Self {
        match value {
            RestoreJobStatus::Pending => Self::Pending,
            RestoreJobStatus::Running => Self::Running,
            RestoreJobStatus::Completed => Self::Completed,
            RestoreJobStatus::Failed => Self::Failed,
            RestoreJobStatus::Canceled => Self::Canceled,
        }
    }
}

impl TryFrom<i32> for RestoreJobStatus {
    type Error = BackupError;

    fn try_from(value: i32) -> Result<Self> {
        match proto::RestoreJobStatus::try_from(value)
            .map_err(|_| BackupError::Contract(format!("invalid restore job status {value}")))?
        {
            proto::RestoreJobStatus::Pending => Ok(Self::Pending),
            proto::RestoreJobStatus::Running => Ok(Self::Running),
            proto::RestoreJobStatus::Completed => Ok(Self::Completed),
            proto::RestoreJobStatus::Failed => Ok(Self::Failed),
            proto::RestoreJobStatus::Canceled => Ok(Self::Canceled),
            proto::RestoreJobStatus::Unspecified => Err(BackupError::Contract(
                "restore job status cannot be unspecified".to_owned(),
            )),
        }
    }
}

impl From<RepositoryHealthState> for proto::RepositoryHealthState {
    fn from(value: RepositoryHealthState) -> Self {
        match value {
            RepositoryHealthState::Healthy => Self::Healthy,
            RepositoryHealthState::Degraded => Self::Degraded,
            RepositoryHealthState::Unhealthy => Self::Unhealthy,
        }
    }
}

impl TryFrom<i32> for RepositoryHealthState {
    type Error = BackupError;

    fn try_from(value: i32) -> Result<Self> {
        match proto::RepositoryHealthState::try_from(value).map_err(|_| {
            BackupError::Contract(format!("invalid repository health state {value}"))
        })? {
            proto::RepositoryHealthState::Healthy => Ok(Self::Healthy),
            proto::RepositoryHealthState::Degraded => Ok(Self::Degraded),
            proto::RepositoryHealthState::Unhealthy => Ok(Self::Unhealthy),
            proto::RepositoryHealthState::Unspecified => Err(BackupError::Contract(
                "repository health state cannot be unspecified".to_owned(),
            )),
        }
    }
}

impl From<IntegrityScanMode> for proto::IntegrityScanMode {
    fn from(value: IntegrityScanMode) -> Self {
        match value {
            IntegrityScanMode::Quick => Self::Quick,
            IntegrityScanMode::Full => Self::Full,
        }
    }
}

impl TryFrom<i32> for IntegrityScanMode {
    type Error = BackupError;

    fn try_from(value: i32) -> Result<Self> {
        match proto::IntegrityScanMode::try_from(value)
            .map_err(|_| BackupError::Contract(format!("invalid integrity scan mode {value}")))?
        {
            proto::IntegrityScanMode::Quick => Ok(Self::Quick),
            proto::IntegrityScanMode::Full => Ok(Self::Full),
            proto::IntegrityScanMode::Unspecified => Err(BackupError::Contract(
                "integrity scan mode cannot be unspecified".to_owned(),
            )),
        }
    }
}

impl From<IntegrityFindingKind> for proto::IntegrityFindingKind {
    fn from(value: IntegrityFindingKind) -> Self {
        match value {
            IntegrityFindingKind::MissingPayload => Self::MissingPayload,
            IntegrityFindingKind::OrphanChunkFile => Self::OrphanChunkFile,
            IntegrityFindingKind::RefCountMismatch => Self::RefCountMismatch,
            IntegrityFindingKind::ManifestExportMissing => Self::ManifestExportMissing,
            IntegrityFindingKind::MetadataMismatch => Self::MetadataMismatch,
            IntegrityFindingKind::DecryptFailed => Self::DecryptFailed,
            IntegrityFindingKind::DecompressionFailed => Self::DecompressionFailed,
            IntegrityFindingKind::DigestMismatch => Self::DigestMismatch,
        }
    }
}

impl TryFrom<i32> for IntegrityFindingKind {
    type Error = BackupError;

    fn try_from(value: i32) -> Result<Self> {
        match proto::IntegrityFindingKind::try_from(value)
            .map_err(|_| BackupError::Contract(format!("invalid integrity finding kind {value}")))?
        {
            proto::IntegrityFindingKind::MissingPayload => Ok(Self::MissingPayload),
            proto::IntegrityFindingKind::OrphanChunkFile => Ok(Self::OrphanChunkFile),
            proto::IntegrityFindingKind::RefCountMismatch => Ok(Self::RefCountMismatch),
            proto::IntegrityFindingKind::ManifestExportMissing => Ok(Self::ManifestExportMissing),
            proto::IntegrityFindingKind::MetadataMismatch => Ok(Self::MetadataMismatch),
            proto::IntegrityFindingKind::DecryptFailed => Ok(Self::DecryptFailed),
            proto::IntegrityFindingKind::DecompressionFailed => Ok(Self::DecompressionFailed),
            proto::IntegrityFindingKind::DigestMismatch => Ok(Self::DigestMismatch),
            proto::IntegrityFindingKind::Unspecified => Err(BackupError::Contract(
                "integrity finding kind cannot be unspecified".to_owned(),
            )),
        }
    }
}

impl From<DeviceIdentity> for proto::DeviceIdentity {
    fn from(value: DeviceIdentity) -> Self {
        Self {
            device_id: value.device_id,
            display_name: value.display_name,
            device_slug: value.device_slug,
            platform: value.platform,
            certificate_fingerprint: bytes_or_empty(&value.certificate_fingerprint),
        }
    }
}

impl TryFrom<proto::DeviceIdentity> for DeviceIdentity {
    type Error = BackupError;

    fn try_from(value: proto::DeviceIdentity) -> Result<Self> {
        Ok(Self {
            device_id: value.device_id,
            display_name: value.display_name,
            device_slug: value.device_slug,
            platform: value.platform,
            certificate_fingerprint: optional_bytes(value.certificate_fingerprint),
        })
    }
}

impl From<BackupScope> for proto::BackupScope {
    fn from(value: BackupScope) -> Self {
        Self {
            kind: proto::BackupScopeKind::from(value.kind) as i32,
            include_patterns: value.include_patterns,
            exclude_patterns: value.exclude_patterns,
        }
    }
}

impl TryFrom<proto::BackupScope> for BackupScope {
    type Error = BackupError;

    fn try_from(value: proto::BackupScope) -> Result<Self> {
        Ok(Self {
            kind: value.kind.try_into()?,
            include_patterns: value.include_patterns,
            exclude_patterns: value.exclude_patterns,
        })
    }
}

impl From<IdlePolicy> for proto::IdlePolicy {
    fn from(value: IdlePolicy) -> Self {
        Self {
            enabled: value.enabled,
            cpu_percent_threshold: value.cpu_percent_threshold,
            gpu_percent_threshold: value.gpu_percent_threshold,
            memory_percent_threshold: value.memory_percent_threshold,
            drive_percent_threshold: value.drive_percent_threshold,
            start_after_idle_seconds: value.start_after_idle_seconds,
            stop_after_busy_seconds: value.stop_after_busy_seconds,
            require_unmetered_network: value.require_unmetered_network,
            enhanced_usage_access: value.enhanced_usage_access,
            requires_charging: value.requires_charging,
            requires_device_idle: value.requires_device_idle,
            min_battery_percent: value.min_battery_percent,
        }
    }
}

impl From<proto::IdlePolicy> for IdlePolicy {
    fn from(value: proto::IdlePolicy) -> Self {
        Self {
            enabled: value.enabled,
            cpu_percent_threshold: value.cpu_percent_threshold,
            gpu_percent_threshold: value.gpu_percent_threshold,
            memory_percent_threshold: value.memory_percent_threshold,
            drive_percent_threshold: value.drive_percent_threshold,
            start_after_idle_seconds: value.start_after_idle_seconds,
            stop_after_busy_seconds: value.stop_after_busy_seconds,
            require_unmetered_network: value.require_unmetered_network,
            enhanced_usage_access: value.enhanced_usage_access,
            requires_charging: value.requires_charging,
            requires_device_idle: value.requires_device_idle,
            min_battery_percent: value.min_battery_percent,
        }
    }
}

impl From<RepositoryConfig> for proto::RepositoryConfig {
    fn from(value: RepositoryConfig) -> Self {
        Self {
            volume_guid: value.volume_guid,
            drive_label: none_as_empty_string(&value.drive_label),
            repository_root: value.repository_root.into_string(),
            max_repository_bytes: value.max_repository_bytes.unwrap_or_default(),
            telemetry_opt_in: value.telemetry_opt_in,
        }
    }
}

impl TryFrom<proto::RepositoryConfig> for RepositoryConfig {
    type Error = BackupError;

    fn try_from(value: proto::RepositoryConfig) -> Result<Self> {
        Ok(Self {
            volume_guid: value.volume_guid,
            drive_label: empty_string_as_none(value.drive_label),
            repository_root: Utf8PathBuf::from(value.repository_root),
            max_repository_bytes: if value.max_repository_bytes == 0 {
                None
            } else {
                Some(value.max_repository_bytes)
            },
            telemetry_opt_in: value.telemetry_opt_in,
        })
    }
}

impl From<DevicePolicy> for proto::DevicePolicy {
    fn from(value: DevicePolicy) -> Self {
        Self {
            device: Some(value.device.into()),
            scopes: value.scopes.into_iter().map(Into::into).collect(),
            idle_policy: Some(value.idle_policy.into()),
            updated_at: Some(timestamp_from_datetime(value.updated_at)),
        }
    }
}

impl TryFrom<proto::DevicePolicy> for DevicePolicy {
    type Error = BackupError;

    fn try_from(value: proto::DevicePolicy) -> Result<Self> {
        Ok(Self {
            device: value
                .device
                .ok_or_else(|| BackupError::Contract("missing device policy device".to_owned()))?
                .try_into()?,
            scopes: value
                .scopes
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<Vec<_>>>()?,
            idle_policy: value
                .idle_policy
                .ok_or_else(|| BackupError::Contract("missing idle policy".to_owned()))?
                .into(),
            updated_at: datetime_from_timestamp(value.updated_at, "device_policy.updated_at")?,
        })
    }
}

impl From<ChunkDescriptor> for proto::ChunkDescriptor {
    fn from(value: ChunkDescriptor) -> Self {
        Self {
            chunk_id: value.chunk_id,
            offset: value.offset,
            length: value.length,
            digest: value.digest,
            nonce: value.nonce,
            compression: proto::CompressionKind::from(value.compression) as i32,
        }
    }
}

impl TryFrom<proto::ChunkDescriptor> for ChunkDescriptor {
    type Error = BackupError;

    fn try_from(value: proto::ChunkDescriptor) -> Result<Self> {
        Ok(Self {
            chunk_id: value.chunk_id,
            offset: value.offset,
            length: value.length,
            digest: value.digest,
            nonce: value.nonce,
            compression: value.compression.try_into()?,
        })
    }
}

impl From<FileEntry> for proto::FileEntry {
    fn from(value: FileEntry) -> Self {
        Self {
            relative_path: value.relative_path.into_string(),
            original_size: value.original_size,
            chunk_ids: value.chunk_ids,
        }
    }
}

impl TryFrom<proto::FileEntry> for FileEntry {
    type Error = BackupError;

    fn try_from(value: proto::FileEntry) -> Result<Self> {
        Ok(Self {
            relative_path: Utf8PathBuf::from(value.relative_path),
            original_size: value.original_size,
            chunk_ids: value.chunk_ids,
        })
    }
}

impl From<SnapshotManifest> for proto::SnapshotManifest {
    fn from(value: SnapshotManifest) -> Self {
        Self {
            snapshot_id: value.snapshot_id,
            repository_id: value.repository_id,
            device: Some(value.device.into()),
            scopes: value.scopes.into_iter().map(Into::into).collect(),
            files: value.files.into_iter().map(Into::into).collect(),
            chunks: value.chunks.into_iter().map(Into::into).collect(),
            total_bytes: value.total_bytes,
            created_at: Some(timestamp_from_datetime(value.created_at)),
            manifest_version: value.manifest_version,
            signature: bytes_or_empty(&value.signature),
        }
    }
}

impl TryFrom<proto::SnapshotManifest> for SnapshotManifest {
    type Error = BackupError;

    fn try_from(value: proto::SnapshotManifest) -> Result<Self> {
        Ok(Self {
            snapshot_id: value.snapshot_id,
            repository_id: value.repository_id,
            device: value
                .device
                .ok_or_else(|| BackupError::Contract("missing snapshot device".to_owned()))?
                .try_into()?,
            scopes: value
                .scopes
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<Vec<_>>>()?,
            files: value
                .files
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<Vec<_>>>()?,
            chunks: value
                .chunks
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<Vec<_>>>()?,
            total_bytes: value.total_bytes,
            created_at: datetime_from_timestamp(value.created_at, "snapshot.created_at")?,
            manifest_version: value.manifest_version,
            signature: optional_bytes(value.signature),
        })
    }
}

impl From<BackupSession> for proto::BackupSession {
    fn from(value: BackupSession) -> Self {
        Self {
            session_id: value.session_id,
            device: Some(value.device.into()),
            scopes: value.scopes.into_iter().map(Into::into).collect(),
            state: proto::BackupSessionState::from(value.state) as i32,
            effective_idle_policy: Some(value.effective_idle_policy.into()),
            created_at: Some(timestamp_from_datetime(value.created_at)),
            updated_at: Some(timestamp_from_datetime(value.updated_at)),
        }
    }
}

impl TryFrom<proto::BackupSession> for BackupSession {
    type Error = BackupError;

    fn try_from(value: proto::BackupSession) -> Result<Self> {
        Ok(Self {
            session_id: value.session_id,
            device: value
                .device
                .ok_or_else(|| BackupError::Contract("missing backup session device".to_owned()))?
                .try_into()?,
            scopes: value
                .scopes
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<Vec<_>>>()?,
            state: value.state.try_into()?,
            effective_idle_policy: value
                .effective_idle_policy
                .ok_or_else(|| {
                    BackupError::Contract("missing backup session idle policy".to_owned())
                })?
                .into(),
            created_at: datetime_from_timestamp(value.created_at, "backup_session.created_at")?,
            updated_at: datetime_from_timestamp(value.updated_at, "backup_session.updated_at")?,
        })
    }
}

impl From<RestoreJob> for proto::RestoreJob {
    fn from(value: RestoreJob) -> Self {
        Self {
            restore_job_id: value.restore_job_id,
            snapshot_id: value.snapshot_id,
            target_path: value.target_path.into_string(),
            selected_paths: value
                .selected_paths
                .into_iter()
                .map(Utf8PathBuf::into_string)
                .collect(),
            status: proto::RestoreJobStatus::from(value.status) as i32,
            created_at: Some(timestamp_from_datetime(value.created_at)),
            updated_at: Some(timestamp_from_datetime(value.updated_at)),
            completed_at: value.completed_at.map(timestamp_from_datetime),
            error_message: value.error_message.unwrap_or_default(),
        }
    }
}

impl TryFrom<proto::RestoreJob> for RestoreJob {
    type Error = BackupError;

    fn try_from(value: proto::RestoreJob) -> Result<Self> {
        Ok(Self {
            restore_job_id: value.restore_job_id,
            snapshot_id: value.snapshot_id,
            target_path: Utf8PathBuf::from(value.target_path),
            selected_paths: value
                .selected_paths
                .into_iter()
                .map(Utf8PathBuf::from)
                .collect(),
            status: value.status.try_into()?,
            created_at: datetime_from_timestamp(value.created_at, "restore_job.created_at")?,
            updated_at: datetime_from_timestamp(value.updated_at, "restore_job.updated_at")?,
            completed_at: value
                .completed_at
                .map(|timestamp| {
                    datetime_from_timestamp(Some(timestamp), "restore_job.completed_at")
                })
                .transpose()?,
            error_message: empty_string_as_none(value.error_message),
        })
    }
}

impl From<RemoteEndpointRecord> for proto::RemoteEndpointRecord {
    fn from(value: RemoteEndpointRecord) -> Self {
        Self {
            device_id: value.device_id,
            public_uri: none_as_empty_string(&value.public_uri),
            local_uri: none_as_empty_string(&value.local_uri),
            transport: value.transport,
            signature: bytes_or_empty(&value.signature),
            updated_at: Some(timestamp_from_datetime(value.updated_at)),
        }
    }
}

impl TryFrom<proto::RemoteEndpointRecord> for RemoteEndpointRecord {
    type Error = BackupError;

    fn try_from(value: proto::RemoteEndpointRecord) -> Result<Self> {
        Ok(Self {
            device_id: value.device_id,
            public_uri: empty_string_as_none(value.public_uri),
            local_uri: empty_string_as_none(value.local_uri),
            transport: value.transport,
            signature: optional_bytes(value.signature),
            updated_at: datetime_from_timestamp(value.updated_at, "endpoint.updated_at")?,
        })
    }
}

impl From<PairingRecord> for proto::PairingRecord {
    fn from(value: PairingRecord) -> Self {
        Self {
            pairing_id: value.pairing_id,
            device: Some(value.device.into()),
            bootstrap_code: value.bootstrap_code,
            status: value.status,
            created_at: Some(timestamp_from_datetime(value.created_at)),
            updated_at: Some(timestamp_from_datetime(value.updated_at)),
        }
    }
}

impl TryFrom<proto::PairingRecord> for PairingRecord {
    type Error = BackupError;

    fn try_from(value: proto::PairingRecord) -> Result<Self> {
        Ok(Self {
            pairing_id: value.pairing_id,
            device: value
                .device
                .ok_or_else(|| BackupError::Contract("missing pairing device".to_owned()))?
                .try_into()?,
            bootstrap_code: value.bootstrap_code,
            status: value.status,
            created_at: datetime_from_timestamp(value.created_at, "pairing.created_at")?,
            updated_at: datetime_from_timestamp(value.updated_at, "pairing.updated_at")?,
        })
    }
}

impl From<RepositorySummary> for proto::RepositorySummary {
    fn from(value: RepositorySummary) -> Self {
        Self {
            repository_id: value.repository_id,
            repository_root: value.repository_root.into_string(),
            volume_guid: value.volume_guid,
            drive_label: none_as_empty_string(&value.drive_label),
            max_repository_bytes: value.max_repository_bytes.unwrap_or_default(),
            created_at: Some(timestamp_from_datetime(value.created_at)),
            device_count: value.device_count,
            snapshot_count: value.snapshot_count,
        }
    }
}

impl TryFrom<proto::RepositorySummary> for RepositorySummary {
    type Error = BackupError;

    fn try_from(value: proto::RepositorySummary) -> Result<Self> {
        Ok(Self {
            repository_id: value.repository_id,
            repository_root: Utf8PathBuf::from(value.repository_root),
            volume_guid: value.volume_guid,
            drive_label: empty_string_as_none(value.drive_label),
            max_repository_bytes: if value.max_repository_bytes == 0 {
                None
            } else {
                Some(value.max_repository_bytes)
            },
            telemetry_opt_in: false,
            created_at: datetime_from_timestamp(value.created_at, "repository.created_at")?,
            device_count: value.device_count,
            snapshot_count: value.snapshot_count,
        })
    }
}

impl From<RepositoryHealthReport> for proto::RepositoryHealthReport {
    fn from(value: RepositoryHealthReport) -> Self {
        Self {
            status: proto::RepositoryHealthState::from(value.status) as i32,
            logical_bytes: value.logical_bytes,
            physical_bytes: value.physical_bytes,
            dedupe_saved_bytes: value.dedupe_saved_bytes,
            device_count: value.device_count,
            snapshot_count: value.snapshot_count,
            chunk_count: value.chunk_count,
            missing_payload_chunks: value.missing_payload_chunks,
            corrupt_chunks: value.corrupt_chunks,
            orphan_chunk_files: value.orphan_chunk_files,
            quota_percent_used: value.quota_percent_used,
            last_integrity_scan_at: value.last_integrity_scan_at.map(timestamp_from_datetime),
        }
    }
}

impl TryFrom<proto::RepositoryHealthReport> for RepositoryHealthReport {
    type Error = BackupError;

    fn try_from(value: proto::RepositoryHealthReport) -> Result<Self> {
        Ok(Self {
            status: value.status.try_into()?,
            logical_bytes: value.logical_bytes,
            physical_bytes: value.physical_bytes,
            dedupe_saved_bytes: value.dedupe_saved_bytes,
            device_count: value.device_count,
            snapshot_count: value.snapshot_count,
            chunk_count: value.chunk_count,
            missing_payload_chunks: value.missing_payload_chunks,
            corrupt_chunks: value.corrupt_chunks,
            orphan_chunk_files: value.orphan_chunk_files,
            quota_percent_used: value.quota_percent_used,
            last_integrity_scan_at: value
                .last_integrity_scan_at
                .map(|timestamp| {
                    datetime_from_timestamp(Some(timestamp), "health.last_integrity_scan_at")
                })
                .transpose()?,
        })
    }
}

impl From<IntegrityFinding> for proto::IntegrityFinding {
    fn from(value: IntegrityFinding) -> Self {
        Self {
            kind: proto::IntegrityFindingKind::from(value.kind) as i32,
            chunk_id: value.chunk_id.unwrap_or_default(),
            snapshot_id: value.snapshot_id.unwrap_or_default(),
            path: value.path.map(Utf8PathBuf::into_string).unwrap_or_default(),
            details: value.details,
        }
    }
}

impl TryFrom<proto::IntegrityFinding> for IntegrityFinding {
    type Error = BackupError;

    fn try_from(value: proto::IntegrityFinding) -> Result<Self> {
        Ok(Self {
            kind: value.kind.try_into()?,
            chunk_id: empty_string_as_none(value.chunk_id),
            snapshot_id: empty_string_as_none(value.snapshot_id),
            path: empty_string_as_none(value.path).map(Utf8PathBuf::from),
            details: value.details,
        })
    }
}

impl From<IntegrityScanReport> for proto::IntegrityScanReport {
    fn from(value: IntegrityScanReport) -> Self {
        Self {
            mode: proto::IntegrityScanMode::from(value.mode) as i32,
            started_at: Some(timestamp_from_datetime(value.started_at)),
            completed_at: Some(timestamp_from_datetime(value.completed_at)),
            checked_chunk_count: value.checked_chunk_count,
            orphan_chunk_files: value.orphan_chunk_files,
            findings: value.findings.into_iter().map(Into::into).collect(),
            health: Some(value.health.into()),
        }
    }
}

impl TryFrom<proto::IntegrityScanReport> for IntegrityScanReport {
    type Error = BackupError;

    fn try_from(value: proto::IntegrityScanReport) -> Result<Self> {
        Ok(Self {
            mode: value.mode.try_into()?,
            started_at: datetime_from_timestamp(value.started_at, "integrity.started_at")?,
            completed_at: datetime_from_timestamp(value.completed_at, "integrity.completed_at")?,
            checked_chunk_count: value.checked_chunk_count,
            orphan_chunk_files: value.orphan_chunk_files,
            findings: value
                .findings
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<Vec<_>>>()?,
            health: value
                .health
                .ok_or_else(|| BackupError::Contract("missing integrity health report".to_owned()))?
                .try_into()?,
        })
    }
}

impl From<RetentionPolicy> for proto::RetentionPolicy {
    fn from(value: RetentionPolicy) -> Self {
        Self {
            max_snapshots: value.max_snapshots.unwrap_or_default(),
            keep_daily: value.keep_daily.unwrap_or_default(),
            keep_weekly: value.keep_weekly.unwrap_or_default(),
            keep_monthly: value.keep_monthly.unwrap_or_default(),
            min_snapshot_age_hours: value.min_snapshot_age_hours.unwrap_or_default(),
            max_repository_bytes: value.max_repository_bytes.unwrap_or_default(),
            respect_pinned: value.respect_pinned,
        }
    }
}

impl From<proto::RetentionPolicy> for RetentionPolicy {
    fn from(value: proto::RetentionPolicy) -> Self {
        Self {
            max_snapshots: (value.max_snapshots != 0).then_some(value.max_snapshots),
            keep_daily: (value.keep_daily != 0).then_some(value.keep_daily),
            keep_weekly: (value.keep_weekly != 0).then_some(value.keep_weekly),
            keep_monthly: (value.keep_monthly != 0).then_some(value.keep_monthly),
            min_snapshot_age_hours: (value.min_snapshot_age_hours != 0)
                .then_some(value.min_snapshot_age_hours),
            max_repository_bytes: (value.max_repository_bytes != 0)
                .then_some(value.max_repository_bytes),
            respect_pinned: value.respect_pinned,
        }
    }
}

impl From<RetentionOutcome> for proto::RetentionOutcome {
    fn from(value: RetentionOutcome) -> Self {
        Self {
            deleted_snapshot_ids: value.deleted_snapshot_ids,
            deleted_chunk_ids: value.deleted_chunk_ids,
            reclaimed_bytes: value.reclaimed_bytes,
            health: Some(value.health.into()),
        }
    }
}

impl TryFrom<proto::RetentionOutcome> for RetentionOutcome {
    type Error = BackupError;

    fn try_from(value: proto::RetentionOutcome) -> Result<Self> {
        Ok(Self {
            deleted_snapshot_ids: value.deleted_snapshot_ids,
            deleted_chunk_ids: value.deleted_chunk_ids,
            reclaimed_bytes: value.reclaimed_bytes,
            health: value
                .health
                .ok_or_else(|| BackupError::Contract("missing retention health report".to_owned()))?
                .try_into()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use backup_protocol::backupdevice::v1 as proto;
    use camino::Utf8PathBuf;
    use time::macros::datetime;

    use super::*;

    #[test]
    fn snapshot_manifest_round_trips_between_domain_and_proto() {
        let manifest = SnapshotManifest {
            snapshot_id: "snap-1".to_owned(),
            repository_id: "repo-1".to_owned(),
            device: DeviceIdentity {
                device_id: "device-1".to_owned(),
                display_name: "Pixel".to_owned(),
                device_slug: "pixel-9".to_owned(),
                platform: "android".to_owned(),
                certificate_fingerprint: Some(vec![1, 2, 3]),
            },
            scopes: vec![BackupScope {
                kind: BackupScopeKind::AllSharedStorage,
                include_patterns: vec!["**/*".to_owned()],
                exclude_patterns: vec!["tmp/**".to_owned()],
            }],
            files: vec![FileEntry {
                relative_path: Utf8PathBuf::from("DCIM/photo.jpg"),
                original_size: 2048,
                chunk_ids: vec!["chunk-a".to_owned()],
            }],
            chunks: vec![ChunkDescriptor {
                chunk_id: "chunk-a".to_owned(),
                offset: 0,
                length: 2048,
                digest: vec![9, 8, 7],
                nonce: vec![1, 1, 1],
                compression: CompressionKind::Zstd,
            }],
            total_bytes: 2048,
            created_at: datetime!(2026-01-02 03:04:05 UTC),
            manifest_version: 1,
            signature: Some(vec![4, 5, 6]),
        };

        let proto_manifest: proto::SnapshotManifest = manifest.clone().into();
        let restored = SnapshotManifest::try_from(proto_manifest).unwrap();

        assert_eq!(restored, manifest);
    }

    #[test]
    fn repository_config_round_trips_without_optional_drift() {
        let config = RepositoryConfig {
            volume_guid: "{volume-guid}".to_owned(),
            drive_label: Some("Backup".to_owned()),
            repository_root: Utf8PathBuf::from("D:/backup"),
            max_repository_bytes: Some(42),
            telemetry_opt_in: true,
        };

        let restored =
            RepositoryConfig::try_from(proto::RepositoryConfig::from(config.clone())).unwrap();
        assert_eq!(restored, config);
    }

    #[test]
    fn rejects_unspecified_scope_kind() {
        let scope = proto::BackupScope {
            kind: proto::BackupScopeKind::Unspecified as i32,
            include_patterns: Vec::new(),
            exclude_patterns: Vec::new(),
        };

        let error = BackupScope::try_from(scope).unwrap_err();
        assert!(matches!(error, BackupError::Contract(_)));
    }
}
