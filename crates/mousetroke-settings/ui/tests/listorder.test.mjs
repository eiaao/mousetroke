import assert from "node:assert/strict";
import { after, test } from "node:test";
import { createServer } from "vite";

// 手势列表的排序与手动调整顺序（#170）。
const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const o = await server.ssrLoadModule("/src/listOrder.ts");

const press = (button) => ({ type: "press", key: `mouse:${button}` });
const trace = (...points) => ({ type: "trace", points });
const UP = [0, 50, 0, 0];
const DOWN = [0, 0, 0, 50];
const RIGHT = [0, 0, 50, 0];
const bind = (name, pattern, extra = {}) => ({ uiId: name, name, pattern, action: { type: "key_sequence", keys: "" }, execute_on_match: false, hide_label: false, secured: false, ...extra });
const rows = (list) => list.map((b, i) => ({ b, i }));
const names = (r) => r.map((x) => x.b.name);
const opts = { name: (b) => b.name, lang: "en" };

const list = [
  bind("copy", [press("right"), trace(0, 50, 0, 0, 50, 0)], { added_at: 100 }),
  bind("down", [press("right"), trace(...DOWN)]),
  bind("middle up", [press("middle"), trace(...UP)], { added_at: 300 }),
  bind("Back", [press("right"), trace(...RIGHT)], { added_at: 200 }),
  bind("up", [press("right"), trace(...UP)]),
];

test("手动顺序保持配置顺序", () => {
  assert.deepEqual(names(o.sortRows(rows(list), "manual", opts)), ["copy", "down", "middle up", "Back", "up"]);
});

test("最近添加：新的在前，没有添加时间的按原顺序排在最后", () => {
  assert.deepEqual(names(o.sortRows(rows(list), "added", opts)), ["middle up", "Back", "copy", "down", "up"]);
});

test("名称按当前语言排序", () => {
  assert.deepEqual(names(o.sortRows(rows(list), "name", opts)), ["Back", "copy", "down", "middle up", "up"]);
});

test("画法：先按鼠标键，再按笔画方向（顺时针），开头相同的挨在一起", () => {
  assert.deepEqual(names(o.sortRows(rows(list), "shape", opts)), ["up", "copy", "Back", "down", "middle up"]);
  assert.equal(o.shapeKey([{ type: "edge", edge: 3 }]), "e3");
  assert.equal(o.shapeKey([press("right"), trace(...UP), { type: "shape", templates: [] }, { type: "press", key: "key:A" }]), "b0|t0|s|kkey:A");
});

test("使用次数：多的在前，统计按全部日期累计", () => {
  const usage = o.usageTotals({ days: { "2026-12-01": { bindings: { up: 2, down: 1 } }, "2026-12-02": { bindings: { down: 5 } } }, bindings: {} });
  assert.deepEqual(usage, { up: 2, down: 6 });
  assert.deepEqual(names(o.sortRows(rows(list), "usage", { ...opts, usage })), ["down", "up", "copy", "middle up", "Back"]);
  assert.deepEqual(o.usageTotals(null), {});
});

test("moveItem：移到目标前面，放到最后，原地不动时返回原数组", () => {
  const abc = ["a", "b", "c", "d"];
  assert.deepEqual(o.moveItem(abc, 0, 2), { list: ["b", "a", "c", "d"], index: 1 });
  assert.deepEqual(o.moveItem(abc, 3, 0), { list: ["d", "a", "b", "c"], index: 0 });
  assert.deepEqual(o.moveItem(abc, 1, 4), { list: ["a", "c", "d", "b"], index: 3 });
  assert.equal(o.moveItem(abc, 1, 1).list, abc);
  assert.equal(o.moveItem(abc, 1, 2).list, abc);
  assert.equal(o.moveItem(abc, 9, 0).list, abc);
});
