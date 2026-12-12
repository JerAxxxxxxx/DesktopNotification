import { Lunar } from "lunar-typescript";
import type { WorkCountdown } from "./countdown";

// The order matches the six cells in festivals.png.
export const outfits = ["圣诞节", "春节", "端午节", "中秋节", "万圣节", "元旦"] as const;
export type Outfit = typeof outfits[number];

export function outfitOn(date: string): Outfit | undefined {
  const year = Number(date.slice(0, 4));
  const lunar = (month: number, day: number) => Lunar.fromYmd(year, month, day).getSolar().toYmd();
  const festivals: Record<Outfit, string> = {
    圣诞节: year + "-12-25",
    春节: lunar(1, 1),
    端午节: lunar(5, 5),
    中秋节: lunar(8, 15),
    万圣节: year + "-11-01",
    元旦: (year + 1) + "-01-01",
  };
  // Christmas itself takes precedence over the first day of the New Year outfit.
  if (Object.values(festivals).includes(date)) return;
  return outfits.find(name => {
    const days = (Date.parse(festivals[name]) - Date.parse(date)) / 86_400_000;
    return days > 0 && days <= 7;
  });
}

export const speechDuration = 4000;
export const speechInterval = 30 * 60_000;

export function petLine(clock: WorkCountdown, index: number, outfit?: Outfit) {
  const pick = (...lines: string[]) => lines[index % lines.length];
  if (clock.state === "dayOff") return pick("今天好好休息", "再睡五分钟", "出去晒晒太阳");
  if (clock.state === "overtime") {
    if (clock.value >= "02:00:00") return pick("很晚啦，早点回", "记得吃点东西");
    if (clock.value >= "01:00:00") return pick("加班满一小时啦", "伸个懒腰吧");
    return pick("辛苦啦", "我陪你收个尾");
  }
  if (clock.state === "soon") {
    return clock.value <= "00:05:00" ? "准备收工啦" : pick("快下班啦", "晚上吃什么呀");
  }
  if (outfit && index % 3 === 0) return outfit + "快到啦";
  return pick("喝口水吧", "看看窗外吧", "今天也陪着你", "肩膀放松点");
}
