use std::{fs, path::Path};

use camino::Utf8PathBuf;
use rusqlite::{Connection, OptionalExtension};
use time::macros::datetime;
use walkdir::WalkDir;

use crate::{
    chunking::chunk_identity,
    types::{
        BackupScope, BackupScopeKind, ChunkDescriptor, CompressionKind, DeviceIdentity,
        DevicePolicy, FileEntry, IdlePolicy, IntegrityFindingKind, IntegrityScanMode,
        RemoteEndpointRecord, RepositoryConfig, RepositoryHealthState, RestoreJob,
        RestoreJobStatus, RetentionPolicy, SnapshotManifest,
    },
};

use super::{Repository, bootstrap};

fn test_root(name: &str) -> Utf8PathBuf {
    Utf8PathBuf::from_path_buf(std::env::temp_dir().join(format!("backup-device-{name}")))
        .expect("temp path must be valid utf-8")
}

fn clean_root(root: &Utf8PathBuf) {
    if Path::new(root.as_str()).exists() {
        std::fs::remove_dir_all(root.as_str()).unwrap();
    }
}

fn bootstrap_config(root: Utf8PathBuf) -> RepositoryConfig {
    RepositoryConfig {
        volume_guid: "{test-guid}".to_owned(),
        drive_label: Some("Backup Disk".to_owned()),
        repository_root: root,
        max_repository_bytes: Some(16 * 1024 * 1024),
        telemetry_opt_in: false,
    }
}

fn master_key() -> [u8; 32] {
    [7_u8; 32]
}

fn primary_device() -> DeviceIdentity {
    DeviceIdentity {
        device_id: "device-1".to_owned(),
        display_name: "Pixel".to_owned(),
        device_slug: "pixel-9".to_owned(),
        platform: "android".to_owned(),
        certificate_fingerprint: None,
    }
}

fn secondary_device() -> DeviceIdentity {
    DeviceIdentity {
        device_id: "device-2".to_owned(),
        display_name: "Galaxy".to_owned(),
        device_slug: "galaxy-s24".to_owned(),
        platform: "android".to_owned(),
        certificate_fingerprint: None,
    }
}

fn photos_scope() -> BackupScope {
    BackupScope {
        kind: BackupScopeKind::Photos,
        include_patterns: Vec::new(),
        exclude_patterns: Vec::new(),
    }
}

fn descriptor_for_bytes(offset: u64, plaintext: &[u8]) -> ChunkDescriptor {
    let (chunk_id, digest) = chunk_identity(plaintext);
    ChunkDescriptor {
        chunk_id,
        offset,
        length: plaintext.len() as u64,
        digest,
        nonce: Vec::new(),
        compression: CompressionKind::None,
    }
}

fn store_chunk(
    repository: &Repository,
    session_id: &str,
    device: &DeviceIdentity,
    offset: u64,
    plaintext: &[u8],
    key: &[u8; 32],
) -> ChunkDescriptor {
    repository
        .put_chunk(
            session_id,
            device,
            &descriptor_for_bytes(offset, plaintext),
            plaintext,
            key,
        )
        .unwrap()
}

fn snapshot_manifest(
    repository: &Repository,
    device: &DeviceIdentity,
    snapshot_id: &str,
    created_at: time::OffsetDateTime,
    chunks: Vec<ChunkDescriptor>,
    files: Vec<FileEntry>,
) -> SnapshotManifest {
    let total_bytes = files.iter().map(|file| file.original_size).sum();
    SnapshotManifest {
        snapshot_id: snapshot_id.to_owned(),
        repository_id: repository.state.repository_id.clone(),
        device: device.clone(),
        scopes: vec![photos_scope()],
        files,
        chunks,
        total_bytes,
        created_at,
        manifest_version: 1,
        signature: None,
    }
}

