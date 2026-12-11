import type {
  ActiveJobDto,
  BulkFeeCounts,
  BulkRegisterJobDto,
  BulkRegisterEmployeeJobDto,
  BulkTransferStudentCommandResultDto,
} from "$lib/api/types";
import type {
  BulkCommitResult,
  BulkProfileId,
  ChunkProgress,
} from "$lib/features/bulk-entry/types";
import { api, queryClient, queryKeys } from "$lib/api";
import { realtimeSync } from "$lib/api/realtime-sync";
import { soundEngine } from "$lib/core/sound/sound-engine.svelte";
import * as m from "$lib/paraglide/messages";
import { authStore } from "./auth.svelte";
import { orgContext } from "./org-context.svelte";

export type OperationStatus =
  | "running"
  | "completed"
  | "failed"
  | "interrupted";

export type AppOperation = {
  id: string;
  sessionId?: string;
  kind: "bulk-import" | "student-transfer" | "background-job";
  jobId?: string;
  jobType?: string;
  orgId?: string;
  feeCounts?: BulkFeeCounts;
  error?: string | null;
  jobProfile?: BulkProfileId;
  title: string;
  status: OperationStatus;
  processed: number;
  total: number;
  progressPercent?: number;
  committed: number;
  failed: number;
  updatedAt: number;
};

const STORAGE_KEY = "orbis:active-operations";
const DISMISSED_JOBS_KEY = "orbis:dismissed-jobs";
const TAB_SESSION_KEY = "orbis:tab-session-id";
const STALE_RUNNING_MS = 5 * 60 * 1000;

function readDismissedJobs(): Set<string> {
  if (typeof window === "undefined") return new Set();
  try {
    const parsed = JSON.parse(
      window.localStorage.getItem(DISMISSED_JOBS_KEY) ?? "[]",
    ) as string[];
    return new Set(Array.isArray(parsed) ? parsed : []);
  } catch {
    return new Set();
  }
}

function getTabSessionId(): string {
  if (typeof window === "undefined") return "server";
  try {
    let id = window.sessionStorage.getItem(TAB_SESSION_KEY);
    if (!id) {
      id = crypto.randomUUID();
      window.sessionStorage.setItem(TAB_SESSION_KEY, id);
    }
    return id;
  } catch {
    return "default";
  }
}

function readOperations(markOwnRunningInterrupted = true): AppOperation[] {
  if (typeof window === "undefined") return [];
  const currentSessionId = getTabSessionId();
  const now = Date.now();
  try {
    const parsed = JSON.parse(
      window.localStorage.getItem(STORAGE_KEY) ?? "[]",
    ) as AppOperation[];
    return parsed
      .filter(
        (item) =>
          (item.kind === "bulk-import" ||
            item.kind === "student-transfer" ||
            item.kind === "background-job") &&
          item.status !== "completed",
      )
      .map((item) => {
        if (item.status !== "running") return item;
        // Backend-persisted jobs continue running on the server across page refreshes.
        if (item.jobId) return item;
        const isOwnSession =
          !item.sessionId || item.sessionId === currentSessionId;
        const isStale = now - (item.updatedAt ?? 0) > STALE_RUNNING_MS;
        if ((markOwnRunningInterrupted && isOwnSession) || isStale) {
          return { ...item, status: "interrupted" as const };
        }
        return item;
      });
  } catch {
    return [];
  }
}

class OperationStore {
  private readonly sessionId = getTabSessionId();
  private wakeServerSync?: () => void;
  private dismissedJobIds = readDismissedJobs();
  operations = $state<AppOperation[]>(readOperations(true));
  results = $state<Record<string, BulkCommitResult>>({});

  constructor() {
    if (typeof window !== "undefined") {
      window.addEventListener("beforeunload", () => {
        const ownsActive = this.operations.some(
          (item) => item.sessionId === this.sessionId,
        );
        if (ownsActive) {
          this.persist();
        }
      });
      window.addEventListener("storage", (event) => {
        if (event.key === STORAGE_KEY) {
          this.operations = readOperations(false);
        }
      });
    }
  }

