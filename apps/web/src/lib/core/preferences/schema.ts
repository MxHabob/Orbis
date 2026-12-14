import type { PreferenceScope } from "../persistence/storage-key";

export type ThemeMode = "light" | "dark" | "system";
export type ThemePackId =
  | "orbis-modern"
  | "midnight-slate"
  | "emerald-academy"
  | "warm-sand"
  | "github-primer"
  | "tokyo-night"
  | "catppuccin"
  | "graphite-mono";
export type FontSize = "default" | "comfortable" | "large" | "larger";
export type FontWeight = "default" | "medium" | "bold";
export type ContrastPreference = "normal" | "enhanced" | "high";
export type MotionPreference = "system" | "reduce" | "full";
export type ToastPosition =
  | "top-left"
  | "top-center"
  | "top-right"
  | "bottom-left"
  | "bottom-center"
  | "bottom-right";

export type SpeechScope = "off" | "tables_only" | "inputs_only" | "all";
export type SpeechTableDetail = "value_only" | "cell_and_value";
export type SpeechLanguage = "auto" | "ar" | "en";

export interface PreferenceValueMap {
  // Device scope
  "device.theme": ThemeMode;
  "device.themePack": ThemePackId;
  "device.toastPosition": ToastPosition;
  "device.speech.voiceURI": string;
  "device.speech.rate": number;
  "device.speech.pitch": number;
  "device.sound.enabled": boolean;
  "device.sound.volume": number;
  "device.sound.toasts": boolean;
  "device.sound.tasks": boolean;
  "device.sound.notifications": boolean;
  "device.sound.updates": boolean;

  // User scope (cross-org personal accessibility & speech preferences)
  "a11y.fontSize": FontSize;
  "a11y.fontWeight": FontWeight;
  "a11y.contrast": ContrastPreference;
  "a11y.motion": MotionPreference;
  "a11y.strongFocus": boolean;
  "speech.enabled": boolean;
  "speech.scope": SpeechScope;
  "speech.tableDetail": SpeechTableDetail;
  "speech.readOnCellFocus": boolean;
  "speech.readOnEditCommit": boolean;
  "speech.language": SpeechLanguage;

  // User + Org + Screen scope (persisted screen/filter selections)
  "exams.selectedPeriodId": string;
  "grades.selectedSectionId": string;
  "grades.selectedPeriodId": string;
  "grades.selectedSubjectId": string;
  "grades.selectedStudentId": string;
  "results.viewMode": "period" | "annual";
  "results.selectedPeriodId": string;
  "results.selectedYearId": string;
  "results.selectedSectionId": string;
  "assignments.selectedYearId": string;
  "assignments.selectedPeriodId": string;
  "assignments.selectedSectionId": string;
  "calendar.selectedYearId": string;
  "calendar.viewMode": "timeline" | "cards";
  "students.sectionId": string;
  "students.studyMode":
    | "regular"
    | "part_time"
    | "distance_learning"
    | "homeschooled"
    | "auditor"
    | "visiting"
    | "exchange"
    | "special_needs";
  "exams.sessionType":
    | "final"
    | "midterm"
    | "quiz"
    | "practical"
    | "re_sit"
    | "supplementary"
    | "oral"
    | "placement"
    | "certification";
  "exams.ai.preferredPeriod": "both" | "morning" | "afternoon";
  "exams.ai.maxExamsPerDay": 1 | 2;
  "exams.ai.defaultDurationMinutes": number;
  "exams.ai.separateDivisions": boolean;
  "exams.ai.separateGenders": boolean;
  "exams.ai.balanceHalls": boolean;
  "employees.employeeType": "teacher" | "admin" | "staff" | "other";
  "employees.employmentType":
    | "full_time"
    | "part_time"
    | "contract"
    | "hourly"
    | "volunteer";
  "employees.workShift": "morning" | "evening" | "flexible";
  "users.personaType": "employee" | "student" | "guardian" | "custom";
  "schedule.timeSlotStart": string;
  "schedule.timeSlotEnd": string;
  "ai.provider": string;
  "ai.model": string;
  "print.preferences": Record<string, unknown>;
  "print.selectedTemplates": Record<string, string>;
  "print.activeTab": "layout" | "preview";
  "metrics.chartLayout": unknown[];
}

export type PreferenceKey = keyof PreferenceValueMap;

export interface PreferenceDefinition<K extends PreferenceKey = PreferenceKey> {
  key: K;
  scope: PreferenceScope;
  domain: string;
  storageKeyName: string;
  screenId?: string;
  schemaVersion: number;
  defaultValue: PreferenceValueMap[K];
  validate: (value: unknown) => value is PreferenceValueMap[K];
}

