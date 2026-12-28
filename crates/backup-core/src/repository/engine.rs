use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
};

use backup_protocol::backupdevice::v1 as proto;
use camino::{Utf8Path, Utf8PathBuf};
use prost::Message;
use rusqlite::{OptionalExtension, params};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;
use walkdir::WalkDir;

use crate::{
    BackupError, Result,
    chunking::{chunk_identity, decompress_payload, maybe_compress},
    crypto::{decrypt_chunk, encrypt_chunk, manifest_mac},
    types::{
        ChunkDescriptor, ChunkStatus, DeviceIdentity, IntegrityFinding, IntegrityFindingKind,
        IntegrityScanMode, IntegrityScanReport, RepositoryHealthReport, RepositoryHealthState,
        RetentionOutcome, RetentionPlan, RetentionPolicy, SnapshotManifest, StoredChunkRecord,
    },
};

use super::{Repository, bootstrap, path_exists, store};

#[derive(Debug, Clone)]
struct SnapshotRetentionRow {
    snapshot_id: String,
    device_id: String,
    device_slug: String,
    created_at: OffsetDateTime,
    pinned: bool,
}

impl Repository {
    pub fn put_chunk(
        &self,
        session_id: &str,
        device: &DeviceIdentity,
        descriptor: &ChunkDescriptor,
        plaintext: &[u8],
        master_key: &[u8; 32],
    ) -> Result<ChunkDescriptor> {
        self.prepare_device_layout(device)?;
        let connection = self.connect()?;
        let session = store::load_backup_session(&connection, session_id)?
            .ok_or(BackupError::NotFound("backup session"))?;
        if session.device.device_id != device.device_id {
            return Err(BackupError::InvalidContract(
                "chunk device does not match backup session".to_owned(),
            ));
        }

        let (chunk_id, digest) = chunk_identity(plaintext);
        if descriptor.chunk_id != chunk_id {
            return Err(BackupError::InvalidContract(
                "chunk id does not match plaintext digest".to_owned(),
            ));
        }
        if descriptor.digest != digest {
            return Err(BackupError::InvalidContract(
                "chunk digest does not match plaintext digest".to_owned(),
            ));
        }
        if descriptor.length != plaintext.len() as u64 {
            return Err(BackupError::InvalidContract(
                "chunk length does not match plaintext length".to_owned(),
            ));
        }

        if let Some(existing) = store::load_stored_chunk(&connection, &descriptor.chunk_id)? {
            if existing.status == ChunkStatus::Ready {
                self.verify_existing_chunk_metadata(&existing, &digest, plaintext.len() as u64)?;
                let chunk_path = self.paths.chunk_path(&descriptor.chunk_id);
                if path_exists(chunk_path.as_path()) {
                    self.read_chunk_record(&existing, master_key)?;
                    return Ok(ChunkDescriptor {
                        chunk_id: descriptor.chunk_id.clone(),
                        offset: descriptor.offset,
                        length: descriptor.length,
                        digest,
                        nonce: existing.nonce.unwrap_or_default(),
                        compression: existing.compression,
                    });
                }
            }
        }

        let (compression, stored_payload) = maybe_compress(plaintext)?;
        let (ciphertext, nonce) = encrypt_chunk(master_key, &stored_payload)?;
        let storage_relpath = self.paths.chunk_relpath(&descriptor.chunk_id);
        let final_path = self.paths.chunk_path(&descriptor.chunk_id);
        let staging_dir = self.paths.device_session_staging(device, session_id);
        bootstrap::create_dir(staging_dir.as_path())?;
        if let Some(parent) = final_path.parent() {
            bootstrap::create_dir(parent)?;
        }

        let temp_path = staging_dir.join(format!("{}.tmp", Uuid::now_v7()));
        fs::write(temp_path.as_str(), &ciphertext)?;

        if !path_exists(final_path.as_path()) {
            publish_atomic_file(&temp_path, &final_path)?;
        } else {
            fs::remove_file(temp_path.as_str())?;
            return Err(BackupError::InvalidContract(
                "unexpected existing chunk payload; run repository integrity checks".to_owned(),
            ));
        }

        let record = StoredChunkRecord {
            chunk_id: descriptor.chunk_id.clone(),
            digest: digest.clone(),
            plaintext_bytes: plaintext.len() as u64,
            stored_bytes: Some(ciphertext.len() as u64),
            storage_relpath: Some(storage_relpath.clone()),
            nonce: Some(nonce.clone()),
            compression,
            ref_count: store::load_stored_chunk(&connection, &descriptor.chunk_id)?
                .map(|existing| existing.ref_count)
                .unwrap_or(0),
            status: ChunkStatus::Ready,
            created_at: OffsetDateTime::now_utc(),
            verified_at: Some(OffsetDateTime::now_utc()),
        };

        if let Err(error) =
            store::upsert_stored_chunk(&connection, &record, descriptor.offset, descriptor.length)
        {
            if path_exists(final_path.as_path()) {
                let _ = fs::remove_file(final_path.as_str());
            }
            return Err(error);
        }

        Ok(ChunkDescriptor {
            chunk_id,
            offset: descriptor.offset,
            length: descriptor.length,
            digest,
            nonce,
            compression,
        })
    }

    pub fn read_chunk(&self, chunk_id: &str, master_key: &[u8; 32]) -> Result<Vec<u8>> {
        let connection = self.connect()?;
        let chunk = store::load_stored_chunk(&connection, chunk_id)?
            .ok_or(BackupError::NotFound("chunk"))?;
        let plaintext = self.read_chunk_record(&chunk, master_key)?;
        store::update_chunk_status(
            &connection,
            chunk_id,
            ChunkStatus::Ready,
            Some(OffsetDateTime::now_utc()),
        )?;
        Ok(plaintext)
    }

