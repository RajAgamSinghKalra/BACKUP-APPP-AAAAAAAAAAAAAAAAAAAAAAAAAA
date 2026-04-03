# Security Policy

## Reporting

Please report vulnerabilities privately to `security@backupdevice.example` until public contact details are finalized.

Include:

- Affected version or commit
- Reproduction steps
- Impact assessment
- Whether user data exposure, privilege escalation, or remote execution is involved

## Security Posture

- Backup payloads are encrypted before durable storage.
- Pairing requires explicit user confirmation and pins long-lived certificates.
- Remote backup avoids vendor-hosted data storage.
- Telemetry is opt-in and excludes backup contents.

## Response Targets

- Initial acknowledgement within 3 business days
- Triage within 7 business days
- Coordinated disclosure after remediation or risk acceptance
