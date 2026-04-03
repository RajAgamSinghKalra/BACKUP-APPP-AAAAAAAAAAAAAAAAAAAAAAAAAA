use backup_core::{
    BackupError, RepositoryConfig,
    repository::Repository,
    types::{
        ChunkDescriptor, DeviceIdentity, DevicePolicy, IdlePolicy, IntegrityScanMode,
        RemoteEndpointRecord, RestoreJob, RetentionPolicy, SnapshotManifest,
    },
};
use backup_protocol::backupdevice::v1 as proto;

use crate::config::ServiceConfig;

#[derive(Clone)]
pub struct ServiceApplication {
    config: ServiceConfig,
}

// Phase 2 locks the full proto-backed service surface before every route is
// wired into the runtime transport layer. Clippy sees the staged methods as
// dead code in the binary target even though tests and later phases consume them.
#[allow(dead_code)]
impl ServiceApplication {
    pub fn new(config: ServiceConfig) -> Self {
        Self { config }
    }

    pub fn bootstrap_repository(
        &self,
        request: proto::BootstrapRepositoryRequest,
    ) -> backup_core::Result<proto::BootstrapRepositoryResponse> {
        let config = request
            .config
            .map(TryInto::try_into)
            .transpose()?
            .unwrap_or_else(|| self.default_repository_config());
        let repository = Repository::bootstrap(config)?;
        Ok(proto::BootstrapRepositoryResponse {
            repository: Some(repository.summary()?.into()),
        })
    }

    pub fn get_repository_summary(
        &self,
        _request: proto::GetRepositorySummaryRequest,
    ) -> backup_core::Result<proto::GetRepositorySummaryResponse> {
        let repository = self.repository()?;
        Ok(proto::GetRepositorySummaryResponse {
            repository: Some(repository.summary()?.into()),
        })
    }

    pub fn list_devices(
        &self,
        _request: proto::ListDevicesRequest,
    ) -> backup_core::Result<proto::ListDevicesResponse> {
        let repository = self.repository()?;
        Ok(proto::ListDevicesResponse {
            devices: repository
                .list_devices()?
                .into_iter()
                .map(Into::into)
                .collect(),
        })
    }

    pub fn get_device(
        &self,
        request: proto::GetDeviceRequest,
    ) -> backup_core::Result<proto::GetDeviceResponse> {
        let repository = self.repository()?;
        let device = repository
            .get_device(&request.device_id)?
            .map(proto::DeviceIdentity::from);
        let policy = repository
            .get_device_policy(&request.device_id)?
            .map(proto::DevicePolicy::from);
        Ok(proto::GetDeviceResponse { device, policy })
    }

    pub fn upsert_device_policy(
        &self,
        request: proto::UpsertDevicePolicyRequest,
    ) -> backup_core::Result<proto::UpsertDevicePolicyResponse> {
        let repository = self.repository()?;
        let policy: DevicePolicy = request
            .policy
            .ok_or_else(|| BackupError::InvalidContract("missing device policy".to_owned()))?
            .try_into()?;
        Ok(proto::UpsertDevicePolicyResponse {
            policy: Some(repository.upsert_device_policy(&policy)?.into()),
        })
    }

    pub fn start_backup_session(
        &self,
        request: proto::StartBackupSessionRequest,
    ) -> backup_core::Result<proto::StartBackupSessionResponse> {
        let repository = self.repository()?;
        let device: DeviceIdentity = request
            .device
            .ok_or_else(|| {
                BackupError::InvalidContract("missing backup session device".to_owned())
            })?
            .try_into()?;
        let scopes = request
            .scopes
            .into_iter()
            .map(TryInto::try_into)
            .collect::<backup_core::Result<Vec<_>>>()?;
        let proposed_idle_policy = request.proposed_idle_policy.map(IdlePolicy::from);
        Ok(proto::StartBackupSessionResponse {
            session: Some(
                repository
                    .start_backup_session(&device, scopes, proposed_idle_policy)?
                    .into(),
            ),
        })
    }

    pub fn get_backup_session(
        &self,
        request: proto::GetBackupSessionRequest,
    ) -> backup_core::Result<proto::GetBackupSessionResponse> {
        let repository = self.repository()?;
        Ok(proto::GetBackupSessionResponse {
            session: repository
                .get_backup_session(&request.session_id)?
                .map(proto::BackupSession::from),
        })
    }