    pub fn read_file(
        &self,
        snapshot_id: &str,
        relative_path: &Utf8Path,
        master_key: &[u8; 32],
    ) -> Result<Vec<u8>> {
        let snapshot = self
            .get_snapshot(snapshot_id)?
            .ok_or(BackupError::NotFound("snapshot"))?;
        let file = snapshot
            .files
            .iter()
            .find(|entry| entry.relative_path == relative_path)
            .ok_or(BackupError::NotFound("snapshot file"))?;
        let mut output = Vec::new();
        for chunk_id in &file.chunk_ids {
            output.extend(self.read_chunk(chunk_id, master_key)?);
        }
        Ok(output)
    }

    /// Reads a bounded byte range from a snapshot file without assembling the
    /// entire file in memory. Each encrypted chunk is decoded only as the
    /// requested range reaches it.
    pub fn read_file_range(
        &self,
        snapshot_id: &str,
        relative_path: &Utf8Path,
        offset: u64,
        max_bytes: u64,
        master_key: &[u8; 32],
    ) -> Result<(u64, Vec<u8>)> {
        let snapshot = self
            .get_snapshot(snapshot_id)?
            .ok_or(BackupError::NotFound("snapshot"))?;
        let file = snapshot
            .files
            .iter()
            .find(|entry| entry.relative_path == relative_path)
            .ok_or(BackupError::NotFound("snapshot file"))?;
        if offset > file.original_size {
            return Err(BackupError::InvalidContract(
                "file range starts past end of file".to_owned(),
            ));
        }

        let total_size = file.original_size;
        let range_end = offset.saturating_add(max_bytes).min(total_size);
        let capacity = usize::try_from(range_end - offset).map_err(|_| {
            BackupError::InvalidContract(
                "requested file range exceeds addressable memory".to_owned(),
            )
        })?;
        let mut output = Vec::with_capacity(capacity);
        let mut chunk_start = 0_u64;
        for chunk_id in &file.chunk_ids {
            let chunk = self
                .get_chunk_metadata(chunk_id)?
                .ok_or(BackupError::NotFound("chunk metadata"))?;
            let chunk_end = chunk_start.saturating_add(chunk.length);
            let overlap_start = offset.max(chunk_start);
            let overlap_end = range_end.min(chunk_end);
            if overlap_start < overlap_end {
                let plaintext = self.read_chunk(chunk_id, master_key)?;
                if plaintext.len() as u64 != chunk.length {
                    return Err(BackupError::InvalidContract(
                        "stored chunk length does not match snapshot metadata".to_owned(),
                    ));
                }
                let local_start = (overlap_start - chunk_start) as usize;
                let local_end = (overlap_end - chunk_start) as usize;
                output.extend_from_slice(&plaintext[local_start..local_end]);
            }
            chunk_start = chunk_end;
        }

        if chunk_start != total_size || output.len() as u64 != range_end - offset {
            return Err(BackupError::InvalidContract(
                "snapshot file size does not match its chunk layout".to_owned(),
            ));
        }
        Ok((total_size, output))
    }

    pub fn commit_snapshot(
        &self,
        session_id: &str,
        manifest: &SnapshotManifest,
        master_key: &[u8; 32],
    ) -> Result<SnapshotManifest> {
        self.prepare_device_layout(&manifest.device)?;
        let connection = self.connect()?;
        let session = store::load_backup_session(&connection, session_id)?
            .ok_or(BackupError::NotFound("backup session"))?;
        if session.device.device_id != manifest.device.device_id {
            return Err(BackupError::InvalidContract(
                "snapshot device does not match backup session".to_owned(),
            ));
        }

        let mut stored_chunks = BTreeMap::new();
        for chunk in &manifest.chunks {
            let stored = store::load_stored_chunk(&connection, &chunk.chunk_id)?
                .ok_or(BackupError::NotFound("chunk"))?;
            self.verify_snapshot_chunk(&stored, chunk)?;
            stored_chunks.insert(chunk.chunk_id.clone(), stored);
        }

        for file in &manifest.files {
            for chunk_id in &file.chunk_ids {
                if !stored_chunks.contains_key(chunk_id) {
                    return Err(BackupError::InvalidContract(format!(
                        "snapshot file references unknown chunk {chunk_id}"
                    )));
                }
            }
        }

        let mut final_manifest = manifest.clone();
        final_manifest.chunks = manifest
            .chunks
            .iter()
            .map(|chunk| {
                let stored = stored_chunks
                    .get(&chunk.chunk_id)
                    .expect("stored chunk must exist after validation");
                ChunkDescriptor {
                    chunk_id: chunk.chunk_id.clone(),
                    offset: chunk.offset,
                    length: chunk.length,
                    digest: stored.digest.clone(),
                    nonce: stored.nonce.clone().unwrap_or_default(),
                    compression: stored.compression,
                }
            })
            .collect();
        final_manifest.signature = Some(sign_manifest(&final_manifest, master_key));

        let canonical_manifest_path = self
            .paths
            .canonical_manifest_path(&final_manifest.snapshot_id);
        let device_manifest_path = self
            .paths
            .device_manifest_path(&final_manifest.device, &final_manifest.snapshot_id);
        let staging_dir = self
            .paths
            .device_session_staging(&final_manifest.device, session_id);
        bootstrap::create_dir(staging_dir.as_path())?;
        let system_manifest_temp =
            staging_dir.join(format!("{}-system.tmp", final_manifest.snapshot_id));
        let device_manifest_temp =
            staging_dir.join(format!("{}-device.tmp", final_manifest.snapshot_id));
        let manifest_bytes = serde_json::to_vec_pretty(&final_manifest)?;
        fs::write(system_manifest_temp.as_str(), &manifest_bytes)?;
        fs::write(device_manifest_temp.as_str(), &manifest_bytes)?;

        let mut metadata = self.commit_snapshot_metadata_only(session_id, &final_manifest)?;

        let mut connection = self.connect()?;
        let transaction = connection.transaction()?;
        for file in &final_manifest.files {
            let mut per_chunk_counts = HashMap::<&str, u64>::new();
            for chunk_id in &file.chunk_ids {
                *per_chunk_counts.entry(chunk_id.as_str()).or_insert(0) += 1;
            }
            for (chunk_id, count) in per_chunk_counts {
                transaction.execute(
                    "UPDATE chunks
                     SET ref_count = ref_count + ?1
                     WHERE chunk_id = ?2",
                    params![count, chunk_id],
                )?;
            }
        }
        transaction.commit()?;

        publish_atomic_file(&system_manifest_temp, &canonical_manifest_path)?;
        publish_atomic_file(&device_manifest_temp, &device_manifest_path)?;

        metadata.signature = final_manifest.signature;
        Ok(metadata)
    }

