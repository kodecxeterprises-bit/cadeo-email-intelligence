use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::{fs, path::PathBuf, sync::Mutex};
use tauri::{Manager, State};
use uuid::Uuid;

struct AppDb(Mutex<Connection>);

#[derive(Serialize)]
struct DashboardStats {
    total_contacts: i64,
    imported_today: i64,
    distinct_domains: i64,
    pending_review: i64,
}

#[derive(Serialize)]
struct Contact {
    id: i64,
    email: String,
    normalized_email: String,
    domain: String,
    display_name: Option<String>,
    company: Option<String>,
    status: String,
    created_at: String,
}

#[derive(Serialize)]
struct ImportResult {
    batch_id: String,
    rows_seen: usize,
    imported: usize,
    duplicates: usize,
    invalid: usize,
    errors: Vec<String>,
}

#[derive(Serialize)]
struct ImportPreview {
    path: String,
    file_name: String,
    columns: Vec<String>,
    sample_rows: Vec<Vec<String>>,
    total_rows: usize,
    has_header: bool,
}

fn db_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("cadeo.sqlite3"))
}

fn open_db(path: &PathBuf) -> Result<Connection, String> {
    let conn = Connection::open(path).map_err(|e| e.to_string())?;
    conn.pragma_update(None, "foreign_keys", "ON").map_err(|e| e.to_string())?;
    conn.pragma_update(None, "journal_mode", "WAL").map_err(|e| e.to_string())?;
    conn.execute_batch(include_str!("../migrations/0001_initial.sql")).map_err(|e| e.to_string())?;
    Ok(conn)
}

fn normalize_email(raw: &str) -> Option<(String, String)> {
    let value = raw.trim().trim_matches(|c| c == '<' || c == '>').to_string();
    if value.len() > 320 || value.chars().any(char::is_whitespace) { return None; }
    let mut parts = value.split('@');
    let local = parts.next()?;
    let domain = parts.next()?;
    if parts.next().is_some() || local.is_empty() || domain.is_empty() || !domain.contains('.') { return None; }
    if local.starts_with('.') || local.ends_with('.') || local.contains("..") { return None; }
    if !local.chars().all(|c| c.is_ascii_alphanumeric() || ".!#$%&'*+/=?^_`{{}}|~-".contains(c)) { return None; }
    let domain = domain.trim_end_matches('.').to_ascii_lowercase();
    if domain.is_empty() || domain.split('.').any(|label| label.is_empty() || label.len() > 63 || label.starts_with('-') || label.ends_with('-') || !label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) { return None; }
    let normalized = format!("{}@{}", local.to_ascii_lowercase(), domain);
    Some((normalized, domain))
}

fn find_email(headers: &csv::StringRecord) -> Option<usize> {
    headers.iter().position(|h| matches!(h.trim().to_ascii_lowercase().as_str(), "email" | "email address" | "e-mail" | "mail"))
}

#[tauri::command]
fn get_dashboard_stats(db: State<'_, AppDb>) -> Result<DashboardStats, String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    let total_contacts = conn.query_row("SELECT COUNT(*) FROM contacts", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    let imported_today = conn.query_row("SELECT COUNT(*) FROM contacts WHERE date(created_at)=date('now')", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    let distinct_domains = conn.query_row("SELECT COUNT(DISTINCT domain) FROM contacts", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    let pending_review = conn.query_row("SELECT COUNT(*) FROM contacts WHERE status='pending'", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    Ok(DashboardStats { total_contacts, imported_today, distinct_domains, pending_review })
}

#[tauri::command]
fn list_contacts(limit: Option<i64>, db: State<'_, AppDb>) -> Result<Vec<Contact>, String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn.prepare("SELECT id,email,normalized_email,domain,display_name,company,status,created_at FROM contacts ORDER BY id DESC LIMIT ?1").map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![limit.unwrap_or(100).clamp(1, 5000)], |r| Ok(Contact {
        id: r.get(0)?, email: r.get(1)?, normalized_email: r.get(2)?, domain: r.get(3)?,
        display_name: r.get(4)?, company: r.get(5)?, status: r.get(6)?, created_at: r.get(7)?
    })).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>,_>>().map_err(|e| e.to_string())
}


