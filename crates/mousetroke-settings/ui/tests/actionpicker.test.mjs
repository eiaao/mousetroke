import assert from "node:assert/strict";
import { after, test } from "node:test";
import { createServer } from "vite";
import { act, createElement, useState } from "react";
import { readFileSync, mkdtempSync, writeFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { JSDOM } from "jsdom";
import { renderToStaticMarkup } from "react-dom/server";

// 使用与产物相同的 Vite 转换，测试动作选择器的搜索、分类、键盘与参数校验。
const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const platform = await server.ssrLoadModule("/src/platform.ts");
const actions = await server.ssrLoadModule("/src/actions.ts");
const keys = await server.ssrLoadModule("/src/gesture.ts");
const { t, initLang } = await server.ssrLoadModule("/src/i18n/index.ts");
const { ActionPicker } = await server.ssrLoadModule("/src/components/ActionPicker.tsx");
const { ActionEditor } = await server.ssrLoadModule("/src/components/ActionEditor.tsx");
const { Modal } = await server.ssrLoadModule("/src/components/Dialogs.tsx");
const { BindingList } = await server.ssrLoadModule("/src/components/BindingList.tsx");
const { persistedConfig, withBindingIds, updateBinding, updateScope, useConfigStore } = await server.ssrLoadModule("/src/store.ts");
const { api } = await server.ssrLoadModule("/src/api.ts");
const { Editor } = await server.ssrLoadModule("/src/components/Editor.tsx");
const library = await server.ssrLoadModule("/src/library.ts");

const pasteDelayParam = { name: "paste_delay_ms", label_key: "preset.param.paste_delay_ms", kind: { type: "number", min: 50, max: 5000, step: 50 }, default: { kind: "literal", value: "150" }, visible_when: { param: "method", equals: "paste" } };

/** 与后端 action_catalog 序列化形状一致的迷你目录（真实词条键，t() 可取到译文）。 */
const fixture = {
  presets: [
    {
      id: "browser.close_tab", category: "browser",
      name_key: "preset.action.browser.close_tab.name", description_key: "preset.action.browser.close_tab.description", aliases_key: "preset.action.browser.close_tab.aliases",
      params: [],
      windows: { status: "implemented", value: { type: "keys", value: "^w" } },
      macos: { status: "implemented", value: { type: "keys", value: "#w" } },
    },
    {
      id: "text.type", category: "text",
      name_key: "preset.action.text.type.name", description_key: "preset.action.text.type.description", aliases_key: "preset.action.text.type.aliases",
      params: [
        { name: "text", label_key: "preset.param.text", kind: { type: "multiline_text" }, default: { kind: "literal", value: "" } },
        { name: "method", label_key: "preset.param.method", kind: { type: "choice", choices: [{ value: "paste", label_key: "preset.choice.paste" }, { value: "type", label_key: "preset.choice.type" }] }, default: { kind: "literal", value: "paste" } },
        pasteDelayParam,
      ],
      windows: { status: "implemented", value: { type: "native", value: { type: "type_text" } } },
      macos: { status: "implemented", value: { type: "native", value: { type: "type_text" } } },
    },
    {
      id: "text.search", category: "text",
      name_key: "preset.action.text.search.name", description_key: "preset.action.text.search.description", aliases_key: "preset.action.text.search.aliases",
      params: [
        { name: "engine", label_key: "preset.param.engine", kind: { type: "choice", choices: [{ value: "google", label_key: "preset.choice.google" }, { value: "baidu", label_key: "preset.choice.baidu" }, { value: "custom", label_key: "preset.choice.custom" }] }, default: { kind: "search_engine" } },
        { name: "url", label_key: "preset.param.search_url", visible_when: { param: "engine", equals: "custom" }, kind: { type: "url" }, default: { kind: "literal", value: "https://www.google.com/search?q=%MS_SELECTED_TEXT%" } },
      ],
      windows: { status: "implemented", value: { type: "search" } },
      macos: { status: "implemented", value: { type: "search" } },
    },
    {
      id: "text.datetime", category: "text",
      name_key: "preset.action.text.datetime.name", description_key: "preset.action.text.datetime.description", aliases_key: "preset.action.text.datetime.aliases",
      params: [
        { name: "format", label_key: "preset.param.format", kind: { type: "choice", choices: [{ value: "date_iso", label_key: "preset.choice.date_iso" }, { value: "custom", label_key: "preset.choice.custom" }] }, default: { kind: "literal", value: "date_iso" } },
        { name: "custom_format", label_key: "preset.param.custom_format", visible_when: { param: "format", equals: "custom" }, kind: { type: "text" }, default: { kind: "literal", value: "YYYY-MM-DD" } },
        { name: "method", label_key: "preset.param.method", kind: { type: "choice", choices: [{ value: "paste", label_key: "preset.choice.paste" }, { value: "type", label_key: "preset.choice.type" }] }, default: { kind: "literal", value: "paste" } },
        pasteDelayParam,
      ],
      windows: { status: "implemented", value: { type: "native", value: { type: "date_time" } } },
      macos: { status: "implemented", value: { type: "native", value: { type: "date_time" } } },
    },
    {
      id: "open.website", category: "open",
      name_key: "preset.action.open.website.name", description_key: "preset.action.open.website.description", aliases_key: "preset.action.open.website.aliases",
      params: [{ name: "url", label_key: "preset.param.url", kind: { type: "url" }, default: { kind: "literal", value: "https://mousetroke.com/" } }],
      windows: { status: "implemented", value: { type: "website" } },
      macos: { status: "implemented", value: { type: "website" } },
    },
    {
      id: "desktop.clipboard_history", category: "desktop",
      name_key: "preset.action.desktop.clipboard_history.name", description_key: "preset.action.desktop.clipboard_history.description", aliases_key: "preset.action.desktop.clipboard_history.aliases",
      params: [],
      windows: { status: "implemented", value: { type: "keys", value: "#v" } },
      macos: { status: "unsupported", value: { reason_key: "preset.status.windows_only" } },
    },
    {
      id: "mousetroke.cheatsheet", category: "mousetroke",
      name_key: "preset.action.mousetroke.cheatsheet.name", description_key: "preset.action.mousetroke.cheatsheet.description", aliases_key: "preset.action.mousetroke.cheatsheet.aliases",
      params: [],
      windows: { status: "pending", value: { reason_key: "preset.status.phase2" } },
      macos: { status: "pending", value: { reason_key: "preset.status.phase2" } },
    },
  ],
  defaults: {
    "text.type": { text: "", method: "paste", paste_delay_ms: "150" },
    "text.search": { engine: "google", url: "https://www.google.com/search?q=%MS_SELECTED_TEXT%" },
    "text.datetime": { format: "date_iso", custom_format: "YYYY-MM-DD", method: "paste", paste_delay_ms: "150" },
    "open.website": { url: "https://mousetroke.com/" },
  },
  commonPresetIds: ["browser.close_tab", "text.type", "open.website", "desktop.clipboard_history"],
  knownActionTypes: ["preset"],
  unknownActionKey: "preset.status.unknown",
};

for (const preset of fixture.presets) {
  preset.advanced_expansion = {
    windows: preset.windows.status === "implemented" && preset.windows.value.type !== "native",
    macos: preset.macos.status === "implemented" && preset.macos.value.type !== "native",
    reason_key: "preset.status.native_only",
  };
}

/** Editor 无 hooks，可直接调用取元素树（与 platform.test.mjs 遍历 UpdateStatus 同源）。 */
function findAll(element, pred, out = []) {
  if (!element || typeof element !== "object") return out;
  if (Array.isArray(element)) {
    for (const child of element) findAll(child, pred, out);
    return out;
  }
  if (pred(element)) out.push(element);
  findAll(element.props?.children, pred, out);
  return out;
}

const render = (element) => renderToStaticMarkup(element);

function setup() {
  platform.initPlatform("windows");
  actions.initActionCatalog(fixture);
}

// 事件与焦点使用真实 DOM 挂载；静态渲染无法验证 Escape 的冒泡顺序。
const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://localhost/" });
Object.assign(globalThis, { window: dom.window, document: dom.window.document, HTMLElement: dom.window.HTMLElement, HTMLInputElement: dom.window.HTMLInputElement, Event: dom.window.Event, location: dom.window.location, requestAnimationFrame: (fn) => setTimeout(fn, 0), IS_REACT_ACT_ENVIRONMENT: true });
Object.defineProperty(globalThis, "navigator", { value: dom.window.navigator, configurable: true });
// jsdom 不提供录制画布的尺寸监听和绘图；这些测试只验证编辑状态。
globalThis.ResizeObserver = class { observe() {} disconnect() {} };
dom.window.HTMLCanvasElement.prototype.getContext = () => null;
let scrolled;
dom.window.HTMLElement.prototype.scrollIntoView = function () { scrolled = this; };
const { createRoot } = await import("react-dom/client");
after(() => dom.window.close());
api.validateKeys = async () => null;
api.validatePreset = async () => {};

test("search matches names, aliases and shortcut spellings on the current platform", () => {
  setup();
  const close = actions.findPreset("browser.close_tab");
  for (const q of ["^w", "ctrl+w", "Ctrl + W", "control+w", "⌃w", "ctrlw"]) {
    assert.ok(actions.matchPreset(close, q), `windows: ${q} 应匹配关闭标签页`);
  }
  assert.ok(actions.matchPreset(close, t("preset.action.browser.close_tab.name")));
  assert.ok(!actions.matchPreset(close, "不存在的动作xyz"));
  assert.ok(actions.keyseqSearchVariants("^+t").includes("ctrl+shift+t"));
  platform.initPlatform("macos");
  for (const q of ["⌘w", "cmd+w", "command+w", "#w"]) {
    assert.ok(actions.matchPreset(close, q), `macos: ${q} 应匹配关闭标签页`);
  }
});

test("action search matches Chinese names by pinyin, but not across name and description", async () => {
  setup();
  const { initPinyin } = await server.ssrLoadModule("/src/pinyin.ts");
  initPinyin({ 关: ["guan"], 闭: ["bi"], 标: ["biao"], 签: ["qian"], 页: ["ye"], 浏: ["liu"], 览: ["lan"], 运: ["yun"], 行: ["xing", "hang"], 命: ["ming"], 令: ["ling"] });
  try {
    const close = actions.findPreset("browser.close_tab");
    for (const q of ["gbbqy", "guanbi", "bqy"]) assert.ok(actions.matchPreset(close, q), q);
    assert.deepEqual(actions.visiblePresets("common", "gbbqy").map((p) => p.id), ["browser.close_tab"]);
    // 名称“…页”和描述“浏览器…”是两段，拼音不能跨段拼
    assert.ok(!actions.matchPreset(close, "yeliulan"));
    assert.ok(actions.matchAdvancedPick("action.shell", "ui.actpick.adv_shell", "yxml"));
  } finally {
    initPinyin({});
  }
});

test("category filter shows common and registry categories, search ignores category", () => {
  setup();
  assert.deepEqual(actions.visiblePresets("common", "").map((p) => p.id), ["browser.close_tab", "text.type", "open.website", "desktop.clipboard_history"]);
  assert.deepEqual(actions.visiblePresets("browser", "").map((p) => p.id), ["browser.close_tab"]);
  assert.deepEqual(actions.visiblePresets("mousetroke", "").map((p) => p.id), ["mousetroke.cheatsheet"]);
  assert.deepEqual(actions.visiblePresets("advanced", ""), []);
  assert.deepEqual(actions.visiblePresets("browser", "网站").map((p) => p.id), ["open.website"]);
  assert.deepEqual(actions.visiblePresets("common", "搜索").map((p) => p.id), ["text.search"]);
});

test("keyboard navigation moves in a loop and skips unavailable rows (12)", () => {
  setup();
  const close = actions.findPreset("browser.close_tab");
  const pending = actions.findPreset("text.type");
  const cheat = actions.findPreset("mousetroke.cheatsheet");
  const sel = [close, pending, cheat, actions.findPreset("open.website")].map((p) => actions.presetPlatformStatus(p) === "implemented");
  assert.equal(actions.pickerNav(0, 4, "ArrowDown", sel), 1, "原生文字动作可选");
  assert.equal(actions.pickerNav(1, 4, "ArrowDown", sel), 3, "跳过第二期动作");
  assert.equal(actions.pickerNav(3, 4, "ArrowDown", sel), 0, "循环回可选");
  assert.equal(actions.pickerNav(0, 4, "ArrowUp", sel), 3);
  assert.equal(actions.pickerNav(0, 0, "ArrowDown", sel), null);
  assert.equal(actions.pickerNav(0, 4, "Enter", sel), null);
});

test("unsupported and pending actions render unselectable with their reasons (12)", () => {
  platform.initPlatform("macos");
  actions.initActionCatalog(fixture);
  const clipboard = actions.findPreset("desktop.clipboard_history");
  assert.equal(actions.presetPlatformStatus(clipboard), "unsupported");
  assert.equal(actions.presetStatusReason(clipboard), "preset.status.windows_only");
  const html = render(createElement(ActionPicker, { initialId: "mousetroke.cheatsheet", onPick() {}, onClose() {} }));
  const commonHtml = render(createElement(ActionPicker, { onPick() {}, onClose() {} }));
  assert.ok(commonHtml.includes(t("preset.status.windows_only")), "unsupported 行显示原因");
  assert.ok(html.includes(t("ui.actpick.soon")), "pending 行显示即将支持");
  assert.ok((html.match(/disabled=""/g) ?? []).length >= 1, "灰显的行都不可选");
  assert.ok(html.includes('aria-live="polite"'), "原因通过 aria-live 读出");
  const card = render(createElement(ActionEditor, { action: { type: "preset", id: "text.type" }, onChange() {} }));
  assert.ok(!card.includes(`>${t("ui.actpick.to_advanced")}</button>`), "原生动作不能转为高级动作");
  assert.ok(card.includes(t("ui.actpick.change")));
  assert.ok(card.includes(t("preset.status.native_only")));
  assert.equal(actions.presetCanExpand(actions.findPreset("text.type")), false);
  assert.equal(actions.presetCanExpand(actions.findPreset("browser.close_tab")), true);
  assert.equal(actions.presetCanExpand(clipboard), false);
});

test("param form renders by kind and blocks empty required params (1)", () => {
  setup();
  const typePreset = actions.findPreset("text.type");
  assert.deepEqual(actions.presetParamValues(typePreset), { text: "", method: "paste", paste_delay_ms: "150" });
  assert.deepEqual(actions.missingRequiredParams(typePreset, { text: "", method: "paste" }), ["text"]);
  assert.deepEqual(actions.missingRequiredParams(typePreset, { text: "收到", method: "paste" }), []);
  const site = actions.findPreset("open.website");
  assert.deepEqual(actions.missingRequiredParams(site, { url: "https://mousetroke.com/" }), []);
  const html = render(createElement(ActionPicker, { initialId: "text.type", onPick() {}, onClose() {} }));
  assert.ok(html.includes(t("preset.param.text")));
  assert.ok(html.includes(t("preset.choice.paste")));
  assert.ok(html.includes(t("preset.choice.type")));
  assert.ok(!html.includes(t("ui.actpick.required")), "刚打开不提示必填（#198）");
  assert.match(html, /class="btn primary" disabled/, "必填未填时不能确认");
  // 字符串参数提交前 trim
  assert.deepEqual(actions.cleanPresetParams(site, { url: "  https://a.com/  " }), { url: "https://a.com/" });
  assert.deepEqual(actions.cleanPresetParams(typePreset, { text: "  收到 ", method: "paste" }), { text: "  收到 ", method: "paste" });
  assert.deepEqual(actions.cleanPresetParams(typePreset, { text: "  ", method: "type" }), { text: "  ", method: "type" }, "保留字面空白");
  // Linux 不显示输入方式，但保存时要留着，配置带回其他平台才不丢
  platform.initPlatform("linux");
  const typed = { type: "preset", id: "text.type", params: { text: "a", method: "type" } };
  assert.deepEqual(actions.persistedAction(typed), typed);
  assert.deepEqual(actions.cleanPresetParams(typePreset, typed.params), typed.params);
  platform.initPlatform("windows");
});

test("searching across categories shows a hint (7)", () => {
  setup();
  const html = render(createElement(ActionPicker, { onPick() {}, onClose() {} }));
  assert.ok(!html.includes(t("ui.actpick.search_all_cats")), "无搜索词时不提示");
  assert.ok(html.includes(t("preset.category.common")) && html.includes(t("preset.category.mousetroke")), "分类 chips 存在");
  assert.ok(html.includes(t("ui.actpick.cat_advanced")));
});

test("initialId form stays open on mount and Esc would close form first (8, 17)", () => {
  setup();
  const html = render(createElement(ActionPicker, { initialId: "open.website", onPick() {}, onClose() {} }));
  assert.ok(html.includes(t("preset.param.url")), "initialId 直接展开表单（不被挂载 effect 清掉）");
  assert.ok(html.includes('value="https://mousetroke.com/"'), "默认值预填");
  // "更换"定位到当前动作分类
  const card = render(createElement(ActionEditor, { action: { type: "preset", id: "open.website", params: { url: "https://x.com" } }, onChange() {} }));
  assert.ok(card.includes(t("ui.actpick.change")), "卡片有更换按钮");
  assert.equal(actions.categoryOfPreset(actions.findPreset("open.website"), true), "common");
  assert.equal(actions.categoryOfPreset(actions.findPreset("mousetroke.cheatsheet"), false), "mousetroke");
});

test("choice params display option labels, not internal values (10)", () => {
  setup();
  const typePreset = actions.findPreset("text.type");
  assert.equal(actions.presetParamDisplay(typePreset, "method", "paste"), t("preset.choice.paste"));
  assert.equal(actions.presetParamDisplay(typePreset, "method", "type"), t("preset.choice.type"));
  assert.equal(actions.presetParamDisplay(typePreset, "text", "hello"), "hello");
});

test("empty gesture names are filled with the picked action name (A)", () => {
  setup();
  const binding = { name: "", pattern: [{ type: "press", key: "mouse:right" }], action: { type: "key_sequence", keys: "" }, execute_on_match: false, hide_label: false, secured: false };
  const apply = (b, action) => {
    let next = null;
    const tree = Editor({ binding: b, bindingKey: "k", conflictWith: [], otherBindings: [], onChange: (f) => (next = f(b)), onDuplicate() {}, onDelete() {}, onClose() {} });
    const ae = findAll(tree, (e) => e.type?.name === "ActionEditor").at(0);
    ae.props.onChange(action);
    return next;
  };
  const named = apply(binding, { type: "preset", id: "browser.close_tab" });
  assert.equal(named.name, t("preset.action.browser.close_tab.name"));
  assert.equal(named.lastActionName, t("preset.action.browser.close_tab.name"));
  assert.equal(named.action.id, "browser.close_tab");
  assert.equal(apply(binding, { type: "preset", id: "text.search" }).name.endsWith("…"), false);
  // 已有名字时不覆盖
  const kept = apply({ ...binding, name: "我的手势" }, { type: "preset", id: "browser.close_tab" });
  assert.equal(kept.name, "我的手势");
  assert.equal(kept.lastActionName, undefined);
  // 默认名也会被替换
  const def = apply({ ...binding, name: t("ui.app.new_gesture") }, { type: "preset", id: "browser.close_tab" });
  assert.equal(def.name, t("preset.action.browser.close_tab.name"));
  // 上一次自动填入的动作名跟随新动作
  const follow = apply({ ...named }, { type: "preset", id: "open.website" });
  assert.equal(follow.name, t("preset.action.open.website.name"));
  assert.equal(follow.lastActionName, t("preset.action.open.website.name"));
  // 列表摘要显示动作名而不是 ID
  assert.equal(keys.actionSummary({ type: "preset", id: "browser.close_tab" }), t("preset.action.browser.close_tab.name"));
});

test("advanced editor hides type bar behind a folded details (B)", () => {
  setup();
  const html = render(createElement(ActionEditor, { action: { type: "key_sequence", keys: "^c" }, onChange() {} }));
  assert.ok(html.includes(t("ui.actpick.change")), "顶部有更换动作按钮");
  assert.ok(html.includes(t("ui.actpick.change_type")), "类型条收进折叠区域");
  assert.ok(html.includes("<details"), "用 details/summary 折叠");
});

test("unselected action shows a prominent pick button and hint (A)", () => {
  setup();
  const html = render(createElement(ActionEditor, { action: { type: "key_sequence", keys: "" }, unselected: true, onChange() {} }));
  assert.ok(html.includes(t("ui.actpick.empty_hint")), "未选择时显示提示");
  assert.ok(html.includes(t("ui.actpick.choose")), "未选择时显示选择动作按钮");
  assert.ok(!html.includes(t("ui.actpick.change_type")), "未选择时不显示折叠的类型条");
});


async function mount(element) {
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  await act(async () => root.render(element));
  return {
    el: container,
    async render(element) { await act(async () => root.render(element)); },
    async close() { await act(async () => root.unmount()); container.remove(); },
  };
}
async function click(el) { assert.ok(el); await act(async () => el.click()); }
async function key(el, value, modifiers = {}) { assert.ok(el); await act(async () => el.dispatchEvent(new dom.window.KeyboardEvent("keydown", { key: value, bubbles: true, cancelable: true, ...modifiers }))); }
async function input(el, value) {
  await act(async () => {
    Object.getOwnPropertyDescriptor(dom.window.HTMLInputElement.prototype, "value").set.call(el, value);
    el.dispatchEvent(new dom.window.Event("input", { bubbles: true }));
  });
}
const button = (el, text) => [...el.querySelectorAll("button")].find((b) => b.textContent === text);

async function mountGestureEditor(binding = keys.newBinding(), fromDisk = false) {
  let store;
  function Harness() {
    store = useConfigStore({ scopes: [{ id: "g", bindings: fromDisk ? [binding] : [] }] });
    if (!store.config.scopes[0].bindings.length) return null;
    return createElement(Editor, {
      binding: store.config.scopes[0].bindings[0], bindingKey: "gesture", conflictWith: [], otherBindings: [],
      onChange: (f, coalesce) => store.edit((c) => updateBinding(c, 0, 0, f), coalesce),
      onPatternChange: (pattern) => store.edit((c) => library.setBindingPattern(c, { scope: 0, binding: 0 }, pattern)),
      canAdopt: false, onOpenPicker() {}, onPromote() {}, onUseElsewhere() {}, onShowInLibrary() {}, onKeepHere() {},
      onDuplicate() {}, onDelete() {}, onClose() {},
    });
  }
  const view = await mount(createElement(Harness));
  if (!fromDisk) await act(async () => store.edit((c) => updateScope(c, 0, (s) => ({ ...s, bindings: [binding] }))));
  return { ...view, get store() { return store; }, get binding() { return store.config.scopes[0].bindings[0]; } };
}

test("draft completion requires a recorded pattern and a selected action", () => {
  const press = { type: "press", key: "mouse:right" };
  for (const pattern of [[], [press], [press, { type: "trace", points: [] }], [press, { type: "trace", points: [0, 0] }], [press, { type: "shape", templates: [[]] }]]) {
    assert.equal(keys.hasConflictPattern(pattern), false);
    const b = withBindingIds({ scopes: [{ bindings: [{ ...keys.newBinding(), pattern, actionUnselected: false }] }] }).scopes[0].bindings[0];
    assert.equal(b.draft, true);
    assert.equal(b.disabled, true);
  }
  for (const pattern of [[press, { type: "press", key: "kb:82" }], [press, { type: "wheel", horizontal: false }], [{ type: "edge", edge: 1 }], [press, { type: "trace", points: [0, 0, 1, 0] }], [press, { type: "shape", templates: [[0, 0, 1, 0]] }]]) {
    assert.equal(keys.hasConflictPattern(pattern), true);
    const config = { scopes: [{ bindings: [{ ...keys.newBinding(), pattern }] }] };
    assert.equal(withBindingIds(config).scopes[0].bindings[0].draft, true);
    config.scopes[0].bindings[0].actionUnselected = false;
    const b = withBindingIds(config).scopes[0].bindings[0];
    assert.equal(b.draft, undefined);
    assert.equal(b.disabled, undefined);
  }
});

test("editor warns on drafts until both the pattern and action are complete", async () => {
  setup();
  const view = await mountGestureEditor();
  try {
    assert.equal(view.el.querySelector('.pattern-editor + .field-warn')?.textContent, t("ui.editor.incomplete_pattern"));
    await click(button(view.el, t("ui.pattern.add_step")));
    await click(button(view.el, t("ui.pattern.wheel_up")));
    assert.equal(view.binding.draft, true);
    await act(async () => view.store.edit((c) => updateBinding(c, 0, 0, (b) => ({ ...b, actionUnselected: false }))));
    assert.equal(view.el.querySelector('.pattern-editor + .field-warn'), null);
    assert.equal(view.binding.disabled, undefined);
    assert.equal(view.binding.draft, undefined);
    await click(view.el.querySelector('.chip-x'));
    assert.equal(view.binding.disabled, true, "界面新建绑定移除最后一个有效步骤后重新进入草稿");
    assert.equal(view.binding.draft, true);
    assert.equal(view.el.querySelector('.pattern-editor + .field-warn')?.textContent, t("ui.editor.incomplete_pattern"));
  } finally { await view.close(); }
});

test("draft persists disabled across JSON reload and completing it enables without a manual toggle", async () => {
  setup();
  const config = { scopes: [{ id: "g", bindings: [{ ...keys.newBinding(), action: { type: "key_sequence", keys: "^v" }, actionUnselected: false, lastActionName: "action" }] }] };
  const before = structuredClone(config);
  const saved = JSON.parse(JSON.stringify(persistedConfig(config)));
  const binding = saved.scopes[0].bindings[0];
  assert.equal(binding.disabled, true);
  assert.equal(binding.draft, true);
  for (const field of ["uiId", "actionUnselected", "lastActionName", "loaded", "autoDisabled"]) assert.equal(field in binding, false);
  assert.deepEqual(config, before);
  const view = await mountGestureEditor(binding, true);
  try {
    assert.equal(view.binding.loaded, true);
    assert.equal(view.binding.disabled, true);
    assert.equal(view.binding.draft, true);
    await click(button(view.el, t("ui.pattern.add_step")));
    await click(button(view.el, t("ui.pattern.wheel_up")));
    assert.equal(view.binding.disabled, undefined);
    assert.equal(view.binding.draft, undefined);
    assert.equal(persistedConfig(view.store.config).scopes[0].bindings[0].disabled, undefined);
    await act(async () => view.store.undo());
    assert.equal(view.binding.disabled, true);
    assert.equal(view.binding.draft, true);
    await act(async () => view.store.redo());
    assert.equal(view.binding.disabled, undefined);
    assert.equal(view.binding.draft, undefined);
  } finally { await view.close(); }
});

test("manual disable in the editor stays off after pattern completion until manually enabled", async () => {
  setup();
  const view = await mountGestureEditor({ ...keys.newBinding(), action: { type: "preset", id: "browser.close_tab" }, actionUnselected: false });
  try {
    const toggle = view.el.querySelector('.editor-enable input');
    assert.equal(toggle.checked, true);
    await click(toggle);
    assert.equal(view.binding.disabled, true);
    assert.equal(view.binding.draft, undefined);
    await input(view.el.querySelector('.editor-name'), "Manually disabled");
    assert.equal(toggle.checked, false);
    assert.equal(view.binding.disabled, true);
    assert.equal(view.binding.draft, undefined);
    await click(button(view.el, t("ui.pattern.add_step")));
    await click(button(view.el, t("ui.pattern.wheel_up")));
    assert.equal(view.binding.disabled, true);
    assert.equal(view.binding.draft, undefined);
    assert.equal(toggle.checked, false);
    assert.equal(persistedConfig(view.store.config).scopes[0].bindings[0].disabled, true);
    await click(toggle);
    assert.equal(toggle.checked, true);
    assert.equal(view.binding.disabled, undefined);
    assert.equal(view.binding.draft, undefined);
    assert.equal(persistedConfig(view.store.config).scopes[0].bindings[0].disabled, undefined);
  } finally { await view.close(); }
});

for (const selectAction of [false, true]) test(`editor toggling an incomplete draft off and on restores its draft state with action selected: ${selectAction}`, async () => {
  setup();
  const view = await mountGestureEditor();
  try {
    if (selectAction) {
      await click(button(view.el, t("ui.actpick.choose")));
      await click([...document.querySelectorAll('.act-list button')].find((b) => b.textContent.startsWith(t("preset.action.browser.close_tab.name"))));
      assert.equal(view.binding.action.id, "browser.close_tab");
    }
    const toggle = view.el.querySelector('.editor-enable input');
    assert.equal(toggle.checked, true);
    await click(toggle);
    assert.equal(toggle.checked, false);
    assert.equal(view.binding.disabled, true);
    assert.equal(view.binding.draft, undefined);
    assert.equal(view.el.querySelector('.pattern-editor + .field-warn'), null);
    const disabled = persistedConfig(view.store.config).scopes[0].bindings[0];
    assert.equal(disabled.disabled, true);
    assert.equal(disabled.draft, undefined);
    await click(toggle);
    assert.equal(toggle.checked, true);
    assert.equal(view.binding.disabled, true);
    assert.equal(view.binding.draft, true);
    assert.equal(view.el.querySelector('.pattern-editor + .field-warn')?.textContent, t("ui.editor.incomplete_pattern"));
    const before = structuredClone(view.store.config);
    const saved = persistedConfig(view.store.config).scopes[0].bindings[0];
    assert.equal(saved.disabled, true);
    assert.equal(saved.draft, true);
    assert.equal("actionUnselected" in saved, false);
    assert.deepEqual(view.store.config, before);
  } finally { await view.close(); }
});

test("normalization and persistence protect incomplete UI bindings regardless of action selection", () => {
  setup();
  const press = { type: "press", key: "mouse:right" };
  for (const pattern of [[], [press], [press, { type: "trace", points: [] }], [press, { type: "shape", templates: [[]] }]]) {
    for (const [actionUnselected, action] of [
      [true, { type: "preset", id: "browser.close_tab" }],
      [undefined, { type: "key_sequence", keys: "" }],
      [false, { type: "key_sequence", keys: "" }],
      [false, { type: "preset", id: "browser.close_tab" }],
      [undefined, { type: "key_sequence", keys: "^v" }],
    ]) {
      const config = { scopes: [{ bindings: [{ ...keys.newBinding(), pattern, action, actionUnselected, disabled: undefined, draft: undefined }] }] };
      const before = structuredClone(config);
      const normalized = withBindingIds(config).scopes[0].bindings[0];
      assert.equal(normalized.disabled, true);
      assert.equal(normalized.draft, true);
      const saved = persistedConfig(config).scopes[0].bindings[0];
      assert.equal(saved.disabled, true);
      assert.equal(saved.draft, true);
      for (const field of ["uiId", "actionUnselected", "lastActionName", "loaded"]) assert.equal(field in saved, false);
      assert.deepEqual(config, before);
    }
  }
});

test("loaded single presses stay enabled and a new edge without an action stays draft", async () => {
  setup();
  for (const source of ["initial", "load"]) for (const key of ["mouse:right", "mouse:x1", "mouse:x2", "mouse:middle"]) {
    const binding = { ...keys.newBinding(), pattern: [{ type: "press", key }], action: { type: "key_sequence", keys: "^v" }, draft: undefined, disabled: undefined, actionUnselected: undefined };
    const before = structuredClone(binding);
    const view = await mountGestureEditor(binding, source === "initial");
    try {
      if (source === "load") await act(async () => view.store.load({ scopes: [{ id: "g", bindings: [binding] }] }));
      assert.equal(view.binding.loaded, true);
      assert.equal(view.binding.disabled, undefined);
      assert.equal(view.binding.draft, undefined);
      await act(async () => view.store.edit((c) => updateBinding(c, 0, 0, (b) => ({ ...b, name: "renamed" }))));
      assert.equal(view.binding.loaded, true);
      assert.equal(view.binding.disabled, undefined);
      assert.equal(view.binding.draft, undefined);
      assert.equal(withBindingIds(view.store.config).scopes[0].bindings[0].draft, undefined);
      assert.equal(view.el.querySelector('.field-warn'), null);
      const saved = persistedConfig(view.store.config).scopes[0].bindings[0];
      assert.ok(!saved.disabled);
      assert.ok(!saved.draft);
      assert.equal("loaded" in saved, false);
      assert.deepEqual(binding, before);
    } finally { await view.close(); }
  }
  const edge = { ...keys.newBinding(), pattern: [{ type: "edge", edge: 1 }] };
  const saved = persistedConfig(withBindingIds({ scopes: [{ bindings: [edge] }] })).scopes[0].bindings[0];
  assert.equal(saved.disabled, true);
  assert.equal(saved.draft, true);
  assert.equal(saved.action.keys, "");
  const reloaded = withBindingIds(JSON.parse(JSON.stringify({ scopes: [{ bindings: [saved] }] })));
  assert.equal(reloaded.scopes[0].bindings[0].actionUnselected, true);
  assert.equal(reloaded.scopes[0].bindings[0].draft, true);
  assert.equal(persistedConfig(reloaded).scopes[0].bindings[0].disabled, true);
});

test("current preset selects its actual row and scrolls into view (UI 1)", async () => {
  setup();
  const action = { type: "preset", id: "open.website", params: { url: "https://example.org/current" } };
  assert.ok(actions.pickerInitial(action).active > 0);
  const view = await mount(createElement(ActionPicker, { current: action, onPick() {}, onClose() {} }));
  assert.equal(view.el.querySelector('[aria-selected="true"] .act-name').textContent, t("preset.action.open.website.name") + "…");
  assert.equal(scrolled, view.el.querySelector('[aria-selected="true"]'));
  const other = view.el.querySelector('[role="option"]');
  await act(async () => other.dispatchEvent(new dom.window.MouseEvent("mouseover", { bubbles: true })));
  assert.equal(view.el.querySelector('[aria-selected="true"] .act-name').textContent, t("preset.action.open.website.name") + "…", "静止指针不能覆盖打开时的当前动作");
  assert.equal(view.el.querySelector('[aria-pressed="true"]').textContent, t("preset.category.common"));
  await view.close();
  const nonCommon = actions.pickerInitial({ type: "preset", id: "text.search" });
  assert.equal(nonCommon.category, "text");
});

test("bare key searches include English text matches and exact shortcuts together", async () => {
  setup();
  const view = await mount(createElement("div"));
  try {
    initLang({ setting: "en-US", url: "" });
    const close = actions.findPreset("browser.close_tab");
    const tab = { ...close, id: "browser.new_tab", name_key: "preset.action.browser.new_tab.name", aliases_key: "preset.action.browser.new_tab.aliases", windows: { status: "implemented", value: { type: "keys", value: "^t" } } };
    const snap = { ...close, id: "window.snap_left", name_key: "preset.action.window.snap_left.name", aliases_key: "preset.action.window.snap_left.aliases", windows: { status: "implemented", value: { type: "keys", value: "#{LEFT}" } } };
    const arrow = { ...close, id: "edit.left", name_key: "preset.action.edit.copy.name", aliases_key: "preset.action.edit.copy.aliases", windows: { status: "implemented", value: { type: "keys", value: "{LEFT}" } } };
    actions.initActionCatalog({ ...fixture, presets: [close, tab, snap, arrow] });
    assert.deepEqual(actions.visiblePresets("common", "tab").map((p) => p.id), [close.id, tab.id]);
    assert.deepEqual(actions.visiblePresets("common", "left").map((p) => p.id), [snap.id, arrow.id]);
    assert.deepEqual(actions.visiblePresets("common", "^t").map((p) => p.id), [tab.id]);
    assert.deepEqual(actions.visiblePresets("common", "win+left").map((p) => p.id), [snap.id]);
  } finally {
    initLang({ setting: "zh-CN", url: "" });
    await view.close();
    setup();
  }
});

test("shortcut matching compares complete modifier sets and main keys (UI 2)", () => {
  setup();
  const desktop = { ...actions.findPreset("browser.close_tab"), id: "desktop.prev", aliases_key: "preset.action.desktop.prev.aliases", windows: { status: "implemented", value: { type: "keys", value: "^#{LEFT}" } } };
  for (const query of ["ctrl+w", "ctrlw", "Ctrl + W"]) assert.equal(actions.matchPreset(desktop, query), false);
  for (const query of ["ctrl+win+left", "win+ctrl+left", "ctrl+win+←", "^#{LEFT}"]) assert.equal(actions.matchPreset(desktop, query), true);
  assert.equal(actions.matchPreset(desktop, "cmd+w"), false);
  const plain = { ...desktop, id: "plain", windows: { status: "implemented", value: { type: "keys", value: "{F5}" } } };
  const modified = { ...plain, id: "modified", windows: { status: "implemented", value: { type: "keys", value: "^{F5}" } } };
  assert.equal(actions.matchPreset(plain, "F5"), true);
  assert.equal(actions.matchPreset(modified, "F5"), false);
  const shifted = { ...plain, id: "shifted", windows: { status: "implemented", value: { type: "keys", value: "#+5" } } };
  for (const query of ["#+5", "win+shift+5", "shift+win+5"]) assert.equal(actions.matchPreset(shifted, query), true);
  assert.equal(actions.matchPreset(shifted, "#5"), false);
});

test("lock screen is still found by Win+L on Windows (#291)", () => {
  setup();
  const lock = { ...actions.findPreset("browser.close_tab"), id: "system.lock", aliases_key: "preset.action.system.lock.aliases", windows: { status: "implemented", value: { type: "native", value: { type: "lock" } } } };
  for (const query of ["win+l", "#l"]) assert.equal(actions.matchPreset(lock, query), true);
  assert.equal(actions.matchPreset(lock, "ctrl+l"), false);
});

test("initialId and row activation merge existing params over defaults (C3)", async () => {
  setup();
  const current = { type: "preset", id: "text.type", params: { text: "my current text" } };
  assert.deepEqual(actions.presetParamValues(actions.findPreset(current.id), current), { text: "my current text", method: "paste", paste_delay_ms: "150" });
  const view = await mount(createElement(ActionPicker, { current, initialId: current.id, onPick() {}, onClose() {} }));
  assert.equal(view.el.querySelector("textarea").value, "my current text");
  await key(document.activeElement, "Escape");
  await click(view.el.querySelector('[aria-selected="true"] button'));
  assert.equal(view.el.querySelector("textarea").value, "my current text");
  await view.close();
});

test("hidden custom URL is absent from form, validation, summary and saved params (UI 5, 6)", async () => {
  setup();
  const preset = actions.findPreset("text.search");
  const values = { engine: "baidu", url: "https://stale.invalid/" };
  assert.deepEqual(actions.cleanPresetParams(preset, values), { engine: "baidu" });
  assert.deepEqual(actions.persistedAction({ type: "preset", id: preset.id, params: { ...values, future: [1] } }).params, { engine: "baidu", future: [1] });
  assert.deepEqual(actions.missingRequiredParams(preset, values), []);
  const required = { ...preset, params: preset.params.map((p) => p.name === "url" ? { ...p, default: { kind: "literal", value: "" } } : p) };
  assert.deepEqual(actions.missingRequiredParams(required, { engine: "baidu" }), []);
  assert.deepEqual(actions.missingRequiredParams(required, { engine: "custom" }), ["url"]);
  const current = { type: "preset", id: preset.id, params: values };
  const card = render(createElement(ActionEditor, { action: current, onChange() {} }));
  assert.ok(!card.includes("stale.invalid"));
  const picked = [];
  const view = await mount(createElement(ActionPicker, { current, initialId: preset.id, onPick: (a) => picked.push(a), onClose() {} }));
  assert.equal(view.el.querySelector('#param-url'), null);
  assert.equal(document.activeElement.textContent, t("preset.choice.baidu"));
  await click(button(view.el, t("ui.actpick.apply")));
  assert.deepEqual(picked[0].params, { engine: "baidu" });
  await click(button(view.el, t("preset.choice.custom")));
  assert.ok(view.el.querySelector('#param-url'));
  const insert = button(view.el, t("ui.actpick.insert_selected_text"));
  assert.ok(insert);
  const field = view.el.querySelector('#param-url');
  assert.equal(field.value, "https://stale.invalid/");
  await input(field, "https://example.org/?q=");
  field.setSelectionRange(field.value.length, field.value.length);
  await click(insert);
  await click(button(view.el, t("ui.actpick.apply")));
  assert.equal(picked[1].params.url, "https://example.org/?q=%MS_SELECTED_TEXT%");
  await view.close();
});

test("Escape in the configuration goes back to the search box, next closes picker; rerender preserves focus (C5)", async () => {
  setup();
  let closed = 0;
  const props = { initialId: "open.website", onPick() {}, onClose: () => closed++ };
  const view = await mount(createElement(ActionPicker, props));
  const field = view.el.querySelector('#param-url');
  field.focus(); field.setSelectionRange(3, 3);
  await view.render(createElement(ActionPicker, { ...props, onClose: () => closed++ }));
  assert.ok(document.activeElement === field);
  assert.equal(field.selectionStart, 3);
  await key(field, "Escape");
  assert.equal(closed, 0);
  assert.ok(document.activeElement === view.el.querySelector('.search'));
  await key(document.activeElement, "Escape");
  assert.equal(closed, 1);
  await view.close();
  const modal = await mount(createElement(Modal, { title: "test", onClose: () => closed++ }, createElement("input")));
  await key(document.activeElement, "Escape");
  assert.equal(closed, 2);
  await modal.close();
});

test("Enter on category buttons never applies highlighted action (C8)", async () => {
  setup();
  let picked = 0;
  const view = await mount(createElement(ActionPicker, { onPick: () => picked++, onClose() {} }));
  const cat = button(view.el, t("preset.category.text"));
  cat.focus();
  await key(cat, "Enter");
  await key(cat, " ");
  assert.equal(picked, 0);
  // DOM 不合成浏览器默认点击；显式点击校验按钮自身的动作。
  await click(cat);
  assert.equal(cat.getAttribute("aria-pressed"), "true");
  view.el.querySelector('.search').focus();
  await input(document.activeElement, "^w");
  await key(document.activeElement, "Enter");
  assert.equal(picked, 1);
  await view.close();
});

test("hovering never changes the active row; search clears category selection (UI 10, 11)", async () => {
  setup();
  const view = await mount(createElement(ActionPicker, { onPick() {}, onClose() {} }));
  const search = view.el.querySelector('.search');
  await key(search, "ArrowDown");
  const row = view.el.querySelectorAll('[role="option"]')[2];
  await act(async () => row.dispatchEvent(new dom.window.MouseEvent("mousemove", { bubbles: true })));
  assert.equal(view.el.querySelectorAll('li.on').length, 1);
  assert.equal(view.el.querySelector('li.on').id, "actpick-opt-1", "只有点击和键盘能换");
  await input(search, "website");
  assert.equal(view.el.querySelectorAll('.act-cat[aria-pressed="true"]').length, 0);
  await click(button(view.el, t("preset.category.text")));
  assert.equal(search.value, "");
  assert.equal(view.el.querySelector('.act-cat[aria-pressed="true"]').textContent, t("preset.category.text"));
  await view.close();
});

test("empty key sequence stays editable, including after clearing keys (C2)", async () => {
  setup();
  function Harness() {
    const [action, change] = useState({ type: "key_sequence", keys: "^c" });
    return createElement(ActionEditor, { action, onChange: change });
  }
  const view = await mount(createElement(Harness));
  const field = view.el.querySelector('.keys-input input');
  await input(field, "");
  assert.equal(view.el.querySelector('.keys-input input'), field);
  assert.equal(field.value, "");
  assert.ok(!view.el.textContent.includes(t("ui.actpick.empty_hint")));
  await view.close();
  function Unselected() {
    const [binding, update] = useState(keys.newBinding());
    return createElement(ActionEditor, { action: binding.action, unselected: binding.actionUnselected, autoPick: true, onChange: (action) => update({ ...binding, action, actionUnselected: false }) });
  }
  const fresh = await mount(createElement(Unselected));
  assert.ok(![...fresh.el.querySelectorAll('.act-list button')].some((b) => b.textContent.startsWith(t("action.key_sequence"))), "send keys is only offered via the inline recorder");
  api.validateKeys = async () => null;
  await click(fresh.el.querySelector('.act-custom-head'));
  await input(fresh.el.querySelector('.act-custom-form .keys-input input'), "^c");
  await click(fresh.el.querySelector('.act-custom-form .btn.primary'));
  assert.equal(fresh.el.querySelector('.keys-input input')?.value, "^c");
  assert.ok(!fresh.el.querySelector('[role="dialog"]'));
  await fresh.close();
});

test("auto picker request is consumed once by stable binding identity (C9)", async () => {
  setup();
  const original = keys.newBinding();
  const later = keys.newBinding();
  const config = { scopes: [{ id: "g", bindings: [original, later] }] };
  const identified = withBindingIds(config);
  assert.notEqual(identified.scopes[0].bindings[0].uiId, identified.scopes[0].bindings[1].uiId);
  assert.equal(withBindingIds({ scopes: [{ id: "g", bindings: [later, { ...original, name: "edited" }] }] }).scopes[0].bindings[1].uiId, original.uiId);
  let shows = 0;
  function Harness({ binding }) {
    const [pending, setPending] = useState(original.uiId);
    return createElement(ActionEditor, { key: binding.uiId, action: binding.action, unselected: true, autoPick: pending === binding.uiId, onPickerShown: () => { shows++; setPending(null); }, onChange() {} });
  }
  const view = await mount(createElement(Harness, { binding: original }));
  assert.equal(shows, 1);
  assert.ok(view.el.querySelector('[role="dialog"]'));
  await key(document.activeElement, "Escape");
  await view.render(createElement(Harness, { binding: later }));
  await view.render(createElement(Harness, { binding: original }));
  assert.equal(shows, 1);
  assert.equal(view.el.querySelector('[role="dialog"]'), null);
  const persisted = persistedConfig(identified);
  assert.equal(persisted.scopes[0].bindings[0].uiId, undefined);
  assert.equal(persisted.scopes[0].bindings[0].actionUnselected, undefined);
  assert.deepEqual(persisted.scopes[0].bindings[0].action, { type: "key_sequence", keys: "" });
  await view.close();
});

test("unselected rows are muted and incomplete gestures do not conflict (C2, UI 7)", () => {
  setup();
  const binding = { ...keys.newBinding(), disabled: false, draft: undefined };
  assert.equal(keys.conflicts([binding, binding]).size, 0);
  const trace = { ...binding, pattern: [{ type: "press", key: "mouse:right" }, { type: "trace", points: [] }] };
  assert.equal(keys.conflicts([trace, trace]).size, 0);
  const edge = { ...binding, pattern: [{ type: "edge", edge: 1 }] };
  assert.equal(keys.conflicts([edge, edge]).size, 2);
  const html = render(createElement(BindingList, { pauseOnFullscreen: true, scope: { id: "g", kind: "global", name: "g", bindings: [binding] }, tab: "gesture", filter: "all", selected: null, clash: new Map(), onSelect() {}, onTab() {}, onFilter() {}, onAdd() {}, onDelete() {}, onDuplicate() {}, onToggle() {}, onScopeChange() {}, onDeleteScope() {} }));
  assert.ok(html.includes('class="row-action-text muted"'));
  assert.ok(html.includes(t("ui.actpick.unselected")));
});

test("new gesture rows show no stroke yet with or without an action selected", () => {
  setup();
  const binding = keys.newBinding();
  assert.equal(binding.disabled, true);
  assert.equal(binding.draft, true);
  const props = { pauseOnFullscreen: true, tab: "gesture", filter: "all", selected: null, clash: new Map(), onSelect() {}, onTab() {}, onFilter() {}, onAdd() {}, onDelete() {}, onDuplicate() {}, onToggle() {}, onScopeChange() {}, onDeleteScope() {} };
  for (const actionUnselected of [true, false]) {
    for (const pattern of [[], binding.pattern]) {
      for (const state of [{ disabled: true, draft: true }]) {
        const html = render(createElement(BindingList, { ...props, scope: { id: "g", kind: "global", name: "g", bindings: [{ ...binding, ...state, pattern, actionUnselected }] } }));
        assert.ok(html.includes('class="row-action-text muted"'));
        assert.ok(html.includes(t("ui.list.no_stroke")));
        assert.equal(html.includes(t("ui.actpick.unselected")), actionUnselected);
        assert.ok(!html.includes('filter-off'), "等待画轨迹与手动停用分开显示");
        const row = JSDOM.fragment(html).querySelector(".row");
        const badges = row.querySelectorAll(".row-name .badge");
        assert.deepEqual([...badges].map((badge) => badge.textContent), [t("ui.list.inactive_badge")]);
        assert.equal(badges[0].getAttribute("data-tip"), t("ui.list.inactive_tip"));
        assert.equal(row.querySelector(".switch").checked, true);
      }
    }
  }
  const disabled = render(createElement(BindingList, { ...props, scope: { id: "g", kind: "global", name: "g", bindings: [{ ...binding, draft: undefined }] } }));
  assert.ok(disabled.includes('filter-off'));
  const disabledBadges = JSDOM.fragment(disabled).querySelectorAll(".row-name .badge");
  assert.deepEqual([...disabledBadges].map((badge) => badge.textContent), [t("ui.list.off_badge")]);
  for (const step of [{ type: "press", key: "kb:82" }, { type: "trace", points: [0, 0, 1, 0] }]) {
    const html = render(createElement(BindingList, { ...props, scope: { id: "g", kind: "global", name: "g", bindings: [{ ...binding, disabled: false, draft: undefined, pattern: [...binding.pattern, step] }] } }));
    assert.ok(!html.includes(t("ui.list.no_stroke")));
    assert.equal(JSDOM.fragment(html).querySelector(".row-name .badge"), null);
  }
});


for (const recovery of ["defaults", "import"]) test(`unreadable config blocks all automatic and close-time saves until explicit ${recovery} recovery (C10)`, async () => {
  setup();
  const { App } = await server.ssrLoadModule("/src/App.tsx");
  const config = JSON.parse(readFileSync(new URL("../../../mousetroke-core/assets/default-config.json", import.meta.url), "utf8"));
  config.settings = JSON.parse(readFileSync(new URL("../../../../tools/uitest/config.json", import.meta.url), "utf8")).settings;
  config.scopes = config.scopes.slice(0, 1);
  const listeners = new Map();
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
    transformCallback: (fn) => fn,
    invoke: async (cmd, args) => {
      if (cmd === "plugin:event|listen") { listeners.set(args.event, args.handler); return listeners.size; }
      return null;
    },
  };
  const originalApi = { ...api };
  const saved = [];
  const opened = [];
  let recovered = 0;
  const diskDir = mkdtempSync(join(tmpdir(), "mousetroke-ui-recovery-"));
  const diskPath = join(diskDir, "config.json");
  writeFileSync(diskPath, "broken JSON");
  const imported = structuredClone(config);
  imported.scopes[0].bindings[0].name = "Imported binding";
  Object.assign(api, {
    initState: async () => ({ platform: "windows", config, loadError: "line 2 column 14", configPath: "config.json", engine: { running: true, autostart: false, exeFound: true }, systemLangs: ["zh-CN"], actionCatalog: fixture }),
    actionCatalog: async () => fixture,
    pinyinTable: async () => ({}),
    setUiLang: async () => {},
    appIcons: async () => ({}),
    saveConfig: async (config) => saved.push(config),
    openPath: async (what) => opened.push(what),
    recoverConfig: async (incoming) => {
      recovered++;
      assert.equal(incoming === undefined, recovery === "defaults");
      writeFileSync(diskPath, JSON.stringify(persistedConfig(incoming ?? config)));
      return incoming ?? config;
    },
    pickFile: async () => "import.json",
    loadConfigFile: async () => imported,
  });
  const view = await mount(createElement(App));
  try {
    assert.ok(view.el.querySelector('.banner').textContent.includes("line 2 column 14"));
    await click(view.el.querySelector('.rows .row .switch'));
    await act(async () => new Promise((resolve) => setTimeout(resolve, 420)));
    assert.equal(saved.length, 0);
    await act(async () => listeners.get("tauri://close-requested")({ event: "tauri://close-requested", id: 1 }));
    assert.equal(saved.length, 0);
    await click(button(view.el, t("ui.app.open_config_folder")));
    assert.deepEqual(opened, ["config_dir"]);
    if (recovery === "defaults") await click(button(view.el, t("ui.app.recover_defaults")));
    else {
      await click([...view.el.querySelectorAll('.nav-item')].find((b) => b.textContent === t("ui.sidebar.data")));
      await click(button(view.el, t("ui.data.restore_backup")));
      await click(button(document.querySelector('.modal-foot'), t("ui.data.restore_backup")));
      assert.equal(JSON.parse(readFileSync(diskPath, "utf8")).scopes[0].bindings[0].name, "Imported binding");
      assert.ok(!button(view.el.querySelector('.toast'), t("common.undo")), "恢复导入不提供撤销通知");
    }
    assert.equal(recovered, 1);
    assert.equal(view.el.querySelector('.banner'), null);
    await click(view.el.querySelector('.rows .row .switch'));
    await act(async () => new Promise((resolve) => setTimeout(resolve, 420)));
    assert.ok(saved.length >= 1);
    const saves = saved.length;
    await click(view.el.querySelector('.rows .row .switch'));
    await act(async () => listeners.get("tauri://close-requested")({ event: "tauri://close-requested", id: 1 }));
    assert.equal(saved.length, saves + 1, "恢复后关闭窗口前可以保存");
  } finally {
    await view.close();
    rmSync(diskDir, { recursive: true, force: true });
    Object.assign(api, originalApi);
  }
});