    pub fn plan_retention(&self, policy: RetentionPolicy) -> Result<RetentionPlan> {
        let snapshots = self.load_active_snapshot_rows()?;
        if policy.is_disabled() || snapshots.is_empty() {
            return Ok(RetentionPlan {
                policy,
                retained_snapshot_ids: snapshots.into_iter().map(|row| row.snapshot_id).collect(),
                pruned_snapshot_ids: Vec::new(),
                estimated_reclaimed_bytes: 0,
            });
        }

        let mut keep = BTreeSet::new();
        if policy.respect_pinned {
            for snapshot in &snapshots {
                if snapshot.pinned {
                    keep.insert(snapshot.snapshot_id.clone());
                }
            }
        }

        if let Some(hours) = policy.min_snapshot_age_hours {
            let cutoff = OffsetDateTime::now_utc() - Duration::hours(i64::from(hours));
            for snapshot in &snapshots {
                if snapshot.created_at >= cutoff {
                    keep.insert(snapshot.snapshot_id.clone());
                }
            }
        }

        if let Some(max_snapshots) = policy.max_snapshots {
            for snapshot in snapshots.iter().take(max_snapshots as usize) {
                keep.insert(snapshot.snapshot_id.clone());
            }
        }

        keep_period_buckets(&snapshots, &mut keep, policy.keep_daily, BucketKind::Daily);
        keep_period_buckets(
            &snapshots,
            &mut keep,
            policy.keep_weekly,
            BucketKind::Weekly,
        );
        keep_period_buckets(
            &snapshots,
            &mut keep,
            policy.keep_monthly,
            BucketKind::Monthly,
        );

        let mut planned = Vec::new();
        let mut estimated_physical = self.repository_health()?.physical_bytes;
        let limit = policy.max_repository_bytes.unwrap_or(u64::MAX);
        let mut remaining_refs = self.load_chunk_ref_counts()?;
        let chunk_sizes = self.load_chunk_sizes()?;

        for snapshot in snapshots.iter().rev() {
            if keep.contains(&snapshot.snapshot_id) {
                continue;
            }

            let reclaim = estimate_snapshot_reclaim(
                &self.load_snapshot_chunk_reference_counts(&snapshot.snapshot_id)?,
                &mut remaining_refs,
                &chunk_sizes,
            );
            let should_prune = if policy.max_repository_bytes.is_some() {
                estimated_physical > limit
            } else {
                true
            };
            if should_prune {
                planned.push(snapshot.snapshot_id.clone());
                estimated_physical = estimated_physical.saturating_sub(reclaim);
            }
        }

        let planned_set: BTreeSet<_> = planned.iter().cloned().collect();
        let retained_snapshot_ids = snapshots
            .iter()
            .filter(|snapshot| !planned_set.contains(&snapshot.snapshot_id))
            .map(|snapshot| snapshot.snapshot_id.clone())
            .collect();

        Ok(RetentionPlan {
            policy,
            retained_snapshot_ids,
            pruned_snapshot_ids: planned.clone(),
            estimated_reclaimed_bytes: self.estimate_reclaimed_bytes(&planned)?,
        })
    }

