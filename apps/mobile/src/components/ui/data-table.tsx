/**
 * @module @orbis/mobile/components/ui/data-table
 *
 * Reusable, responsive mobile DataTable component for Orbis Mobile.
 * Supports typed columns, custom cell renderers, row press actions,
 * and automatic horizontal scrolling for wide datasets.
 */

import React from "react";
import { Pressable, ScrollView, View } from "react-native";
import { Divider } from "@/components/layout/divider";
import { Text } from "@/components/ui/text";

export interface DataTableColumn<T> {
  key: string;
  title: string;
  width?: number;
  flex?: number;
  align?: "left" | "center" | "right";
  render: (item: T, index: number) => React.ReactNode;
}

export interface DataTableProps<T> {
  data: readonly T[];
  columns: readonly DataTableColumn<T>[];
  keyExtractor: (item: T, index: number) => string;
  onRowPress?: (item: T, index: number) => void;
  horizontalScroll?: boolean;
  emptyComponent?: React.ReactNode;
}

export function DataTable<T>({
  data,
  columns,
  keyExtractor,
  onRowPress,
  horizontalScroll = false,
  emptyComponent,
}: DataTableProps<T>) {
  if (data.length === 0 && emptyComponent) {
    return <>{emptyComponent}</>;
  }

  const tableContent = (
    <View className="w-full overflow-hidden rounded-md border border-border bg-card">
      {/* Header Row */}
      <View className="min-h-10 flex-row items-center bg-muted/50 px-three py-two">
        {columns.map((col) => (
          <View
            key={col.key}
            style={[col.width ? { width: col.width } : { flex: col.flex ?? 1 }]}
            className="px-one"
          >
            <Text
              numberOfLines={1}
              className={`text-xs font-semibold text-muted-foreground ${
                col.align === "center"
                  ? "text-center"
                  : col.align === "right"
                    ? "text-right"
                    : ""
              }`}
            >
              {col.title}
            </Text>
          </View>
        ))}
      </View>

      {/* Body Rows */}
      {data.map((item, rowIndex) => {
        const rowKey = keyExtractor(item, rowIndex);
        const rowInner = (
          <View className="min-h-12 flex-row items-center px-three py-2.5">
            {columns.map((col) => (
              <View
                key={col.key}
                style={[
                  col.width ? { width: col.width } : { flex: col.flex ?? 1 },
                ]}
                className="px-one"
              >
                {col.render(item, rowIndex)}
              </View>
            ))}
          </View>
        );

        return (
          <React.Fragment key={rowKey}>
            <Divider />
            {onRowPress ? (
              <Pressable
                accessibilityRole="button"
                onPress={() => onRowPress(item, rowIndex)}
                className="active:bg-muted/60"
              >
                {rowInner}
              </Pressable>
            ) : (
              rowInner
            )}
          </React.Fragment>
        );
      })}
    </View>
  );

  if (horizontalScroll) {
    return (
      <ScrollView horizontal showsHorizontalScrollIndicator={false}>
        {tableContent}
      </ScrollView>
    );
  }

  return tableContent;
}
