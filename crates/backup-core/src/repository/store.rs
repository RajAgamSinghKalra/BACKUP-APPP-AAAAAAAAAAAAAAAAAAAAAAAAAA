use camino::{Utf8Path, Utf8PathBuf};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    BackupError, Result,
    types::{
        BackupScope, BackupSession, BackupSessionState, ChunkDescriptor, ChunkStatus,
        CompressionKind, DeviceIdentity, DevicePolicy, FileEntry, IdlePolicy, PairingRecord,
        RemoteEndpointRecord, RepositorySummary, RepositorySystemState, RestoreJob,
        RestoreJobStatus, SnapshotManifest, StoredChunkRecord,
    },
};

pub(super) fn load_repository_state(
    connection: &Connection,
    repository_root: &Utf8Path,
) -> Result<RepositorySystemState> {
    let row = connection
        .query_row(
            "SELECT repository_id, created_at_ms, volume_guid, drive_label, max_repository_bytes,
                    telemetry_opt_in
             FROM repository_state
             LIMIT 1",
            [],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<u64>>(4)?,
                    row.get::<_, bool>(5)?,
                ))
            },
        )
        .optional()?
        .ok_or(BackupError::MissingSystemConfig)?;

    Ok(RepositorySystemState {
        repository_id: row.0,
        created_at: from_epoch_millis(row.1)?,
        config: crate::types::RepositoryConfig {
            volume_guid: row.2,
            drive_label: row.3,
            repository_root: repository_root.to_path_buf(),
            max_repository_bytes: row.4,
            telemetry_opt_in: row.5,
        },
    })
}

pub(super) fn load_repository_summary(
    connection: &Connection,
    repository_root: &Utf8Path,
) -> Result<RepositorySummary> {
    let state = load_repository_state(connection, repository_root)?;
    let device_count = connection.query_row("SELECT COUNT(*) FROM devices", [], |row| {
        row.get::<_, i64>(0)
    })?;
    let snapshot_count = connection.query_row(
        "SELECT COUNT(*) FROM snapshots WHERE deleted_at_ms IS NULL",
        [],
        |row| row.get::<_, i64>(0),
    )?;
    Ok(RepositorySummary {
        repository_id: state.repository_id,
        repository_root: repository_root.to_path_buf(),
        volume_guid: state.config.volume_guid,
        drive_label: state.config.drive_label,
        max_repository_bytes: state.config.max_repository_bytes,
        telemetry_opt_in: state.config.telemetry_opt_in,
        created_at: state.created_at,
        device_count: device_count as u32,
        snapshot_count: snapshot_count as u32,
    })
}

