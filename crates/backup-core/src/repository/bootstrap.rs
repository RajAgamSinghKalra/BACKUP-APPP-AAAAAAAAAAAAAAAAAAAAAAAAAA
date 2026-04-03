use std::{fs, time::Duration};

use camino::Utf8Path;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    BackupError, Result,
    types::{RepositoryConfig, RepositorySystemState},
};

use super::{RepositoryPaths, legacy, path_exists, store};

pub(super) const SYSTEM_DIR: &str = "_system";
pub(super) const METADATA_DB: &str = "metadata.db";

const INITIAL_SCHEMA_VERSION: &str = "001_initial";
const CHUNK_STORAGE_SCHEMA_VERSION: &str = "002_chunk_storage";
const INITIAL_SCHEMA_SQL: &str = r#"
CREATE TABLE repository_state (
  repository_id TEXT PRIMARY KEY,
  created_at_ms INTEGER NOT NULL,
  volume_guid TEXT NOT NULL,
  drive_label TEXT,
  repository_root TEXT NOT NULL,
  max_repository_bytes INTEGER,
  telemetry_opt_in INTEGER NOT NULL
);
CREATE TABLE devices (
  device_id TEXT PRIMARY KEY,
  display_name TEXT NOT NULL,
  device_slug TEXT NOT NULL UNIQUE,
  platform TEXT NOT NULL,
  certificate_fingerprint BLOB
);
CREATE TABLE device_policies (
  device_id TEXT PRIMARY KEY REFERENCES devices(device_id) ON DELETE CASCADE,
  scopes_json TEXT NOT NULL,
  idle_policy_json TEXT NOT NULL,
  updated_at_ms INTEGER NOT NULL
);
CREATE TABLE backup_sessions (
  session_id TEXT PRIMARY KEY,
  device_id TEXT NOT NULL REFERENCES devices(device_id) ON DELETE CASCADE,
  state INTEGER NOT NULL,
  effective_idle_policy_json TEXT NOT NULL,
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL
);
CREATE TABLE session_scopes (
  session_id TEXT NOT NULL REFERENCES backup_sessions(session_id) ON DELETE CASCADE,
  ordinal INTEGER NOT NULL,
  scope_json TEXT NOT NULL,
  PRIMARY KEY (session_id, ordinal)
);
CREATE TABLE snapshots (
  snapshot_id TEXT PRIMARY KEY,
  repository_id TEXT NOT NULL,
  device_id TEXT NOT NULL REFERENCES devices(device_id) ON DELETE CASCADE,
  scopes_json TEXT NOT NULL,
  total_bytes INTEGER NOT NULL,
  created_at_ms INTEGER NOT NULL,
  manifest_version INTEGER NOT NULL,
  signature BLOB
);
CREATE TABLE snapshot_files (
  snapshot_id TEXT NOT NULL REFERENCES snapshots(snapshot_id) ON DELETE CASCADE,
  relative_path TEXT NOT NULL,
  original_size INTEGER NOT NULL,
  file_index INTEGER NOT NULL,
  PRIMARY KEY (snapshot_id, relative_path)
);
CREATE TABLE chunks (
  chunk_id TEXT PRIMARY KEY,
  offset_bytes INTEGER NOT NULL,
  length_bytes INTEGER NOT NULL,
  digest BLOB NOT NULL,
  nonce BLOB NOT NULL,
  compression INTEGER NOT NULL
);
CREATE TABLE snapshot_file_chunks (
  snapshot_id TEXT NOT NULL,
  relative_path TEXT NOT NULL,
  chunk_id TEXT NOT NULL REFERENCES chunks(chunk_id) ON DELETE RESTRICT,
  ordinal INTEGER NOT NULL,
  PRIMARY KEY (snapshot_id, relative_path, ordinal),
  FOREIGN KEY (snapshot_id, relative_path) REFERENCES snapshot_files(snapshot_id, relative_path) ON DELETE CASCADE
);
CREATE TABLE restore_jobs (
  restore_job_id TEXT PRIMARY KEY,
  snapshot_id TEXT NOT NULL REFERENCES snapshots(snapshot_id) ON DELETE CASCADE,
  target_path TEXT NOT NULL,
  status INTEGER NOT NULL,
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL,
  completed_at_ms INTEGER,
  error_message TEXT
);
CREATE TABLE restore_job_paths (
  restore_job_id TEXT NOT NULL REFERENCES restore_jobs(restore_job_id) ON DELETE CASCADE,
  ordinal INTEGER NOT NULL,
  selected_path TEXT NOT NULL,
  PRIMARY KEY (restore_job_id, ordinal)
);
CREATE TABLE endpoint_records (
  device_id TEXT PRIMARY KEY REFERENCES devices(device_id) ON DELETE CASCADE,
  public_uri TEXT,
  local_uri TEXT,
  transport TEXT NOT NULL,
  signature BLOB,
  updated_at_ms INTEGER NOT NULL
);
CREATE TABLE pairings (
  pairing_id TEXT PRIMARY KEY,
  device_id TEXT NOT NULL REFERENCES devices(device_id) ON DELETE CASCADE,
  bootstrap_code TEXT NOT NULL,
  status TEXT NOT NULL,
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL
);
CREATE INDEX idx_devices_slug ON devices(device_slug);
CREATE INDEX idx_backup_sessions_device ON backup_sessions(device_id);
CREATE INDEX idx_snapshots_device ON snapshots(device_id, created_at_ms DESC);
CREATE INDEX idx_restore_jobs_snapshot ON restore_jobs(snapshot_id);
"#;

