export interface DailyRecord {
  date: string;
  streak: number;
  best: number;
}

export function powerAt(elapsed: number) {
  return 1 - Math.abs(elapsed % 2000 - 1000) / 1000;
}

// Horizontal position at rim height. The ball center has 4px clearance either way.
const shortest = 50;
const range = 44;

export function target(rim: number) {
  return [(rim - shortest - 4) / range, (rim - shortest + 4) / range];
}

export function shoot(power: number, rim: number) {
  const [low, high] = target(rim);
  const result = power < low ? "轻了" : power > high ? "重了" : "中";
  return { result, x: shortest + range * power };
}

export function score(previous: DailyRecord | undefined, date: string, hit: boolean): DailyRecord {
  const today = previous?.date === date ? previous : undefined;
  const streak = hit ? (today?.streak ?? 0) + 1 : 0;
  return { date, streak, best: Math.max(today?.best ?? 0, streak) };
}