    pub fn apply_retention(&self, policy: RetentionPolicy) -> Result<RetentionOutcome> {
        let plan = self.plan_retention(policy)?;
        if plan.pruned_snapshot_ids.is_empty() {
            let health = self.repository_health()?;
            let outcome = RetentionOutcome {
                deleted_snapshot_ids: Vec::new(),
                deleted_chunk_ids: Vec::new(),
                reclaimed_bytes: 0,
                health: health.clone(),
            };
            persist_json(
                &self.paths.diagnostic_path("retention-outcome.json"),
                &outcome,
            )?;
            persist_json(
                &self.paths.diagnostic_path("repository-health.json"),
                &health,
            )?;
            return Ok(outcome);
        }

        let snapshot_rows = self.load_active_snapshot_rows()?;
        let snapshot_map: HashMap<_, _> = snapshot_rows
            .into_iter()
            .map(|row| (row.snapshot_id.clone(), row))
            .collect();

        let mut connection = self.connect()?;
        let transaction = connection.transaction()?;
        let deleted_at = store::to_epoch_millis(OffsetDateTime::now_utc());
        let mut zero_ref_chunk_ids = BTreeSet::new();

        for snapshot_id in &plan.pruned_snapshot_ids {
            let chunk_counts = load_snapshot_chunk_counts_from_tx(&transaction, snapshot_id)?;
            transaction.execute(
                "UPDATE snapshots SET deleted_at_ms = ?1 WHERE snapshot_id = ?2",
                params![deleted_at, snapshot_id],
            )?;
            transaction.execute(
                "DELETE FROM snapshots WHERE snapshot_id = ?1",
                params![snapshot_id],
            )?;
            for (chunk_id, count) in chunk_counts {
                transaction.execute(
                    "UPDATE chunks
                     SET ref_count = CASE
                       WHEN ref_count > ?1 THEN ref_count - ?1
                       ELSE 0
                     END
                     WHERE chunk_id = ?2",
                    params![count, chunk_id],
                )?;
                zero_ref_chunk_ids.insert(chunk_id);
            }
        }

        let zero_ref_records = zero_ref_chunk_ids
            .iter()
            .filter_map(|chunk_id| load_zero_ref_chunk_from_tx(&transaction, chunk_id).transpose())
            .collect::<Result<Vec<_>>>()?;

        transaction.commit()?;

        let mut reclaimed_bytes = 0;
        let mut deleted_chunk_ids = Vec::new();
        for chunk in &zero_ref_records {
            if let Some(storage_relpath) = &chunk.storage_relpath {
                let chunk_path = self.paths.root.join(storage_relpath);
                if path_exists(chunk_path.as_path()) {
                    fs::remove_file(chunk_path.as_str())?;
                    reclaimed_bytes += chunk.stored_bytes.unwrap_or(0);
                }
            }
            deleted_chunk_ids.push(chunk.chunk_id.clone());
        }

        let transaction = connection.transaction()?;
        for chunk_id in &deleted_chunk_ids {
            transaction.execute("DELETE FROM chunks WHERE chunk_id = ?1", params![chunk_id])?;
        }
        transaction.commit()?;

        for snapshot_id in &plan.pruned_snapshot_ids {
            if let Some(snapshot) = snapshot_map.get(snapshot_id) {
                let _ = remove_if_exists(self.paths.canonical_manifest_path(snapshot_id).as_path());
                let _ = remove_if_exists(
                    self.paths
                        .device_manifest_path(
                            &DeviceIdentity {
                                device_id: snapshot.device_id.clone(),
                                display_name: String::new(),
                                device_slug: snapshot.device_slug.clone(),
                                platform: String::new(),
                                certificate_fingerprint: None,
                            },
                            snapshot_id,
                        )
                        .as_path(),
                );
            }
        }

        let health = self.repository_health()?;
        let outcome = RetentionOutcome {
            deleted_snapshot_ids: plan.pruned_snapshot_ids,
            deleted_chunk_ids,
            reclaimed_bytes,
            health: health.clone(),
        };
        persist_json(
            &self.paths.diagnostic_path("repository-health.json"),
            &health,
        )?;
        persist_json(
            &self.paths.diagnostic_path("retention-outcome.json"),
            &outcome,
        )?;
        Ok(outcome)
    }

    pub fn scan_integrity(
        &self,
        mode: IntegrityScanMode,
        master_key: &[u8; 32],
    ) -> Result<IntegrityScanReport> {
        let started_at = OffsetDateTime::now_utc();
        let chunks = store::list_stored_chunks(&self.connect()?)?;
        let expected_refs = self.load_chunk_ref_counts()?;
        let active_snapshots = self.load_active_snapshot_rows()?;
        let mut findings = Vec::new();
        let connection = self.connect()?;

        for snapshot in &active_snapshots {
            let manifest_path = self.paths.canonical_manifest_path(&snapshot.snapshot_id);
            if !path_exists(manifest_path.as_path()) {
                findings.push(IntegrityFinding {
                    kind: IntegrityFindingKind::ManifestExportMissing,
                    chunk_id: None,
                    snapshot_id: Some(snapshot.snapshot_id.clone()),
                    path: Some(manifest_path),
                    details: "canonical manifest export is missing".to_owned(),
                });
            }
        }

        for chunk in &chunks {
            let expected = expected_refs.get(&chunk.chunk_id).copied().unwrap_or(0);
            if chunk.ref_count != expected {
                findings.push(IntegrityFinding {
                    kind: IntegrityFindingKind::RefCountMismatch,
                    chunk_id: Some(chunk.chunk_id.clone()),
                    snapshot_id: None,
                    path: chunk.storage_relpath.clone(),
                    details: format!(
                        "stored ref_count {} does not match expected {expected}",
                        chunk.ref_count
                    ),
                });
            }

            match &chunk.storage_relpath {
                Some(storage_relpath) => {
                    let chunk_path = self.paths.root.join(storage_relpath);
                    if !path_exists(chunk_path.as_path()) {
                        findings.push(IntegrityFinding {
                            kind: IntegrityFindingKind::MissingPayload,
                            chunk_id: Some(chunk.chunk_id.clone()),
                            snapshot_id: None,
                            path: Some(chunk_path.clone()),
                            details: "chunk payload file is missing".to_owned(),
                        });
                        store::update_chunk_status(
                            &connection,
                            &chunk.chunk_id,
                            ChunkStatus::MissingPayload,
                            chunk.verified_at,
                        )?;
                        continue;
                    }
                }
                None => {
                    findings.push(IntegrityFinding {
                        kind: IntegrityFindingKind::MissingPayload,
                        chunk_id: Some(chunk.chunk_id.clone()),
                        snapshot_id: None,
                        path: None,
                        details: "chunk payload path is missing".to_owned(),
                    });
                    store::update_chunk_status(
                        &connection,
                        &chunk.chunk_id,
                        ChunkStatus::MissingPayload,
                        chunk.verified_at,
                    )?;
                    continue;
                }
            }

            if mode == IntegrityScanMode::Full {
                match self.read_chunk_record(chunk, master_key) {
                    Ok(_) => {
                        store::update_chunk_status(
                            &connection,
                            &chunk.chunk_id,
                            ChunkStatus::Ready,
                            Some(OffsetDateTime::now_utc()),
                        )?;
                    }
                    Err(error) => {
                        findings.push(IntegrityFinding {
                            kind: integrity_kind_from_error(&error),
                            chunk_id: Some(chunk.chunk_id.clone()),
                            snapshot_id: None,
                            path: chunk.storage_relpath.clone(),
                            details: error.to_string(),
                        });
                        store::update_chunk_status(
                            &connection,
                            &chunk.chunk_id,
                            ChunkStatus::Corrupt,
                            chunk.verified_at,
                        )?;
                    }
                }
            }
        }

        let orphan_files = self.find_orphan_chunk_files(&chunks)?;
        for orphan in &orphan_files {
            findings.push(IntegrityFinding {
                kind: IntegrityFindingKind::OrphanChunkFile,
                chunk_id: chunk_id_from_path(orphan.as_path()),
                snapshot_id: None,
                path: Some(orphan.clone()),
                details: "chunk payload file exists without a matching database record".to_owned(),
            });
        }

        let health = self.repository_health()?;
        let report = IntegrityScanReport {
            mode,
            started_at,
            completed_at: OffsetDateTime::now_utc(),
            checked_chunk_count: chunks.len() as u32,
            orphan_chunk_files: orphan_files.len() as u32,
            findings,
            health: health.clone(),
        };
        persist_integrity_report(self, &report)?;
        persist_json(
            &self.paths.diagnostic_path("repository-health.json"),
            &health,
        )?;
        Ok(report)
    }

