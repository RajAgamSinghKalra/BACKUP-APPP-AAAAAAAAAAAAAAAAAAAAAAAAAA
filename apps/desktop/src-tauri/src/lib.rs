use backup_core::{RepositoryConfig, repository::Repository};
use camino::Utf8PathBuf;
use serde::Deserialize;
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PlatformSnapshot {
    app_name: &'static str,
    environment: &'static str,
    device_count: usize,
    healthy_devices: usize,
    degraded_devices: usize,
    repository_root: Option<String>,
}

#[tauri::command]
fn platform_snapshot() -> PlatformSnapshot {
    PlatformSnapshot {
        app_name: "Backup Platform Desktop",
        environment: if cfg!(debug_assertions) {
            "development"
        } else {
            "production"
        },
        device_count: 4,
        healthy_devices: 1,
        degraded_devices: 3,
        repository_root: None,
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RepositoryBootstrapRequest {
    config: RepositoryBootstrapConfig,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RepositoryBootstrapConfig {
    repository_root: String,
    volume_guid: String,
    drive_label: String,
    max_repository_bytes: Option<u64>,
    telemetry_opt_in: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RepositoryBootstrapResponse {
    repository: RepositorySummaryResponse,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RepositorySummaryResponse {
    repository_id: String,
    repository_root: String,
    volume_guid: String,
    drive_label: String,
    max_repository_bytes: u64,
    created_at: TimestampResponse,
    device_count: u32,
    snapshot_count: u32,
}

#[derive(Debug, Serialize)]
struct TimestampResponse {
    seconds: i64,
    nanos: i32,
}

#[tauri::command]
fn bootstrap_repository(
    request: RepositoryBootstrapRequest,
) -> Result<RepositoryBootstrapResponse, String> {
    let repository = Repository::bootstrap(RepositoryConfig {
        volume_guid: request.config.volume_guid,
        drive_label: (!request.config.drive_label.trim().is_empty())
            .then_some(request.config.drive_label),
        repository_root: Utf8PathBuf::from(request.config.repository_root),
        max_repository_bytes: request.config.max_repository_bytes,
        telemetry_opt_in: request.config.telemetry_opt_in,
    })
    .map_err(|error| error.to_string())?;
    let summary = repository.summary().map_err(|error| error.to_string())?;

    Ok(RepositoryBootstrapResponse {
        repository: RepositorySummaryResponse {
            repository_id: summary.repository_id,
            repository_root: summary.repository_root.to_string(),
            volume_guid: summary.volume_guid,
            drive_label: summary.drive_label.unwrap_or_default(),
            max_repository_bytes: summary.max_repository_bytes.unwrap_or_default(),
            created_at: TimestampResponse {
                seconds: summary.created_at.unix_timestamp(),
                nanos: summary.created_at.nanosecond() as i32,
            },
            device_count: summary.device_count,
            snapshot_count: summary.snapshot_count,
        },
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            platform_snapshot,
            bootstrap_repository
        ])
        .run(tauri::generate_context!())
        .expect("error while running backup platform desktop");
}