#[tauri::command]
fn preview_import_file(path: String) -> Result<ImportPreview, String> {
    let metadata = fs::metadata(&path).map_err(|e| format!("Cannot access selected file: {e}"))?;
    if metadata.len() > 50 * 1024 * 1024 { return Err("File exceeds the 50 MiB import limit.".into()); }
    let file = fs::File::open(&path).map_err(|e| e.to_string())?;
    let mut reader = csv::ReaderBuilder::new().has_headers(false).flexible(true).trim(csv::Trim::All).from_reader(file);
    let mut first: Option<csv::StringRecord> = None;
    let mut sample_rows = Vec::new();
    let mut total_rows = 0usize;
    let mut width = 0usize;
    for item in reader.records() {
        let row = item.map_err(|e| format!("Could not parse import file: {e}"))?;
        if first.is_none() { first = Some(row.clone()); }
        width = width.max(row.len());
        total_rows += 1;
        if sample_rows.len() < 6 { sample_rows.push(row.iter().map(str::to_string).collect()); }
        if total_rows > 500_000 { return Err("Import exceeds the 500,000-row safety limit.".into()); }
    }
    let first = first.unwrap_or_default();
    let has_header = find_email(&first).is_some();
    let columns = if has_header { first.iter().map(str::to_string).collect() }
        else { (0..width).map(|i| format!("Column {}", i + 1)).collect() };
    if has_header && !sample_rows.is_empty() { sample_rows.remove(0); }
    let source_name = PathBuf::from(&path).file_name().and_then(|n| n.to_str()).unwrap_or("import.csv").to_string();
    Ok(ImportPreview { path: path.clone(), file_name: source_name, columns, sample_rows: sample_rows.into_iter().take(5).collect(), total_rows: total_rows.saturating_sub(if has_header { 1 } else { 0 }), has_header })
}

