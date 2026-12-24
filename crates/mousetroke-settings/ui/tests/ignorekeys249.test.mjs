import assert from "node:assert/strict";
import { after, test } from "node:test";
import { createServer } from "vite";
import { act, createElement } from "react";
import { JSDOM } from "jsdom";

// 忽略键（#249）：冲突规则，以及偏好设置里的勾选与冲突提示。
const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const { ignoreKeyConflicts } = await server.ssrLoadModule("/src/gesture.ts");
const { initLang } = await server.ssrLoadModule("/src/i18n/index.ts");
const { initPlatform } = await server.ssrLoadModule("/src/platform.ts");
initPlatform("windows");
const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://localhost/" });
Object.assign(globalThis, { window: dom.window, document: dom.window.document, HTMLElement: dom.window.HTMLElement, location: dom.window.location, getComputedStyle: dom.window.getComputedStyle, ResizeObserver: class { observe() {} disconnect() {} }, IS_REACT_ACT_ENVIRONMENT: true });
Object.defineProperty(globalThis, "navigator", { value: dom.window.navigator, configurable: true });
initLang({ setting: "zh-CN" });
const { createRoot } = await import("react-dom/client");
after(() => dom.window.close());

const press = (key) => ({ type: "press", key });
const config = (ignore_keys, pattern, extra = {}, scope = {}) => ({ settings: { ignore_keys }, scopes: [{ bindings: [{ name: "x", pattern, ...extra }], ...scope }] });
const keys = (c) => [...ignoreKeyConflicts(c).keys()];
const DOWN = { type: "trace", points: [0, 0, 0, 50] };

test("an ignore key conflicts only with enabled gestures that need it held first", () => {
  const ctrl = [press("mouse:right"), press("kb:162"), DOWN];
  assert.deepEqual([...ignoreKeyConflicts(config([0x11], ctrl))], [[0x11, [{ scope: 0, binding: 0 }]]]);
  assert.deepEqual(keys(config([0x10], ctrl)), []);
  assert.deepEqual(keys(config(undefined, ctrl)), []);
  assert.deepEqual(keys(config([0x11], ctrl, { disabled: true })), []);
  assert.deepEqual(keys(config([0x11], ctrl, {}, { disabled: true })), []);
  // 画完再按的键、左键手势都不是“先按住”
  assert.deepEqual(keys(config([0x11], [press("mouse:right"), DOWN, press("kb:17")])), []);
  // Windows 的手势不认先按住的 Win
  assert.deepEqual(keys(config([0x5b], [press("mouse:right"), press("kb:91"), DOWN])), []);
});

test("preferences toggle ignore keys and name the conflicting gestures", async () => {
  const { Prefs } = await server.ssrLoadModule("/src/components/Prefs.tsx");
  const { DEFAULT } = { DEFAULT: { drag_timeout_ms: 500, drag_timeout_hint: true, min_stroke_px: 30, pause_hotkey: "#({ESC})", show_tray: true, ignore_keys: [0x11], trail: { show: true, width: 2, border: 1, fade_out: true, color_normal: "#00C2FFE0" }, label: { show: true, font_size: 24, pos: 0.25, border: 1, color_normal: "#FFFFFFE6" } } };
  let settings = DEFAULT;
  const el = document.createElement("div");
  document.body.append(el);
  const root = createRoot(el);
  const render = (conflicts) => act(async () => root.render(createElement(Prefs, { settings, ignoreConflicts: conflicts, engine: { autostart: false, exeFound: true }, onAutostart() {}, onChange: (f) => { settings = f(settings); } })));
  await render(new Map([[0x11, ["所有程序 · 复制"]]]));
  const row = el.querySelector(".ignore-keys-row");
  const chip = (name) => [...row.querySelectorAll("button")].find((b) => b.textContent === name);
  assert.match(row.querySelector(".field-warn").textContent, /Ctrl.*所有程序 · 复制/);
  assert.equal(chip("Ctrl").getAttribute("aria-pressed"), "true");
  await act(async () => chip("Win").click());
  assert.deepEqual(settings.ignore_keys, [0x11, 0x5b]);
  await render(new Map());
  await act(async () => chip("Ctrl").click());
  assert.deepEqual(settings.ignore_keys, [0x5b]);
  assert.equal(row.querySelector(".field-warn"), null);
  await act(async () => root.unmount());
});

test("the gesture library warns when an enabled use of the gesture blocks an ignore key", async () => {
  const { GestureDetail } = await server.ssrLoadModule("/src/components/GestureLibrary.tsx");
  const pattern = [press("mouse:right"), press("kb:17"), DOWN];
  const el = document.createElement("div");
  document.body.append(el);
  const root = createRoot(el);
  const warning = async (extra) => {
    const c = config([0x11], pattern, { id: "b", gesture: "g", action: { type: "key_sequence", keys: "^c" }, ...extra }, { id: "global", name: "所有程序", kind: "global" });
    c.gestures = [{ id: "g", name: "复制", pattern }];
    await act(async () => root.render(createElement(GestureDetail, { config: c, id: "g", assignScope: null })));
    return [...el.querySelectorAll(".field-warn")].some((e) => /Ctrl 已设为忽略键/.test(e.textContent));
  };
  assert.equal(await warning({}), true);
  assert.equal(await warning({ disabled: true }), false);
  await act(async () => root.unmount());
});