fn count_chunk_files(repository: &Repository) -> usize {
    if !Path::new(repository.paths.chunk_pool.as_str()).exists() {
        return 0;
    }
    WalkDir::new(repository.paths.chunk_pool.as_str())
        .into_iter()
        .filter_map(std::result::Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .count()
}

#[test]
fn bootstrap_creates_repository_layout_and_summary() {
    let root = test_root("phase3-repository-layout");
    clean_root(&root);

    let repository = Repository::bootstrap(bootstrap_config(root.clone())).unwrap();
    let summary = repository.summary().unwrap();

    assert_eq!(summary.repository_root, root);
    assert!(Path::new(root.join("_system").as_str()).exists());
    assert!(Path::new(root.join("_system").join("metadata.db").as_str()).exists());
    assert!(Path::new(root.join("_system").join("chunks").as_str()).exists());
    assert_eq!(summary.device_count, 0);
    assert_eq!(summary.snapshot_count, 0);
}

#[test]
fn bootstrap_is_idempotent_for_existing_database() {
    let root = test_root("phase3-bootstrap-idempotent");
    clean_root(&root);

    let first = Repository::bootstrap(bootstrap_config(root.clone())).unwrap();
    let second = Repository::bootstrap(bootstrap_config(root)).unwrap();

    assert_eq!(first.state.repository_id, second.state.repository_id);
}

#[test]
fn imports_legacy_repository_json_and_manifests_as_degraded_repository() {
    let root = test_root("phase3-import-legacy");
    clean_root(&root);

    std::fs::create_dir_all(root.join("_system").join("config").as_str()).unwrap();
    std::fs::create_dir_all(root.join("pixel-9").join("snapshots").as_str()).unwrap();
    std::fs::write(
        root.join("_system")
            .join("config")
            .join("repository.json")
            .as_str(),
        serde_json::json!({
            "repository_id": "legacy-repo",
            "created_at": "2026-01-02T03:04:05Z",
            "config": {
                "volume_guid": "{legacy-guid}",
                "drive_label": "Legacy Drive",
                "repository_root": root,
                "max_repository_bytes": 99,
                "telemetry_opt_in": true
            }
        })
        .to_string(),
    )
    .unwrap();
    std::fs::write(
        root.join("pixel-9").join("snapshots").join("snap-1.json").as_str(),
        serde_json::json!({
            "snapshot_id": "snap-1",
            "repository_id": "legacy-repo",
            "device": {
                "device_id": "device-1",
                "display_name": "Pixel",
                "device_slug": "pixel-9",
                "platform": "android",
                "certificate_fingerprint": null
            },
            "scopes": [{"kind": "Photos", "include_patterns": [], "exclude_patterns": []}],
            "files": [{"relative_path": "DCIM/photo.jpg", "original_size": 128, "chunk_ids": ["chunk-1"]}],
            "chunks": [{"chunk_id": "chunk-1", "offset": 0, "length": 128, "digest_hex": "abcd", "nonce_b64": "", "compression": "zstd"}],
            "total_bytes": 128,
            "created_at": "2026-01-02T03:04:05Z",
            "manifest_version": 1,
            "signature_b64": null
        })
        .to_string(),
    )
    .unwrap();

    let repository = Repository::bootstrap(bootstrap_config(root.clone())).unwrap();
    let summary = repository.summary().unwrap();
    let snapshots = repository.list_snapshots("device-1").unwrap();
    let health = repository.repository_health().unwrap();

    assert_eq!(repository.state.repository_id, "legacy-repo");
    assert_eq!(summary.device_count, 1);
    assert_eq!(summary.snapshot_count, 1);
    assert_eq!(
        snapshots[0].files[0].relative_path,
        Utf8PathBuf::from("DCIM/photo.jpg")
    );
    assert_eq!(health.status, RepositoryHealthState::Degraded);
    assert_eq!(health.missing_payload_chunks, 1);
    assert_eq!(health.chunk_count, 1);
}

#[test]
fn repository_round_trips_snapshot_payloads_and_reconstructs_files() {
    let root = test_root("phase3-roundtrip");
    clean_root(&root);

    let key = master_key();
    let repository = Repository::bootstrap(bootstrap_config(root)).unwrap();
    let device = primary_device();
    let policy = repository
        .upsert_device_policy(&DevicePolicy {
            device: device.clone(),
            scopes: vec![photos_scope()],
            idle_policy: IdlePolicy::default(),
            updated_at: datetime!(2026-01-02 03:04:05 UTC),
        })
        .unwrap();
    let session = repository
        .start_backup_session(&device, policy.scopes.clone(), Some(IdlePolicy::default()))
        .unwrap();

    let part_one = b"hello ";
    let part_two = b"world";
    let chunk_one = store_chunk(&repository, &session.session_id, &device, 0, part_one, &key);
    let chunk_two = store_chunk(
        &repository,
        &session.session_id,
        &device,
        part_one.len() as u64,
        part_two,
        &key,
    );

    let snapshot = repository
        .commit_snapshot(
            &session.session_id,
            &snapshot_manifest(
                &repository,
                &device,
                "snap-1",
                datetime!(2026-01-02 03:04:05 UTC),
                vec![chunk_one.clone(), chunk_two.clone()],
                vec![FileEntry {
                    relative_path: Utf8PathBuf::from("DCIM/hello.txt"),
                    original_size: (part_one.len() + part_two.len()) as u64,
                    chunk_ids: vec![chunk_one.chunk_id.clone(), chunk_two.chunk_id.clone()],
                }],
            ),
            &key,
        )
        .unwrap();

    let restore_job = repository
        .start_restore_job(&RestoreJob {
            restore_job_id: "restore-1".to_owned(),
            snapshot_id: snapshot.snapshot_id.clone(),
            target_path: Utf8PathBuf::from("C:/Restores"),
            selected_paths: vec![Utf8PathBuf::from("DCIM/hello.txt")],
            status: RestoreJobStatus::Pending,
            created_at: datetime!(2026-01-02 03:04:06 UTC),
            updated_at: datetime!(2026-01-02 03:04:06 UTC),
            completed_at: None,
            error_message: None,
        })
        .unwrap();
    let endpoint = repository
        .publish_endpoint(&RemoteEndpointRecord {
            device_id: device.device_id.clone(),
            public_uri: Some("https://device.example".to_owned()),
            local_uri: Some("https://192.168.1.5".to_owned()),
            transport: "tls".to_owned(),
            signature: Some(vec![9, 9]),
            updated_at: datetime!(2026-01-02 03:04:07 UTC),
        })
        .unwrap();

    assert_eq!(
        repository
            .get_backup_session(&session.session_id)
            .unwrap()
            .unwrap()
            .state,
        crate::types::BackupSessionState::Committed
    );
    assert_eq!(
        repository
            .read_file(
                "snap-1",
                Utf8PathBuf::from("DCIM/hello.txt").as_path(),
                &key
            )
            .unwrap(),
        b"hello world".to_vec()
    );
    let restore_root = root_for_restore(&repository);
    let restored_path = repository
        .restore_snapshot_file(
            "snap-1",
            Utf8PathBuf::from("DCIM/hello.txt").as_path(),
            &restore_root,
            &key,
        )
        .unwrap();
    assert_eq!(fs::read(restored_path.as_str()).unwrap(), b"hello world");
    assert_eq!(
        repository
            .read_file_range(
                "snap-1",
                Utf8PathBuf::from("DCIM/hello.txt").as_path(),
                4,
                5,
                &key,
            )
            .unwrap(),
        (11, b"o wor".to_vec())
    );
    assert!(
        repository
            .read_file_range(
                "snap-1",
                Utf8PathBuf::from("DCIM/hello.txt").as_path(),
                12,
                1,
                &key,
            )
            .is_err()
    );
    assert!(
        repository
            .restore_snapshot_file(
                "snap-1",
                Utf8PathBuf::from("DCIM/hello.txt").as_path(),
                &restore_root,
                &key,
            )
            .is_err()
    );
    assert_eq!(fs::read(restored_path.as_str()).unwrap(), b"hello world");
    assert_eq!(
        repository.get_snapshot("snap-1").unwrap().unwrap(),
        snapshot
    );
    assert!(!snapshot.signature.clone().unwrap_or_default().is_empty());
    assert_eq!(
        repository.get_restore_job("restore-1").unwrap().unwrap(),
        restore_job
    );
    assert_eq!(
        repository.get_endpoint(&device.device_id).unwrap().unwrap(),
        endpoint
    );

    let health = repository.repository_health().unwrap();
    assert_eq!(health.status, RepositoryHealthState::Healthy);
    assert_eq!(health.snapshot_count, 1);
    assert_eq!(health.chunk_count, 2);
}

fn root_for_restore(repository: &Repository) -> Utf8PathBuf {
    repository.paths.root.join("test-restore-output")
}

#[test]
fn dedupes_identical_chunks_across_devices() {
    let root = test_root("phase3-dedupe");
    clean_root(&root);

    let key = master_key();
    let repository = Repository::bootstrap(bootstrap_config(root)).unwrap();
    let device_a = primary_device();
    let device_b = secondary_device();
    let payload = b"same-content-across-devices";

    let session_a = repository
        .start_backup_session(&device_a, vec![photos_scope()], Some(IdlePolicy::default()))
        .unwrap();
    let session_b = repository
        .start_backup_session(&device_b, vec![photos_scope()], Some(IdlePolicy::default()))
        .unwrap();

    let chunk_a = store_chunk(
        &repository,
        &session_a.session_id,
        &device_a,
        0,
        payload,
        &key,
    );
    let chunk_b = store_chunk(
        &repository,
        &session_b.session_id,
        &device_b,
        0,
        payload,
        &key,
    );

    repository
        .commit_snapshot(
            &session_a.session_id,
            &snapshot_manifest(
                &repository,
                &device_a,
                "snap-a",
                datetime!(2026-01-01 01:00:00 UTC),
                vec![chunk_a.clone()],
                vec![FileEntry {
                    relative_path: Utf8PathBuf::from("DCIM/shared.bin"),
                    original_size: payload.len() as u64,
                    chunk_ids: vec![chunk_a.chunk_id.clone()],
                }],
            ),
            &key,
        )
        .unwrap();
    repository
        .commit_snapshot(
            &session_b.session_id,
            &snapshot_manifest(
                &repository,
                &device_b,
                "snap-b",
                datetime!(2026-01-02 01:00:00 UTC),
                vec![chunk_b.clone()],
                vec![FileEntry {
                    relative_path: Utf8PathBuf::from("DCIM/shared.bin"),
                    original_size: payload.len() as u64,
                    chunk_ids: vec![chunk_b.chunk_id.clone()],
                }],
            ),
            &key,
        )
        .unwrap();

    let health = repository.repository_health().unwrap();

    assert_eq!(count_chunk_files(&repository), 1);
    assert_eq!(health.chunk_count, 1);
    assert_eq!(health.snapshot_count, 2);
    assert!(health.dedupe_saved_bytes >= payload.len() as u64);
    assert_eq!(
        repository
            .read_file(
                "snap-a",
                Utf8PathBuf::from("DCIM/shared.bin").as_path(),
                &key
            )
            .unwrap(),
        payload.to_vec()
    );
    assert_eq!(
        repository
            .read_file(
                "snap-b",
                Utf8PathBuf::from("DCIM/shared.bin").as_path(),
                &key
            )
            .unwrap(),
        payload.to_vec()
    );
}

#[test]
fn retention_prunes_unreferenced_snapshots_and_chunks() {
    let root = test_root("phase3-retention");
    clean_root(&root);

    let key = master_key();
    let repository = Repository::bootstrap(bootstrap_config(root)).unwrap();
    let device = primary_device();

    let old_bytes = b"old-snapshot";
    let new_bytes = b"new-snapshot";

    let old_session = repository
        .start_backup_session(&device, vec![photos_scope()], Some(IdlePolicy::default()))
        .unwrap();
    let old_chunk = store_chunk(
        &repository,
        &old_session.session_id,
        &device,
        0,
        old_bytes,
        &key,
    );
    repository
        .commit_snapshot(
            &old_session.session_id,
            &snapshot_manifest(
                &repository,
                &device,
                "snap-old",
                datetime!(2026-01-01 01:00:00 UTC),
                vec![old_chunk.clone()],
                vec![FileEntry {
                    relative_path: Utf8PathBuf::from("DCIM/old.bin"),
                    original_size: old_bytes.len() as u64,
                    chunk_ids: vec![old_chunk.chunk_id.clone()],
                }],
            ),
            &key,
        )
        .unwrap();

    let new_session = repository
        .start_backup_session(&device, vec![photos_scope()], Some(IdlePolicy::default()))
        .unwrap();
    let new_chunk = store_chunk(
        &repository,
        &new_session.session_id,
        &device,
        0,
        new_bytes,
        &key,
    );
    repository
        .commit_snapshot(
            &new_session.session_id,
            &snapshot_manifest(
                &repository,
                &device,
                "snap-new",
                datetime!(2026-01-02 01:00:00 UTC),
                vec![new_chunk.clone()],
                vec![FileEntry {
                    relative_path: Utf8PathBuf::from("DCIM/new.bin"),
                    original_size: new_bytes.len() as u64,
                    chunk_ids: vec![new_chunk.chunk_id.clone()],
                }],
            ),
            &key,
        )
        .unwrap();

    let outcome = repository
        .apply_retention(RetentionPolicy {
            max_snapshots: Some(1),
            ..RetentionPolicy::default()
        })
        .unwrap();

    assert_eq!(outcome.deleted_snapshot_ids, vec!["snap-old".to_owned()]);
    assert_eq!(repository.get_snapshot("snap-old").unwrap(), None);
    assert!(repository.get_snapshot("snap-new").unwrap().is_some());
    assert_eq!(count_chunk_files(&repository), 1);
    assert_eq!(
        repository
            .read_file(
                "snap-new",
                Utf8PathBuf::from("DCIM/new.bin").as_path(),
                &key
            )
            .unwrap(),
        new_bytes.to_vec()
    );
    assert!(
        outcome
            .deleted_chunk_ids
            .iter()
            .any(|chunk_id| chunk_id == &old_chunk.chunk_id)
    );
    assert!(
        Path::new(
            repository
                .paths
                .diagnostic_path("retention-outcome.json")
                .as_str()
        )
        .exists()
    );
}

#[test]
fn integrity_quick_detects_missing_and_orphan_chunk_files() {
    let root = test_root("phase3-integrity-quick");
    clean_root(&root);

    let key = master_key();
    let repository = Repository::bootstrap(bootstrap_config(root)).unwrap();
    let device = primary_device();
    let session = repository
        .start_backup_session(&device, vec![photos_scope()], Some(IdlePolicy::default()))
        .unwrap();
    let payload = b"integrity-quick";
    let chunk = store_chunk(&repository, &session.session_id, &device, 0, payload, &key);
    repository
        .commit_snapshot(
            &session.session_id,
            &snapshot_manifest(
                &repository,
                &device,
                "snap-quick",
                datetime!(2026-01-02 05:00:00 UTC),
                vec![chunk.clone()],
                vec![FileEntry {
                    relative_path: Utf8PathBuf::from("DCIM/quick.bin"),
                    original_size: payload.len() as u64,
                    chunk_ids: vec![chunk.chunk_id.clone()],
                }],
            ),
            &key,
        )
        .unwrap();

    let chunk_path = repository.paths.chunk_path(&chunk.chunk_id);
    fs::remove_file(chunk_path.as_str()).unwrap();

    let orphan_path = repository.paths.chunk_path("deadbeefcafebabe");
    fs::create_dir_all(orphan_path.parent().unwrap().as_str()).unwrap();
    fs::write(orphan_path.as_str(), b"orphan").unwrap();

    let report = repository
        .scan_integrity(IntegrityScanMode::Quick, &key)
        .unwrap();

    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.kind == IntegrityFindingKind::MissingPayload)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.kind == IntegrityFindingKind::OrphanChunkFile)
    );
    assert_eq!(report.health.status, RepositoryHealthState::Degraded);
    assert!(
        Path::new(
            repository
                .paths
                .diagnostic_path("integrity-scan-latest.json")
                .as_str()
        )
        .exists()
    );
}

