import {
  createQuery,
  createMutation,
  useQueryClient,
} from "@tanstack/svelte-query";
import { api, queryKeys } from "#lib/api";
import type {
  CreateExamSessionRequest,
  UpdateExamSessionRequest,
  ScheduleExamRequest,
  ScheduleExamsBulkRequest,
  GenerateSeatingRequest,
  GenerateSecretsRequest,
  CreateCommitteeRequest,
  DistributeCommitteesRequest,
  RecordExamAttendanceRequest,
  RecordCustodyLogRequest,
  ApproveGradesRequest,
  AssignProctorRequest,
  SecretGradeBatchRequest,
  ExamProblem,
  ExamSolveStatusDto,
} from "#lib/api/types";

/** Get all exam sessions for a period (or all org sessions if periodId is omitted). */
export function createExamSessionsQuery(periodId: () => string | undefined) {
  return createQuery(() => ({
    queryKey: queryKeys.exam.sessions(periodId() ?? "all"),
    queryFn: () => api.listExamSessions(periodId()),
    staleTime: 5 * 60 * 1000,
  }));
}

/** Get a single exam session. */
export function createExamSessionQuery(sessionId: string | (() => string)) {
  const getSessionId =
    typeof sessionId === "function" ? sessionId : () => sessionId;
  return createQuery(() => ({
    queryKey: queryKeys.exam.session(getSessionId()),
    queryFn: () => api.getExamSession(getSessionId()),
    enabled: !!getSessionId(),
    staleTime: 5 * 60 * 1000,
  }));
}

/** Get exam schedules for a session. */
export function createExamSubjectsQuery(sessionId: string | (() => string)) {
  const getSessionId =
    typeof sessionId === "function" ? sessionId : () => sessionId;
  return createQuery(() => ({
    queryKey: queryKeys.exam.schedules(getSessionId()),
    queryFn: () => api.listExamSchedules(getSessionId()),
    enabled: !!getSessionId(),
    staleTime: 5 * 60 * 1000,
  }));
}

/** Get seating numbers for a session. */
export function createExamSeatingQuery(sessionId: string | (() => string)) {
  const getSessionId =
    typeof sessionId === "function" ? sessionId : () => sessionId;
  return createQuery(() => ({
    queryKey: queryKeys.exam.seating(getSessionId()),
    queryFn: () => api.listSeating(getSessionId()),
    enabled: !!getSessionId(),
    staleTime: 5 * 60 * 1000,
  }));
}

/** Get committees for a session. */
export function createExamCommitteesQuery(sessionId: string | (() => string)) {
  const getSessionId =
    typeof sessionId === "function" ? sessionId : () => sessionId;
  return createQuery(() => ({
    queryKey: queryKeys.exam.committees(getSessionId()),
    queryFn: () => api.listCommittees(getSessionId()),
    enabled: !!getSessionId(),
    staleTime: 5 * 60 * 1000,
  }));
}

/** Get secret numbers for a session (and optional schedule). */
export function createExamSecretsQuery(
  sessionId: string | (() => string),
  scheduleId?: string | (() => string | undefined),
) {
  const getSessionId =
    typeof sessionId === "function" ? sessionId : () => sessionId;
  const getScheduleId =
    typeof scheduleId === "function" ? scheduleId : () => scheduleId;
  return createQuery(() => ({
    queryKey: queryKeys.exam.secrets(getSessionId(), getScheduleId()),
    queryFn: () => api.listSecrets(getSessionId(), getScheduleId()),
    enabled: !!getSessionId(),
    staleTime: 5 * 60 * 1000,
  }));
}

/** Get reconciliation & audit summary for a session. */
export function createControlReconciliationQuery(
  sessionId: string | (() => string),
) {
  const getSessionId =
    typeof sessionId === "function" ? sessionId : () => sessionId;
  return createQuery(() => ({
    queryKey: queryKeys.exam.reconciliation(getSessionId()),
    queryFn: () => api.getControlReconciliation(getSessionId()),
    enabled: !!getSessionId(),
    staleTime: 60 * 1000,
  }));
}

/** Get paper custody logs for a session. */
export function createExamCustodyQuery(sessionId: string | (() => string)) {
  const getSessionId =
    typeof sessionId === "function" ? sessionId : () => sessionId;
  return createQuery(() => ({
    queryKey: queryKeys.exam.custody(getSessionId()),
    queryFn: () => api.listExamCustody(getSessionId()),
    enabled: !!getSessionId(),
    staleTime: 60 * 1000,
  }));
}

