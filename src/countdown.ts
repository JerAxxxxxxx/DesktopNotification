import { officialWorkday } from "./holidays.ts";
import type { Settings } from "./types";

type WorkCountdown =
  | { state: "counting" | "soon" | "overtime"; value: string }
  | { state: "dayOff" };

export function compactClockText(clock: WorkCountdown): string {
  if (clock.state === "dayOff") return "休息日";
  return clock.state === "overtime" ? "+" + clock.value : clock.value;
}

export function localDateKey(date: Date) {
  return [date.getFullYear(), String(date.getMonth() + 1).padStart(2, "0"), String(date.getDate()).padStart(2, "0")].join("-");
}

export function getWorkCountdown(
  settings: Pick<Settings, "startTime" | "days" | "followHolidayCalendar">,
  now: number,
  temporaryWorkDate?: string | null,
): WorkCountdown {
  const target = new Date(now);
  const date = localDateKey(target);
  const official = settings.followHolidayCalendar ? officialWorkday(date) : undefined;
  if (date !== temporaryWorkDate && !(official ?? settings.days[(target.getDay() + 6) % 7])) return { state: "dayOff" };

  const hours = Number(settings.startTime.slice(0, 2));
  const minutes = Number(settings.startTime.slice(3, 5));
  const delta = target.setHours(hours, minutes, 0, 0) - now;
  const state = delta <= 0 ? "overtime" : delta <= 30 * 60_000 ? "soon" : "counting";
  const seconds = delta > 0 ? Math.ceil(delta / 1000) : Math.floor(-delta / 1000);

  const value = [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, seconds % 60]
    .map((part) => String(part).padStart(2, "0"))
    .join(":");
  return { state, value };
}
