export interface Settings {
  startTime: string;
  endTime: string;
  intervalMinutes: number;
  sedentaryMinutes: number;
  smartBreaks: boolean;
  wrapMinutes: number;
  days: boolean[];
  followHolidayCalendar: boolean;
  message: string;
  sound: boolean;
  autostart: boolean;
}
export interface CountdownAppearance {
  skin: "classic" | "cat" | "dog" | "chick" | "dragon";
  motion: boolean;
  edgePeek: boolean;
  holidayOutfit: boolean;
  speech: boolean;
}

export interface Snapshot {
  sedentaryAt: number | null;
  sedentarySnoozed: boolean;
  sedentaryIdle: boolean;
  doubleClickMs: number;
  settings: Settings;
  countdownVisible: boolean;
  countdownAppearance: CountdownAppearance;
  temporaryWorkDate: string | null;
  paused: boolean;
  phase: "scheduled" | "paused" | "dayOff" | "finished" | "due";
  nextAt: number | null;
  warning: string | null;
  configPath: string;
}

export const chickMoves = [
  { action: "dribble", label: "胯下运球" },
  { action: "dance", label: "背带裤舞" },
  { action: "rap", label: "唱跳 Rap" },
  { action: "spin", label: "指尖转球" },
] as const;
export type ChickAction = typeof chickMoves[number]["action"];
export type PetPlayback = { action: "celebrate" | ChickAction };