  start(
    title: string,
    total: number,
    kind: AppOperation["kind"] = "bulk-import",
  ): AppOperation {
    const operation: AppOperation = {
      id: crypto.randomUUID(),
      sessionId: this.sessionId,
      kind,
      title,
      status: "running",
      processed: 0,
      total,
      committed: 0,
      failed: 0,
      updatedAt: Date.now(),
    };
    this.operations = [operation, ...this.operations].slice(0, 5);
    const retainedIds = new Set(this.operations.map((item) => item.id));
    for (const id of Object.keys(this.results)) {
      if (!retainedIds.has(id)) delete this.results[id];
    }
    this.persist();
    return operation;
  }

  private notifyTaskOutcome(
    prevStatus: OperationStatus | undefined,
    nextStatus: OperationStatus,
    id: string,
  ) {
    if (
      prevStatus !== nextStatus &&
      (nextStatus === "completed" || nextStatus === "failed")
    ) {
      soundEngine.play(nextStatus === "completed" ? "success" : "error", {
        category: "tasks",
        dedupeKey: `task:${id}`,
      });
    }
  }

  finish(id: string, result: BulkCommitResult) {
    const prevStatus = this.operations.find((op) => op.id === id)?.status;
    const nextStatus =
      result.failedCount > 0 ? ("failed" as const) : ("completed" as const);
    this.results[id] = result;
    this.operations = this.operations.map((operation) =>
      operation.id === id
        ? {
            ...operation,
            status: nextStatus,
            processed: result.totalRows,
            total: result.totalRows,
            committed: result.committedCount,
            failed: result.failedCount,
            updatedAt: Date.now(),
          }
        : operation,
    );
    this.persist();
    this.notifyTaskOutcome(prevStatus, nextStatus, id);
  }

  finishTransfer(id: string, result: BulkTransferStudentCommandResultDto) {
    const prevStatus = this.operations.find((op) => op.id === id)?.status;
    const nextStatus =
      result.failed > 0 ? ("failed" as const) : ("completed" as const);
    this.operations = this.operations.map((operation) =>
      operation.id === id
        ? {
            ...operation,
            status: nextStatus,
            processed: result.total,
            total: result.total,
            committed: result.succeeded,
            failed: result.failed,
            updatedAt: Date.now(),
          }
        : operation,
    );
    this.persist();
    this.notifyTaskOutcome(prevStatus, nextStatus, id);
  }

  updateProgress(id: string, progress: ChunkProgress) {
    this.operations = this.operations.map((operation) =>
      operation.id === id
        ? {
            ...operation,
            processed: progress.processedRows,
            total: progress.totalRows,
            committed: progress.committedRows,
            failed: progress.failedRows,
            updatedAt: Date.now(),
          }
        : operation,
    );
    this.persist();
  }

  setJobId(id: string, jobId: string, profile: BulkProfileId = "students") {
    this.operations = this.operations.map((operation) =>
      operation.id === id
        ? { ...operation, jobId, jobProfile: profile }
        : operation,
    );
    this.persist();
  }

  syncJob(id: string, job: BulkRegisterJobDto) {
    this.applyBulkJobUpdate(id, "students", job);
  }

  syncEmployeeJob(id: string, job: BulkRegisterEmployeeJobDto) {
    this.applyBulkJobUpdate(id, "employees", job);
  }

  private applyBulkJobUpdate(
    id: string,
    profileId: "students" | "employees",
    job: BulkRegisterJobDto | BulkRegisterEmployeeJobDto,
  ) {
    const prevStatus = this.operations.find((op) => op.id === id)?.status;
    const nextStatus =
      job.status === "completed"
        ? ("completed" as const)
        : job.status === "failed"
          ? ("failed" as const)
          : ("running" as const);
    const result: BulkCommitResult | undefined = job.result
      ? {
          batchId: job.id,
          profileId,
          totalRows: job.result.total,
          committedCount: job.result.succeeded,
          failedCount: job.result.failed,
          skippedCount: 0,
          licenseRejected: false,
          failedRowNumbers: job.result.items
            .filter((item) => !item.success)
            .map((item) => item.row_index),
          errors: job.result.items
            .filter((item) => !item.success)
            .map((item) => ({
              rowNumber: item.row_index,
              reason: item.error ?? "",
            })),
          warnings: [],
        }
      : undefined;
    this.operations = this.operations.map((operation) =>
      operation.id === id
        ? {
            ...operation,
            status: nextStatus,
            processed: job.processed,
            committed: job.succeeded,
            failed: job.failed,
            updatedAt: Date.now(),
          }
        : operation,
    );
    if (result) this.results[id] = result;
    this.persist();
    this.notifyTaskOutcome(prevStatus, nextStatus, id);
  }