#[test]
fn integrity_full_detects_tampered_chunk_and_marks_repository_unhealthy() {
    let root = test_root("phase3-integrity-full");
    clean_root(&root);

    let key = master_key();
    let repository = Repository::bootstrap(bootstrap_config(root)).unwrap();
    let device = primary_device();
    let session = repository
        .start_backup_session(&device, vec![photos_scope()], Some(IdlePolicy::default()))
        .unwrap();
    let payload = b"integrity-full";
    let chunk = store_chunk(&repository, &session.session_id, &device, 0, payload, &key);
    repository
        .commit_snapshot(
            &session.session_id,
            &snapshot_manifest(
                &repository,
                &device,
                "snap-full",
                datetime!(2026-01-02 06:00:00 UTC),
                vec![chunk.clone()],
                vec![FileEntry {
                    relative_path: Utf8PathBuf::from("DCIM/full.bin"),
                    original_size: payload.len() as u64,
                    chunk_ids: vec![chunk.chunk_id.clone()],
                }],
            ),
            &key,
        )
        .unwrap();

    let chunk_path = repository.paths.chunk_path(&chunk.chunk_id);
    fs::write(chunk_path.as_str(), b"tampered-payload").unwrap();

    let report = repository
        .scan_integrity(IntegrityScanMode::Full, &key)
        .unwrap();

    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.chunk_id.as_deref() == Some(chunk.chunk_id.as_str()))
    );
    assert_eq!(report.health.status, RepositoryHealthState::Unhealthy);
    assert!(
        repository
            .read_file(
                "snap-full",
                Utf8PathBuf::from("DCIM/full.bin").as_path(),
                &key
            )
            .is_err()
    );
}