    pub fn cancel_backup_session(
        &self,
        request: proto::CancelBackupSessionRequest,
    ) -> backup_core::Result<proto::CancelBackupSessionResponse> {
        let repository = self.repository()?;
        Ok(proto::CancelBackupSessionResponse {
            session: Some(
                repository
                    .cancel_backup_session(&request.session_id)?
                    .into(),
            ),
        })
    }

    pub fn commit_snapshot(
        &self,
        request: proto::CommitSnapshotRequest,
    ) -> backup_core::Result<proto::CommitSnapshotResponse> {
        let repository = self.repository()?;
        let manifest: SnapshotManifest = request
            .manifest
            .ok_or_else(|| BackupError::InvalidContract("missing snapshot manifest".to_owned()))?
            .try_into()?;
        Ok(proto::CommitSnapshotResponse {
            snapshot: Some(
                repository
                    .commit_snapshot_metadata_only(&request.session_id, &manifest)?
                    .into(),
            ),
        })
    }

    pub fn get_repository_health(
        &self,
        _request: proto::GetRepositoryHealthRequest,
    ) -> backup_core::Result<proto::GetRepositoryHealthResponse> {
        let repository = self.repository()?;
        Ok(proto::GetRepositoryHealthResponse {
            report: Some(proto::RepositoryHealthReport::from(
                repository.repository_health()?,
            )),
        })
    }

    pub fn run_integrity_scan(
        &self,
        request: proto::RunIntegrityScanRequest,
    ) -> backup_core::Result<proto::RunIntegrityScanResponse> {
        let repository = self.repository()?;
        let mode: IntegrityScanMode = request.mode.try_into()?;
        let master_key = bytes_to_master_key(&request.master_key)?;
        Ok(proto::RunIntegrityScanResponse {
            report: Some(repository.scan_integrity(mode, &master_key)?.into()),
        })
    }

    pub fn prune_snapshots(
        &self,
        request: proto::PruneSnapshotsRequest,
    ) -> backup_core::Result<proto::PruneSnapshotsResponse> {
        let repository = self.repository()?;
        let policy = request
            .policy
            .map(RetentionPolicy::from)
            .unwrap_or_default();
        Ok(proto::PruneSnapshotsResponse {
            outcome: Some(repository.apply_retention(policy)?.into()),
        })
    }

    pub fn list_snapshots(
        &self,
        request: proto::ListSnapshotsRequest,
    ) -> backup_core::Result<proto::ListSnapshotsResponse> {
        let repository = self.repository()?;
        Ok(proto::ListSnapshotsResponse {
            snapshots: repository
                .list_snapshots(&request.device_id)?
                .into_iter()
                .map(Into::into)
                .collect(),
        })
    }

    pub fn get_snapshot(
        &self,
        request: proto::GetSnapshotRequest,
    ) -> backup_core::Result<proto::GetSnapshotResponse> {
        let repository = self.repository()?;
        Ok(proto::GetSnapshotResponse {
            snapshot: repository
                .get_snapshot(&request.snapshot_id)?
                .map(proto::SnapshotManifest::from),
        })
    }

    pub fn start_restore(
        &self,
        request: proto::StartRestoreRequest,
    ) -> backup_core::Result<proto::StartRestoreResponse> {
        let repository = self.repository()?;
        let job: RestoreJob = request
            .job
            .ok_or_else(|| BackupError::InvalidContract("missing restore job".to_owned()))?
            .try_into()?;
        Ok(proto::StartRestoreResponse {
            job: Some(repository.start_restore_job(&job)?.into()),
        })
    }

    pub fn get_restore_job(
        &self,
        request: proto::GetRestoreJobRequest,
    ) -> backup_core::Result<proto::GetRestoreJobResponse> {
        let repository = self.repository()?;
        Ok(proto::GetRestoreJobResponse {
            job: repository
                .get_restore_job(&request.restore_job_id)?
                .map(proto::RestoreJob::from),
        })
    }

    pub fn publish_endpoint(
        &self,
        request: proto::PublishEndpointRequest,
    ) -> backup_core::Result<proto::PublishEndpointResponse> {
        let repository = self.repository()?;
        let endpoint: RemoteEndpointRecord = request
            .endpoint
            .ok_or_else(|| BackupError::InvalidContract("missing endpoint".to_owned()))?
            .try_into()?;
        Ok(proto::PublishEndpointResponse {
            endpoint: Some(repository.publish_endpoint(&endpoint)?.into()),
        })
    }

