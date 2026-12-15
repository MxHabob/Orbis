/**
 * @module @orbis/mobile/hooks/use-shake-to-report
 *
 * Lightweight Accelerometer shake detector for opening Help & Support.
 * Safely no-ops if the native Accelerometer module is unavailable.
 */

import { Accelerometer } from "expo-sensors";
import { useEffect, useRef } from "react";
import { Platform } from "react-native";

const SHAKE_THRESHOLD_G = 2.25;
const SHAKE_WINDOW_MS = 600;
const COOLDOWN_MS = 2500;

export function useShakeToReport(onShake: () => void, enabled = true) {
  const onShakeRef = useRef(onShake);

  useEffect(() => {
    onShakeRef.current = onShake;
  }, [onShake]);

  useEffect(() => {
    if (!enabled || Platform.OS === "web") return;

    let mounted = true;
    let subscription: { remove: () => void } | null = null;
    let lastPeakTime = 0;
    let lastTriggerTime = 0;

    async function startListening() {
      try {
        const available = await Accelerometer.isAvailableAsync();
        if (!available || !mounted) return;

        Accelerometer.setUpdateInterval(120);
        subscription = Accelerometer.addListener(({ x, y, z }) => {
          const magnitude = Math.sqrt(x * x + y * y + z * z);
          if (magnitude < SHAKE_THRESHOLD_G) return;

          const now = Date.now();
          if (now - lastTriggerTime < COOLDOWN_MS) return;

          if (now - lastPeakTime <= SHAKE_WINDOW_MS) {
            lastTriggerTime = now;
            lastPeakTime = 0;
            onShakeRef.current();
          } else {
            lastPeakTime = now;
          }
        });
      } catch {
        // Native Accelerometer module unavailable in older dev client — safe no-op
      }
    }

    void startListening();

    return () => {
      mounted = false;
      subscription?.remove();
    };
  }, [enabled]);
}
