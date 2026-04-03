use camino::Utf8PathBuf;
use clap::Parser;

#[derive(Debug, Parser, Clone)]
#[command(
    name = "backup-service",
    about = "Backup Device Windows-first service host"
)]
pub struct ServiceConfig {
    #[arg(long, env = "BACKUP_SERVICE_BIND", default_value = "127.0.0.1:7811")]
    pub bind: String,
    #[arg(
        long,
        env = "BACKUP_SERVICE_REPOSITORY",
        default_value = "./.data/repository"
    )]
    pub repository_root: Utf8PathBuf,
    #[arg(
        long,
        env = "BACKUP_SERVICE_VOLUME_GUID",
        default_value = "{bootstrap-volume-guid}"
    )]
    pub volume_guid: String,
    #[arg(long, env = "BACKUP_SERVICE_DRIVE_LABEL")]
    pub drive_label: Option<String>,
}
