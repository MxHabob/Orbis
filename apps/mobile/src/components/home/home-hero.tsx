import { View } from "react-native";
import { Text } from "@/components/ui/text";
import { useI18n } from "@/lib/i18n";

export function HomeHero({ firstName }: { firstName?: string }) {
  const { t } = useI18n();
  return (
    <View className="flex-row items-center gap-four rounded-xl border border-card-border bg-card p-four">
      <View className="min-w-0 flex-1 gap-one">
        <Text
          accessibilityRole="header"
          className="text-start text-2xl font-bold text-foreground"
        >
          {firstName
            ? t("dashboard_greeting", { name: firstName })
            : t("home_welcome")}
        </Text>
      </View>
    </View>
  );
}
