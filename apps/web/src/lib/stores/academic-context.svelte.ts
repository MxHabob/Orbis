/**
 * Academic Context Store — centralized academic state for the entire app.
 *
 * Unified academic year + period model adhering to Orbis Target Architecture.
 */
import type {
  AcademicCalendarDto,
  AcademicPeriodDto,
  AcademicContextResponse,
} from "@orbis/sdk";
import { api } from "#lib/api/client";
import type {
  EntityProfile,
  PolicyGradeBand,
} from "#lib/api/entity-profile.types";
import { extractErrorMessage } from "#lib/api";
import { isPeriodActive } from "#lib/api/period-override";
import { toast } from "@orbis/ui";

class AcademicContextStore {
  currentYear = $state<AcademicCalendarDto | null>(null);
  allYears = $state<AcademicCalendarDto[]>([]);
  periods = $state<AcademicPeriodDto[]>([]);
  entityProfile = $state<EntityProfile | null>(null);
  gradeScaleItems = $state<PolicyGradeBand[]>([]);
  yearStatus = $state<string>("active");
  private _isReadOnly = $state(false);
  isSwitching = $state(false);
  isLoading = $state(false);
  isInitialized = $state(false);
  orgId = $state<string>("");

  private _selectedPeriodId = $state<string>(
    typeof localStorage !== "undefined"
      ? (localStorage.getItem("orbis_academic_period_id") ?? "")
      : "",
  );
  private _selectedSectionId = $state<string>(
    typeof localStorage !== "undefined"
      ? (localStorage.getItem("orbis_academic_section_id") ??
          localStorage.getItem("orbis_academic_class_id") ??
          "")
      : "",
  );
  private _selectedSubjectId = $state<string>(
    typeof localStorage !== "undefined"
      ? (localStorage.getItem("orbis_academic_subject_id") ?? "")
      : "",
  );

  get selectedPeriodId(): string {
    return this._selectedPeriodId;
  }
  set selectedPeriodId(val: string) {
    this._selectedPeriodId = val;
    if (typeof localStorage !== "undefined") {
      localStorage.setItem("orbis_academic_period_id", val);
    }
  }
  get selectedSectionId(): string {
    return this._selectedSectionId;
  }
  set selectedSectionId(val: string) {
    this._selectedSectionId = val;
    if (typeof localStorage !== "undefined") {
      localStorage.setItem("orbis_academic_section_id", val);
    }
  }
  get selectedSubjectId(): string {
    return this._selectedSubjectId;
  }
  set selectedSubjectId(val: string) {
    this._selectedSubjectId = val;
    if (typeof localStorage !== "undefined") {
      localStorage.setItem("orbis_academic_subject_id", val);
    }
  }

  get isReadOnly(): boolean {
    return this._isReadOnly || this.currentYear?.status === "archived";
  }
  get hasYears(): boolean {
    return this.allYears.length > 0;
  }
  get yearLabel(): string {
    return this.currentYear?.name ?? "";
  }
  get yearLabelAr(): string {
    return this.currentYear?.name_ar ?? this.currentYear?.name ?? "";
  }
  get effectivePeriodId(): string {
    return this._selectedPeriodId || this.activePeriod?.id || "";
  }

  /** Organization's configured start of work week (1=Sun .. 7=Sat) from EntityProfile. */
  get weekStartsOn(): number {
    const val = this.entityProfile?.calendar?.week_starts_on;
    return typeof val === "number" &&
      Number.isInteger(val) &&
      val >= 1 &&
      val <= 7
      ? val
      : 7;
  }

  /** Organization's active working days (1=Sun .. 7=Sat) from EntityProfile. */
  get workingDays(): number[] {
    const days = this.entityProfile?.calendar?.working_days;
    if (Array.isArray(days) && days.length > 0) {
      return days.filter((d) => Number.isInteger(d) && d >= 1 && d <= 7);
    }
    return [7, 1, 2, 3, 4, 5];
  }

  /** Persist organization's week_starts_on into EntityProfile. */
  async updateWeekStartsOn(day: number): Promise<void> {
    if (!Number.isInteger(day) || day < 1 || day > 7) return;
    if (!this.entityProfile) return;
    const updated: EntityProfile = {
      ...this.entityProfile,
      calendar: {
        ...this.entityProfile.calendar,
        week_starts_on: day,
      },
    };
    this.entityProfile = updated;
    const latest = await api.getSettings();
    await api.updateSettings({
      ...latest,
      entity_profile: updated as unknown as NonNullable<
        import("#lib/api").OrganizationSettingsDto["entity_profile"]
      >,
    });
  }