    pub fn get_endpoint(
        &self,
        request: proto::GetEndpointRequest,
    ) -> backup_core::Result<proto::GetEndpointResponse> {
        let repository = self.repository()?;
        Ok(proto::GetEndpointResponse {
            endpoint: repository
                .get_endpoint(&request.device_id)?
                .map(proto::RemoteEndpointRecord::from),
        })
    }

    pub fn start_pairing(
        &self,
        request: proto::StartPairingRequest,
    ) -> backup_core::Result<proto::StartPairingResponse> {
        let repository = self.repository()?;
        let device: DeviceIdentity = request
            .device
            .ok_or_else(|| BackupError::InvalidContract("missing pairing device".to_owned()))?
            .try_into()?;
        Ok(proto::StartPairingResponse {
            pairing: Some(
                repository
                    .start_pairing(&device, &request.bootstrap_code)?
                    .into(),
            ),
        })
    }

    pub fn complete_pairing(
        &self,
        request: proto::CompletePairingRequest,
    ) -> backup_core::Result<proto::CompletePairingResponse> {
        let repository = self.repository()?;
        Ok(proto::CompletePairingResponse {
            pairing: Some(
                repository
                    .complete_pairing(&request.pairing_id, &request.certificate_fingerprint)?
                    .into(),
            ),
        })
    }

    pub fn revoke_pairing(
        &self,
        request: proto::RevokePairingRequest,
    ) -> backup_core::Result<proto::RevokePairingResponse> {
        let repository = self.repository()?;
        Ok(proto::RevokePairingResponse {
            pairing: Some(repository.revoke_pairing(&request.pairing_id)?.into()),
        })
    }

    pub fn get_chunk_presence(
        &self,
        request: proto::GetChunkPresenceRequest,
    ) -> backup_core::Result<proto::GetChunkPresenceResponse> {
        let repository = self.repository()?;
        Ok(proto::GetChunkPresenceResponse {
            present_chunk_ids: repository.get_present_chunk_ids(&request.chunk_ids)?,
        })
    }

    pub fn upload_chunk_metadata(
        &self,
        request: proto::UploadChunkMetadataRequest,
    ) -> backup_core::Result<proto::UploadChunkMetadataResponse> {
        let repository = self.repository()?;
        let chunk: ChunkDescriptor = request
            .chunk
            .ok_or_else(|| BackupError::InvalidContract("missing chunk metadata".to_owned()))?
            .try_into()?;
        Ok(proto::UploadChunkMetadataResponse {
            accepted: true,
            chunk: Some(
                repository
                    .upload_chunk_metadata(&request.session_id, &chunk)?
                    .into(),
            ),
        })
    }

    pub fn download_chunk_metadata(
        &self,
        request: proto::DownloadChunkMetadataRequest,
    ) -> backup_core::Result<proto::DownloadChunkMetadataResponse> {
        let repository = self.repository()?;
        Ok(proto::DownloadChunkMetadataResponse {
            chunk: repository
                .get_chunk_metadata(&request.chunk_id)?
                .map(proto::ChunkDescriptor::from),
        })
    }

    fn repository(&self) -> backup_core::Result<Repository> {
        Repository::load(self.config.repository_root.clone())
    }

    fn default_repository_config(&self) -> RepositoryConfig {
        RepositoryConfig {
            volume_guid: self.config.volume_guid.clone(),
            drive_label: self.config.drive_label.clone(),
            repository_root: self.config.repository_root.clone(),
            max_repository_bytes: None,
            telemetry_opt_in: false,
        }
    }
}

fn bytes_to_master_key(bytes: &[u8]) -> backup_core::Result<[u8; 32]> {
    bytes
        .try_into()
        .map_err(|_| BackupError::InvalidContract("master key must be exactly 32 bytes".to_owned()))
}

#[cfg(test)]
mod tests {
    use backup_core::{
        chunking::chunk_identity,
        repository::Repository,
        types::{ChunkDescriptor, CompressionKind},
    };
    use backup_protocol::backupdevice::v1 as proto;
    use camino::Utf8PathBuf;

    use super::ServiceApplication;
    use crate::config::ServiceConfig;