pub(super) fn list_devices(connection: &Connection) -> Result<Vec<DeviceIdentity>> {
    let mut statement = connection.prepare(
        "SELECT device_id, display_name, device_slug, platform, certificate_fingerprint
         FROM devices
         ORDER BY display_name ASC",
    )?;
    statement
        .query_map([], map_device_row)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

pub(super) fn load_device(
    connection: &Connection,
    device_id: &str,
) -> Result<Option<DeviceIdentity>> {
    connection
        .query_row(
            "SELECT device_id, display_name, device_slug, platform, certificate_fingerprint
             FROM devices WHERE device_id = ?1",
            params![device_id],
            map_device_row,
        )
        .optional()
        .map_err(Into::into)
}

pub(super) fn upsert_device_policy(
    connection: &mut Connection,
    policy: &DevicePolicy,
) -> Result<DevicePolicy> {
    let transaction = connection.transaction()?;
    upsert_device(&transaction, &policy.device)?;
    transaction.execute(
        "INSERT INTO device_policies (device_id, scopes_json, idle_policy_json, updated_at_ms)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(device_id) DO UPDATE SET
           scopes_json = excluded.scopes_json,
           idle_policy_json = excluded.idle_policy_json,
           updated_at_ms = excluded.updated_at_ms",
        params![
            &policy.device.device_id,
            serialize_json(&policy.scopes)?,
            serialize_json(&policy.idle_policy)?,
            to_epoch_millis(policy.updated_at),
        ],
    )?;
    transaction.commit()?;
    load_device_policy(connection, &policy.device.device_id)?
        .ok_or(BackupError::NotFound("device policy"))
}

pub(super) fn load_device_policy(
    connection: &Connection,
    device_id: &str,
) -> Result<Option<DevicePolicy>> {
    connection
        .query_row(
            "SELECT scopes_json, idle_policy_json, updated_at_ms
             FROM device_policies
             WHERE device_id = ?1",
            params![device_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )
        .optional()?
        .map(|(scopes_json, idle_policy_json, updated_at_ms)| {
            Ok(DevicePolicy {
                device: load_device(connection, device_id)?
                    .ok_or(BackupError::NotFound("device"))?,
                scopes: deserialize_json(scopes_json)?,
                idle_policy: deserialize_json(idle_policy_json)?,
                updated_at: from_epoch_millis(updated_at_ms)?,
            })
        })
        .transpose()
}

pub(super) fn start_backup_session(
    connection: &mut Connection,
    device: &DeviceIdentity,
    scopes: Vec<BackupScope>,
    proposed_idle_policy: Option<IdlePolicy>,
) -> Result<BackupSession> {
    let transaction = connection.transaction()?;
    upsert_device(&transaction, device)?;
    let policy = load_device_policy_from_tx(&transaction, &device.device_id)?;
    let effective_scopes = if scopes.is_empty() {
        policy
            .as_ref()
            .map(|existing| existing.scopes.clone())
            .unwrap_or_default()
    } else {
        scopes
    };
    let effective_idle_policy = policy
        .as_ref()
        .map(|existing| existing.idle_policy.clone())
        .or(proposed_idle_policy)
        .unwrap_or_default();
    let now = OffsetDateTime::now_utc();
    let session_id = Uuid::now_v7().to_string();

    transaction.execute(
        "INSERT INTO backup_sessions (
           session_id, device_id, state, effective_idle_policy_json, created_at_ms, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            &session_id,
            &device.device_id,
            BackupSessionState::Open as i64,
            serialize_json(&effective_idle_policy)?,
            to_epoch_millis(now),
            to_epoch_millis(now),
        ],
    )?;
    insert_scopes(
        &transaction,
        "session_scopes",
        "session_id",
        &session_id,
        &effective_scopes,
    )?;
    transaction.commit()?;
    load_backup_session(connection, &session_id)?.ok_or(BackupError::NotFound("backup session"))
}

pub(super) fn load_backup_session(
    connection: &Connection,
    session_id: &str,
) -> Result<Option<BackupSession>> {
    connection
        .query_row(
            "SELECT device_id, state, effective_idle_policy_json, created_at_ms, updated_at_ms
             FROM backup_sessions
             WHERE session_id = ?1",
            params![session_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            },
        )
        .optional()?
        .map(
            |(device_id, state, idle_policy_json, created_at_ms, updated_at_ms)| {
                Ok(BackupSession {
                    session_id: session_id.to_owned(),
                    device: load_device(connection, &device_id)?
                        .ok_or(BackupError::NotFound("device"))?,
                    scopes: load_scopes(connection, "session_scopes", "session_id", session_id)?,
                    state: backup_session_state_from_i64(state)?,
                    effective_idle_policy: deserialize_json(idle_policy_json)?,
                    created_at: from_epoch_millis(created_at_ms)?,
                    updated_at: from_epoch_millis(updated_at_ms)?,
                })
            },
        )
        .transpose()
}

fn load_backup_session_from_tx(
    connection: &Transaction<'_>,
    session_id: &str,
) -> Result<Option<BackupSession>> {
    connection
        .query_row(
            "SELECT device_id, state, effective_idle_policy_json, created_at_ms, updated_at_ms
             FROM backup_sessions
             WHERE session_id = ?1",
            params![session_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            },
        )
        .optional()?
        .map(
            |(device_id, state, idle_policy_json, created_at_ms, updated_at_ms)| {
                Ok(BackupSession {
                    session_id: session_id.to_owned(),
                    device: load_device_from_tx(connection, &device_id)?
                        .ok_or(BackupError::NotFound("device"))?,
                    scopes: load_scopes_from_tx(
                        connection,
                        "session_scopes",
                        "session_id",
                        session_id,
                    )?,
                    state: backup_session_state_from_i64(state)?,
                    effective_idle_policy: deserialize_json(idle_policy_json)?,
                    created_at: from_epoch_millis(created_at_ms)?,
                    updated_at: from_epoch_millis(updated_at_ms)?,
                })
            },
        )
        .transpose()
}

pub(super) fn cancel_backup_session(
    connection: &Connection,
    session_id: &str,
) -> Result<BackupSession> {
    let rows = connection.execute(
        "UPDATE backup_sessions SET state = ?1, updated_at_ms = ?2 WHERE session_id = ?3",
        params![
            BackupSessionState::Canceled as i64,
            to_epoch_millis(OffsetDateTime::now_utc()),
            session_id,
        ],
    )?;
    if rows == 0 {
        return Err(BackupError::NotFound("backup session"));
    }
    load_backup_session(connection, session_id)?.ok_or(BackupError::NotFound("backup session"))
}

pub(super) fn to_epoch_millis(value: OffsetDateTime) -> i64 {
    (value.unix_timestamp_nanos() / 1_000_000) as i64
}

pub(super) fn from_epoch_millis(value: i64) -> Result<OffsetDateTime> {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(value) * 1_000_000).map_err(|error| {
        BackupError::InvalidContract(format!("invalid epoch millis {value}: {error}"))
    })
}

