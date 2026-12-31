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
    conn.execute_batch(include_str!("../migrations/0002_intelligence_foundation.sql")).map_err(|e| e.to_string())?;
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


fn read_contact_rows(path:&str)->Result<Vec<Vec<String>>,String>{
    let ext=PathBuf::from(path).extension().and_then(|x|x.to_str()).unwrap_or("").to_ascii_lowercase();
    if ext=="xlsx" || ext=="xls" || ext=="xlsm" {
        use calamine::{open_workbook_auto,Reader};
        let mut workbook=open_workbook_auto(path).map_err(|e|format!("Could not open spreadsheet: {e}"))?;
        let range=workbook.worksheet_range_at(0).ok_or("The workbook has no worksheets.")?.map_err(|e|format!("Could not read worksheet: {e}"))?;
        Ok(range.rows().map(|row|row.iter().map(|cell|cell.to_string()).collect()).collect())
    } else {
        let file=fs::File::open(path).map_err(|e|e.to_string())?;
        let mut reader=csv::ReaderBuilder::new().has_headers(false).flexible(true).trim(csv::Trim::All).from_reader(file);
        reader.records().map(|r|r.map(|x|x.iter().map(str::to_string).collect()).map_err(|e|e.to_string())).collect()
    }
}
#[tauri::command]
fn preview_import_file(path:String)->Result<ImportPreview,String>{
    let metadata=fs::metadata(&path).map_err(|e|format!("Cannot access selected file: {e}"))?;
    if metadata.len()>50*1024*1024{return Err("File exceeds the 50 MiB import limit.".into());}
    let rows=read_contact_rows(&path)?;
    if rows.len()>500_000{return Err("Import exceeds the 500,000-row safety limit.".into());}
    let first=rows.first().cloned().unwrap_or_default();
    let width=rows.iter().map(Vec::len).max().unwrap_or(0);
    let has_header=first.iter().any(|h|matches!(h.trim().to_ascii_lowercase().as_str(),"email"|"email address"|"e-mail"|"mail"));
    let columns=if has_header{first.clone()}else{(0..width).map(|i|format!("Column {}",i+1)).collect()};
    let sample_rows=rows.iter().skip(if has_header{1}else{0}).take(5).cloned().collect();
    let file_name=PathBuf::from(&path).file_name().and_then(|n|n.to_str()).unwrap_or("contacts").to_string();
    Ok(ImportPreview{path,file_name,columns,sample_rows,total_rows:rows.len().saturating_sub(if has_header{1}else{0}),has_header})
}

