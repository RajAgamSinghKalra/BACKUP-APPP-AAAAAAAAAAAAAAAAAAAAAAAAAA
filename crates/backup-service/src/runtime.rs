use std::sync::Arc;

use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use backup_core::{
    chunking::chunk_identity,
    repository::Repository,
    types::{
        BackupScope, ChunkDescriptor, CompressionKind, DeviceIdentity, IdlePolicy, SnapshotManifest,
    },
};
use backup_protocol::backupdevice::v1 as proto;
use camino::{Utf8Path, Utf8PathBuf};
use serde::{Deserialize, Serialize};

use crate::{application::ServiceApplication, config::ServiceConfig};

#[derive(Clone)]
pub struct AppState {
    pub config: ServiceConfig,
    pub application: ServiceApplication,
    pub api_token: Option<Arc<str>>,
    pub master_key: Option<[u8; 32]>,
    pub loopback_only: bool,
    pub transfer_lock: Arc<tokio::sync::Mutex<()>>,
}

const MAX_CHUNK_BYTES: usize = 4 * 1024 * 1024;
const DEFAULT_RESTORE_RANGE_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Serialize)]
struct HealthResponse {
    status: &'static str,
    repository_root: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BootstrapRepositoryBody {
    config: Option<BootstrapRepositoryConfigBody>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BootstrapRepositoryConfigBody {
    repository_root: Option<String>,
    volume_guid: Option<String>,
    drive_label: Option<String>,
    max_repository_bytes: Option<u64>,
    telemetry_opt_in: Option<bool>,
}

pub fn app(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/healthz", get(health))
        .route("/api/v1/repository/bootstrap", post(bootstrap_repository))
        .route("/api/v1/sessions", post(start_local_session))
        .route(
            "/api/v1/sessions/{session_id}/devices/{device_id}/chunks/{chunk_id}",
            post(upload_chunk),
        )
        .route(
            "/api/v1/sessions/{session_id}/snapshots",
            post(commit_local_snapshot),
        )
        .route(
            "/api/v1/snapshots/{snapshot_id}/files",
            get(download_file_range),
        )
        .layer(DefaultBodyLimit::max(MAX_CHUNK_BYTES))
        .with_state(state)
}

async fn health(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(HealthResponse {
        status: "ok",
        repository_root: state.config.repository_root.to_string(),
    })
}

async fn bootstrap_repository(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(payload): Json<BootstrapRepositoryBody>,
) -> impl IntoResponse {
    if !state.loopback_only
        || ((state.api_token.is_some() || state.master_key.is_some())
            && authorize_local_transfer(&state, &headers).is_none())
    {
        return transfer_auth_failure(&state);
    }
    let _guard = state.transfer_lock.lock().await;
    let request = proto::BootstrapRepositoryRequest {
        config: payload.config.map(|config| proto::RepositoryConfig {
            repository_root: config
                .repository_root
                .unwrap_or_else(|| state.config.repository_root.to_string()),
            volume_guid: config
                .volume_guid
                .unwrap_or_else(|| state.config.volume_guid.clone()),
            drive_label: config
                .drive_label
                .or_else(|| state.config.drive_label.clone())
                .unwrap_or_default(),
            max_repository_bytes: config.max_repository_bytes.unwrap_or_default(),
            telemetry_opt_in: config.telemetry_opt_in.unwrap_or(false),
        }),
    };

    match state.application.bootstrap_repository(request) {
        Ok(response) => {
            let repository = response.repository.expect("repository response");
            Json(serde_json::json!({
                "repository": {
                    "repositoryId": repository.repository_id,
                    "repositoryRoot": repository.repository_root,
                    "volumeGuid": repository.volume_guid,
                    "driveLabel": repository.drive_label,
                    "maxRepositoryBytes": repository.max_repository_bytes,
                    "createdAt": repository.created_at.map(|value| {
                        serde_json::json!({
                            "seconds": value.seconds,
                            "nanos": value.nanos,
                        })
                    }),
                    "deviceCount": repository.device_count,
                    "snapshotCount": repository.snapshot_count,
                }
            }))
            .into_response()
        }
        Err(error) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": error.to_string() })),
        )
            .into_response(),
    }
}

#[derive(Debug, Deserialize)]
struct ChunkUploadQuery {
    #[serde(default)]
    offset: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StartLocalSessionBody {
    device: DeviceIdentity,
    #[serde(default)]
    scopes: Vec<BackupScope>,
    proposed_idle_policy: Option<IdlePolicy>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RestoreFileQuery {
    path: String,
    #[serde(default)]
    offset: u64,
    #[serde(default = "default_restore_range_bytes")]
    max_bytes: u64,
}

fn default_restore_range_bytes() -> u64 {
    DEFAULT_RESTORE_RANGE_BYTES
}

async fn start_local_session(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(payload): Json<StartLocalSessionBody>,
) -> Response {
    let Some((_token, _master_key)) = authorize_local_transfer(&state, &headers) else {
        return transfer_auth_failure(&state);
    };
    let _guard = state.transfer_lock.lock().await;
    let repository = match Repository::load(state.config.repository_root.clone()) {
        Ok(repository) => repository,
        Err(error) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
    };
    if !safe_identifier(&payload.device.device_slug) || !safe_identifier(&payload.device.device_id)
    {
        return api_error(StatusCode::BAD_REQUEST, "invalid device identifier or slug");
    }
    match repository.list_devices() {
        Ok(devices) => {
            if devices.iter().any(|device| {
                (device.device_id != payload.device.device_id
                    && device
                        .device_slug
                        .eq_ignore_ascii_case(&payload.device.device_slug))
                    || (device.device_id == payload.device.device_id
                        && device.device_slug != payload.device.device_slug)
            }) {
                return api_error(
                    StatusCode::CONFLICT,
                    "device slug conflicts with existing device",
                );
            }
        }
        Err(error) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
    }
    match repository.start_backup_session(
        &payload.device,
        payload.scopes,
        payload.proposed_idle_policy,
    ) {
        Ok(session) => (
            StatusCode::CREATED,
            Json(serde_json::json!({ "session": session })),
        )
            .into_response(),
        Err(error) => api_error(StatusCode::BAD_REQUEST, &error.to_string()),
    }
}

async fn upload_chunk(
    State(state): State<Arc<AppState>>,
    Path((session_id, device_id, requested_chunk_id)): Path<(String, String, String)>,
    Query(query): Query<ChunkUploadQuery>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some((_token, master_key)) = authorize_local_transfer(&state, &headers) else {
        return transfer_auth_failure(&state);
    };
    if body.is_empty() || body.len() > MAX_CHUNK_BYTES {
        return api_error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "chunk must contain 1 to 4194304 bytes",
        );
    }
    let (chunk_id, digest) = chunk_identity(&body);
    if chunk_id != requested_chunk_id {
        return api_error(
            StatusCode::BAD_REQUEST,
            "chunk id does not match payload digest",
        );
    }

    let _guard = state.transfer_lock.lock().await;
    let repository = match Repository::load(state.config.repository_root.clone()) {
        Ok(repository) => repository,
        Err(error) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
    };
    let session = match repository.get_backup_session(&session_id) {
        Ok(Some(session)) => session,
        Ok(None) => return api_error(StatusCode::NOT_FOUND, "backup session not found"),
        Err(error) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
    };
    if !safe_identifier(&session.device.device_slug) || session.device.device_id != device_id {
        return api_error(StatusCode::FORBIDDEN, "device does not own backup session");
    }
    if session.state != backup_core::types::BackupSessionState::Open {
        return api_error(StatusCode::CONFLICT, "backup session is not open");
    }

    let descriptor = ChunkDescriptor {
        chunk_id,
        offset: query.offset,
        length: body.len() as u64,
        digest,
        nonce: Vec::new(),
        compression: CompressionKind::None,
    };
    match repository.put_chunk(&session_id, &session.device, &descriptor, &body, master_key) {
        Ok(stored) => (
            StatusCode::OK,
            Json(serde_json::json!({
                "accepted": true,
                "chunkId": stored.chunk_id,
                "length": stored.length,
                "offset": stored.offset,
                "digest": stored.digest,
                "nonce": stored.nonce,
                "compression": stored.compression,
            })),
        )
            .into_response(),
        Err(error) => api_error(StatusCode::BAD_REQUEST, &error.to_string()),
    }
}

async fn commit_local_snapshot(
    State(state): State<Arc<AppState>>,
    Path(session_id): Path<String>,
    headers: HeaderMap,
    Json(manifest): Json<SnapshotManifest>,
) -> Response {
    let Some((_token, master_key)) = authorize_local_transfer(&state, &headers) else {
        return transfer_auth_failure(&state);
    };
    let _guard = state.transfer_lock.lock().await;
    let repository = match Repository::load(state.config.repository_root.clone()) {
        Ok(repository) => repository,
        Err(error) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
    };
    if !safe_identifier(&manifest.snapshot_id)
        || !safe_identifier(&manifest.device.device_slug)
        || manifest.repository_id != repository.state.repository_id
    {
        return api_error(
            StatusCode::BAD_REQUEST,
            "invalid snapshot, device slug or repository id",
        );
    }
    let session = match repository.get_backup_session(&session_id) {
        Ok(Some(session)) => session,
        Ok(None) => return api_error(StatusCode::NOT_FOUND, "backup session not found"),
        Err(error) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
    };
    if session.device != manifest.device {
        return api_error(
            StatusCode::FORBIDDEN,
            "snapshot device does not match session",
        );
    }
    if session.state != backup_core::types::BackupSessionState::Open {
        return api_error(StatusCode::CONFLICT, "backup session is not open");
    }
    if !valid_manifest_layout(&manifest) {
        return api_error(
            StatusCode::BAD_REQUEST,
            "invalid snapshot file or chunk layout",
        );
    }
    match repository.get_snapshot(&manifest.snapshot_id) {
        Ok(Some(_)) => {
            return api_error(StatusCode::CONFLICT, "snapshot identifier already exists");
        }
        Ok(None) => {}
        Err(error) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
    }
    match repository.commit_snapshot(&session_id, &manifest, master_key) {
        Ok(snapshot) => (
            StatusCode::CREATED,
            Json(serde_json::json!({ "snapshot": snapshot })),
        )
            .into_response(),
        Err(error) => api_error(StatusCode::BAD_REQUEST, &error.to_string()),
    }
}

async fn download_file_range(
    State(state): State<Arc<AppState>>,
    Path(snapshot_id): Path<String>,
    Query(query): Query<RestoreFileQuery>,
    headers: HeaderMap,
) -> Response {
    let Some((_token, master_key)) = authorize_local_transfer(&state, &headers) else {
        return transfer_auth_failure(&state);
    };
    if query.max_bytes == 0 || query.max_bytes > MAX_CHUNK_BYTES as u64 {
        return api_error(
            StatusCode::BAD_REQUEST,
            "maxBytes must be between 1 and 4194304",
        );
    }
    let relative_path = Utf8PathBuf::from(query.path);
    let _guard = state.transfer_lock.lock().await;
    let repository = match Repository::load(state.config.repository_root.clone()) {
        Ok(repository) => repository,
        Err(error) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
    };
    let (total_size, bytes) = match repository.read_file_range(
        &snapshot_id,
        Utf8Path::new(relative_path.as_str()),
        query.offset,
        query.max_bytes,
        master_key,
    ) {
        Ok(result) => result,
        Err(backup_core::BackupError::NotFound(_)) => {
            return api_error(StatusCode::NOT_FOUND, "snapshot file not found");
        }
        Err(error) => return api_error(StatusCode::BAD_REQUEST, &error.to_string()),
    };

    let end = query.offset.saturating_add(bytes.len() as u64);
    if bytes.is_empty() && total_size > 0 {
        let mut response = api_error(
            StatusCode::RANGE_NOT_SATISFIABLE,
            "range starts at or past end of file",
        );
        response.headers_mut().insert(
            header::CONTENT_RANGE,
            HeaderValue::from_str(&format!("bytes */{total_size}"))
                .expect("numeric content range is a valid header"),
        );
        return response;
    }
    let content_range = if total_size == 0 {
        "bytes */0".to_owned()
    } else {
        format!(
            "bytes {}-{}/{}",
            query.offset,
            end.saturating_sub(1),
            total_size
        )
    };
    let mut response = Response::new(Body::from(bytes));
    *response.status_mut() = StatusCode::PARTIAL_CONTENT;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    response
        .headers_mut()
        .insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    response.headers_mut().insert(
        header::CONTENT_RANGE,
        HeaderValue::from_str(&content_range).expect("numeric content range is a valid header"),
    );
    response.headers_mut().insert(
        "x-backup-file-size",
        HeaderValue::from_str(&total_size.to_string()).expect("file size is a valid header"),
    );
    response
}

fn safe_identifier(value: &str) -> bool {
    let upper = value.to_ascii_uppercase();
    let reserved = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    value.len() <= 128
        && value
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        && !reserved.contains(&upper.as_str())
}

fn valid_manifest_layout(manifest: &SnapshotManifest) -> bool {
    use std::collections::{HashMap, HashSet};
    let mut lengths = HashMap::new();
    for chunk in &manifest.chunks {
        if chunk.chunk_id.len() != 64
            || !chunk.chunk_id.bytes().all(|byte| byte.is_ascii_hexdigit())
            || chunk.length == 0
            || chunk.length > MAX_CHUNK_BYTES as u64
            || lengths
                .insert(chunk.chunk_id.as_str(), chunk.length)
                .is_some()
        {
            return false;
        }
    }
    let mut paths = HashSet::new();
    let mut total = 0_u64;
    for file in &manifest.files {
        let path = file.relative_path.as_str();
        if path.is_empty()
            || path.split(['/', '\\']).any(|part| {
                part.is_empty()
                    || part == "."
                    || part == ".."
                    || part.contains(':')
                    || part.chars().any(char::is_control)
            })
            || !paths.insert(path.replace('\\', "/").to_lowercase())
        {
            return false;
        }
        let size = file
            .chunk_ids
            .iter()
            .try_fold(0_u64, |sum, id| sum.checked_add(*lengths.get(id.as_str())?));
        if size != Some(file.original_size) {
            return false;
        }
        let Some(next_total) = total.checked_add(file.original_size) else {
            return false;
        };
        total = next_total;
    }
    total == manifest.total_bytes
}

fn authorize_local_transfer<'a>(
    state: &'a AppState,
    headers: &HeaderMap,
) -> Option<(&'a str, &'a [u8; 32])> {
    if !state.loopback_only {
        return None;
    }
    let token = state.api_token.as_deref()?;
    if token.len() < 32 {
        return None;
    }
    let supplied = headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")?;
    let supplied_bytes = supplied.as_bytes();
    let expected_bytes = token.as_bytes();
    if supplied_bytes.len() != expected_bytes.len() {
        return None;
    }
    let mismatch = supplied_bytes
        .iter()
        .zip(expected_bytes)
        .fold(0_u8, |mismatch, (left, right)| mismatch | (left ^ right));
    if mismatch != 0 {
        return None;
    }
    Some((token, state.master_key.as_ref()?))
}

fn transfer_auth_failure(state: &AppState) -> Response {
    if !state.loopback_only {
        api_error(
            StatusCode::FORBIDDEN,
            "backup data transfer is restricted to loopback service binds",
        )
    } else if state
        .api_token
        .as_deref()
        .is_none_or(|token| token.len() < 32)
        || state.master_key.is_none()
    {
        api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "set BACKUP_SERVICE_TOKEN (32 or more random bytes) and BACKUP_SERVICE_MASTER_KEY (64 hex characters)",
        )
    } else {
        api_error(StatusCode::UNAUTHORIZED, "valid bearer token required")
    }
}

