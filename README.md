# Backup Device

Backup Device is an attempt to turn a Windows PC into a private backup hub for Android phones.

The long-term idea is simple:

- pick a backup drive on your PC
- pair one or more Android phones
- choose what each phone should back up
- let the backup run quietly in the background when both devices are idle enough
- keep the data on hardware you own instead of shipping backup payloads to a third-party cloud

## Before Anything Else

This project is **not finished**.

Right now, this repository is best described as a serious, buildable prototype with real core infrastructure behind it, not a product you should trust with irreplaceable data.

Please do **not** use this as your only backup solution yet.

## What This Repository Is Today

The project already has real code across all three major parts of the system:

- a Rust core for repository metadata, chunk storage, integrity checks, retention, and shared domain logic
- a Windows-first service layer in Rust
- a Tauri 2 desktop app with a React frontend
- a native Android app written in Kotlin with Jetpack Compose, WorkManager, and DataStore

It is not just a mock UI repo anymore. The storage engine is real, the contracts are shared, and the workspace builds.

## What Is Actually Implemented

The current state is roughly this:

- the monorepo structure is in place and buildable
- protobuf contracts are the canonical shared API/model source
- Rust, desktop, and Android all compile against the same contract model
- repository metadata is stored in SQLite
- the core repository engine now supports:
  - content-addressed chunks
  - BLAKE3 chunk identity
  - optional zstd compression
  - XChaCha20-Poly1305 encrypted payload storage
  - repo-wide physical dedupe
  - signed snapshot manifests using a keyed MAC
  - integrity scan reports
  - retention planning and pruning
  - repository health/accounting
- legacy metadata import paths exist so older repository metadata can be upgraded into the SQLite-backed model
- the Windows packaging/tooling path exists, including a custom WiX-based installer flow
- Android wrapper-based builds, lint, and unit tests are wired up
- CI-style root commands exist for bootstrap, doctor, builds, checks, and tests

## What Is Not Done Yet

This is the part that matters most if you are evaluating the repo.

The project is still incomplete in several important ways:

- phone-to-PC pairing is not finished as a production onboarding flow
- real LAN transfer and USB-tethered transfer are not finished end to end
- remote direct backup over the internet is not implemented end to end
- Android source scanning and permissions are only partially implemented
- the Windows service behavior is not hardened to production level yet
- restore UX and restore workflows are not complete
- platform key persistence and recovery-key UX are not complete
- installer signing, production release signing, and store-grade distribution are not complete
- the desktop and Android apps still contain shell/UI scaffolding in places where production behavior needs to be connected

If you are looking for a polished backup product, this repository is not there yet.

If you are looking for a substantial open-source foundation that is actively being built toward that goal, this is that.

## Current Development Status

The easiest way to think about the repo is by phase:

- Phase 1: Tooling and build reliability
  - done
- Phase 2: Shared contracts and persistence model
  - done
- Phase 3: Core repository engine
  - done

The next big phases are the real application path:

- desktop-to-service integration
- Android file discovery and permissions
- background scheduling
- secure pairing and key management
- local transfer protocol
- restore system
- Windows hardening
- remote backup

## Project Shape

### Desktop

- Tauri 2
- React 19
- TypeScript

The desktop app is meant to be the operator console for:

- first-run setup
- drive selection
- device management
- restore flows
- health and diagnostics

### Android

- Kotlin
- Jetpack Compose
- WorkManager
- DataStore

The Android app is meant to handle:

- backup scope selection
- permission flows
- scheduling constraints
- background execution
- eventual transfer to the PC

### Core

- Rust
- SQLite
- protobuf/gRPC-style service contracts

The core engine is where the important storage work lives:

- repository layout
- manifests
- chunk metadata
- dedupe
- retention
- integrity
- restore-safe data reconstruction

## Repository Layout

- `apps/android`
  - Android app
- `apps/desktop`
  - desktop frontend and Tauri app
- `crates/backup-core`
  - shared Rust domain logic and repository engine