  /** Persist organization's working_days into EntityProfile. */
  async updateWorkingDays(days: number[]): Promise<void> {
    const valid = days.filter((d) => Number.isInteger(d) && d >= 1 && d <= 7);
    if (valid.length === 0 || !this.entityProfile) return;
    const updated: EntityProfile = {
      ...this.entityProfile,
      calendar: {
        ...this.entityProfile.calendar,
        working_days: valid,
      },
    };
    this.entityProfile = updated;
    const latest = await api.getSettings();
    await api.updateSettings({
      ...latest,
      entity_profile: updated as unknown as NonNullable<
        import("#lib/api").OrganizationSettingsDto["entity_profile"]
      >,
    });
  }

  /** First active period or first period in list */
  get activePeriod(): AcademicPeriodDto | null {
    return (
      this.periods.find((p) => isPeriodActive(p)) ?? this.periods[0] ?? null
    );
  }

  /** All periods for current academic context */
  get allPeriods(): AcademicPeriodDto[] {
    return this.periods;
  }

  async resolveContext(orgId: string) {
    this.orgId = orgId;
    this.isLoading = true;
    try {
      const ctx: AcademicContextResponse = await api.getAcademicContext();
      this.currentYear = ctx.current_year ?? null;
      this.allYears = ctx.all_years ?? [];
      this.periods = ctx.periods ?? [];
      this.yearStatus = ctx.current_year?.status ?? "active";
      this._isReadOnly = ctx.current_year?.status === "archived";

      // If current_year wasn't returned as active, check all_years
      if (!this.currentYear && this.allYears.length > 0) {
        this.currentYear =
          this.allYears.find((y) => y.status === "active" || y.is_active) ??
          this.allYears[0] ??
          null;
      }

      // If all_years was empty, fallback to listacademicCalendars
      if (this.allYears.length === 0) {
        try {
          const years = await api.listacademicCalendars();
          this.allYears = years;
          this.currentYear =
            years.find((y) => y.status === "active" || y.is_active) ??
            years[0] ??
            null;
        } catch {
          // ignore fallback error
        }
      }

      // If periods was empty, fallback to listAcademicPeriods
      if (this.periods.length === 0) {
        try {
          this.periods = await api.listAcademicPeriods();
        } catch {
          // ignore fallback error
        }
      }

      // Hydrate EntityProfile (single source of truth) and gradeScaleItems
      try {
        const settings = await api.getSettings();
        const profile =
          (settings as { entity_profile?: EntityProfile | null })
            .entity_profile ?? null;
        if (profile) {
          this.entityProfile = profile;
          if (
            Array.isArray(profile.policy?.grade_bands) &&
            profile.policy.grade_bands.length > 0
          ) {
            this.gradeScaleItems = profile.policy.grade_bands;
          }
        }
      } catch {
        // non-blocking fallback if settings endpoint is unavailable
      }

      if (
        this.activePeriod &&
        (!this._selectedPeriodId ||
          !this.periods.some((p) => p.id === this._selectedPeriodId))
      ) {
        this._selectedPeriodId = this.activePeriod.id;
      }
      this.isInitialized = true;
    } catch (e: unknown) {
      console.warn(
        "Failed to resolve academic context:",
        extractErrorMessage(e),
      );
    } finally {
      this.isLoading = false;
    }
  }

  async loadCurrentYear() {
    try {
      const ctx = await api.getAcademicContext();
      this.currentYear = ctx.current_year ?? null;
    } catch (e: unknown) {
      console.warn("Failed to load current year:", extractErrorMessage(e));
    }
  }

  async loadYears() {
    try {
      this.allYears = await api.listacademicCalendars();
    } catch (e: unknown) {
      toast.error(extractErrorMessage(e));
    }
  }

  async switchYear(yearId: string) {
    if (this.isSwitching) return;
    this.isSwitching = true;
    try {
      const year = await api.getacademicCalendar(yearId);
      this.currentYear = year;
      const periods = await api.listAcademicPeriods();
      this.periods = periods.filter((p) => p.year_id === yearId);
      if (this.activePeriod) {
        this.selectedPeriodId = this.activePeriod.id;
      }
      toast.success(`Switched to ${this.yearLabel}`);
    } catch (e: unknown) {
      toast.error(extractErrorMessage(e));
    } finally {
      this.isSwitching = false;
    }
  }

  reset() {
    this.currentYear = null;
    this.allYears = [];
    this.periods = [];
    this.entityProfile = null;
    this.gradeScaleItems = [];
    this.yearStatus = "active";
    this._isReadOnly = false;
    this.isInitialized = false;
    this.orgId = "";
    this.selectedPeriodId = "";
    this.selectedSectionId = "";
    this.selectedSubjectId = "";
  }
}

export const academicContext = new AcademicContextStore();
