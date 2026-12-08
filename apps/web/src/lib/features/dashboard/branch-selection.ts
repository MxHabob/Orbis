import type { DashboardAccessDto } from "$lib/api/types";

export function dashboardBranch(
  access: DashboardAccessDto | undefined,
  saved: string | null,
): string | undefined {
  if (!access) return undefined;
  if (saved && access.units.some((unit) => unit.id === saved)) return saved;
  return access.organization_wide ? undefined : access.units[0]?.id;
}
