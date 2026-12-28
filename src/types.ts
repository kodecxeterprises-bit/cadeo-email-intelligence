export type Contact = {
  id: number;
  email: string;
  normalized_email: string;
  domain: string;
  display_name: string | null;
  company: string | null;
  status: string;
  created_at: string;
};

export type DashboardStats = {
  total_contacts: number;
  imported_today: number;
  distinct_domains: number;
  pending_review: number;
};

export type ImportResult = {
  batch_id: string;
  rows_seen: number;
  imported: number;
  duplicates: number;
  invalid: number;
  errors: string[];
};
export type ImportPreview = {
  path: string;
  file_name: string;
  columns: string[];
  sample_rows: string[][];
  total_rows: number;
  has_header: boolean;
};
