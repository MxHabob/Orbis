import type { ReactNode } from "react";

export type HomeTileData = {
  id: string;
  title: string;
  subtitle?: string;
  selected?: boolean;
  icon: ReactNode;
  onPress: () => void;
};