test("离开新建后没改过的手势就丢掉，改过名字的留下（#193）", async () => {
  setup();
  const { App } = await server.ssrLoadModule("/src/App.tsx");
  const config = JSON.parse(readFileSync(new URL("../../../mousetroke-core/assets/default-config.json", import.meta.url), "utf8"));
  config.settings = JSON.parse(readFileSync(new URL("../../../../tools/uitest/config.json", import.meta.url), "utf8")).settings;
  config.scopes = [{ ...config.scopes[0], bindings: [] }];
  const originalApi = { ...api };
  const originalInternals = window.__TAURI_INTERNALS__;
  const originalEvents = window.__TAURI_EVENT_PLUGIN_INTERNALS__;
  const saved = [];
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
    transformCallback: (fn) => fn,
    invoke: async (cmd, args) => {
      if (cmd === "save_config") saved.push(args.config);
      return cmd === "plugin:event|listen" ? 1 : null;
    },
  };
  Object.assign(api, {
    initState: async () => ({ platform: "windows", config, loadError: null, configPath: "config.json", engine: { running: true, autostart: false, exeFound: true }, systemLangs: ["zh-CN"], actionCatalog: fixture }),
    actionCatalog: async () => fixture,
    pinyinTable: async () => ({}),
    setUiLang: async () => {},
    appIcons: async () => ({}),
  });
  globalThis.Element = dom.window.Element;
  const view = await mount(createElement(App));
  const rows = () => view.el.querySelectorAll(".rows .row").length;
  const leave = () => act(async () => document.body.dispatchEvent(new dom.window.MouseEvent("mousedown", { bubbles: true })));
  try {
    await click(button(view.el, t("ui.list.add_gesture")));
    await key(document.activeElement, "Escape");
    assert.equal(rows(), 1);
    await leave();
    assert.equal(rows(), 0, "没改过的离开就删");

    await click(button(view.el, t("ui.list.add_gesture")));
    await key(document.activeElement, "Escape");
    await input(view.el.querySelector(".editor-name"), "留着");
    await leave();
    assert.equal(rows(), 1, "改了名字的留下");
    await act(async () => new Promise((resolve) => setTimeout(resolve, 420)));
    assert.deepEqual(saved.at(-1).scopes[0].bindings.map((b) => b.name), ["留着"]);
  } finally {
    await view.close();
    window.__TAURI_INTERNALS__ = originalInternals;
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = originalEvents;
    Object.assign(api, originalApi);
    delete globalThis.Element;
  }
});

