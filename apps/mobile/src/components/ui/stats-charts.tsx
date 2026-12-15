/**
 * @module @orbis/mobile/components/ui/stats-charts
 *
 * Lightweight, theme-aware SVG statistics components (Ring & Bar charts)
 * for Orbis Mobile dashboards, attendance summaries, and academic analytics.
 */

import React from "react";
import { View } from "react-native";
import Svg, { Circle, Line, Polygon } from "react-native-svg";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";

export interface StatsRingLegendItem {
  label: string;
  value?: string | number;
  color: string;
}

export interface StatsRingChartProps {
  percentage: number;
  size?: number;
  strokeWidth?: number;
  color?: string;
  trackColor?: string;
  centerLabel?: string;
  centerSublabel?: string;
  legend?: readonly StatsRingLegendItem[];
}

export function StatsRingChart({
  percentage,
  size = 104,
  strokeWidth = 9,
  color,
  trackColor,
  centerLabel,
  centerSublabel,
  legend,
}: StatsRingChartProps) {
  const theme = useTheme();
  const clamped = Math.max(0, Math.min(100, percentage));
  const radius = (size - strokeWidth) / 2;
  const circumference = 2 * Math.PI * radius;
  const dashOffset = circumference - (clamped / 100) * circumference;

  const activeColor = color ?? theme.primary;
  const bgTrackColor = trackColor ?? theme.muted;

  return (
    <View className="flex-row items-center gap-five">
      <View
        style={{ width: size, height: size }}
        className="items-center justify-center"
      >
        <Svg width={size} height={size}>
          <Circle
            cx={size / 2}
            cy={size / 2}
            r={radius}
            stroke={bgTrackColor}
            strokeWidth={strokeWidth}
            fill="none"
          />
          <Circle
            cx={size / 2}
            cy={size / 2}
            r={radius}
            stroke={activeColor}
            strokeWidth={strokeWidth}
            strokeDasharray={`${circumference} ${circumference}`}
            strokeDashoffset={dashOffset}
            strokeLinecap="round"
            fill="none"
            rotation={-90}
            origin={`${size / 2}, ${size / 2}`}
          />
        </Svg>
        <View className="absolute items-center justify-center">
          <Text className="text-center text-base font-bold text-foreground">
            {centerLabel ?? `${Math.round(clamped)}%`}
          </Text>
          {centerSublabel ? (
            <Text className="text-center text-xs font-medium text-muted-foreground">
              {centerSublabel}
            </Text>
          ) : null}
        </View>
      </View>

      {legend && legend.length > 0 ? (
        <View className="flex-1 gap-two">
          {legend.map((item) => (
            <View
              key={item.label}
              className="flex-row items-center justify-between gap-two"
            >
              <View className="flex-row items-center gap-two">
                <View
                  className="h-2.5 w-2.5 rounded-full"
                  style={{ backgroundColor: item.color }}
                />
                <Text className="text-xs font-medium text-muted-foreground">
                  {item.label}
                </Text>
              </View>
              {item.value !== undefined ? (
                <Text className="text-xs font-semibold text-foreground">
                  {item.value}
                </Text>
              ) : null}
            </View>
          ))}
        </View>
      ) : null}
    </View>
  );
}

export interface StatsBarItem {
  label: string;
  value: number;
  maxValue?: number;
  color?: string;
}

export interface StatsBarChartProps {
  items: readonly StatsBarItem[];
  height?: number;
}

export interface StatsRadarDatum {
  label: string;
  value: number;
  displayValue?: string;
}

export interface StatsRadarChartProps {
  data: readonly StatsRadarDatum[];
  size?: number;
  color?: string;
}

export function StatsRadarChart({
  data,
  size = 220,
  color,
}: StatsRadarChartProps) {
  const theme = useTheme();
  const activeColor = color ?? theme.primary;
  const count = data.length;
  if (count < 3) return null;

  const cx = size / 2;
  const cy = size / 2;
  const maxR = size * 0.34;
  const rings = [0.25, 0.5, 0.75, 1];

  const pointAt = (index: number, ratio: number) => {
    const angle = -Math.PI / 2 + (index * 2 * Math.PI) / count;
    const r = maxR * Math.max(0.05, Math.min(1, ratio));
    return {
      x: cx + r * Math.cos(angle),
      y: cy + r * Math.sin(angle),
    };
  };

  const dataPoints = data.map((d, i) => pointAt(i, d.value / 100));
  const polygonStr = dataPoints.map((p) => `${p.x},${p.y}`).join(" ");

  return (
    <View className="w-full items-center gap-3">
      <Svg width={size} height={size}>
        {rings.map((ring) => {
          const pts = data
            .map((_, i) => {
              const p = pointAt(i, ring);
              return `${p.x},${p.y}`;
            })
            .join(" ");
          return (
            <Polygon
              key={ring}
              points={pts}
              fill="none"
              stroke={theme.border}
              strokeWidth={1}
              strokeOpacity={0.7}
            />
          );
        })}

        {data.map((_, i) => {
          const outer = pointAt(i, 1);
          return (
            <Line
              key={i}
              x1={cx}
              y1={cy}
              x2={outer.x}
              y2={outer.y}
              stroke={theme.border}
              strokeWidth={1}
              strokeOpacity={0.6}
            />
          );
        })}

        <Polygon
          points={polygonStr}
          fill={activeColor}
          fillOpacity={0.22}
          stroke={activeColor}
          strokeWidth={2}
        />

        {dataPoints.map((p, i) => (
          <Circle key={i} cx={p.x} cy={p.y} r={3.5} fill={activeColor} />
        ))}
      </Svg>

      <View className="w-full flex-row flex-wrap gap-2">
        {data.map((d) => (
          <View
            key={d.label}
            className="min-w-[46%] flex-1 flex-row items-center justify-between rounded-md border border-border/60 bg-background px-2.5 py-1.5"
          >
            <Text
              numberOfLines={1}
              className="shrink text-xs text-muted-foreground"
            >
              {d.label}
            </Text>
            <Text className="font-mono text-xs font-bold text-foreground">
              {d.displayValue ?? `${Math.round(d.value)}%`}
            </Text>
          </View>
        ))}
      </View>
    </View>
  );
}

export function StatsBarChart({ items, height = 112 }: StatsBarChartProps) {
  const theme = useTheme();
  const maxVal = Math.max(
    1,
    ...items.map((item) => item.maxValue ?? item.value),
  );

  return (
    <View className="w-full gap-two">
      <View
        className="flex-row items-end justify-between gap-two px-one"
        style={{ height }}
      >
        {items.map((item) => {
          const ratio = Math.max(0.06, Math.min(1, item.value / maxVal));
          const barHeight = Math.round(ratio * (height - 20));
          return (
            <View
              key={item.label}
              className="flex-1 items-center justify-end gap-1"
            >
              <Text className="text-xs font-semibold text-muted-foreground">
                {item.value}
              </Text>
              <View
                className="w-full max-w-[26px] rounded-t-md"
                style={{
                  height: barHeight,
                  backgroundColor: item.color ?? theme.primary,
                }}
              />
            </View>
          );
        })}
      </View>
      <View className="flex-row items-center justify-between gap-two px-one">
        {items.map((item) => (
          <Text
            key={item.label}
            numberOfLines={1}
            className="flex-1 text-center text-xs font-medium text-muted-foreground"
          >
            {item.label}
          </Text>
        ))}
      </View>
    </View>
  );
}