#[test]
fn failed_migration_rolls_back_transaction() {
    let mut connection = Connection::open_in_memory().unwrap();
    let transaction = connection.transaction().unwrap();
    let migrations = [
        (
            "001_good",
            "CREATE TABLE good_table (id INTEGER PRIMARY KEY);",
        ),
        (
            "002_bad",
            "CREATE TABL broken_table (id INTEGER PRIMARY KEY);",
        ),
    ];
    let migration_defs: Vec<_> = migrations
        .iter()
        .map(|(version, sql)| bootstrap::Migration { version, sql })
        .collect();

    let result = bootstrap::apply_migrations(&transaction, &migration_defs);
    assert!(matches!(result, Err(crate::BackupError::Migration(_))));
    transaction.rollback().unwrap();

    let exists = connection
        .query_row(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name = 'good_table'",
            [],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .unwrap();
    assert!(exists.is_none());
}

#[test]
fn duplicate_upload_rejects_corrupted_existing_chunk() {
    let root = test_root("duplicate-corrupt-chunk");
    clean_root(&root);
    let repository = Repository::bootstrap(bootstrap_config(root.clone())).unwrap();
    let device = primary_device();
    let session = repository
        .start_backup_session(&device, vec![photos_scope()], None)
        .unwrap();
    let payload = b"synthetic duplicate data";
    let key = master_key();
    let chunk = store_chunk(&repository, &session.session_id, &device, 0, payload, &key);
    fs::write(
        repository.paths.chunk_path(&chunk.chunk_id).as_str(),
        b"tampered",
    )
    .unwrap();
    assert!(
        repository
            .put_chunk(
                &session.session_id,
                &device,
                &descriptor_for_bytes(0, payload),
                payload,
                &key
            )
            .is_err()
    );
    clean_root(&root);
}