fn api_error(status: StatusCode, message: &str) -> Response {
    (status, Json(serde_json::json!({ "error": message }))).into_response()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode, header},
    };
    use backup_core::{
        chunking::chunk_identity,
        repository::Repository,
        types::{
            BackupScope, BackupScopeKind, DeviceIdentity, FileEntry, RepositoryConfig,
            SnapshotManifest,
        },
    };
    use camino::Utf8PathBuf;
    use time::OffsetDateTime;
    use tower::ServiceExt;

    use super::{AppState, app};
    use crate::{application::ServiceApplication, config::ServiceConfig};

    const TOKEN: &str = "test-only-secret-token-long-enough-for-the-local-data-api";

    fn state() -> (Arc<AppState>, Utf8PathBuf, DeviceIdentity) {
        let root = Utf8PathBuf::from_path_buf(
            std::env::temp_dir().join(format!("backup-service-transfer-{}", uuid::Uuid::now_v7())),
        )
        .unwrap();
        let config = ServiceConfig {
            bind: "127.0.0.1:7811".to_owned(),
            repository_root: root.clone(),
            volume_guid: "{test-transfer-guid}".to_owned(),
            drive_label: Some("Transfer Test".to_owned()),
        };
        Repository::bootstrap(RepositoryConfig {
            volume_guid: config.volume_guid.clone(),
            drive_label: config.drive_label.clone(),
            repository_root: root.clone(),
            max_repository_bytes: None,
            telemetry_opt_in: false,
        })
        .unwrap();
        let device = DeviceIdentity {
            device_id: "transfer-phone".to_owned(),
            display_name: "Transfer phone".to_owned(),
            device_slug: "transfer-phone".to_owned(),
            platform: "android".to_owned(),
            certificate_fingerprint: None,
        };
        let state = Arc::new(AppState {
            application: ServiceApplication::new(config.clone()),
            config,
            api_token: Some(Arc::from(TOKEN)),
            master_key: Some([0x5a; 32]),
            loopback_only: true,
            transfer_lock: Arc::new(tokio::sync::Mutex::new(())),
        });
        (state, root, device)
    }

    #[tokio::test]
    async fn authenticated_chunk_upload_is_idempotent_and_supports_bounded_restore() {
        let (state, root, device) = state();
        let start_response = app(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/sessions")
                    .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&serde_json::json!({
                            "device": device,
                            "scopes": [],
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(start_response.status(), StatusCode::CREATED);
        let session_json = to_bytes(start_response.into_body(), 4096).await.unwrap();
        let session_id = serde_json::from_slice::<serde_json::Value>(&session_json).unwrap()
            ["session"]["session_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let payloads = [(0_u64, b"hello ".as_slice()), (6_u64, b"world".as_slice())];
        let mut descriptors = Vec::new();
        let repository = Repository::load(root.clone()).unwrap();

        for (offset, payload) in payloads {
            let (chunk_id, digest) = chunk_identity(payload);
            let uri = format!(
                "/api/v1/sessions/{session_id}/devices/{}/chunks/{chunk_id}?offset={offset}",
                device.device_id
            );
            let rejected = app(state.clone())
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri(&uri)
                        .body(Body::from(payload))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(rejected.status(), StatusCode::UNAUTHORIZED);

            let request = || {
                Request::builder()
                    .method("POST")
                    .uri(&uri)
                    .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
                    .body(Body::from(payload))
                    .unwrap()
            };
            let (first, second) = tokio::join!(
                app(state.clone()).oneshot(request()),
                app(state.clone()).oneshot(request()),
            );
            assert_eq!(first.unwrap().status(), StatusCode::OK);
            assert_eq!(second.unwrap().status(), StatusCode::OK);
            let mut stored = repository.get_chunk_metadata(&chunk_id).unwrap().unwrap();
            stored.offset = offset;
            assert_eq!(stored.digest, digest);
            assert_eq!(stored.length, payload.len() as u64);
            descriptors.push(stored);
        }

        assert_eq!(repository.repository_health().unwrap().chunk_count, 2);
        let file = FileEntry {
            relative_path: Utf8PathBuf::from("DCIM/photo.bin"),
            original_size: 11,
            chunk_ids: descriptors
                .iter()
                .map(|chunk| chunk.chunk_id.clone())
                .collect(),
        };
        let snapshot_body = serde_json::to_vec(&SnapshotManifest {
            snapshot_id: "transfer-snapshot".to_owned(),
            repository_id: repository.state.repository_id.clone(),
            device: device.clone(),
            scopes: vec![BackupScope {
                kind: BackupScopeKind::Photos,
                include_patterns: Vec::new(),
                exclude_patterns: Vec::new(),
            }],
            files: vec![file],
            chunks: descriptors,
            total_bytes: 11,
            created_at: OffsetDateTime::now_utc(),
            manifest_version: 1,
            signature: None,
        })
        .unwrap();
        let commit_response = app(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/sessions/{session_id}/snapshots"))
                    .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(snapshot_body.clone()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(commit_response.status(), StatusCode::CREATED);
        let replay = app(state.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/sessions/{session_id}/snapshots"))
                    .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(snapshot_body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(replay.status(), StatusCode::CONFLICT);

        let response = app(state)
            .oneshot(
                Request::builder()
                    .uri("/api/v1/snapshots/transfer-snapshot/files?path=DCIM%2Fphoto.bin&offset=3&maxBytes=5")
                    .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(response.headers()[header::CONTENT_RANGE], "bytes 3-7/11");
        assert_eq!(response.headers()["x-backup-file-size"], "11");
        let body = to_bytes(response.into_body(), 16).await.unwrap();
        assert_eq!(&body[..], b"lo wo");
        let _ = std::fs::remove_dir_all(root.as_str());
    }

    #[tokio::test]
    async fn rejects_unsafe_device_slug() {
        let (state, root, mut device) = state();
        device.device_slug = "../escape".to_owned();
        let response = app(state)
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/sessions")
                    .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&serde_json::json!({"device": device})).unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert!(
            Repository::load(root.clone())
                .unwrap()
                .list_devices()
                .unwrap()
                .is_empty()
        );
        let _ = std::fs::remove_dir_all(root.as_str());
    }

    #[tokio::test]
    async fn rejects_body_larger_than_one_chunk_before_repository_write() {
        let (state, root, _device) = state();
        let too_large = vec![b'x'; 4 * 1024 * 1024 + 1];
        let request = Request::builder()
            .method("POST")
            .uri("/api/v1/sessions/unknown/devices/phone/chunks/invalid")
            .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
            .body(Body::from(too_large))
            .unwrap();
        let response = app(state).oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(
            Repository::load(root.clone())
                .unwrap()
                .repository_health()
                .unwrap()
                .chunk_count,
            0
        );
        let _ = std::fs::remove_dir_all(root.as_str());
    }

    #[tokio::test]
    async fn missing_master_key_disables_transfer_even_with_valid_bearer_token() {
        let (mut state, root, _) = state();
        Arc::get_mut(&mut state).unwrap().master_key = None;
        let response = app(state)
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/sessions")
                    .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"device":{"device_id":"phone","display_name":"Phone","device_slug":"phone","platform":"android","certificate_fingerprint":null},"scopes":[]}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        let _ = std::fs::remove_dir_all(root.as_str());
    }
}
