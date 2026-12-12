import { Solar } from "lunar-typescript";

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
