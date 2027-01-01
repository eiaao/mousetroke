import assert from "node:assert/strict";
import { after, test } from "node:test";
import { createServer } from "vite";
import { act, createElement } from "react";
import { JSDOM } from "jsdom";

const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const stats = await server.ssrLoadModule("/src/stats.ts");
const { persistedConfig, withBindingIds } = await server.ssrLoadModule("/src/store.ts");
const { api } = await server.ssrLoadModule("/src/api.ts");
const { StatsPage } = await server.ssrLoadModule("/src/components/StatsPage.tsx");
const { t } = await server.ssrLoadModule("/src/i18n/index.ts");

// 每个页面测试都能单独运行（--test-name-pattern），DOM 在模块加载时准备好
const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://localhost/" });
Object.assign(globalThis, { window: dom.window, document: dom.window.document, HTMLElement: dom.window.HTMLElement, location: dom.window.location, IS_REACT_ACT_ENVIRONMENT: true });

const pattern = [{ type: "press", key: "mouse:right" }];
const binding = (name, extra = {}) => ({ name, pattern, action: { type: "key_sequence", keys: "^w" }, execute_on_match: false, hide_label: false, secured: false, ...extra });

test("summaries add up days, sort by count and keep 24 hours", () => {
  const data = {
    days: {
      "2026-11-17": { bindings: { a: 2, b: 5 }, apps: { "C:\\x.exe": 7 }, hours: [1, ...Array(22).fill(0), 6] },
      "2026-11-18": { bindings: { a: 4 }, apps: { "C:\\x.exe": 1, "C:\\y.exe": 3 }, hours: Array(24).fill(0) },
    },
    bindings: {},
  };
  const s = stats.summarize(data, ["2026-11-17", "2026-11-18", "2026-11-19"]);
  assert.equal(s.total, 11);
  assert.deepEqual(s.bindings, [["a", 6], ["b", 5]]);
  assert.deepEqual(s.apps, [["C:\\x.exe", 8], ["C:\\y.exe", 3]]);
  assert.equal(s.hours.length, 24);
  assert.equal(s.hours[23], 6);
  assert.equal(stats.dayTotal(data.days["2026-11-17"]), 7);
});

test("levels, calendar grids and selectable years", () => {
  assert.deepEqual([0, 1, 25, 26, 50, 100].map((n) => stats.level(n, 100)), [0, 1, 1, 2, 2, 4]);
  assert.equal(stats.level(3, 0), 0);
  // 2026-01-01 是周四：第一列前三格不属于该年
  const weeks = stats.yearWeeks(2026);
  assert.deepEqual(weeks[0].slice(0, 4).map((d) => d && stats.dayKey(d)), [null, null, null, "2026-01-01"]);
  assert.equal(weeks.flat().filter(Boolean).length, 365);
  assert.ok(weeks.every((w) => w.length === 7));
  const recent = stats.lastDays(new Date(2026, 10, 18), 30);
  assert.equal(stats.dayKey(recent[0]), "2026-10-20");
  assert.equal(stats.dayKey(recent[29]), "2026-11-18");
  // 今年只排到今天所在的那一周：11 月 18 日是周三，这一列补齐到周日
  const current = stats.yearWeeks(2026, new Date(2026, 10, 18, 21));
  const last = current[current.length - 1].map((d) => d && stats.dayKey(d));
  assert.deepEqual([last[0], last[2], last[6]], ["2026-11-16", "2026-11-18", "2026-11-22"]);
  assert.equal(stats.yearWeeks(2025, new Date(2026, 10, 18)).flat().filter(Boolean).length, 365);
  assert.deepEqual(stats.statsYears({ days: { "2024-05-01": {} }, bindings: {} }, new Date(2026, 0, 1)), [2024, 2025, 2026]);
  assert.deepEqual(stats.statsYears({ days: {}, bindings: {} }, new Date(2026, 0, 1)), [2026]);
});

test("binding ids persist from the UI id; copies keep their own new id", () => {
  const config = { version: 2, settings: {}, scopes: [{ id: "global", name: "All", kind: "global", bindings: [binding("a", { id: "b1" }), binding("copy", { id: "b1", uiId: "new" })] }] };
  const loaded = withBindingIds(config);
  assert.equal(loaded.scopes[0].bindings[0].uiId, "b1");
  const saved = persistedConfig(loaded);
  assert.deepEqual(saved.scopes[0].bindings.map((b) => b.id), ["b1", "new"]);
  assert.ok(saved.scopes[0].bindings.every((b) => !("uiId" in b)));
});

