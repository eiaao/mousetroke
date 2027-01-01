import assert from "node:assert/strict";
import { after, test } from "node:test";
import { readFileSync } from "node:fs";
import { createServer } from "vite";
import { act, createElement } from "react";
import { JSDOM } from "jsdom";

// 偏好设置 · 画手势时的反馈（#152）：三个开关互相独立；轨迹、提示文字各有一种颜色和不透明度。
const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const { Prefs } = await server.ssrLoadModule("/src/components/Prefs.tsx");
const { initLang, t } = await server.ssrLoadModule("/src/i18n/index.ts");
const { initPlatform } = await server.ssrLoadModule("/src/platform.ts");
const { api } = await server.ssrLoadModule("/src/api.ts");
// 偏好设置里的暂停热键输入框 200ms 后会调用后端校验：测试里没有后端，直接视为有效
api.validateKeys = async () => null;
initPlatform("windows");

const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://localhost/" });
Object.assign(globalThis, { window: dom.window, document: dom.window.document, HTMLElement: dom.window.HTMLElement, HTMLInputElement: dom.window.HTMLInputElement, Event: dom.window.Event, location: dom.window.location, IS_REACT_ACT_ENVIRONMENT: true });
initLang({ setting: "en-US" });
Object.defineProperty(globalThis, "navigator", { value: dom.window.navigator, configurable: true });
const { createRoot } = await import("react-dom/client");
after(() => dom.window.close());

const load = () => JSON.parse(readFileSync(new URL("../../../../tools/uitest/config.json", import.meta.url), "utf8")).settings;

async function mountPrefs(get, set) {
  const el = document.createElement("div");
  document.body.append(el);
  const root = createRoot(el);
  const props = () => ({ settings: get(), onChange: (f) => set(f(get())), engine: { running: false, autostart: false, exeFound: true }, onAutostart() {} });
  const render = () => act(async () => root.render(createElement(Prefs, props())));
  await render();
  return { el, render, close: () => act(async () => root.unmount()).then(() => el.remove()) };
}

const byLabel = (el, label) => el.querySelector(`input[aria-label="${label}"]`);
const setValue = (input, value) => act(async () => {
  Object.getOwnPropertyDescriptor(dom.window.HTMLInputElement.prototype, "value").set.call(input, value);
  input.dispatchEvent(new dom.window.Event("input", { bubbles: true }));
});

const openTab = (el, i) => act(async () => el.querySelectorAll('[role="tab"]')[i].click());

test("trail, arrows and names switch independently; each tab disables only its own options", async () => {
  let s = load();
  const view = await mountPrefs(() => s, (v) => { s = v; });
  const flip = async (label) => {
    await act(async () => byLabel(view.el, label).click());
    await view.render();
  };
  const opts = () => view.el.querySelector("fieldset.fb-opts");
  try {
    assert.ok(byLabel(view.el, t("ui.prefs.trail_gray")), "默认就是轨迹标签");
    await openTab(view.el, 1);
    await flip(t("ui.prefs.show_arrows"));
    assert.deepEqual([s.trail.show, s.label.arrows, s.label.show], [true, false, true]);
    assert.equal(opts().disabled, true);
    await openTab(view.el, 2);
    assert.equal(opts().disabled, false);
    await flip(t("ui.prefs.show_label"));
    await openTab(view.el, 0);
    assert.equal(opts().disabled, false);
    await flip(t("ui.prefs.show_trail"));
    assert.deepEqual([s.trail.show, s.label.arrows, s.label.show], [false, false, false]);
    assert.equal(opts().disabled, true);
    assert.equal(view.el.querySelectorAll('[role="tab"].off').length, 3);
    assert.ok(view.el.textContent.includes(t("ui.prefs.preview_none")));
  } finally { await view.close(); }
});

