# Security model and reporting

KBestboard is a local user application, not a sandbox against other code running as the same Windows account. A local administrator or a program able to replace the portable's binaries/data is outside this boundary. Do not store API tokens or personal profiles in a public checkout.

## Enforced boundaries

- Named pipes reject remote clients and use current-user/logon ACLs. Client identity comes from Windows PID, creation time and image path, not supplied metadata.
- Editor/debug/permission operations accept only the portable's own executables (plus an explicit software-only test fixture mode). Applications need consent and process-bound sessions. Revocation, process exit and expiry stop control.
- Plugins cannot modify keys outside both their approved reservation and active profile policy. Layout JSON never expands the USB allowlist. Only the compiled exact descriptor/revision/report format can receive output.
- Expression effects are bounded, non-native programs without I/O. Requests/configuration, layers, frames, layouts and capture regions are validated and size bounded. Diagnostic ring entries and client/operation counters are bounded; control characters and oversized text are removed before logging.
- Source publication scans tracked paths, paired manuals, credential patterns and personal paths. Source ZIPs use tracked files; portable ZIPs use a strict allowlist and safe starter settings. Logs/backups/assistant state/manufacturer packages are excluded.
- Build scripts remap compiler source paths; the archive checker rejects embedded workspace/user-profile paths in shipped executables and verifies every manifest hash and safe startup default.
- CI builds with read-only repository permission. Only validated version tags reach a separate write-enabled release job; actions are commit-pinned, and PR text is not interpolated into shell code.

## Focused fixes in 1.2

An unbounded diagnostic counter map could be grown by arbitrary operation/client identifiers. It now has bounded text and at most 256 counters, with bounded ring/error data. Custom layout validation and the final transport check prevent a geometry/legend choice from opting into unverified USB output. Bridge timestamp arithmetic and local state reads are bounded; repeated bridge installation recognizes both legacy and new executable names.

This is a focused source review with local software fixtures, not a claim of exhaustive penetration testing or validation of every Windows/driver behavior. No manufacturer installer is executed for compatibility research. Physical transport tests are separate from CI and are not enabled by a JSON compatibility label.

Use GitHub's private vulnerability reporting when available. Otherwise open an issue with the affected component/version and a minimal non-sensitive description; do not post credentials, personal data, raw logs or exploit material affecting other users. Include a small fixture if possible.
