import type { WorkCountdown } from "./countdown";

// The order matches the six cells in festivals.png.
export const outfits = ["圣诞节", "春节", "端午节", "中秋节", "万圣节", "元旦"] as const;
export type Outfit = typeof outfits[number];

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
