import assert from "node:assert/strict";
import test from "node:test";
import * as game from "../src/freeThrows.ts";

test("力量往返变化，绿色区间的两个端点都算命中", () => {
  assert.equal(game.powerAt(0), 0);
  assert.equal(game.powerAt(1000), 1);
  assert.equal(game.powerAt(1600), 0.4);
  assert.equal(game.powerAt(2000), 0);
  for (const rim of [68, 76, 84]) {
    const [low, high] = game.target(rim);
    assert.equal(game.shoot(low, rim).result, "中");
    assert.equal(game.shoot(high, rim).result, "中");
    assert.equal(game.shoot(low - .01, rim).result, "轻了");
    assert.equal(game.shoot(high + .01, rim).result, "重了");
  }
});

test("连中可跨局，失手保留纪录，跨日重置", () => {
  let record;
  for (let i = 0; i < 4; i++) record = game.score(record, "2026-12-06", true);
  assert.deepEqual(record, { date: "2026-12-06", streak: 4, best: 4 });
  assert.deepEqual(game.score(record, record.date, false), { date: record.date, streak: 0, best: 4 });
  assert.deepEqual(game.score(record, "2026-12-07", true), { date: "2026-12-07", streak: 1, best: 1 });
});