pub(super) fn from_epoch_millis_sql(value: i64) -> rusqlite::Result<OffsetDateTime> {
    from_epoch_millis(value).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            0,
            rusqlite::types::Type::Integer,
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                error.to_string(),
            )),
        )
    })
}

pub(super) fn serialize_json<T: serde::Serialize>(value: &T) -> Result<String> {
    serde_json::to_string(value).map_err(Into::into)
}

pub(super) fn deserialize_json<T: serde::de::DeserializeOwned>(value: String) -> Result<T> {
    serde_json::from_str(&value).map_err(Into::into)
}

pub(super) fn backfill_chunk_storage_metadata(connection: &Transaction<'_>) -> Result<()> {
    connection.execute_batch(
        r#"
UPDATE chunks
SET
  plaintext_bytes = COALESCE(plaintext_bytes, length_bytes),
  ref_count = (
    SELECT COUNT(*)
    FROM snapshot_file_chunks
    WHERE snapshot_file_chunks.chunk_id = chunks.chunk_id
  ),
  status = CASE
    WHEN storage_relpath IS NULL OR storage_relpath = '' THEN 'missing_payload'
    ELSE status
  END;
"#,
    )?;
    Ok(())
}

fn map_device_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<DeviceIdentity> {
    Ok(DeviceIdentity {
        device_id: row.get(0)?,
        display_name: row.get(1)?,
        device_slug: row.get(2)?,
        platform: row.get(3)?,
        certificate_fingerprint: row.get(4)?,
    })
}

fn upsert_device(connection: &Transaction<'_>, device: &DeviceIdentity) -> Result<()> {
    connection.execute(
        "INSERT INTO devices (
           device_id, display_name, device_slug, platform, certificate_fingerprint
         ) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(device_id) DO UPDATE SET
           display_name = excluded.display_name,
           device_slug = excluded.device_slug,
           platform = excluded.platform,
           certificate_fingerprint = excluded.certificate_fingerprint",
        params![
            &device.device_id,
            &device.display_name,
            &device.device_slug,
            &device.platform,
            device.certificate_fingerprint.clone(),
        ],
    )?;
    Ok(())
}

fn load_device_from_tx(
    connection: &Transaction<'_>,
    device_id: &str,
) -> Result<Option<DeviceIdentity>> {
    connection
        .query_row(
            "SELECT device_id, display_name, device_slug, platform, certificate_fingerprint
             FROM devices WHERE device_id = ?1",
            params![device_id],
            map_device_row,
        )
        .optional()
        .map_err(Into::into)
}