test("stats page shows tiles, calendar and bars; bars follow a selected day", async (context) => {
  // 柱状图默认只统计当年，固定本地日期，让今天和昨天落在同一年。
  context.mock.timers.enable({ apis: ["Date"], now: new Date(2026, 5, 16, 12) });
  const { createRoot } = await import("react-dom/client");
  const today = stats.dayKey(new Date());
  const yesterday = stats.dayKey(stats.addDays(new Date(), -1));
  const original = { usage: api.usageStats, icons: api.appIcons };
  api.usageStats = async () => ({
    days: {
      [today]: { bindings: { b1: 3 }, apps: { "C:\\app\\chrome.exe": 3 }, hours: Array(24).fill(0).map((_, h) => (h === 9 ? 3 : 0)) },
      [yesterday]: { bindings: { gone: 5 }, apps: {}, hours: Array(24).fill(0) },
    },
    bindings: { gone: { name: "Old gesture", scope: "global" } },
  });
  api.appIcons = async () => ({});
  const opened = [];
  const config = { version: 2, settings: {}, scopes: [{ id: "global", name: "All", kind: "global", bindings: [binding("Close tab", { uiId: "b1" })] }] };
  const host = document.createElement("div");
  document.body.append(host);
  const root = createRoot(host);
  try {
    await act(async () => root.render(createElement(StatsPage, { config, onOpenBinding: (s, b) => opened.push([s, b]) })));
    const tiles = [...host.querySelectorAll(".stats-tile strong")].map((e) => e.textContent);
    assert.deepEqual(tiles, ["3", "8", "8", "Old gesture"]);
    // 年视图排到今天所在的那一周，今天之后的格子不可点
    const cells = [...host.querySelectorAll(".cal-year button.cal-cell")];
    // 按日历日计算（不受夏令时影响）：今天是今年的第几天
    const now = new Date();
    const ordinal = (Date.UTC(now.getFullYear(), now.getMonth(), now.getDate()) - Date.UTC(now.getFullYear(), 0, 1)) / 864e5 + 1;
    assert.equal(cells.filter((c) => !c.disabled).length, ordinal);
    assert.ok(cells.length - cells.filter((c) => !c.disabled).length < 7);
    const names = () => [...host.querySelectorAll(".stats-bars")][0].querySelectorAll(".stats-bar-name");
    assert.deepEqual([...names()].map((e) => e.textContent), ["Old gesture", "Close tab"]);
    // 已删除的手势不能跳转；现有的跳到它所在的位置
    assert.equal([...host.querySelectorAll(".stats-bars")][0].querySelectorAll("button.stats-bar").length, 1);
    await act(async () => host.querySelector("button.stats-bar").click());
    assert.deepEqual(opened, [[0, 0]]);
    // 点今天：柱状图只看今天，再点取消
    const todayCell = host.querySelector(".cal-cell.today");
    await act(async () => todayCell.click());
    assert.deepEqual([...names()].map((e) => e.textContent), ["Close tab"]);
    await act(async () => host.querySelector(".cal-cell.today").click());
    assert.equal(names().length, 2);
  } finally {
    await act(async () => root.unmount());
    api.usageStats = original.usage;
    api.appIcons = original.icons;
  }
});

test("without any data the calendar and charts still render empty", async () => {
  const { createRoot } = await import("react-dom/client");
  const original = api.usageStats;
  api.usageStats = async () => ({ days: {}, bindings: {} });
  const host = document.createElement("div");
  const root = createRoot(host);
  try {
    await act(async () => root.render(createElement(StatsPage, { config: { version: 2, settings: {}, scopes: [] }, onOpenBinding() {} })));
    assert.ok(host.querySelectorAll(".cal-year button.cal-cell.l0").length > 0);
    assert.ok(!host.querySelector(".cal-year .cal-cell:not(.l0):not(.blank)"));
    assert.equal(host.querySelectorAll(".stats-hour").length, 24);
    assert.equal(host.querySelectorAll(".stats-none").length, 2);
    assert.deepEqual([...host.querySelectorAll(".stats-tile strong")].map((e) => e.textContent), ["0", "0", "0", "—"]);
  } finally {
    await act(async () => root.unmount());
    api.usageStats = original;
  }
});
