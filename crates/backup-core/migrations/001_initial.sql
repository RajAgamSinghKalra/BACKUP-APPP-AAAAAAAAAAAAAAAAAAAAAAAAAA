CREATE TABLE IF NOT EXISTS schema_migrations (
    version TEXT PRIMARY KEY,
    applied_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS repository_state (
    repository_id TEXT PRIMARY KEY,
    repository_root TEXT NOT NULL,
    volume_guid TEXT NOT NULL,
    drive_label TEXT,
    max_repository_bytes INTEGER,
    telemetry_opt_in INTEGER NOT NULL,
    created_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS devices (
    device_id TEXT PRIMARY KEY,
    display_name TEXT NOT NULL,
    device_slug TEXT NOT NULL UNIQUE,
    platform TEXT NOT NULL,
    certificate_fingerprint BLOB
);

CREATE TABLE IF NOT EXISTS pairing_records (
    pairing_id TEXT PRIMARY KEY,
    device_id TEXT NOT NULL,
    bootstrap_code TEXT NOT NULL,
    status TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    FOREIGN KEY (device_id) REFERENCES devices(device_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS device_policies (
    device_id TEXT PRIMARY KEY,
    scopes_json TEXT NOT NULL,
    idle_policy_json TEXT NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    FOREIGN KEY (device_id) REFERENCES devices(device_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS backup_sessions (
    session_id TEXT PRIMARY KEY,
    device_id TEXT NOT NULL,
    state INTEGER NOT NULL,
    effective_idle_policy_json TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    FOREIGN KEY (device_id) REFERENCES devices(device_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS session_scopes (
    session_id TEXT NOT NULL,
    ordinal INTEGER NOT NULL,
    scope_json TEXT NOT NULL,
    PRIMARY KEY (session_id, ordinal),
    FOREIGN KEY (session_id) REFERENCES backup_sessions(session_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS snapshots (
    snapshot_id TEXT PRIMARY KEY,
    repository_id TEXT NOT NULL,
    device_id TEXT NOT NULL,
    scopes_json TEXT NOT NULL,
    chunks_json TEXT NOT NULL,
    total_bytes INTEGER NOT NULL,
    created_at_ms INTEGER NOT NULL,
    manifest_version INTEGER NOT NULL,
    signature BLOB,
    FOREIGN KEY (device_id) REFERENCES devices(device_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS snapshot_files (
    snapshot_id TEXT NOT NULL,
    ordinal INTEGER NOT NULL,
    relative_path TEXT NOT NULL,
    original_size INTEGER NOT NULL,
    chunk_ids_json TEXT NOT NULL,
    PRIMARY KEY (snapshot_id, ordinal),
    FOREIGN KEY (snapshot_id) REFERENCES snapshots(snapshot_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS chunks (
    chunk_id TEXT PRIMARY KEY,
    digest BLOB NOT NULL,
    nonce BLOB NOT NULL,
    compression INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS snapshot_file_chunks (
    snapshot_id TEXT NOT NULL,
    snapshot_file_ordinal INTEGER NOT NULL,
    chunk_ordinal INTEGER NOT NULL,
    chunk_id TEXT NOT NULL,
    offset INTEGER NOT NULL,
    length INTEGER NOT NULL,
    PRIMARY KEY (snapshot_id, snapshot_file_ordinal, chunk_ordinal),
    FOREIGN KEY (snapshot_id, snapshot_file_ordinal)
        REFERENCES snapshot_files(snapshot_id, ordinal) ON DELETE CASCADE,
    FOREIGN KEY (chunk_id) REFERENCES chunks(chunk_id)
);

CREATE TABLE IF NOT EXISTS restore_jobs (
    restore_job_id TEXT PRIMARY KEY,
    snapshot_id TEXT NOT NULL,
    target_path TEXT NOT NULL,
    status INTEGER NOT NULL,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    completed_at_ms INTEGER,
    error_message TEXT,
    FOREIGN KEY (snapshot_id) REFERENCES snapshots(snapshot_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS restore_job_paths (
    restore_job_id TEXT NOT NULL,
    ordinal INTEGER NOT NULL,
    selected_path TEXT NOT NULL,
    PRIMARY KEY (restore_job_id, ordinal),
    FOREIGN KEY (restore_job_id) REFERENCES restore_jobs(restore_job_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS endpoint_records (
    device_id TEXT PRIMARY KEY,
    public_uri TEXT,
    local_uri TEXT,
    transport TEXT NOT NULL,
    signature BLOB,
    updated_at_ms INTEGER NOT NULL,
    FOREIGN KEY (device_id) REFERENCES devices(device_id) ON DELETE CASCADE
);
