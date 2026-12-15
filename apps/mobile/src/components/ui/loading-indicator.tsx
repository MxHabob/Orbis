/**
 * @module @orbis/mobile/components/ui/loading-indicator
 *
 * Material 3 Expressive indeterminate loading indicator matching
 * `packages/ui/src/components/ui/loading-indicator/loading-indicator.svelte`:
 * - Single `<Svg>` + single `<Path>` (lightweight, zero 7-SVG stacking)
 * - Exact 7-shape silhouette sequence cycling every 650ms (4550ms total)
 * - Smooth UI-thread dual rotation (4666ms linear + 2600ms expressive quarter-turn)
 */

import React, { useEffect, useState } from "react";
import { View, type ViewStyle } from "react-native";
import Animated, {
  cancelAnimation,
  Easing,
  useAnimatedStyle,
  useReducedMotion,
  useSharedValue,
  withRepeat,
  withSequence,
  withTiming,
} from "react-native-reanimated";
import Svg, { Path } from "react-native-svg";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";

export type LoadingIndicatorSize = "sm" | "md" | "lg";

export interface LoadingIndicatorProps {
  size?: LoadingIndicatorSize | number;
  label?: string;
  color?: string;
  containerColor?: string;
  style?: ViewStyle;
}

const SIZE_MAP: Record<LoadingIndicatorSize, number> = {
  sm: 16,
  md: 48,
  lg: 64,
};

function silhouette(radius: (angle: number) => number): string {
  const points = Array.from({ length: 72 }, (_, index) => {
    const angle = (index * Math.PI) / 36;
    const distance = radius(angle);
    return [50 + distance * Math.cos(angle), 50 + distance * Math.sin(angle)];
  });
  const segments = points.map(([x, y], index) => {
    const [nextX, nextY] = points[(index + 1) % points.length]!;
    return `Q ${x.toFixed(2)} ${y.toFixed(2)} ${((x + nextX) / 2).toFixed(2)} ${((y + nextY) / 2).toFixed(2)}`;
  });
  const [lastX, lastY] = points[points.length - 1]!;
  const [firstX, firstY] = points[0]!;
  return `M ${((lastX + firstX) / 2).toFixed(2)} ${((lastY + firstY) / 2).toFixed(2)} ${segments.join(" ")} Z`;
}

function burst(radius: number, depth: number, points: number): string {
  return silhouette((angle) => radius + depth * Math.cos(angle * points));
}

const softBurst = burst(32, 4.5, 10);
const roundedSquare = silhouette((angle) => {
  const cosine = Math.cos(angle);
  const sine = Math.sin(angle);
  return 32 / (cosine ** 4 + sine ** 4) ** 0.25;
});
const oval = silhouette(
  (angle) => 1 / Math.hypot(Math.cos(angle) / 38, Math.sin(angle) / 27),
);

// Exact 7-shape sequence from packages/ui loading-indicator.svelte
const SHAPES: readonly string[] = [
  softBurst,
  burst(32, 5, 8),
  burst(32, 4, 6),
  roundedSquare,
  burst(32, 5, 4),
  burst(32, -4, 8),
  oval,
];

const SHAPE_INTERVAL_MS = 650; // 4550ms / 7 shapes
const TURN_EASE = Easing.bezier(0.2, 0, 0, 1);

export const LoadingIndicator = React.memo(function LoadingIndicator({
  size = "md",
  label,
  color,
  containerColor,
  style,
}: LoadingIndicatorProps) {
  const theme = useTheme();
  const { t } = useI18n();
  const reduceMotion = useReducedMotion();
  const [shapeIndex, setShapeIndex] = useState(0);

  const rotation = useSharedValue(0);
  const turn = useSharedValue(90);

  const dimension = typeof size === "number" ? size : SIZE_MAP[size];
  const shapeColor = color ?? theme.primaryForeground;
  const backgroundColor = containerColor ?? theme.primary;

  useEffect(() => {
    cancelAnimation(rotation);
    cancelAnimation(turn);

    if (reduceMotion) {
      rotation.value = 0;
      turn.value = 0;
      return;
    }

    rotation.value = 0;
    rotation.value = withRepeat(
      withTiming(360, { duration: 4666, easing: Easing.linear }),
      -1,
      false,
    );

    turn.value = 90;
    turn.value = withRepeat(
      withSequence(
        withTiming(180, { duration: 650, easing: TURN_EASE }),
        withTiming(270, { duration: 650, easing: TURN_EASE }),
        withTiming(360, { duration: 650, easing: TURN_EASE }),
        withTiming(450, { duration: 650, easing: TURN_EASE }),
      ),
      -1,
      false,
    );

    const interval = setInterval(() => {
      setShapeIndex((prev) => (prev + 1) % SHAPES.length);
    }, SHAPE_INTERVAL_MS);

    return () => {
      clearInterval(interval);
      cancelAnimation(rotation);
      cancelAnimation(turn);
    };
  }, [reduceMotion, rotation, turn]);

  const animatedStyle = useAnimatedStyle(() => ({
    transform: [{ rotate: `${rotation.value + turn.value}deg` }],
  }));

  const activePath = reduceMotion
    ? softBurst
    : (SHAPES[shapeIndex] ?? softBurst);

  return (
    <View
      accessible
      accessibilityRole="progressbar"
      accessibilityLabel={label ?? t("common_loading")}
      accessibilityLiveRegion="polite"
      accessibilityState={{ busy: true }}
      className="items-center justify-center overflow-hidden rounded-full"
      style={[
        {
          width: dimension,
          height: dimension,
          backgroundColor,
        },
        style,
      ]}
    >
      <Animated.View
        accessible={false}
        style={[{ width: "100%", height: "100%" }, animatedStyle]}
      >
        <Svg width="100%" height="100%" viewBox="0 0 100 100">
          <Path d={activePath} fill={shapeColor} />
        </Svg>
      </Animated.View>
    </View>
  );
});

LoadingIndicator.displayName = "LoadingIndicator";
