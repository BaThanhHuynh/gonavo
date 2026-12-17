# Security Policy

## Supported Versions

Security fixes are released on the latest version of Gonavo only. Please update to the newest release before reporting an issue.

| Version | Supported |
|---|---|
| Latest release | Yes |
| Older releases | No |

## Reporting a Vulnerability

Please do not report security vulnerabilities through public GitHub issues or pull requests.

Use one of these private channels instead:

1. GitHub Private Vulnerability Reporting (preferred): submit a confidential report at [https://github.com/qivarnq3g/gonavo/security/advisories/new](https://github.com/qivarnq3g/gonavo/security/advisories/new).
2. Email: send details to [qivarnq3g@gmail.com](mailto:qivarnq3g@gmail.com) with the subject prefix `[Gonavo Security]`.

Include as much of the following as you can:

- Gonavo version and edition (Installer or Portable)
- Windows version and account privilege level (standard user or administrator)
- Clear reproduction steps or a minimal proof of concept
- Expected security boundary versus observed behavior

## Response Timeline

- Acknowledgement: within 3 days
- Triage and assessment: within 7 days
- Fix and coordinated disclosure: as soon as a verified patch is ready, published through GitHub Releases with matching `SHA256SUMS.txt`

## Security Scope

Gonavo's security-sensitive components include:

- The `Gonavo` Windows service running as `LocalSystem`, its NTFS MFT/USN indexing, named-pipe protocol, client impersonation and NTFS visibility checks (`src/service.rs`, `src/broker.rs`, `src/pipe.rs`, `src/visibility.rs`)
- In-app and CLI updates, GitHub release validation and SHA-256 verification (`src/update.rs`, `install.ps1`)
- The Inno Setup installer and uninstaller (`installer/gonavo.iss`)
- Launch target execution, drag-and-drop shell handlers and custom web keyword URL validation (`src/shell.rs`, `src/drag.rs`, `src/web.rs`)

Please note that current releases are not yet code-signed (the project plans to reapply to SignPath Foundation once it meets the program's public visibility requirements); Microsoft Defender SmartScreen warnings about an unknown publisher are expected and are not a vulnerability. Always verify downloaded installers against `SHA256SUMS.txt` from the official GitHub Release.
