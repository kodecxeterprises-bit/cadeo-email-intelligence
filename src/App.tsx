import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  Activity, ArrowDownToLine, ArrowUpFromLine, BadgeCheck,
  ChevronDown, CircleHelp, Command, Database, FileSpreadsheet, FolderOpen,
  Gauge, Globe2, LayoutDashboard, ListChecks, Mail, MoreHorizontal, Plus, Search,
  Settings2, ShieldCheck, Sparkles, Users, X
} from "lucide-react";
import type { Contact, DashboardStats, ImportPreview, ImportResult } from "./types";

type NavItem = "Overview" | "Contacts" | "Import center" | "Domain intelligence" | "Verification" | "Exports" | "Activity log" | "Settings";

const nav: { label: NavItem; icon: typeof LayoutDashboard; section: string }[] = [
  { label: "Overview", icon: LayoutDashboard, section: "WORKSPACE" },
  { label: "Contacts", icon: Users, section: "WORKSPACE" },
  { label: "Import center", icon: ArrowUpFromLine, section: "WORKSPACE" },
  { label: "Domain intelligence", icon: Globe2, section: "INTELLIGENCE" },
  { label: "Verification", icon: ListChecks, section: "INTELLIGENCE" },
  { label: "Exports", icon: ArrowDownToLine, section: "DATA" },
  { label: "Activity log", icon: Activity, section: "DATA" },
  { label: "Settings", icon: Settings2, section: "SYSTEM" }
];

const isTauri = "__TAURI_INTERNALS__" in window;

