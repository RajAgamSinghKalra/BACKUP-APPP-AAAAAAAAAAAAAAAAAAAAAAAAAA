#[cfg(windows)]
use std::ffi::OsString;

#[cfg(windows)]
use windows_service::{define_windows_service, service_dispatcher};

#[cfg(windows)]
define_windows_service!(ffi_service_main, my_service_main);

#[cfg(windows)]
fn my_service_main(_arguments: Vec<OsString>) {
    let _ = tracing_subscriber::fmt()
        .with_env_filter("backup_service=info")
        .try_init();
}

#[cfg(windows)]
pub fn run_windows_service() -> anyhow::Result<()> {
    service_dispatcher::start("BackupDeviceService", ffi_service_main)?;
    Ok(())
}

#[cfg(not(windows))]
pub fn run_windows_service() -> anyhow::Result<()> {
    anyhow::bail!("windows service mode is only available on Windows")
}
