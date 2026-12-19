import assert from "node:assert/strict";
import test from "node:test";
import { getWorkCountdown, compactClockText } from "../src/countdown.ts";
import { petLine } from "../src/pets.ts";

const settings = {
  startTime: "18:00",
  days: [true, true, true, true, true, false, false],
};
const local = (day, hour, minute, second = 0, ms = 0) =>
  new Date(2026, 10, day, hour, minute, second, ms).getTime();

test("周五法定放假时，节前标记提前到连休前最后一个上班日", () => {
  const official = { ...settings, followHolidayCalendar: true };
  const at = (date, time = "12:00:00") => new Date(date + "T" + time).getTime();
  const thursday = at("2026-12-31");
  const eve = getWorkCountdown(official, thursday);
  assert.equal(eve.breakBadge, "节前");
  assert.equal(compactClockText(eve), "06:00:00");
  assert.match(petLine(eve, 0), /假/);
  const soon = getWorkCountdown(official, at("2027-02-04","17:59:59"));
  assert.equal(soon.breakBadge, "节前");
  assert.equal(soon.state, "soon");
  assert.doesNotMatch(petLine(soon, 0), /周五|周末/);
  assert.equal(getWorkCountdown(official, at("2026-09-30")).breakBadge, "节前");
  for (const now of [at("2026-12-30"), at("2026-12-31","11:59:59"),
    at("2026-12-31","18:00:00"), at("2027-01-01"), at("2027-05-06"), at("2027-06-08")]) {
    assert.equal(getWorkCountdown(official, now).breakBadge, undefined);
  }
  assert.equal(getWorkCountdown(settings, thursday).breakBadge, undefined);
  const fourDays = { ...settings, days: [true,true,true,true,false,false,false] };
  assert.equal(getWorkCountdown(fourDays, thursday).breakBadge, "节前");
  assert.equal(getWorkCountdown(fourDays, at("2026-12-24")).breakBadge, undefined);
  assert.equal(getWorkCountdown({ ...fourDays, days: [true,true,true,true,false,true,false] }, thursday).breakBadge, undefined);
  assert.equal(getWorkCountdown(official, at("2027-01-01"), "2027-01-01").breakBadge, "周五");
});

test("周五限定只在下午上班且明天休息时出现，计时和临时排班照常生效", () => {
  const at = (hour, minute = 0, second = 0) => local(20, hour, minute, second);
  const friday = getWorkCountdown(settings, at(12));
  assert.equal(friday.breakBadge, "周五");
  assert.equal(compactClockText(friday), "06:00:00");
  assert.match(petLine(friday, 0), /周末/);
  assert.equal(getWorkCountdown(settings, at(17,59,59)).breakBadge, "周五");
  for (const now of [at(11,59,59), at(18), local(19,14), local(21,14)]) {
    assert.ok(!getWorkCountdown(settings, now).breakBadge);
  }
  const fourDays = { ...settings, days: [true,true,true,true,false,false,false] };
  assert.ok(!getWorkCountdown(fourDays, at(12)).breakBadge);
  assert.equal(getWorkCountdown(fourDays, at(12), "2026-11-20").breakBadge, "周五");
  assert.ok(!getWorkCountdown({ ...settings, days: [true,true,true,true,true,true,false] }, at(12)).breakBadge);
  const beforeMakeup = new Date(2027,4,7,15).getTime();
  assert.ok(!getWorkCountdown({ ...settings, followHolidayCalendar: true }, beforeMakeup).breakBadge);
  assert.equal(getWorkCountdown(settings, beforeMakeup).breakBadge, "周五");
});

test("年度进度按保存的排班计算，周五下班才计入，周末不重复计入", async () => {
  const { workYear } = await import("../src/countdown.ts");
  const calendar = { ...settings, followHolidayCalendar: true };
  const before = workYear(calendar, "2026-12-11", false);
  assert.equal(before.completed, 233);
  assert.equal(before.remaining, 15);
  const after = workYear(calendar, "2026-12-11", true);
  assert.deepEqual(after, { total: 248, completed: 234, remaining: 14, estimated: false });
  assert.deepEqual(workYear(calendar, "2026-12-12", false), after);
  assert.equal(workYear(settings, "2026-12-12", false).total, 261);
});

test("年度进度计入调休和当天临时上班，跨年清零，缺少日历时按星期估算", async () => {
  const { workYear } = await import("../src/countdown.ts");
  const calendar = { ...settings, followHolidayCalendar: true };
  const may = workYear(calendar, "2027-05-08", false);
  assert.equal(workYear(calendar, "2027-05-08", true).completed, may.completed + 1);
  const extra = workYear(calendar, "2027-05-09", true, "2027-05-09");
  assert.equal(extra.total, may.total + 1);
  assert.equal(extra.completed, may.completed + 2);
  assert.equal(workYear(calendar, "2027-12-31", true).remaining, 0);
  const leap = { ...calendar, days: [false, true, false, false, false, false, false] };
  assert.deepEqual(workYear(leap, "2028-01-01", false),
    { total: 52, completed: 0, remaining: 52, estimated: true });
  assert.equal(workYear(leap, "2028-02-29", true).completed, 9);
});

