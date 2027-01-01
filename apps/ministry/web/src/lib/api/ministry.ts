import type {
  AnalyticsOverview,
  AuditLogEntry,
  AuthResponse,
  AuthStatus,
  Batch,
  BatchDetails,
  GradeRow,
  LicenseStatus,
  MinistryRole,
  MinistryUser,
  OfficeEntry,
  OfficeSettings,
  RegisteredOffice,
  School,
} from "#lib/types";

const TOKEN_KEY = "orbis:ministry-token";
const API_URL_KEY = "orbis:ministry-api-url";
const CONN_MODE_KEY = "orbis:ministry-conn-mode";

export type ConnectionMode = "local" | "remote";

export function getConnectionMode(): ConnectionMode {
  if (typeof window === "undefined") return "local";
  return window.localStorage.getItem(CONN_MODE_KEY) === "remote"
    ? "remote"
    : "local";
}

export function setConnectionMode(mode: ConnectionMode) {
  if (typeof window !== "undefined") {
    window.localStorage.setItem(CONN_MODE_KEY, mode);
  }
}

export function getApiBaseUrl(): string {
  if (typeof window === "undefined") return "http://127.0.0.1:3100";
  if (getConnectionMode() === "local") return "http://127.0.0.1:3100";
  return (
    window.localStorage.getItem(API_URL_KEY)?.trim() || "http://127.0.0.1:3100"
  );
}

export function setApiBaseUrl(url: string) {
  if (typeof window !== "undefined") {
    window.localStorage.setItem(API_URL_KEY, url.trim().replace(/\/+$/, ""));
  }
}

export function getAuthToken(): string | null {
  if (typeof window === "undefined") return null;
  return window.localStorage.getItem(TOKEN_KEY);
}

export function setAuthToken(token: string | null) {
  if (typeof window === "undefined") return;
  if (token) {
    window.localStorage.setItem(TOKEN_KEY, token);
  } else {
    window.localStorage.removeItem(TOKEN_KEY);
  }
}

async function request<T>(path: string, init: RequestInit = {}): Promise<T> {
  const token = getAuthToken();
  const headers = new Headers(init.headers);
  if (!headers.has("Content-Type") && init.body) {
    headers.set("Content-Type", "application/json");
  }
  if (token) {
    headers.set("Authorization", `Bearer ${token}`);
  }

  const res = await fetch(`${getApiBaseUrl()}${path}`, {
    ...init,
    headers,
  });

  if (!res.ok) {
    const body = await res.json().catch(() => ({}));
    throw new Error(body?.error || `HTTP ${res.status}`);
  }
  return (await res.json()) as T;
}