fn load_device_policy_from_tx(
    connection: &Transaction<'_>,
    device_id: &str,
) -> Result<Option<DevicePolicy>> {
    connection
        .query_row(
            "SELECT scopes_json, idle_policy_json, updated_at_ms
             FROM device_policies
             WHERE device_id = ?1",
            params![device_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )
        .optional()?
        .map(|(scopes_json, idle_policy_json, updated_at_ms)| {
            Ok(DevicePolicy {
                device: load_device_from_tx(connection, device_id)?
                    .ok_or(BackupError::NotFound("device"))?,
                scopes: deserialize_json(scopes_json)?,
                idle_policy: deserialize_json(idle_policy_json)?,
                updated_at: from_epoch_millis(updated_at_ms)?,
            })
        })
        .transpose()
}

fn insert_scopes(
    connection: &Transaction<'_>,
    table_name: &str,
    key_column: &str,
    key_value: &str,
    scopes: &[BackupScope],
) -> Result<()> {
    for (ordinal, scope) in scopes.iter().enumerate() {
        let sql = format!(
            "INSERT INTO {table_name} ({key_column}, ordinal, scope_json) VALUES (?1, ?2, ?3)"
        );
        connection.execute(
            &sql,
            params![key_value, ordinal as i64, serialize_json(scope)?],
        )?;
    }
    Ok(())
}

fn load_scopes(
    connection: &Connection,
    table_name: &str,
    key_column: &str,
    key_value: &str,
) -> Result<Vec<BackupScope>> {
    let sql =
        format!("SELECT scope_json FROM {table_name} WHERE {key_column} = ?1 ORDER BY ordinal ASC");
    let mut statement = connection.prepare(&sql)?;
    statement
        .query_map(params![key_value], |row| row.get::<_, String>(0))?
        .map(|result| deserialize_json(result?))
        .collect()
}

fn load_scopes_from_tx(
    connection: &Transaction<'_>,
    table_name: &str,
    key_column: &str,
    key_value: &str,
) -> Result<Vec<BackupScope>> {
    let sql =
        format!("SELECT scope_json FROM {table_name} WHERE {key_column} = ?1 ORDER BY ordinal ASC");
    let mut statement = connection.prepare(&sql)?;
    statement
        .query_map(params![key_value], |row| row.get::<_, String>(0))?
        .map(|result| deserialize_json(result?))
        .collect()
}

fn backup_session_state_from_i64(value: i64) -> Result<BackupSessionState> {
    match value {
        0 => Ok(BackupSessionState::Open),
        1 => Ok(BackupSessionState::Committed),
        2 => Ok(BackupSessionState::Canceled),
        _ => Err(BackupError::InvalidContract(format!(
            "invalid backup session state value {value}"
        ))),
    }
}

pub(super) fn commit_snapshot(
    connection: &mut Connection,
    session_id: &str,
    manifest: &SnapshotManifest,
) -> Result<SnapshotManifest> {
    let transaction = connection.transaction()?;
    let session = load_backup_session_from_tx(&transaction, session_id)?
        .ok_or(BackupError::NotFound("backup session"))?;
    if session.device.device_id != manifest.device.device_id {
        return Err(BackupError::InvalidContract(
            "snapshot device does not match backup session".to_owned(),
        ));
    }

    upsert_device(&transaction, &manifest.device)?;
    transaction.execute(
        "UPDATE backup_sessions SET state = ?1, updated_at_ms = ?2 WHERE session_id = ?3",
        params![
            BackupSessionState::Committed as i64,
            to_epoch_millis(OffsetDateTime::now_utc()),
            session_id,
        ],
    )?;
    transaction.execute(
        "INSERT INTO snapshots (
           snapshot_id, repository_id, device_id, scopes_json, total_bytes, created_at_ms,
           manifest_version, signature
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            &manifest.snapshot_id,
            &manifest.repository_id,
            &manifest.device.device_id,
            serialize_json(&manifest.scopes)?,
            manifest.total_bytes,
            to_epoch_millis(manifest.created_at),
            manifest.manifest_version,
            manifest.signature.clone(),
        ],
    )?;

    for chunk in &manifest.chunks {
        transaction.execute(
            "INSERT INTO chunks (
               chunk_id, offset_bytes, length_bytes, digest, nonce, compression
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(chunk_id) DO NOTHING",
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

    for (file_index, file) in manifest.files.iter().enumerate() {
        transaction.execute(
            "INSERT INTO snapshot_files (
               snapshot_id, relative_path, original_size, file_index
             ) VALUES (?1, ?2, ?3, ?4)",
            params![
                &manifest.snapshot_id,
                file.relative_path.as_str(),
                file.original_size,
                file_index as i64,
            ],
        )?;
        for (ordinal, chunk_id) in file.chunk_ids.iter().enumerate() {
            transaction.execute(
                "INSERT INTO snapshot_file_chunks (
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

    transaction.commit()?;
    load_snapshot(connection, &manifest.snapshot_id)?.ok_or(BackupError::NotFound("snapshot"))
}

pub(super) fn list_snapshots(
    connection: &Connection,
    device_id: &str,
) -> Result<Vec<SnapshotManifest>> {
    let mut statement = connection.prepare(
        "SELECT snapshot_id
         FROM snapshots
         WHERE device_id = ?1 AND deleted_at_ms IS NULL
         ORDER BY created_at_ms DESC",
    )?;
    let snapshot_ids = statement
        .query_map(params![device_id], |row| row.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    snapshot_ids
        .into_iter()
        .map(|snapshot_id| {
            load_snapshot(connection, &snapshot_id)?.ok_or(BackupError::NotFound("snapshot"))
        })
        .collect()
}

pub(super) fn load_snapshot(
    connection: &Connection,
    snapshot_id: &str,
) -> Result<Option<SnapshotManifest>> {
    connection
        .query_row(
            "SELECT repository_id, device_id, scopes_json, total_bytes, created_at_ms, manifest_version, signature
             FROM snapshots
             WHERE snapshot_id = ?1 AND deleted_at_ms IS NULL",
            params![snapshot_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, u64>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, u32>(5)?,
                    row.get::<_, Option<Vec<u8>>>(6)?,
                ))
            },
        )
        .optional()?
        .map(
            |(repository_id, device_id, scopes_json, total_bytes, created_at_ms, manifest_version, signature)| {
                Ok(SnapshotManifest {
                    snapshot_id: snapshot_id.to_owned(),
                    repository_id,
                    device: load_device(connection, &device_id)?
                        .ok_or(BackupError::NotFound("device"))?,
                    scopes: deserialize_json(scopes_json)?,
                    files: load_snapshot_files(connection, snapshot_id)?,
                    chunks: load_snapshot_chunks(connection, snapshot_id)?,
                    total_bytes,
                    created_at: from_epoch_millis(created_at_ms)?,
                    manifest_version,
                    signature,
                })
            },
        )
        .transpose()
}

pub(super) fn start_restore_job(
    connection: &mut Connection,
    job: &RestoreJob,
) -> Result<RestoreJob> {
    let transaction = connection.transaction()?;
    transaction.execute(
        "INSERT INTO restore_jobs (
           restore_job_id, snapshot_id, target_path, status, created_at_ms, updated_at_ms,
           completed_at_ms, error_message
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            &job.restore_job_id,
            &job.snapshot_id,
            job.target_path.as_str(),
            job.status as i64,
            to_epoch_millis(job.created_at),
            to_epoch_millis(job.updated_at),
            job.completed_at.map(to_epoch_millis),
            job.error_message.clone(),
        ],
    )?;
    for (ordinal, selected_path) in job.selected_paths.iter().enumerate() {
        transaction.execute(
            "INSERT INTO restore_job_paths (restore_job_id, ordinal, selected_path)
             VALUES (?1, ?2, ?3)",
            params![&job.restore_job_id, ordinal as i64, selected_path.as_str()],
        )?;
    }
    transaction.commit()?;
    load_restore_job(connection, &job.restore_job_id)?.ok_or(BackupError::NotFound("restore job"))
}

pub(super) fn load_restore_job(
    connection: &Connection,
    restore_job_id: &str,
) -> Result<Option<RestoreJob>> {
    connection
        .query_row(
            "SELECT snapshot_id, target_path, status, created_at_ms, updated_at_ms, completed_at_ms, error_message
             FROM restore_jobs WHERE restore_job_id = ?1",
            params![restore_job_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, Option<i64>>(5)?,
                    row.get::<_, Option<String>>(6)?,
                ))
            },
        )
        .optional()?
        .map(
            |(snapshot_id, target_path, status, created_at_ms, updated_at_ms, completed_at_ms, error_message)| {
                let mut path_statement = connection.prepare(
                    "SELECT selected_path FROM restore_job_paths WHERE restore_job_id = ?1 ORDER BY ordinal ASC",
                )?;
                let selected_paths = path_statement
                    .query_map(params![restore_job_id], |row| row.get::<_, String>(0))?
                    .collect::<std::result::Result<Vec<_>, _>>()?
                    .into_iter()
                    .map(Utf8PathBuf::from)
                    .collect();
                Ok(RestoreJob {
                    restore_job_id: restore_job_id.to_owned(),
                    snapshot_id,
                    target_path: Utf8PathBuf::from(target_path),
                    selected_paths,
                    status: restore_job_status_from_i64(status)?,
                    created_at: from_epoch_millis(created_at_ms)?,
                    updated_at: from_epoch_millis(updated_at_ms)?,
                    completed_at: completed_at_ms.map(from_epoch_millis).transpose()?,
                    error_message,
                })
            },
        )
        .transpose()
}

