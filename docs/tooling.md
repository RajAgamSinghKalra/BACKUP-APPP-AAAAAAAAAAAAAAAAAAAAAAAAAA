# Tooling And Build Reliability

## Canonical commands

- `pnpm run bootstrap`
  - Windows-first setup and remediation for Rust, WiX local tools, Android SDK tooling, and Gradle wrapper generation.
- `pnpm run doctor`
  - Reports prerequisite and build-health status in human-readable form.
- `pnpm run doctor:json`
  - Same report in machine-readable JSON for CI or diagnostics tooling.
- `pnpm run check`
  - Full validation gate: doctor, formatting, Rust checks, desktop checks, Android checks, packaging, and smoke tests.
- `pnpm run build:all`
  - Produces all supported build outputs.
- `pnpm run test:all`
  - Runs all supported automated tests and smoke checks.
- `pnpm run package:windows`
  - Builds the custom WiX MSI installer from staged binaries.

## Target filtering

Most root orchestration commands accept `--targets=`:

```bash
pnpm run check -- --targets=rust,desktop
pnpm run build:all -- --targets=android
```

Supported target values:

- `rust`
- `desktop`
- `android`
- `windows-package`

## Expected artifacts

- `target/release/backup-service.exe`
- `target/release/backup_platform_desktop.exe`
- `artifacts/windows/BackupDevice.msi`
- `apps/android/app/build/outputs/apk/debug/app-debug.apk`

## Common failures

- `pnpm run doctor` reports missing Rust:
  - Run `pnpm run bootstrap` from an elevated or normal Windows shell with `winget` available.
- `pnpm run doctor` reports missing Visual Studio Build Tools:
  - Install Visual Studio 2022 Build Tools with the C++ workload; bootstrap intentionally does not automate this heavyweight prerequisite.
- `pnpm run doctor` reports missing WebView2:
  - Install `Microsoft.EdgeWebView2Runtime`.
- Android wrapper missing:
  - Run `pnpm run bootstrap` to generate `gradlew` using the pinned Gradle distribution.
- WiX packaging fails:
  - Run `dotnet tool restore` and then retry `pnpm run package:windows`.

## CI expectations

- CI should prefer root commands over bespoke folder-local commands.
- Windows CI validates Rust, desktop, service, packaging, and MSI smoke.
- Android CI uses the committed Gradle wrapper and runs unit, lint, build, and instrumentation smoke flows.
