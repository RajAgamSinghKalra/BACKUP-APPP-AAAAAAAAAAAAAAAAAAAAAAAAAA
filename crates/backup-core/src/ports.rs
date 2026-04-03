use crate::types::{
    BackupScope, ChunkDescriptor, DeviceIdentity, IdlePolicy, IntegrityScanMode,
    IntegrityScanReport, RemoteEndpointRecord, RepositoryConfig, RepositoryHealthReport,
    RestoreJob, RetentionOutcome, RetentionPolicy, SnapshotManifest,
};
use async_trait::async_trait;

#[async_trait]
pub trait PairingService: Send + Sync {
    async fn start_pairing(
        &self,
        device: DeviceIdentity,
        bootstrap_code: String,
    ) -> crate::Result<String>;
}

#[async_trait]
pub trait BackupSessionService: Send + Sync {
    async fn start_backup_session(
        &self,
        device: DeviceIdentity,
        scopes: Vec<BackupScope>,
    ) -> crate::Result<(String, IdlePolicy)>;
    async fn commit_snapshot(
        &self,
        session_id: &str,
        manifest: SnapshotManifest,
    ) -> crate::Result<String>;
}

#[async_trait]
pub trait ChunkTransferService: Send + Sync {
    async fn upload_chunk(
        &self,
        session_id: &str,
        descriptor: ChunkDescriptor,
        payload: Vec<u8>,
    ) -> crate::Result<()>;
}

#[async_trait]
pub trait RestoreService: Send + Sync {
    async fn list_snapshots(&self, device_id: &str) -> crate::Result<Vec<SnapshotManifest>>;
    async fn start_restore(&self, job: RestoreJob) -> crate::Result<String>;
}

#[async_trait]
pub trait RepositoryAdminService: Send + Sync {
    async fn bootstrap_repository(&self, config: RepositoryConfig) -> crate::Result<String>;
    async fn repository_health(&self) -> crate::Result<RepositoryHealthReport>;
    async fn run_integrity_scan(
        &self,
        mode: IntegrityScanMode,
        master_key: [u8; 32],
    ) -> crate::Result<IntegrityScanReport>;
    async fn prune_snapshots(&self, policy: RetentionPolicy) -> crate::Result<RetentionOutcome>;
}

#[async_trait]
pub trait EndpointRegistry: Send + Sync {
    async fn publish_endpoint(&self, endpoint: RemoteEndpointRecord) -> crate::Result<()>;
}
