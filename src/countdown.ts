import { firstDate, isHoliday, lastDate, officialWorkday } from "./holidays.ts";
import type { Settings } from "./types";

export type WorkCountdown =
  | { state: "counting" | "soon" | "overtime"; value: string; breakBadge?: "周五" | "节前" }
  | { state: "dayOff"; breakBadge?: never };

export function compactClockText(clock: WorkCountdown): string {
  if (clock.state === "dayOff") return "休息日";
  return clock.state === "overtime" ? "+" + clock.value : clock.value;
}

export function clockCaption(clock: WorkCountdown, startTime: string): string {
  if (clock.state === "dayOff") return "今天休息";
  if (clock.state !== "overtime") return `今天 ${startTime} 下班`;
  const [hours, minutes] = clock.value.split(":").map(Number);
  const duration = [hours && `${hours} 小时`, minutes && `${minutes} 分钟`].filter(Boolean).join(" ");
  return duration ? `从 ${startTime} 起计 · 已加班 ${duration}` : `已到下班时间 · ${startTime}`;
}

export function localDateKey(date: Date) {
  return [date.getFullYear(), String(date.getMonth() + 1).padStart(2, "0"), String(date.getDate()).padStart(2, "0")].join("-");
}

function offworkTimestamp(date: Date, startTime: string) {
  const [hours, minutes] = startTime.split(":").map(Number);
  return date.setHours(hours, minutes, 0, 0);
}

export function crossedOffworkDate(previous: number, now: number, startTime: string) {
  // Tolerate an uneven one-second tick without replaying after a sleep or clock jump.
  if (now <= previous || now - previous > 2500) return;
  const date = new Date(now);
  const target = offworkTimestamp(date, startTime);
  if (previous < target && now >= target) return localDateKey(date);
}

export type Schedule = Pick<Settings, "days" | "followHolidayCalendar">;

function isWorkday(settings: Schedule, day: Date, date: string, temporaryWorkDate?: string | null) {
  const official = settings.followHolidayCalendar ? officialWorkday(date) : undefined;
  return date === temporaryWorkDate || (official ?? settings.days[(day.getDay() + 6) % 7]);
}

export function workYear(settings: Schedule, today: string, finished: boolean, temporaryWorkDate?: string | null) {
  const year = Number(today.slice(0, 4));
  const estimated = settings.followHolidayCalendar &&
    (year + "-01-01" < firstDate || year + "-12-31" > lastDate);
  let total = 0;
  let completed = 0;
  // Walk local dates at noon so clock changes do not shift the weekday.
  for (const day = new Date(year, 0, 1, 12); day.getFullYear() === year; day.setDate(day.getDate() + 1)) {
    const date = localDateKey(day);
    if (!isWorkday(settings, day, date, date === today ? temporaryWorkDate : null)) continue;
    total++;
    if (date < today || (date === today && finished)) completed++;
  }
  return { total, completed, remaining: total - completed, estimated };
}

// Today is already a working day. Only move Friday's badge when an official
// holiday covers Friday and the user's uninterrupted rest runs through Saturday.
function breakBadge(settings: Schedule, day: Date) {
  const weekday = day.getDay();
  if (day.getHours() < 12 || weekday < 1 || weekday > 5) return;
  day.setHours(12, 0, 0, 0);
  for (let next = weekday + 1; next <= 6; next++) {
    day.setDate(day.getDate() + 1);
    const date = localDateKey(day);
    if (isWorkday(settings, day, date) || (next === 5 && !isHoliday(date))) return;
  }
  return weekday === 5 ? "周五" : "节前";
}

export function getWorkCountdown(
  settings: Schedule & Pick<Settings, "startTime">,
  now: number,
  temporaryWorkDate?: string | null,
): WorkCountdown {
  const target = new Date(now);
  const date = localDateKey(target);
  if (!isWorkday(settings, target, date, temporaryWorkDate)) return { state: "dayOff" };

  const delta = offworkTimestamp(target, settings.startTime) - now;
  const state = delta <= 0 ? "overtime" : delta <= 30 * 60_000 ? "soon" : "counting";
  const seconds = delta > 0 ? Math.ceil(delta / 1000) : Math.floor(-delta / 1000);

  const value = [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, seconds % 60]
    .map((part) => String(part).padStart(2, "0"))
    .join(":");
  const badge = delta > 0 && breakBadge(settings, new Date(now));
  return badge ? { state, value, breakBadge: badge } : { state, value };
}
