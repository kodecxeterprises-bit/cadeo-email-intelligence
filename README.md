# Cadeo Email Intelligence

A Windows-first, local-first contact intelligence workspace by Kodecx Enterprises for Cadeo Resources.

## Current implemented capabilities

- Local SQLite contact storage and import provenance.
- CSV/TXT import preview, column mapping, normalization and duplicate handling.
- Contact search across email, domain, name and company.
- Contact archive/restore and deletion with local audit events.
- Local syntax validation with explicit evidence boundaries.
- Domain A/AAAA address resolution using the operating-system DNS resolver, with timestamped evidence stored locally.
- CSV export with audit and export-history records.
- Tauri 2 desktop shell, React/TypeScript UI and Rust command layer.

## Product architecture

See [docs/PRODUCT-ARCHITECTURE.md](docs/PRODUCT-ARCHITECTURE.md) for the complete product scope, module boundaries, privacy requirements, data model and release gates.

## Important verification semantics

Syntax validity is not domain validity. Address resolution is not MX mail routing. MX mail routing is not proof that a mailbox exists. Cadeo reports only the evidence actually collected and keeps unknown or inconclusive results separate.

## Development

- Node.js 22+
- Rust stable with the Windows MSVC target
- Windows WebView2 Runtime for packaged desktop use

```bash
npm install
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri -- build
```

All contact data remains local unless a user explicitly initiates a future, disclosed public-source research action. There is no hidden telemetry or automatic contact-list upload.


## Expanded intelligence implementation

- DNS inspection collects A/AAAA, MX, NS, SPF and DMARC records using the operating system's configured DNS resolver and provides heuristic MX-provider classification.
- Verification jobs are persisted in SQLite, processed in small batches, and support pause, resume and cancellation. The implemented batch stage is syntax-only; it does not test mailbox existence.
- Import supports CSV, TXT, XLSX, XLS and XLSM workbooks (first worksheet). XLSX export is also available alongside CSV.
- DNS and syntax findings are evidence, not proof that an individual mailbox exists or can receive mail.