pub(super) fn publish_endpoint(
    connection: &mut Connection,
    endpoint: &RemoteEndpointRecord,
) -> Result<RemoteEndpointRecord> {
    let transaction = connection.transaction()?;
    if load_device_from_tx(&transaction, &endpoint.device_id)?.is_none() {
        return Err(BackupError::NotFound("device"));
    }
    transaction.execute(
        "INSERT INTO endpoint_records (
           device_id, public_uri, local_uri, transport, signature, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(device_id) DO UPDATE SET
           public_uri = excluded.public_uri,
           local_uri = excluded.local_uri,
           transport = excluded.transport,
           signature = excluded.signature,
           updated_at_ms = excluded.updated_at_ms",
        params![
            &endpoint.device_id,
            endpoint.public_uri.clone(),
            endpoint.local_uri.clone(),
            &endpoint.transport,
            endpoint.signature.clone(),
            to_epoch_millis(endpoint.updated_at),
        ],
    )?;
    transaction.commit()?;
    load_endpoint(connection, &endpoint.device_id)?.ok_or(BackupError::NotFound("endpoint"))
}

pub(super) fn load_endpoint(
    connection: &Connection,
    device_id: &str,
) -> Result<Option<RemoteEndpointRecord>> {
    connection
        .query_row(
            "SELECT public_uri, local_uri, transport, signature, updated_at_ms
             FROM endpoint_records WHERE device_id = ?1",
            params![device_id],
            |row| {
                Ok((
                    row.get::<_, Option<String>>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<Vec<u8>>>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            },
        )
        .optional()?
        .map(
            |(public_uri, local_uri, transport, signature, updated_at_ms)| {
                Ok(RemoteEndpointRecord {
                    device_id: device_id.to_owned(),
                    public_uri,
                    local_uri,
                    transport,
                    signature,
                    updated_at: from_epoch_millis(updated_at_ms)?,
                })
            },
        )
        .transpose()
}

pub(super) fn start_pairing(
    connection: &mut Connection,
    device: &DeviceIdentity,
    bootstrap_code: &str,
) -> Result<PairingRecord> {
    let transaction = connection.transaction()?;
    upsert_device(&transaction, device)?;
    let now = OffsetDateTime::now_utc();
    let pairing_id = Uuid::now_v7().to_string();
    transaction.execute(
        "INSERT INTO pairings (
           pairing_id, device_id, bootstrap_code, status, created_at_ms, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            &pairing_id,
            &device.device_id,
            bootstrap_code,
            "pending",
            to_epoch_millis(now),
            to_epoch_millis(now),
        ],
    )?;
    transaction.commit()?;
    load_pairing(connection, &pairing_id)?.ok_or(BackupError::NotFound("pairing"))
}

pub(super) fn complete_pairing(
    connection: &mut Connection,
    pairing_id: &str,
    certificate_fingerprint: &[u8],
) -> Result<PairingRecord> {
    let transaction = connection.transaction()?;
    let pairing =
        load_pairing_from_tx(&transaction, pairing_id)?.ok_or(BackupError::NotFound("pairing"))?;
    transaction.execute(
        "UPDATE devices SET certificate_fingerprint = ?1 WHERE device_id = ?2",
        params![certificate_fingerprint, &pairing.device.device_id],
    )?;
    transaction.execute(
        "UPDATE pairings SET status = 'completed', updated_at_ms = ?1 WHERE pairing_id = ?2",
        params![to_epoch_millis(OffsetDateTime::now_utc()), pairing_id],
    )?;
    transaction.commit()?;
    load_pairing(connection, pairing_id)?.ok_or(BackupError::NotFound("pairing"))
}

pub(super) fn revoke_pairing(connection: &Connection, pairing_id: &str) -> Result<PairingRecord> {
    let rows = connection.execute(
        "UPDATE pairings SET status = 'revoked', updated_at_ms = ?1 WHERE pairing_id = ?2",
        params![to_epoch_millis(OffsetDateTime::now_utc()), pairing_id],
    )?;
    if rows == 0 {
        return Err(BackupError::NotFound("pairing"));
    }
    load_pairing(connection, pairing_id)?.ok_or(BackupError::NotFound("pairing"))
}

pub(super) fn load_pairing(
    connection: &Connection,
    pairing_id: &str,
) -> Result<Option<PairingRecord>> {
    connection
        .query_row(
            "SELECT device_id, bootstrap_code, status, created_at_ms, updated_at_ms
             FROM pairings WHERE pairing_id = ?1",
            params![pairing_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            },
        )
        .optional()?
        .map(
            |(device_id, bootstrap_code, status, created_at_ms, updated_at_ms)| {
                Ok(PairingRecord {
                    pairing_id: pairing_id.to_owned(),
                    device: load_device(connection, &device_id)?
                        .ok_or(BackupError::NotFound("device"))?,
                    bootstrap_code,
                    status,
                    created_at: from_epoch_millis(created_at_ms)?,
                    updated_at: from_epoch_millis(updated_at_ms)?,
                })
            },
        )
        .transpose()
}

pub(super) fn get_present_chunk_ids(
    connection: &Connection,
    chunk_ids: &[String],
) -> Result<Vec<String>> {
    let mut present = Vec::new();
    let mut statement =
        connection.prepare("SELECT 1 FROM chunks WHERE chunk_id = ?1 AND status = 'ready'")?;
    for chunk_id in chunk_ids {
        let exists = statement
            .query_row(params![chunk_id], |_| Ok(()))
            .optional()?
            .is_some();
        if exists {
            present.push(chunk_id.clone());
        }
    }
    Ok(present)
}

pub(super) fn upload_chunk_metadata(
    connection: &Connection,
    session_id: &str,
    chunk: &ChunkDescriptor,
) -> Result<ChunkDescriptor> {
    let exists = connection
        .query_row(
            "SELECT 1 FROM backup_sessions WHERE session_id = ?1",
            params![session_id],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    if !exists {
        return Err(BackupError::NotFound("backup session"));
    }
    connection.execute(
        "INSERT INTO chunks (
           chunk_id, offset_bytes, length_bytes, digest, nonce, compression
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(chunk_id) DO NOTHING",
        params![
            &chunk.chunk_id,
            chunk.offset,
            chunk.length,
            chunk.digest.clone(),
            chunk.nonce.clone(),
            chunk.compression as i64,
        ],
    )?;
    load_chunk(connection, &chunk.chunk_id)?.ok_or(BackupError::NotFound("chunk"))
}

pub(super) fn load_chunk(
    connection: &Connection,
    chunk_id: &str,
) -> Result<Option<ChunkDescriptor>> {
    connection
        .query_row(
            "SELECT chunk_id, offset_bytes, length_bytes, digest, nonce, compression
             FROM chunks WHERE chunk_id = ?1",
            params![chunk_id],
            |row| {
                Ok(ChunkDescriptor {
                    chunk_id: row.get(0)?,
                    offset: row.get(1)?,
                    length: row.get(2)?,
                    digest: row.get(3)?,
                    nonce: row.get(4)?,
                    compression: compression_kind_from_i64(row.get(5)?)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
}

pub(super) fn load_stored_chunk(
    connection: &Connection,
    chunk_id: &str,
) -> Result<Option<StoredChunkRecord>> {
    connection
        .query_row(
            "SELECT chunk_id, digest, plaintext_bytes, stored_bytes, storage_relpath, nonce,
                    compression, ref_count, status, created_at_ms, verified_at_ms
             FROM chunks
             WHERE chunk_id = ?1",
            params![chunk_id],
            |row| {
                let compression = compression_kind_from_i64(row.get(6)?)?;
                let nonce = row.get::<_, Vec<u8>>(5)?;
                let storage_relpath = row.get::<_, Option<String>>(4)?;
                Ok(StoredChunkRecord {
                    chunk_id: row.get(0)?,
                    digest: row.get(1)?,
                    plaintext_bytes: row.get(2)?,
                    stored_bytes: row.get(3)?,
                    storage_relpath: storage_relpath.map(Utf8PathBuf::from),
                    nonce: if nonce.is_empty() { None } else { Some(nonce) },
                    compression,
                    ref_count: row.get(7)?,
                    status: chunk_status_from_str(&row.get::<_, String>(8)?)?,
                    created_at: from_epoch_millis_sql(row.get(9)?)?,
                    verified_at: row
                        .get::<_, Option<i64>>(10)?
                        .map(from_epoch_millis_sql)
                        .transpose()?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
}

pub(super) fn list_stored_chunks(connection: &Connection) -> Result<Vec<StoredChunkRecord>> {
    let mut statement = connection.prepare(
        "SELECT chunk_id, digest, plaintext_bytes, stored_bytes, storage_relpath, nonce,
                compression, ref_count, status, created_at_ms, verified_at_ms
         FROM chunks
         ORDER BY chunk_id ASC",
    )?;
    statement
        .query_map([], |row| {
            let compression = compression_kind_from_i64(row.get(6)?)?;
            let nonce = row.get::<_, Vec<u8>>(5)?;
            let storage_relpath = row.get::<_, Option<String>>(4)?;
            Ok(StoredChunkRecord {
                chunk_id: row.get(0)?,
                digest: row.get(1)?,
                plaintext_bytes: row.get(2)?,
                stored_bytes: row.get(3)?,
                storage_relpath: storage_relpath.map(Utf8PathBuf::from),
                nonce: if nonce.is_empty() { None } else { Some(nonce) },
                compression,
                ref_count: row.get(7)?,
                status: chunk_status_from_str(&row.get::<_, String>(8)?)?,
                created_at: from_epoch_millis_sql(row.get(9)?)?,
                verified_at: row
                    .get::<_, Option<i64>>(10)?
                    .map(from_epoch_millis_sql)
                    .transpose()?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

pub(super) fn upsert_stored_chunk(
    connection: &Connection,
    chunk: &StoredChunkRecord,
    offset_bytes: u64,
    length_bytes: u64,
) -> Result<()> {
    connection.execute(
        "INSERT INTO chunks (
           chunk_id, offset_bytes, length_bytes, digest, nonce, compression, storage_relpath,
           plaintext_bytes, stored_bytes, ref_count, status, created_at_ms, verified_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
         ON CONFLICT(chunk_id) DO UPDATE SET
           digest = excluded.digest,
           nonce = excluded.nonce,
           compression = excluded.compression,
           storage_relpath = excluded.storage_relpath,
           plaintext_bytes = excluded.plaintext_bytes,
           stored_bytes = excluded.stored_bytes,
           status = excluded.status,
           verified_at_ms = excluded.verified_at_ms",
        params![
            &chunk.chunk_id,
            offset_bytes,
            length_bytes,
            chunk.digest.clone(),
            chunk.nonce.clone().unwrap_or_default(),
            chunk.compression as i64,
            chunk
                .storage_relpath
                .as_ref()
                .map(|path| path.as_str().to_owned()),
            chunk.plaintext_bytes,
            chunk.stored_bytes,
            chunk.ref_count,
            chunk_status_as_str(chunk.status),
            to_epoch_millis(chunk.created_at),
            chunk.verified_at.map(to_epoch_millis),
        ],
    )?;
    Ok(())
}

pub(super) fn update_chunk_status(
    connection: &Connection,
    chunk_id: &str,
    status: ChunkStatus,
    verified_at: Option<OffsetDateTime>,
) -> Result<()> {
    let rows = connection.execute(
        "UPDATE chunks
         SET status = ?1, verified_at_ms = ?2
         WHERE chunk_id = ?3",
        params![
            chunk_status_as_str(status),
            verified_at.map(to_epoch_millis),
            chunk_id
        ],
    )?;
    if rows == 0 {
        return Err(BackupError::NotFound("chunk"));
    }
    Ok(())
}

fn load_snapshot_files(connection: &Connection, snapshot_id: &str) -> Result<Vec<FileEntry>> {
    let mut statement = connection.prepare(
        "SELECT relative_path, original_size
         FROM snapshot_files
         WHERE snapshot_id = ?1
         ORDER BY file_index ASC",
    )?;
    let rows = statement.query_map(params![snapshot_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, u64>(1)?))
    })?;
    let mut files = Vec::new();
    for row in rows {
        let (relative_path, original_size) = row?;
        let mut chunk_statement = connection.prepare(
            "SELECT chunk_id FROM snapshot_file_chunks
             WHERE snapshot_id = ?1 AND relative_path = ?2
             ORDER BY ordinal ASC",
        )?;
        let chunk_ids = chunk_statement
            .query_map(params![snapshot_id, &relative_path], |row| {
                row.get::<_, String>(0)
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        files.push(FileEntry {
            relative_path: Utf8PathBuf::from(relative_path),
            original_size,
            chunk_ids,
        });
    }
    Ok(files)
}

fn load_snapshot_chunks(
    connection: &Connection,
    snapshot_id: &str,
) -> Result<Vec<ChunkDescriptor>> {
    let mut statement = connection.prepare(
        "SELECT DISTINCT c.chunk_id, c.offset_bytes, c.length_bytes, c.digest, c.nonce, c.compression
         FROM chunks c
         INNER JOIN snapshot_file_chunks sfc ON sfc.chunk_id = c.chunk_id
         WHERE sfc.snapshot_id = ?1
         ORDER BY c.chunk_id ASC",
    )?;
    statement
        .query_map(params![snapshot_id], |row| {
            Ok(ChunkDescriptor {
                chunk_id: row.get(0)?,
                offset: row.get(1)?,
                length: row.get(2)?,
                digest: row.get(3)?,
                nonce: row.get(4)?,
                compression: compression_kind_from_i64(row.get(5)?)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

fn load_pairing_from_tx(
    connection: &Transaction<'_>,
    pairing_id: &str,
) -> Result<Option<PairingRecord>> {
    connection
        .query_row(
            "SELECT device_id, bootstrap_code, status, created_at_ms, updated_at_ms
             FROM pairings WHERE pairing_id = ?1",
            params![pairing_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            },
        )
        .optional()?
        .map(
            |(device_id, bootstrap_code, status, created_at_ms, updated_at_ms)| {
                Ok(PairingRecord {
                    pairing_id: pairing_id.to_owned(),
                    device: load_device_from_tx(connection, &device_id)?
                        .ok_or(BackupError::NotFound("device"))?,
                    bootstrap_code,
                    status,
                    created_at: from_epoch_millis(created_at_ms)?,
                    updated_at: from_epoch_millis(updated_at_ms)?,
                })
            },
        )
        .transpose()
}

fn restore_job_status_from_i64(value: i64) -> Result<RestoreJobStatus> {
    match value {
        0 => Ok(RestoreJobStatus::Pending),
        1 => Ok(RestoreJobStatus::Running),
        2 => Ok(RestoreJobStatus::Completed),
        3 => Ok(RestoreJobStatus::Failed),
        4 => Ok(RestoreJobStatus::Canceled),
        _ => Err(BackupError::InvalidContract(format!(
            "invalid restore job status value {value}"
        ))),
    }
}

fn compression_kind_from_i64(value: i64) -> rusqlite::Result<CompressionKind> {
    match value {
        0 => Ok(CompressionKind::None),
        1 => Ok(CompressionKind::Zstd),
        _ => Err(rusqlite::Error::FromSqlConversionFailure(
            0,
            rusqlite::types::Type::Integer,
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "invalid compression kind",
            )),
        )),
    }
}

fn chunk_status_from_str(value: &str) -> rusqlite::Result<ChunkStatus> {
    match value {
        "ready" => Ok(ChunkStatus::Ready),
        "missing_payload" => Ok(ChunkStatus::MissingPayload),
        "corrupt" => Ok(ChunkStatus::Corrupt),
        _ => Err(rusqlite::Error::FromSqlConversionFailure(
            0,
            rusqlite::types::Type::Text,
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "invalid chunk status",
            )),
        )),
    }
}

fn chunk_status_as_str(value: ChunkStatus) -> &'static str {
    match value {
        ChunkStatus::Ready => "ready",
        ChunkStatus::MissingPayload => "missing_payload",
        ChunkStatus::Corrupt => "corrupt",
    }
}
