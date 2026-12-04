export type BulkExamScheduleRow = {
  section_subject_id: string;
  exam_date: string;
  start_time: string;
  end_time: string;
};

export type BulkExamScheduleError =
  | "offering"
  | "date"
  | "time"
  | "duplicate"
  | "overlap";

export function validateBulkExamSchedules(
  rows: BulkExamScheduleRow[],
  sectionByOffering: Map<string, string>,
  existing: BulkExamScheduleRow[],
  sessionStart: string,
  sessionEnd: string,
): Record<string, BulkExamScheduleError> {
  const validTime = (value: string) => /^([01]\d|2[0-3]):[0-5]\d$/.test(value);
  const errors: Record<string, BulkExamScheduleError> = {};
  const occupied = [...existing];
  for (const row of rows) {
    const key = row.section_subject_id;
    const sectionId = sectionByOffering.get(key);
    if (!sectionId) errors[key] = "offering";
    else if (
      !/^\d{4}-\d{2}-\d{2}$/.test(row.exam_date) ||
      row.exam_date < sessionStart ||
      row.exam_date > sessionEnd
    )
      errors[key] = "date";
    else if (
      !validTime(row.start_time) ||
      !validTime(row.end_time) ||
      row.end_time <= row.start_time
    )
      errors[key] = "time";
    else if (occupied.some((other) => other.section_subject_id === key))
      errors[key] = "duplicate";
    else if (
      occupied.some(
        (other) =>
          sectionByOffering.get(other.section_subject_id) === sectionId &&
          other.exam_date === row.exam_date &&
          row.start_time < other.end_time &&
          other.start_time < row.end_time,
      )
    )
      errors[key] = "overlap";
    if (!errors[key]) occupied.push(row);
  }
  return errors;
}
