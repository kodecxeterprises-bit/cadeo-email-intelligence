# Cadeo Email Intelligence

A Windows desktop application for **Cadeo Resources**, designed around local-first processing and transparent, evidence-based email data workflows.

Repository ownership by Kodecx Enterprises is for development and maintenance; the product is intended for Cadeo Resources.

## Product principles

- Local-first processing; no cloud upload required for routine workflows.
- Clear provenance for imported or discovered contact data.
- Consent-aware, lawful collection and responsible use.
- Separate verification stages and communicate uncertainty honestly.
- No credential harvesting, spam-enabling evasion, or deceptive deliverability claims.
- User control over local data, retention, export, and deletion.

## Planned capabilities

- Import, normalize, validate, and deduplicate contact records.
- Domain and DNS/MX intelligence.
- Provider and webmail classification where evidence supports it.
- Cautious mailbox-verification workflows that distinguish domain/server checks from proof that a mailbox exists.
- Contact organization, filtering, and CSV/XLSX/TXT export.
- Local settings, audit history, and secure local data storage.

## Proposed implementation direction

Initial architecture proposal: Tauri 2, React, TypeScript, Rust, and SQLite. The stack and packaging details will be finalized during architecture review before implementation.

## Project structure (planned)

- src/ — React user interface
- src-tauri/ — Rust desktop shell and local services
- docs/ — architecture, threat model, and product requirements
- tests/ — unit, integration, and end-to-end tests

## Related forensic workspace

See [Cadeo Forensics](https://github.com/kodecxeterprises-bit/cadeo-forensics) for authorized static analysis of reference executables. This product will be implemented independently; analysis artifacts are not treated as recovered original source code.

## Status

Repository bootstrap only. No executable samples or proprietary third-party assets are included.
