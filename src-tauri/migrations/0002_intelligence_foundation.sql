CREATE TABLE IF NOT EXISTS domain_observations (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  domain TEXT NOT NULL,
  lookup_type TEXT NOT NULL,
  outcome TEXT NOT NULL,
  evidence_json TEXT NOT NULL DEFAULT '{}',
  reason TEXT,
  observed_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_domain_observations_domain ON domain_observations(domain, observed_at DESC);

CREATE TABLE IF NOT EXISTS export_history (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  format TEXT NOT NULL,
  filter_summary TEXT NOT NULL DEFAULT '',
  rows_exported INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_verification_run_contact ON verification_results(run_id, contact_id);
