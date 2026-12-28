import assert from "node:assert/strict";
import { after, test } from "node:test";
import { createServer } from "vite";
import { act, createElement } from "react";
import { JSDOM } from "jsdom";

// 画到一半停住多久取消（#246、#284）：默认 10 秒；手改配置为 0（关闭）时照实显示。
const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const { initLang } = await server.ssrLoadModule("/src/i18n/index.ts");
const { initPlatform } = await server.ssrLoadModule("/src/platform.ts");
const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://localhost/" });
Object.assign(globalThis, { window: dom.window, document: dom.window.document, HTMLElement: dom.window.HTMLElement, location: dom.window.location, getComputedStyle: dom.window.getComputedStyle, ResizeObserver: class { observe() {} disconnect() {} }, IS_REACT_ACT_ENVIRONMENT: true });
Object.defineProperty(globalThis, "navigator", { value: dom.window.navigator, configurable: true });
initLang({ setting: "zh-CN" });
initPlatform("windows");
const { createRoot } = await import("react-dom/client");
after(() => dom.window.close());

test("stall cancel slider defaults to 10 s, and shows 0 from a hand-edited config", async () => {
  const { Prefs } = await server.ssrLoadModule("/src/components/Prefs.tsx");
  let settings = { drag_timeout_ms: 500, drag_timeout_hint: true, min_stroke_px: 30, pause_hotkey: "#({ESC})", show_tray: true, trail: { show: true, width: 2, border: 1, fade_out: true, color_normal: "#00C2FFE0" }, label: { show: true, font_size: 24, pos: 0.25, border: 1, color_normal: "#FFFFFFE6" } };
  const el = document.createElement("div");
  document.body.append(el);
  const root = createRoot(el);
  const render = () => act(async () => root.render(createElement(Prefs, { settings, engine: { autostart: false, exeFound: true }, onAutostart() {}, onChange: (f) => { settings = f(settings); } })));
  const row = () => [...el.querySelectorAll(".pref-row")].find((n) => n.querySelector(".pref-label")?.firstChild?.textContent === "画到一半停住多久取消");
  const shown = () => row().querySelector(".num").textContent;
  await render();
  assert.equal(shown(), "10 s");
  const input = row().querySelector("input");
  Object.getOwnPropertyDescriptor(dom.window.HTMLInputElement.prototype, "value").set.call(input, "2.5");
  await act(async () => input.dispatchEvent(new dom.window.Event("input", { bubbles: true })));
  assert.equal(settings.stall_cancel_ms, 2500);
  settings = { ...settings, stall_cancel_ms: 0 };
  await render();
  assert.equal(shown(), "0 s");
  await act(async () => root.unmount());
});
