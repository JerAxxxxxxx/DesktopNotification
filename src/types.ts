export interface Settings {
  startTime: string;
  endTime: string;
  intervalMinutes: number;
  sedentaryMinutes: number;
  days: boolean[];
  followHolidayCalendar: boolean;
  message: string;
  sound: boolean;
  autostart: boolean;
}
export interface Snapshot {
  settings: Settings;
  countdownVisible: boolean;
  temporaryWorkDate: string | null;
  paused: boolean;
  phase: "scheduled" | "paused" | "dayOff" | "finished" | "due";
  nextAt: number | null;
  warning: string | null;
  configPath: string;
}
