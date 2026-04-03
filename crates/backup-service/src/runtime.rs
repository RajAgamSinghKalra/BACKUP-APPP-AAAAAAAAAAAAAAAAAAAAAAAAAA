use std::sync::Arc;

use axum::{
    Json, Router,
    extract::State,
    response::IntoResponse,
    routing::{get, post},
};
use backup_protocol::backupdevice::v1 as proto;
use serde::{Deserialize, Serialize};

use crate::{application::ServiceApplication, config::ServiceConfig};

#[derive(Clone)]
pub struct AppState {
    pub config: ServiceConfig,
    pub application: ServiceApplication,
}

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
    Json(payload): Json<BootstrapRepositoryBody>,
) -> impl IntoResponse {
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
