# Threat Model

## Assets

- Backup payload contents
- Device identity and pairing credentials
- Repository master keys and recovery secrets
- Snapshot manifests and restore metadata
- Remote endpoint metadata

## Primary threats

- Unauthorized device enrollment
- MITM during pairing or remote backup
- Tampering with chunks or manifests on disk
- Path traversal during restore
- Abuse of Android special permissions
- Backup execution under unsafe thermal, battery, or performance conditions

## Mitigations

- QR/code pairing with explicit confirmation and certificate pinning
- mTLS on every transport after pairing
- Signed manifests and chunk-level integrity validation
- Canonical restore path validation inside the service
- Optional recovery passphrase wrapped with Argon2id
- Conservative idle gating and clear permission fallback paths

## Follow-up work

- Formalize certificate rotation cadence
- Add secure wipe for repository key slots
- Add abuse cases for UPnP exposure and hostile local networks
- Document retention and deletion semantics for user-initiated purge flows