for (const togglePath of ["row", "editor"]) for (const selectAction of [false, true]) test(`${togglePath} toggles preserve draft state and persistence safety with action selected: ${selectAction}`, async () => {
  setup();
  const { App } = await server.ssrLoadModule("/src/App.tsx");
  const config = JSON.parse(readFileSync(new URL("../../../mousetroke-core/assets/default-config.json", import.meta.url), "utf8"));
  config.settings = JSON.parse(readFileSync(new URL("../../../../tools/uitest/config.json", import.meta.url), "utf8")).settings;
  config.scopes = [{ ...config.scopes[0], bindings: [] }];
  const originalApi = { ...api };
  const originalInternals = window.__TAURI_INTERNALS__;
  const originalEvents = window.__TAURI_EVENT_PLUGIN_INTERNALS__;
  const saved = [], listeners = new Map();
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
    transformCallback: (fn) => fn,
    invoke: async (cmd, args) => {
      if (cmd === "plugin:event|listen") { listeners.set(args.event, args.handler); return listeners.size; }
      if (cmd === "save_config") saved.push(args.config);
      return null;
    },
  };
  Object.assign(api, {
    initState: async () => ({ platform: "windows", config, loadError: null, configPath: "config.json", engine: { running: true, autostart: false, exeFound: true }, systemLangs: ["zh-CN"], actionCatalog: fixture }),
    actionCatalog: async () => fixture,
    pinyinTable: async () => ({}),
    setUiLang: async () => {},
    appIcons: async () => ({}),
  });
  const view = await mount(createElement(App));
  try {
    await click(button(view.el, t("ui.list.add_gesture")));
    assert.ok(view.el.querySelector('.row-action-text.muted').textContent.includes(t("ui.list.no_stroke")));
    if (selectAction) await click([...view.el.querySelectorAll('.act-list button')].find((b) => b.textContent.startsWith(t("preset.action.browser.close_tab.name"))));
    else await key(document.activeElement, "Escape");
    assert.ok(view.el.querySelector('.pattern-editor + .field-warn'));
    await act(async () => new Promise((resolve) => setTimeout(resolve, 420)));
    assert.ok(saved.length > 0);
    const binding = saved.at(-1).scopes[0].bindings[0];
    if (selectAction) assert.equal(binding.action.id, "browser.close_tab");
    else assert.equal(binding.action.keys, "");
    assert.equal(binding.pattern.length, 1);
    assert.equal(binding.disabled, true);
    assert.equal(binding.draft, true);
    for (const field of ["uiId", "actionUnselected", "lastActionName", "loaded"]) assert.equal(field in binding, false);
    const toggle = view.el.querySelector(togglePath === "row" ? '.rows .row .switch' : '.editor-enable input');
    const badge = () => view.el.querySelector('.rows .row .row-name .badge')?.textContent;
    assert.equal(toggle.checked, true);
    assert.equal(badge(), t("ui.list.inactive_badge"));
    await click(toggle);
    assert.equal(toggle.checked, false);
    assert.equal(badge(), t("ui.list.off_badge"));
    await act(async () => listeners.get("tauri://close-requested")({ event: "tauri://close-requested", id: 1 }));
    assert.equal(saved.at(-1).scopes[0].bindings[0].disabled, true);
    assert.ok(!saved.at(-1).scopes[0].bindings[0].draft);
    await click(toggle);
    assert.equal(toggle.checked, true);
    assert.equal(badge(), t("ui.list.inactive_badge"));
    assert.ok(view.el.querySelector('.pattern-editor + .field-warn'));
    const saves = saved.length;
    await act(async () => new Promise((resolve) => setTimeout(resolve, 420)));
    assert.ok(saved.length > saves);
    assert.equal(saved.at(-1).scopes[0].bindings[0].disabled, true);
    assert.equal(saved.at(-1).scopes[0].bindings[0].draft, true);
    await click(toggle);
    await click(toggle);
    assert.equal(badge(), t("ui.list.inactive_badge"));
    const autosaves = saved.length;
    await act(async () => listeners.get("tauri://close-requested")({ event: "tauri://close-requested", id: 1 }));
    assert.equal(saved.length, autosaves + 1);
    assert.equal(saved.at(-1).scopes[0].bindings[0].pattern.length, 1);
    assert.equal(saved.at(-1).scopes[0].bindings[0].disabled, true);
    assert.equal(saved.at(-1).scopes[0].bindings[0].draft, true);
    if (!selectAction) return;
    await click(toggle);
    await click(button(view.el, t("ui.pattern.add_step")));
    await click(button(view.el, t("ui.pattern.wheel_up")));
    assert.equal(view.el.querySelector('.pattern-editor + .field-warn'), null);
    assert.equal(toggle.checked, false);
    await act(async () => listeners.get("tauri://close-requested")({ event: "tauri://close-requested", id: 1 }));
    assert.equal(saved.at(-1).scopes[0].bindings[0].disabled, true);
    await click(toggle);
    assert.equal(toggle.checked, true);
    assert.equal(badge(), undefined);
    await act(async () => listeners.get("tauri://close-requested")({ event: "tauri://close-requested", id: 1 }));
    assert.ok(!saved.at(-1).scopes[0].bindings[0].disabled, "完整模式允许手动启用并落盘");
    assert.ok(!saved.at(-1).scopes[0].bindings[0].draft);
    await click(view.el.querySelector('.chip-x'));
    assert.equal(badge(), t("ui.list.inactive_badge"));
    assert.ok(view.el.querySelector('.pattern-editor + .field-warn'));
    await act(async () => listeners.get("tauri://close-requested")({ event: "tauri://close-requested", id: 1 }));
    assert.equal(saved.at(-1).scopes[0].bindings[0].disabled, true);
    assert.equal(saved.at(-1).scopes[0].bindings[0].draft, true);
  } finally {
    await view.close();
    Object.assign(api, originalApi);
    window.__TAURI_INTERNALS__ = originalInternals;
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = originalEvents;
  }
});