const isString = (v: unknown): v is string => typeof v === "string";
const isBoolean = (v: unknown): v is boolean => typeof v === "boolean";
const isFiniteNumber = (min: number, max: number) => {
  return (v: unknown): v is number =>
    typeof v === "number" && Number.isFinite(v) && v >= min && v <= max;
};

export const PREFERENCE_DEFINITIONS: {
  [K in PreferenceKey]: PreferenceDefinition<K>;
} = {
  "device.theme": {
    key: "device.theme",
    scope: "device",
    domain: "appearance",
    storageKeyName: "theme",
    schemaVersion: 1,
    defaultValue: "system",
    validate: (v): v is ThemeMode =>
      v === "light" || v === "dark" || v === "system",
  },
  "device.themePack": {
    key: "device.themePack",
    scope: "device",
    domain: "appearance",
    storageKeyName: "theme_pack",
    schemaVersion: 1,
    defaultValue: "orbis-modern",
    validate: (v): v is ThemePackId =>
      v === "orbis-modern" ||
      v === "midnight-slate" ||
      v === "emerald-academy" ||
      v === "warm-sand" ||
      v === "github-primer" ||
      v === "tokyo-night" ||
      v === "catppuccin" ||
      v === "graphite-mono",
  },
  "device.toastPosition": {
    key: "device.toastPosition",
    scope: "device",
    domain: "appearance",
    storageKeyName: "toast_position",
    schemaVersion: 1,
    defaultValue: "top-center",
    validate: (v): v is ToastPosition =>
      v === "top-left" ||
      v === "top-center" ||
      v === "top-right" ||
      v === "bottom-left" ||
      v === "bottom-center" ||
      v === "bottom-right",
  },
  "device.speech.voiceURI": {
    key: "device.speech.voiceURI",
    scope: "device",
    domain: "speech",
    storageKeyName: "voice_uri",
    schemaVersion: 1,
    defaultValue: "",
    validate: isString,
  },
  "device.speech.rate": {
    key: "device.speech.rate",
    scope: "device",
    domain: "speech",
    storageKeyName: "rate",
    schemaVersion: 1,
    defaultValue: 1,
    validate: isFiniteNumber(0.5, 2.0),
  },
  "device.speech.pitch": {
    key: "device.speech.pitch",
    scope: "device",
    domain: "speech",
    storageKeyName: "pitch",
    schemaVersion: 1,
    defaultValue: 1,
    validate: isFiniteNumber(0.5, 2.0),
  },
  "device.sound.enabled": {
    key: "device.sound.enabled",
    scope: "device",
    domain: "sound",
    storageKeyName: "enabled",
    schemaVersion: 1,
    defaultValue: true,
    validate: isBoolean,
  },
  "device.sound.volume": {
    key: "device.sound.volume",
    scope: "device",
    domain: "sound",
    storageKeyName: "volume",
    schemaVersion: 1,
    defaultValue: 0.5,
    validate: isFiniteNumber(0, 1),
  },
  "device.sound.toasts": {
    key: "device.sound.toasts",
    scope: "device",
    domain: "sound",
    storageKeyName: "toasts",
    schemaVersion: 1,
    defaultValue: true,
    validate: isBoolean,
  },
  "device.sound.tasks": {
    key: "device.sound.tasks",
    scope: "device",
    domain: "sound",
    storageKeyName: "tasks",
    schemaVersion: 1,
    defaultValue: true,
    validate: isBoolean,
  },
  "device.sound.notifications": {
    key: "device.sound.notifications",
    scope: "device",
    domain: "sound",
    storageKeyName: "notifications",
    schemaVersion: 1,
    defaultValue: true,
    validate: isBoolean,
  },
  "device.sound.updates": {
    key: "device.sound.updates",
    scope: "device",
    domain: "sound",
    storageKeyName: "updates",
    schemaVersion: 1,
    defaultValue: true,
    validate: isBoolean,
  },
  "a11y.fontSize": {
    key: "a11y.fontSize",
    scope: "user",
    domain: "a11y",
    storageKeyName: "font_size",
    schemaVersion: 1,
    defaultValue: "default",
    validate: (v): v is FontSize =>
      v === "default" || v === "comfortable" || v === "large" || v === "larger",
  },
  "a11y.fontWeight": {
    key: "a11y.fontWeight",
    scope: "user",
    domain: "a11y",
    storageKeyName: "font_weight",
    schemaVersion: 1,
    defaultValue: "default",
    validate: (v): v is FontWeight =>
      v === "default" || v === "medium" || v === "bold",
  },
  "a11y.contrast": {
    key: "a11y.contrast",
    scope: "user",
    domain: "a11y",
    storageKeyName: "contrast",
    schemaVersion: 1,
    defaultValue: "normal",
    validate: (v): v is ContrastPreference =>
      v === "normal" || v === "enhanced" || v === "high",
  },
  "a11y.motion": {
    key: "a11y.motion",
    scope: "user",
    domain: "a11y",
    storageKeyName: "motion",
    schemaVersion: 1,
    defaultValue: "system",
    validate: (v): v is MotionPreference =>
      v === "system" || v === "reduce" || v === "full",
  },
  "a11y.strongFocus": {
    key: "a11y.strongFocus",
    scope: "user",
    domain: "a11y",
    storageKeyName: "strong_focus",
    schemaVersion: 1,
    defaultValue: false,
    validate: isBoolean,
  },
  "speech.enabled": {
    key: "speech.enabled",
    scope: "user",
    domain: "speech",
    storageKeyName: "enabled",
    schemaVersion: 1,
    defaultValue: false,
    validate: isBoolean,
  },
  "speech.scope": {
    key: "speech.scope",
    scope: "user",
    domain: "speech",
    storageKeyName: "scope",
    schemaVersion: 1,
    defaultValue: "tables_only",
    validate: (v): v is SpeechScope =>
      v === "off" || v === "tables_only" || v === "inputs_only" || v === "all",
  },
  "speech.tableDetail": {
    key: "speech.tableDetail",
    scope: "user",
    domain: "speech",
    storageKeyName: "table_detail",
    schemaVersion: 1,
    defaultValue: "value_only",
    validate: (v): v is SpeechTableDetail =>
      v === "value_only" || v === "cell_and_value",
  },
  "speech.readOnCellFocus": {
    key: "speech.readOnCellFocus",
    scope: "user",
    domain: "speech",
    storageKeyName: "read_on_cell_focus",
    schemaVersion: 1,
    defaultValue: false,
    validate: isBoolean,
  },
  "speech.readOnEditCommit": {
    key: "speech.readOnEditCommit",
    scope: "user",
    domain: "speech",
    storageKeyName: "read_on_edit_commit",
    schemaVersion: 1,
    defaultValue: true,
    validate: isBoolean,
  },
  "speech.language": {
    key: "speech.language",
    scope: "user",
    domain: "speech",
    storageKeyName: "language",
    schemaVersion: 1,
    defaultValue: "auto",
    validate: (v): v is SpeechLanguage =>
      v === "auto" || v === "ar" || v === "en",
  },
  "exams.selectedPeriodId": {
    key: "exams.selectedPeriodId",
    scope: "user_org_screen",
    domain: "selection",
    screenId: "exams",
    storageKeyName: "selected_period_id",
    schemaVersion: 1,
    defaultValue: "",
    validate: isString,
  },
  "grades.selectedSectionId": {
    key: "grades.selectedSectionId",
    scope: "user_org_screen",
    domain: "selection",
    screenId: "grades",
    storageKeyName: "selected_section_id",
    schemaVersion: 1,
    defaultValue: "",
    validate: isString,
  },
  "grades.selectedPeriodId": {
    key: "grades.selectedPeriodId",
    scope: "user_org_screen",
    domain: "selection",
    screenId: "grades",
    storageKeyName: "selected_period_id",
    schemaVersion: 1,
    defaultValue: "",
    validate: isString,
  },
  "grades.selectedSubjectId": {
    key: "grades.selectedSubjectId",
    scope: "user_org_screen",
    domain: "selection",
    screenId: "grades",
    storageKeyName: "selected_subject_id",
    schemaVersion: 1,
    defaultValue: "all",
    validate: isString,
  },
  "grades.selectedStudentId": {
    key: "grades.selectedStudentId",
    scope: "user_org_screen",
    domain: "selection",
    screenId: "grades",
    storageKeyName: "selected_student_id",
    schemaVersion: 1,
    defaultValue: "all",
    validate: isString,
  },
  "results.viewMode": {
    key: "results.viewMode",
    scope: "user_org_screen",
    domain: "selection",
    screenId: "results",
    storageKeyName: "view_mode",
    schemaVersion: 1,
    defaultValue: "period",
    validate: (v): v is "period" | "annual" => v === "period" || v === "annual",
  },
  "results.selectedPeriodId": {
    key: "results.selectedPeriodId",
    scope: "user_org_screen",
    domain: "selection",
    screenId: "results",
    storageKeyName: "selected_period_id",
    schemaVersion: 1,
    defaultValue: "",
    validate: isString,
  },
  "results.selectedYearId": {
    key: "results.selectedYearId",
    scope: "user_org_screen",
    domain: "selection",
    screenId: "results",
    storageKeyName: "selected_year_id",
    schemaVersion: 1,
    defaultValue: "",
    validate: isString,
  },
  "results.selectedSectionId": {
    key: "results.selectedSectionId",
    scope: "user_org_screen",
    domain: "selection",
    screenId: "results",
    storageKeyName: "selected_section_id",
    schemaVersion: 1,
    defaultValue: "",
    validate: isString,
  },
  "assignments.selectedYearId": {
    key: "assignments.selectedYearId",
    scope: "user_org_screen",
    domain: "selection",
    screenId: "assignments",
    storageKeyName: "selected_year_id",
    schemaVersion: 1,
    defaultValue: "",
    validate: isString,
  },
  "assignments.selectedPeriodId": {
    key: "assignments.selectedPeriodId",
    scope: "user_org_screen",
    domain: "selection",
    screenId: "assignments",
    storageKeyName: "selected_period_id",
    schemaVersion: 1,
    defaultValue: "",
    validate: isString,
  },
  "assignments.selectedSectionId": {
    key: "assignments.selectedSectionId",
    scope: "user_org_screen",
    domain: "selection",
    screenId: "assignments",
    storageKeyName: "selected_section_id",
    schemaVersion: 1,
    defaultValue: "all",
    validate: isString,
  },
  "calendar.selectedYearId": {
    key: "calendar.selectedYearId",
    scope: "user_org_screen",
    domain: "selection",
    screenId: "calendar",
    storageKeyName: "selected_year_id",
    schemaVersion: 1,
    defaultValue: "",
    validate: isString,
  },
  "calendar.viewMode": {
    key: "calendar.viewMode",
    scope: "user_org_screen",
    domain: "selection",
    screenId: "calendar",
    storageKeyName: "view_mode",
    schemaVersion: 1,
    defaultValue: "timeline",
    validate: (v): v is "timeline" | "cards" =>
      v === "timeline" || v === "cards",
  },
  "students.sectionId": {
    key: "students.sectionId",
    scope: "user_org_screen",
    domain: "selection",
    screenId: "students",
    storageKeyName: "section_id",
    schemaVersion: 1,
    defaultValue: "",
    validate: isString,
  },
  "students.studyMode": {
    key: "students.studyMode",
    scope: "user_org",
    domain: "students",
    storageKeyName: "study_mode",
    schemaVersion: 1,
    defaultValue: "regular",
    validate: (v): v is PreferenceValueMap["students.studyMode"] =>
      v === "regular" ||
      v === "part_time" ||
      v === "distance_learning" ||
      v === "homeschooled" ||
      v === "auditor" ||
      v === "visiting" ||
      v === "exchange" ||
      v === "special_needs",
  },
  "exams.sessionType": {
    key: "exams.sessionType",
    scope: "user_org",
    domain: "exams",
    storageKeyName: "session_type",
    schemaVersion: 1,
    defaultValue: "final",
    validate: (v): v is PreferenceValueMap["exams.sessionType"] =>
      typeof v === "string" &&
      [
        "final",
        "midterm",
        "quiz",
        "practical",
        "re_sit",
        "supplementary",
        "oral",
        "placement",
        "certification",
      ].includes(v),
  },
  "exams.ai.preferredPeriod": {
    key: "exams.ai.preferredPeriod",
    scope: "user_org",
    domain: "exams",
    storageKeyName: "ai_preferred_period",
    schemaVersion: 1,
    defaultValue: "both",
    validate: (v): v is PreferenceValueMap["exams.ai.preferredPeriod"] =>
      v === "both" || v === "morning" || v === "afternoon",
  },
  "exams.ai.maxExamsPerDay": {
    key: "exams.ai.maxExamsPerDay",
    scope: "user_org",
    domain: "exams",
    storageKeyName: "ai_max_exams_per_day",
    schemaVersion: 1,
    defaultValue: 1,
    validate: (v): v is 1 | 2 => v === 1 || v === 2,
  },
  "exams.ai.defaultDurationMinutes": {
    key: "exams.ai.defaultDurationMinutes",
    scope: "user_org",
    domain: "exams",
    storageKeyName: "ai_default_duration_minutes",
    schemaVersion: 1,
    defaultValue: 120,
    validate: isFiniteNumber(15, 480),
  },
  "exams.ai.separateDivisions": {
    key: "exams.ai.separateDivisions",
    scope: "user_org",
    domain: "exams",
    storageKeyName: "ai_separate_divisions",
    schemaVersion: 1,
    defaultValue: false,
    validate: isBoolean,
  },
  "exams.ai.separateGenders": {
    key: "exams.ai.separateGenders",
    scope: "user_org",
    domain: "exams",
    storageKeyName: "ai_separate_genders",
    schemaVersion: 1,
    defaultValue: false,
    validate: isBoolean,
  },
  "exams.ai.balanceHalls": {
    key: "exams.ai.balanceHalls",
    scope: "user_org",
    domain: "exams",
    storageKeyName: "ai_balance_halls",
    schemaVersion: 1,
    defaultValue: true,
    validate: isBoolean,
  },
  "employees.employeeType": {
    key: "employees.employeeType",
    scope: "user_org",
    domain: "employees",
    storageKeyName: "employee_type",
    schemaVersion: 1,
    defaultValue: "teacher",
    validate: (v): v is PreferenceValueMap["employees.employeeType"] =>
      v === "teacher" || v === "admin" || v === "staff" || v === "other",
  },
  "employees.employmentType": {
    key: "employees.employmentType",
    scope: "user_org",
    domain: "employees",
    storageKeyName: "employment_type",
    schemaVersion: 1,
    defaultValue: "full_time",
    validate: (v): v is PreferenceValueMap["employees.employmentType"] =>
      v === "full_time" ||
      v === "part_time" ||
      v === "contract" ||
      v === "hourly" ||
      v === "volunteer",
  },
  "employees.workShift": {
    key: "employees.workShift",
    scope: "user_org",
    domain: "employees",
    storageKeyName: "work_shift",
    schemaVersion: 1,
    defaultValue: "morning",
    validate: (v): v is PreferenceValueMap["employees.workShift"] =>
      v === "morning" || v === "evening" || v === "flexible",
  },
  "users.personaType": {
    key: "users.personaType",
    scope: "user_org",
    domain: "users",
    storageKeyName: "persona_type",
    schemaVersion: 1,
    defaultValue: "employee",
    validate: (v): v is PreferenceValueMap["users.personaType"] =>
      v === "employee" || v === "student" || v === "guardian" || v === "custom",
  },
  "schedule.timeSlotStart": {
    key: "schedule.timeSlotStart",
    scope: "user_org",
    domain: "schedule",
    storageKeyName: "time_slot_start",
    schemaVersion: 1,
    defaultValue: "08:00",
    validate: (v): v is string =>
      typeof v === "string" && /^([01]\d|2[0-3]):[0-5]\d$/.test(v),
  },
  "schedule.timeSlotEnd": {
    key: "schedule.timeSlotEnd",
    scope: "user_org",
    domain: "schedule",
    storageKeyName: "time_slot_end",
    schemaVersion: 1,
    defaultValue: "08:45",
    validate: (v): v is string =>
      typeof v === "string" && /^([01]\d|2[0-3]):[0-5]\d$/.test(v),
  },
  "ai.provider": {
    key: "ai.provider",
    scope: "user_org",
    domain: "ai",
    storageKeyName: "provider",
    schemaVersion: 1,
    defaultValue: "",
    validate: isString,
  },
  "ai.model": {
    key: "ai.model",
    scope: "user_org",
    domain: "ai",
    storageKeyName: "model",
    schemaVersion: 1,
    defaultValue: "",
    validate: isString,
  },
  "print.preferences": {
    key: "print.preferences",
    scope: "user_org",
    domain: "print",
    storageKeyName: "preferences",
    schemaVersion: 1,
    defaultValue: {},
    validate: (v): v is Record<string, unknown> =>
      typeof v === "object" && v !== null && !Array.isArray(v),
  },
  "print.selectedTemplates": {
    key: "print.selectedTemplates",
    scope: "user_org",
    domain: "print",
    storageKeyName: "selected_templates",
    schemaVersion: 1,
    defaultValue: {},
    validate: (v): v is Record<string, string> =>
      typeof v === "object" &&
      v !== null &&
      !Array.isArray(v) &&
      Object.values(v).every((item) => typeof item === "string"),
  },
  "print.activeTab": {
    key: "print.activeTab",
    scope: "user_org",
    domain: "print",
    storageKeyName: "active_tab",
    schemaVersion: 1,
    defaultValue: "layout",
    validate: (v): v is "layout" | "preview" =>
      v === "layout" || v === "preview",
  },
  "metrics.chartLayout": {
    key: "metrics.chartLayout",
    scope: "user_org",
    domain: "metrics",
    storageKeyName: "chart_layout",
    schemaVersion: 1,
    defaultValue: [],
    validate: (v): v is unknown[] => Array.isArray(v),
  },
};
