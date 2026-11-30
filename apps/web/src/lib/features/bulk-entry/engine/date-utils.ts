/**
 * Normalize spreadsheet/user date inputs (YYYY-MM-DD, YYYY/M/D, DD/MM/YYYY, DD-MM-YYYY,
 * or ISO timestamps) to a strict `YYYY-MM-DD` string expected by Rust `NaiveDate`.
 * Returns `undefined` when the input is empty or cannot be parsed as a valid calendar date.
 */
export function normalizeIsoDate(value: unknown): string | undefined {
  const raw = String(value ?? "").trim();
  if (!raw) return undefined;

  // Already YYYY-MM-DD or YYYY/M/D (e.g. 2024-9-1 or 2024/09/01)
  const ymd = /^(\d{4})[-/](\d{1,2})[-/](\d{1,2})(?:[T\s].*)?$/.exec(raw);
  if (ymd) {
    return formatValidYmd(Number(ymd[1]), Number(ymd[2]), Number(ymd[3]));
  }

  // DD/MM/YYYY or DD-MM-YYYY (common in Arabic/regional Excel sheets)
  const dmy = /^(\d{1,2})[-/](\d{1,2})[-/](\d{4})$/.exec(raw);
  if (dmy) {
    const first = Number(dmy[1]);
    const second = Number(dmy[2]);
    const year = Number(dmy[3]);
    // Prefer DD/MM/YYYY unless second > 12 (MM/DD/YYYY)
    if (second > 12 && first <= 12) {
      return formatValidYmd(year, first, second);
    }
    return formatValidYmd(year, second, first);
  }

  const parsed = Date.parse(raw);
  if (Number.isNaN(parsed)) return undefined;
  const d = new Date(parsed);
  return formatValidYmd(
    d.getUTCFullYear(),
    d.getUTCMonth() + 1,
    d.getUTCDate(),
  );
}

function formatValidYmd(
  year: number,
  month: number,
  day: number,
): string | undefined {
  if (
    year < 1900 ||
    year > 2100 ||
    month < 1 ||
    month > 12 ||
    day < 1 ||
    day > 31
  ) {
    return undefined;
  }
  const probe = new Date(Date.UTC(year, month - 1, day));
  if (
    probe.getUTCFullYear() !== year ||
    probe.getUTCMonth() !== month - 1 ||
    probe.getUTCDate() !== day
  ) {
    return undefined;
  }
  return `${year}-${String(month).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
}
