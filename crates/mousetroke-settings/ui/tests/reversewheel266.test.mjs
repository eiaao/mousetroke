import assert from "node:assert/strict";
import { after, test } from "node:test";
import { createServer } from "vite";
import { act, createElement } from "react";
import { JSDOM } from "jsdom";

// 反转鼠标滚轮方向（#266）：仅 macOS 显示，默认关闭。
const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const { initLang } = await server.ssrLoadModule("/src/i18n/index.ts");
const { initPlatform } = await server.ssrLoadModule("/src/platform.ts");
const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://localhost/" });
Object.assign(globalThis, { window: dom.window, document: dom.window.document, HTMLElement: dom.window.HTMLElement, location: dom.window.location, getComputedStyle: dom.window.getComputedStyle, ResizeObserver: class { observe() {} disconnect() {} }, IS_REACT_ACT_ENVIRONMENT: true });
Object.defineProperty(globalThis, "navigator", { value: dom.window.navigator, configurable: true });
initLang({ setting: "zh-CN" });
const { createRoot } = await import("react-dom/client");
after(() => dom.window.close());

test("reverse wheel is off by default, toggles, and only shows on macOS", async () => {
  const { Prefs } = await server.ssrLoadModule("/src/components/Prefs.tsx");
  let settings = { drag_timeout_ms: 500, drag_timeout_hint: true, min_stroke_px: 30, pause_hotkey: "#({ESC})", show_tray: true, trail: { show: true, width: 2, border: 1, fade_out: true, color_normal: "#00C2FFE0" }, label: { show: true, font_size: 24, pos: 0.25, border: 1, color_normal: "#FFFFFFE6" } };
  const el = document.createElement("div");
  document.body.append(el);
  const root = createRoot(el);
  const render = () => act(async () => root.render(createElement(Prefs, { settings, engine: { autostart: false, exeFound: true }, onAutostart() {}, onChange: (f) => { settings = f(settings); } })));
  const toggle = () => [...el.querySelectorAll('[role="switch"], input[type="checkbox"]')].find((n) => /反转鼠标滚轮方向/.test((n.closest("label, .pref-row, .toggle") ?? n).textContent));
  const on = () => toggle().checked ?? toggle().getAttribute("aria-checked") === "true";
  initPlatform("windows");
  await render();
  assert.equal(toggle(), undefined);
  initPlatform("macos");
  await render();
  assert.equal(on(), false);
  await act(async () => toggle().click());
  assert.equal(settings.mac_reverse_wheel, true);
  await render();
  assert.equal(on(), true);
  await act(async () => toggle().click());
  assert.equal(settings.mac_reverse_wheel, false);
  await act(async () => root.unmount());
});
