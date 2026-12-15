import type { ReactNode } from "react";

export type HomeTileData = {
  id: string;
  title: string;
  subtitle?: string;
  selected?: boolean;
  icon: ReactNode;
  onPress: () => void;
};

export type BubbleItem = {
  id: string;
  label: string;
  sublabel?: string;
  selected?: boolean;
  accentColor?: string;
  showAvatar?: boolean;
  icon?: ReactNode;
  badgeText?: string;
  onPress: () => void;
  onLongPress?: () => void;
};
