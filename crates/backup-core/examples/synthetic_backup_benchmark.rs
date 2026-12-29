use std::{fs, time::Instant};

use backup_core::{
    chunking::{ChunkingConfig, chunk_bytes},
    repository::Repository,
    types::{
        BackupScope, BackupScopeKind, DeviceIdentity, FileEntry, RepositoryConfig, SnapshotManifest,
    },
};
use camino::Utf8PathBuf;
use time::OffsetDateTime;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let mib = match arguments.next() {
        None => 32,
        Some(flag) if flag == "--mib" => arguments
            .next()
            .ok_or("--mib requires a size")?
            .parse::<usize>()?,
        Some(_) => return Err("usage: synthetic_backup_benchmark [--mib SIZE]".into()),
    };
    if arguments.next().is_some() || !(1..=1024).contains(&mib) {
        return Err("benchmark size must be between 1 and 1024 MiB".into());
    }
    let data_bytes = mib * 1024 * 1024;
    let root = std::env::temp_dir().join(format!("backup-bench-{}", uuid::Uuid::now_v7()));
    let root = Utf8PathBuf::from_path_buf(root).map_err(|_| "temp path was not UTF-8")?;
    let key = [0x5a; 32];
    let device = DeviceIdentity {
        device_id: "synthetic-device".to_owned(),
        display_name: "Synthetic benchmark device".to_owned(),
        device_slug: "synthetic-device".to_owned(),
        platform: "android".to_owned(),
        certificate_fingerprint: None,
    };

    let mut data = vec![0_u8; data_bytes];
    let mut state = 0x8f31_5a27_u32;
    for byte in &mut data {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *byte = (state >> 24) as u8;
    }

    let started = Instant::now();
    let descriptors = chunk_bytes(&data, ChunkingConfig::default())?;
    let chunking_elapsed = started.elapsed();
    let repository = Repository::bootstrap(RepositoryConfig {
        volume_guid: "synthetic-benchmark".to_owned(),
        drive_label: Some("Synthetic benchmark".to_owned()),
        repository_root: root.clone(),
        max_repository_bytes: None,
        telemetry_opt_in: false,
    })?;

    let started = Instant::now();
    let first_session = repository.start_backup_session(&device, Vec::new(), None)?;
    let mut stored = Vec::with_capacity(descriptors.len());
    for descriptor in &descriptors {
        let start = descriptor.offset as usize;
        let end = start + descriptor.length as usize;
        stored.push(repository.put_chunk(
            &first_session.session_id,
            &device,
            descriptor,
            &data[start..end],
            &key,
        )?);
    }
    let files = vec![FileEntry {
        relative_path: Utf8PathBuf::from("synthetic/payload.bin"),
        original_size: data.len() as u64,
        chunk_ids: stored.iter().map(|chunk| chunk.chunk_id.clone()).collect(),
    }];
    let scopes = vec![BackupScope {
        kind: BackupScopeKind::Documents,
        include_patterns: Vec::new(),
        exclude_patterns: Vec::new(),
    }];
    let first_snapshot = SnapshotManifest {
        snapshot_id: "synthetic-first".to_owned(),
        repository_id: repository.state.repository_id.clone(),
        device: device.clone(),
        scopes: scopes.clone(),
        files: files.clone(),
        chunks: stored.clone(),
        total_bytes: data.len() as u64,
        created_at: OffsetDateTime::now_utc(),
        manifest_version: 1,
        signature: None,
    };
    repository.commit_snapshot(&first_session.session_id, &first_snapshot, &key)?;
    let ingest_elapsed = started.elapsed();

    let started = Instant::now();
    let second_session = repository.start_backup_session(&device, scopes.clone(), None)?;
    let second_snapshot = SnapshotManifest {
        snapshot_id: "synthetic-dedupe".to_owned(),
        repository_id: repository.state.repository_id.clone(),
        device: device.clone(),
        scopes,
        files,
        chunks: stored,
        total_bytes: data.len() as u64,
        created_at: OffsetDateTime::now_utc(),
        manifest_version: 1,
        signature: None,
    };
    repository.commit_snapshot(&second_session.session_id, &second_snapshot, &key)?;
    let dedupe_elapsed = started.elapsed();

    let started = Instant::now();
    let restored = repository.read_file(
        "synthetic-first",
        Utf8PathBuf::from("synthetic/payload.bin").as_path(),
        &key,
    )?;
    let restore_elapsed = started.elapsed();
    assert_eq!(restored, data, "synthetic restore must exactly match input");

    let health = repository.repository_health()?;
    println!("dataset_bytes={data_bytes}");
    println!("chunks={}", descriptors.len());
    println!("chunking_ms={}", chunking_elapsed.as_millis());
    println!("first_ingest_and_commit_ms={}", ingest_elapsed.as_millis());
    println!(
        "duplicate_snapshot_commit_ms={}",
        dedupe_elapsed.as_millis()
    );
    println!("restore_ms={}", restore_elapsed.as_millis());
    println!("physical_bytes={}", health.physical_bytes);
    println!("logical_bytes={}", health.logical_bytes);
    println!("dedupe_saved_bytes={}", health.dedupe_saved_bytes);

    drop(repository);
    fs::remove_dir_all(root.as_str())?;
    Ok(())
}
