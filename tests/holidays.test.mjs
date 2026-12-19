import assert from "node:assert/strict";
import test from "node:test";
import { getHolidayCountdowns, getRestCountdown, restCaption } from "../src/holidays.ts";

const at = (value) => new Date(value).getTime();

test("公共日历显示日期和节名，不替个人排班判断是否休息", () => {
  const caption = date => restCaption(getRestCountdown(at(date)));
  assert.equal(caption("2027-01-01"), "今天 · 元旦");
  assert.equal(caption("2027-05-08"), "明天 · 周末");
  assert.equal(caption("2026-04-27"), "4 天后 · 劳动节");
});

test("节前七个自然日试装，节日当天恢复，圣诞当天优先休息", async () => {
  const { outfitOn } = await import("../src/almanac.ts");
  for (const [start, end, theme] of [
    ["2026-12-18", "2026-12-25", "圣诞节"],
    ["2027-01-30", "2027-02-06", "春节"],
    ["2027-06-02", "2027-06-09", "端午节"],
    ["2027-09-08", "2027-09-15", "中秋节"],
    ["2027-10-25", "2027-11-01", "万圣节"],
  ]) {
    const day = n => new Date(Date.parse(start) + n * 86400000).toISOString().slice(0, 10);
    assert.equal(outfitOn(day(-1)), undefined);
    for (let i = 0; i < 7; i++) assert.equal(outfitOn(day(i)), theme);
    assert.equal(outfitOn(end), undefined);
  }
  assert.equal(outfitOn("2026-12-26"), "元旦");
  assert.equal(outfitOn("2026-12-31"), "元旦");
  assert.equal(outfitOn("2027-01-01"), undefined);
});

test("气泡按计时阶段选词，区分临近下班、加班和休息日", async () => {
  const { petLine } = await import("../src/pets.ts");
  assert.match(petLine({ state: "soon", value: "00:04:59" }, 0), /收工/);
  assert.match(petLine({ state: "overtime", value: "01:10:00" }, 0), /一小时/);
  assert.match(petLine({ state: "dayOff" }, 0), /休息/);
  assert.notEqual(petLine({ state: "counting", value: "01:30:00" }, 0),
    petLine({ state: "counting", value: "01:00:00" }, 1));
});

test("发薪日覆盖短月、跨年、顺延上月工资、补班与未收录年份", async () => {
  const { nextPayday } = await import("../src/holidays.ts");
  const pay = (date, day, rule) => nextPayday(date, day, rule);
  assert.equal(pay("2027-02-25", 31, "fixed").date, "2027-02-28");
  assert.equal(pay("2028-02-28", 31, "fixed").date, "2028-02-29");
  assert.equal(pay("2026-12-30", 1, "earlier").date, "2026-12-31");
  assert.equal(pay("2027-05-02", 30, "later").date, "2027-05-31");
  assert.equal(pay("2026-11-01", 31, "later").date, "2026-11-02");
  assert.equal(pay("2027-05-08", 8, "later").daysUntil, 0);
  assert.equal(pay("2027-02-05", 10, "later").date, "2027-02-14");
  assert.equal(pay("2028-01-01", 1, "later").estimated, true);
  assert.equal(pay("2028-01-01", 1, "fixed").estimated, false);
  assert.equal(pay("2027-05-08", 0, "fixed"), null);
});

test("元旦倒计时按北京时间跨年，与电脑时区或当前秒数无关", () => {
  const before = getHolidayCountdowns(at("2026-12-31T15:59:59Z"))[0];
  assert.equal(before.name, "元旦");
  assert.deepEqual([before.status, before.daysUntil], ["upcoming", 1]);
  const on = getHolidayCountdowns(at("2026-12-31T16:00:00Z"))[0];
  assert.deepEqual([on.status, on.daysUntil], ["ongoing", 0]);
});

test("春节倒数到放假首日，假期末日仍显示放假中", () => {
  const spring = (value) => getHolidayCountdowns(at(value)).find((item) => item.name === "春节");
  const before = spring("2027-02-04T23:30:00+08:00");
  assert.deepEqual([before.status, before.daysUntil, before.duration], ["upcoming", 1, 9]);
  assert.equal(spring("2027-02-13T23:59:59+08:00").status, "ongoing");
  assert.equal(spring("2027-02-14T00:00:00+08:00"), undefined);
});

test("已有年份数据到期后不会拿旧日期计算下一年倒计时", () => {
  const rows = getHolidayCountdowns(at("2028-01-01T00:00:00+08:00"));
  assert.deepEqual(rows, []);
});

test("假期列表从今天起按时间顺序跨年展示", () => {
  const from = date => getHolidayCountdowns(at(date + "T12:00:00+08:00"));
  const autumn = from("2026-10-07");
  assert.deepEqual(autumn.slice(0, 2).map(row => row.start), ["2026-10-01", "2027-01-01"]);
  assert.equal(autumn[0].status, "ongoing");
  const november = from("2026-11-30");
  assert.equal(november.length, 7);
  assert.deepEqual(november.slice(0, 2).map(row => row.name), ["元旦", "春节"]);
  assert.equal(november[0].daysUntil, 32);
});

