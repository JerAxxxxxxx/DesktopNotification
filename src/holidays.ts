import dates from "./work-calendar.json" with { type: "json" };

export const holidayYear = Number(dates.lastDate.slice(0, 4));
const holidays = dates.holidays;

const dayMs = 86_400_000;
const beijingOffsetMs = 8 * 60 * 60 * 1000;
const dayNumber = (date: string) => Date.parse(date) / dayMs;

const calendar = holidays.map((holiday) => {
  const first = dayNumber(holiday.start);
  const last = dayNumber(holiday.end);
  return { holiday, first, last, duration: last - first + 1 };
});

const makeUpDays: Readonly<Record<string, string>> = dates.makeUpDays;
export const { firstDate, lastDate } = dates;
const lastCoveredDay = dayNumber(lastDate);
const beijingDay = (now: number) => Math.floor((now + beijingOffsetMs) / dayMs);
const isoDay = (day: number) => new Date(day * dayMs).toISOString().slice(0, 10);
export const beijingDate = (now: number) => isoDay(beijingDay(now));

function calendarDay(day: number) {
  const date = isoDay(day);
  if (date < firstDate || date > lastDate) return { date, kind: "unknown", name: "" } as const;
  if (makeUpDays[date]) return { date, kind: "makeup", name: makeUpDays[date] } as const;
  const match = calendar.find(({ first, last }) => first <= day && day <= last);
  if (match) return { date, kind: "holiday", name: match.holiday.name } as const;
  const weekday = new Date(day * dayMs).getUTCDay();
  if (weekday === 0 || weekday === 6) return { date, kind: "weekend", name: "周末" } as const;
  return { date, kind: "work", name: "工作日" } as const;
}

export function isHoliday(date: string) {
  return calendarDay(dayNumber(date)).kind === "holiday";
}

export function officialWorkday(date: string) {
  const { kind } = calendarDay(dayNumber(date));
  return kind === "unknown" ? undefined : kind === "work" || kind === "makeup";
}

export type PaydayRule = "fixed" | "earlier" | "later";

export function nextPayday(today: string, day: number, rule: PaydayRule) {
  if (!Number.isInteger(day) || day < 1 || day > 31) return null;
  const current = new Date(today);
  const year = current.getUTCFullYear();
  const month = current.getUTCMonth();
  // An adjacent month's nominal payday can move across a month or year boundary.
  for (let offset = -1; offset <= 2; offset++) {
    const first = Date.UTC(year, month + offset, 1) / dayMs;
    const last = Date.UTC(year, month + offset + 1, 0) / dayMs;
    let date = Math.min(first + day - 1, last);
    let estimated = false;
    if (rule !== "fixed") {
      while (true) {
        const work = officialWorkday(isoDay(date));
        const weekday = new Date(date * dayMs).getUTCDay();
        if (work === undefined) estimated = true;
        if (work ?? (weekday !== 0 && weekday !== 6)) break;
        date += rule === "later" ? 1 : -1;
      }
    }
    const daysUntil = date - dayNumber(today);
    if (daysUntil >= 0) return { date: isoDay(date), daysUntil, estimated };
  }
  return null;
}

export function monthCells(month: string) {
  const start = dayNumber(month + "-01");
  const mondayOffset = (new Date(start * dayMs).getUTCDay() + 6) % 7;
  return Array.from({ length: 42 }, (_, index) => calendarDay(start - mondayOffset + index));
}

export function getRestCountdown(now: number) {
  const today = beijingDay(now);
  if (today < dayNumber(firstDate)) return null;
  for (let day = today; day <= lastCoveredDay; day++) {
    const { date, kind, name } = calendarDay(day);
    if (kind === "holiday" || kind === "weekend") return { date, name, daysUntil: day - today };
  }
  return null;
}

export function restCaption({ daysUntil, name }: { daysUntil: number; name: string }) {
  const when = daysUntil === 0 ? "今天" : daysUntil === 1 ? "明天" : `${daysUntil} 天后`;
  return `${when} · ${name}`;
}

export function getHolidayCountdowns(now: number) {
  const today = beijingDay(now);
  return calendar
    .filter(({ last }) => last >= today)
    .map(({ holiday, first, duration }) => ({
      ...holiday,
      duration,
      status: today < first ? "upcoming" : "ongoing",
      daysUntil: Math.max(0, first - today),
    }));
}
