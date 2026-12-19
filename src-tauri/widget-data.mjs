// Derive the offline date table from the same calendar as the Vue preview.
import { festivalDates } from "../src/almanac.ts";
import { outfits } from "../src/pets.ts";

const rows = [];
for (let year = 1901; year <= 2100; year++) {
  const dates = festivalDates(year);
  rows.push(outfits.map(name => Number(dates[name].slice(5).replace("-", ""))));
}
console.log("const FESTIVALS: [[u16; 6]; 200] = " + JSON.stringify(rows) + ";");
console.log("const NAMES: [&str; 6] = " + JSON.stringify(outfits) + ";");
