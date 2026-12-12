import assert from "node:assert/strict";
import { after, test } from "node:test";
import { createServer } from "vite";

const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const { conflictsFor, groupMoves, initialSelection, skippedGroups } = await server.ssrLoadModule("/src/spPreview.ts");
const { keyseqToCaps } = await server.ssrLoadModule("/src/gesture.ts");
const { t } = await server.ssrLoadModule("/src/i18n/index.ts");

const pattern = [{ type: "press", key: "mouse:right" }, { type: "press", key: "mouse:left" }];
const item = (name, status = "ready") => ({ id: name, name, status, binding: { name, pattern } });
const global = { type: "global" };
const scope = (target, ...bindings) => ({ target, bindings });

test("相同触发只默认选第一条，取消第一条后可改选第二条，不跨作用域", () => {
  const config = { scopes: [] };
  const plan = { default_selected: ["Back", "Forward", "Excel", "shape"],
    scopes: [scope(global, item("Check", "review"), item("Back"), item("Forward")), scope({ type: "app", exe: "excel.exe" }, item("Excel"))] };
  const picked = initialSelection(config, plan, "merge");
  assert.deepEqual([...picked], ["Back", "Excel", "shape"]);
  assert.deepEqual([...conflictsFor(config, plan, "merge", picked)], [["Forward", "Back"]]);
  picked.delete("Back");
  assert.equal(conflictsFor(config, plan, "merge", picked).size, 0);
  assert.deepEqual(initialSelection(config, plan, "replace"), initialSelection(config, plan, "merge"));
});

test("合并检查已有画法，替换忽略已有画法，原配置不变", () => {
  const config = { scopes: [{ kind: "app", app: { exe: "App.exe" },
    bindings: [{ name: "Off", pattern, disabled: true }, { name: "Old", pattern }] }] };
  const before = structuredClone(config);
  const plan = { default_selected: ["new", "more"],
    scopes: [scope({ type: "app", exe: "app.exe" }, item("new")), scope({ type: "app", exe: "APP.EXE" }, item("more"))] };
  assert.deepEqual([...initialSelection(config, plan, "merge")], []);
  assert.deepEqual([...initialSelection(config, plan, "replace")], ["new"]);
  assert.equal(conflictsFor(config, plan, "merge", new Set()).get("new"), "Old");
  assert.deepEqual(config, before);
});

test("同一组的程序顺序无关，已停用手势不冲突", () => {
  const target = { type: "group", members: ["a.exe", "b.exe"] };
  const plan = { default_selected: ["first", "second"], scopes: [scope(target, item("first")), scope({ ...target, members: ["B.exe", "A.exe"] }, item("second"))] };
  const config = { scopes: [{ kind: "group", members: target.members.map(exe => ({exe})), bindings: [{ name: "Off", disabled: true, pattern }] }] };
  assert.deepEqual([...initialSelection(config, plan, "merge")], ["first"]);
});

test("将跳过包含不支持的程序规则、动作及独立热键，原文可见", () => {
  const note = { key: "sp.reason.rule" };
  const plan = {
    scopes: [scope(global, { status: "unsupported", name: "action", notes: [note] })],
    disabled_apps: [{ status: "unsupported", name: "skip", notes: [note], rule: "X" }, { status: "ready", name: "ok" }],
    unsupported: [{ name: "hotkey", note: { key: "sp.reason.hotkey" } }],
  };
  const skipped = skippedGroups(plan, "apps");
  assert.deepEqual(skipped.map(g => g.length), [2, 1]);
  assert.equal(skipped[0][1].source, "X");
  assert.deepEqual(keyseqToCaps("{BROWSER_BACK}"), [[t("preset.action.browser.back.name")]]);
});

test("左右修饰键算同一画法，完整路径的程序算同一个，分组移动会提示", () => {
  const R = { type: "press", key: "mouse:right" };
  const config = { scopes: [
    { kind: "app", app: { exe: "C:\\Tools\\Editor.exe" }, bindings: [{ name: "Old", pattern: [R, { type: "press", key: "kb:162" }] }] },
    { kind: "group", id: "web", name: "Web", members: [{ exe: "chrome.exe" }, { exe: "msedge.exe" }], bindings: [] },
  ] };
  const plan = { default_selected: ["ctrl"], scopes: [scope({ type: "app", exe: "editor.exe" }, { ...item("ctrl"), binding: { name: "ctrl", pattern: [R, { type: "press", key: "kb:17" }] } })] };
  assert.equal(conflictsFor(config, plan, "merge", new Set(["ctrl"])).get("ctrl"), "Old");
  const target = { type: "group", members: ["chrome.exe", "firefox.exe"] };
  assert.deepEqual(groupMoves(config, target, "merge").map((m) => [m.group.id, m.apps]), [["web", ["chrome.exe"]]]);
  assert.deepEqual(groupMoves(config, target, "replace"), []);
  assert.deepEqual(groupMoves(config, { type: "group", members: ["msedge.exe", "chrome.exe"] }, "merge"), [], "完全相同的分组直接复用");
});
