import type { AcademicPeriodDto } from "$lib/api";

export function academicPeriodChain(
  periodId: string,
  periods: AcademicPeriodDto[],
): AcademicPeriodDto[] {
  const byId = new Map(periods.map((period) => [period.id, period]));
  const first = byId.get(periodId);
  const chain: AcademicPeriodDto[] = [];
  const seen = new Set<string>();
  let current = first;
  while (
    current &&
    current.year_id === first?.year_id &&
    !seen.has(current.id)
  ) {
    chain.push(current);
    seen.add(current.id);
    current = current.parent_id ? byId.get(current.parent_id) : undefined;
  }
  return chain;
}