test("只在实时跨过下班时间时触发到点彩蛋", async () => {
  const { crossedOffworkDate } = await import("../src/countdown.ts");
  assert.equal(crossedOffworkDate(local(18, 17, 59, 59), local(18, 18, 0, 0, 300), "18:00"), "2026-11-18");
  assert.equal(crossedOffworkDate(local(18, 18, 0), local(18, 18, 0, 1), "18:00"), undefined);
  assert.equal(crossedOffworkDate(local(18, 17, 59, 59), local(18, 18, 5), "18:00"), undefined);
  assert.equal(crossedOffworkDate(local(18, 18, 0, 1), local(18, 17, 59, 59), "18:00"), undefined);
  assert.equal(crossedOffworkDate(local(18, 23, 59, 59), local(19, 0, 0), "18:00"), undefined);
  assert.equal(crossedOffworkDate(local(18, 23, 59, 59), local(19, 0, 0), "00:00"), "2026-11-19");
});

test("悬停显示当天的下班时间，加班按完整分钟显示", async () => {
  const { clockCaption } = await import("../src/countdown.ts");
  const config = { ...settings, startTime: "18:30" };
  const caption = (hour, minute, second = 0) =>
    clockCaption(getWorkCountdown(config, local(18, hour, minute, second)), config.startTime);
  assert.equal(caption(18, 29), "今天 18:30 下班");
  assert.equal(caption(18, 30, 59), "已到下班时间 · 18:30");
  assert.equal(caption(18, 40), "从 18:30 起计 · 已加班 10 分钟");
  assert.equal(caption(19, 30), "从 18:30 起计 · 已加班 1 小时");
  assert.equal(caption(19, 40, 59), "从 18:30 起计 · 已加班 1 小时 10 分钟");
  assert.equal(clockCaption({ state: "dayOff" }, config.startTime), "今天休息");
});

test("floating clock keeps seconds visible before and after the overtime boundary", () => {
  const display = (hour, minute, second) =>
    compactClockText(getWorkCountdown(settings, local(18, hour, minute, second)));
  assert.equal(display(17, 0, 59), "00:59:01");
  assert.equal(display(17, 30, 0), "00:30:00");
  assert.equal(display(17, 59, 59), "00:00:01");
  assert.equal(display(18, 0, 0), "+00:00:00");
  assert.equal(display(18, 1, 59), "+00:01:59");
  assert.equal(compactClockText({ state: "dayOff" }), "休息日");
});

test("counts down to the configured local off-work time", () => {
  assert.deepEqual(getWorkCountdown(settings, local(18, 16, 57, 59)), {
    state: "counting",
    value: "01:02:01",
  });
  assert.deepEqual(
    getWorkCountdown({ ...settings, startTime: "17:30" }, local(18, 17, 29, 59, 950)),
    { state: "soon", value: "00:00:01" },
  );
});

test("highlights the last 30 minutes before the configured end time", () => {
  assert.deepEqual(getWorkCountdown(settings, local(18, 17, 29, 59)), {
    state: "counting",
    value: "00:30:01",
  });
  assert.deepEqual(getWorkCountdown(settings, local(18, 17, 30)), {
    state: "soon",
    value: "00:30:00",
  });
});

test("switches to overtime at the exact off-work time", () => {
  assert.deepEqual(getWorkCountdown(settings, local(18, 18, 0)), {
    state: "overtime",
    value: "00:00:00",
  });
  assert.deepEqual(getWorkCountdown(settings, local(18, 18, 0, 0, 999)), {
    state: "overtime",
    value: "00:00:00",
  });
});

test("keeps counting overtime after reminders end, until the next day", () => {
  assert.deepEqual(
    getWorkCountdown({ ...settings, endTime: "21:00" }, local(18, 23, 59, 23)),
    { state: "overtime", value: "05:59:23" },
  );
  assert.deepEqual(getWorkCountdown(settings, local(19, 0, 0)), {
    state: "counting",
    value: "18:00:00",
  });
});

test("shows day-off when today's weekday is disabled", () => {
  assert.deepEqual(getWorkCountdown(settings, local(21, 9, 0)), { state: "dayOff" });
  assert.deepEqual(getWorkCountdown(settings, local(21, 23, 0)), { state: "dayOff" });
});
test("法定调休与临时上班按当天生效，也能沿用按星期排班", () => {
  const standard = { startTime: "18:30", days: [true,true,true,true,true,false,false] };
  const official = { ...standard, followHolidayCalendar: true };
  const at = (month, day, year = 2027) => new Date(year, month - 1, day, 9).getTime();
  assert.equal(getWorkCountdown(standard, at(5,8)).state, "dayOff");
  assert.equal(getWorkCountdown(official, at(5,8)).state, "counting");
  assert.equal(getWorkCountdown(official, at(5,3)).state, "dayOff");
  assert.equal(getWorkCountdown(official, at(5,3), "2027-05-03").state, "counting");
  assert.equal(getWorkCountdown(official, at(5,4), "2027-05-03").state, "dayOff");
  assert.equal(getWorkCountdown(official, at(1,3,2028)).state, "counting");
});
