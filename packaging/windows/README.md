# Windows Packaging

This directory contains the WiX Toolset installer for the Windows installer.

## Goals

- Install the Windows background service
- Install the desktop Tauri shell
- Register the Windows Service Control Manager host with start/stop behavior
- Reserve room for firewall rules, signed binaries, and upgrade handling

## Current assumptions

- `backup-service.exe` is produced under `target/release`
- The desktop executable is produced under `target/release`
- Drive selection happens in-app during first-run onboarding, not inside MSI UI

## Next steps

- Add service account hardening and recovery policy
- Add firewall exception authoring for local pair/transfer ports
- Bind installer versioning to GitHub release automation
- Add upgrade, downgrade, and uninstall validation tests

An installation without configured service secrets and an absolute repository path starts without an HTTP listener. See [local transfer protocol](../../docs/local-transfer-protocol.md) for development and configuration details.
