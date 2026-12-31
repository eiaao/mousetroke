import assert from "node:assert/strict";
import { after, test } from "node:test";
import { readFileSync } from "node:fs";
import { createServer } from "vite";
import { act, createElement } from "react";
import { JSDOM } from "jsdom";

// 更新对话框显示期间，撤销、重做和拖入程序不能改到后面的配置，也不能离开关于页（对话框会随之消失）。渲染整个设置界面。
const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://localhost/", pretendToBeVisual: true });
const w = dom.window;
Object.assign(globalThis, { window: w, document: w.document, HTMLElement: w.HTMLElement, HTMLInputElement: w.HTMLInputElement, Node: w.Node, Element: w.Element, Event: w.Event, MutationObserver: w.MutationObserver, getComputedStyle: w.getComputedStyle, localStorage: w.localStorage, location: w.location, requestAnimationFrame: w.requestAnimationFrame, cancelAnimationFrame: w.cancelAnimationFrame, IS_REACT_ACT_ENVIRONMENT: true });
Object.defineProperty(globalThis, "navigator", { value: w.navigator, configurable: true });
globalThis.ResizeObserver = w.ResizeObserver = class { observe() {} unobserve() {} disconnect() {} };
globalThis.matchMedia = w.matchMedia = () => ({ matches: false, addEventListener() {}, removeEventListener() {} });
w.HTMLElement.prototype.scrollIntoView = function () {};
w.localStorage.setItem("mousetroke.guide.seen", "1");
const { createRoot } = await import("react-dom/client");
after(() => w.close());
const { mockIPC, mockWindows } = await import("@tauri-apps/api/mocks");
const { emit } = await import("@tauri-apps/api/event");
const { App } = await server.ssrLoadModule("/src/App.tsx");
const { t } = await server.ssrLoadModule("/src/i18n/index.ts");

const wait = (ms) => act(async () => new Promise((r) => setTimeout(r, ms)));
const click = (b) => act(async () => b.click());
const send = (event, payload) => act(async () => { await emit(event, payload); });
const drag = (type, paths = []) => send(`tauri://drag-${type}`, { paths, position: { x: 1, y: 1 } });
const key = (k, extra = {}) => act(async () => document.body.dispatchEvent(new w.KeyboardEvent("keydown", { key: k, metaKey: true, ctrlKey: true, bubbles: true, cancelable: true, ...extra })));
const dialog = () => document.querySelector(".update-dialog");
const about = () => [...document.querySelectorAll(".nav-item")].find((x) => x.textContent.includes(t("ui.sidebar.about")));

test("undo, redo and dropped apps are ignored while the update dialog is running", async (context) => {
  const config = JSON.parse(readFileSync(new URL("../../../../tools/uitest/config.json", import.meta.url), "utf8"));
  const engine = { running: true, autostart: false, exeFound: true };
  const permissions = { accessibility: true, input_monitoring: true, engine_ready: true };
  const resolved = [];
  let install, saved = null;
  const has = (exe) => JSON.stringify(saved).includes(exe);
  mockWindows("main");
  mockIPC((cmd, args) => {
    switch (cmd) {
      case "init_state": return { platform: "macos", permissions, configPath: "/c.json", config, configExists: true, loadError: null, engine, systemLangs: ["zh-CN"], resolvedLang: "zh-CN", actionCatalog: { presets: [], defaults: {}, commonPresetIds: [], knownActionTypes: [], unknownActionKey: "preset.status.unknown" } };
      case "action_catalog": return { presets: [], defaults: {}, commonPresetIds: [], knownActionTypes: [], unknownActionKey: "preset.status.unknown" };
      case "get_permissions": return permissions;
      case "get_engine_status": return engine;
      case "app_info": return { version: "0.4.15" };
      case "save_config": saved = args.config; return null;
      case "resolve_app": resolved.push(args.path); return args.path;
      case "check_update": return { current: "0.4.15", latest: "0.4.16", newer: true, notes_url: "", notes: [] };
      case "install_update": return new Promise((resolve, reject) => { install = { resolve, reject }; });
      case "running_apps": case "installed_apps": case "preset_apps": case "group_templates": return [];
      case "app_names": case "app_icons": case "apps_installed": case "pinyin_table": return {};
      default: return null;
    }
  }, { shouldMockEvents: true });
  const el = document.createElement("div");
  document.body.append(el);
  const root = createRoot(el);
  // 断言失败时也要卸载，否则界面里的定时器会让测试进程不退出
  context.after(() => act(async () => root.unmount()));
  await act(async () => root.render(createElement(App)));
  await wait(50);

  // 平时：拖入会高亮并添加，也能撤销、重做
  await drag("enter", ["test.first"]);
  assert.ok(document.querySelector(".drop-overlay"));
  await drag("drop", ["test.first"]);
  await wait(450);
  assert.ok(has("test.first"));

  await click(about());
  await click(document.querySelector(".update-check"));
  await click(document.querySelector(".update-install"));
  await wait(20);
  const app = document.querySelector(".app");
  assert.ok(!app.hasAttribute("inert"));
  // 开始更新时正拖着文件：离开后提示要消失
  await drag("enter", ["test.second"]);
  assert.ok(document.querySelector(".drop-overlay"));
  await send("update-progress", { phase: "connecting", mirror: false });
  assert.ok(dialog());
  assert.ok(app.hasAttribute("inert"), "后面的界面不可操作");
  assert.ok(!app.contains(dialog()), "对话框本身可以操作");
  assert.ok(dialog().contains(document.activeElement));
  await drag("leave");
  assert.ok(!document.querySelector(".drop-overlay"), "拖入提示不残留");
  const before = saved;
  await key("z");
  await key("z", { shiftKey: true });
  await key("y");
  await drag("enter", ["test.second"]);
  assert.ok(!document.querySelector(".drop-overlay"), "不显示拖入提示");
  await drag("drop", ["test.second"]);
  await wait(450);
  assert.equal(saved, before, "更新期间配置不变");
  assert.deepEqual(resolved, ["test.first"]);
  assert.ok(dialog(), "对话框还在");

  // 失败后恢复：撤销可用
  await act(async () => install.reject({ key: "update.error.network", params: {} }));
  assert.ok(app.hasAttribute("inert"), "失败的对话框还开着");
  await click([...dialog().querySelectorAll("button")].find((b) => b.textContent === t("common.close")));
  assert.ok(!dialog());
  assert.ok(!app.hasAttribute("inert"), "关闭后恢复");
  assert.ok(document.activeElement === document.querySelector(".update-check"), "焦点回到界面里");
  await key("z");
  await wait(450);
  assert.ok(!has("test.first"), "撤销恢复可用");
  await key("z", { shiftKey: true });
  await wait(450);
  assert.ok(has("test.first"), "重做恢复可用");
  await drag("drop", ["test.second"]);
  await wait(450);
  assert.ok(has("test.second"), "拖入恢复可用");

  // 取消后同样恢复
  await click(about());
  await click(document.querySelector(".update-check"));
  await click(document.querySelector(".update-install"));
  await wait(20);
  await send("update-progress", { phase: "connecting", mirror: false });
  assert.ok(app.hasAttribute("inert"));
  await act(async () => install.reject({ key: "update.error.cancelled", params: {} }));
  assert.ok(!dialog());
  assert.ok(!app.hasAttribute("inert"));
});

