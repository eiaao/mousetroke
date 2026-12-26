import assert from "node:assert/strict";
import { after, test } from "node:test";
import { readFileSync } from "node:fs";
import { createServer } from "vite";
import { act, createElement } from "react";
import { JSDOM } from "jsdom";

const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const { FeedbackSettings } = await server.ssrLoadModule("/src/components/Feedback.tsx");
const { initLang, t } = await server.ssrLoadModule("/src/i18n/index.ts");
const { initPlatform } = await server.ssrLoadModule("/src/platform.ts");
initPlatform("windows");

const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://localhost/" });
Object.assign(globalThis, { window: dom.window, document: dom.window.document, HTMLElement: dom.window.HTMLElement, HTMLInputElement: dom.window.HTMLInputElement, Event: dom.window.Event, location: dom.window.location, IS_REACT_ACT_ENVIRONMENT: true });
initLang({ setting: "en-US" });
Object.defineProperty(globalThis, "navigator", { value: dom.window.navigator, configurable: true });
const { createRoot } = await import("react-dom/client");
after(() => dom.window.close());

const baseSettings = () => JSON.parse(readFileSync(new URL("../../../../tools/uitest/config.json", import.meta.url), "utf8")).settings;

test("prompt text has a display time for end hints (#204)", async () => {
  let settings = baseSettings();
  delete settings.label.hold_ms; // 旧配置没有这一项：按默认 0.6 秒显示
  const el = document.createElement("div");
  document.body.append(el);
  const root = createRoot(el);
  const render = () => act(async () => root.render(createElement(FeedbackSettings, { settings, onChange: (f) => { settings = f(settings); } })));
  try {
    await render();
    await act(async () => el.querySelectorAll('[role="tab"]')[2].click());
    const input = el.querySelector(`input[aria-label="${t("ui.prefs.label_hold")}"]`);
    assert.equal(input.value, "0.6");
    await act(async () => {
      Object.getOwnPropertyDescriptor(dom.window.HTMLInputElement.prototype, "value").set.call(input, "2");
      input.dispatchEvent(new dom.window.Event("input", { bubbles: true }));
    });
    await act(async () => {
      input.dispatchEvent(new dom.window.KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    });
    assert.equal(settings.label.hold_ms, 2000);
    // 手改配置的超范围值按引擎实际生效的 3 秒显示（#205 审查）
    settings = { ...settings, label: { ...settings.label, hold_ms: 60000 } };
    await render();
    assert.equal(input.value, "3");
  } finally {
    await act(async () => root.unmount());
    el.remove();
  }
});