export default function App() {
  const [active, setActive] = useState<NavItem>("Overview");
  const [stats, setStats] = useState<DashboardStats>({ total_contacts: 0, imported_today: 0, distinct_domains: 0, pending_review: 0 });
  const [contacts, setContacts] = useState<Contact[]>([]);
  const [search, setSearch] = useState("");
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState(false);
  const [lastImport, setLastImport] = useState<ImportResult | null>(null);
  const [preview, setPreview] = useState<ImportPreview | null>(null);
  const [mapping, setMapping] = useState<{ email: number; name: number | null; company: number | null }>({ email: 0, name: null, company: null });
  const [domainInput, setDomainInput] = useState("");
  const [domainReport, setDomainReport] = useState<{ domain: string; resolved_ips: string[]; resolution_status: string; checked_at: string; explanation: string } | null>(null);
  const [verifyInput, setVerifyInput] = useState("");
  const [syntaxReport, setSyntaxReport] = useState<{ input: string; normalized_email: string | null; domain: string | null; outcome: string; explanation: string } | null>(null);
  const [verificationJob, setVerificationJob] = useState<{run_id:string;status:string;checked:number;syntax_valid:number;syntax_invalid:number;completed_at:string}|null>(null);
  const [verificationRuns, setVerificationRuns] = useState<Array<{run_id:string;method:string;status:string;started_at:string|null;completed_at:string|null}>>([]);
  async function loadVerificationRuns() { if (!isTauri) return; try { setVerificationRuns(await invoke("list_verification_runs", {limit:20})); } catch(e) { setNotice(String(e)); } }
  async function runBulkSyntax() { if (!isTauri) return; setBusy(true); setNotice(""); try { const result=await invoke<{run_id:string;status:string;checked:number;syntax_valid:number;syntax_invalid:number;completed_at:string}>("run_bulk_syntax_verification"); setVerificationJob(result); await loadVerificationRuns(); setNotice(`Syntax pass complete: ${result.checked.toLocaleString()} checked, ${result.syntax_valid.toLocaleString()} valid, ${result.syntax_invalid.toLocaleString()} invalid.`); } catch(e) { setNotice("Verification failed: "+String(e)); } finally { setBusy(false); } }

  async function refresh() {
    if (!isTauri) return;
    try {
      const [s, c] = await Promise.all([
        invoke<DashboardStats>("get_dashboard_stats"),
        invoke<Contact[]>("list_contacts", { limit: 5000 })
      ]);
      setStats(s); setContacts(c);
    } catch (e) { setNotice(String(e)); }
  }
  useEffect(() => { void refresh(); void loadVerificationRuns(); }, []);


  async function importFile() {
    if (!isTauri) { setNotice("Run the desktop build to preview and import local files."); return; }
    const selected = await open({ multiple: false, filters: [{ name: "Contact lists", extensions: ["csv", "txt"] }] });
    if (!selected || Array.isArray(selected)) return;
    setBusy(true); setNotice(""); setPreview(null);
    try {
      const result = await invoke<ImportPreview>("preview_import_file", { path: selected });
      setPreview(result);
      const lower = result.columns.map(v => v.trim().toLowerCase());
      const findColumn = (names: string[]) => lower.findIndex(v => names.includes(v));
      const email = findColumn(["email", "email address", "e-mail", "mail"]);
      const name = findColumn(["name", "full name", "contact name"]);
      const company = findColumn(["company", "organization", "organisation"]);
      setMapping({ email: email >= 0 ? email : 0, name: name >= 0 ? name : null, company: company >= 0 ? company : null });
      setActive("Import center");
    } catch (e) { setNotice("Could not preview file: " + String(e)); }
    finally { setBusy(false); }
  }

  async function confirmImport() {
    if (!preview || !isTauri) return;
    setBusy(true); setNotice("");
    try {
      const result = await invoke<ImportResult>("import_contacts_csv", { path: preview.path, emailColumn: mapping.email, nameColumn: mapping.name, companyColumn: mapping.company, hasHeader: preview.has_header });
      setLastImport(result);
      setNotice("Import complete: " + result.imported + " added, " + result.duplicates + " duplicates, " + result.invalid + " invalid.");
      setPreview(null); await refresh(); setActive("Overview");
    } catch (e) { setNotice("Import failed: " + String(e)); }
    finally { setBusy(false); }
  }

  const filtered = useMemo(() => contacts.filter(c => [c.email,c.domain,c.display_name ?? "",c.company ?? ""].some(v => v.toLowerCase().includes(search.toLowerCase()))), [contacts, search]);

  async function changeStatus(contact: Contact, status: string) { try { await invoke("update_contact_status", { contactId: contact.id, status }); await refresh(); } catch(e) { setNotice(String(e)); } }
  async function removeContact(contact: Contact) { if (!window.confirm(`Delete ${contact.email}? This cannot be undone.`)) return; try { await invoke("delete_contact", { contactId: contact.id }); await refresh(); setNotice("Contact deleted."); } catch(e) { setNotice(String(e)); } }
  async function runDomainLookup() { if (!isTauri) return; setBusy(true); setDomainReport(null); try { setDomainReport(await invoke("inspect_domain", { domain: domainInput })); } catch(e) { setNotice(String(e)); } finally { setBusy(false); } }
  async function runSyntaxCheck() { if (!isTauri) return; try { setSyntaxReport(await invoke("verify_email_syntax", { email: verifyInput })); } catch(e) { setNotice(String(e)); } }
  async function exportCsv() { if (!isTauri) return; const path = await save({ defaultPath:"cadeo-contacts.csv", filters:[{name:"CSV file",extensions:["csv"]}] }); if (!path) return; setBusy(true); try { const count = await invoke<number>("export_contacts_csv", { path, query:search, status:null }); setNotice(`Exported ${count.toLocaleString()} contacts to CSV.`); } catch(e) { setNotice(String(e)); } finally { setBusy(false); } }
  const groups = [...new Set(nav.map(n => n.section))];

  return <div className="app-shell">
    <aside className="sidebar">
      <div className="brand"><div className="brand-mark"><Mail size={19}/></div><div><strong>cadeo<span>.</span></strong><small>EMAIL INTELLIGENCE</small></div></div>
      <button className="workspace-switch"><div className="workspace-avatar">CR</div><div className="workspace-copy"><b>Cadeo Resources</b><small>Local workspace</small></div><ChevronDown size={15}/></button>
      <div className="nav-wrap">{groups.map(group => <div className="nav-group" key={group}><div className="nav-caption">{group}</div>{nav.filter(n => n.section === group).map(item => <button key={item.label} onClick={() => setActive(item.label)} className={active === item.label ? "nav-item active" : "nav-item"}><item.icon size={17}/><span>{item.label}</span>{item.label === "Contacts" && stats.total_contacts > 0 && <em>{stats.total_contacts.toLocaleString()}</em>}</button>)}</div>)}</div>
      <div className="sidebar-bottom"><div className="privacy-card"><div className="privacy-icon"><ShieldCheck size={17}/></div><div><b>Your data stays here</b><p>Processed locally on this device.</p></div></div><button className="help-link"><CircleHelp size={16}/> Help & documentation</button><div className="profile-row"><div className="profile-avatar">K</div><div><b>Kodecx Enterprises</b><small>Developer workspace</small></div><MoreHorizontal size={17}/></div></div>
    </aside>

    <main className="main-area">
      <header className="topbar"><div className="breadcrumbs"><span>Workspace</span><b>/</b><strong>{active}</strong></div><div className="top-actions"><div className="local-pill"><span/> LOCAL MODE</div><button className="icon-btn" title="Help"><CircleHelp size={18}/></button><div className="top-avatar">K</div></div></header>
      <div className="page-content">
        <div className="welcome-row"><div><div className="eyebrow"><Sparkles size={13}/> YOUR EMAIL OPERATIONS, ORGANIZED</div><h1>{active === "Overview" ? "Good to see you." : active}</h1><p className="subhead">{active === "Overview" ? "A clear picture of your contact data and its quality." : pageDescription(active)}</p></div><button className="primary-btn" onClick={importFile} disabled={busy}><Plus size={17}/>{busy ? "Importing…" : "Import contacts"}</button></div>
        {notice && <div className="notice"><span>{notice}</span><button onClick={() => setNotice("")}><X size={15}/></button></div>}
        {active === "Overview" ? <>
          <div className="stat-grid">
            <Stat icon={Users} label="Total contacts" value={stats.total_contacts.toLocaleString()} note="Saved in this workspace" tone="blue"/>
            <Stat icon={FileSpreadsheet} label="Imported today" value={stats.imported_today.toLocaleString()} note="New records added today" tone="green"/>
            <Stat icon={Globe2} label="Unique domains" value={stats.distinct_domains.toLocaleString()} note="Across your contact list" tone="violet"/>
            <Stat icon={Gauge} label="Needs review" value={stats.pending_review.toLocaleString()} note="Awaiting intelligence checks" tone="amber"/>
          </div>
          <div className="content-grid">
            <section className="panel"><div className="panel-head"><div><h2>Recent contacts</h2><p>Your latest imported records</p></div><button className="text-btn" onClick={() => setActive("Contacts")}>View all <span>→</span></button></div>
              {contacts.length ? <ContactTable contacts={contacts.slice(0,5)} onStatus={changeStatus} onDelete={removeContact}/> : <EmptyState onImport={importFile}/>}
            </section>
            <section className="panel quick-panel"><div className="panel-head"><div><h2>Quick actions</h2><p>Keep your data moving</p></div><div className="soft-icon"><Command size={17}/></div></div>
              <QuickAction icon={ArrowUpFromLine} title="Import a contact list" desc="CSV and TXT files" onClick={importFile}/>
              <QuickAction icon={Search} title="Explore your contacts" desc="Search and organize records" onClick={() => setActive("Contacts")}/>
              <QuickAction icon={Globe2} title="Review domain health" desc="DNS and mail routing evidence" onClick={() => setActive("Domain intelligence")}/>
              <QuickAction icon={ArrowDownToLine} title="Export your data" desc="Create a local copy" onClick={() => setActive("Exports")}/>
            </section>
          </div>
          <section className="panel workflow-panel"><div className="panel-head"><div><h2>Intelligence workflow</h2><p>Each stage adds evidence — not assumptions.</p></div><span className="workflow-tag"><BadgeCheck size={14}/> EVIDENCE FIRST</span></div><div className="workflow-steps"><WorkflowStep number="01" icon={Mail} title="Import" desc="Bring in your contact data" state="ready"/><div className="step-line"/><WorkflowStep number="02" icon={ListChecks} title="Normalize" desc="Clean up and deduplicate" state="next"/><div className="step-line"/><WorkflowStep number="03" icon={Globe2} title="Domain checks" desc="DNS and MX observations" state="next"/><div className="step-line"/><WorkflowStep number="04" icon={ShieldCheck} title="Review evidence" desc="Understand what is known" state="next"/></div></section>
        </> : active === "Import center" ? <section className="panel import-center"><div className="panel-head"><div><h2>Import preview</h2><p>Inspect your local file before adding records.</p></div><span className="workflow-tag">LOCAL FILE</span></div>{preview ? <><div className="import-summary"><div><small>FILE</small><b>{preview.file_name}</b></div><div><small>ROWS DETECTED</small><b>{preview.total_rows.toLocaleString()}</b></div><div><small>HEADER ROW</small><b>{preview.has_header ? "Detected" : "Not detected"}</b></div></div><div className="preview-table"><table><thead><tr>{preview.columns.map((column,i)=><th key={i}>{column || ("COLUMN " + (i+1))}</th>)}</tr></thead><tbody>{preview.sample_rows.map((row,i)=><tr key={i}>{preview.columns.map((_,j)=><td key={j}>{row[j] || "—"}</td>)}</tr>)}</tbody></table></div><p className="preview-note">Showing up to five sample rows. Your original file remains on this device.</p><div className="mapping-grid"><label>Email column<select value={mapping.email} onChange={e => setMapping(m => ({ ...m, email: Number(e.target.value) }))}>{preview.columns.map((column,i)=><option key={i} value={i}>{column || `Column ${i+1}`}</option>)}</select></label><label>Name column<select value={mapping.name ?? ""} onChange={e => setMapping(m => ({ ...m, name: e.target.value === "" ? null : Number(e.target.value) }))}><option value="">Do not import</option>{preview.columns.map((column,i)=><option key={i} value={i}>{column || `Column ${i+1}`}</option>)}</select></label><label>Company column<select value={mapping.company ?? ""} onChange={e => setMapping(m => ({ ...m, company: e.target.value === "" ? null : Number(e.target.value) }))}><option value="">Do not import</option>{preview.columns.map((column,i)=><option key={i} value={i}>{column || `Column ${i+1}`}</option>)}</select></label></div><div className="coming-actions"><button className="primary-btn" onClick={confirmImport} disabled={busy}><ArrowUpFromLine size={15}/>{busy ? "Importing…" : "Confirm import"}</button><button className="secondary-btn" onClick={() => setPreview(null)}>Choose another file</button></div></> : <div className="empty-state"><div className="empty-art"><FileSpreadsheet size={25}/><span><Plus size={13}/></span></div><h3>Ready for your contact list?</h3><p>Select a CSV or TXT file to inspect its columns and sample rows before importing.</p><button className="primary-btn" onClick={importFile} disabled={busy}><FolderOpen size={15}/> Choose a file</button></div>}</section> : active === "Contacts" ? <section className="panel contacts-panel"><div className="panel-head"><div><h2>Contact directory</h2><p>{stats.total_contacts.toLocaleString()} records stored locally</p></div><div className="table-actions"><div className="search-box"><Search size={16}/><input value={search} onChange={e => setSearch(e.target.value)} placeholder="Search email addresses…"/></div><button className="filter-btn" onClick={exportCsv}><ArrowDownToLine size={16}/> Export CSV</button></div></div>{filtered.length ? <ContactTable contacts={filtered} onStatus={changeStatus} onDelete={removeContact}/> : <EmptyState onImport={importFile}/>}</section> : <>{active === "Domain intelligence" ? <section className="panel intelligence-panel"><div className="panel-head"><div><h2>Domain lookup</h2><p>Resolve public host address records using your system DNS resolver.</p></div><span className="workflow-tag">DNS EVIDENCE</span></div><div className="intelligence-form"><input value={domainInput} onChange={e=>setDomainInput(e.target.value)} placeholder="example.com" onKeyDown={e=>e.key==="Enter"&&runDomainLookup()}/><button className="primary-btn" onClick={runDomainLookup} disabled={busy||!domainInput.trim()}>{busy?"Checking…":"Inspect domain"}</button></div>{domainReport ? <div className="evidence-card"><div className="evidence-heading"><b>{domainReport.domain}</b><span className="status-chip">{domainReport.resolution_status}</span></div><p>{domainReport.explanation}</p><div className="evidence-values"><small>RESOLVED IP ADDRESSES</small>{domainReport.resolved_ips.length ? domainReport.resolved_ips.map(ip=><code key={ip}>{ip}</code>) : <span>No address records returned</span>}</div><small className="muted-cell">Checked {new Date(domainReport.checked_at).toLocaleString()}</small></div>:<div className="empty-state"><div className="empty-art"><Globe2 size={25}/></div><h3>Investigate a domain</h3><p>Enter a domain to collect address-resolution evidence. MX/mail routing is not yet evaluated by this first engine.</p></div>}</section> : active === "Verification" ? <section className="panel intelligence-panel"><div className="panel-head"><div><h2>Verification workspace</h2><p>Run local syntax checks across saved contacts and retain a run history.</p></div><span className="workflow-tag">EVIDENCE ONLY</span></div><div className="intelligence-form"><input value={verifyInput} onChange={e=>setVerifyInput(e.target.value)} placeholder="name@example.com" onKeyDown={e=>e.key==="Enter"&&runSyntaxCheck()}/><button className="secondary-btn" onClick={runSyntaxCheck} disabled={!verifyInput.trim()}>Check one address</button><button className="primary-btn" onClick={runBulkSyntax} disabled={busy||contacts.length===0}>{busy?"Running…":"Verify all contacts"}</button></div>{syntaxReport&&<div className="evidence-card"><div className="evidence-heading"><b>{syntaxReport.input}</b><span className={syntaxReport.outcome==="syntax_valid"?"status-chip":"status-chip invalid"}>{syntaxReport.outcome==="syntax_valid"?"Syntax valid":"Syntax invalid"}</span></div><p>{syntaxReport.explanation}</p>{syntaxReport.normalized_email&&<code>{syntaxReport.normalized_email}</code>}</div>}{verificationJob&&<div className="evidence-card"><div className="evidence-heading"><b>Latest verification run</b><span className="status-chip">{verificationJob.status}</span></div><div className="import-summary"><div><small>CHECKED</small><b>{verificationJob.checked.toLocaleString()}</b></div><div><small>SYNTAX VALID</small><b>{verificationJob.syntax_valid.toLocaleString()}</b></div><div><small>SYNTAX INVALID</small><b>{verificationJob.syntax_invalid.toLocaleString()}</b></div></div><p>Run ID: <code>{verificationJob.run_id}</code></p><p>This run checks syntax only; it does not query DNS or confirm mailbox existence.</p></div>}<div className="panel-head" style={{marginTop:24}}><div><h2>Recent runs</h2><p>Persistent verification history stored locally.</p></div><button className="text-btn" onClick={loadVerificationRuns}>Refresh history</button></div>{verificationRuns.length?<div className="table-scroll"><table><thead><tr><th>RUN ID</th><th>METHOD</th><th>STATUS</th><th>COMPLETED</th></tr></thead><tbody>{verificationRuns.map(run=><tr key={run.run_id}><td><code>{run.run_id.slice(0,8)}</code></td><td>{run.method}</td><td><span className="status-chip">{run.status}</span></td><td className="muted-cell">{run.completed_at?new Date(run.completed_at).toLocaleString():"—"}</td></tr>)}</tbody></table></div>:<div className="empty-state"><div className="empty-art"><ShieldCheck size={25}/></div><h3>No verification runs yet</h3><p>Run a syntax pass to create your first saved verification record.</p></div>}</section> : active === "Exports" ? <section className="panel intelligence-panel"><div className="panel-head"><div><h2>Export contacts</h2><p>Create a portable copy of your local contact database.</p></div><span className="workflow-tag">LOCAL EXPORT</span></div><div className="export-callout"><FileSpreadsheet size={28}/><div><b>CSV export</b><p>Exports email, name, company, domain, status and creation date. The current contact search is applied.</p></div><button className="primary-btn" onClick={exportCsv} disabled={busy}><ArrowDownToLine size={15}/> Export CSV</button></div></section> : <section className="panel coming-panel"><div className="coming-icon"><Database size={25}/></div><div className="eyebrow">MODULE FOUNDATION</div><h2>{active} is up next</h2><p>{pageDescription(active)} This module will build on the same local database and evidence model.</p><div className="coming-actions"><button className="primary-btn" onClick={() => setActive("Import center")}><FolderOpen size={16}/> Go to import center</button><button className="secondary-btn" onClick={() => setActive("Overview")}>Back to overview</button></div></section>}</>}
        {lastImport && <div className="import-footnote">Last import · {lastImport.rows_seen} rows scanned · {lastImport.imported} added · {lastImport.duplicates} duplicates · {lastImport.invalid} invalid</div>}
        <footer className="page-footer"><span>CADEO EMAIL INTELLIGENCE <b>·</b> VERSION 0.1.0</span><span><ShieldCheck size={13}/> LOCAL-FIRST BY DESIGN</span></footer>
      </div>
    </main>
  </div>;
}

