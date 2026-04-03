# Architecture Overview

## Runtime split

- `backup-service` owns repository creation, scheduling, transfer orchestration, integrity jobs, retention, and restore.
- `apps/desktop` is the local operator console for setup, device enrollment, restore flows, diagnostics, and health.
- `apps/android` manages storage selection, permission state, background execution, and phone-to-PC data transfer.

## Core data flow

1. Desktop chooses a backup drive and boots a repository at `<drive>/backup`.
2. Pairing exchanges a bootstrap code and mTLS material.
3. Android enumerates files for the selected `BackupScope`.
4. Files are chunked, hashed, compressed, encrypted, and uploaded through `ChunkTransferService`.
5. The repository commits a signed `SnapshotManifest` per backup run.
6. Restore flows rebuild files through the repository metadata and chunk store.

## Repository layout

```text
<drive>/backup/
  _system/
    config/
    certificates/
    diagnostics/
    manifests/
  <device-slug>/
    chunks/
    snapshots/
    staging/
```

## Interfaces

- `PairingService`: Pair, confirm, rotate device certificates.
- `BackupSessionService`: Negotiate sessions, scopes, throttles, and checkpoint resume tokens.
- `ChunkTransferService`: Upload/download encrypted chunks with integrity metadata.
- `RestoreService`: Inspect snapshots and materialize restore jobs safely.
- `RepositoryAdminService`: Repository bootstrap, drive migration, health, retention, and quotas.
- `EndpointRegistry`: Minimal signed control plane for remote reachability metadata only.