#[tauri::command]
fn import_contacts_csv(path: String, db: State<'_, AppDb>) -> Result<ImportResult, String> {
    use csv::StringRecord;

    let metadata = fs::metadata(&path).map_err(|e| format!("Cannot access selected file: {e}"))?;
    if metadata.len() > 50 * 1024 * 1024 { return Err("File exceeds the 50 MiB import limit.".into()); }
    let file = fs::File::open(&path).map_err(|e| e.to_string())?;
    let is_txt = PathBuf::from(&path).extension().and_then(|s| s.to_str()).map(|s| s.eq_ignore_ascii_case("txt")).unwrap_or(false);
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(file);

    // Read without automatic headers so headerless CSV and one-email-per-line TXT
    // files never lose their first contact.
    let records = reader.records().collect::<Vec<_>>();
    let first = records.first().and_then(|r| r.as_ref().ok()).cloned();
    let header_email = first.as_ref().and_then(find_email);
    let has_header = header_email.is_some();
    let headers = if has_header { first.clone().unwrap_or_default() } else { StringRecord::new() };
    let email_index = header_email.unwrap_or(0);
    let name_index = headers.iter().position(|h| matches!(h.trim().to_ascii_lowercase().as_str(), "name" | "full name" | "contact name"));
    let company_index = headers.iter().position(|h| matches!(h.trim().to_ascii_lowercase().as_str(), "company" | "organization" | "organisation"));
    let batch_id = Uuid::new_v4().to_string();
    let source_name = PathBuf::from(&path).file_name().and_then(|n| n.to_str()).unwrap_or("import.csv").to_string();
    let mut conn = db.0.lock().map_err(|e| e.to_string())?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute("INSERT INTO import_batches(id,source_name,rows_seen,imported,duplicates,invalid,created_at) VALUES(?1,?2,0,0,0,0,?3)", params![batch_id, source_name, Utc::now().to_rfc3339()]).map_err(|e| e.to_string())?;
    let mut result = ImportResult { batch_id: batch_id.clone(), rows_seen: 0, imported: 0, duplicates: 0, invalid: 0, errors: Vec::new() };

    for (index, record_result) in records.into_iter().enumerate() {
        if has_header && index == 0 { continue; }
        result.rows_seen += 1;
        if result.rows_seen > 500_000 { result.errors.push("Import stopped at the 500,000-row safety limit.".into()); break; }
        let record = match record_result {
            Ok(r) => r,
            Err(e) => { result.invalid += 1; if result.errors.len() < 20 { result.errors.push(format!("Row {}: {e}", index + 1)); } continue; }
        };
        let raw = record.get(email_index).unwrap_or("").trim();
        let Some((normalized, domain)) = normalize_email(raw) else {
            result.invalid += 1;
            if result.errors.len() < 20 { result.errors.push(format!("Row {}: invalid email value", index + 1)); }
            continue;
        };
        let display_name = name_index.and_then(|i| record.get(i)).filter(|s| !s.is_empty()).map(str::to_string);
        let company = company_index.and_then(|i| record.get(i)).filter(|s| !s.is_empty()).map(str::to_string);
        let exists: Option<i64> = tx.query_row("SELECT id FROM contacts WHERE normalized_email=?1", params![normalized], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
        if exists.is_some() { result.duplicates += 1; continue; }
        tx.execute("INSERT INTO contacts(email,normalized_email,domain,display_name,company,status,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,'pending',?6,?6)",
            params![raw, normalized, domain, display_name, company, Utc::now().to_rfc3339()]).map_err(|e| e.to_string())?;
        let contact_id = tx.last_insert_rowid();
        tx.execute("INSERT INTO contact_sources(contact_id,import_batch_id,source_type,source_label,created_at) VALUES(?1,?2,'file_import',?3,?4)",
            params![contact_id, batch_id, source_name, Utc::now().to_rfc3339()]).map_err(|e| e.to_string())?;
        result.imported += 1;
    }
    // Keep a clear audit trail for header-only or empty imports as well.
    tx.execute("UPDATE import_batches SET rows_seen=?2,imported=?3,duplicates=?4,invalid=?5 WHERE id=?1",
        params![batch_id, result.rows_seen as i64, result.imported as i64, result.duplicates as i64, result.invalid as i64]).map_err(|e| e.to_string())?;
    tx.execute("INSERT INTO audit_events(event_type,summary,created_at) VALUES('import_completed',?1,?2)",
        params![format!("Imported {} contacts from {}", result.imported, source_name), Utc::now().to_rfc3339()]).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    let _ = is_txt; // TXT is intentionally treated as one email per line.
    Ok(result)
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let path = db_path(app.handle()).map_err(std::io::Error::other)?;
            let conn = open_db(&path).map_err(std::io::Error::other)?;
            app.manage(AppDb(Mutex::new(conn)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![get_dashboard_stats, list_contacts, preview_import_file, import_contacts_csv])
        .run(tauri::generate_context!())
        .expect("error while running Cadeo Email Intelligence");
}

#[cfg(test)]
mod tests {
    use super::normalize_email;

    #[test]
    fn normalizes_email_and_domain_case() {
        let (normalized, domain) = normalize_email("  Jane.Doe@Example.COM  ").unwrap();
        assert_eq!(normalized, "jane.doe@example.com");
        assert_eq!(domain, "example.com");
    }

    #[test]
    fn rejects_malformed_addresses() {
        for value in ["", "missing-at.example.com", "a@@example.com", "a..b@example.com", "a@-bad.example"] {
            assert!(normalize_email(value).is_none(), "accepted {value}");
        }
    }

    #[test]
    fn accepts_wrapped_address() {
        assert_eq!(normalize_email("<team@example.org>").unwrap().0, "team@example.org");
    }
}
