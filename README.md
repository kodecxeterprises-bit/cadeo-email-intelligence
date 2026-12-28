# Cadeo Email Intelligence

A Windows desktop application for **Cadeo Resources**, developed and maintained by Kodecx Enterprises.

**Status:** Initial working application foundation committed; feature development is underway.

## Implemented in 0.1.0 foundation
- Tauri 2 desktop shell with React and TypeScript UI.
- Local SQLite database initialized in the Windows application data directory.
- CSV import with header detection, email normalization, duplicate detection, bounded file/row sizes, provenance, and an audit event.
- Overview dashboard and local contact directory.
- Initial schema for domain intelligence, verification evidence, tags, and settings.
- Windows GitHub Actions CI for frontend build and Rust compilation checks.

## Run locally
Requirements: Node.js 22+, Rust stable, and the Windows build prerequisites documented by Tauri.

```bash
npm install
npm run tauri dev
```

Build Windows installers:

```bash
npm run tauri build
```

## Data and verification principles
Routine workflows are local-first. Imported contacts are not uploaded. Syntax validation is not domain verification; DNS/MX evidence is not mailbox existence. The app records what each stage actually establishes.

See [architecture](docs/ARCHITECTURE.md) and [initial threat model](docs/THREAT-MODEL.md).