test("colour editing replaces the toolbar; colour and opacity change independently", async () => {
  let s = load();
  s.label.color_normal = "#FFFFFFE6";
  const view = await mountPrefs(() => s, (v) => { s = v; });
  try {
    await openTab(view.el, 2);
    await act(async () => view.el.querySelector(".fb-color").click());
    assert.equal(view.el.querySelector("fieldset.fb-opts"), null);
    await setValue(byLabel(view.el, t("ui.prefs.opacity")), "0.5");
    await view.render();
    assert.equal(s.label.color_normal, "#FFFFFF80");
    assert.equal("color_matched" in s.label, false);
    await act(async () => view.el.querySelector('.fb-dot[aria-label="#FFC400"]').click());
    assert.equal(s.label.color_normal, "#FFC40080", "换颜色保留不透明度");
    await act(async () => view.el.querySelector(".fb-back").click());
    assert.equal(document.activeElement, view.el.querySelector(".fb-color"), "收起后焦点回到颜色按钮");
  } finally { await view.close(); }
});

test("prompt background has its own colour, can be fully transparent and resets (#331)", async () => {
  let s = load();
  delete s.label.background; // 旧配置没有这一项
  const view = await mountPrefs(() => s, (v) => { s = v; });
  const click = async (selector) => {
    await act(async () => view.el.querySelector(selector).click());
    await view.render();
  };
  try {
    await openTab(view.el, 2);
    await click('[data-color="background"]');
    await click('.fb-dot[aria-label="#FFFFFF"]');
    assert.equal(s.label.background, "#FFFFFFC8", "换颜色保留默认的不透明度");
    const outline = () => byLabel(view.el, t("ui.prefs.outline"));
    assert.deepEqual([outline().checked, outline().disabled], [true, true], "默认开启；背景够深时变灰");
    await setValue(byLabel(view.el, t("ui.prefs.opacity")), "0");
    await view.render();
    assert.equal(s.label.background, "#FFFFFF00");
    assert.equal(outline().disabled, false);
    await act(async () => outline().click());
    assert.equal(s.label.outline, false);
    await view.render();
    await act(async () => [...view.el.querySelectorAll(".fb-back")].at(-1).click());
    assert.deepEqual([s.label.background, s.label.outline], ["#14181CC8", true]);
    await click(".fb-back");
    assert.equal(document.activeElement, view.el.querySelector('[data-color="background"]'));
  } finally { await view.close(); }
});

test("steppers show hand-edited values as they are and write only real edits", async () => {
  let s = load();
  s.trail.width = 12.75; // 超出 1–10 的手改值
  let writes = 0;
  const view = await mountPrefs(() => s, (v) => { s = v; writes++; });
  const input = byLabel(view.el, t("ui.prefs.width"));
  const press = (key) => act(async () => input.dispatchEvent(new dom.window.KeyboardEvent("keydown", { key, bubbles: true })));
  try {
    assert.equal(input.value, "12.75");
    await act(async () => { input.focus(); input.blur(); });
    await setValue(input, "abc");
    await press("Enter");
    assert.equal(writes, 0);
    assert.equal(input.value, "12.75");
    await setValue(input, "3,3");
    await press("Enter");
    await view.render();
    assert.equal(s.trail.width, 3.3);
    await press("ArrowUp");
    await view.render();
    assert.equal(s.trail.width, 3.8);
    await setValue(input, "99");
    await press("Enter");
    assert.equal(s.trail.width, 10);
  } finally { await view.close(); }
});

test("replay is a reachable button outside the hidden preview art", async () => {
  let s = load();
  const view = await mountPrefs(() => s, (v) => { s = v; });
  try {
    const replay = view.el.querySelector(".fb-replay");
    assert.ok(replay);
    assert.equal(replay.closest("[aria-hidden]"), null);
    assert.notEqual(replay.getAttribute("tabindex"), "-1");
  } finally { await view.close(); }
});

