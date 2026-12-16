import assert from "node:assert/strict";
import { after, test } from "node:test";
import { createServer } from "vite";
import { act, createElement } from "react";
import { JSDOM } from "jsdom";

// 侧键短按、长按（#209）：模式模型、冲突与完整性、描述文字、编辑器里的按法切换。
const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const keys = await server.ssrLoadModule("/src/gesture.ts");
const { initLang, t } = await server.ssrLoadModule("/src/i18n/index.ts");
const { initPlatform } = await server.ssrLoadModule("/src/platform.ts");
initPlatform("windows");
const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://localhost/" });
Object.assign(globalThis, { window: dom.window, document: dom.window.document, HTMLElement: dom.window.HTMLElement, HTMLInputElement: dom.window.HTMLInputElement, Event: dom.window.Event, location: dom.window.location, requestAnimationFrame: (fn) => setTimeout(fn, 0), IS_REACT_ACT_ENVIRONMENT: true });
Object.defineProperty(globalThis, "navigator", { value: dom.window.navigator, configurable: true });
initLang({ setting: "zh-CN" });
globalThis.ResizeObserver = class { observe() {} disconnect() {} };
dom.window.HTMLCanvasElement.prototype.getContext = () => null;
const { createRoot } = await import("react-dom/client");
after(() => dom.window.close());

const X1 = { type: "press", key: "mouse:x1" };
const LONG = { type: "long_press" };
const R = { type: "press", key: "mouse:right" };
const kb = (vk) => ({ type: "press", key: `kb:${vk}` });

async function mount(element) {
  const el = document.createElement("div");
  document.body.append(el);
  const root = createRoot(el);
  await act(async () => root.render(element));
  return { el, async render(e) { await act(async () => root.render(e)); }, async close() { await act(async () => root.unmount()); el.remove(); } };
}
const byText = (el, text) => [...el.querySelectorAll("button")].find((b) => b.textContent === text);
async function click(b) { assert.ok(b); await act(async () => b.click()); }

test("long press round-trips through the pattern model and differs from a short press", () => {
  for (const p of [[X1, LONG], [X1, kb(0x11), LONG], [X1]]) assert.deepEqual(keys.compose(keys.decompose(p)), p);
  assert.notEqual(keys.patternKey([X1]), keys.patternKey([X1, LONG]));
  // 加减修饰键不丢长按
  assert.deepEqual(keys.compose(keys.withMods(keys.decompose([X1, LONG]), [0x11])), [X1, kb(0x11), LONG]);
});

test("a side button alone (short) or with a long press is a complete pattern; other buttons alone are not", () => {
  assert.equal(keys.hasConflictPattern([X1]), true);
  assert.equal(keys.hasConflictPattern([{ type: "press", key: "mouse:x2" }, LONG]), true);
  assert.equal(keys.hasConflictPattern([X1, kb(0x11)]), true);
  assert.equal(keys.hasConflictPattern([R]), false);
  assert.equal(keys.hasConflictPattern([{ type: "press", key: "mouse:middle" }]), false);
});

test("descriptions say short or long press of the side button", () => {
  const j = t("ui.pattern.join");
  assert.equal(keys.describePattern([X1]), t("ui.pattern.click_btn.x1"));
  assert.equal(keys.describePattern([X1, LONG]), t("ui.pattern.long_btn.x1"));
  assert.equal(keys.describePattern([X1, kb(0x11), LONG]), ["Ctrl", t("ui.pattern.long_btn.x1")].join(j));
});

test("the editor offers short and long press for side buttons only", async () => {
  const { PatternEditor } = await server.ssrLoadModule("/src/components/PatternEditor.tsx");
  let got = null;
  const props = (pattern) => ({ pattern, onChange: (p) => (got = p), others: [] });
  const v = await mount(createElement(PatternEditor, props([X1])));
  const checked = () => v.el.querySelector(".press-mode [aria-checked=true]")?.textContent;
  assert.equal(checked(), t("ui.pattern.mode_short"), "已有的单独侧键就是短按");
  assert.equal(v.el.querySelector(".recorder, canvas"), null, "短按不显示录制画布");
  await click(byText(v.el, t("ui.pattern.mode_long")));
  assert.deepEqual(got, [X1, LONG]);
  await v.render(createElement(PatternEditor, props(got)));
  assert.equal(checked(), t("ui.pattern.mode_long"));
  await click(byText(v.el, "Ctrl"));
  assert.deepEqual(got, [X1, kb(0x11), LONG], "长按也能加修饰键");
  await v.render(createElement(PatternEditor, props(got)));
  await click(byText(v.el, t("ui.pattern.mode_steps")));
  assert.deepEqual(got, [X1, kb(0x11)]);
  await v.render(createElement(PatternEditor, props([X1])));
  await click(byText(v.el, t("ui.pattern.mode_steps")));
  assert.equal(checked(), t("ui.pattern.mode_steps"), "切到加步骤后，还没加步骤也保持这个选项");
  assert.ok(v.el.querySelector("canvas"), "加步骤时显示录制画布");
  await v.close();
  const r = await mount(createElement(PatternEditor, props([R])));
  assert.equal(r.el.querySelector(".press-mode"), null);
  await r.close();
});