test("Folder and File parameters dispatch to distinct native pickers (C6)", async () => {
  setup();
  const template = actions.findPreset("open.website");
  const paths = ["folder", "file"].map((kind) => ({ ...template, id: `open.${kind}`, params: [{ name: "path", label_key: "preset.param.path", kind: { type: "path", kind }, default: { kind: "literal", value: "" } }] }));
  actions.initActionCatalog({ ...fixture, presets: [...fixture.presets, ...paths] });
  const originalFolder = api.pickFolder, originalFile = api.pickFile;
  const calls = [];
  api.pickFolder = async () => { calls.push("folder"); return "chosen folder"; };
  api.pickFile = async (kind) => { calls.push(kind); return "chosen file"; };
  try {
    for (const kind of ["folder", "file"]) {
      const view = await mount(createElement(ActionPicker, { initialId: `open.${kind}`, onPick() {}, onClose() {} }));
      await click(button(view.el, t("common.browse")));
      assert.equal(view.el.querySelector('#param-path').value, `chosen ${kind}`);
      await view.close();
    }
    assert.deepEqual(calls, ["folder", "any"]);
  } finally { api.pickFolder = originalFolder; api.pickFile = originalFile; }
});


test("open app picks from running and installed lists; elevate is Windows-only and saved only when checked", async () => {
  setup();
  const template = actions.findPreset("open.website");
  const app = { ...template, id: "open.app", params: [
    { name: "app", label_key: "preset.param.app", kind: { type: "app" }, default: { kind: "literal", value: "" } },
    { name: "elevate", label_key: "ui.action.elevate", kind: { type: "elevate" }, default: { kind: "literal", value: "false" } },
  ] };
  actions.initActionCatalog({ ...fixture, presets: [...fixture.presets, app] });
  const original = { running: api.runningApps, installed: api.installedApps, icons: api.appIcons, pick: api.pickWindow };
  api.runningApps = async () => [{ exe: "C:\\A\\run.exe", title: "Running" }];
  api.appIcons = async () => ({});
  api.installedApps = async () => [{ exe: "C:\\A\\run.exe", title: "Dup" }, { exe: "C:\\B\\inst.exe", title: "Installed App" }];
  try {
    const view = await mount(createElement(ActionPicker, { initialId: "open.app", onPick() {}, onClose() {} }));
    await click(button(view.el, t("ui.picker.from_list")));
    const rows = [...document.querySelectorAll(".app-list li > button")];
    // 已在运行的不在"已安装"里重复
    assert.deepEqual(rows.map((b) => b.title), ["C:\\A\\run.exe", "C:\\B\\inst.exe"]);
    await click(rows[1]);
    assert.equal(document.querySelector(".app-list"), null);
    assert.equal(view.el.querySelector("#param-app").value, "C:\\B\\inst.exe");
    // 桌面不是能打开的程序：点选到桌面时保留原来选的
    api.pickWindow = async () => ({ exe: "", title: "", desktop: true });
    await click(button(view.el, t("ui.picker.from_list")));
    await click(button(document.querySelector(".picker-foot"), t("ui.picker.pick_window")));
    assert.equal(view.el.querySelector("#param-app").value, "C:\\B\\inst.exe");
    await click([...document.querySelectorAll(".modal")].find((m) => m.querySelector(".picker-foot")).querySelector(".icon-btn"));
    const box = view.el.querySelector('input[data-param="elevate"]');
    assert.equal(box.checked, false);
    await view.close();
    assert.deepEqual(actions.cleanPresetParams(app, { app: "x.exe", elevate: "false" }), { app: "x.exe" });
    assert.deepEqual(actions.cleanPresetParams(app, { app: "x.exe", elevate: "true" }), { app: "x.exe", elevate: "true" });
    // 详情卡片里随时切换，未勾选时也显示；摘要文字里不出现
    const changes = [];
    const card = await mount(createElement(ActionEditor, { action: { type: "preset", id: "open.app", params: { app: "x.exe" } }, onChange: (a) => changes.push(a) }));
    const cardBox = card.el.querySelector('input[data-param="elevate"]');
    assert.equal(cardBox.checked, false);
    assert.ok(!card.el.querySelector(".action-card-params").textContent.includes(t("ui.action.elevate")));
    await click(cardBox);
    assert.deepEqual(changes.at(-1).params, { app: "x.exe", elevate: "true" });
    await card.render(createElement(ActionEditor, { action: changes.at(-1), onChange: (a) => changes.push(a) }));
    await click(card.el.querySelector('input[data-param="elevate"]'));
    assert.deepEqual(changes.at(-1).params, { app: "x.exe" });
    await card.close();
    platform.initPlatform("macos");
    const macCard = await mount(createElement(ActionEditor, { action: { type: "preset", id: "open.app", params: { app: "x.exe" } }, onChange() {} }));
    assert.equal(macCard.el.querySelector('input[data-param="elevate"]'), null);
    await macCard.close();
    const mac = await mount(createElement(ActionPicker, { initialId: "open.app", onPick() {}, onClose() {} }));
    assert.equal(mac.el.querySelector('input[data-param="elevate"]'), null);
    await mac.close();
  } finally { api.runningApps = original.running; api.installedApps = original.installed; api.appIcons = original.icons; api.pickWindow = original.pick; platform.initPlatform("windows"); }
});