/** Get anonymous secret-grading rows for a schedule (and optional component). */
export function createSecretGradesQuery(
  scheduleId: string | (() => string),
  componentCode?: string | (() => string | undefined),
) {
  const getScheduleId =
    typeof scheduleId === "function" ? scheduleId : () => scheduleId;
  const getComponentCode =
    typeof componentCode === "function" ? componentCode : () => componentCode;
  return createQuery(() => ({
    queryKey: queryKeys.exam.secretGrades(getScheduleId(), getComponentCode()),
    queryFn: () => api.listSecretGrades(getScheduleId(), getComponentCode()),
    enabled: !!getScheduleId(),
    staleTime: 60 * 1000,
  }));
}

/** Batch record anonymous secret grades for a schedule. */
export function createBatchRecordSecretGradesMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (variables: {
      scheduleId: string;
      data: SecretGradeBatchRequest;
    }) => api.batchRecordSecretGrades(variables.scheduleId, variables.data),
    onSuccess: (_data, variables) => {
      queryClient.invalidateQueries({
        queryKey: [
          ...queryKeys.exam.all,
          "secret-grades",
          variables.scheduleId,
        ],
      });
    },
  }));
}

/** Get proctor assignments for a schedule. */
export function createExamProctorsQuery(scheduleId: string | (() => string)) {
  const getScheduleId =
    typeof scheduleId === "function" ? scheduleId : () => scheduleId;
  return createQuery(() => ({
    queryKey: queryKeys.exam.proctors(getScheduleId()),
    queryFn: () => api.listProctors(getScheduleId()),
    enabled: !!getScheduleId(),
    staleTime: 5 * 60 * 1000,
  }));
}

/** Create exam session mutation. */
export function createSessionMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (variables: { data: CreateExamSessionRequest }) =>
      api.createExamSession(variables.data),
    onSuccess: () => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.all,
      });
    },
  }));
}

/** Update exam session mutation. */
export function createUpdateSessionMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (variables: { id: string; data: UpdateExamSessionRequest }) =>
      api.updateExamSession(variables.id, variables.data),
    onSuccess: (_data, variables) => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.session(variables.id),
      });
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.all,
      });
    },
  }));
}

/** Delete exam session mutation. */
export function createDeleteSessionMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (id: string) => api.deleteExamSession(id),
    onSuccess: () => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.all,
      });
    },
  }));
}

export function createLockSeatingMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (variables: { sessionId: string; locked: boolean }) =>
      api.lockExamSeating(variables.sessionId, variables.locked),
    onSuccess: (_data, variables) => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.session(variables.sessionId),
      });
    },
  }));
}

export function createLockSecretsMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (variables: { sessionId: string; locked: boolean }) =>
      api.lockExamSecrets(variables.sessionId, variables.locked),
    onSuccess: (_data, variables) => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.session(variables.sessionId),
      });
    },
  }));
}

/** Schedule exam mutation. */
export function addExamSubjectMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (variables: { data: ScheduleExamRequest }) =>
      api.scheduleExam(variables.data),
    onSuccess: (_data, variables) => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.schedules(variables.data.exam_session_id),
      });
    },
  }));
}

/** Delete exam schedule mutation. */
export function createDeleteScheduleMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (variables: { id: string; sessionId: string }) =>
      api.deleteExamSchedule(variables.id),
    onSuccess: (_data, variables) => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.schedules(variables.sessionId),
      });
    },
  }));
}

/** Preview seating mutation. */
export function createPreviewSeatingMutation() {
  return createMutation(() => ({
    mutationFn: (data: GenerateSeatingRequest) => api.previewSeating(data),
  }));
}

/** Generate seating mutation. */
export function createGenerateSeatingMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (data: GenerateSeatingRequest) => api.generateSeating(data),
    onSuccess: (_data, variables) => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.seating(variables.exam_session_id),
      });
    },
  }));
}

/** Delete seating mutation. */
export function createDeleteSeatingMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (variables: { id: string; sessionId: string }) =>
      api.deleteSeating(variables.id),
    onSuccess: (_data, variables) => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.seating(variables.sessionId),
      });
    },
  }));
}

/** Bulk delete seating mutation. */
export function createBulkDeleteSeatingMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (variables: { ids: string[]; sessionId: string }) =>
      api.bulkDeleteSeating(variables.ids),
    onSuccess: (_data, variables) => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.seating(variables.sessionId),
      });
    },
  }));
}

/** Preview secrets mutation. */
export function createPreviewSecretsMutation() {
  return createMutation(() => ({
    mutationFn: (data: GenerateSecretsRequest) => api.previewSecrets(data),
  }));
}

