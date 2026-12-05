import * as m from "$lib/paraglide/messages";

export type StudyModeValue =
  | "regular"
  | "part_time"
  | "distance_learning"
  | "homeschooled"
  | "auditor"
  | "visiting"
  | "exchange"
  | "special_needs";

export function getStudyModeOptions(): {
  value: StudyModeValue;
  label: string;
}[] {
  return [
    { value: "regular", label: m.operations_ui_study_mode_regular() },
    { value: "part_time", label: m.operations_ui_study_mode_part_time() },
    {
      value: "distance_learning",
      label: m.operations_ui_study_mode_distance(),
    },
    { value: "homeschooled", label: m.operations_ui_study_mode_homeschooled() },
    { value: "auditor", label: m.operations_ui_study_mode_auditor() },
    { value: "visiting", label: m.operations_ui_study_mode_visiting() },
    { value: "exchange", label: m.operations_ui_study_mode_exchange() },
    {
      value: "special_needs",
      label: m.operations_ui_study_mode_special_needs(),
    },
  ];
}

export function formatStudyMode(mode?: string | null): string {
  if (!mode) return "—";
  switch (mode) {
    case "regular":
      return m.operations_ui_study_mode_regular();
    case "part_time":
      return m.operations_ui_study_mode_part_time();
    case "distance_learning":
      return m.operations_ui_study_mode_distance();
    case "homeschooled":
      return m.operations_ui_study_mode_homeschooled();
    case "auditor":
      return m.operations_ui_study_mode_auditor();
    case "visiting":
      return m.operations_ui_study_mode_visiting();
    case "exchange":
      return m.operations_ui_study_mode_exchange();
    case "special_needs":
      return m.operations_ui_study_mode_special_needs();
    default:
      return mode;
  }
}
