use camino::Utf8PathBuf;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceIdentity {
    pub device_id: String,
    pub display_name: String,
    pub device_slug: String,
    pub platform: String,
    pub certificate_fingerprint: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum BackupScopeKind {
    Photos,
    Videos,
    Audio,
    Documents,
    Downloads,
    CustomFolders,
    AllSharedStorage,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupScope {
    pub kind: BackupScopeKind,
    pub include_patterns: Vec<String>,
    pub exclude_patterns: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IdlePolicy {
    pub enabled: bool,
    pub cpu_percent_threshold: u32,
    pub gpu_percent_threshold: u32,
    pub memory_percent_threshold: u32,
    pub drive_percent_threshold: u32,
    pub start_after_idle_seconds: u32,
    pub stop_after_busy_seconds: u32,
    pub require_unmetered_network: bool,
    pub enhanced_usage_access: bool,
    pub requires_charging: bool,
    pub requires_device_idle: bool,
    pub min_battery_percent: u32,
}

impl Default for IdlePolicy {
    fn default() -> Self {
        Self {
            enabled: true,
            cpu_percent_threshold: 50,
            gpu_percent_threshold: 50,
            memory_percent_threshold: 50,
            drive_percent_threshold: 50,
            start_after_idle_seconds: 300,
            stop_after_busy_seconds: 120,
            require_unmetered_network: true,
            enhanced_usage_access: false,
            requires_charging: false,
            requires_device_idle: false,
            min_battery_percent: 30,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RepositoryConfig {
    pub volume_guid: String,
    pub drive_label: Option<String>,
    pub repository_root: Utf8PathBuf,
    pub max_repository_bytes: Option<u64>,
    pub telemetry_opt_in: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DevicePolicy {
    pub device: DeviceIdentity,
    pub scopes: Vec<BackupScope>,
    pub idle_policy: IdlePolicy,
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum CompressionKind {
    None,
    Zstd,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ChunkStatus {
    Ready,
    MissingPayload,
    Corrupt,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChunkDescriptor {
    pub chunk_id: String,
    pub offset: u64,
    pub length: u64,
    pub digest: Vec<u8>,
    pub nonce: Vec<u8>,
    pub compression: CompressionKind,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StoredChunkRecord {
    pub chunk_id: String,
    pub digest: Vec<u8>,
    pub plaintext_bytes: u64,
    pub stored_bytes: Option<u64>,
    pub storage_relpath: Option<Utf8PathBuf>,
    pub nonce: Option<Vec<u8>>,
    pub compression: CompressionKind,
    pub ref_count: u64,
    pub status: ChunkStatus,
    pub created_at: OffsetDateTime,
    pub verified_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileEntry {
    pub relative_path: Utf8PathBuf,
    pub original_size: u64,
    pub chunk_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SnapshotManifest {
    pub snapshot_id: String,
    pub repository_id: String,
    pub device: DeviceIdentity,
    pub scopes: Vec<BackupScope>,
    pub files: Vec<FileEntry>,
    pub chunks: Vec<ChunkDescriptor>,
    pub total_bytes: u64,
    pub created_at: OffsetDateTime,
    pub manifest_version: u32,
    pub signature: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum BackupSessionState {
    Open,
    Committed,
    Canceled,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupSession {
    pub session_id: String,
    pub device: DeviceIdentity,
    pub scopes: Vec<BackupScope>,
    pub state: BackupSessionState,
    pub effective_idle_policy: IdlePolicy,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum RestoreJobStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Canceled,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RestoreJob {
    pub restore_job_id: String,
    pub snapshot_id: String,
    pub target_path: Utf8PathBuf,
    pub selected_paths: Vec<Utf8PathBuf>,
    pub status: RestoreJobStatus,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub completed_at: Option<OffsetDateTime>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RemoteEndpointRecord {
    pub device_id: String,
    pub public_uri: Option<String>,
    pub local_uri: Option<String>,
    pub transport: String,
    pub signature: Option<Vec<u8>>,
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PairingRecord {
    pub pairing_id: String,
    pub device: DeviceIdentity,
    pub bootstrap_code: String,
    pub status: String,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum RepositoryHealthState {
    Healthy,
    Degraded,
    Unhealthy,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RepositorySummary {
    pub repository_id: String,
    pub repository_root: Utf8PathBuf,
    pub volume_guid: String,
    pub drive_label: Option<String>,
    pub max_repository_bytes: Option<u64>,
    pub telemetry_opt_in: bool,
    pub created_at: OffsetDateTime,
    pub device_count: u32,
    pub snapshot_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RepositorySystemState {
    pub repository_id: String,
    pub created_at: OffsetDateTime,
    pub config: RepositoryConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RepositoryHealthReport {
    pub status: RepositoryHealthState,
    pub logical_bytes: u64,
    pub physical_bytes: u64,
    pub dedupe_saved_bytes: u64,
    pub device_count: u32,
    pub snapshot_count: u32,
    pub chunk_count: u32,
    pub missing_payload_chunks: u32,
    pub corrupt_chunks: u32,
    pub orphan_chunk_files: u32,
    pub quota_percent_used: u32,
    pub last_integrity_scan_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum IntegrityScanMode {
    Quick,
    Full,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum IntegrityFindingKind {
    MissingPayload,
    OrphanChunkFile,
    RefCountMismatch,
    ManifestExportMissing,
    MetadataMismatch,
    DecryptFailed,
    DecompressionFailed,
    DigestMismatch,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IntegrityFinding {
    pub kind: IntegrityFindingKind,
    pub chunk_id: Option<String>,
    pub snapshot_id: Option<String>,
    pub path: Option<Utf8PathBuf>,
    pub details: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IntegrityScanReport {
    pub mode: IntegrityScanMode,
    pub started_at: OffsetDateTime,
    pub completed_at: OffsetDateTime,
    pub checked_chunk_count: u32,
    pub orphan_chunk_files: u32,
    pub findings: Vec<IntegrityFinding>,
    pub health: RepositoryHealthReport,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RetentionPolicy {
    pub max_snapshots: Option<u32>,
    pub keep_daily: Option<u32>,
    pub keep_weekly: Option<u32>,
    pub keep_monthly: Option<u32>,
    pub min_snapshot_age_hours: Option<u32>,
    pub max_repository_bytes: Option<u64>,
    pub respect_pinned: bool,
}

impl Default for RetentionPolicy {
    fn default() -> Self {
        Self {
            max_snapshots: None,
            keep_daily: None,
            keep_weekly: None,
            keep_monthly: None,
            min_snapshot_age_hours: None,
            max_repository_bytes: None,
            respect_pinned: true,
        }
    }
}

impl RetentionPolicy {
    pub fn is_disabled(&self) -> bool {
        self.max_snapshots.is_none()
            && self.keep_daily.is_none()
            && self.keep_weekly.is_none()
            && self.keep_monthly.is_none()
            && self.min_snapshot_age_hours.is_none()
            && self.max_repository_bytes.is_none()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RetentionPlan {
    pub policy: RetentionPolicy,
    pub retained_snapshot_ids: Vec<String>,
    pub pruned_snapshot_ids: Vec<String>,
    pub estimated_reclaimed_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RetentionOutcome {
    pub deleted_snapshot_ids: Vec<String>,
    pub deleted_chunk_ids: Vec<String>,
    pub reclaimed_bytes: u64,
    pub health: RepositoryHealthReport,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct IdleMetrics {
    pub cpu_percent: f32,
    pub gpu_percent: f32,
    pub memory_percent: f32,
    pub drive_percent: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum IdleDecision {
    StartEligible,
    StayPaused,
    PauseRequired,
}