#[derive(Debug, Clone, Copy)]
pub(super) struct Migration {
    pub(crate) version: &'static str,
    pub(crate) sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: INITIAL_SCHEMA_VERSION,
        sql: INITIAL_SCHEMA_SQL,
    },
    Migration {
        version: CHUNK_STORAGE_SCHEMA_VERSION,
        sql: r#"
ALTER TABLE chunks ADD COLUMN storage_relpath TEXT;
ALTER TABLE chunks ADD COLUMN plaintext_bytes INTEGER;
ALTER TABLE chunks ADD COLUMN stored_bytes INTEGER;
ALTER TABLE chunks ADD COLUMN ref_count INTEGER NOT NULL DEFAULT 0;
ALTER TABLE chunks ADD COLUMN status TEXT NOT NULL DEFAULT 'missing_payload';
ALTER TABLE chunks ADD COLUMN created_at_ms INTEGER NOT NULL DEFAULT (strftime('%s','now') * 1000);
ALTER TABLE chunks ADD COLUMN verified_at_ms INTEGER;

ALTER TABLE snapshots ADD COLUMN deleted_at_ms INTEGER;
ALTER TABLE snapshots ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;

CREATE TABLE integrity_runs (
  run_id TEXT PRIMARY KEY,
  mode TEXT NOT NULL,
  status TEXT NOT NULL,
  started_at_ms INTEGER NOT NULL,
  completed_at_ms INTEGER NOT NULL,
  finding_count INTEGER NOT NULL
);

CREATE TABLE integrity_findings (
  finding_id INTEGER PRIMARY KEY AUTOINCREMENT,
  run_id TEXT NOT NULL REFERENCES integrity_runs(run_id) ON DELETE CASCADE,
  kind TEXT NOT NULL,
  chunk_id TEXT,
  snapshot_id TEXT,
  path TEXT,
  details TEXT NOT NULL
);

CREATE INDEX idx_chunks_status ON chunks(status);
CREATE INDEX idx_snapshots_deleted ON snapshots(deleted_at_ms, created_at_ms DESC);
CREATE INDEX idx_integrity_runs_completed ON integrity_runs(completed_at_ms DESC);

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
    },
];

pub(super) fn create_repository_dirs(paths: &RepositoryPaths) -> Result<()> {
    create_dir(&paths.root)?;
    create_dir(&paths.system)?;
    create_dir(&paths.system_config)?;
    create_dir(&paths.certificates)?;
    create_dir(&paths.diagnostics)?;
    create_dir(&paths.manifests)?;
    create_dir(&paths.chunk_pool)?;
    Ok(())
}

