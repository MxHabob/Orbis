import * as m from "$lib/paraglide/messages";
import { createQuery } from "@tanstack/svelte-query";
import { toast } from "@orbis/ui";
import {
  api,
  extractErrorMessage,
  queryClient,
  queryKeys,
  type AttendanceDto,
  type BehaviorRecordDto,
  type ClassDto,
  type EnrollmentDto,
  type StudentDetailDto,
} from "$lib/api";
import {
  createStudentAttendanceQuery,
  createStudentBehaviorQuery,
  createStudentQuery,
} from "$lib/features/students/queries";
import { createClassesQuery } from "$lib/features/academics";
import { formatDecimal, formatNumber, formatPercent, l } from "$lib/core/i18n";
import { periodOverrides } from "$lib/shared/utils/period-override.svelte";
import { academicContext } from "$lib/stores";

export type StudentInsight = {
  id: string;
  text: string;
  href: string;
  variant: "warning" | "success" | "neutral";
};

export function createStudentDetailsState(
  getOrgId: () => string,
  getStudentId: () => string,
) {
  const orgId = $derived(getOrgId());
  const studentId = $derived(getStudentId());

  const studentQuery = createStudentQuery(() => studentId);
  const classesQuery = createClassesQuery(() => orgId);
  const attendanceQuery = createStudentAttendanceQuery(() => studentId);
  const behaviorQuery = createStudentBehaviorQuery(() => studentId);

  const studentDetail = $derived(studentQuery.data);
  const student = $derived(studentDetail?.student);
  const person = $derived(studentDetail?.person);
  const classes = $derived(classesQuery.data ?? []);

  const enrollmentsQuery = createQuery(() => ({
    queryKey: ["student-enrollments", studentId],
    queryFn: () =>
      api.listEnrollments({
        student_id: studentId,
        page_size: 100,
      }),
    enabled: !!studentId && !studentDetail?.enrollment,
    staleTime: 2 * 60 * 1000,
  }));

  const activeEnrollment = $derived.by<EnrollmentDto | null>(() => {
    if (studentDetail?.enrollment) return studentDetail.enrollment;
    const list = enrollmentsQuery.data ?? [];
    return (
      list.find(
        (item) =>
          item.period_id === academicContext.effectivePeriodId &&
          (item.status === "active" || item.status === "pending_approval"),
      ) ??
      list.find(
        (item) =>
          item.status === "active" || item.status === "pending_approval",
      ) ??
      list[0] ??
      null
    );
  });

  // Student & Enrollment-only Form State (Person fields live in PersonDetailsSheet)
  let isSaving = $state(false);
  let isUpdatingStudyMode = $state(false);
  let auditTimelineVersion = $state(0);

  let sectionId = $state("");
  let studentNumber = $state("");
  let isActiveState = $state(true);
  let savedFormSnapshot = $state("");
  let hydratedKey = $state("");

  function createFormSnapshot(): string {
    return JSON.stringify({
      sectionId,
      isActiveState,
    });
  }

  const formSnapshot = $derived(createFormSnapshot());
  const isDirty = $derived(
    savedFormSnapshot !== "" && formSnapshot !== savedFormSnapshot,
  );

  const selectedSectionName = $derived.by(() => {
    const cls = classes.find((c: ClassDto) => String(c.id) === sectionId);
    return cls
      ? l(cls.name_ar, cls.name) || cls.name || String(cls.id)
      : m.common_form_select_class();
  });

  const effectivePeriodId = $derived(
    academicContext.effectivePeriodId || activeEnrollment?.period_id || "",
  );
  const effectiveSectionId = $derived(
    sectionId || activeEnrollment?.section_id || undefined,
  );

  const termReportQuery = createQuery(() => ({
    queryKey: [
      "student-term-results",
      studentId,
      effectivePeriodId,
      effectiveSectionId ?? "",
    ],
    queryFn: () =>
      api.getStudentTermResults(
        studentId,
        effectivePeriodId,
        effectiveSectionId,
      ),
    enabled: !!studentId && !!effectivePeriodId,
    staleTime: 2 * 60 * 1000,
  }));

  const gpaQuery = createQuery(() => ({
    queryKey: ["student-gpa", studentId, effectivePeriodId],
    queryFn: () =>
      api.calculateGpa({ student_id: studentId, period_id: effectivePeriodId }),
    enabled: !!studentId && !!effectivePeriodId,
    staleTime: 2 * 60 * 1000,
  }));

  const isLoading = $derived(studentQuery.isLoading || classesQuery.isLoading);
  const evaluationLoading = $derived(
    attendanceQuery.isLoading ||
      behaviorQuery.isLoading ||
      (!!effectivePeriodId &&
        (termReportQuery.isLoading || gpaQuery.isLoading)),
  );

  const termReport = $derived(termReportQuery.data ?? null);
  const gpaReport = $derived(gpaQuery.data ?? null);
  const attendanceRecords = $derived<AttendanceDto[]>(
    attendanceQuery.data ?? [],
  );
  const behaviorRecords = $derived<BehaviorRecordDto[]>(
    behaviorQuery.data ?? [],
  );
  const currentStudyMode = $derived(activeEnrollment?.study_mode ?? "regular");

  function populateForm(detail: StudentDetailDto) {
    sectionId = String(
      detail.enrollment?.section_id || activeEnrollment?.section_id || "",
    );
    studentNumber = String(detail.student?.student_number || "");
    isActiveState = detail.student?.status === "active";
    savedFormSnapshot = createFormSnapshot();
  }

  $effect(() => {
    if (!studentDetail) return;
    const nextKey = `${studentId}:${studentDetail.student?.updated_at ?? ""}:${studentDetail.enrollment?.section_id ?? ""}`;
    if (hydratedKey !== nextKey && !isDirty) {
      populateForm(studentDetail);
      hydratedKey = nextKey;
    }
  });

  $effect(() => {
    if (activeEnrollment?.section_id && !sectionId && !isDirty) {
      sectionId = String(activeEnrollment.section_id);
      savedFormSnapshot = createFormSnapshot();
    }
  });

  // Derived performance analytics
  const academicStats = $derived.by(() => {
    const subs = termReport?.subjects ?? [];
    const gradedSubs = subs.filter(
      (s) =>
        s.percentage != null ||
        (s as unknown as { total_score?: number | null }).total_score != null,
    );
    if (
      termReport &&
      (gradedSubs.length > 0 ||
        termReport.overall_percentage != null ||
        termReport.gpa != null)
    ) {
      let totalPct = 0;
      let passed = 0;
      let failed = 0;
      for (const s of gradedSubs) {
        const pct = Number(s.percentage || 0);
        totalPct += pct;
        if (String(s.status || "").toLowerCase() === "passed" || pct >= 50) {
          passed++;
        } else {
          failed++;
        }
      }
      const avg = Math.round(
        Number(
          termReport.overall_percentage ??
            (gradedSubs.length > 0 ? totalPct / gradedSubs.length : 0),
        ),
      );
      let letter = "F";
      if (avg >= 90) letter = "A";
      else if (avg >= 85) letter = "B+";
      else if (avg >= 80) letter = "B";
      else if (avg >= 75) letter = "C+";
      else if (avg >= 70) letter = "C";
      else if (avg >= 60) letter = "D";
      else if (avg >= 50) letter = "E";
      return {
        avg,
        passed,
        failed,
        gradeLetter: letter,
        gpa:
          termReport.gpa != null
            ? formatDecimal(Number(termReport.gpa), 2)
            : null,
        rank: termReport.rank_in_class ?? null,
        totalStudents: termReport.total_students_in_class ?? null,
        hasData: true,
      };
    }

    if (
      gpaReport &&
      Array.isArray((gpaReport as any).grades) &&
      (gpaReport as any).grades.length > 0
    ) {
      const list = (gpaReport as any).grades as Array<{
        score?: number;
        max_score?: number;
      }>;
      let totalPct = 0;
      let passed = 0;
      let failed = 0;
      for (const g of list) {
        const max = Number(g.max_score || 100);
        const score = Number(g.score || 0);
        const pctVal = max > 0 ? (score / max) * 100 : score;
        totalPct += pctVal;
        if (pctVal >= 50) passed++;
        else failed++;
      }
      const avg = Math.round(totalPct / list.length);
      let letter = "F";
      if (avg >= 90) letter = "A";
      else if (avg >= 85) letter = "B+";
      else if (avg >= 80) letter = "B";
      else if (avg >= 75) letter = "C+";
      else if (avg >= 70) letter = "C";
      else if (avg >= 60) letter = "D";
      else if (avg >= 50) letter = "E";
      return {
        avg,
        passed,
        failed,
        gradeLetter: letter,
        gpa:
          (gpaReport as any)?.gpa != null
            ? formatDecimal(Number((gpaReport as any).gpa), 2)
            : null,
        rank: null,
        totalStudents: null,
        hasData: true,
      };
    }

    return {
      avg: 0,
      passed: 0,
      failed: 0,
      gradeLetter: "—",
      gpa: null,
      rank: null,
      totalStudents: null,
      hasData: false,
    };
  });

  const attendanceStats = $derived.by(() => {
    if (!attendanceRecords.length) {
      return {
        present: 0,
        absent: 0,
        late: 0,
        excused: 0,
        total: 0,
        rate: 100,
        hasData: false,
      };
    }
    let present = 0;
    let absent = 0;
    let late = 0;
    let excused = 0;
    for (const a of attendanceRecords) {
      const st = String(a.status || "").toLowerCase();
      if (st.includes("present") || st.includes("حاضر")) present++;
      else if (st.includes("absent") || st.includes("غائب")) absent++;
      else if (st.includes("late") || st.includes("متأخر")) late++;
      else if (st.includes("excused") || st.includes("معذور")) excused++;
    }
    const total = present + absent + late + excused;
    const rate =
      total > 0 ? Math.round(((present + late * 0.5) / total) * 100) : 100;
    return { present, absent, late, excused, total, rate, hasData: total > 0 };
  });

  const behaviorStats = $derived.by(() => {
    let positive = 0;
    let negative = 0;
    let points = 100;
    for (const rec of behaviorRecords) {
      const type = String(
        rec.record_type || (rec as any).behavior_type || "",
      ).toLowerCase();
      const pts = Math.abs(Number(rec.points || 0));
      if (type === "positive") {
        positive++;
        points += pts;
      } else {
        negative++;
        points -= pts;
      }
    }
    return { positive, negative, points, hasData: behaviorRecords.length > 0 };
  });

  const decisionHelper = $derived.by(() => {
    const acadAvg = academicStats.avg;
    const attRate = attendanceStats.rate;
    const negBeh = behaviorStats.negative;
    const hasNoData =
      !academicStats.hasData &&
      !attendanceStats.hasData &&
      !behaviorStats.hasData;

    if (hasNoData) {
      return {
        status: "no_data" as const,
        badge: m.academics_student_evaluation_decision_title(),
        badgeVariant: "outline" as const,
        rec: m.academics_student_evaluation_no_data(),
      };
    }

    const isCritical =
      (academicStats.hasData && acadAvg <= 45) ||
      (attendanceStats.hasData && attRate <= 70) ||
      negBeh >= 4;

    const isWarning =
      (academicStats.hasData && acadAvg < 60) ||
      (attendanceStats.hasData && attRate < 85) ||
      negBeh >= 2;

    const isExcellent =
      (academicStats.hasData || attendanceStats.hasData) &&
      (!academicStats.hasData || acadAvg >= 85) &&
      (!attendanceStats.hasData || attRate >= 95) &&
      negBeh === 0;

    if (isExcellent) {
      return {
        status: "excellent" as const,
        badge: m.common_control_grade_excellent(),
        badgeVariant: "lime" as const,
        rec: m.academics_student_evaluation_rec_excellent(),
      };
    }
    if (isCritical) {
      return {
        status: "critical" as const,
        badge: m.academics_student_evaluation_status_critical(),
        badgeVariant: "destructive" as const,
        rec: m.academics_student_evaluation_rec_critical(),
      };
    }
    if (isWarning) {
      return {
        status: "warning" as const,
        badge: m.academics_student_evaluation_status_warning(),
        badgeVariant: "secondary" as const,
        rec: m.academics_student_evaluation_rec_warning(),
      };
    }
    return {
      status: "good" as const,
      badge: m.academics_student_evaluation_status_good(),
      badgeVariant: "default" as const,
      rec: m.academics_student_evaluation_rec_good(),
    };
  });

  const studentInsights = $derived.by<StudentInsight[]>(() => {
    const items: StudentInsight[] = [
      {
        id: "decision",
        text: decisionHelper.rec,
        href: `/${orgId}/students/${studentId}/grades`,
        variant:
          decisionHelper.status === "excellent"
            ? "success"
            : decisionHelper.status === "critical" ||
                decisionHelper.status === "warning"
              ? "warning"
              : "neutral",
      },
    ];

    if (academicStats.hasData) {
      items.push({
        id: "academics",
        text: `${m.academics_card_average_grade()}: ${formatPercent(academicStats.avg)}${academicStats.gpa ? ` (${m.common_period_form_grading_gpa()}: ${academicStats.gpa})` : ""}`,
        href: `/${orgId}/students/${studentId}/grades`,
        variant:
          academicStats.avg >= 85
            ? "success"
            : academicStats.avg < 60
              ? "warning"
              : "neutral",
      });
    }

    if (attendanceStats.hasData) {
      items.push({
        id: "attendance",
        text: `${m.common_card_attendance_rate()}: ${formatPercent(attendanceStats.rate)} (${formatNumber(attendanceStats.present)} ${m.academics_attendance_col_present()})`,
        href: `/${orgId}/students/${studentId}/attendance`,
        variant:
          attendanceStats.rate >= 90
            ? "success"
            : attendanceStats.rate < 85
              ? "warning"
              : "neutral",
      });
    }

    if (behaviorStats.hasData) {
      items.push({
        id: "behavior",
        text: `${m.ui_copy_behavioral_standing_968ef046()}: ${formatNumber(behaviorStats.points)} ${m.academics_behavior_points()} (+${formatNumber(behaviorStats.positive)} / -${formatNumber(behaviorStats.negative)})`,
        href: `/${orgId}/students/${studentId}/behavior`,
        variant: behaviorStats.negative >= 2 ? "warning" : "success",
      });
    }

    return items;
  });

  async function handleStudyModeChange(nextMode: string) {
    if (
      !activeEnrollment ||
      !nextMode ||
      nextMode === activeEnrollment.study_mode
    ) {
      return;
    }
    isUpdatingStudyMode = true;
    try {
      await api.changeStudyMode({
        enrollment_id: activeEnrollment.id,
        study_mode: nextMode,
      });
      await Promise.all([
        queryClient.invalidateQueries({
          queryKey: queryKeys.student.detail(studentId),
        }),
        queryClient.invalidateQueries({
          queryKey: ["student-enrollments", studentId],
        }),
      ]);
      toast.success(m.common_form_success_update());
    } catch (error) {
      toast.error(extractErrorMessage(error));
    } finally {
      isUpdatingStudyMode = false;
    }
  }

  async function saveStudentDetails(e?: Event) {
    e?.preventDefault();
    if (!studentDetail) return;
    if (!sectionId) {
      toast.error(m.common_form_error_class_required());
      return;
    }

    isSaving = true;
    try {
      const targetStudentId = student?.id || studentId;

      const currentSectionId = String(
        studentDetail.enrollment?.section_id ||
          activeEnrollment?.section_id ||
          "",
      );
      if (sectionId && sectionId !== currentSectionId) {
        const targetPeriodId =
          academicContext.effectivePeriodId ||
          studentDetail.enrollment?.period_id ||
          activeEnrollment?.period_id ||
          "";
        if (studentDetail.enrollment?.id || activeEnrollment?.id) {
          const enrollmentId = String(
            studentDetail.enrollment?.id || activeEnrollment?.id,
          );
          await api.transferClass({
            enrollment_id: enrollmentId,
            target_class_id: sectionId,
          });
        } else {
          await api.enrollStudent({
            student_id: targetStudentId,
            student_number: studentNumber || student?.student_number || "",
            section_id: sectionId,
            period_id: targetPeriodId,
          });
        }
      }

      if (
        student?.status !== "inactive" &&
        isActiveState !== (student?.status === "active")
      ) {
        await api.updateStudentStatus({
          student_id: targetStudentId,
          status: isActiveState ? "active" : "suspended",
        });
      }

      savedFormSnapshot = createFormSnapshot();
      auditTimelineVersion += 1;
      toast.success(m.common_form_success_update());

      queryClient.invalidateQueries({ queryKey: queryKeys.student.all });
      queryClient.invalidateQueries({
        queryKey: queryKeys.student.detail(studentId),
      });
    } catch (e: unknown) {
      if (periodOverrides.handleError(orgId, e)) return;
      console.error("Save error:", e);
      toast.error(extractErrorMessage(e));
    } finally {
      isSaving = false;
    }
  }

  async function resetStudentDetails() {
    try {
      const fresh = await api.getStudent(studentId);
      populateForm(fresh);
    } catch (error: unknown) {
      toast.error(extractErrorMessage(error));
    }
  }

  return {
    get orgId() {
      return orgId;
    },
    get studentId() {
      return studentId;
    },
    get student() {
      return student;
    },
    get person() {
      return person;
    },
    get classes() {
      return classes;
    },
    get activeEnrollment() {
      return activeEnrollment;
    },
    get isLoading() {
      return isLoading;
    },
    get evaluationLoading() {
      return evaluationLoading;
    },
    get isSaving() {
      return isSaving;
    },
    get isUpdatingStudyMode() {
      return isUpdatingStudyMode;
    },
    get auditTimelineVersion() {
      return auditTimelineVersion;
    },
    get isDirty() {
      return isDirty;
    },
    get selectedSectionName() {
      return selectedSectionName;
    },
    get currentStudyMode() {
      return currentStudyMode;
    },
    get academicStats() {
      return academicStats;
    },
    get attendanceStats() {
      return attendanceStats;
    },
    get behaviorStats() {
      return behaviorStats;
    },
    get decisionHelper() {
      return decisionHelper;
    },
    get studentInsights() {
      return studentInsights;
    },

    get sectionId() {
      return sectionId;
    },
    set sectionId(v: string) {
      sectionId = v;
    },
    get studentNumber() {
      return studentNumber;
    },
    get isActiveState() {
      return isActiveState;
    },
    set isActiveState(v: boolean) {
      isActiveState = v;
    },

    handleStudyModeChange,
    saveStudentDetails,
    resetStudentDetails,
  };
}

export type StudentDetailsState = ReturnType<typeof createStudentDetailsState>;
