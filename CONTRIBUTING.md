# Contributing

## Workflow

1. Open an issue before large architectural changes.
2. Keep backup data handling changes behind tests and threat-model updates.
3. Prefer behavior-level commits that cross service, desktop, and Android coherently.

## Required Checks

- Rust unit tests for `backup-core`
- Desktop typecheck/lint
- Android unit and instrumentation coverage where relevant
- Threat-model updates for new privileged operations or permissions

## Security-Sensitive Areas

- Pairing and certificate lifecycle
- Repository key management
- Restore path validation
- Remote reachability, NAT traversal, and endpoint metadata signing
- Any permission escalation on Android
