# Security Policy

## Supported Versions

Security updates and patches are provided for the latest release of **TickyNote** published on the `main` branch and [GitHub Releases](https://github.com/bsthen/TickyNote/releases).

| Version | Supported |
| :--- | :--- |
| Latest Release (`main`) | :white_check_mark: |
| Older Releases | :x: |

## Privacy & Offline Architecture

**TickyNote** is designed with privacy and security as core principles:
- **100% Offline Operation:** The application makes zero network connections and does not include telemetry, analytics, crash reporting, or remote tracking.
- **Local-Only Storage:** All tasks, preferences, and exported KPI PDF reports remain strictly on the user's local filesystem (`%APPDATA%\TickyNote\tasks.json` on Windows, `~/Library/Application Support/TickyNote/tasks.json` on macOS, or `~/.config/TickyNote/tasks.json` on Linux).

## Build & Code Signing Integrity

- Official release binaries are built directly from this public repository via automated **GitHub Actions** workflows.
- Windows release binaries are code-signed through the **SignPath Foundation** program, ensuring cryptographic integrity and verifying that releases originate from the official `bsthen/TickyNote` repository without tampering.
- Repository commit access, release approvals, and signing triggers are restricted solely to the project maintainer (`@bsthen`).

## Reporting a Vulnerability

If you discover a security vulnerability in **TickyNote**, please **do not** report it through a public GitHub issue. Instead, please report it privately so it can be addressed before public disclosure:

1. Navigate to the **[Security Advisories](https://github.com/bsthen/TickyNote/security/advisories/new)** page of this repository and click **Report a vulnerability**.
2. Provide a clear description of the issue, steps to reproduce, and any potential impact.

You can expect an initial acknowledgment within **72 hours**, followed by a coordinated fix and release advisory once verified.