- `crates/backup-protocol`
  - generated/shared protocol crate
- `crates/backup-service`
  - Windows-first service host
- `proto`
  - canonical protobuf contracts
- `packaging/windows`
  - WiX installer files
- `docs`
  - architecture, threat model, and tooling notes

## Backup Repository Layout

The backup repository itself is designed around a user-selected drive:

```text
<drive>/backup/
  _system/
    certificates/
    chunks/
    config/
    diagnostics/
    manifests/
    metadata.db
  <device-slug>/
    snapshots/
    staging/
```

Important detail:

- chunk payloads are stored repo-wide in `_system/chunks/`
- per-device folders are for device-specific snapshot views and staging, not duplicated physical storage

## Security Direction

The security model matters a lot for a project like this.

The intended design is:

- backup payloads stay on infrastructure the user owns
- chunks are encrypted before durable storage
- manifests are signed
- restore paths are validated inside the service
- pairing is explicit and trust-based
- telemetry is local-first and opt-in

Some of that is already in the codebase today. Some of it is still planned work. The full threat model is in [`docs/threat-model.md`](./docs/threat-model.md).

## Build And Validation

This repo is Windows-first for local development right now.

### Main commands

```bash
pnpm run bootstrap
pnpm run doctor
pnpm run check
pnpm run build:all
pnpm run test:all
```

### Useful targeted commands

```bash
pnpm run check -- --targets=rust,desktop,android
pnpm run test:all -- --targets=rust,desktop,android
pnpm run package:windows
pnpm run proto:generate
```

### Typical prerequisites

- Windows 10 or 11
- Rust stable MSVC toolchain
- Node.js 24
- pnpm 9
- Java 21
- Android SDK and command-line tools
- Visual Studio Build Tools with the C++ workload
- WebView2 runtime
- WiX local tooling

More detail is in [`docs/tooling.md`](./docs/tooling.md).

## What Has Been Verified Recently

The current tree has been validated with the projectâ€™s root commands, including:

- Rust fmt/clippy/test
- desktop build/typecheck flows
- Android lint, unit tests, and debug build
- shared proto generation
- workspace-wide `check` and `test:all` runs

One important caveat remains:

- Android instrumentation smoke still depends on a connected device or emulator, so that part can be skipped on machines without one

## If You Clone This Repo Today

You should expect:

- a buildable codebase
- a real repository engine
- partially connected application layers
- honest rough edges
- missing production features

You should **not** expect:

- a drop-in replacement for Google Photos, Syncthing, or a mature backup product
- finished mobile-to-desktop backup flows
- polished onboarding
- release-ready binaries for real users

## Why Open Source It This Early

Because this kind of product is better when the design is visible.

Backup software touches data ownership, encryption, restore safety, deletion semantics, permissions, and background execution. Those things should be inspectable. The goal here is to build in public, not hide the hard parts behind marketing language.

## Contributing

Contributions are welcome, especially in:

- Rust engine correctness
- desktop-to-service integration
- Android permission and storage handling
- testing
- installer reliability
- documentation
- threat-model review

Start with [`CONTRIBUTING.md`](./CONTRIBUTING.md).

If you are changing anything related to data safety, restore behavior, permissions, crypto, or network trust, expect that to need tests and documentation updates.

## Security Reports

Please do not open public issues for security vulnerabilities.

Use the reporting guidance in [`SECURITY.md`](./SECURITY.md).

## Documentation

- [`docs/architecture.md`](./docs/architecture.md)
- [`docs/tooling.md`](./docs/tooling.md)
- [`docs/threat-model.md`](./docs/threat-model.md)
- [Local transfer protocol and verified loopback demo](./docs/local-transfer-protocol.md)

## Short Version

Backup Device is a real project with a real storage engine and real app foundations, but it is still unfinished.

It is at the stage where developers can build it, inspect it, improve it, and help shape it.

It is not at the stage where normal users should trust it with the only copy of their data.
