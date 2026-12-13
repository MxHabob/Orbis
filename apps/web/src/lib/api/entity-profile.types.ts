/**
 * Canonical TypeScript contracts matching the Rust Backend EntityProfile,
 * CalculationTrace, StudentPeriodReportCard, and DocForgeDataSourceSchema models 1:1.
 */

export interface TermWeightConfig {
  code: string;
  name: string;
  name_ar: string;
  weight: string | number;
  is_optional: boolean;
}

export interface PolicyGradeBand {
  code: string;
  label: string;
  label_ar: string;
  minimum_score: string | number;
  grade_points: string | number;
}

export interface SubjectPolicyOverride {
  subject_id?: string | null;
  subject_code?: string | null;
  org_unit_id?: string | null;
  passing_threshold_percentage?: string | number | null;
  counts_in_total: boolean;
  counts_in_gpa: boolean;
  affects_promotion: boolean;
}

export interface CalendarProfileConfig {
  term_structure: string;
  terms_per_year: number;
  sub_periods_per_term: number;
  allow_summer_term: boolean;
  /** First day of the work week (1 = Sunday .. 7 = Saturday). */
  week_starts_on?: number;
  /** Working days in order (1 = Sunday .. 7 = Saturday). */
  working_days?: number[];
  term_weights: TermWeightConfig[];
}

export interface GradingProfileConfig {
  grading_system: string;
  gpa_enabled: boolean;
  gpa_scale: string | number;
  coursework_max_score: string | number;
  exam_max_score: string | number;
  term_max_score: string | number;
  annual_max_score: string | number;
  certificate_exam_max_score: string | number;
  certificate_cumulative_max_score: string | number;
  certificate_cumulative_year_count: number;
  default_components: Array<{
    code: string;
    name: string;
    nameAr?: string | null;
    maxScore: string | number;
    weight: string | number;
    sortOrder: number;
    isRequired: boolean;
    componentType?: string | null;
    minScore?: string | number | null;
  }>;
  round_intermediate_results: boolean;
}

export type TermAggregationStrategy =
  | "sub_periods_average"
  | "direct_components"
  | "hybrid";

export interface GraceMarksPolicy {
  enabled: boolean;
  min_eligible_percentage: string | number;
  max_grace_per_subject: string | number;
  max_total_grace_per_student: string | number;
  max_subjects_eligible: number;
}

export interface ResitPolicy {
  score_cap_percentage?: string | number | null;
  allow_carryover: boolean;
  max_carryover_subjects: number;
}

export interface AcademicPolicyProfileConfig {
  passing_threshold_percentage: string | number;
  honors_threshold_percentage: string | number;
  minimum_final_exam_score?: string | number | null;
  max_failed_subjects_for_conditional_pass: number;
  resit_enabled: boolean;
  max_failed_subjects_for_resit: number;
  min_attendance_rate: string | number;
  deprivation_on_absence_enabled: boolean;
  rounding_mode: "round_half_up" | "round_up" | "round_down" | "truncate";
  decimal_places: number;
  ranking_enabled: boolean;
  ranking_scope: "class" | "grade_level" | "org_unit" | "cohort";
  tie_policy: "standard_competition" | "dense" | "fractional";
  max_displayed_rank?: number | null;
  show_tied_rank_label?: boolean;
  percentile_ranking_enabled: boolean;
  grade_bands: PolicyGradeBand[];
  subject_overrides: SubjectPolicyOverride[];
  term_aggregation_strategy?: TermAggregationStrategy;
  grace_marks_policy?: GraceMarksPolicy;
  resit_policy?: ResitPolicy;
}

export interface TerminologyConfig {
  learner_en: string;
  learner_ar: string;
  subject_en: string;
  subject_ar: string;
  term_en: string;
  term_ar: string;
  section_en: string;
  section_ar: string;
  coursework_en: string;
  coursework_ar: string;
  exam_en: string;
  exam_ar: string;
}

export interface EntityProfile {
  version: number;
  institution_type: string;
  preset_key: string;
  calendar: CalendarProfileConfig;
  grading: GradingProfileConfig;
  policy: AcademicPolicyProfileConfig;
  exams: {
    secret_numbers_enabled: boolean;
    committees_enabled: boolean;
    seating_auto_assign: boolean;
    blind_grading_enabled: boolean;
  };
  docforge: {
    default_templates: Record<string, string>;
    enabled_certificate_levels: string[];
    show_calculation_breakdown: boolean;
  };
  terminology: TerminologyConfig;
}

export interface DocForgeFieldDef {
  key: string;
  label: string;
  label_ar: string;
  data_type: string;
  description?: string | null;
  description_ar?: string | null;
  default_format?: string | null;
}

export interface DocForgeTableDef {
  key: string;
  label: string;
  label_ar: string;
  description: string;
  description_ar: string;
  columns: DocForgeFieldDef[];
  groupable_fields: string[];
  sortable_fields: string[];
  aggregatable_fields: string[];
}

export interface DocForgeDataSourceSchema {
  provider_key: string;
  category: "academic" | "exam" | "organizational" | "finance";
  document_type: string;
  name: string;
  name_ar: string;
  description: string;
  description_ar: string;
  allowed_relations: string[];
  fields: DocForgeFieldDef[];
  tables: DocForgeTableDef[];
}

export interface TermAnnualContribution {
  period_id?: string | null;
  term_code: string;
  term_name: string;
  term_name_ar?: string | null;
  weight: string | number;
  raw_score: string | number;
  raw_max: string | number;
  weighted_contribution: string | number;
  result?: {
    monthly_contribution?: string | number;
    term_final_exam?: string | number | null;
    term_total?: string | number;
    term_max?: string | number;
    monthly_results?: Array<{
      breakdown?: {
        components?: Array<{ code: string; score: string | number }>;
      };
    }>;
  } | null;
}

export interface SubjectPeriodScoreRow {
  subject_id: string;
  subject_code: string;
  subject_name: string;
  subject_name_ar?: string | null;
  breakdown: import("./types").PeriodComponentScores;
  percentage: string | number;
  letter_grade?: string | null;
  status: string;
  counts_in_total: boolean;
}

export interface StudentPeriodReportCard {
  student_id: string;
  student_name: string;
  student_name_ar?: string | null;
  student_number?: string | null;
  section_id: string;
  section_name: string;
  section_name_ar?: string | null;
  period_id: string;
  period_code: string;
  period_name: string;
  period_name_ar?: string | null;
  subjects: SubjectPeriodScoreRow[];
  total_score: string | number;
  max_possible_score: string | number;
  overall_percentage: string | number;
  overall_letter_grade?: string | null;
  overall_letter_grade_ar?: string | null;
  rank_in_class?: number | null;
  percentile_in_class?: string | number | null;
  total_students_in_class: number;
  status: string;
  policy_version: number;
  calculated_at: string;
}
