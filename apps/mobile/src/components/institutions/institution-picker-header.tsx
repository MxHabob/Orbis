import { View } from "react-native";
import { LanguageToggle } from "@/components/ui/language-toggle";
import { Text } from "@/components/ui/text";

export function InstitutionPickerHeader({ title }: { title: string }) {
  return (
    <View className="min-h-16 flex-row items-center gap-three border-b border-border-subtle px-five py-three">
      <Text
        accessibilityRole="header"
        className="flex-1 text-start text-xl font-bold"
      >
        {title}
      </Text>
      <LanguageToggle />
    </View>
  );
}
