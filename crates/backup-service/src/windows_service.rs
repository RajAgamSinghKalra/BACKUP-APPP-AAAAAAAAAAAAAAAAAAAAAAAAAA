use crate::config::ServiceConfig;

#[cfg(windows)]
mod host {
    use std::{
        ffi::OsString,
        sync::{Mutex, OnceLock},
        time::Duration,
    };

    use tokio::sync::oneshot;
    use windows_service::{
        define_windows_service,
        service::{
            ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus,
            ServiceType,
        },
        service_control_handler::{self, ServiceControlHandlerResult, ServiceStatusHandle},
        service_dispatcher,
    };

    use super::ServiceConfig;

    const NAME: &str = "BackupDeviceService";
    static CONFIG: OnceLock<ServiceConfig> = OnceLock::new();
    define_windows_service!(ffi_service_main, my_service_main);

    pub fn run(config: ServiceConfig) -> anyhow::Result<()> {
        CONFIG
            .set(config)
            .map_err(|_| anyhow::anyhow!("service already configured"))?;
        service_dispatcher::start(NAME, ffi_service_main)?;
        Ok(())
    }

    fn my_service_main(_arguments: Vec<OsString>) {
        if let Err(error) = run_service() {
            tracing::error!("Windows service exited: {error}");
        }
    }

    fn status(handle: &ServiceStatusHandle, state: ServiceState, code: u32) -> anyhow::Result<()> {
        handle.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: state,
            controls_accepted: if state == ServiceState::Running {
                ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN
            } else {
                ServiceControlAccept::empty()
            },
            exit_code: ServiceExitCode::Win32(code),
            checkpoint: if state == ServiceState::StartPending {
                1
            } else {
                0
            },
            wait_hint: if state == ServiceState::StartPending {
                Duration::from_secs(10)
            } else {
                Duration::default()
            },
            process_id: None,
        })?;
        Ok(())
    }

    fn run_service() -> anyhow::Result<()> {
        let (sender, receiver) = oneshot::channel::<()>();
        let signal = Mutex::new(Some(sender));
        let handler = move |control| match control {
            ServiceControl::Stop | ServiceControl::Shutdown => {
                if let Ok(mut sender) = signal.lock() {
                    if let Some(sender) = sender.take() {
                        let _ = sender.send(());
                    }
                }
                ServiceControlHandlerResult::NoError
            }
            ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
            _ => ServiceControlHandlerResult::NotImplemented,
        };
        let handle = service_control_handler::register(NAME, handler)?;
        status(&handle, ServiceState::StartPending, 0)?;

        let result = (|| -> anyhow::Result<()> {
            let config = CONFIG
                .get()
                .ok_or_else(|| anyhow::anyhow!("service configuration missing"))?;
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()?;
            runtime.block_on(async {
                // An unconfigured installation registers a service but has no HTTP listener.
                // Never expose unauthenticated repository bootstrap under the privileged account.
                let token = std::env::var("BACKUP_SERVICE_TOKEN").ok();
                let key = crate::configured_master_key();
                if token.is_none() && std::env::var_os("BACKUP_SERVICE_MASTER_KEY").is_none() {
                    status(&handle, ServiceState::Running, 0)?;
                    let _ = receiver.await;
                    return Ok(());
                }
                anyhow::ensure!(
                    token.as_deref().is_some_and(|value| value.len() >= 32) && key.is_some()
                    && config.repository_root.is_absolute()
                    && config.bind.parse::<std::net::SocketAddr>().is_ok_and(|address| address.ip().is_loopback()),
                    "configured service requires valid secrets, an absolute repository path and a loopback bind"
                );
                let (listener, router) = crate::prepare_http(config.clone()).await?;
                status(&handle, ServiceState::Running, 0)?;
                axum::serve(listener, router).with_graceful_shutdown(async { let _ = receiver.await; }).await?;
                Ok(())
            })
        })();
        status(
            &handle,
            ServiceState::Stopped,
            if result.is_ok() { 0 } else { 1 },
        )?;
        result
    }
}

#[cfg(windows)]
pub fn run_windows_service(config: ServiceConfig) -> anyhow::Result<()> {
    host::run(config)
}

#[cfg(not(windows))]
pub fn run_windows_service(_config: ServiceConfig) -> anyhow::Result<()> {
    anyhow::bail!("windows service mode is only available on Windows")
}
