import { Solar } from "lunar-typescript";

function fromCalendarDate(date: string) {
  const [year, month, day] = date.split("-").map(Number);
  return Solar.fromYmd(year, month, day).getLunar();
}

export function lunarDate(date: string) {
  const lunar = fromCalendarDate(date);
  const month = lunar.getMonthInChinese() + "月";
  const day = lunar.getDayInChinese();
  return {
    solarTerm: lunar.getJieQi(),
    label: lunar.getDay() === 1 ? month : day,
    full: lunar.getYearInGanZhi() + "年 " + month + day,
  };
}

export function dailyAlmanac(date: string) {
  const lunar = fromCalendarDate(date);
  return { yi: lunar.getDayYi(), ji: lunar.getDayJi() };
}