    pub fn repository_health(&self) -> Result<RepositoryHealthReport> {
        let connection = self.connect()?;
        let summary = store::load_repository_summary(&connection, &self.paths.root)?;
        let logical_bytes = connection.query_row(
            "SELECT COALESCE(SUM(total_bytes), 0)
             FROM snapshots
             WHERE deleted_at_ms IS NULL",
            [],
            |row| row.get::<_, u64>(0),
        )?;
        let chunk_count = connection.query_row("SELECT COUNT(*) FROM chunks", [], |row| {
            row.get::<_, u32>(0)
        })?;
        let missing_payload_chunks = connection.query_row(
            "SELECT COUNT(*) FROM chunks WHERE status = 'missing_payload'",
            [],
            |row| row.get::<_, u32>(0),
        )?;
        let corrupt_chunks = connection.query_row(
            "SELECT COUNT(*) FROM chunks WHERE status = 'corrupt'",
            [],
            |row| row.get::<_, u32>(0),
        )?;
        let last_integrity_scan_at = connection
            .query_row(
                "SELECT completed_at_ms
                 FROM integrity_runs
                 ORDER BY completed_at_ms DESC
                 LIMIT 1",
                [],
                |row| row.get::<_, i64>(0),
            )
            .optional()?
            .map(store::from_epoch_millis)
            .transpose()?;
        let stored_chunks = store::list_stored_chunks(&connection)?;
        let dedupe_saved_bytes = stored_chunks.iter().fold(0_u64, |acc, chunk| {
            acc.saturating_add(
                chunk
                    .plaintext_bytes
                    .saturating_mul(chunk.ref_count.saturating_sub(1)),
            )
        });
        let physical_bytes = self.chunk_pool_physical_bytes()?;
        let orphan_chunk_files = self.find_orphan_chunk_files(&stored_chunks)?.len() as u32;
        let quota_percent_used = summary
            .max_repository_bytes
            .and_then(|limit| {
                if limit == 0 {
                    None
                } else {
                    Some(((physical_bytes as f64 / limit as f64) * 100.0).round() as u32)
                }
            })
            .unwrap_or(0);
        let status = if corrupt_chunks > 0 {
            RepositoryHealthState::Unhealthy
        } else if missing_payload_chunks > 0 || orphan_chunk_files > 0 {
            RepositoryHealthState::Degraded
        } else {
            RepositoryHealthState::Healthy
        };

        Ok(RepositoryHealthReport {
            status,
            logical_bytes,
            physical_bytes,
            dedupe_saved_bytes,
            device_count: summary.device_count,
            snapshot_count: summary.snapshot_count,
            chunk_count,
            missing_payload_chunks,
            corrupt_chunks,
            orphan_chunk_files,
            quota_percent_used,
            last_integrity_scan_at,
        })
    }

    fn verify_existing_chunk_metadata(
        &self,
        chunk: &StoredChunkRecord,
        digest: &[u8],
        plaintext_bytes: u64,
    ) -> Result<()> {
        if chunk.digest != digest {
            return Err(BackupError::InvalidContract(
                "existing chunk digest does not match plaintext".to_owned(),
            ));
        }
        if chunk.plaintext_bytes != plaintext_bytes {
            return Err(BackupError::InvalidContract(
                "existing chunk length does not match plaintext".to_owned(),
            ));
        }
        if chunk.nonce.as_ref().is_none_or(Vec::is_empty) {
            return Err(BackupError::InvalidContract(
                "existing chunk nonce is missing".to_owned(),
            ));
        }
        if chunk.storage_relpath.is_none() {
            return Err(BackupError::InvalidContract(
                "existing chunk storage path is missing".to_owned(),
            ));
        }
        Ok(())
    }

