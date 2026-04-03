CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    applied_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS repository_state (
    repository_id TEXT PRIMARY KEY,
    created_at_ms INTEGER NOT NULL,
    volume_guid TEXT NOT NULL,
    drive_label TEXT NOT NULL DEFAULT '',
    repository_root TEXT NOT NULL,
    max_repository_bytes INTEGER,
    telemetry_opt_in INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS devices (
    device_id TEXT PRIMARY KEY,
    display_name TEXT NOT NULL,
    device_slug TEXT NOT NULL UNIQUE,
    platform TEXT NOT NULL,
    certificate_fingerprint BLOB,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS device_policies (
    device_id TEXT PRIMARY KEY REFERENCES devices(device_id) ON DELETE CASCADE,
    idle_policy_json TEXT NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS device_policy_scopes (
    device_id TEXT NOT NULL REFERENCES devices(device_id) ON DELETE CASCADE,
    sequence_index INTEGER NOT NULL,
    scope_kind INTEGER NOT NULL,
    include_patterns_json TEXT NOT NULL,
    exclude_patterns_json TEXT NOT NULL,
    PRIMARY KEY (device_id, sequence_index)
);

CREATE TABLE IF NOT EXISTS backup_sessions (
    session_id TEXT PRIMARY KEY,
    device_id TEXT NOT NULL REFERENCES devices(device_id) ON DELETE CASCADE,
    state INTEGER NOT NULL,
    effective_idle_policy_json TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS session_scopes (
    session_id TEXT NOT NULL REFERENCES backup_sessions(session_id) ON DELETE CASCADE,
    sequence_index INTEGER NOT NULL,
    scope_kind INTEGER NOT NULL,
    include_patterns_json TEXT NOT NULL,
    exclude_patterns_json TEXT NOT NULL,
    PRIMARY KEY (session_id, sequence_index)
);

CREATE TABLE IF NOT EXISTS snapshots (
    snapshot_id TEXT PRIMARY KEY,
    repository_id TEXT NOT NULL,
    session_id TEXT NOT NULL REFERENCES backup_sessions(session_id) ON DELETE RESTRICT,
    device_id TEXT NOT NULL REFERENCES devices(device_id) ON DELETE CASCADE,
    total_bytes INTEGER NOT NULL,
    created_at_ms INTEGER NOT NULL,
    manifest_version INTEGER NOT NULL,
    signature BLOB
);

CREATE TABLE IF NOT EXISTS snapshot_files (
    snapshot_file_id INTEGER PRIMARY KEY AUTOINCREMENT,
    snapshot_id TEXT NOT NULL REFERENCES snapshots(snapshot_id) ON DELETE CASCADE,
    sequence_index INTEGER NOT NULL,
    relative_path TEXT NOT NULL,
    original_size INTEGER NOT NULL,
    UNIQUE (snapshot_id, sequence_index),
    UNIQUE (snapshot_id, relative_path)
);

CREATE TABLE IF NOT EXISTS chunks (
    chunk_id TEXT PRIMARY KEY,
    length INTEGER NOT NULL,
    digest BLOB NOT NULL,
    nonce BLOB NOT NULL,
    compression INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS snapshot_file_chunks (
    snapshot_file_id INTEGER NOT NULL REFERENCES snapshot_files(snapshot_file_id) ON DELETE CASCADE,
    sequence_index INTEGER NOT NULL,
    chunk_id TEXT NOT NULL REFERENCES chunks(chunk_id) ON DELETE RESTRICT,
    chunk_offset INTEGER NOT NULL,
    PRIMARY KEY (snapshot_file_id, sequence_index)
);

CREATE TABLE IF NOT EXISTS restore_jobs (
    restore_job_id TEXT PRIMARY KEY,
    snapshot_id TEXT NOT NULL REFERENCES snapshots(snapshot_id) ON DELETE RESTRICT,
    target_path TEXT NOT NULL,
    status INTEGER NOT NULL,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    completed_at_ms INTEGER,
    error_message TEXT
);

CREATE TABLE IF NOT EXISTS restore_job_paths (
    restore_job_id TEXT NOT NULL REFERENCES restore_jobs(restore_job_id) ON DELETE CASCADE,
    sequence_index INTEGER NOT NULL,
    selected_path TEXT NOT NULL,
    PRIMARY KEY (restore_job_id, sequence_index)
);

CREATE TABLE IF NOT EXISTS endpoint_records (
    device_id TEXT PRIMARY KEY REFERENCES devices(device_id) ON DELETE CASCADE,
    public_uri TEXT,
    local_uri TEXT,
    transport TEXT NOT NULL,
    signature BLOB,
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS pairing_records (
    pairing_id TEXT PRIMARY KEY,
    device_id TEXT NOT NULL REFERENCES devices(device_id) ON DELETE CASCADE,
    bootstrap_code TEXT NOT NULL,
    status TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);