#[tauri::command]
fn import_contacts_csv(path:String,email_column:usize,name_column:Option<usize>,company_column:Option<usize>,has_header:bool,db:State<'_,AppDb>)->Result<ImportResult,String>{
    let metadata=fs::metadata(&path).map_err(|e|format!("Cannot access selected file: {e}"))?;
    if metadata.len()>50*1024*1024{return Err("File exceeds the 50 MiB import limit.".into());}
    let rows=read_contact_rows(&path)?;
    if rows.len()>500_001{return Err("Import exceeds the 500,000-row safety limit.".into());}
    let width=rows.iter().map(Vec::len).max().unwrap_or(0);
    if width==0{return Err("The selected file contains no columns.".into());}
    if email_column>=width||name_column.is_some_and(|i|i>=width)||company_column.is_some_and(|i|i>=width){return Err("A selected column is outside the file's available columns.".into());}
    let batch_id=Uuid::new_v4().to_string();
    let source_name=PathBuf::from(&path).file_name().and_then(|n|n.to_str()).unwrap_or("contacts").to_string();
    let mut conn=db.0.lock().map_err(|e|e.to_string())?;
    let tx=conn.transaction().map_err(|e|e.to_string())?;
    tx.execute("INSERT INTO import_batches(id,source_name,rows_seen,imported,duplicates,invalid,created_at) VALUES(?1,?2,0,0,0,0,?3)",params![batch_id,source_name,Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
    let mut result=ImportResult{batch_id:batch_id.clone(),rows_seen:0,imported:0,duplicates:0,invalid:0,errors:Vec::new()};
    for (index,row) in rows.iter().enumerate(){
        if has_header&&index==0{continue;}
        result.rows_seen+=1;
        let raw=row.get(email_column).map(String::as_str).unwrap_or("").trim();
        let Some((normalized,domain))=normalize_email(raw)else{result.invalid+=1;if result.errors.len()<20{result.errors.push(format!("Row {}: invalid email value",index+1));}continue;};
        let display_name=name_column.and_then(|i|row.get(i)).filter(|s|!s.is_empty()).cloned();
        let company=company_column.and_then(|i|row.get(i)).filter(|s|!s.is_empty()).cloned();
        let exists:Option<i64>=tx.query_row("SELECT id FROM contacts WHERE normalized_email=?1",params![normalized],|r|r.get(0)).optional().map_err(|e|e.to_string())?;
        if exists.is_some(){result.duplicates+=1;continue;}
        tx.execute("INSERT INTO contacts(email,normalized_email,domain,display_name,company,status,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,'pending',?6,?6)",params![raw,normalized,domain,display_name,company,Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
        let contact_id=tx.last_insert_rowid();
        tx.execute("INSERT INTO contact_sources(contact_id,import_batch_id,source_type,source_label,created_at) VALUES(?1,?2,'file_import',?3,?4)",params![contact_id,batch_id,source_name,Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
        result.imported+=1;
    }
    tx.execute("UPDATE import_batches SET rows_seen=?2,imported=?3,duplicates=?4,invalid=?5 WHERE id=?1",params![batch_id,result.rows_seen as i64,result.imported as i64,result.duplicates as i64,result.invalid as i64]).map_err(|e|e.to_string())?;
    tx.execute("INSERT INTO audit_events(event_type,summary,created_at) VALUES('import_completed',?1,?2)",params![format!("Imported {} contacts from {}",result.imported,source_name),Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
    tx.commit().map_err(|e|e.to_string())?;
    Ok(result)
}

#[derive(Serialize)]
struct DomainReport {
    domain: String,
    resolved_ips: Vec<String>,
    resolution_status: String,
    checked_at: String,
    explanation: String,
}

#[derive(Serialize)]
struct SyntaxReport {
    input: String,
    normalized_email: Option<String>,
    domain: Option<String>,
    outcome: String,
    explanation: String,
}

#[tauri::command]
fn search_contacts(query: String, status: Option<String>, limit: Option<i64>, db: State<'_, AppDb>) -> Result<Vec<Contact>, String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    let needle = format!("%{}%", query.trim().to_ascii_lowercase());
    let status_filter = status.unwrap_or_default();
    let mut stmt = conn.prepare(
        "SELECT id,email,normalized_email,domain,display_name,company,status,created_at
         FROM contacts
         WHERE (?1 = '%%' OR lower(email) LIKE ?1 OR lower(domain) LIKE ?1 OR lower(coalesce(display_name,'')) LIKE ?1 OR lower(coalesce(company,'')) LIKE ?1)
           AND (?2 = '' OR status = ?2)
         ORDER BY id DESC LIMIT ?3"
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![needle, status_filter, limit.unwrap_or(500).clamp(1, 5000)], |r| Ok(Contact {
        id:r.get(0)?, email:r.get(1)?, normalized_email:r.get(2)?, domain:r.get(3)?,
        display_name:r.get(4)?, company:r.get(5)?, status:r.get(6)?, created_at:r.get(7)?
    })).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>,_>>().map_err(|e| e.to_string())
}

#[tauri::command]
fn update_contact_status(contact_id: i64, status: String, db: State<'_, AppDb>) -> Result<(), String> {
    if !["pending", "reviewed", "archived"].contains(&status.as_str()) {
        return Err("Unsupported contact status.".into());
    }
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    let changed = conn.execute("UPDATE contacts SET status=?1, updated_at=?2 WHERE id=?3", params![status, Utc::now().to_rfc3339(), contact_id]).map_err(|e| e.to_string())?;
    if changed == 0 { return Err("Contact was not found.".into()); }
    conn.execute("INSERT INTO audit_events(event_type,summary,created_at) VALUES('contact_status_changed',?1,?2)",
        params![format!("Updated contact #{} status to {}", contact_id, status), Utc::now().to_rfc3339()]).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn delete_contact(contact_id: i64, db: State<'_, AppDb>) -> Result<(), String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    let email: Option<String> = conn.query_row("SELECT email FROM contacts WHERE id=?1", params![contact_id], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
    let Some(email) = email else { return Err("Contact was not found.".into()); };
    conn.execute("DELETE FROM contacts WHERE id=?1", params![contact_id]).map_err(|e| e.to_string())?;
    conn.execute("INSERT INTO audit_events(event_type,summary,created_at) VALUES('contact_deleted',?1,?2)",
        params![format!("Deleted contact {}", email), Utc::now().to_rfc3339()]).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn inspect_domain(domain: String, db: State<'_, AppDb>) -> Result<DomainReport, String> {
    use std::net::ToSocketAddrs;
    let domain = domain.trim().trim_start_matches('@').trim_end_matches('.').to_ascii_lowercase();
    if domain.is_empty() || domain.len() > 253 || !domain.contains('.') ||
       !domain.split('.').all(|label| !label.is_empty() && label.len() <= 63 && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && !label.starts_with('-') && !label.ends_with('-')) {
        return Err("Enter a valid domain name.".into());
    }
    let checked_at = Utc::now().to_rfc3339();
    let lookup = format!("{}:443", domain).to_socket_addrs();
    let mut ips = Vec::new();
    let mut reason = String::new();
    match lookup {
        Ok(addresses) => {
            for address in addresses {
                let value = address.ip().to_string();
                if !ips.contains(&value) { ips.push(value); }
            }
        }
        Err(error) => reason = error.to_string(),
    }
    let outcome = if ips.is_empty() { "no_address_records" } else { "address_records_found" };
    let explanation = if ips.is_empty() {
        format!("No A/AAAA address was resolved by the system resolver. This does not establish whether the domain has mail routing. Resolver detail: {}", reason)
    } else {
        "The system resolver returned address records. This confirms host address resolution only; MX records and mailbox existence have not been checked.".to_string()
    };
    let evidence = serde_json::json!({"ips":ips,"resolver":"operating_system","scope":"A/AAAA"});
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    conn.execute("INSERT INTO domain_observations(domain,lookup_type,outcome,evidence_json,reason,observed_at) VALUES(?1,'address',?2,?3,?4,?5)",
        params![domain, outcome, evidence.to_string(), if reason.is_empty() { None } else { Some(reason) }, checked_at]).map_err(|e| e.to_string())?;
    conn.execute("INSERT INTO audit_events(event_type,summary,created_at) VALUES('domain_inspected',?1,?2)",
        params![format!("Inspected domain {}", domain), checked_at]).map_err(|e| e.to_string())?;
    Ok(DomainReport { domain, resolved_ips:ips, resolution_status:outcome.into(), checked_at,
        explanation })
}

#[tauri::command]
fn verify_email_syntax(email: String) -> SyntaxReport {
    match normalize_email(&email) {
        Some((normalized, domain)) => SyntaxReport { input:email, normalized_email:Some(normalized), domain:Some(domain),
            outcome:"syntax_valid".into(), explanation:"The address passed local syntax and domain-label checks. No DNS or mailbox-existence claim is made.".into() },
        None => SyntaxReport { input:email, normalized_email:None, domain:None,
            outcome:"syntax_invalid".into(), explanation:"The address did not pass local syntax checks.".into() }
    }
}

#[tauri::command]
fn export_contacts_csv(path: String, query: Option<String>, status: Option<String>, db: State<'_, AppDb>) -> Result<usize, String> {
    let path_buf = PathBuf::from(&path);
    if path_buf.extension().and_then(|s| s.to_str()).map(|s| !s.eq_ignore_ascii_case("csv")).unwrap_or(true) {
        return Err("Choose a destination ending in .csv.".into());
    }
    let contacts = {
        let conn = db.0.lock().map_err(|e| e.to_string())?;
        let needle = format!("%{}%", query.unwrap_or_default().trim().to_ascii_lowercase());
        let status_filter = status.unwrap_or_default();
        let mut stmt = conn.prepare("SELECT email,display_name,company,domain,status,created_at FROM contacts WHERE (?1='%%' OR lower(email) LIKE ?1 OR lower(domain) LIKE ?1 OR lower(coalesce(company,'')) LIKE ?1) AND (?2='' OR status=?2) ORDER BY id").map_err(|e| e.to_string())?;
        let rows = stmt.query_map(params![needle,status_filter], |r| Ok((r.get::<_,String>(0)?,r.get::<_,Option<String>>(1)?,r.get::<_,Option<String>>(2)?,r.get::<_,String>(3)?,r.get::<_,String>(4)?,r.get::<_,String>(5)?))).map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>,_>>().map_err(|e| e.to_string())?
    };
    let mut writer = csv::Writer::from_path(&path_buf).map_err(|e| format!("Could not create export: {e}"))?;
    writer.write_record(["email","name","company","domain","status","created_at"]).map_err(|e| e.to_string())?;
    for row in &contacts { writer.write_record([row.0.as_str(),row.1.as_deref().unwrap_or(""),row.2.as_deref().unwrap_or(""),row.3.as_str(),row.4.as_str(),row.5.as_str()]).map_err(|e| e.to_string())?; }
    writer.flush().map_err(|e| e.to_string())?;
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    conn.execute("INSERT INTO export_history(format,filter_summary,rows_exported,created_at) VALUES('csv','Local contact export',?1,?2)", params![contacts.len() as i64,Utc::now().to_rfc3339()]).map_err(|e| e.to_string())?;
    conn.execute("INSERT INTO audit_events(event_type,summary,created_at) VALUES('contacts_exported',?1,?2)", params![format!("Exported {} contacts to CSV",contacts.len()),Utc::now().to_rfc3339()]).map_err(|e| e.to_string())?;
    Ok(contacts.len())
}


#[derive(Serialize)]
struct VerificationJobReport { run_id: String, status: String, checked: usize, syntax_valid: usize, syntax_invalid: usize, completed_at: String }

#[tauri::command]
fn run_bulk_syntax_verification(db: State<'_, AppDb>) -> Result<VerificationJobReport, String> {
    let run_id = Uuid::new_v4().to_string();
    let started_at = Utc::now().to_rfc3339();
    let mut conn = db.0.lock().map_err(|e| e.to_string())?;
    conn.execute("INSERT INTO verification_runs(id,method,status,started_at,configuration_json) VALUES(?1,'syntax_only','running',?2,'{\\"scope\\":\\"all_contacts\\",\\"stage\\":\\"syntax\\"}')", params![run_id, started_at]).map_err(|e| e.to_string())?;
    let contacts = { let mut stmt = conn.prepare("SELECT id,email FROM contacts ORDER BY id").map_err(|e| e.to_string())?; let rows = stmt.query_map([], |r| Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?))).map_err(|e| e.to_string())?; rows.collect::<Result<Vec<_>,_>>().map_err(|e| e.to_string())? };
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let mut valid=0usize; let mut invalid=0usize;
    for (contact_id,email) in &contacts {
        let (outcome,reason)=if normalize_email(email).is_some(){valid+=1;("syntax_valid","Passed local email syntax checks; mailbox existence was not tested.")}else{invalid+=1;("syntax_invalid","Failed local email syntax checks; no network lookup was performed.")};
        tx.execute("INSERT INTO verification_results(contact_id,run_id,stage,outcome,reason,evidence_json,observed_at) VALUES(?1,?2,'syntax',?3,?4,'{\\"method\\":\\"local_parser\\"}',?5)",params![contact_id,run_id,outcome,reason,Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
    }
    let completed_at=Utc::now().to_rfc3339();
    tx.execute("UPDATE verification_runs SET status='completed',completed_at=?2 WHERE id=?1",params![run_id,completed_at]).map_err(|e|e.to_string())?;
    tx.execute("INSERT INTO audit_events(event_type,summary,created_at) VALUES('verification_completed',?1,?2)",params![format!("Completed syntax-only verification for {} contacts",contacts.len()),completed_at]).map_err(|e|e.to_string())?;
    tx.commit().map_err(|e|e.to_string())?;
    Ok(VerificationJobReport{run_id,status:"completed".into(),checked:contacts.len(),syntax_valid:valid,syntax_invalid:invalid,completed_at})
}

#[tauri::command]
fn list_verification_runs(limit: Option<i64>, db: State<'_, AppDb>) -> Result<Vec<serde_json::Value>, String> {
    let conn=db.0.lock().map_err(|e|e.to_string())?;
    let mut stmt=conn.prepare("SELECT id,method,status,started_at,completed_at FROM verification_runs ORDER BY COALESCE(completed_at,started_at) DESC LIMIT ?1").map_err(|e|e.to_string())?;
    let rows=stmt.query_map(params![limit.unwrap_or(20).clamp(1,100)],|r|Ok(serde_json::json!({"run_id":r.get::<_,String>(0)?,"method":r.get::<_,String>(1)?,"status":r.get::<_,String>(2)?,"started_at":r.get::<_,Option<String>>(3)?,"completed_at":r.get::<_,Option<String>>(4)?}))).map_err(|e|e.to_string())?;
    rows.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())
}


#[derive(Serialize)]
struct DnsIntelligenceReport {
    domain: String, aaaa_addresses: Vec<String>, mx_records: Vec<String>, ns_records: Vec<String>,
    spf_records: Vec<String>, dmarc_records: Vec<String>, provider: String,
    checked_at: String, notes: Vec<String>
}

#[tauri::command]
fn inspect_domain_full(domain: String, db: State<'_, AppDb>) -> Result<DnsIntelligenceReport, String> {
    use hickory_resolver::Resolver;
    let domain=domain.trim().trim_start_matches('@').trim_end_matches('.').to_ascii_lowercase();
    if domain.is_empty() || domain.len()>253 || !domain.contains('.') || !domain.split('.').all(|l| !l.is_empty() && l.len()<=63 && !l.starts_with('-') && !l.ends_with('-') && l.chars().all(|c|c.is_ascii_alphanumeric()||c=='-')) { return Err("Enter a valid domain name.".into()); }
    let resolver=Resolver::from_system_conf().map_err(|e|format!("Could not initialize the system DNS resolver: {e}"))?;
    let addresses=resolver.lookup_ip(domain.as_str()).map(|r|r.iter().map(|ip|ip.to_string()).collect::<Vec<_>>()).unwrap_or_default();
    let mx=resolver.mx_lookup(domain.as_str()).map(|r|r.iter().map(|x|format!("{} {}",x.preference(),x.exchange().to_utf8())).collect::<Vec<_>>()).unwrap_or_default();
    let ns=resolver.ns_lookup(domain.as_str()).map(|r|r.iter().map(|x|x.to_utf8()).collect::<Vec<_>>()).unwrap_or_default();
    let txt=resolver.txt_lookup(domain.as_str()).map(|r|r.iter().flat_map(|x|x.txt_data().iter().map(|b|String::from_utf8_lossy(b).to_string())).collect::<Vec<_>>()).unwrap_or_default();
    let spf=txt.iter().filter(|x|x.to_ascii_lowercase().starts_with("v=spf1")).cloned().collect::<Vec<_>>();
    let dmarc_name=format!("_dmarc.{}",domain);
    let dmarc=resolver.txt_lookup(dmarc_name.as_str()).map(|r|r.iter().flat_map(|x|x.txt_data().iter().map(|b|String::from_utf8_lossy(b).to_string())).filter(|x|x.to_ascii_lowercase().starts_with("v=dmarc1")).collect::<Vec<_>>()).unwrap_or_default();
    let mx_text=mx.join(" ").to_ascii_lowercase();
    let provider=if mx_text.contains("google")||mx_text.contains("googlemail") {"Google Workspace / Gmail"} else if mx_text.contains("outlook")||mx_text.contains("protection.outlook")||mx_text.contains("microsoft") {"Microsoft 365"} else if mx_text.contains("zoho") {"Zoho Mail"} else if mx_text.contains("proofpoint") {"Proofpoint"} else if mx_text.contains("mimecast") {"Mimecast"} else if mx.is_empty() {"No MX records observed"} else {"Other / unclassified MX provider"}.to_string();
    let mut notes=Vec::new();
    if mx.is_empty(){notes.push("No MX records were returned. This does not prove that individual mailboxes are absent.".into());}
    if spf.is_empty(){notes.push("No SPF TXT record was detected at the domain apex.".into());}
    if dmarc.is_empty(){notes.push("No DMARC TXT record was detected at _dmarc.".into());}
    notes.push("DNS records indicate domain mail configuration only; they do not establish mailbox existence or deliverability.".into());
    let checked_at=Utc::now().to_rfc3339();
    let evidence=serde_json::json!({"addresses":addresses,"mx":mx,"ns":ns,"spf":spf,"dmarc":dmarc,"provider":provider});
    let conn=db.0.lock().map_err(|e|e.to_string())?;
    conn.execute("INSERT INTO domain_observations(domain,lookup_type,outcome,evidence_json,reason,observed_at) VALUES(?1,'full_dns','completed',?2,NULL,?3)",params![domain,evidence.to_string(),checked_at]).map_err(|e|e.to_string())?;
    conn.execute("INSERT INTO audit_events(event_type,summary,created_at) VALUES('domain_dns_inspected',?1,?2)",params![format!("Collected DNS intelligence for {}",domain),checked_at]).map_err(|e|e.to_string())?;
    Ok(DnsIntelligenceReport{domain,aaaa_addresses:addresses,mx_records:mx,ns_records:ns,spf_records:spf,dmarc_records:dmarc,provider,checked_at,notes})
}

#[derive(Serialize)]
struct VerificationJobProgress { run_id:String, status:String, total:usize, processed:usize, syntax_valid:usize, syntax_invalid:usize }

#[tauri::command]
fn create_verification_job(db:State<'_,AppDb>)->Result<VerificationJobProgress,String>{
    let id=Uuid::new_v4().to_string(); let now=Utc::now().to_rfc3339(); let mut conn=db.0.lock().map_err(|e|e.to_string())?;
    let total:i64=conn.query_row("SELECT COUNT(*) FROM contacts",[],|r|r.get(0)).map_err(|e|e.to_string())?;
    conn.execute("INSERT INTO verification_runs(id,method,status,started_at,configuration_json) VALUES(?1,'syntax_batch','queued',?2,'{\\"stage\\":\\"syntax\\",\\"batch_size\\":200}')",params![id,now]).map_err(|e|e.to_string())?;
    Ok(VerificationJobProgress{run_id:id,status:"queued".into(),total:total as usize,processed:0,syntax_valid:0,syntax_invalid:0})
}

#[tauri::command]
fn control_verification_job(run_id:String,action:String,db:State<'_,AppDb>)->Result<String,String>{
    if !["pause","resume","cancel"].contains(&action.as_str()){return Err("Unsupported job action.".into());}
    let status=match action.as_str(){"pause"=>"paused","resume"=>"running",_=>"cancelled"};
    let conn=db.0.lock().map_err(|e|e.to_string())?;
    let changed=conn.execute("UPDATE verification_runs SET status=?1 WHERE id=?2 AND status IN ('queued','running','paused')",params![status,run_id]).map_err(|e|e.to_string())?;
    if changed==0{return Err("Job not found or already finished.".into());} Ok(status.into())
}

#[tauri::command]
fn process_verification_job_batch(run_id:String,db:State<'_,AppDb>)->Result<VerificationJobProgress,String>{
    let mut conn=db.0.lock().map_err(|e|e.to_string())?;
    let status:String=conn.query_row("SELECT status FROM verification_runs WHERE id=?1",params![run_id],|r|r.get(0)).map_err(|e|e.to_string())?;
    let total:i64=conn.query_row("SELECT COUNT(*) FROM contacts",[],|r|r.get(0)).map_err(|e|e.to_string())?;
    if status=="paused"||status=="cancelled"||status=="completed"{let (processed,valid,invalid)=job_counts(&conn,&run_id)?;return Ok(VerificationJobProgress{run_id,status,total:total as usize,processed,syntax_valid:valid,syntax_invalid:invalid});}
    conn.execute("UPDATE verification_runs SET status='running' WHERE id=?1",params![run_id]).map_err(|e|e.to_string())?;
    let contacts={let mut stmt=conn.prepare("SELECT c.id,c.email FROM contacts c WHERE NOT EXISTS(SELECT 1 FROM verification_results v WHERE v.run_id=?1 AND v.contact_id=c.id) ORDER BY c.id LIMIT 200").map_err(|e|e.to_string())?;let rows=stmt.query_map(params![run_id],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?))).map_err(|e|e.to_string())?;rows.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?};
    let tx=conn.transaction().map_err(|e|e.to_string())?;
    for (id,email) in contacts {let valid=normalize_email(&email).is_some();tx.execute("INSERT INTO verification_results(contact_id,run_id,stage,outcome,reason,evidence_json,observed_at) VALUES(?1,?2,'syntax',?3,?4,'{\\"method\\":\\"local_parser\\"}',?5)",params![id,run_id,if valid{"syntax_valid"}else{"syntax_invalid"},if valid{"Passed local syntax; mailbox not tested."}else{"Failed local syntax; no network lookup."},Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;}
    let remaining:i64=tx.query_row("SELECT COUNT(*) FROM contacts c WHERE NOT EXISTS(SELECT 1 FROM verification_results v WHERE v.run_id=?1 AND v.contact_id=c.id)",params![run_id],|r|r.get(0)).map_err(|e|e.to_string())?;
    if remaining==0 {tx.execute("UPDATE verification_runs SET status='completed',completed_at=?2 WHERE id=?1",params![run_id,Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;}
    tx.commit().map_err(|e|e.to_string())?;
    let (processed,valid,invalid)=job_counts(&conn,&run_id)?;
    let current:String=conn.query_row("SELECT status FROM verification_runs WHERE id=?1",params![run_id],|r|r.get(0)).map_err(|e|e.to_string())?;
    Ok(VerificationJobProgress{run_id,status:current,total:total as usize,processed,syntax_valid:valid,syntax_invalid:invalid})
}
fn job_counts(conn:&Connection,run_id:&str)->Result<(usize,usize,usize),String>{
    let (p,v,i):(i64,i64,i64)=conn.query_row("SELECT COUNT(*),SUM(CASE WHEN outcome='syntax_valid' THEN 1 ELSE 0 END),SUM(CASE WHEN outcome='syntax_invalid' THEN 1 ELSE 0 END) FROM verification_results WHERE run_id=?1",params![run_id],|r|Ok((r.get(0)?,r.get::<_,Option<i64>>(1)?.unwrap_or(0),r.get::<_,Option<i64>>(2)?.unwrap_or(0)))).map_err(|e|e.to_string())?;Ok((p as usize,v as usize,i as usize))
}


#[tauri::command]
fn export_contacts_xlsx(path:String,query:Option<String>,status:Option<String>,db:State<'_,AppDb>)->Result<usize,String>{
    let needle=format!("%{}%",query.unwrap_or_default().trim().to_ascii_lowercase());let status_filter=status.unwrap_or_default();
    let contacts={let conn=db.0.lock().map_err(|e|e.to_string())?;let mut stmt=conn.prepare("SELECT email,display_name,company,domain,status,created_at FROM contacts WHERE (?1='%%' OR lower(email) LIKE ?1 OR lower(domain) LIKE ?1 OR lower(coalesce(company,'')) LIKE ?1) AND (?2='' OR status=?2) ORDER BY id").map_err(|e|e.to_string())?;let rows=stmt.query_map(params![needle,status_filter],|r|Ok(vec![r.get::<_,String>(0)?,r.get::<_,Option<String>>(1)?.unwrap_or_default(),r.get::<_,Option<String>>(2)?.unwrap_or_default(),r.get::<_,String>(3)?,r.get::<_,String>(4)?,r.get::<_,String>(5)?])).map_err(|e|e.to_string())?;rows.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?};
    let mut workbook=rust_xlsxwriter::Workbook::new();let sheet=workbook.add_worksheet();let headers=["email","name","company","domain","status","created_at"];
    for (col,value) in headers.iter().enumerate(){sheet.write_string(0,col as u16,*value).map_err(|e|e.to_string())?;}
    for (row,values) in contacts.iter().enumerate(){for (col,value) in values.iter().enumerate(){sheet.write_string((row+1) as u32,col as u16,value).map_err(|e|e.to_string())?;}}
    workbook.save(&path).map_err(|e|format!("Could not write XLSX export: {e}"))?;
    let conn=db.0.lock().map_err(|e|e.to_string())?;
    conn.execute("INSERT INTO export_history(format,filter_summary,rows_exported,created_at) VALUES('xlsx','Local contact export',?1,?2)",params![contacts.len() as i64,Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
    conn.execute("INSERT INTO audit_events(event_type,summary,created_at) VALUES('contacts_exported',?1,?2)",params![format!("Exported {} contacts to XLSX",contacts.len()),Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
    Ok(contacts.len())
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
        .invoke_handler(tauri::generate_handler![get_dashboard_stats, list_contacts, preview_import_file, import_contacts_csv, search_contacts, update_contact_status, delete_contact, inspect_domain, verify_email_syntax, export_contacts_csv, run_bulk_syntax_verification, list_verification_runs, inspect_domain_full, create_verification_job, control_verification_job, process_verification_job_batch, export_contacts_xlsx])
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