    fn verify_snapshot_chunk(
        &self,
        stored: &StoredChunkRecord,
        manifest_chunk: &ChunkDescriptor,
    ) -> Result<()> {
        if stored.status != ChunkStatus::Ready {
            return Err(BackupError::InvalidContract(format!(
                "chunk {} is not ready for snapshot commit",
                manifest_chunk.chunk_id
            )));
        }
        if stored.digest != manifest_chunk.digest {
            return Err(BackupError::InvalidContract(format!(
                "chunk {} digest does not match stored metadata",
                manifest_chunk.chunk_id
            )));
        }
        if stored.plaintext_bytes != manifest_chunk.length {
            return Err(BackupError::InvalidContract(format!(
                "chunk {} length does not match stored metadata",
                manifest_chunk.chunk_id
            )));
        }
        if stored.compression != manifest_chunk.compression {
            return Err(BackupError::InvalidContract(format!(
                "chunk {} compression does not match stored metadata",
                manifest_chunk.chunk_id
            )));
        }
        match &stored.nonce {
            Some(nonce) if nonce == &manifest_chunk.nonce => {}
            Some(_) => {
                return Err(BackupError::InvalidContract(format!(
                    "chunk {} nonce does not match stored metadata",
                    manifest_chunk.chunk_id
                )));
            }
            None => {
                return Err(BackupError::InvalidContract(format!(
                    "chunk {} nonce is missing",
                    manifest_chunk.chunk_id
                )));
            }
        }
        if let Some(storage_relpath) = &stored.storage_relpath {
            let chunk_path = self.paths.root.join(storage_relpath);
            if !path_exists(chunk_path.as_path()) {
                return Err(BackupError::InvalidContract(format!(
                    "chunk {} payload file is missing",
                    manifest_chunk.chunk_id
                )));
            }
        } else {
            return Err(BackupError::InvalidContract(format!(
                "chunk {} storage path is missing",
                manifest_chunk.chunk_id
            )));
        }
        Ok(())
    }

    fn read_chunk_record(
        &self,
        chunk: &StoredChunkRecord,
        master_key: &[u8; 32],
    ) -> Result<Vec<u8>> {
        let storage_relpath =
            chunk
                .storage_relpath
                .as_ref()
                .ok_or(BackupError::ChunkIntegrity {
                    chunk_id: chunk.chunk_id.clone(),
                })?;
        let chunk_path = self.paths.root.join(storage_relpath);
        if !path_exists(chunk_path.as_path()) {
            return Err(BackupError::ChunkIntegrity {
                chunk_id: chunk.chunk_id.clone(),
            });
        }
        let ciphertext = fs::read(chunk_path.as_str())?;
        let nonce = chunk.nonce.as_ref().ok_or(BackupError::ChunkIntegrity {
            chunk_id: chunk.chunk_id.clone(),
        })?;
        let decrypted = decrypt_chunk(master_key, &ciphertext, nonce).map_err(|_| {
            BackupError::ChunkIntegrity {
                chunk_id: chunk.chunk_id.clone(),
            }
        })?;
        let plaintext = decompress_payload(
            chunk.compression,
            &decrypted,
            chunk.plaintext_bytes as usize,
        )
        .map_err(|_| BackupError::ChunkIntegrity {
            chunk_id: chunk.chunk_id.clone(),
        })?;
        let (chunk_id, digest) = chunk_identity(&plaintext);
        if chunk_id != chunk.chunk_id || digest != chunk.digest {
            return Err(BackupError::ChunkIntegrity {
                chunk_id: chunk.chunk_id.clone(),
            });
        }
        Ok(plaintext)
    }