  fail(id: string) {
    const prevStatus = this.operations.find((op) => op.id === id)?.status;
    this.operations = this.operations.map((operation) =>
      operation.id === id
        ? {
            ...operation,
            status: "failed" as const,
            failed: operation.failed + 1,
            updatedAt: Date.now(),
          }
        : operation,
    );
    this.persist();
    this.notifyTaskOutcome(prevStatus, "failed", id);
  }

  trackBulkFee(jobId: string, orgId: string, total: number) {
    if (!this.operations.some((operation) => operation.jobId === jobId)) {
      this.operations = [
        {
          id: jobId,
          jobId,
          jobType: "finance.bulk_fee",
          orgId,
          kind: "background-job",
          title: m.finance_bulk_fee_title(),
          status: "running",
          processed: 0,
          total,
          committed: 0,
          failed: 0,
          updatedAt: Date.now(),
        },
        ...this.operations,
      ];
      this.persist();
    }
    this.wakeServerSync?.();
  }

  syncActiveJobs(
    activeJobs: ActiveJobDto[],
    resolveTitle: (jobType: string) => string,
  ) {
    let changed = false;
    let refreshFees = false;
    const activeIds = new Set(activeJobs.map((j) => j.id));
    const next = this.operations.filter((op) => {
      if (
        op.kind === "background-job" &&
        op.jobId &&
        !activeIds.has(op.jobId)
      ) {
        changed = true;
        return false;
      }
      return true;
    });

    for (const job of activeJobs) {
      if (job.status !== "running" && this.dismissedJobIds.has(job.id)) {
        continue;
      }

      const existingIdx = next.findIndex((op) => op.jobId === job.id);
      const current = next[existingIdx];
      if (
        job.job_type === "finance.bulk_fee" &&
        job.status !== "running" &&
        current?.status !== job.status
      ) {
        refreshFees = true;
      }

      if (existingIdx >= 0) {
        if (
          current.status !== job.status ||
          current.processed !== job.processed ||
          current.total !== job.total ||
          current.progressPercent !== job.progress ||
          current.committed !== job.succeeded ||
          current.failed !== job.failed ||
          current.jobType !== job.job_type ||
          current.error !== job.error
        ) {
          next[existingIdx] = {
            ...current,
            status: job.status,
            jobType: job.job_type,
            orgId: orgContext.orgId,
            feeCounts: job.fee_counts,
            error: job.error,
            processed: job.processed,
            total: job.total,
            progressPercent: job.progress,
            committed: job.succeeded,
            failed: job.failed,
            updatedAt: job.updated_at || Date.now(),
          };
          changed = true;
        }
      } else {
        const isBulkStudents = job.job_type === "bulk_register_students";
        const isBulkEmployees = job.job_type === "bulk_register_employees";
        const kind: AppOperation["kind"] =
          isBulkStudents || isBulkEmployees ? "bulk-import" : "background-job";
        next.unshift({
          id: job.id,
          sessionId: this.sessionId,
          kind,
          jobId: job.id,
          jobType: job.job_type,
          orgId: orgContext.orgId,
          feeCounts: job.fee_counts,
          error: job.error,
          jobProfile: isBulkEmployees
            ? "employees"
            : isBulkStudents
              ? "students"
              : undefined,
          title: resolveTitle(job.job_type),
          status: job.status,
          processed: job.processed,
          total: job.total,
          progressPercent: job.progress,
          committed: job.succeeded,
          failed: job.failed,
          updatedAt: job.updated_at || Date.now(),
        });
        changed = true;
      }
    }

    if (refreshFees)
      void queryClient.invalidateQueries({ queryKey: queryKeys.finance.all });

    if (changed) {
      this.operations = next.slice(0, 10);
      this.persist();
    }
  }