test("show-permissions is deferred while the update dialog is active and runs after unlock", async (context) => {
  const config = JSON.parse(readFileSync(new URL("../../../../tools/uitest/config.json", import.meta.url), "utf8"));
  const engine = { running: true, autostart: false, exeFound: true };
  const permissions = { accessibility: true, input_monitoring: true, screen_recording: false, engine_ready: true };
  let install, pendingPermissions = false, saved = 0;
  mockWindows("main");
  mockIPC((cmd) => {
    switch (cmd) {
      case "init_state": return { platform: "macos", permissions, permissionPage: "device_control", configPath: "/c.json", config, configExists: true, loadError: null, engine, systemLangs: ["zh-CN"], resolvedLang: "zh-CN", actionCatalog: { presets: [], defaults: {}, commonPresetIds: [], knownActionTypes: [], unknownActionKey: "preset.status.unknown" } };
      case "action_catalog": return { presets: [], defaults: {}, commonPresetIds: [], knownActionTypes: [], unknownActionKey: "preset.status.unknown" };
      case "get_permissions": return permissions;
      case "get_engine_status": return engine;
      case "take_permissions_request": { const v = pendingPermissions; pendingPermissions = false; return v; }
      case "take_setup_request": return false;
      case "app_info": return { version: "0.4.15" };
      case "save_config": saved++; return null;
      case "check_update": return { current: "0.4.15", latest: "0.4.16", newer: true, notes_url: "", notes: [] };
      case "install_update": return new Promise((resolve, reject) => { install = { resolve, reject }; });
      case "cancel_update": return null;
      case "running_apps": case "installed_apps": case "preset_apps": case "group_templates": return [];
      case "app_names": case "app_icons": case "apps_installed": case "pinyin_table": return {};
      default: return null;
    }
  }, { shouldMockEvents: true });
  const el = document.createElement("div");
  document.body.append(el);
  const root = createRoot(el);
  context.after(async () => { await act(async () => root.unmount()); el.remove(); });
  await act(async () => root.render(createElement(App)));
  await wait(50);

  // 进入关于页并开始更新，进入编辑锁定状态
  await click(about());
  await click(document.querySelector(".update-check"));
  await click(document.querySelector(".update-install"));
  await wait(20);
  await send("update-progress", { phase: "downloading", received: 10, total: 100, mirror: false });
  const app = document.querySelector(".app");
  assert.ok(dialog(), "更新进度框已显示");
  assert.ok(app.hasAttribute("inert"), "更新期间界面锁定");
  assert.ok([...dialog().querySelectorAll("button")].some((b) => b.textContent === t("common.cancel")), "取消入口可见");

  // 更新期间收到 show-permissions（例如点击录屏提醒卡片的“前往偏好设置”）
  pendingPermissions = true;
  await send("show-permissions");
  await wait(50);

  // 必须保持更新锁与进度框，不能切走关于页，不能暴露可编辑控件
  assert.ok(dialog(), "收到 show-permissions 后进度框仍在");
  assert.ok([...dialog().querySelectorAll("button")].some((b) => b.textContent === t("common.cancel")), "取消入口仍在");
  assert.ok(app.hasAttribute("inert"), "inert 编辑锁仍在");
  assert.equal(document.querySelector("#mac-permissions"), null, "锁定期间不切换到偏好设置");
  assert.equal(saved, 0, "锁定期间不会产生配置保存");

  // 取消更新、解除锁定后，自动消费暂存的直达请求并跳到偏好设置的系统权限区域
  await act(async () => install.reject({ key: "update.error.cancelled", params: {} }));
  await wait(50);
  assert.ok(!dialog(), "更新对话框已关闭");
  assert.ok(!app.hasAttribute("inert"), "编辑锁已解除");
  assert.ok(document.querySelector("#mac-permissions"), "解锁后自动跳转到系统权限区");
});