    fn load_active_snapshot_rows(&self) -> Result<Vec<SnapshotRetentionRow>> {
        let connection = self.connect()?;
        let mut statement = connection.prepare(
            "SELECT s.snapshot_id, s.device_id, d.device_slug, s.created_at_ms, s.pinned
             FROM snapshots s
             INNER JOIN devices d ON d.device_id = s.device_id
             WHERE s.deleted_at_ms IS NULL
             ORDER BY s.created_at_ms DESC, s.snapshot_id DESC",
        )?;
        statement
            .query_map([], |row| {
                Ok(SnapshotRetentionRow {
                    snapshot_id: row.get(0)?,
                    device_id: row.get(1)?,
                    device_slug: row.get(2)?,
                    created_at: store::from_epoch_millis_sql(row.get(3)?)?,
                    pinned: row.get::<_, bool>(4)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(Into::into)
    }

    fn load_chunk_ref_counts(&self) -> Result<HashMap<String, u64>> {
        let connection = self.connect()?;
        let mut statement = connection.prepare(
            "SELECT chunk_id, COUNT(*)
             FROM snapshot_file_chunks
             GROUP BY chunk_id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, u64>(1)?))
        })?;
        let mut counts = HashMap::new();
        for row in rows {
            let (chunk_id, count) = row?;
            counts.insert(chunk_id, count);
        }
        Ok(counts)
    }

    fn load_chunk_sizes(&self) -> Result<HashMap<String, u64>> {
        let connection = self.connect()?;
        let mut statement =
            connection.prepare("SELECT chunk_id, COALESCE(stored_bytes, 0) FROM chunks")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, u64>(1)?))
        })?;
        let mut sizes = HashMap::new();
        for row in rows {
            let (chunk_id, stored_bytes) = row?;
            sizes.insert(chunk_id, stored_bytes);
        }
        Ok(sizes)
    }

    fn load_snapshot_chunk_reference_counts(
        &self,
        snapshot_id: &str,
    ) -> Result<HashMap<String, u64>> {
        let connection = self.connect()?;
        let mut statement = connection.prepare(
            "SELECT chunk_id, COUNT(*)
             FROM snapshot_file_chunks
             WHERE snapshot_id = ?1
             GROUP BY chunk_id",
        )?;
        let rows = statement.query_map(params![snapshot_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, u64>(1)?))
        })?;
        let mut counts = HashMap::new();
        for row in rows {
            let (chunk_id, count) = row?;
            counts.insert(chunk_id, count);
        }
        Ok(counts)
    }

    fn estimate_reclaimed_bytes(&self, snapshot_ids: &[String]) -> Result<u64> {
        let mut remaining_refs = self.load_chunk_ref_counts()?;
        let chunk_sizes = self.load_chunk_sizes()?;
        let mut reclaimed = 0;
        for snapshot_id in snapshot_ids {
            reclaimed += estimate_snapshot_reclaim(
                &self.load_snapshot_chunk_reference_counts(snapshot_id)?,
                &mut remaining_refs,
                &chunk_sizes,
            );
        }
        Ok(reclaimed)
    }

    fn chunk_pool_physical_bytes(&self) -> Result<u64> {
        let mut total: u64 = 0;
        if !path_exists(self.paths.chunk_pool.as_path()) {
            return Ok(0);
        }
        for entry in WalkDir::new(self.paths.chunk_pool.as_str()) {
            let entry = entry.map_err(|error| BackupError::Io(std::io::Error::other(error)))?;
            if entry.file_type().is_file() {
                let metadata = entry
                    .metadata()
                    .map_err(|error| BackupError::Io(std::io::Error::other(error)))?;
                total = total.saturating_add(metadata.len());
            }
        }
        Ok(total)
    }

    fn find_orphan_chunk_files(&self, chunks: &[StoredChunkRecord]) -> Result<Vec<Utf8PathBuf>> {
        let known_paths: BTreeSet<_> = chunks
            .iter()
            .filter_map(|chunk| chunk.storage_relpath.clone())
            .collect();
        let mut orphans = Vec::new();
        if !path_exists(self.paths.chunk_pool.as_path()) {
            return Ok(orphans);
        }
        for entry in WalkDir::new(self.paths.chunk_pool.as_str()) {
            let entry = entry.map_err(|error| BackupError::Io(std::io::Error::other(error)))?;
            if !entry.file_type().is_file() {
                continue;
            }
            let path = Utf8PathBuf::from_path_buf(entry.path().to_path_buf()).map_err(|path| {
                BackupError::InvalidContract(format!(
                    "chunk pool path must be valid utf-8: {}",
                    path.display()
                ))
            })?;
            let relpath = path.strip_prefix(&self.paths.root).map_err(|error| {
                BackupError::InvalidContract(format!("invalid chunk pool path: {error}"))
            })?;
            if !known_paths.contains(relpath) {
                orphans.push(path);
            }
        }
        Ok(orphans)
    }
}

#[derive(Debug, Clone, Copy)]
enum BucketKind {
    Daily,
    Weekly,
    Monthly,
}

fn keep_period_buckets(
    snapshots: &[SnapshotRetentionRow],
    keep: &mut BTreeSet<String>,
    limit: Option<u32>,
    bucket_kind: BucketKind,
) {
    let Some(limit) = limit.map(|value| value as usize) else {
        return;
    };

    let mut buckets = BTreeSet::new();
    for snapshot in snapshots {
        let key = match bucket_kind {
            BucketKind::Daily => format!("{}", snapshot.created_at.date()),
            BucketKind::Weekly => {
                let (year, week, _) = snapshot.created_at.date().to_iso_week_date();
                format!("{year}-{week:02}")
            }
            BucketKind::Monthly => format!(
                "{}-{:02}",
                snapshot.created_at.year(),
                snapshot.created_at.month() as u8
            ),
        };
        if buckets.insert(key) {
            keep.insert(snapshot.snapshot_id.clone());
        }
        if buckets.len() >= limit {
            break;
        }
    }
}

fn estimate_snapshot_reclaim(
    chunk_counts: &HashMap<String, u64>,
    remaining_refs: &mut HashMap<String, u64>,
    chunk_sizes: &HashMap<String, u64>,
) -> u64 {
    let mut reclaimed: u64 = 0;
    for (chunk_id, count) in chunk_counts {
        if let Some(remaining) = remaining_refs.get_mut(chunk_id) {
            if *remaining <= *count {
                reclaimed = reclaimed.saturating_add(*chunk_sizes.get(chunk_id).unwrap_or(&0));
                *remaining = 0;
            } else {
                *remaining -= *count;
            }
        }
    }
    reclaimed
}

fn sign_manifest(manifest: &SnapshotManifest, master_key: &[u8; 32]) -> Vec<u8> {
    let mut signing_manifest = manifest.clone();
    signing_manifest.signature = None;
    let proto_manifest: proto::SnapshotManifest = signing_manifest.into();
    manifest_mac(master_key, &proto_manifest.encode_to_vec())
}