export const ministryApi = {
  getAuthStatus: () => request<AuthStatus>("/api/v1/auth/status"),
  bootstrap: (payload: {
    username: string;
    password: string;
    full_name_ar: string;
    full_name_en: string;
  }) =>
    request<AuthResponse>("/api/v1/auth/bootstrap", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  login: (username: string, password: string) =>
    request<AuthResponse>("/api/v1/auth/login", {
      method: "POST",
      body: JSON.stringify({ username, password }),
    }),
  me: () => request<MinistryUser>("/api/v1/auth/me"),

  listOfficeCatalog: () => request<OfficeEntry[]>("/api/v1/office/catalog"),
  getOfficeSettings: () => request<OfficeSettings>("/api/v1/office/settings"),
  saveOfficeSettings: (settings: OfficeSettings) =>
    request<{ ok: boolean }>("/api/v1/office/settings", {
      method: "PUT",
      body: JSON.stringify(settings),
    }),

  listSchools: () => request<School[]>("/api/v1/schools"),
  registerSchool: (school_code: string, name_ar: string, name?: string) =>
    request<School>("/api/v1/schools", {
      method: "POST",
      body: JSON.stringify({ school_code, name_ar, name }),
    }),
  updateSchool: (
    schoolId: string,
    payload: { name_ar: string; name?: string; status?: string },
  ) =>
    request<{ ok: boolean }>(
      `/api/v1/schools/${encodeURIComponent(schoolId)}`,
      {
        method: "PATCH",
        body: JSON.stringify(payload),
      },
    ),
  rotateSchoolSecret: (schoolId: string) =>
    request<{ sync_secret: string }>(
      `/api/v1/schools/${encodeURIComponent(schoolId)}/rotate-secret`,
      { method: "POST" },
    ),

  listBatches: () => request<Batch[]>("/api/v1/batches"),
  getBatchDetails: (batchId: string) =>
    request<BatchDetails>(`/api/v1/batches/${encodeURIComponent(batchId)}`),
  reviewBatch: (batchId: string, status: string, notes: string) =>
    request<{ ok: boolean }>(
      `/api/v1/batches/${encodeURIComponent(batchId)}/review`,
      {
        method: "POST",
        body: JSON.stringify({ status, notes: notes || null }),
      },
    ),

  async pickAndImportOfflineBundle(): Promise<Batch | null> {
    if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
      const [{ open }, { readFile }] = await Promise.all([
        import("@tauri-apps/plugin-dialog"),
        import("@tauri-apps/plugin-fs"),
      ]);
      const selected = await open({
        multiple: false,
        filters: [{ name: "Orbis Sync", extensions: ["orbis-sync", "zip"] }],
      });
      if (!selected || typeof selected !== "string") return null;
      const bytes = await readFile(selected);
      const bin = Array.from(bytes, (b) => String.fromCharCode(b)).join("");
      return request<Batch>("/api/v1/batches/import", {
        method: "POST",
        body: JSON.stringify({ zip_base64: btoa(bin) }),
      });
    }

    return new Promise((resolve, reject) => {
      const input = document.createElement("input");
      input.type = "file";
      input.accept = ".orbis-sync,.zip";
      input.onchange = async () => {
        const file = input.files?.[0];
        if (!file) return resolve(null);
        try {
          const buf = new Uint8Array(await file.arrayBuffer());
          const bin = Array.from(buf, (b) => String.fromCharCode(b)).join("");
          const batch = await request<Batch>("/api/v1/batches/import", {
            method: "POST",
            body: JSON.stringify({ zip_base64: btoa(bin) }),
          });
          resolve(batch);
        } catch (err) {
          reject(err);
        }
      };
      input.click();
    });
  },

  searchGrades: (query: string) =>
    request<GradeRow[]>(`/api/v1/grades/search?q=${encodeURIComponent(query)}`),

  listUsers: () => request<MinistryUser[]>("/api/v1/users"),
  createUser: (payload: {
    username: string;
    password: string;
    full_name_ar: string;
    full_name_en: string;
    role: MinistryRole;
  }) =>
    request<MinistryUser>("/api/v1/users", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  updateUser: (
    id: string,
    role: MinistryRole,
    is_active: boolean,
    full_name_ar?: string,
    full_name_en?: string,
  ) =>
    request<{ ok: boolean }>(`/api/v1/users/${encodeURIComponent(id)}`, {
      method: "PATCH",
      body: JSON.stringify({ role, is_active, full_name_ar, full_name_en }),
    }),

  listAuditLogs: () => request<AuditLogEntry[]>("/api/v1/audit"),
  getLicense: () => request<LicenseStatus>("/api/v1/license"),
  activateLicense: (license_key: string) =>
    request<LicenseStatus>("/api/v1/license/activate", {
      method: "POST",
      body: JSON.stringify({ license_key }),
    }),

  testHealth: async (baseUrl: string) => {
    const clean = baseUrl.trim().replace(/\/+$/, "");
    const res = await fetch(`${clean}/health`);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    return (await res.json()) as { status: string; service: string };
  },

  exportBackup: () => request<Record<string, unknown>>("/api/v1/system/backup"),
  restoreBackup: (snapshot: Record<string, unknown>) =>
    request<{ ok: boolean }>("/api/v1/system/restore", {
      method: "POST",
      body: JSON.stringify(snapshot),
    }),

  getAnalyticsOverview: (filters?: {
    school_code?: string;
    office_code?: string;
    period_name?: string;
    grade_level?: string;
    subject_name?: string;
  }) => {
    const params = new URLSearchParams();
    if (filters?.school_code) params.set("school_code", filters.school_code);
    if (filters?.office_code) params.set("office_code", filters.office_code);
    if (filters?.period_name) params.set("period_name", filters.period_name);
    if (filters?.grade_level) params.set("grade_level", filters.grade_level);
    if (filters?.subject_name) params.set("subject_name", filters.subject_name);
    const qs = params.toString();
    return request<AnalyticsOverview>(
      `/api/v1/analytics/overview${qs ? `?${qs}` : ""}`,
    );
  },

  listOffices: () => request<RegisteredOffice[]>("/api/v1/offices"),
  registerOffice: (payload: {
    office_code: string;
    name_ar: string;
    name?: string;
  }) =>
    request<RegisteredOffice>("/api/v1/offices", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  rotateOfficeSecret: (id: string) =>
    request<{ sync_secret: string }>(
      `/api/v1/offices/${encodeURIComponent(id)}/rotate-secret`,
      { method: "POST" },
    ),

  forwardUpstream: (batchId: string) =>
    request<{ ok: boolean; status: string; error?: string }>(
      `/api/v1/batches/${encodeURIComponent(batchId)}/forward-upstream`,
      { method: "POST" },
    ),

  exportUpstreamBundle: (batchId: string) =>
    request<{ filename: string; zip_base64: string }>(
      `/api/v1/batches/${encodeURIComponent(batchId)}/export-upstream`,
    ),
};