    fn test_config(name: &str) -> ServiceConfig {
        let root =
            Utf8PathBuf::from_path_buf(std::env::temp_dir().join(format!("backup-device-{name}")))
                .expect("temp path must be valid utf-8");
        if std::path::Path::new(root.as_str()).exists() {
            std::fs::remove_dir_all(root.as_str()).unwrap();
        }
        ServiceConfig {
            bind: "127.0.0.1:7811".to_owned(),
            repository_root: root,
            volume_guid: "{service-guid}".to_owned(),
            drive_label: Some("Service Drive".to_owned()),
        }
    }

    #[test]
    fn bootstraps_repository_and_round_trips_service_records() {
        let app = ServiceApplication::new(test_config("phase2-service-app"));
        let bootstrap = app
            .bootstrap_repository(proto::BootstrapRepositoryRequest { config: None })
            .unwrap();
        let repository = bootstrap.repository.unwrap();

        let device = proto::DeviceIdentity {
            device_id: "device-1".to_owned(),
            display_name: "Pixel".to_owned(),
            device_slug: "pixel-9".to_owned(),
            platform: "android".to_owned(),
            certificate_fingerprint: Vec::new(),
        };
        let policy = app
            .upsert_device_policy(proto::UpsertDevicePolicyRequest {
                policy: Some(proto::DevicePolicy {
                    device: Some(device.clone()),
                    scopes: vec![proto::BackupScope {
                        kind: proto::BackupScopeKind::Photos as i32,
                        include_patterns: Vec::new(),
                        exclude_patterns: Vec::new(),
                    }],
                    idle_policy: Some(proto::IdlePolicy {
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
                    }),
                    updated_at: Some(prost_types::Timestamp {
                        seconds: 1_704_165_845,
                        nanos: 0,
                    }),
                }),
            })
            .unwrap()
            .policy
            .unwrap();

        let session = app
            .start_backup_session(proto::StartBackupSessionRequest {
                device: Some(device.clone()),
                scopes: policy.scopes.clone(),
                proposed_idle_policy: policy.idle_policy,
            })
            .unwrap()
            .session
            .unwrap();

        let snapshot = app
            .commit_snapshot(proto::CommitSnapshotRequest {
                session_id: session.session_id.clone(),
                manifest: Some(proto::SnapshotManifest {
                    snapshot_id: "snap-1".to_owned(),
                    repository_id: repository.repository_id.clone(),
                    device: Some(device.clone()),
                    scopes: policy.scopes.clone(),
                    files: vec![proto::FileEntry {
                        relative_path: "DCIM/photo.jpg".to_owned(),
                        original_size: 128,
                        chunk_ids: vec!["chunk-1".to_owned()],
                    }],
                    chunks: vec![proto::ChunkDescriptor {
                        chunk_id: "chunk-1".to_owned(),
                        offset: 0,
                        length: 128,
                        digest: vec![1, 2, 3],
                        nonce: Vec::new(),
                        compression: proto::CompressionKind::Zstd as i32,
                    }],
                    total_bytes: 128,
                    created_at: Some(prost_types::Timestamp {
                        seconds: 1_704_165_845,
                        nanos: 0,
                    }),
                    manifest_version: 1,
                    signature: Vec::new(),
                }),
            })
            .unwrap()
            .snapshot
            .unwrap();

        let restore_job = app
            .start_restore(proto::StartRestoreRequest {
                job: Some(proto::RestoreJob {
                    restore_job_id: "restore-1".to_owned(),
                    snapshot_id: snapshot.snapshot_id.clone(),
                    target_path: "C:/Restores".to_owned(),
                    selected_paths: vec!["DCIM/photo.jpg".to_owned()],
                    status: proto::RestoreJobStatus::Pending as i32,
                    created_at: Some(prost_types::Timestamp {
                        seconds: 1_704_165_846,
                        nanos: 0,
                    }),
                    updated_at: Some(prost_types::Timestamp {
                        seconds: 1_704_165_846,
                        nanos: 0,
                    }),
                    completed_at: None,
                    error_message: String::new(),
                }),
            })
            .unwrap()
            .job
            .unwrap();

        let endpoint = app
            .publish_endpoint(proto::PublishEndpointRequest {
                endpoint: Some(proto::RemoteEndpointRecord {
                    device_id: device.device_id.clone(),
                    public_uri: "https://device.example".to_owned(),
                    local_uri: "https://192.168.1.5".to_owned(),
                    transport: "tls".to_owned(),
                    signature: vec![9],
                    updated_at: Some(prost_types::Timestamp {
                        seconds: 1_704_165_847,
                        nanos: 0,
                    }),
                }),
            })
            .unwrap()
            .endpoint
            .unwrap();

        assert_eq!(
            app.list_devices(proto::ListDevicesRequest {})
                .unwrap()
                .devices
                .len(),
            1
        );
        assert_eq!(
            app.get_backup_session(proto::GetBackupSessionRequest {
                session_id: session.session_id.clone()
            })
            .unwrap()
            .session
            .unwrap()
            .state,
            proto::BackupSessionState::Committed as i32
        );
        assert_eq!(
            app.get_restore_job(proto::GetRestoreJobRequest {
                restore_job_id: restore_job.restore_job_id.clone()
            })
            .unwrap()
            .job
            .unwrap()
            .restore_job_id,
            restore_job.restore_job_id
        );
        assert_eq!(
            app.get_endpoint(proto::GetEndpointRequest {
                device_id: device.device_id
            })
            .unwrap()
            .endpoint
            .unwrap()
            .transport,
            endpoint.transport
        );
    }

