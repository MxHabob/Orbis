import { ChevronLeft, ChevronRight } from "@orbis/icons/native";
import { useI18n } from "@/lib/i18n";

export function NavigationChevron({
  toward = "end",
  size,
  color,
}: {
  toward?: "start" | "end";
  size: number;
  color: string;
}) {
  const { isArabic } = useI18n();
  const Chevron =
    (toward === "start") === isArabic ? ChevronRight : ChevronLeft;
  return <Chevron size={size} color={color} />;
}
