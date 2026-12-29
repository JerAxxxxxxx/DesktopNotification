// Share the Vue calendar's classifications and lunar calculations at build time.
import dates from "../../../src/work-calendar.json" with { type: "json" };
import { monthCells } from "../../../src/holidays.ts";
import { lunarDate, dailyAlmanac } from "../../../src/almanac.ts";

const iso = date => date.toISOString().slice(0,10);
const rustDate = s => "Date::from_ymd_opt(" + s.split("-").map(Number).join(",") + ").unwrap()";
const rows = [];
for (const cursor = new Date(dates.firstDate); iso(cursor) <= dates.lastDate; cursor.setUTCMonth(cursor.getUTCMonth()+1)) {
  const month = iso(cursor).slice(0,7);
  for (const {date, kind, name} of monthCells(month)) {
    if (kind === "unknown" || !date.startsWith(month)) continue;
    const {label, full:lunar, solarTerm:term, festivals} = lunarDate(date);
    const {yi,ji} = dailyAlmanac(date);
    const item = {kind,name,label,lunar,term,festivals:festivals.join("、"),good:yi.join("、"),avoid:ji.join("、")};
    rows.push("Day{" + Object.entries(item).map(([key,value])=>key+":"+JSON.stringify(value)).join(",") + "}");
  }
}
const size = 1 + (Date.parse(dates.lastDate)-Date.parse(dates.firstDate))/86400000;
if (rows.length !== size) throw Error("Offline calendar contains missing or duplicate days");
const spans = dates.holidays.map(({start,end,name})=>"("+rustDate(start)+","+rustDate(end)+","+JSON.stringify(name)+")");
console.log("pub const FIRST:Date="+rustDate(dates.firstDate)+";");
console.log("pub const LAST:Date="+rustDate(dates.lastDate)+";");
console.log("static HOLIDAYS:&[(Date,Date,&str)]=&["+spans.join(",")+"];");
console.log("static DAYS:&[Day]=&[\n"+rows.join(",\n")+"\n];");