  dismiss(id: string) {
    const target = this.operations.find((operation) => operation.id === id);
    if (target?.jobId) {
      this.dismissedJobIds.add(target.jobId);
      if (typeof window !== "undefined") {
        window.localStorage.setItem(
          DISMISSED_JOBS_KEY,
          JSON.stringify(Array.from(this.dismissedJobIds).slice(-50)),
        );
      }
    }
    this.operations = this.operations.filter(
      (operation) => operation.id !== id,
    );
    delete this.results[id];
    this.persist();
  }

  resultFor(id: string): BulkCommitResult | null {
    return this.results[id] ?? null;
  }

  private resolveJobTitle(jobType: string): string {
    switch (jobType) {
      case "bulk_register_students":
        return m.bulk_entry_profile_students();
      case "bulk_register_employees":
        return m.employees_nav_title();
      case "report.generate":
        return m.common_nav_reports();
      case "grades.import":
      case "grades.secret_import":
        return m.academics_nav_grade_entry();
      case "finance.bulk_fee":
        return m.finance_bulk_fee_title();
      case "student.progression":
        return m.common_promo_title();
      default:
        return jobType;
    }
  }

  private syncFromServer(
    isDisposed: () => boolean,
    onSynced: () => void,
  ): void {
    if (isDisposed()) return;
    if (authStore.isAuthenticated) {
      void api
        .listActiveJobs()
        .then((jobs) => {
          if (!isDisposed()) {
            this.syncActiveJobs(jobs, (jobType) =>
              this.resolveJobTitle(jobType),
            );
            onSynced();
          }
        })
        .catch(() => {
          // Non-fatal background sync error
        });
    }

    for (const operation of this.operations) {
      if (
        operation.kind !== "bulk-import" ||
        !operation.jobId ||
        operation.status === "completed" ||
        operation.status === "failed"
      ) {
        continue;
      }
      const jobRequest =
        operation.jobProfile === "employees"
          ? api.getBulkRegisterEmployeeJob(operation.jobId)
          : api.getBulkRegisterJob(operation.jobId);
      void jobRequest
        .then((job) => {
          if (!job || isDisposed()) return;
          if (operation.jobProfile === "employees") {
            this.syncEmployeeJob(
              operation.id,
              job as BulkRegisterEmployeeJobDto,
            );
          } else {
            this.syncJob(operation.id, job as BulkRegisterJobDto);
          }
        })
        .catch((error) => {
          console.error("Failed to sync bulk import job", error);
        });
    }
  }

  startRealtimeSync(): () => void {
    if (typeof window === "undefined") return () => {};
    let disposed = false;
    let activeRefreshTimer: number | null = null;
    const isDisposed = () => disposed;

    const scheduleActiveRefresh = () => {
      if (disposed) return;
      if (activeRefreshTimer !== null) {
        window.clearTimeout(activeRefreshTimer);
        activeRefreshTimer = null;
      }
      const hasActiveOps = this.operations.some(
        (op) => op.status !== "completed" && op.status !== "failed",
      );
      if (!hasActiveOps) return;

      activeRefreshTimer = window.setTimeout(() => {
        if (disposed) return;
        if (!document.hidden) {
          this.syncFromServer(isDisposed, scheduleActiveRefresh);
        }
        scheduleActiveRefresh();
      }, 2000);
    };

    const syncNow = () => {
      if (disposed || document.hidden) return;
      this.syncFromServer(isDisposed, scheduleActiveRefresh);
      scheduleActiveRefresh();
    };

    this.wakeServerSync = syncNow;
    const unsubRealtime = realtimeSync.subscribe("jobs", syncNow);
    const handleVisibility = () => {
      if (!disposed && !document.hidden) {
        syncNow();
      }
    };
    document.addEventListener("visibilitychange", handleVisibility);

    this.syncFromServer(isDisposed, scheduleActiveRefresh);
    scheduleActiveRefresh();

    return () => {
      disposed = true;
      if (this.wakeServerSync === syncNow) this.wakeServerSync = undefined;
      unsubRealtime();
      document.removeEventListener("visibilitychange", handleVisibility);
      if (activeRefreshTimer !== null) {
        window.clearTimeout(activeRefreshTimer);
      }
    };
  }

  private persist() {
    if (typeof window === "undefined") return;
    window.localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify(
        this.operations.filter((operation) => operation.status !== "completed"),
      ),
    );
  }
}

export const operationStore = new OperationStore();