/** Generate secrets mutation. */
export function createGenerateSecretsMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (data: GenerateSecretsRequest) => api.generateSecrets(data),
    onSuccess: (_data, variables) => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.secrets(
          variables.exam_session_id,
          variables.exam_schedule_id ?? undefined,
        ),
      });
    },
  }));
}

/** Mark secrets delivered mutation. */
export function createMarkSecretsDeliveredMutation(sessionId: () => string) {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (secretIds: string[]) => api.markSecretsDelivered(secretIds),
    onSuccess: () => {
      queryClient.invalidateQueries({
        queryKey: [...queryKeys.exam.all, "secrets", sessionId()],
      });
    },
  }));
}

/** Create committee mutation. */
export function createCommitteeMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (data: CreateCommitteeRequest) => api.createCommittee(data),
    onSuccess: (_data, variables) => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.committees(variables.exam_session_id),
      });
    },
  }));
}

/** Delete committee mutation. */
export function createDeleteCommitteeMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (variables: { id: string; sessionId: string }) =>
      api.deleteCommittee(variables.id),
    onSuccess: (_data, variables) => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.committees(variables.sessionId),
      });
    },
  }));
}

/** Preview committee distribution mutation. */
export function createPreviewCommitteeDistributionMutation() {
  return createMutation(() => ({
    mutationFn: (data: DistributeCommitteesRequest) =>
      api.previewCommitteeDistribution(data),
  }));
}

/** Distribute committees mutation. */
export function createDistributeCommitteesMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (data: DistributeCommitteesRequest) =>
      api.distributeCommittees(data),
    onSuccess: (_data, variables) => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.committees(variables.exam_session_id),
      });
    },
  }));
}

/** Record exam attendance mutation. */
export function createRecordExamAttendanceMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (data: RecordExamAttendanceRequest) =>
      api.recordExamAttendance(data),
    onSuccess: (_data, variables) => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.reconciliation(variables.exam_session_id),
      });
    },
  }));
}

/** Record custody log mutation. */
export function createRecordExamCustodyMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (data: RecordCustodyLogRequest) => api.recordExamCustody(data),
    onSuccess: (_data, variables) => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.custody(variables.exam_session_id),
      });
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.reconciliation(variables.exam_session_id),
      });
    },
  }));
}

/** Approve session grades mutation. */
export function createApproveControlGradesMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (variables: {
      sessionId: string;
      data: ApproveGradesRequest;
    }) => api.approveControlGrades(variables.sessionId, variables.data),
    onSuccess: (_data, variables) => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.reconciliation(variables.sessionId),
      });
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.session(variables.sessionId),
      });
    },
  }));
}

/** Assign proctor mutation. */
export function createAssignProctorMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (data: AssignProctorRequest) => api.assignProctor(data),
    onSuccess: (_data, variables) => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.proctors(variables.exam_schedule_id),
      });
    },
  }));
}

/** Delete proctor mutation. */
export function createDeleteProctorMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (variables: { id: string; scheduleId: string }) =>
      api.deleteProctor(variables.id),
    onSuccess: (_data, variables) => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.proctors(variables.scheduleId),
      });
    },
  }));
}

/** Bulk schedule exams mutation. */
export function createBulkScheduleExamsMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (data: ScheduleExamsBulkRequest) => api.scheduleExamsBulk(data),
    onSuccess: (_data, variables) => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.schedules(variables.exam_session_id),
      });
    },
  }));
}

/** Toggle room exam hall status mutation. */
export function createUpdateExamHallMutation(orgId: () => string) {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (variables: { roomId: string; isExamHall: boolean }) =>
      api.updateRoom(variables.roomId, { is_exam_hall: variables.isExamHall }),
    onSuccess: () => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.scheduling.rooms(orgId()),
      });
    },
  }));
}

/** Submit exam problem to Orbis Solver. */
export function createSubmitExamSolveMutation() {
  return createMutation(() => ({
    mutationFn: (problem: ExamProblem) => api.submitExam(problem),
  }));
}

/** Poll exam solve status from Orbis Solver. */
export function createExamSolveStatusQuery(
  orgId: () => string,
  sessionId: () => string,
  jobId: () => string,
  enabled: () => boolean = () => true,
) {
  return createQuery(() => ({
    queryKey: ["exam-solve-status", orgId(), sessionId(), jobId()],
    queryFn: () => api.getExamSolveStatus(jobId()),
    enabled: enabled() && !!jobId(),
    refetchInterval: (query) => {
      const status = (query.state.data as ExamSolveStatusDto | undefined)
        ?.status;
      return status === "completed" ||
        status === "failed" ||
        status === "cancelled"
        ? false
        : 1500;
    },
  }));
}
