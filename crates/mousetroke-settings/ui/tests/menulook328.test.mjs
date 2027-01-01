import assert from "node:assert/strict";
import { after, test } from "node:test";
import { createServer } from "vite";
import { act, createElement } from "react";
import { JSDOM } from "jsdom";

// 弹出菜单的样式和大小（#328）：选项来自后端的样式数据；Mac 用系统菜单，不显示。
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

test("menu styles come from the backend, unknown ids show the default and stay untouched, macOS hides both rows", async () => {
  const { MenuLook } = await server.ssrLoadModule("/src/components/MenuLook.tsx");
  const { Prefs } = await server.ssrLoadModule("/src/components/Prefs.tsx");
  const { api } = await server.ssrLoadModule("/src/api.ts");
  const colors = { background: 0x000fcf, border: 0, text: 0, dim: 0, disabled: 0, divider: 0, icon: 0, hover: 0, hover_text: 0, hover_dim: 0 };
  api.menuStyles = async () => [{ id: "system", name_key: "menu_style.system", light: colors, dark: colors }, { id: "light_blue", name_key: "menu_style.light_blue", light: colors, dark: colors }];
  let settings = { menu_style: "from_the_future", drag_timeout_ms: 500, drag_timeout_hint: true, min_stroke_px: 30, pause_hotkey: "#({ESC})", show_tray: true, trail: { show: true, width: 2, border: 1, fade_out: true, color_normal: "#00C2FFE0" }, label: { show: true, font_size: 24, pos: 0.25, border: 1, color_normal: "#FFFFFFE6" } };
  const el = document.createElement("div");
  document.body.append(el);
  const root = createRoot(el);
  const onChange = (f) => { settings = f(settings); };
  const render = () => act(async () => root.render(createElement(MenuLook, { settings, onChange })));
  const radios = () => [...el.querySelectorAll('[role="radio"]')];
  const checked = () => radios().filter((b) => b.getAttribute("aria-checked") === "true").map((b) => b.lastChild.textContent);
  await render();
  assert.equal(radios().length, 5);
  assert.deepEqual(checked(), ["系统", "标准"]);
  assert.equal(settings.menu_style, "from_the_future");
  await act(async () => radios()[1].click());
  await act(async () => radios()[4].click());
  await render();
  assert.deepEqual([settings.menu_style, settings.menu_size, checked()], ["light_blue", "large", ["淡蓝", "大"]]);
  // 舞台实时预览随尺寸缩放并支持浅/深色切换
  assert.equal(el.querySelector(".menu-card-preview")?.getAttribute("data-size"), "large");
  assert.equal(el.querySelector(".menu-card-row")?.style.height, "44px");
  await act(async () => radios()[2].click());
  await render();
  assert.equal(el.querySelector(".menu-card-row")?.style.height, "28px");
  const modeBtns = [...el.querySelectorAll(".ml-mode button")];
  assert.equal(modeBtns.length, 2);
  await act(async () => modeBtns[1].click());
  assert.ok(el.querySelector(".ml-stage.preview-dark"));
  await act(async () => modeBtns[0].click());
  assert.ok(el.querySelector(".ml-stage.preview-light"));

  const prefs = () => act(async () => root.render(createElement(Prefs, { settings, engine: { autostart: false, exeFound: true }, onAutostart() {}, onChange })));
  initPlatform("windows");
  await prefs();
  assert.match(el.textContent, /弹出菜单样式/);
  initPlatform("macos");
  await prefs();
  assert.doesNotMatch(el.textContent, /弹出菜单样式|弹出菜单大小/);
  await act(async () => root.unmount());
});
