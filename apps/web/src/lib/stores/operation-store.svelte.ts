import type {
  ActiveJobDto,
  BulkRegisterJobDto,
  BulkRegisterEmployeeJobDto,
  BulkTransferStudentCommandResultDto,
} from "$lib/api/types";
import type {
  BulkCommitResult,
  BulkProfileId,
  ChunkProgress,
} from "$lib/features/bulk-entry/types";
import { soundEngine } from "$lib/core/sound/sound-engine.svelte";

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
    const result: BulkCommitResult | undefined = job.result
      ? {
          batchId: job.id,
          profileId: "students",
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
    const prevStatus = this.operations.find((op) => op.id === id)?.status;
    const nextStatus =
      job.status === "completed"
        ? ("completed" as const)
        : job.status === "failed"
          ? ("failed" as const)
          : ("running" as const);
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

  syncEmployeeJob(id: string, job: BulkRegisterEmployeeJobDto) {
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
          profileId: "employees",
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

  syncActiveJobs(
    activeJobs: ActiveJobDto[],
    resolveTitle: (jobType: string) => string,
  ) {
    let changed = false;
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

      if (existingIdx >= 0) {
        const current = next[existingIdx];
        if (
          current.status !== job.status ||
          current.processed !== job.processed ||
          current.total !== job.total ||
          current.progressPercent !== job.progress ||
          current.committed !== job.succeeded ||
          current.failed !== job.failed
        ) {
          next[existingIdx] = {
            ...current,
            status: job.status,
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