fn persist_integrity_report(repository: &Repository, report: &IntegrityScanReport) -> Result<()> {
    let connection = repository.connect()?;
    let run_id = Uuid::now_v7().to_string();
    connection.execute(
        "INSERT INTO integrity_runs (
           run_id, mode, status, started_at_ms, completed_at_ms, finding_count
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            &run_id,
            match report.mode {
                IntegrityScanMode::Quick => "quick",
                IntegrityScanMode::Full => "full",
            },
            match report.health.status {
                RepositoryHealthState::Healthy => "healthy",
                RepositoryHealthState::Degraded => "degraded",
                RepositoryHealthState::Unhealthy => "unhealthy",
            },
            store::to_epoch_millis(report.started_at),
            store::to_epoch_millis(report.completed_at),
            report.findings.len() as u32,
        ],
    )?;

    for finding in &report.findings {
        connection.execute(
            "INSERT INTO integrity_findings (
               run_id, kind, chunk_id, snapshot_id, path, details
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                &run_id,
                format!("{:?}", finding.kind),
                finding.chunk_id.clone(),
                finding.snapshot_id.clone(),
                finding.path.as_ref().map(|path| path.as_str().to_owned()),
                &finding.details,
            ],
        )?;
    }
    persist_json(
        &repository
            .paths
            .diagnostic_path("integrity-scan-latest.json"),
        report,
    )
}

fn persist_json<T: serde::Serialize>(path: &Utf8Path, value: &T) -> Result<()> {
    if let Some(parent) = path.parent() {
        bootstrap::create_dir(parent)?;
    }
    let temp_path = path.with_extension(format!("{}.tmp", Uuid::now_v7()));
    fs::write(temp_path.as_str(), serde_json::to_vec_pretty(value)?)?;
    if path_exists(path) {
        fs::remove_file(path.as_str())?;
    }
    fs::rename(temp_path.as_str(), path.as_str())?;
    Ok(())
}

fn publish_atomic_file(temp_path: &Utf8Path, final_path: &Utf8Path) -> Result<()> {
    if let Some(parent) = final_path.parent() {
        bootstrap::create_dir(parent)?;
    }
    if path_exists(final_path) {
        fs::remove_file(temp_path.as_str())?;
        return Ok(());
    }
    fs::rename(temp_path.as_str(), final_path.as_str())?;
    Ok(())
}

fn remove_if_exists(path: &Utf8Path) -> std::io::Result<()> {
    if path_exists(path) {
        fs::remove_file(path.as_str())
    } else {
        Ok(())
    }
}

fn integrity_kind_from_error(error: &BackupError) -> IntegrityFindingKind {
    match error {
        BackupError::ChunkIntegrity { .. } => IntegrityFindingKind::DigestMismatch,
        BackupError::Crypto(_) => IntegrityFindingKind::DecryptFailed,
        BackupError::Io(_) => IntegrityFindingKind::MissingPayload,
        _ => IntegrityFindingKind::MetadataMismatch,
    }
}

fn chunk_id_from_path(path: &Utf8Path) -> Option<String> {
    path.file_stem().map(str::to_owned)
}

fn load_snapshot_chunk_counts_from_tx(
    connection: &rusqlite::Transaction<'_>,
    snapshot_id: &str,
) -> Result<HashMap<String, u64>> {
    let mut statement = connection.prepare(
        "SELECT chunk_id, COUNT(*)
         FROM snapshot_file_chunks
         WHERE snapshot_id = ?1
         GROUP BY chunk_id",
    )?;
    let rows = statement.query_map(params![snapshot_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, u64>(1)?))
    })?;
    let mut counts = HashMap::new();
    for row in rows {
        let (chunk_id, count) = row?;
        counts.insert(chunk_id, count);
    }
    Ok(counts)
}

fn load_zero_ref_chunk_from_tx(
    connection: &rusqlite::Transaction<'_>,
    chunk_id: &str,
) -> Result<Option<StoredChunkRecord>> {
    connection
        .query_row(
            "SELECT chunk_id, digest, plaintext_bytes, stored_bytes, storage_relpath, nonce,
                    compression, ref_count, status, created_at_ms, verified_at_ms
             FROM chunks
             WHERE chunk_id = ?1 AND ref_count = 0",
            params![chunk_id],
            |row| {
                Ok(StoredChunkRecord {
                    chunk_id: row.get(0)?,
                    digest: row.get(1)?,
                    plaintext_bytes: row.get(2)?,
                    stored_bytes: row.get(3)?,
                    storage_relpath: row.get::<_, Option<String>>(4)?.map(Utf8PathBuf::from),
                    nonce: {
                        let nonce = row.get::<_, Vec<u8>>(5)?;
                        if nonce.is_empty() { None } else { Some(nonce) }
                    },
                    compression: store_compression_from_row(row, 6)?,
                    ref_count: row.get(7)?,
                    status: store_chunk_status_from_row(row, 8)?,
                    created_at: store::from_epoch_millis_sql(row.get(9)?)?,
                    verified_at: row
                        .get::<_, Option<i64>>(10)?
                        .map(store::from_epoch_millis_sql)
                        .transpose()?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
}

fn store_compression_from_row(
    row: &rusqlite::Row<'_>,
    index: usize,
) -> rusqlite::Result<crate::types::CompressionKind> {
    match row.get::<_, i64>(index)? {
        0 => Ok(crate::types::CompressionKind::None),
        1 => Ok(crate::types::CompressionKind::Zstd),
        _ => Err(rusqlite::Error::FromSqlConversionFailure(
            index,
            rusqlite::types::Type::Integer,
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "invalid compression kind",
            )),
        )),
    }
}

fn store_chunk_status_from_row(
    row: &rusqlite::Row<'_>,
    index: usize,
) -> rusqlite::Result<ChunkStatus> {
    match row.get::<_, String>(index)?.as_str() {
        "ready" => Ok(ChunkStatus::Ready),
        "missing_payload" => Ok(ChunkStatus::MissingPayload),
        "corrupt" => Ok(ChunkStatus::Corrupt),
        _ => Err(rusqlite::Error::FromSqlConversionFailure(
            index,
            rusqlite::types::Type::Text,
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "invalid chunk status",
            )),
        )),
    }
}
