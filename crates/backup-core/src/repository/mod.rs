mod bootstrap;
mod engine;
mod legacy;
mod store;

use camino::{Utf8Path, Utf8PathBuf};

use crate::{
    Result,
    types::{
        BackupScope, BackupSession, ChunkDescriptor, DeviceIdentity, DevicePolicy, IdlePolicy,
        PairingRecord, RemoteEndpointRecord, RepositoryConfig, RepositorySummary,
        RepositorySystemState, RestoreJob, SnapshotManifest,
    },
};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone)]
pub struct RepositoryPaths {
    pub root: Utf8PathBuf,
    pub system: Utf8PathBuf,
    pub system_config: Utf8PathBuf,
    pub certificates: Utf8PathBuf,
    pub diagnostics: Utf8PathBuf,
    pub manifests: Utf8PathBuf,
    pub chunk_pool: Utf8PathBuf,
    pub metadata_db: Utf8PathBuf,
}

impl RepositoryPaths {
    pub fn from_root(root: Utf8PathBuf) -> Self {
        let system = root.join(bootstrap::SYSTEM_DIR);
        Self {
            root,
            system_config: system.join("config"),
            certificates: system.join("certificates"),
            diagnostics: system.join("diagnostics"),
            manifests: system.join("manifests"),
            chunk_pool: system.join("chunks"),
            metadata_db: system.join(bootstrap::METADATA_DB),
            system,
        }
    }

    pub fn device_root(&self, device: &DeviceIdentity) -> Utf8PathBuf {
        self.root.join(&device.device_slug)
    }

    pub fn device_chunks(&self, device: &DeviceIdentity) -> Utf8PathBuf {
        self.device_root(device).join("chunks")
    }

    pub fn device_snapshots(&self, device: &DeviceIdentity) -> Utf8PathBuf {
        self.device_root(device).join("snapshots")
    }

    pub fn device_staging(&self, device: &DeviceIdentity) -> Utf8PathBuf {
        self.device_root(device).join("staging")
    }

    pub fn device_session_staging(&self, device: &DeviceIdentity, session_id: &str) -> Utf8PathBuf {
        self.device_staging(device).join(session_id)
    }

    pub fn chunk_relpath(&self, chunk_id: &str) -> Utf8PathBuf {
        let first = &chunk_id[..chunk_id.len().min(2)];
        let second = if chunk_id.len() >= 4 {
            &chunk_id[2..4]
        } else {
            "00"
        };
        Utf8PathBuf::from(bootstrap::SYSTEM_DIR)
            .join("chunks")
            .join(first)
            .join(second)
            .join(format!("{chunk_id}.chunk"))
    }

    pub fn chunk_path(&self, chunk_id: &str) -> Utf8PathBuf {
        self.root.join(self.chunk_relpath(chunk_id))
    }

    pub fn canonical_manifest_path(&self, snapshot_id: &str) -> Utf8PathBuf {
        self.manifests.join(format!("{snapshot_id}.json"))
    }

    pub fn device_manifest_path(&self, device: &DeviceIdentity, snapshot_id: &str) -> Utf8PathBuf {
        self.device_snapshots(device)
            .join(format!("{snapshot_id}.json"))
    }

    pub fn diagnostic_path(&self, name: &str) -> Utf8PathBuf {
        self.diagnostics.join(name)
    }

    pub(crate) fn legacy_state_path(&self) -> Utf8PathBuf {
        self.system_config.join("repository.json")
    }
}

#[derive(Debug, Clone)]
pub struct Repository {
    pub state: RepositorySystemState,
    pub paths: RepositoryPaths,
}

impl Repository {
    pub fn bootstrap(config: RepositoryConfig) -> Result<Self> {
        let paths = RepositoryPaths::from_root(config.repository_root.clone());
        bootstrap::create_repository_dirs(&paths)?;
        bootstrap::bootstrap_database(&paths, &config)?;
        Self::load(paths.root)
    }

    pub fn load(root: Utf8PathBuf) -> Result<Self> {
        let paths = RepositoryPaths::from_root(root);
        let connection = bootstrap::connect(&paths.metadata_db)?;
        let state = store::load_repository_state(&connection, &paths.root)?;
        Ok(Self { state, paths })
    }

    pub fn summary(&self) -> Result<RepositorySummary> {
        let connection = self.connect()?;
        store::load_repository_summary(&connection, &self.paths.root)
    }

    pub fn prepare_device_layout(&self, device: &DeviceIdentity) -> Result<()> {
        bootstrap::create_dir(&self.paths.device_root(device))?;
        bootstrap::create_dir(&self.paths.device_chunks(device))?;
        bootstrap::create_dir(&self.paths.device_snapshots(device))?;
        bootstrap::create_dir(&self.paths.device_staging(device))?;
        Ok(())
    }

    pub fn list_devices(&self) -> Result<Vec<DeviceIdentity>> {
        let connection = self.connect()?;
        store::list_devices(&connection)
    }

    pub fn get_device(&self, device_id: &str) -> Result<Option<DeviceIdentity>> {
        let connection = self.connect()?;
        store::load_device(&connection, device_id)
    }

    pub fn get_device_policy(&self, device_id: &str) -> Result<Option<DevicePolicy>> {
        let connection = self.connect()?;
        store::load_device_policy(&connection, device_id)
    }

