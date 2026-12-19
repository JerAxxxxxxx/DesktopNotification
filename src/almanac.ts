import { Lunar, Solar } from "lunar-typescript";
import { outfits, type Outfit } from "./pets.ts";

export function festivalDates(year: number) {
  const lunar = (month: number, day: number) => Lunar.fromYmd(year, month, day).getSolar().toYmd();
  const festivals: Record<Outfit, string> = {
    圣诞节: year + "-12-25",
    春节: lunar(1, 1),
    端午节: lunar(5, 5),
    中秋节: lunar(8, 15),
    万圣节: year + "-11-01",
    元旦: (year + 1) + "-01-01",
  };
  return festivals;
}

export function outfitOn(date: string): Outfit | undefined {
  const festivals = festivalDates(Number(date.slice(0, 4)));
  // Christmas itself takes precedence over the first day of the New Year outfit.
  if (Object.values(festivals).includes(date)) return;
  return outfits.find(name => {
    const days = (Date.parse(festivals[name]) - Date.parse(date)) / 86_400_000;
    return days > 0 && days <= 7;
  });
}

const calendarFestivals = new Set([
  "情人节", "妇女节", "植树节", "愚人节", "青年节", "母亲节", "儿童节", "父亲节",
  "教师节", "万圣节前夜", "万圣节", "感恩节", "平安夜", "圣诞节",
]);

function fromCalendarDate(date: string) {
  const [year, month, day] = date.split("-").map(Number);
  return Solar.fromYmd(year, month, day).getLunar();
}

export function lunarDate(date: string) {
  const lunar = fromCalendarDate(date);
  const month = lunar.getMonthInChinese() + "月";
  const day = lunar.getDayInChinese();
  return {
    festivals: lunar.getSolar().getFestivals()
      .filter(name => calendarFestivals.has(name))
      .map(name => name === "感恩节" ? "感恩节（美国）" : name),
    solarTerm: lunar.getJieQi(),
    label: lunar.getDay() === 1 ? month : day,
    monthDay: month + day,
    full: lunar.getYearInGanZhi() + "年 " + month + day,
  };
}

export function dailyAlmanac(date: string) {
  const lunar = fromCalendarDate(date);
  return { yi: lunar.getDayYi(), ji: lunar.getDayJi() };
}