    #[test]
    fn repository_admin_methods_return_structured_engine_reports() {
        let app = ServiceApplication::new(test_config("phase3-service-admin"));
        app.bootstrap_repository(proto::BootstrapRepositoryRequest { config: None })
            .unwrap();

        let repository = Repository::load(app.config.repository_root.clone()).unwrap();
        let master_key = [7_u8; 32];
        let payload = vec![b'x'; 4096];
        let (chunk_id, digest) = chunk_identity(&payload);
        let device = backup_core::types::DeviceIdentity {
            device_id: "device-2".to_owned(),
            display_name: "Pixel 2".to_owned(),
            device_slug: "pixel-2".to_owned(),
            platform: "android".to_owned(),
            certificate_fingerprint: None,
        };
        let session = repository
            .start_backup_session(&device, Vec::new(), None)
            .unwrap();
        let chunk = repository
            .put_chunk(
                &session.session_id,
                &device,
                &ChunkDescriptor {
                    chunk_id,
                    offset: 0,
                    length: 4096,
                    digest,
                    nonce: Vec::new(),
                    compression: CompressionKind::None,
                },
                &payload,
                &master_key,
            )
            .unwrap();
        repository
            .commit_snapshot(
                &session.session_id,
                &backup_core::types::SnapshotManifest {
                    snapshot_id: "snap-admin".to_owned(),
                    repository_id: repository.state.repository_id.clone(),
                    device: device.clone(),
                    scopes: Vec::new(),
                    files: vec![backup_core::types::FileEntry {
                        relative_path: Utf8PathBuf::from("DCIM/file.bin"),
                        original_size: 4096,
                        chunk_ids: vec![chunk.chunk_id.clone()],
                    }],
                    chunks: vec![chunk],
                    total_bytes: 4096,
                    created_at: time::OffsetDateTime::now_utc(),
                    manifest_version: 1,
                    signature: None,
                },
                &master_key,
            )
            .unwrap();

        let health = app
            .get_repository_health(proto::GetRepositoryHealthRequest {})
            .unwrap()
            .report
            .unwrap();
        assert_eq!(health.status, proto::RepositoryHealthState::Healthy as i32);

        let integrity = app
            .run_integrity_scan(proto::RunIntegrityScanRequest {
                mode: proto::IntegrityScanMode::Full as i32,
                master_key: master_key.to_vec(),
            })
            .unwrap()
            .report
            .unwrap();
        assert_eq!(integrity.findings.len(), 0);
        assert_eq!(
            integrity.health.unwrap().status,
            proto::RepositoryHealthState::Healthy as i32
        );

        let outcome = app
            .prune_snapshots(proto::PruneSnapshotsRequest {
                policy: Some(proto::RetentionPolicy {
                    max_snapshots: 0,
                    keep_daily: 0,
                    keep_weekly: 0,
                    keep_monthly: 0,
                    min_snapshot_age_hours: 0,
                    max_repository_bytes: 1,
                    respect_pinned: true,
                }),
            })
            .unwrap()
            .outcome
            .unwrap();
        assert_eq!(outcome.deleted_snapshot_ids, vec!["snap-admin".to_owned()]);
        assert_eq!(
            outcome.health.unwrap().status,
            proto::RepositoryHealthState::Healthy as i32
        );
    }
}
