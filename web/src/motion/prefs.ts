/**
 * Motion setting (§12.6.7, MG-2): "system" follows `prefers-reduced-motion` live;
 * "reduced" and "full" override it. Persisted in `localStorage` when available,
 * otherwise kept for the session only.
 */
import type { MotionPrefs } from "./engine";

export type MotionSetting = "system" | "reduced" | "full";

export const MOTION_SETTINGS: readonly MotionSetting[] = ["system", "reduced", "full"];

const KEY = "scopic.motion";

function isSetting(v: unknown): v is MotionSetting {
  return typeof v === "string" && (MOTION_SETTINGS as readonly string[]).includes(v);
}

let sessionValue: MotionSetting = "system";

export function loadMotionSetting(): MotionSetting {
  try {
    const v = window.localStorage.getItem(KEY);
    if (isSetting(v)) sessionValue = v;
  } catch {
    // Storage refused (sandbox, privacy mode): keep the session value.
  }
  return sessionValue;
}

export function saveMotionSetting(s: MotionSetting): void {
  sessionValue = s;
  try {
    if (s === "system") window.localStorage.removeItem(KEY);
    else window.localStorage.setItem(KEY, s);
  } catch {
    // Ephemeral: the setting lasts for this page only.
  }
}

export function systemReducedMotion(): boolean {
  return (
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}

export function resolveMotion(setting: MotionSetting, systemReduced: boolean): MotionPrefs {
  switch (setting) {
    case "reduced":
      return { reduced: true };
    case "full":
      return { reduced: false };
    case "system":
      return { reduced: systemReduced };
  }
}

/** Run `cb` whenever the system preference changes (no-op where unsupported). */
export function watchSystemMotion(cb: () => void): void {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") return;
  const mq = window.matchMedia("(prefers-reduced-motion: reduce)");
  if (typeof mq.addEventListener === "function") mq.addEventListener("change", cb);
}

/** Test hook. */
export function resetMotionSettingForTests(): void {
  sessionValue = "system";
}