function pageDescription(page: NavItem) {
  const descriptions: Record<NavItem,string> = {
    "Overview":"A clear picture of your contact data and its quality.",
    "Contacts":"Search, review, and organize your locally stored contacts.",
    "Import center":"Bring contact lists into your workspace with a clear preview.",
    "Domain intelligence":"Understand DNS and mail-routing signals for each domain.",
    "Verification":"Review evidence by stage. No unsupported mailbox claims.",
    "Exports":"Create clean, portable exports from your local records.",
    "Activity log":"See the history of imports, changes, and verification runs.",
    "Settings":"Manage local storage, privacy, and application preferences."
  };
  return descriptions[page];
}
function Stat({icon: Icon,label,value,note,tone}:{icon:typeof Users;label:string;value:string;note:string;tone:string}) {
  return <div className="stat-card"><div className={`stat-icon ${tone}`}><Icon size={18}/></div><div className="stat-label">{label}</div><div className="stat-value">{value}</div><div className="stat-note">{note}</div></div>;
}
function ContactTable({contacts,onStatus,onDelete}:{contacts:Contact[];onStatus:(contact:Contact,status:string)=>void;onDelete:(contact:Contact)=>void}) {
  return <div className="table-scroll"><table><thead><tr><th>EMAIL ADDRESS</th><th>DOMAIN</th><th>STATUS</th><th>ADDED</th><th>ACTIONS</th></tr></thead><tbody>{contacts.map(c=><tr key={c.id}><td><div className="email-cell"><div className="email-avatar">{c.email[0]?.toUpperCase() ?? "?"}</div><span>{c.email}</span></div></td><td className="muted-cell">{c.domain}</td><td><span className="status-chip"><i/>{c.status}</span></td><td className="muted-cell">{new Date(c.created_at).toLocaleDateString()}</td><td><div className="contact-row-actions"><button onClick={()=>onStatus(c,c.status==="archived"?"pending":"archived")}>{c.status==="archived"?"Restore":"Archive"}</button><button className="danger-action" onClick={()=>onDelete(c)}>Delete</button></div></td></tr>)}</tbody></table></div>;
}
function EmptyState({onImport}:{onImport:()=>void}) {
  return <div className="empty-state"><div className="empty-art"><Mail size={25}/><span><Plus size={13}/></span></div><h3>Your contact list starts here</h3><p>Import a CSV or TXT file to build your local contact workspace.</p><button className="secondary-btn" onClick={onImport}><ArrowUpFromLine size={15}/> Import your first list</button></div>;
}
function QuickAction({icon:Icon,title,desc,onClick}:{icon:typeof Users;title:string;desc:string;onClick:()=>void}) {
  return <button className="quick-action" onClick={onClick}><div className="quick-action-icon"><Icon size={17}/></div><div><b>{title}</b><small>{desc}</small></div><span>→</span></button>;
}
function WorkflowStep({number,icon:Icon,title,desc,state}:{number:string;icon:typeof Users;title:string;desc:string;state:string}) {
  return <div className="workflow-step"><div className={`step-icon ${state}`}><Icon size={17}/></div><div className="step-number">{number}</div><b>{title}</b><small>{desc}</small></div>;
}