test("clicking a nonactive parameter row activates it before opening its form", async () => {
  setup();
  const view = await mount(createElement(ActionPicker, { onPick() {}, onClose() {} }));
  await click([...view.el.querySelectorAll('.act-list button')].find((b) => b.textContent.startsWith(t("preset.action.text.type.name"))));
  assert.ok(view.el.querySelector('.act-form textarea'));
  assert.ok(view.el.querySelector('li.on').textContent.startsWith(t("preset.action.text.type.name")));
  await view.close();
});


test("preset keycaps and platform notes use the current platform (UI 3, 8, 9, 16)", () => {
  setup();
  const preset = actions.findPreset("browser.close_tab");
  assert.equal(actions.presetKeys(preset), "^w");
  const card = render(createElement(ActionEditor, { action: { type: "preset", id: preset.id }, onChange() {} }));
  assert.ok(card.includes("<kbd>Ctrl</kbd>"));
  const noted = { ...preset, description_key: "preset.action.window.center.description", platform_notes: { windows: null, macos: "preset.note.accessibility" } };
  assert.ok(!actions.presetDescription(noted).includes(t("preset.note.accessibility")));
  assert.equal(actions.presetTypeLabel(actions.findPreset("open.website")), t("action.open_url"));
  platform.initPlatform("macos");
  assert.equal(actions.presetKeys(preset), "#w");
  assert.ok(actions.presetDescription(noted).includes(t("preset.note.accessibility")));
});

test("text typed into the configuration survives hovering and is what search Enter applies", async () => {
  setup();
  const picked = [];
  const view = await mount(createElement(ActionPicker, { onPick(a) { picked.push(a); }, onClose() {} }));
  const search = view.el.querySelector('.search');
  // 打开带参数动作（输入一段文字）的表单
  await click([...view.el.querySelectorAll('.act-list button')].find((b) => b.textContent.startsWith(t("preset.action.text.type.name"))));
  const formInput = view.el.querySelector('.act-form textarea[data-param="text"]');
  assert.ok(formInput, "param form visible");
  // 鼠标滑过其他行：表单保持打开，不被收起
  const otherRow = view.el.querySelector('[role=option]');
  await act(async () => otherRow.dispatchEvent(new dom.window.MouseEvent("mousemove", { bubbles: true })));
  assert.ok(view.el.querySelector('.act-form textarea[data-param="text"]'), "form still open after hover");
  // 填入文字后在搜索框按回车：提交表单的动作，而不是高亮行
  await act(async () => {
    formInput.focus();
    Object.getOwnPropertyDescriptor(dom.window.HTMLTextAreaElement.prototype, "value").set.call(formInput, "你好");
    formInput.dispatchEvent(new dom.window.Event("input", { bubbles: true }));
  });
  await key(search, "Enter");
  assert.equal(picked.length, 1);
  assert.equal(picked[0].id, "text.type");
  assert.equal(picked[0].params.text, "你好");
  await view.close();
});


test("custom search validates with the backend and clearing its URL stays required", async () => {
  setup();
  const original = api.validatePreset;
  const calls = [], picked = [];
  api.validatePreset = async (id, params, lang) => {
    calls.push({ id, params, lang });
    if (!params.url.includes("%MS_SELECTED_TEXT%")) throw { key: "preset.status.invalid_param", params: { param: "url" } };
  };
  const view = await mount(createElement(ActionPicker, { initialId: "text.search", current: { type: "preset", id: "text.search", params: { engine: "custom" } }, onPick: (a) => picked.push(a), onClose() {} }));
  try {
    const field = view.el.querySelector('[data-param="url"]');
    await input(field, "https://example.org/");
    await key(field, "Enter");
    assert.equal(picked.length, 0);
    assert.equal(view.el.querySelector('[role="alert"]').textContent, t("preset.status.invalid_param"));
    assert.ok(document.activeElement === field, "焦点应回到校验失败的参数框");
    assert.ok(view.el.querySelector(".act-form"));
    await input(field, "   ");
    assert.ok(view.el.textContent.includes(t("ui.actpick.required")), "改空之后提示必填");
    assert.equal(field.getAttribute("aria-required"), "true");
    assert.equal(field.getAttribute("aria-invalid"), "true");
    assert.equal(button(view.el, t("ui.actpick.apply")).disabled, true);
    await key(field, "Enter");
    assert.equal(calls.length, 1);
    assert.equal(picked.length, 0);
    await input(field, "  https://example.org/?q=%MS_SELECTED_TEXT%  ");
    await key(field, "Enter");
    await key(field, "Enter");
    assert.equal(calls.length, 2);
    assert.equal(picked.length, 1);
    assert.equal(picked[0].params, calls[1].params);
    assert.deepEqual(picked[0].params, { engine: "custom", url: "https://example.org/?q=%MS_SELECTED_TEXT%" });
  } finally { await view.close(); api.validatePreset = original; }
});

test("custom datetime is required and backend format errors keep its form open", async () => {
  setup();
  const original = api.validatePreset;
  const picked = [], calls = [];
  api.validatePreset = async (id, params) => {
    calls.push({ id, params });
    if (params.custom_format.includes("'")) throw { key: "preset.status.invalid_param", params: { param: "custom_format" } };
  };
  const view = await mount(createElement(ActionPicker, { initialId: "text.datetime", current: { type: "preset", id: "text.datetime", params: { format: "custom" } }, onPick: (a) => picked.push(a), onClose() {} }));
  try {
    const field = view.el.querySelector('[data-param="custom_format"]');
    await input(field, "");
    await key(field, "Enter");
    assert.equal(field.getAttribute("aria-invalid"), "true");
    assert.equal(calls.length, 0);
    await input(field, "YYYY-MM-DD '");
    await click(button(view.el, t("ui.actpick.apply")));
    assert.equal(picked.length, 0);
    assert.ok(document.activeElement === field, "焦点应回到校验失败的参数框");
    assert.equal(view.el.querySelector('[role="alert"]').textContent, t("preset.status.invalid_param"));
    await input(field, "YYYY-MM-DD HH:mm");
    await key(field, "Enter");
    assert.equal(picked.length, 1);
    assert.equal(picked[0].params, calls[1].params);
  } finally { await view.close(); api.validatePreset = original; }
});

test("native presets validate too and textarea requires Ctrl or Cmd Enter", async () => {
  setup();
  const original = api.validatePreset;
  const calls = [], picked = [];
  api.validatePreset = async (id, params) => { calls.push({ id, params }); };
  const view = await mount(createElement(ActionPicker, { initialId: "text.type", current: { type: "preset", id: "text.type", params: { text: "hello" } }, onPick: (a) => picked.push(a), onClose() {} }));
  try {
    const field = view.el.querySelector("textarea");
    await key(field, "Enter");
    assert.equal(calls.length, 0);
    await key(field, "Enter", { ctrlKey: true });
    assert.equal(picked.length, 1);
    assert.equal(calls[0].id, "text.type");
    assert.equal(picked[0].params, calls[0].params);
    await key(field, "Escape");
    await click([...view.el.querySelectorAll('.act-list button')].find((b) => b.textContent.startsWith(t("preset.action.desktop.clipboard_history.name"))));
    assert.equal(calls[1].id, "desktop.clipboard_history");
    assert.deepEqual(calls[1].params, {});
    assert.equal(picked.length, 2);
  } finally { await view.close(); api.validatePreset = original; }
});

test("backend rejection keeps the form open and allows retry", async () => {
  setup();
  const original = api.validatePreset;
  const picked = [];
  api.validatePreset = async () => { throw new Error("validation unavailable"); };
  const view = await mount(createElement(ActionPicker, { initialId: "open.website", onPick: (a) => picked.push(a), onClose() {} }));
  try {
    await click(button(view.el, t("ui.actpick.apply")));
    assert.equal(view.el.querySelector('[role="alert"]').textContent, "validation unavailable");
    assert.equal(picked.length, 0);
    assert.ok(view.el.querySelector(".act-form"));
    api.validatePreset = async () => {};
    await click(button(view.el, t("ui.actpick.apply")));
    assert.equal(picked.length, 1);
  } finally { await view.close(); api.validatePreset = original; }
});