pub(super) fn create_dir(path: &Utf8Path) -> Result<()> {
    fs::create_dir_all(path.as_str())?;
    Ok(())
}

pub(super) fn connect(path: &Utf8Path) -> Result<Connection> {
    if !path_exists(path) {
        return Err(BackupError::MissingSystemConfig);
    }

    open_connection(path)
}

pub(super) fn bootstrap_database(paths: &RepositoryPaths, config: &RepositoryConfig) -> Result<()> {
    let mut connection = open_connection(&paths.metadata_db)?;
    let transaction = connection.transaction()?;
    apply_migrations(&transaction, MIGRATIONS)?;
    if repository_state_exists(&transaction)? {
        update_repository_state(&transaction, config)?;
    } else {
        initialize_repository_state(&transaction, paths, config)?;
    }
    transaction.commit()?;
    Ok(())
}

fn open_connection(path: &Utf8Path) -> Result<Connection> {
    let connection = Connection::open(path.as_str())?;
    connection.busy_timeout(Duration::from_secs(5))?;
    connection.pragma_update(None, "foreign_keys", true)?;
    connection.pragma_update(None, "journal_mode", "WAL")?;
    Ok(connection)
}

pub(super) fn apply_migrations(
    connection: &Transaction<'_>,
    migrations: &[Migration],
) -> Result<()> {
    connection.execute(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
           version TEXT PRIMARY KEY,
           applied_at_ms INTEGER NOT NULL
         )",
        [],
    )?;

    for migration in migrations {
        let already_applied = connection
            .query_row(
                "SELECT 1 FROM schema_migrations WHERE version = ?1",
                params![migration.version],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if already_applied {
            continue;
        }

        connection
            .execute_batch(migration.sql)
            .map_err(|error| BackupError::Migration(format!("{error}")))?;
        connection.execute(
            "INSERT INTO schema_migrations (version, applied_at_ms) VALUES (?1, ?2)",
            params![
                migration.version,
                store::to_epoch_millis(OffsetDateTime::now_utc())
            ],
        )?;
    }

    Ok(())
}

fn repository_state_exists(connection: &Transaction<'_>) -> Result<bool> {
    Ok(connection
        .query_row("SELECT 1 FROM repository_state LIMIT 1", [], |_| Ok(()))
        .optional()?
        .is_some())
}

fn initialize_repository_state(
    connection: &Transaction<'_>,
    paths: &RepositoryPaths,
    config: &RepositoryConfig,
) -> Result<()> {
    let state =
        legacy::import_legacy_repository_state(paths)?.unwrap_or_else(|| RepositorySystemState {
            repository_id: Uuid::now_v7().to_string(),
            created_at: OffsetDateTime::now_utc(),
            config: config.clone(),
        });
    insert_repository_state(connection, &state)?;
    legacy::import_legacy_snapshot_manifests(connection, paths, &state.repository_id)?;
    store::backfill_chunk_storage_metadata(connection)?;
    Ok(())
}

fn insert_repository_state(
    connection: &Transaction<'_>,
    state: &RepositorySystemState,
) -> Result<()> {
    connection.execute(
        "INSERT INTO repository_state (
           repository_id, created_at_ms, volume_guid, drive_label, repository_root,
           max_repository_bytes, telemetry_opt_in
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            &state.repository_id,
            store::to_epoch_millis(state.created_at),
            &state.config.volume_guid,
            state.config.drive_label.clone(),
            state.config.repository_root.as_str(),
            state.config.max_repository_bytes,
            state.config.telemetry_opt_in,
        ],
    )?;
    Ok(())
}

fn update_repository_state(connection: &Transaction<'_>, config: &RepositoryConfig) -> Result<()> {
    connection.execute(
        "UPDATE repository_state SET
           volume_guid = ?1,
           drive_label = ?2,
           repository_root = ?3,
           max_repository_bytes = ?4,
           telemetry_opt_in = ?5",
        params![
            &config.volume_guid,
            config.drive_label.clone(),
            config.repository_root.as_str(),
            config.max_repository_bytes,
            config.telemetry_opt_in,
        ],
    )?;
    Ok(())
}
