# Cadeo Email Intelligence — initial threat model

## Data boundary
Contact lists, email addresses, names, company names, and imported spreadsheet values are user data. The default processing boundary is the local Windows device. No contact content is sent to a Kodecx or Cadeo server by the initial implementation.

## Trust assumptions
- Imported files may be malformed, very large, or contain hostile spreadsheet/formula content.
- DNS answers and provider classification sources may be stale, incomplete, or manipulated.
- A syntactically valid address or a domain with MX records does not establish that a mailbox exists.
- Local device access is controlled by the Windows user account; future secrets require OS-backed protection.

## Initial controls
- CSV import is capped at 50 MiB and 500,000 rows.
- SQLite uses parameterized statements and foreign-key enforcement.
- Duplicate detection uses a normalized address key.
- Import is transactional; a failed import does not leave a partially committed batch.
- The app stores import provenance and an audit event.
- CSV/XLSX exports must neutralize spreadsheet formula prefixes before writing cells.
- Network checks must be rate-limited, cancellable, and explicit about evidence and uncertainty.

## Out of scope
- SMTP recipient enumeration, mailbox login attempts, password guessing, credential collection, or authenticated mailbox scraping.
- Silent telemetry or automatic upload of address books.
- Claims that DNS/MX, webmail fingerprints, or SMTP policy responses prove mailbox existence.

## Before release
Review dependency advisories, Windows filesystem permissions, database backup/deletion behavior, CSP, update signing, installer signing, and privacy disclosures. Add tests for import edge cases, malformed files, formula injection, Unicode and IDN handling, and transactional rollback.