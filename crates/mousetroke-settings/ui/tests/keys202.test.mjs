import assert from "node:assert/strict";
import { after, test } from "node:test";
import { createServer } from "vite";
import { act, createElement } from "react";
import { JSDOM } from "jsdom";

const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const { KeysInput } = await server.ssrLoadModule("/src/components/KeysInput.tsx");
const { initLang, t } = await server.ssrLoadModule("/src/i18n/index.ts");
const { api } = await server.ssrLoadModule("/src/api.ts");
const { initPlatform } = await server.ssrLoadModule("/src/platform.ts");
initPlatform("windows");

const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://localhost/" });
Object.assign(globalThis, { window: dom.window, document: dom.window.document, HTMLElement: dom.window.HTMLElement, Event: dom.window.Event, KeyboardEvent: dom.window.KeyboardEvent, location: dom.window.location, IS_REACT_ACT_ENVIRONMENT: true });
initLang({ setting: "en-US" });
Object.defineProperty(globalThis, "navigator", { value: dom.window.navigator, configurable: true });
const { createRoot } = await import("react-dom/client");
after(() => dom.window.close());

const tick = (ms = 10) => new Promise((r) => setTimeout(r, ms));
const key = (code, mods = {}) => ({ code, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...mods });

async function mountKeys(props) {
  const el = document.createElement("div");
  document.body.append(el);
  const root = createRoot(el);
  await act(async () => root.render(createElement(KeysInput, props)));
  return { el, async close() { await act(async () => root.unmount()); el.remove(); } };
}

test("recording uses keys captured by the backend, including system shortcuts (#202)", async () => {
  const queue = [key("Tab", { metaKey: true }), key("ArrowRight", { ctrlKey: true, metaKey: true })];
  const calls = [];
  api.keysCapture = async (on) => { calls.push(on); return true; };
  api.keysCaptureNext = async () => { await tick(); return queue.shift() ?? null; };
  const recorded = [];
  const view = await mountKeys({ value: "", onChange: (v) => { recorded.push(v); } });
  try {
    const btn = [...view.el.querySelectorAll("button")].find((b) => b.textContent === t("ui.keys.record"));
    await act(async () => btn.click());
    await act(async () => { await tick(60); });
    // 后端已拦下按键：浏览器即便收到按键也不重复记录。
    await act(async () => btn.dispatchEvent(new dom.window.KeyboardEvent("keydown", { code: "KeyA", bubbles: true })));
    // 每组都替换上一组（三处录制一致）。
    assert.deepEqual(recorded, ["#{TAB}", "^#{RIGHT}"]);
  } finally { await view.close(); }
  assert.deepEqual(calls, [true, false]);
});

test("recording falls back to browser keys when the backend cannot capture", async () => {
  api.keysCapture = async () => false;
  api.keysCaptureNext = async () => { throw new Error("not called"); };
  let value = "";
  const view = await mountKeys({ value, onChange: (v) => { value = v; }, single: true });
  try {
    const btn = [...view.el.querySelectorAll("button")].find((b) => b.textContent === t("ui.keys.record"));
    await act(async () => btn.click());
    await act(async () => { await tick(); });
    await act(async () => btn.dispatchEvent(new dom.window.KeyboardEvent("keydown", { code: "KeyK", ctrlKey: true, bubbles: true })));
    assert.equal(value, "^k");
    // 单个快捷键也不在录到一组后自动结束：再按一组替换，点「完成」才结束。
    await act(async () => btn.dispatchEvent(new dom.window.KeyboardEvent("keydown", { code: "KeyJ", altKey: true, bubbles: true })));
    assert.equal(value, "%j");
    assert.equal(btn.textContent, t("ui.keys.done"));
  } finally { await view.close(); }
});

test("clicking Done stops recording in WebKit, where pressing a button moves focus away from it (#202)", async () => {
  const calls = [];
  api.keysCapture = async (on) => { calls.push(on); return true; };
  api.keysCaptureNext = async () => { await tick(); return null; };
  const view = await mountKeys({ value: "", onChange: () => {} });
  try {
    const btn = view.el.querySelector(".keys-input button");
    await act(async () => btn.click());
    await act(async () => { await tick(30); });
    assert.equal(btn.textContent, t("ui.keys.done"));
    // WebKit：按下鼠标时焦点从按钮上移走（按钮不接收点击焦点），松开后才是 click
    await act(async () => {
      const down = new dom.window.MouseEvent("mousedown", { bubbles: true, cancelable: true });
      if (btn.dispatchEvent(down)) btn.blur();
    });
    await act(async () => btn.click());
    await act(async () => { await tick(30); });
    assert.equal(btn.textContent, t("ui.keys.record"));
    assert.deepEqual(calls, [true, false]);
  } finally { await view.close(); }
});

test("switching to another app stops recording, even when the button keeps focus (#202)", async () => {
  api.keysCapture = async () => true;
  api.keysCaptureNext = async () => { await tick(); return null; };
  const view = await mountKeys({ value: "", onChange: () => {} });
  try {
    const btn = view.el.querySelector(".keys-input button");
    await act(async () => btn.click());
    await act(async () => { await tick(30); });
    // Mac 的 WebView 切走时窗口失焦，但按钮不收到 blur
    await act(async () => window.dispatchEvent(new dom.window.Event("blur")));
    assert.equal(btn.textContent, t("ui.keys.record"));
  } finally { await view.close(); }
});

test("when the engine goes away mid-recording, recording falls back to browser keys instead of polling in a loop (#208)", async () => {
  let polls = 0;
  api.keysCapture = async () => true;
  api.keysCaptureNext = async () => { polls += 1; throw new Error("engine disconnected"); };
  let value = "";
  const view = await mountKeys({ value, onChange: (v) => { value = v; } });
  try {
    const btn = view.el.querySelector(".keys-input button");
    await act(async () => btn.click());
    await act(async () => { await tick(50); });
    assert.equal(polls, 1, "断开后不再反复要键");
    await act(async () => btn.dispatchEvent(new dom.window.KeyboardEvent("keydown", { code: "KeyK", ctrlKey: true, bubbles: true })));
    assert.equal(value, "^k", "改用浏览器按键");
    assert.equal(btn.textContent, t("ui.keys.done"));
  } finally { await view.close(); }
});