    pub fn upsert_device_policy(&self, policy: &DevicePolicy) -> Result<DevicePolicy> {
        self.prepare_device_layout(&policy.device)?;
        let mut connection = self.connect()?;
        store::upsert_device_policy(&mut connection, policy)
    }

    pub fn start_backup_session(
        &self,
        device: &DeviceIdentity,
        scopes: Vec<BackupScope>,
        proposed_idle_policy: Option<IdlePolicy>,
    ) -> Result<BackupSession> {
        self.prepare_device_layout(device)?;
        let mut connection = self.connect()?;
        store::start_backup_session(&mut connection, device, scopes, proposed_idle_policy)
    }

    pub fn get_backup_session(&self, session_id: &str) -> Result<Option<BackupSession>> {
        let connection = self.connect()?;
        store::load_backup_session(&connection, session_id)
    }

    pub fn cancel_backup_session(&self, session_id: &str) -> Result<BackupSession> {
        let connection = self.connect()?;
        store::cancel_backup_session(&connection, session_id)
    }

    pub fn commit_snapshot_metadata_only(
        &self,
        session_id: &str,
        manifest: &SnapshotManifest,
    ) -> Result<SnapshotManifest> {
        self.prepare_device_layout(&manifest.device)?;
        let mut connection = self.connect()?;
        store::commit_snapshot(&mut connection, session_id, manifest)
    }

    pub fn list_snapshots(&self, device_id: &str) -> Result<Vec<SnapshotManifest>> {
        let connection = self.connect()?;
        store::list_snapshots(&connection, device_id)
    }

    pub fn get_snapshot(&self, snapshot_id: &str) -> Result<Option<SnapshotManifest>> {
        let connection = self.connect()?;
        store::load_snapshot(&connection, snapshot_id)
    }

    /// Reconstructs one snapshot file below a caller-selected destination root.
    ///
    /// The restore writer rejects traversal, rejects symlinked parent
    /// directories encountered during traversal, and never overwrites an
    /// existing file.
    pub fn restore_snapshot_file(
        &self,
        snapshot_id: &str,
        relative_path: &Utf8Path,
        destination_root: &Utf8Path,
        master_key: &[u8; 32],
    ) -> Result<Utf8PathBuf> {
        let contents = self.read_file(snapshot_id, relative_path, master_key)?;
        crate::restore::write_restored_file(destination_root, relative_path, &contents)
    }

    pub fn start_restore_job(&self, job: &RestoreJob) -> Result<RestoreJob> {
        let mut connection = self.connect()?;
        store::start_restore_job(&mut connection, job)
    }

    pub fn get_restore_job(&self, restore_job_id: &str) -> Result<Option<RestoreJob>> {
        let connection = self.connect()?;
        store::load_restore_job(&connection, restore_job_id)
    }

    pub fn publish_endpoint(
        &self,
        endpoint: &RemoteEndpointRecord,
    ) -> Result<RemoteEndpointRecord> {
        let mut connection = self.connect()?;
        store::publish_endpoint(&mut connection, endpoint)
    }

    pub fn get_endpoint(&self, device_id: &str) -> Result<Option<RemoteEndpointRecord>> {
        let connection = self.connect()?;
        store::load_endpoint(&connection, device_id)
    }

    pub fn start_pairing(
        &self,
        device: &DeviceIdentity,
        bootstrap_code: &str,
    ) -> Result<PairingRecord> {
        self.prepare_device_layout(device)?;
        let mut connection = self.connect()?;
        store::start_pairing(&mut connection, device, bootstrap_code)
    }

    pub fn complete_pairing(
        &self,
        pairing_id: &str,
        certificate_fingerprint: &[u8],
    ) -> Result<PairingRecord> {
        let mut connection = self.connect()?;
        store::complete_pairing(&mut connection, pairing_id, certificate_fingerprint)
    }

    pub fn revoke_pairing(&self, pairing_id: &str) -> Result<PairingRecord> {
        let connection = self.connect()?;
        store::revoke_pairing(&connection, pairing_id)
    }

    pub fn get_pairing(&self, pairing_id: &str) -> Result<Option<PairingRecord>> {
        let connection = self.connect()?;
        store::load_pairing(&connection, pairing_id)
    }

    pub fn get_present_chunk_ids(&self, chunk_ids: &[String]) -> Result<Vec<String>> {
        let connection = self.connect()?;
        store::get_present_chunk_ids(&connection, chunk_ids)
    }

    pub fn upload_chunk_metadata(
        &self,
        session_id: &str,
        chunk: &ChunkDescriptor,
    ) -> Result<ChunkDescriptor> {
        let connection = self.connect()?;
        store::upload_chunk_metadata(&connection, session_id, chunk)
    }

    pub fn get_chunk_metadata(&self, chunk_id: &str) -> Result<Option<ChunkDescriptor>> {
        let connection = self.connect()?;
        store::load_chunk(&connection, chunk_id)
    }

    fn connect(&self) -> Result<rusqlite::Connection> {
        bootstrap::connect(&self.paths.metadata_db)
    }
}

pub(crate) fn path_exists(path: &Utf8Path) -> bool {
    std::path::Path::new(path.as_str()).exists()
}
