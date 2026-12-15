/**
 * @module @orbis/mobile/components/student-record-layout
 *
 * Universal layout wrapper for Student, Class, and Academic Record sub-pages.
 * Provides consistent Header with back-navigation, safe areas, pull-to-refresh,
 * loading skeleton, and error retry states.
 */

import React, { type ReactNode } from "react";
import { View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { FLOATING_HEADER_OFFSET, Header } from "@/components/header";
import { ScreenScrollView } from "@/components/layout/screen-scroll-view";
import { ErrorState } from "@/components/ui/error-state";
import { SkeletonList, SkeletonStatsCard } from "@/components/ui/skeleton";
import { useI18n } from "@/lib/i18n";
import { useRouter } from "expo-router";

interface StudentRecordLayoutProps {
  title: string;
  subtitle?: string;
  showBack?: boolean;
  onBack?: () => void;
  rightAction?: ReactNode;
  isPending: boolean;
  isError: boolean;
  canRetry?: boolean;
  errorTitle?: string;
  errorDescription?: string;
  onRetry: () => void;
  refreshing?: boolean;
  onRefresh?: () => void;
  loadingSkeleton?: ReactNode;
  children: ReactNode;
  contentContainerClassName?: string;
}

export function StudentRecordLayout({
  title,
  subtitle,
  showBack = true,
  onBack,
  rightAction,
  isPending,
  isError,
  canRetry = true,
  errorTitle,
  errorDescription,
  onRetry,
  refreshing,
  onRefresh,
  loadingSkeleton,
  children,
  contentContainerClassName = "gap-five pb-[120px] px-four",
}: StudentRecordLayoutProps) {
  const { t } = useI18n();
  const insets = useSafeAreaInsets();
  const router = useRouter();

  const handleBack = onBack ?? (() => router.back());

  return (
    <View className="flex-1 bg-background">
      {showBack && (
        <Header
          floating
          title={title}
          subtitle={subtitle}
          showBack={true}
          onBack={handleBack}
          rightAction={rightAction}
        />
      )}

      <ScreenScrollView
        edges={
          showBack
            ? ["bottom", "left", "right"]
            : ["top", "bottom", "left", "right"]
        }
        refreshing={refreshing}
        onRefresh={onRefresh}
        contentContainerStyle={{
          width: "100%",
          maxWidth: 680,
          alignSelf: "center",
          paddingTop: showBack ? insets.top + FLOATING_HEADER_OFFSET : 12,
        }}
        scrollViewProps={{
          contentContainerClassName,
        }}
      >
        {isPending ? (
          (loadingSkeleton ?? (
            <View className="gap-four pt-two">
              <SkeletonStatsCard />
              <SkeletonList rows={4} />
            </View>
          ))
        ) : isError ? (
          <View className="flex-1 items-center justify-center py-twelve">
            <ErrorState
              title={errorTitle ?? t("common_error")}
              description={errorDescription}
              retryTitle={t("common_retry")}
              onRetry={canRetry ? onRetry : undefined}
            />
          </View>
        ) : (
          children
        )}
      </ScreenScrollView>
    </View>
  );
}