for (const change of ["switch", "edit", "escape", "unmount"]) test(`pending validation is guarded and discarded after ${change}`, async () => {
  setup();
  const original = api.validatePreset;
  let finish, calls = 0;
  const picked = [];
  api.validatePreset = () => { calls++; return new Promise((resolve) => { finish = resolve; }); };
  const view = await mount(createElement(ActionPicker, { initialId: "open.website", onPick: (a) => picked.push(a), onClose() {} }));
  let unmounted = false;
  try {
    const field = view.el.querySelector('[data-param="url"]');
    await key(field, "Enter");
    await key(field, "Enter");
    assert.equal(calls, 1);
    assert.equal(button(view.el, t("ui.actpick.apply")).disabled, true);
    if (change === "switch") await click([...view.el.querySelectorAll('.act-list button')].find((b) => b.textContent.startsWith(t("preset.action.text.type.name"))));
    if (change === "edit") await input(field, "https://changed.example/");
    if (change === "escape") await key(field, "Escape");
    if (change === "unmount") { await view.close(); unmounted = true; }
    await act(async () => finish());
    assert.equal(picked.length, 0);
  } finally { if (!unmounted) await view.close(); api.validatePreset = original; }
});


for (const id of ["text.type", "text.datetime"]) test(`${id} shows a paste delay number field and validates its range before saving`, async () => {
  setup();
  const original = api.validatePreset;
  const calls = [], picked = [];
  api.validatePreset = async (id, params) => {
    calls.push({ id, params });
    if (params.method === "paste" && (!/^\d+$/.test(params.paste_delay_ms) || +params.paste_delay_ms < 50 || +params.paste_delay_ms > 5000)) throw { key: "preset.status.invalid_param", params: { param: "paste_delay_ms" } };
  };
  const view = await mount(createElement(ActionPicker, { initialId: id, current: { type: "preset", id, params: { text: "hello" } }, onPick: (a) => picked.push(a), onClose() {} }));
  try {
    const field = view.el.querySelector('[data-param="paste_delay_ms"]');
    assert.equal(field.type, "number");
    assert.equal(field.min, "50");
    assert.equal(field.max, "5000");
    assert.equal(field.step, "50");
    assert.equal(field.value, "150");
    await input(field, "500");
    await key(field, "Enter");
    assert.equal(picked.length, 1);
    assert.equal(picked[0].params.paste_delay_ms, "500");
    assert.equal(picked[0].params, calls[0].params);
    for (const invalid of ["49", "5001", "150.5"]) {
      await input(field, invalid);
      await key(field, "Enter");
      assert.equal(picked.length, 1);
      assert.equal(view.el.querySelector('[role="alert"]').textContent, t("preset.status.invalid_param"));
      assert.ok(document.activeElement === field, "焦点应回到等待时间输入框");
    }
    await click(button(view.el, t("preset.choice.type")));
    assert.equal(view.el.querySelector('[data-param="paste_delay_ms"]'), null);
    await click(button(view.el, t("ui.actpick.apply")));
    assert.equal(picked.length, 2);
    assert.equal(picked[1].params.method, "type");
    assert.equal("paste_delay_ms" in picked[1].params, false);
  } finally { await view.close(); api.validatePreset = original; }
});

test("send a shortcut records custom keys inline and picks a key sequence", async () => {
  setup();
  const picked = [];
  let closed = 0;
  const view = await mount(createElement(ActionPicker, { onPick: (a) => picked.push(a), onClose: () => closed++ }));
  const head = view.el.querySelector(".act-custom-head");
  assert.ok(head.textContent.includes(t("ui.actpick.send_keys")));
  await click(head);
  const field = view.el.querySelector(".act-custom-form .keys-input input");
  const apply = () => view.el.querySelector(".act-custom-form .btn.primary");
  assert.ok(apply().disabled, "没有按键时不能选用");
  await input(field, "^+k");
  // 后端判定无效：留在表单并提示
  api.validateKeys = async () => "bad keys";
  await click(apply());
  assert.equal(picked.length, 0);
  assert.ok(view.el.querySelector(".act-custom-form .field-error").textContent.includes("bad keys"));
  api.validateKeys = async () => null;
  await click(apply());
  assert.deepEqual(picked, [{ type: "key_sequence", keys: "^+k" }]);
  // Esc 先收起表单，再关闭选择器
  await key(view.el.querySelector(".act-custom-form .keys-input input"), "Escape");
  assert.equal(view.el.querySelector(".act-custom-form"), null);
  assert.equal(closed, 0);
  await view.close();
});

test("send a shortcut replaces the keys of an existing key sequence in the editor", async () => {
  setup();
  api.validateKeys = async () => null;
  let latest;
  function Harness() {
    const [action, change] = useState({ type: "key_sequence", keys: "^c" });
    latest = action;
    return createElement(ActionEditor, { action, onChange: change });
  }
  const view = await mount(createElement(Harness));
  await click([...view.el.querySelectorAll(".action-picker-bar .btn")][0]);
  await click(document.querySelector(".act-custom-head"));
  await input(document.querySelector(".act-custom-form .keys-input input"), "^+k");
  await click(document.querySelector(".act-custom-form .btn.primary"));
  assert.equal(latest.keys, "^+k");
  assert.equal(view.el.querySelector(".keys-input input").value, "^+k");
  await view.close();
});

test("list rows show concrete action details with full text on hover (#164)", () => {
  setup();
  const folder = { ...fixture.presets.find((p) => p.id === "open.website"), id: "open.folder", name_key: "preset.action.open.folder.name", params: [{ name: "path", label_key: "preset.param.path", kind: { type: "path", kind: "folder" }, default: { kind: "literal", value: "" } }] };
  const app = { ...folder, id: "open.app", name_key: "preset.action.open.app.name", params: [{ name: "app", label_key: "preset.param.app", kind: { type: "app" }, default: { kind: "literal", value: "" } }, { name: "elevate", label_key: "ui.action.elevate", kind: { type: "elevate" }, default: { kind: "literal", value: "false" } }] };
  actions.initActionCatalog({ ...fixture, presets: [...fixture.presets, folder, app] });
  const d = (action) => keys.actionDetail(action);
  const tip = (type, value) => t("ui.list.detail_tip", { type, value });

  const site = d({ type: "preset", id: "open.website", params: { url: "https://www.baidu.com/s?wd=1" } });
  assert.equal(site.text, "baidu.com");
  assert.equal(site.tip, tip(t("preset.action.open.website.name"), "https://www.baidu.com/s?wd=1"));
  assert.deepEqual(d({ type: "preset", id: "open.website", params: { url: " " } }), { text: t("ui.list.not_set"), muted: true });
  assert.equal(d({ type: "preset", id: "open.website" }).text, "mousetroke.com", "未填参数时按默认值显示");

  assert.equal(d({ type: "preset", id: "text.search", params: { engine: "baidu" } }).text, t("preset.choice.baidu"));
  assert.equal(d({ type: "preset", id: "text.search", params: { engine: "custom", url: "https://cn.bing.com/search?q=%MS_SELECTED_TEXT%" } }).text, "cn.bing.com");
  assert.equal(d({ type: "preset", id: "text.datetime", params: { format: "date_iso" } }).text, t("preset.choice.date_iso"));
  assert.equal(d({ type: "preset", id: "text.datetime", params: { format: "custom", custom_format: "YYYY/MM" } }).text, "YYYY/MM");
  const typed = d({ type: "preset", id: "text.type", params: { text: "\n您好\n第二行" } });
  assert.equal(typed.text, keys.quote("您好…"));
  assert.equal(typed.tip, tip(t("preset.action.text.type.name"), "您好\n第二行"));

  assert.equal(d({ type: "preset", id: "open.folder", params: { path: "C:\\Users\\me\\Downloads\\" } }).text, "Downloads");
  assert.equal(d({ type: "preset", id: "open.folder", params: { path: "D:\\" } }).text, "D:\\");
  assert.equal(d({ type: "preset", id: "open.app", params: { app: "C:\\Apps\\chrome.exe", elevate: "true" } }).text, `chrome.exe · ${t("ui.list.detail_admin")}`);

  assert.equal(d({ type: "launch_app", exe: "C:\\Windows\\notepad.exe", args: "a.txt" }).text, "notepad.exe a.txt");
  assert.equal(d({ type: "open_url", url_template: "https://example.org/x?q={MS_SELECTED_TEXT}" }).text, "example.org");
  assert.deepEqual(d({ type: "shell", script: "echo secret" }), { text: t("action.shell") }, "脚本只显示类型");
  assert.deepEqual(d({ type: "lua", code: "-- x" }), { text: t("action.lua") });
  const menu = d({ type: "menu", columns: 1, items: ["a", "b", "c", "d"].map((label) => ({ label, action: { type: "key_sequence", keys: "^c" } })) });
  assert.equal(menu.text, keys.quoteJoin(["a", "b", "c"]) + "…");
  assert.equal(d({ type: "key_sequence", keys: "^s" }), undefined, "按键仍用按键标签");
  assert.equal(d({ type: "preset", id: "browser.close_tab" }), undefined);
  setup();
});

test("single click selects, double click / Enter / edit button / context menu open the editor (#164)", async () => {
  setup();
  const calls = [];
  const base = { ...keys.newBinding(), disabled: false, draft: undefined, actionUnselected: undefined, pattern: [{ type: "press", key: "mouse:right" }, { type: "trace", points: [50, 50, 50, 100] }] };
  const bindings = [
    { ...base, uiId: "a", name: "百度", action: { type: "preset", id: "open.website", params: { url: "https://www.baidu.com/" } } },
    { ...base, uiId: "b", name: "必应", action: { type: "preset", id: "open.website", params: { url: "https://www.bing.com/" } } },
  ];
  const props = { pauseOnFullscreen: true, scope: { id: "g", kind: "global", name: "g", bindings }, tab: "gesture", filter: "all", clash: new Map(), onSelect: (i) => calls.push(["select", i]), onOpen: (i) => calls.push(["open", i]), onTab() {}, onFilter() {}, onAdd() {}, onDelete() {}, onDuplicate() {}, onToggle: (i) => calls.push(["toggle", i]), onScopeChange() {}, onDeleteScope() {} };
  const view = await mount(createElement(BindingList, { ...props, selected: null }));
  const rows = () => [...view.el.querySelectorAll(".row")];
  assert.deepEqual(rows().map((r) => r.querySelector(".row-action-text").textContent), ["baidu.com", "bing.com"]);

  await click(rows()[1]);
  assert.deepEqual(calls.splice(0), [["select", 1]]);
  await act(async () => rows()[1].dispatchEvent(new dom.window.MouseEvent("dblclick", { bubbles: true })));
  assert.deepEqual(calls.splice(0).filter(([k]) => k === "open"), [["open", 1]]);
  await click(rows()[0].querySelector(".row-edit"));
  assert.deepEqual(calls.splice(0), [["open", 0]], "编辑按钮不触发选中");
  await click(rows()[0].querySelector(".switch"));
  assert.deepEqual(calls.splice(0), [["toggle", 0]]);
  await act(async () => rows()[0].querySelector(".switch").dispatchEvent(new dom.window.MouseEvent("dblclick", { bubbles: true })));
  assert.deepEqual(calls.splice(0), [], "双击开关不打开面板");

  await view.render(createElement(BindingList, { ...props, selected: 1 }));
  await key(view.el.querySelector(".rows"), "Enter");
  assert.deepEqual(calls.splice(0), [["open", 1]]);
  await key(rows()[0].querySelector(".row-edit"), " ");
  await key(rows()[0].querySelector(".row-edit"), "Enter");
  assert.deepEqual(calls.splice(0), [], "行内按钮上的空格、回车不作用于选中行");

  await act(async () => rows()[0].dispatchEvent(new dom.window.MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 5, clientY: 5 })));
  const edit = [...document.querySelectorAll(".gesture-context-menu [role=menuitem]")].find((b) => b.textContent === t("ui.list.edit"));
  await click(edit);
  assert.deepEqual(calls.splice(0), [["open", 0]]);
  await view.close();
});

test("hold-left trigger keeps keys and mouse clicks, offers no trace or wheel (#163, #190)", async () => {
  setup();
  const binding = { ...keys.newBinding(), disabled: false, draft: undefined, actionUnselected: undefined, action: { type: "key_sequence", keys: "^c" },
    pattern: [{ type: "press", key: "mouse:right" }, { type: "trace", points: [0, 0, 0, 50] }, { type: "press", key: "kb:66" }, { type: "press", key: "wheel:1" }] };
  const view = await mountGestureEditor(binding, true);
  const left = [...view.el.querySelectorAll(".pattern-editor .segmented button")].find((b) => b.textContent === keys.buttonPhrase("left", "hold"));
  await click(left);
  assert.deepEqual(view.binding.pattern, [{ type: "press", key: "mouse:left" }, { type: "press", key: "kb:66" }], "切到左键只保留键盘键和鼠标键");
  assert.ok(view.el.textContent.includes(t("ui.pattern.left_keys_help")));
  assert.equal(view.el.querySelector(".recorder, .shape-recorder"), null, "左键不显示录制画布");
  await click(view.el.querySelector(".chip-add"));
  const items = [...view.el.querySelectorAll(".add-step [role=menuitem]")];
  assert.deepEqual(items.map((b) => b.textContent), [...["right", "middle", "x1", "x2"].map((b) => keys.buttonName(b)), t("ui.pattern.hold_key")], "只能添加鼠标键和键盘键");
  await view.close();

  assert.equal(keys.hasConflictPattern([{ type: "press", key: "mouse:left" }]), false, "只有左键不算完成");
  assert.equal(keys.hasConflictPattern([{ type: "press", key: "mouse:left" }, { type: "press", key: "kb:17" }]), false, "修饰键不算");
  assert.equal(keys.hasConflictPattern([{ type: "press", key: "mouse:left" }, { type: "trace", points: [0, 0, 0, 50] }]), false);
  assert.equal(keys.hasConflictPattern([{ type: "press", key: "mouse:left" }, { type: "press", key: "kb:69" }, { type: "press", key: "kb:87" }]), true);
  assert.equal(keys.hasConflictPattern([{ type: "press", key: "mouse:left" }, { type: "press", key: "mouse:right" }]), true, "按住左键点右键");
  assert.equal(keys.hasConflictPattern([{ type: "press", key: "mouse:left" }, { type: "press", key: "mouse:left" }]), false, "左键不能接左键");
});

