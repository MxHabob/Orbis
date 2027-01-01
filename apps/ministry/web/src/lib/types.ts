export interface OfficeEntry {
  code: string;
  name_ar: string;
  name: string;
  region_ar: string;
  region_en: string;
}

export interface OfficeSettings {
  office_code: string;
  office_name_ar: string;
  office_name: string;
  listen_port: number;
  upstream_url?: string | null;
  upstream_secret?: string | null;
  auto_forward_upstream?: boolean;
}

export interface RegisteredOffice {
  id: string;
  office_code: string;
  name_ar: string;
  name: string;
  sync_secret: string;
  status: string;
  last_sync_at?: string | null;
  created_at: string;
}

export interface ApprovalStep {
  office_code: string;
  office_name_ar: string;
  approved_by: string;
  approved_at: string;
  role: string;
}

export interface School {
  id: string;
  school_code: string;
  name_ar: string;
  name: string;
  sync_secret: string;
  status: string;
  last_sync_at?: string | null;
  created_at: string;
}

export interface Batch {
  id: string;
  school_code: string;
  school_name_ar: string;
  period_name: string;
  academic_year_name?: string | null;
  grades_count: number;
  reports_count: number;
  payload_hash: string;
  status: string;
  review_notes?: string | null;
  source_mode: string;
  received_at: string;
  reviewed_at?: string | null;
  source_office_code?: string | null;
  source_office_name_ar?: string | null;
  approval_chain_json?: string;
  upstream_status?: string;
  upstream_synced_at?: string | null;
  upstream_error?: string | null;
  idempotency_key?: string | null;
}

export interface GradeRow {
  [key: string]: unknown;
  id: string;
  batch_id: string;
  school_code: string;
  school_name_ar: string;
  period_name: string;
  student_number: string;
  seat_number?: string | null;
  student_name_ar: string;
  grade_level?: string | null;
  section_name?: string | null;
  subject_name?: string | null;
  score?: number | null;
  max_score?: number | null;
  percentage?: number | null;
  outcome?: string | null;
}

export interface ReportAttachment {
  id: string;
  batch_id: string;
  report_code: string;
  title_ar: string;
  format: string;
  sha256: string;
  content_base64: string;
}

export interface BatchDetails {
  batch: Batch;
  grades: GradeRow[];
  reports: ReportAttachment[];
}

export type MinistryRole =
  | "office_director"
  | "control_reviewer"
  | "sync_officer"
  | "auditor";

export interface MinistryUser {
  id: string;
  username: string;
  full_name_ar: string;
  full_name_en: string;
  role: MinistryRole;
  is_active: boolean;
  created_at: string;
  last_login_at?: string | null;
}

export interface AuditLogEntry {
  id: string;
  user_id: string;
  username: string;
  action: string;
  target_type: string;
  target_id: string;
  details_json: string;
  created_at: string;
}

export interface LicenseStatus {
  office_code: string;
  plan: string;
  max_schools: number;
  current_schools: number;
  status: string;
  expires_at: string;
  activated_at: string;
}

export interface AuthStatus {
  needs_bootstrap: boolean;
  office_code: string;
  office_name_ar: string;
  office_name: string;
}

export interface AuthResponse {
  token: string;
  user: MinistryUser;
}

export interface SchoolRankingRow {
  [key: string]: unknown;
  id: string;
  school_code: string;
  school_name_ar: string;
  students_count: number;
  records_count: number;
  avg_percentage: number;
  pass_rate: number;
  excellence_rate: number;
}

export interface SubjectBreakdownRow {
  [key: string]: unknown;
  id: string;
  subject_name: string;
  records_count: number;
  avg_percentage: number;
  pass_rate: number;
  excellence_rate: number;
}

export interface AnalyticsOverview {
  total_schools: number;
  total_batches: number;
  approved_batches: number;
  pending_batches: number;
  total_students: number;
  total_records: number;
  avg_percentage: number;
  pass_rate: number;
  excellence_rate: number;
  at_risk_rate: number;
  intelligence_index: number;
  filter_schools: string[];
  filter_offices: string[];
  filter_periods: string[];
  filter_levels: string[];
  filter_subjects: string[];
  school_rankings: SchoolRankingRow[];
  subject_breakdown: SubjectBreakdownRow[];
}