test("glow switch (#269): on by default, Windows only, and the preview follows it", async () => {
  let s = load();
  s.trail.width = 4;
  s.trail.color_normal = "#00C2FFFF";
  const view = await mountPrefs(() => s, (v) => { s = v; });
  const glow = () => byLabel(view.el, t("ui.prefs.trail_glow"));
  const lines = () => [...view.el.querySelectorAll(".fb-trail polyline")].map((l) => [+l.getAttribute("stroke-width"), +l.getAttribute("stroke-opacity")]);
  try {
    assert.equal(glow().checked, true);
    assert.deepEqual(lines().map(([w]) => w), [19.2, 9.6, 4.8]);
    // 三层叠加后的浓度与引擎的三档一致
    let sum = 0;
    const levels = lines().map(([, a]) => (sum += (1 - sum) * a));
    [36 / 255, 110 / 255, 1].forEach((v, i) => assert.ok(Math.abs(levels[i] - v) < 1e-9));
    await act(async () => glow().click());
    await view.render();
    assert.equal(s.trail.glow, false);
    assert.deepEqual(lines(), [[4, 1]]);
    s.trail.glow = true;
    initPlatform("macos");
    await view.render();
    assert.equal(glow(), null);
    assert.deepEqual(lines(), [[4, 1]]);
  } finally {
    initPlatform("windows");
    await view.close();
  }
});

test("gray-until-recognized switch (#274): off by default, on both platforms", async () => {
  let s = load();
  const view = await mountPrefs(() => s, (v) => { s = v; });
  const gray = () => byLabel(view.el, t("ui.prefs.trail_gray"));
  try {
    assert.equal(gray().checked, false);
    await act(async () => gray().click());
    await view.render();
    assert.equal(s.trail.gray_unmatched, true);
    assert.equal(gray().checked, true);
    initPlatform("macos");
    await view.render();
    assert.ok(gray());
  } finally {
    initPlatform("windows");
    await view.close();
  }
});

test("gradients (#276): rainbow and two colors live in the trail palette; a plain color turns them off", async () => {
  let s = load();
  s.trail.color_normal = "#0000FF80";
  const view = await mountPrefs(() => s, (v) => { s = v; });
  const click = async (selector) => {
    await act(async () => view.el.querySelector(selector).click());
    await view.render();
  };
  const dot = (key) => `button.fb-dot[aria-label="${t(key)}"]`;
  const stops = () => [...view.el.querySelectorAll("#fb-leg0 stop")].map((e) => e.getAttribute("stop-color"));
  try {
    await click(".fb-color");
    assert.deepEqual(stops(), []);
    await click(dot("ui.prefs.color_rainbow"));
    assert.equal(s.trail.gradient, "rainbow");
    assert.equal(stops().length, 7);
    assert.equal(byLabel(view.el, t("ui.prefs.color_second")), null);
    await click(dot("ui.prefs.color_duo"));
    await setValue(byLabel(view.el, t("ui.prefs.color_first")), "#00ff00");
    await view.render();
    await setValue(byLabel(view.el, t("ui.prefs.color_second")), "#ff8000");
    await view.render();
    assert.deepEqual([s.trail.gradient, s.trail.color_normal, s.trail.color_end], ["duo", "#00FF0080", "#FF8000"]);
    assert.deepEqual(stops().map((c) => c.toUpperCase()), ["#00FF00", "#FF8000", "#00FF00"]);
    await setValue(byLabel(view.el, t("ui.prefs.opacity")), "1");
    await view.render();
    assert.equal(s.trail.gradient, "duo", "调不透明度不改样式");
    await click('.fb-dot[aria-label="#FFC400"]');
    assert.equal(JSON.parse(JSON.stringify(s.trail)).gradient, undefined);
    assert.equal(s.trail.color_normal, "#FFC400FF");
    // 提示文字没有渐变
    await openTab(view.el, 2);
    await click(".fb-color");
    assert.equal(view.el.querySelector(dot("ui.prefs.color_rainbow")), null);
  } finally { await view.close(); }
});
