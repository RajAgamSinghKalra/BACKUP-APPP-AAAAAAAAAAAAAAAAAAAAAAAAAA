mod application;
mod config;
mod runtime;
mod windows_service;

use std::path::PathBuf;
use std::sync::Arc;

use axum::serve;
use backup_core::{RepositoryConfig, repository::Repository};
use camino::Utf8PathBuf;
use clap::{Parser, Subcommand};
use tokio::net::TcpListener;
use tower_http::trace::TraceLayer;
use tracing::info;

use crate::{
    application::ServiceApplication,
    config::ServiceConfig,
    runtime::{AppState, app},
};

#[derive(Debug, Parser)]
struct Cli {
    #[command(flatten)]
    config: ServiceConfig,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    Serve,
    WindowsService,
    Smoke {
        #[arg(long)]
        repository_root: Option<PathBuf>,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter("backup_service=info,tower_http=info")
        .init();

    let cli = Cli::parse();
    match cli.command.unwrap_or(Command::Serve) {
        Command::Serve => serve_http(cli.config).await,
        Command::WindowsService => windows_service::run_windows_service(cli.config),
        Command::Smoke { repository_root } => run_smoke(repository_root),
    }
}

async fn serve_http(config: ServiceConfig) -> anyhow::Result<()> {
    let (listener, app) = prepare_http(config).await?;
    serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

async fn prepare_http(config: ServiceConfig) -> anyhow::Result<(TcpListener, axum::Router)> {
    let loopback_only = config
        .bind
        .parse::<std::net::SocketAddr>()
        .is_ok_and(|address| address.ip().is_loopback());
    let app = app(Arc::new(AppState {
        application: ServiceApplication::new(config.clone()),
        config: config.clone(),
        api_token: std::env::var("BACKUP_SERVICE_TOKEN")
            .ok()
            .map(std::sync::Arc::<str>::from),
        master_key: configured_master_key(),
        loopback_only,
        transfer_lock: Arc::new(tokio::sync::Mutex::new(())),
    }))
    .layer(TraceLayer::new_for_http());

    let listener = TcpListener::bind(&config.bind).await?;
    info!("backup service listening on {}", config.bind);
    Ok((listener, app))
}

fn configured_master_key() -> Option<[u8; 32]> {
    let encoded = std::env::var("BACKUP_SERVICE_MASTER_KEY").ok()?;
    let decoded = hex::decode(encoded).ok()?;
    decoded.try_into().ok()
}

fn run_smoke(repository_root: Option<PathBuf>) -> anyhow::Result<()> {
    let root = repository_root.unwrap_or_else(|| {
        std::env::temp_dir().join(format!("backup-device-smoke-{}", uuid::Uuid::now_v7()))
    });

    let repository = Repository::bootstrap(RepositoryConfig {
        volume_guid: "{smoke-volume-guid}".to_owned(),
        drive_label: Some("Smoke Backup Drive".to_owned()),
        repository_root: Utf8PathBuf::from_path_buf(root.clone()).map_err(|path| {
            anyhow::anyhow!("repository path is not valid UTF-8: {}", path.display())
        })?,
        max_repository_bytes: None,
        telemetry_opt_in: false,
    })?;

    let summary = repository.summary()?;
    println!(
        "{}",
        serde_json::json!({
            "status": "ok",
            "repositoryId": summary.repository_id,
            "root": root,
            "deviceCount": summary.device_count,
            "snapshotCount": summary.snapshot_count,
        })
    );
    Ok(())
}