test("hold-left can be followed by a single wheel step and nothing else (#217)", async () => {
  setup();
  const L = { type: "press", key: "mouse:left" };
  const base = { ...keys.newBinding(), disabled: false, draft: undefined, actionUnselected: undefined, action: { type: "key_sequence", keys: "^c" } };
  let view = await mountGestureEditor({ ...base, pattern: [L] }, true);
  await click(view.el.querySelector(".chip-add"));
  const wheelUp = [...view.el.querySelectorAll(".add-step [role=menuitem]")].find((b) => b.textContent === t("ui.pattern.wheel_up"));
  assert.ok(wheelUp, "还没加步骤时可以选滚轮");
  await click(wheelUp);
  assert.deepEqual(view.binding.pattern, [L, { type: "press", key: "wheel:-1" }]);
  assert.equal(view.el.querySelector(".chip-add"), null, "滚轮只能单独一步，不能再加");
  await view.close();

  // 已有键时不再提供滚轮
  view = await mountGestureEditor({ ...base, pattern: [L, { type: "press", key: "kb:66" }] }, true);
  await click(view.el.querySelector(".chip-add"));
  assert.ok(![...view.el.querySelectorAll(".add-step [role=menuitem]")].some((b) => b.textContent === t("ui.pattern.wheel_up")));
  await view.close();

  // 右键 + 滚轮切到左键：保留滚轮
  view = await mountGestureEditor({ ...base, pattern: [{ type: "press", key: "mouse:right" }, { type: "press", key: "wheel:1" }] }, true);
  await click([...view.el.querySelectorAll(".pattern-editor .segmented button")].find((b) => b.textContent === keys.buttonPhrase("left", "hold")));
  assert.deepEqual(view.binding.pattern, [L, { type: "press", key: "wheel:1" }]);
  await view.close();

  assert.equal(keys.hasConflictPattern([L, { type: "press", key: "wheel:-1" }]), true);
  assert.equal(keys.hasConflictPattern([L, { type: "press", key: "wheel:-1" }, { type: "press", key: "kb:66" }]), false);
  assert.equal(keys.hasConflictPattern([L, { type: "press", key: "kb:66" }, { type: "press", key: "wheel:1" }]), false);
});

test("a new gesture's picker reopens on the last category clicked; an existing action still opens its own (#198)", async (t_) => {
  setup();
  // 其他用例依赖“没有 localStorage”的环境，只在这里临时提供
  globalThis.localStorage = dom.window.localStorage;
  t_.after(() => { localStorage.clear(); delete globalThis.localStorage; });
  const pressed = (el) => el.querySelector(".act-cat.on")?.textContent;
  let view = await mount(createElement(ActionPicker, { onPick() {}, onClose() {} }));
  assert.equal(pressed(view.el), t("preset.category.common"));
  await click(button(view.el, t("preset.category.text")));
  await view.close();
  view = await mount(createElement(ActionPicker, { onPick() {}, onClose() {} }));
  assert.equal(pressed(view.el), t("preset.category.text"));
  await view.close();
  view = await mount(createElement(ActionPicker, { current: { type: "preset", id: "mousetroke.cheatsheet" }, onPick() {}, onClose() {} }));
  assert.equal(pressed(view.el), t("preset.category.mousetroke"));
  await view.close();
  // 搜索时的结果不算“停留的分类”
  view = await mount(createElement(ActionPicker, { onPick() {}, onClose() {} }));
  await input(view.el.querySelector("input.search"), "网站");
  await view.close();
  view = await mount(createElement(ActionPicker, { onPick() {}, onClose() {} }));
  assert.equal(pressed(view.el), t("preset.category.text"));
  await view.close();
});

test("send-keys and open actions share one quick row; only one form opens at a time (#198)", async () => {
  setup();
  const template = actions.findPreset("open.website");
  const extra = ["app", "file", "folder"].map((kind) => ({ ...template, id: `open.${kind}`, name_key: `preset.action.open.${kind}.name`, params: [{ ...template.params[0], default: { kind: "literal", value: "" } }] }));
  actions.initActionCatalog({ ...fixture, presets: [...fixture.presets, ...extra] });
  const picked = [];
  const view = await mount(createElement(ActionPicker, { onPick: (a) => picked.push(a), onClose() {} }));
  const row = () => view.el.querySelector(".act-quick");
  const names = () => [...row().querySelectorAll("button")].map((b) => b.textContent);
  const expected = [t("ui.actpick.send_keys"), ...["app", "file", "folder", "website"].map((k) => t(`ui.actpick.open_${k}`))];
  assert.deepEqual(names(), expected);
  await click(button(view.el, t("preset.category.browser")));
  assert.deepEqual(names(), expected, "任何分类下都在");
  // 先展开发送快捷键，再点打开程序：只剩打开程序的表单，且刚打开不提示必填
  await click(view.el.querySelector(".act-custom-head"));
  assert.ok(view.el.querySelector(".act-custom-form"));
  await click(button(row(), t("ui.actpick.open_app")));
  assert.equal(view.el.querySelector(".act-custom-form"), null, "同一时间只展开一个表单");
  assert.equal(view.el.querySelectorAll(".act-form").length, 1);
  assert.equal(button(row(), t("ui.actpick.open_app")).getAttribute("aria-pressed"), "true");
  assert.ok(!view.el.textContent.includes(t("ui.actpick.required")), "刚打开不提示必填");
  await key(view.el.querySelector("#param-url"), "Enter");
  assert.ok(view.el.textContent.includes(t("ui.actpick.required")), "按回车确认后才提示必填");
  await click(button(row(), t("ui.actpick.open_website")));
  assert.ok(!view.el.textContent.includes(t("ui.actpick.required")), "换一个表单重新开始");
  await input(view.el.querySelector("#param-url"), "https://example.com/");
  await click(view.el.querySelector(".act-form .btn.primary"));
  assert.deepEqual(picked, [{ type: "preset", id: "open.website", params: { url: "https://example.com/" } }]);
  // “打开”分类本身不重复显示打开按钮；搜索时不显示
  await click(button(view.el, t("preset.category.open")));
  assert.deepEqual(names(), [t("ui.actpick.send_keys")]);
  await input(view.el.querySelector("input.search"), "网站");
  assert.deepEqual(names(), []);
  assert.ok(row().textContent.includes(t("ui.actpick.search_all_cats")));
  await view.close();
});

test("the right pane shows the current row's configuration, ignores the mouse passing by, and confirms from its own button", async () => {
  setup();
  const picked = [];
  let closed = 0;
  const view = await mount(createElement(ActionPicker, { onPick: (a) => picked.push(a), onClose: () => { closed += 1; } }));
  const heading = () => view.el.querySelector(".act-pane h3").textContent;
  const search = view.el.querySelector("input.search");
  const name = (id) => t(`preset.action.${id}.name`);
  const rows = () => [...view.el.querySelectorAll('.act-list [role="option"]')];
  const move = (el) => act(async () => el.dispatchEvent(new dom.window.MouseEvent("mousemove", { bubbles: true })));
  try {
    await click(button(view.el, t("preset.category.text")));
    assert.equal(heading(), name("text.type"));
    await key(search, "ArrowDown");
    assert.equal(heading(), name("text.search"), "右栏跟着当前行");
    await click(rows()[0].querySelector("button"));
    assert.ok(view.el.querySelector(".act-pane.act-form textarea"));
    await move(rows()[1]);
    assert.equal(heading(), name("text.type"), "配置打开后，鼠标经过别的行不换");
    assert.equal(rows()[0].getAttribute("aria-selected"), "true");
    const text = view.el.querySelector(".act-pane textarea");
    await act(async () => {
      Object.getOwnPropertyDescriptor(dom.window.HTMLTextAreaElement.prototype, "value").set.call(text, "写到一半");
      text.dispatchEvent(new dom.window.Event("input", { bubbles: true }));
    });
    await key(search, "ArrowDown");
    assert.equal(heading(), name("text.search"));
    assert.ok(view.el.querySelector(".act-pane.act-form"), "不用点，直接显示这个动作的配置");
    await click(rows()[0].querySelector("button"));
    assert.equal(view.el.querySelector(".act-pane textarea").value, "写到一半", "换走再回来，改过的还在");
    // 无参数的动作：右栏的“选用”等于点那一行
    await click(button(view.el, t("preset.category.browser")));
    await click(button(view.el.querySelector(".act-pane"), t("ui.actpick.apply")));
    assert.deepEqual(picked, [{ type: "preset", id: "browser.close_tab" }]);
    await click(button(view.el.querySelector(".act-pane"), t("common.cancel")));
    assert.equal(closed, 1);
    // “高级”是单独的分类
    await click(button(view.el.querySelector(".act-cats"), t("ui.actpick.cat_advanced")));
    assert.ok(rows().some((r) => r.textContent === t("action.shell")));
    assert.equal(heading(), t("action.shell"));
  } finally { await view.close(); }
});

test("choices are segmented when they fit one line, listed when explained, and searchable otherwise", async () => {
  setup();
  const choice = (name, label_keys, value) => ({ name, label_key: "preset.param.engine", kind: { type: "choice", choices: label_keys.map((k) => ({ value: k.split(".").pop(), label_key: k })) }, default: { kind: "literal", value } });
  const langs = ["zh_cn", "zh_tw", "en_us", "es_es", "fr_fr", "de_de", "ja_jp", "pt_br", "ru_ru"].map((l) => `lang.name.${l}`);
  const preset = { ...actions.findPreset("open.website"), id: "test.choices", params: [
    choice("short", ["preset.choice.google", "preset.choice.baidu"], "google"),
    choice("long", ["preset.choice.ocr_gesture", "preset.choice.ocr_adjust", "preset.action.capture.llm.name"], "ocr_gesture"),
    choice("explained", ["preset.choice.ocr_auto", "preset.choice.ocr_wechat"], "ocr_auto"),
    choice("many", langs, "zh_cn"),
  ] };
  actions.initActionCatalog({ ...fixture, presets: [...fixture.presets, preset], defaults: { "test.choices": { short: "google", long: "ocr_gesture", explained: "ocr_auto", many: "zh_cn" } } });
  const view = await mount(createElement(ActionPicker, { initialId: "test.choices", onPick() {}, onClose() {} }));
  const field = (name) => view.el.querySelector(`[data-param="${name}"]`).closest(".segmented, .radio-cards, .combo");
  try {
    assert.ok(field("short").classList.contains("segmented"));
    assert.ok(field("long").classList.contains("combo"));
    assert.equal(field("explained").querySelector("small").textContent, t("preset.choice.ocr_auto_help"));
    assert.ok(field("many").classList.contains("combo"));
    assert.equal(field("many").querySelector("input").value, t("lang.name.zh_cn"));
  } finally { await view.close(); }
});

/** “截图”分类里的几个动作，形状与真实目录一致。 */
function captureCatalog() {
  const param = (name, choices, extra = {}) => ({ name, label_key: `preset.param.${name}`, kind: { type: "choice", choices: choices.map((c) => ({ value: c, label_key: `preset.choice.${c}` })) }, default: { kind: "literal", value: choices[0] }, ...extra });
  const panel = { visible_when: { param: "result", equals: "ocr_panel" } };
  const result = param("result", ["ocr_panel", "ocr_copy"]);
  const native = { status: "implemented", value: { type: "native", value: { type: "ask" } } };
  const system = { status: "implemented", value: { type: "keys", value: "#+s" } };
  const none = { status: "unsupported", value: { reason_key: "preset.status.windows_only" } };
  const preset = (id, params, windows, macos) => ({ id, category: "capture", name_key: `preset.action.${id}.name`, description_key: `preset.action.${id}.description`, aliases_key: `preset.action.${id}.aliases`, params, windows, macos });
  return {
    ...fixture,
    presets: [...fixture.presets,
      preset("capture.ocr", [result, param("service", ["google", "bing"], panel), param("search_engine", ["google", "baidu"], panel)], native, none),
      preset("capture.llm", [param("task", ["llm_explain", "llm_table"]), { name: "prompt", label_key: "preset.param.prompt", kind: { type: "prompt" }, default: { kind: "optional" } }, result], native, none),
      preset("capture.region", [], system, system),
    ],
    defaults: { ...fixture.defaults, "capture.ocr": { result: "ocr_panel", service: "google", search_engine: "google" }, "capture.llm": { task: "llm_explain", prompt: "", result: "ocr_panel" } },
  };
}

test("the capture category explains each row and splits ours from the system's; elsewhere only the system ones show", async () => {
  setup();
  actions.initActionCatalog(captureCatalog());
  let view = await mount(createElement(ActionPicker, { initialId: "capture.ocr", onPick() {}, onClose() {} }));
  try {
    assert.deepEqual([...view.el.querySelectorAll(".act-group")].map((g) => g.textContent), [t("ui.actpick.group_own"), t("ui.actpick.group_system")]);
    assert.equal(view.el.querySelectorAll(".act-list .act-text small").length, 3);
    // 翻译和搜索收在一行里，直接复制时不出现
    assert.ok(view.el.querySelector(".act-more summary").textContent.startsWith(t("ui.actpick.translate_search")));
    await click(button(view.el, t("preset.choice.ocr_copy")));
    assert.equal(view.el.querySelector(".act-more"), null);
  } finally { await view.close(); }
  platform.initPlatform("macos");
  view = await mount(createElement(ActionPicker, { initialId: "capture.region", onPick() {}, onClose() {} }));
  try {
    assert.equal(view.el.querySelectorAll('[role="option"]').length, 1);
    assert.equal(view.el.querySelector(".act-group"), null);
  } finally { await view.close(); platform.initPlatform("windows"); }
});

test("the request keeps drafts per task, saves only what was changed, and can be restored", async () => {
  setup();
  actions.initActionCatalog(captureCatalog());
  const picked = [];
  const view = await mount(createElement(ActionPicker, { initialId: "capture.llm", onPick: (a) => picked.push(a.params), onClose() {} }));
  const text = () => view.el.querySelector(".act-pane textarea");
  const write = (value) => act(async () => {
    Object.getOwnPropertyDescriptor(dom.window.HTMLTextAreaElement.prototype, "value").set.call(text(), value);
    text().dispatchEvent(new dom.window.Event("input", { bubbles: true }));
  });
  const task = (id) => click(button(view.el, t(`preset.choice.${id}`)));
  const apply = () => button(view.el, t("ui.actpick.apply"));
  try {
    assert.equal(text().value, t("preset.prompt.llm_explain"));
    assert.equal(button(view.el, t("ui.actpick.prompt_reset")), undefined);
    await click(apply());
    assert.deepEqual(picked.at(-1), { task: "llm_explain", result: "ocr_panel" }, "没改过就不存文字，以后跟随界面语言");
    await write("用一句话说明");
    await task("llm_table");
    assert.equal(text().value, t("preset.prompt.llm_table"));
    await task("llm_explain");
    assert.equal(text().value, "用一句话说明", "换来换去不丢");
    await click(apply());
    assert.deepEqual(picked.at(-1), { task: "llm_explain", prompt: "用一句话说明", result: "ocr_panel" });
    await write("  ");
    assert.equal(apply().disabled, true);
    assert.ok(view.el.textContent.includes(t("ui.actpick.required")));
    await click(button(view.el, t("ui.actpick.prompt_reset")));
    assert.equal(text().value, t("preset.prompt.llm_explain"));
  } finally { await view.close(); }
});

test("an untouched request is listed by its task name, a changed one as custom", () => {
  setup();
  actions.initActionCatalog(captureCatalog());
  const text = (params) => keys.actionDetail({ type: "preset", id: "capture.llm", params }).text;
  assert.equal(text({ task: "llm_table" }), t("preset.choice.llm_table"));
  assert.ok(text({ task: "llm_table", prompt: "只要金额" }).includes(t("ask.custom")));
  // 搜索引擎的默认值仍跟随界面语言
  assert.equal(keys.actionDetail({ type: "preset", id: "text.search", params: {} }).text, t("preset.choice.baidu"));
});

