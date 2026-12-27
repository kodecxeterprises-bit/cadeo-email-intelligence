# Cadeo Email Intelligence — architecture blueprint

**Product:** Cadeo Resources  
**Repository owner:** Kodecx Enterprises  
**Target:** Windows desktop  
**Operating principle:** local-first processing

## Proposed technology baseline

- Tauri 2 for the desktop shell and Windows packaging
- React + TypeScript for the user interface
- Rust for privileged local operations and application services
- SQLite for local structured storage
- OS-protected secret storage for credentials or API tokens if a future feature genuinely requires them

This is a proposed baseline, not yet a locked implementation decision. The initial release should not require a hosted backend.

## Product boundaries

The product manages contact records and evaluates the evidence available for an email address. It must not describe an address as mailbox-verified merely because its syntax, domain or MX records are valid.

Verification stages remain separate:

1. **Syntax:** address shape and normalization checks.
2. **Domain:** DNS resolution and domain existence.
3. **Mail routing:** MX records, or documented fallback behavior where appropriate.
4. **Provider intelligence:** cautious classification based on observable DNS and known public patterns.
5. **Mailbox evidence:** only report what the chosen method can actually establish. SMTP responses can be inconclusive, deliberately obscured, rate-limited or policy-dependent.

## Proposed modules

- Import center: CSV, XLSX and TXT with preview and explicit field mapping.
- Normalization: whitespace cleanup, case handling, validation and deduplication.
- Domain intelligence: DNS, MX and optional provider classification.
- Verification queue: bounded concurrency, rate limits, cancellation and per-stage evidence.
- Contact workspace: searchable records, tags, notes and source/provenance fields.
- Export center: CSV, XLSX and TXT with user-selected fields.
- Settings: data location, retention, privacy controls and diagnostics.
- Audit trail: local record of imports, edits, verification runs and exports.

## Reference-informed capability requirements

The reference-product inspection supports treating these as distinct capabilities in the clean-room design. These are product requirements, not copied implementation:

- **Provider/domain classification:** maintain an independently sourced, versioned provider catalog. Keep consumer providers, business-hosted domains, hosting/mail platforms and unknown domains distinct.
- **DNS evidence:** store MX and optional NS observations separately, including resolver errors, timestamps and cache expiry.
- **Webmail platform evidence:** if included, make HTTP-based platform fingerprinting an explicit, opt-in stage. Limit it to public endpoints, conservative request rates and clear evidence labels. A platform fingerprint is not proof that a particular mailbox exists.
- **Job controls:** support bounded worker concurrency, visible progress, pause/resume and cancellation. Ensure pause and cancellation are cooperative and do not corrupt local records.
- **Local cache:** cache repeatable DNS/provider observations in SQLite with expiry and a clear-cache control.
- **Category exports:** allow users to filter and export records by transparent classifications, while retaining the original imported value and reason/evidence for each classification.

The reference email sorter exposed function names for domain extraction/classification, MX/NS lookup, OWA/Exchange probing, a concurrent worker pipeline, pause/resume/stop, category-based writers and SQLite caching. Its embedded version label was 0.1.4.7. Those observations guide feature discovery only; they do not authorize copying source, assets, provider lists or proprietary implementation.

The second reference upload is an NSIS installer. Its compressed application payload has not been unpacked in this design document, so no claims are made here about the installed application's internal features or behavior.

## Local data model (initial)

- `contacts`: normalized email, display fields, status and timestamps.
- `contact_sources`: origin, import batch and provenance metadata.
- `verification_runs`: method, start/end time, configuration and summary.
- `verification_results`: stage, outcome, evidence, reason and observation time.
- `tags` and `contact_tags`: user organization.
- `audit_events`: local history of consequential operations.
- `app_settings`: non-secret preferences.

Store timestamps in UTC. Use migrations from the beginning. Index normalized email, domain, status and foreign keys.

## Privacy and security

- No automatic upload of contact lists or verification results.
- No hidden telemetry. Any optional diagnostics must be disclosed and opt-in.
- Parameterized SQL only; validate import sizes and spreadsheet cell content.
- Treat imported files and cell values as untrusted input.
- Do not store mailbox passwords or scrape authenticated mailboxes.
- If future integrations need secrets, use Windows-protected credential storage rather than plaintext SQLite.
- Provide explicit delete/export controls and document retention behavior.
- Rate-limit DNS/network operations and respect provider policies.
- Do not attempt SMTP recipient enumeration, password guessing, or account login as a substitute for reliable mailbox verification.

## Implementation order

1. Tauri/React shell, app navigation, Windows build pipeline.
2. SQLite schema and migrations.
3. Import preview, field mapping, normalization and deduplication.
4. Domain/DNS/MX intelligence with evidence records.
5. Verification queue and cautious result taxonomy.
6. Contact management, filters, tags and export.
7. Optional public-webmail evidence stage after privacy and abuse review.
8. Security review, test coverage, packaging and signed release process.

## Initial acceptance criteria

- A contact list can be imported and previewed without network access.
- Duplicate addresses are detected deterministically.
- DNS/MX results are stored with timestamps and clear failure reasons.
- UI never conflates syntax/domain validity with mailbox existence.
- Classification reasons and source evidence are inspectable.
- Pause/resume/cancel operations do not lose completed work or corrupt the database.
- Export works locally and preserves user-selected fields.
- The app can operate without a Kodecx-hosted service.