test("最近休息日按实际日历跳过补班，周末与假期重合时只返回节名", () => {
  for (const [date, expectedDate, name, daysUntil] of [
    ["2026-11-30", "2026-12-05", "周末", 5],
    ["2026-12-31", "2027-01-01", "元旦", 1],
    ["2027-01-31", "2027-02-05", "春节", 5],
    ["2027-02-14", "2027-02-20", "周末", 6],
    ["2027-05-01", "2027-05-01", "劳动节", 0],
    ["2027-05-07", "2027-05-09", "周末", 2],
    ["2027-05-08", "2027-05-09", "周末", 1],
    ["2027-05-09", "2027-05-09", "周末", 0],
    ["2027-06-08", "2027-06-09", "端午节", 1],
    ["2027-09-26", "2027-10-01", "国庆节", 5],
    ["2027-10-09", "2027-10-10", "周末", 1],
  ]) {
    assert.deepEqual(getRestCountdown(at(date + "T00:00:00+08:00")), {date: expectedDate, name, daysUntil});
  }
  assert.equal(getRestCountdown(at("2027-05-08T15:59:59Z")).daysUntil, 1);
  assert.equal(getRestCountdown(at("2027-05-08T16:00:00Z")).daysUntil, 0);
  assert.equal(getRestCountdown(at("2027-12-31T12:00:00+08:00")), null);
});
test("五月月历从周一排起，休、班和普通双休互斥", async () => {
  const { monthCells } = await import("../src/holidays.ts");
  const cells = monthCells("2027-05");
  assert.equal(cells.length, 42);
  assert.equal(cells[0].date, "2027-04-26");
  assert.equal(cells.at(-1).date, "2027-06-06");
  const on = date => cells.find(cell => cell.date === "2027-05-" + date);
  assert.equal(on("01").name, "劳动节");
  assert.equal(on("05").kind, "holiday");
  assert.equal(on("06").kind, "work");
  assert.equal(on("08").kind, "makeup");
  assert.equal(on("08").name, "劳动节");
  assert.equal(on("09").kind, "weekend");
  assert.equal(monthCells("2026-01")[0].kind, "unknown");

});
test("农历月初显示月份，春节切年并保留闰月", async () => {
  const { lunarDate } = await import("../src/almanac.ts");
  assert.equal(lunarDate("2027-02-05").full, "丙午年 腊月廿九");
  assert.deepEqual(lunarDate("2027-02-06"), { label: "正月", monthDay: "正月初一", full: "丁未年 正月初一", solarTerm: "", festivals: [] });
  assert.equal(lunarDate("2027-02-07").label, "初二");
  assert.deepEqual(lunarDate("2025-07-25"), { label: "闰六月", monthDay: "闰六月初一", full: "乙巳年 闰六月初一", solarTerm: "", festivals: [] });
});

test("2027 年只有节气当天返回对应名称（香港天文台公农历对照表）", async () => {
  const { lunarDate } = await import("../src/almanac.ts");
  const expected = [
    "01-05 小寒", "01-20 大寒", "02-04 立春", "02-19 雨水", "03-06 惊蛰", "03-21 春分",
    "04-05 清明", "04-20 谷雨", "05-06 立夏", "05-21 小满", "06-06 芒种", "06-21 夏至",
    "07-07 小暑", "07-23 大暑", "08-08 立秋", "08-23 处暑", "09-08 白露", "09-23 秋分",
    "10-08 寒露", "10-23 霜降", "11-07 立冬", "11-22 小雪", "12-07 大雪", "12-22 冬至",
  ];
  const actual = [];
  for (let day = Date.UTC(2027, 0, 1); day < Date.UTC(2028, 0, 1); day += 86_400_000) {
    const date = new Date(day).toISOString().slice(0, 10);
    const { solarTerm } = lunarDate(date);
    if (solarTerm) actual.push(date.slice(5) + " " + solarTerm);
  }
  assert.deepEqual(actual, expected);
});

test("黄历按所选公历日期返回当日宜忌", async () => {
  const { dailyAlmanac } = await import("../src/almanac.ts");
  assert.ok(dailyAlmanac("2027-05-08").yi.includes("沐浴"));
  assert.deepEqual(dailyAlmanac("2027-05-08").ji, ["诸事不宜"]);
  assert.deepEqual(dailyAlmanac("2027-02-05").ji, ["无"]);
});

test("常见节日按公历或当月星期计算，普通日期留空", async () => {
  const { lunarDate } = await import("../src/almanac.ts");
  for (const [date, expected] of [
    ["2026-12-24", ["平安夜"]], ["2026-12-25", ["圣诞节"]], ["2026-12-26", []],
    ["2026-05-10", ["母亲节"]], ["2027-05-09", ["母亲节"]], ["2027-05-10", []],
    ["2026-06-21", ["父亲节"]], ["2027-06-20", ["父亲节"]],
    ["2027-11-25", ["感恩节（美国）"]], ["2027-02-14", ["情人节"]],
  ]) assert.deepEqual(lunarDate(date).festivals, expected, date);
  assert.equal(lunarDate("2026-06-21").solarTerm, "夏至");
});