test("menu items use accordion expand, direct ActionPicker add with auto-naming, Alt+Arrow reorder, dividers, preview and undo toast (#294)", async () => {
  setup();
  const item = (label, action) => ({ label, action });
  const items = [
    item("a", { type: "launch_app", exe: "C:\\x\\notepad++.exe" }),
    item("b", { type: "key_sequence", keys: "" }),
    item("c", { type: "shell", script: "" }),
  ];
  let store;
  const toasts = [];
  function Harness() {
    store = useConfigStore({ scopes: [{ id: "g", bindings: [{ ...keys.newBinding(), draft: undefined, action: { type: "menu", columns: 1, items } }] }] });
    return createElement(ActionEditor, {
      action: store.config.scopes[0].bindings[0].action,
      onChange: (action, key) => store.edit((c) => updateBinding(c, 0, 0, (b) => ({ ...b, action })), key),
      onNotifyUndo: (text) => toasts.push(text),
    });
  }
  const view = await mount(createElement(Harness));
  const rows = () => [...view.el.querySelectorAll(".menu-item")];
  const row = (label) => rows().find((r) => r.querySelector("input.menu-item-name").value === label);
  const line = (label) => row(label).querySelector(".menu-item-action");
  const tool = (label, key) => row(label).querySelector(`[aria-label="${t(key)}"]`);
  const opened = () => rows().filter((r) => {
    const open = r.querySelector(".menu-item-action").getAttribute("aria-expanded") === "true";
    assert.equal(r.querySelector(".menu-item-body").hidden, !open);
    return open;
  }).map((r) => r.querySelector("input.menu-item-name").value);

  assert.deepEqual(opened(), []);
  assert.equal(line("a").textContent, `a ${t("action.launch_app")} · notepad++.exe`);
  assert.equal(line("b").textContent, `b ${t("ui.actpick.unselected")}`);
  assert.equal(line("c").textContent, `c ${t("action.shell")} · ${t("ui.list.not_set")}`);
  // 未配置完整的项显示橙色圆点提示，完整的项不显示
  assert.equal(!!row("a").querySelector(".menu-item-unusable-dot"), false);
  assert.equal(!!row("b").querySelector(".menu-item-unusable-dot"), true);
  assert.equal(!!row("c").querySelector(".menu-item-unusable-dot"), true);

  await click(row("a").querySelector("input.menu-item-name"));
  assert.deepEqual(opened(), [], "点名称框不展开");

  // 手风琴展开：展开新项时自动收起旧项
  await click(row("b").querySelector(".menu-item-arrow"));
  assert.deepEqual(opened(), ["b"]);
  await click(line("c"));
  assert.deepEqual(opened(), ["c"]);
  await click(line("c"));
  assert.deepEqual(opened(), []);

  // 点「+ 添加菜单项」直接弹出 ActionPicker；取消不留空白项
  await click(button(view.el, t("ui.action.add_menu_item")));
  assert.ok(view.el.querySelector(".act-modal"), "直接弹出动作选择器");
  await click(button(view.el, t("common.cancel")));
  assert.equal(view.el.querySelector(".act-modal"), null);
  assert.equal(rows().length, 3, "取消不留空白项");

  // 选中预置动作「关闭标签页」：自动插入并用动作名填充
  await click(button(view.el, t("ui.action.add_menu_item")));
  const closeTabName = t("preset.action.browser.close_tab.name");
  await input(view.el.querySelector(".act-modal .search"), closeTabName);
  await click(view.el.querySelector("#actpick-opt-0 button"));
  assert.equal(rows().length, 4);
  assert.ok(row(closeTabName), "自动用动作名填充名称");
  assert.deepEqual(opened(), [], "已配置完整的预置项添加后保持收起");

  // Alt+↑ 调整顺序并保持展开态，改名与修改按键后仍保持展开
  await click(line("b"));
  assert.deepEqual(opened(), ["b"]);
  await key(row("b"), "ArrowUp", { altKey: true });
  assert.deepEqual(rows().map((r) => r.querySelector("input.menu-item-name").value), ["b", "a", "c", closeTabName]);
  assert.deepEqual(opened(), ["b"]);
  await input(row("b").querySelector("input.menu-item-name"), "b2");
  await input(row("b2").querySelector(".keys-input input"), "^c");
  assert.deepEqual(opened(), ["b2"]);
  assert.match(line("b2").textContent, /Ctrl/);
  assert.equal(!!row("b2").querySelector(".menu-item-unusable-dot"), false);

  // 就地插入分隔线与删除分隔线
  await click(view.el.querySelector(".menu-gap-btn"));
  assert.equal(view.el.querySelectorAll(".menu-divider").length, 1);
  await click(view.el.querySelector(".menu-divider-del"));
  assert.equal(view.el.querySelectorAll(".menu-divider").length, 0);

  // 顶部轻量预览切换
  await click(view.el.querySelector(".menu-preview-toggle"));
  assert.ok(view.el.querySelector(".menu-card-preview"));
  assert.equal(view.el.querySelectorAll(".menu-card-row").length, 4);

  // 删除菜单项：焦点保留在列表内，触发撤销提示，撤销后恢复
  await click(tool("a", "ui.action.delete_item"));
  assert.ok(document.activeElement === tool("c", "ui.action.delete_item"), "删除后焦点留在列表里");
  assert.deepEqual(toasts, [t("ui.app.deleted", { name: "a" })]);
  assert.deepEqual(opened(), ["b2"]);
  await act(async () => store.undo());
  assert.deepEqual(rows().map((r) => r.querySelector("input.menu-item-name").value), ["b2", "a", "c", closeTabName]);
  assert.deepEqual(opened(), ["b2"]);
  await view.close();
});

test("inline swap keeps scripts and memory, shell auto-naming hides script, nested submenus isolate reorder and propagate undo", async () => {
  setup();
  const initial = {
    type: "menu",
    columns: 1,
    items: [
      { label: "A", action: { type: "shell", script: "echo KEEP" } },
      { label: "Sub", action: { type: "menu", columns: 1, items: [
        { label: "X", action: { type: "key_sequence", keys: "^c" } },
        { label: "Y", action: { type: "key_sequence", keys: "^v" } },
      ] } },
      { label: "B", action: { type: "key_sequence", keys: "^z" } },
    ],
  };
  let store;
  const toasts = [];
  function Harness() {
    store = useConfigStore({ scopes: [{ id: "g", bindings: [{ ...keys.newBinding(), draft: undefined, action: initial }] }] });
    return createElement(ActionEditor, {
      action: store.config.scopes[0].bindings[0].action,
      menuLook: { style: "light_blue", size: "large", theme: "dark" },
      onChange: (action, key) => store.edit((c) => updateBinding(c, 0, 0, (b) => ({ ...b, action })), key),
      onNotifyUndo: (text) => toasts.push(text),
    });
  }
  const view = await mount(createElement(Harness));
  const outerFields = () => view.el.querySelector(".menu-fields");
  const directRows = (container) => [...container.querySelectorAll(":scope > .menu-item")];
  const labelsOf = (container) => directRows(container).map((r) => r.querySelector(":scope > .menu-item-head input.menu-item-name").value);

  // 1. 行内更换重选同类型 Shell 不覆盖脚本；切到 Lua 再切回 Shell 恢复原脚本
  const pickAdvanced = async (rowEl, nameKey) => {
    await click(rowEl.querySelector(`:scope > .menu-item-head [aria-label="${t("ui.actpick.change")}"]`));
    await input(view.el.querySelector(".act-modal .search"), t(nameKey));
    const opt = [...view.el.querySelectorAll("#actpick-list button")].find((b) => b.textContent === t(nameKey));
    await click(opt);
  };
  await pickAdvanced(directRows(outerFields())[0], "action.shell");
  assert.equal(store.config.scopes[0].bindings[0].action.items[0].action.script, "echo KEEP");
  await pickAdvanced(directRows(outerFields())[0], "action.lua");
  assert.equal(store.config.scopes[0].bindings[0].action.items[0].action.type, "lua");
  await pickAdvanced(directRows(outerFields())[0], "action.shell");
  assert.deepEqual(store.config.scopes[0].bindings[0].action.items[0].action, { type: "shell", script: "echo KEEP" });

  // 2. 新增 Shell 并输入私密命令：菜单名保持本地化动作名，不泄漏命令首行
  await click(outerFields().querySelector(":scope > .menu-fields-foot button"));
  await input(view.el.querySelector(".act-modal .search"), t("action.shell"));
  await click([...view.el.querySelectorAll("#actpick-list button")].find((b) => b.textContent === t("action.shell")));
  const newShellRow = directRows(outerFields())[3];
  const ta = newShellRow.querySelector("textarea");
  await act(async () => {
    Object.getOwnPropertyDescriptor(dom.window.HTMLTextAreaElement.prototype, "value").set.call(ta, "echo DEMO_PRIVATE\necho 2");
    ta.dispatchEvent(new dom.window.Event("input", { bubbles: true }));
  });
  assert.equal(store.config.scopes[0].bindings[0].action.items[3].label, t("action.shell"));

  // 3a. 展开嵌套子菜单，对子项 X 按 Alt+↓ 只调整子菜单内部顺序，不动外层顺序
  await click(directRows(outerFields())[1].querySelector(":scope > .menu-item-head .menu-item-action"));
  const subFields = directRows(outerFields())[1].querySelector(":scope > .menu-item-body .menu-fields");
  await key(directRows(subFields)[0], "ArrowDown", { altKey: true });
  assert.deepEqual(labelsOf(subFields), ["Y", "X"]);
  assert.deepEqual(labelsOf(outerFields()).slice(0, 3), ["A", "Sub", "B"]);

  // 3b. 删除子项触发撤销提示，且预览配置已透传到子菜单
  await click(directRows(subFields)[1].querySelector(`:scope > .menu-item-head [aria-label="${t("ui.action.delete_item")}"]`));
  assert.deepEqual(toasts, [t("ui.app.deleted", { name: "X" })]);
  await click(subFields.querySelector(".menu-preview-toggle"));
  assert.ok(subFields.querySelector(".menu-drawer-preview.preview-dark"));

  // 3c. 外层拖拽只读本层行坐标，不受嵌套子项 data-index 干扰
  const outer = directRows(outerFields());
  outer.forEach((r, idx) => { r.getBoundingClientRect = () => ({ top: idx * 50, height: 40 }); });
  directRows(subFields).forEach((r) => { r.getBoundingClientRect = () => ({ top: 1000, height: 40 }); });
  const handle = outer[0].querySelector(":scope > .menu-item-head .menu-drag-handle");
  await act(async () => handle.dispatchEvent(new dom.window.PointerEvent("pointerdown", { pointerId: 1, button: 0, buttons: 1, clientY: 10, bubbles: true })));
  await act(async () => handle.dispatchEvent(new dom.window.PointerEvent("pointermove", { pointerId: 1, buttons: 1, clientY: 220, bubbles: true })));
  await act(async () => handle.dispatchEvent(new dom.window.PointerEvent("pointerup", { pointerId: 1, clientY: 220, bubbles: true })));
  assert.deepEqual(labelsOf(outerFields()).slice(0, 3), ["Sub", "B", t("action.shell")]);
  assert.equal(labelsOf(outerFields())[3], "A");

  await view.close();
});

test("Mac offers local and AI recognition, keeps WeChat as automatic and requires macOS 14 for capture actions", async () => {
  setup();
  platform.initPlatform("macos");
  const native = { status: "implemented", value: { type: "native", value: { type: "ocr" } } };
  const catalog = captureCatalog();
  const ocr = catalog.presets.find((p) => p.id === "capture.ocr");
  ocr.params = [{ name: "engine", label_key: "preset.param.ocr_engine", kind: { type: "choice", choices: ["ocr_auto", "ocr_wechat", "ocr_system", "ocr_llm"].map((c) => ({ value: c, label_key: `preset.choice.${c}` })) }, default: { kind: "literal", value: "ocr_auto" } }];
  catalog.defaults["capture.ocr"] = { engine: "ocr_auto" };
  ocr.macos = native;
  const ask = catalog.presets.find((p) => p.id === "capture.llm");
  ask.macos = ask.windows;
  catalog.presets.push({ ...ask, id: "capture.pin", params: [] });
  api.llmGet = async () => ({ vendors: JSON.parse(readFileSync(new URL("../../../mousetroke-core/assets/llm-vendors.json", import.meta.url), "utf8")).vendors, choice: null, saved: {} });
  actions.initActionCatalog(catalog);
  const engines = async (engine) => {
    const picked = [];
    const view = await mount(createElement(ActionPicker, { initialId: "capture.ocr", current: { type: "preset", id: "capture.ocr", params: { engine } }, onPick: (a) => picked.push(a.params), onClose() {} }));
    try {
      const names = [...view.el.querySelectorAll("[role=radio] b")].map((b) => b.textContent);
      const on = view.el.querySelector('[role=radio][aria-checked="true"] b').textContent;
      assert.equal(!!view.el.querySelector(".llm-change"), engine === "ocr_llm");
      assert.equal(view.el.querySelector(".llm-modal"), null);
      await click(button(view.el, t("ui.actpick.apply")));
      return { names, on, saved: picked.at(-1).engine };
    } finally { await view.close(); }
  };
  try {
    const [auto, system] = [t("preset.choice.ocr_auto_mac"), t("preset.choice.ocr_system_mac")];
    const llm = t("preset.choice.ocr_llm"), kept = t("preset.choice.ocr_wechat_on_mac");
    assert.deepEqual(await engines("ocr_auto"), { names: [auto, system, llm], on: auto, saved: "ocr_auto" });
    assert.deepEqual(await engines("ocr_wechat"), { names: [kept, system, llm], on: kept, saved: "ocr_wechat" });
    assert.deepEqual(await engines("ocr_llm"), { names: [auto, system, llm], on: llm, saved: "ocr_llm" });
    const picker = await mount(createElement(ActionPicker, { initialId: "capture.ocr", onPick() {}, onClose() {} }));
    try {
      await click(picker.el.querySelectorAll("[role=radio]")[2]);
      assert.ok(picker.el.querySelector(".llm-modal"));
      await click(picker.el.querySelector(".llm-modal .modal-head .icon-btn"));
      assert.equal(picker.el.querySelector('[role=radio][aria-checked="true"] b').textContent, auto);
    } finally { await picker.close(); }
    // macOS 13 及更早：都列出来，写明要 macOS 14。
    const modern = catalog.presets.filter((p) => p.category === "capture" && p.id !== "capture.region");
    const reason = "preset.status.needs_macos_14";
    for (const p of modern) p.macos = { status: "unsupported", value: { reason_key: reason } };
    actions.initActionCatalog(catalog);
    assert.deepEqual(actions.visiblePresets("capture", "").map((p) => p.id), catalog.presets.filter((p) => p.category === "capture").map((p) => p.id));
    for (const { id } of modern) {
      const view = await mount(createElement(ActionPicker, { initialId: id, onPick() {}, onClose() {} }));
      try {
        assert.equal(view.el.querySelector(".field-warn").textContent, t(reason));
        assert.equal(button(view.el, t("ui.actpick.apply")).disabled, true);
      } finally { await view.close(); }
    }
  } finally { platform.initPlatform("windows"); }
});
