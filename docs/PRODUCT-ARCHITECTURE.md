# Cadeo Email Intelligence — product architecture

**Product owner:** Cadeo Resources  
**Engineering:** Kodecx Enterprises  
**Target:** Windows desktop, Tauri 2 + React + TypeScript + Rust + SQLite  
**Product scope:** Full local-first email intelligence and public business-email discovery platform

## Product promise

Cadeo turns contact files and publicly available business contact information into organized, explainable intelligence. It processes contact data locally by default and records the evidence behind every classification.

It is not a mailbox-access tool. It must not guess whether a mailbox exists, authenticate to third-party mailboxes, enumerate recipients, or present DNS/MX presence as proof of mailbox existence.

## Architecture

- **React UI:** workspace navigation, contact research, job controls, evidence presentation, reports and settings.
- **Tauri command boundary:** typed, validated commands. Commands return structured data and explicit errors.
- **Rust application services:** import parsing, normalization, contact repository, domain lookup, verification orchestration, export generation and audit logging.
- **SQLite:** durable local source of truth, migrations, provenance, evidence, jobs, cache and audit trail.
- **Network adapter:** bounded DNS and explicitly permitted public-source lookups. No background contact-list uploads or hidden telemetry.
- **Background work:** persisted job records, bounded concurrency, cooperative cancellation and recoverable checkpoints.

## Core modules and acceptance criteria

### 1. Contact workspace
Search, sort, filter, inspect, tag, edit, archive and delete contacts. Bulk operations must report the number of affected records and create audit events. Preserve original imported values and provenance.

### 2. Import pipeline
Support CSV, TXT and XLSX. Preview before commit; allow header override and field mapping; validate row-by-row; show duplicate, invalid and importable counts; commit each batch transactionally. Enforce file/row/cell limits and treat spreadsheet formulas and cell contents as untrusted text.

### 3. Domain intelligence
For each unique domain, collect timestamped DNS observations including A/AAAA, MX and NS where available. Distinguish no records, NXDOMAIN, timeout, resolver failure and unsupported responses. Identify mail providers only from transparent, versioned public patterns. Cache results with TTL and allow refresh.

### 4. Verification engine
Stages are independent: syntax, domain resolution, mail routing, provider classification and mailbox evidence. Outcomes include valid, invalid, risky, unknown, catch-all and not-checked, with stage-specific reasons. MX records establish mail routing only. No SMTP RCPT/VRFY recipient enumeration, mailbox login, password guessing or unsupported mailbox-existence claims.

### 5. Job manager
Persist jobs and per-contact stage results. Support start, pause, resume, cancel, retry-inconclusive, bounded concurrency, rate limits, timeouts, progress and restart recovery. Cancellation must not roll back completed results.

### 6. Public business email discovery
Optional, user-initiated research against permitted public sources only. Respect robots, provider terms, request limits and source attribution. Do not bypass authentication, paywalls, CAPTCHAs or access controls. Store source URL, capture time and discovery method. Discovery is not verification.

### 7. Exports and reports
CSV, XLSX, TXT and JSON exports with selected fields and filters. Reports include totals, category distributions, domain/provider summaries, job evidence and timestamps. Never label unknown or catch-all records as valid.

### 8. Audit, settings and privacy
Local audit trail for imports, edits, jobs, exports and destructive operations. Database backup/restore, retention, clear-cache, diagnostics, network preferences and safe credential storage. No hidden telemetry. Secrets must not be stored as plaintext in SQLite.

## Data model

Existing contacts, import_batches, contact_sources, verification_runs, verification_results, tags, contact_tags, audit_events and app_settings remain the foundation.

Add migrations for:
- domains and domain_observations (DNS evidence and TTL/cache metadata)
- jobs and job_items (durable queue state and checkpoints)
- discovery_sources and contact_discoveries (public-source provenance)
- export_history (format, filter summary, row count and timestamp)

All timestamps are UTC ISO-8601. All SQL is parameterized. Foreign keys are enabled. Migrations are additive and tested against an existing user database.

## Delivery sequence

1. **Platform foundation:** contact CRUD/search/filter, migrations, audit events, stable command contracts.
2. **Import completion:** XLSX, header override, row-level validation and large-file-safe processing.
3. **Domain engine:** DNS/MX/NS observations, provider catalog, cache and domain profiles.
4. **Verification jobs:** persistent queue, bounded workers, progress, pause/resume/cancel and evidence review.
5. **Exports and analytics:** filtered CSV/XLSX/JSON/TXT, reports and export history.
6. **Discovery:** compliant public-source research, provenance and duplicate reconciliation.
7. **Production hardening:** backup/restore, settings, diagnostics, accessibility, performance and installer testing.

## Release gates

- npm run build, cargo check, cargo test and Windows packaging pass.
- Existing databases migrate without data loss.
- Tests cover malformed imports, duplicates, DNS failures, queue cancellation, evidence semantics and export correctness.
- No secrets, contact lists or verification results are transmitted without an explicit user action and disclosure.
- A Windows smoke test launches the packaged app and verifies database initialization and core commands.
