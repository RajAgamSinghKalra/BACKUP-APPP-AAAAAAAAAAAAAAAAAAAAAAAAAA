# Local transfer protocol

This is a bounded data-plane prototype for a Windows service bound to a loopback address. It is not the phone-pairing protocol, and the Android worker does not call it yet.

## Service configuration

Set both values before starting the service:

- `BACKUP_SERVICE_TOKEN`: a random bearer secret with at least 32 UTF-8 bytes.
- `BACKUP_SERVICE_MASTER_KEY`: a stable 32-byte repository encryption key encoded as 64 hexadecimal characters.

Keep the master key stable across service restarts and protect it as a secret. Rotating it without an implemented key migration makes existing chunks unreadable. The service disables data-transfer routes if either value is missing or invalid. Transfer routes also reject service binds that are not loopback addresses. The HTTP transport is limited to local loopback. The development build of Android permits HTTP only for this experimental workflow, with the client itself restricting endpoints to loopback and emulator host addresses. Production pairing and encrypted LAN transport remain separate work.

The bearer token authenticates requests. The separate master key encrypts repository chunks and is not sent by the client. It is currently loaded from the service environment rather than Windows Credential Manager or DPAPI, so operator-managed secret storage remains a release hardening task.

Every route below requires `Authorization: Bearer <token>`.

## Protocol

1. Create a session with `POST /api/v1/sessions` and JSON containing a device identity and scopes. Device identity fields use snake case. The response includes the new session ID.
2. Upload each plaintext chunk with `POST /api/v1/sessions/{sessionId}/devices/{deviceId}/chunks/{chunkId}?offset={fileOffset}`. The request body is the chunk bytes. `chunkId` must be the lowercase BLAKE3 digest of the body. Requests are capped at 4 MiB. The response returns the stored digest, nonce, compression choice, length, and offset for snapshot assembly. Retrying the same chunk ID and bytes is idempotent. The service serializes repository operations and verifies existing encrypted content before acknowledging a duplicate. A different payload under the same ID is rejected.
3. Commit with `POST /api/v1/sessions/{sessionId}/snapshots` and a serialized `SnapshotManifest` JSON body. The repository validates and signs the manifest. Duplicate or closed-session snapshot commits return HTTP 409 without creating a second snapshot; after a lost commit response a caller may check the known snapshot's restore endpoint. Identifiers and file layouts are checked before writes.
4. Restore ranges with `GET /api/v1/snapshots/{snapshotId}/files?path={relativePath}&offset={offset}&maxBytes={length}`. Each response is at most 4 MiB, uses HTTP 206, and includes `Content-Range` and `X-Backup-File-Size`. Clients can resume by advancing the offset by the returned body length.

## Android client

`LocalBackupTransferClient` implements bounded session, chunk upload, snapshot commit, and range download calls. It accepts loopback and Android emulator host URLs only. The caller supplies the token and JSON payloads; this app does not yet persist secrets, discover files, calculate canonical BLAKE3 chunk IDs, assemble manifests, or invoke the client from WorkManager.

## Validation

The service integration tests exercise session creation, authenticated and rejected uploads, duplicate retry, manifest commit, range download across chunk boundaries, and oversized-body rejection using generated data. Android JVM tests use a local test HTTP server to check request construction, bearer headers, path encoding, and bounded range parsing. These checks do not use an Android device or emulator.

A live Windows service smoke passed over a randomly assigned loopback port with temporary generated data:

- authenticated bootstrap and session creation, and rejection without the token;
- repeated content-addressed chunk upload, a successful snapshot commit, rejection of commit replay, and byte-exact restoration using seven-byte ranges.

Reproduce with a Python environment containing the optional blake3 package and a locally compiled service binary:

```powershell
cargo build -p backup-service --locked
python -m pip install blake3
python scripts/smoke_local_transfer.py --service target/debug/backup-service.exe
```

The transfer lock serializes operations in this service process. Run one service per repository. The direct core restore-to-disk method still materializes a complete file in memory; the range API uses bounded output with chunk-at-a-time reads. Real phone discovery, pairing, manifest generation, WorkManager wiring, authentication lifecycle, cross-process coordination and production service secret management still require additional implementation and testing.

## Installed Windows service

The MSI registers the service using the windows-service subcommand, which reports running/stopped state to the Windows Service Control Manager and handles stop and shutdown. An unconfigured installation deliberately runs without a listener. To enable the authenticated data plane, the service process needs both generated secrets, an explicit absolute BACKUP_SERVICE_REPOSITORY location, and a loopback BACKUP_SERVICE_BIND. The normal serve subcommand is the tested local development path. The installer smoke exercises installation, service lifecycle, and uninstall on an isolated Windows CI runner; do not use it against an existing installation.

The automated Android JVM tests and debug APK build run on CI regardless of emulator support. CI runs the connected instrumentation suite when the Linux runner exposes usable KVM hardware. A runner without KVM emits an explicit warning and skips only the connected-device step; the manual CI dispatch can require it and fail if hardware is unavailable. Some hosted runners did not expose usable KVM. A subsequent Android API 35 emulator run passed the connected navigation test. No physical phone was tested.

## Larger local storage benchmark

The benchmark accepts an optional size in MiB. It generates deterministic pseudo-random bytes, commits a snapshot, commits a second snapshot referencing the same chunks, and verifies an exact byte-for-byte restore. Run it with an optimized build:

```powershell
cargo run -p backup-core --example synthetic_backup_benchmark --release --locked -- --mib 1024
```

A local 1 GiB run on Windows produced 809 chunks, 11.765 seconds for initial ingest and commit, and 8.987 seconds for restore. The duplicate snapshot commit took 175 ms. Logical size was 2 GiB and deduplicated bytes were 1 GiB, with exact byte comparison passing. This is a local generated-data storage benchmark, independent of phone transport, network speed, or production backup performance.
