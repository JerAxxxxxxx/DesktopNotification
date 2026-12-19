import type { Settings } from "./types";

export const defaultSettings: Settings = {
  startTime: "18:30",
  endTime: "23:00",
  intervalMinutes: 10,
  sedentaryMinutes: 45,
  smartBreaks: true,
  wrapMinutes: 0,
  followHolidayCalendar: false,
  days: [true, true, true, true, true, false, false],
  message: "今天也辛苦了，收拾一下，准备下班吧。",
  sound: true,
  autostart: false,
};
