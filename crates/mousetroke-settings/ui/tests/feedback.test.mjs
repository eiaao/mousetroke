import assert from "node:assert/strict";
import { after, test } from "node:test";
import { readFileSync } from "node:fs";
import { createServer } from "vite";
import { act, createElement } from "react";
import { JSDOM } from "jsdom";

// 偏好设置 · 画手势时的反馈（#152）：三个图层开关互相独立；一对颜色共用一个不透明度。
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

test("trail, arrows and names switch independently; text style disables only when both texts are off", async () => {
  let s = load();
  const view = await mountPrefs(() => s, (v) => { s = v; });
  try {
    const [trailCol, textCol] = view.el.querySelectorAll("fieldset.fb-col");
    await act(async () => byLabel(view.el, t("ui.prefs.show_arrows")).click());
    await view.render();
    assert.equal(s.label.arrows, false);
    assert.equal(s.label.show, true);
    assert.equal(s.trail.show, true);
    assert.equal(textCol.disabled, false);
    await act(async () => byLabel(view.el, t("ui.prefs.show_label")).click());
    await view.render();
    assert.equal(s.label.show, false);
    assert.equal(textCol.disabled, true);
    assert.equal(trailCol.disabled, false);
    await act(async () => byLabel(view.el, t("ui.prefs.show_trail")).click());
    await view.render();
    assert.equal(s.trail.show, false);
    assert.equal(trailCol.disabled, true);
    assert.ok(view.el.textContent.includes(t("ui.prefs.preview_none")));
  } finally { await view.close(); }
});

test("trail and text each have one colour; opacity changes only that colour's alpha", async () => {
  let s = load();
  s.label.color_normal = "#FFFFFFE6";
  const view = await mountPrefs(() => s, (v) => { s = v; });
  try {
    const [trailCol, textCol] = view.el.querySelectorAll("fieldset.fb-col");
    assert.equal(trailCol.querySelectorAll('input[type="color"]').length, 1);
    assert.equal(textCol.querySelectorAll('input[type="color"]').length, 1);
    const slider = textCol.querySelector(`input[type="range"][aria-label="${t("ui.prefs.opacity")}"]`);
    const setter = Object.getOwnPropertyDescriptor(dom.window.HTMLInputElement.prototype, "value").set;
    await act(async () => {
      setter.call(slider, "0.5");
      slider.dispatchEvent(new dom.window.Event("input", { bubbles: true }));
    });
    assert.equal(s.label.color_normal, "#FFFFFF80");
    assert.equal("color_matched" in s.label, false);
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
