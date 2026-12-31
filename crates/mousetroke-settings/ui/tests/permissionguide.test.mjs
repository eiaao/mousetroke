import assert from "node:assert/strict";
import { after, test } from "node:test";
import { readFileSync } from "node:fs";
import { createServer } from "vite";
import { act, createElement } from "react";
import { JSDOM } from "jsdom";

// Mac 授权步骤从点击“授权…”到就绪的状态变化。只模拟原生命令，不碰真实权限。
const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://localhost/", pretendToBeVisual: true });
const w = dom.window;
Object.assign(globalThis, { window: w, document: w.document, HTMLElement: w.HTMLElement, HTMLInputElement: w.HTMLInputElement, Node: w.Node, Element: w.Element, Event: w.Event, MutationObserver: w.MutationObserver, getComputedStyle: w.getComputedStyle, localStorage: w.localStorage, location: w.location, requestAnimationFrame: w.requestAnimationFrame, cancelAnimationFrame: w.cancelAnimationFrame, IS_REACT_ACT_ENVIRONMENT: true });
Object.defineProperty(globalThis, "navigator", { value: w.navigator, configurable: true });
globalThis.ResizeObserver = w.ResizeObserver = class { observe() {} unobserve() {} disconnect() {} };
globalThis.matchMedia = w.matchMedia = () => ({ matches: false, addEventListener() {}, removeEventListener() {} });
w.HTMLElement.prototype.scrollIntoView = function () {};
after(() => w.close());
const { createRoot } = await import("react-dom/client");
const { mockIPC, mockWindows } = await import("@tauri-apps/api/mocks");
const platform = await server.ssrLoadModule("/src/platform.ts");
const { Guide } = await server.ssrLoadModule("/src/components/Guide.tsx");
const { MacPermissions, Prefs } = await server.ssrLoadModule("/src/components/Prefs.tsx");
const { App } = await server.ssrLoadModule("/src/App.tsx");
const { t } = await server.ssrLoadModule("/src/i18n/index.ts");

const missing = { accessibility: false, input_monitoring: false, screen_recording: false, engine_ready: false };
const ready = { accessibility: true, input_monitoring: true, screen_recording: false, engine_ready: true };

/** 渲染停在权限页的引导；request 决定每次“授权…”的回执，默认立即成功。 */
async function open(context, permissionPage = "device_control") {
  context.mock.timers.enable({ apis: ["setTimeout"] });
  platform.initPlatform("macos");
  const g = { status: { ...missing }, requests: 0, pollError: false, request: async () => null };
  mockIPC((cmd) => {
    if (cmd === "get_permissions") { if (g.pollError) throw { key: "mac.settings.not_app", params: { file: "poll" } }; return { ...g.status }; }
    if (cmd === "request_permission") { g.requests++; return g.request(); }
    if (cmd === "preset_apps") return [];
    return null;
  });
  const el = document.createElement("div");
  document.body.append(el);
  const root = createRoot(el);
  context.after(async () => { await act(async () => root.unmount()); el.remove(); });
  const flush = () => new Promise(setImmediate);
  return Object.assign(g, {
    $: (selector) => el.querySelector(selector),
    text: (key) => el.textContent.includes(t(key, { app: "Mousetroke" })),
    // 每秒推进一次，让轮询的 Promise 有机会完成并安排下一轮。
    pass: async (seconds) => { for (let i = 0; i < seconds; i++) await act(async () => { context.mock.timers.tick(1000); await flush(); }); },
    grant: () => act(async () => { el.querySelector(".permission-row button").click(); await flush(); }),
    act: (run) => act(async () => { run(); await flush(); }),
    mount: () => act(async () => root.render(createElement(Guide, { pauseHotkey: "", setup: true, permissionPage, initialPermissions: { ...missing }, onDisableApps() {}, onClose() {} }))),
  });
}
const failure = async () => { throw { key: "mac.settings.open_failed", params: {} }; };

test("granting moves from waiting to the fix and then to ready", async (context) => {
  const g = await open(context);
  await g.mount();
  // 没点授权，等多久都不提示“没变化”。
  await g.pass(60);
  assert.ok(g.text("mac.setup.pending"));
  assert.ok(!g.$(".permission-help"));

  await g.grant();
  assert.ok(g.text("mac.setup.waiting"));
  assert.equal(g.$(".permission-help").open, false);
  await g.pass(44);
  assert.ok(!g.$(".permission-help.stuck"));
  await g.pass(2);
  assert.equal(g.$(".permission-help.stuck").open, true);

  // 照办法再点一次授权，重新开始等待。
  await g.grant();
  assert.equal(g.$(".permission-help").open, false);
  await g.pass(44);
  assert.ok(!g.$(".permission-help.stuck"));

  Object.assign(g.status, { accessibility: true });
  await g.pass(1);
  assert.ok(g.text("mac.setup.starting"));
  assert.ok(!g.text("mac.setup.waiting"));
  assert.ok(!g.$(".permission-help"));
  assert.ok(g.$(".art-permission.on"));

  Object.assign(g.status, ready);
  await g.pass(1);
  assert.ok(g.text("mac.setup.ready"));
  await g.pass(2);
  assert.ok(!g.$(".guide-permissions"), "就绪后进入下一步");
});

test("a failed retry ends the previous wait and stays retryable", async (context) => {
  const g = await open(context);
  await g.mount();
  await g.grant();
  await g.pass(30);
  g.request = failure;
  await g.grant();
  assert.ok(g.text("mac.settings.open_failed"));
  assert.ok(!g.text("mac.setup.waiting"));
  assert.ok(g.text("mac.setup.pending"));
  await g.pass(60);
  assert.ok(!g.$(".permission-help"), "上一轮的计时不能再展开提示");
  assert.equal(g.$(".permission-row button").disabled, false);

  // 用户自己在系统设置里打开了：错误不能和“准备就绪”同时出现。
  Object.assign(g.status, ready);
  await g.pass(1);
  assert.ok(g.text("mac.setup.ready"));
  assert.ok(!g.$("[role=alert]"));
  assert.equal(g.requests, 2);
});

test("a new request clears the previous wait before its reply arrives", async (context) => {
  const g = await open(context);
  await g.mount();
  await g.grant();
  await g.pass(46);
  assert.ok(g.$(".permission-help.stuck"));
  let reply;
  g.request = () => new Promise((resolve) => { reply = resolve; });
  await g.grant();
  assert.ok(!g.$(".permission-help"));
  await g.grant();
  assert.equal(g.requests, 2, "回执没到之前不重复请求");
  await g.act(() => reply(null));
  assert.ok(g.text("mac.setup.waiting"));
});

test("a reply that arrives after permission was granted does not start waiting", async (context) => {
  const g = await open(context);
  let settle;
  await g.mount();
  for (const late of [(s) => s.resolve(null), (s) => s.reject({ key: "mac.settings.open_failed", params: {} })]) {
    g.request = () => new Promise((resolve, reject) => { settle = { resolve, reject }; });
    await g.grant();
    Object.assign(g.status, { accessibility: true });
    await g.pass(1);
    await g.act(() => late(settle));
    Object.assign(g.status, missing);
    await g.pass(1);
    assert.ok(g.text("mac.setup.pending"));
    assert.ok(!g.text("mac.setup.waiting"));
    assert.ok(!g.$("[role=alert]"));
    await g.pass(50);
    assert.ok(!g.$(".permission-help"));
  }
});

test("the 45-second tip is held back while the status cannot be read", async (context) => {
  const g = await open(context);
  await g.mount();
  await g.grant();
  g.pollError = true;
  await g.pass(50);
  assert.ok(g.$("[role=alert]"));
  assert.ok(!g.$(".permission-help.stuck"));
  g.pollError = false;
  await g.pass(1);
  assert.ok(!g.$("[role=alert]"));
  assert.ok(g.$(".permission-help.stuck"));
});

test("keyboard focus starts on Grant and survives the 45-second tip", async (context) => {
  const g = await open(context);
  await g.mount();
  assert.ok(document.activeElement === g.$(".permission-row button"));
  await g.grant();
  assert.ok(document.activeElement === g.$(".permission-row button"), "发出请求后焦点留在原处");
  const help = g.$(".permission-help"), summary = help.querySelector("summary");
  summary.focus();
  await g.pass(46);
  assert.equal(help.open, true);
  assert.ok(g.$(".permission-help") === help, "展开时不能重建节点");
  assert.ok(document.activeElement === summary);
  Object.assign(g.status, { accessibility: true });
  await g.pass(1);
  assert.ok(document.activeElement === g.$(".guide-foot > button:last-child"), "授权后焦点交给下一步");
});

test("the guide makes the settings behind it inert on every platform", async () => {
  const config = JSON.parse(readFileSync(new URL("../../../../tools/uitest/config.json", import.meta.url), "utf8"));
  const engine = { running: true, autostart: false, exeFound: true };
  const actionCatalog = { presets: [], defaults: {}, commonPresetIds: [], knownActionTypes: [], unknownActionKey: "preset.status.unknown" };
  mockWindows("main");
  for (const os of ["macos", "windows", "linux"]) {
    localStorage.removeItem("mousetroke.guide.seen");
    mockIPC((cmd) => {
      switch (cmd) {
        case "init_state": return { platform: os, ...(os === "macos" ? { setup: true, permissions: missing, permissionPage: "device_control" } : {}), configPath: "/c.json", config, configExists: true, loadError: null, engine, systemLangs: ["zh-CN"], resolvedLang: "zh-CN", actionCatalog };
        case "action_catalog": return actionCatalog;
        case "get_permissions": return missing;
        case "get_engine_status": return engine;
        case "app_info": return { version: "0.4.16" };
        case "running_apps": case "installed_apps": case "preset_apps": case "group_templates": return [];
        case "app_names": case "app_icons": case "apps_installed": case "pinyin_table": return {};
        default: return null;
      }
    }, { shouldMockEvents: true });
    const el = document.createElement("div");
    document.body.append(el);
    const root = createRoot(el);
    const wait = () => act(async () => new Promise((r) => setTimeout(r, 50)));
    try {
      await act(async () => root.render(createElement(App)));
      await wait();
      const guide = document.querySelector(".guide");
      assert.ok(guide, os);
      assert.ok(el.querySelector(".app").hasAttribute("inert"), os);
      assert.ok(!guide.closest("[inert]"), `${os}: 引导本身要能操作`);
      assert.ok(guide.contains(document.activeElement), os);
      await act(async () => guide.querySelector(".guide-foot .btn.subtle").click());
      assert.ok(!document.querySelector(".guide"));
      assert.ok(!el.querySelector(".app").hasAttribute("inert"), `${os}: 关闭后恢复`);
    } finally {
      await act(async () => root.unmount());
      el.remove();
    }
  }
});

test("preferences shows macOS permission status, triggers screen recording grant, and updates live", async (context) => {
  context.mock.timers.enable({ apis: ["setTimeout"] });
  platform.initPlatform("macos");
  const status = { accessibility: true, input_monitoring: true, screen_recording: false, engine_ready: true };
  const requested = [];
  mockIPC((cmd, args) => {
    if (cmd === "get_permissions") return { ...status };
    if (cmd === "request_permission") { requested.push(args.permission); return null; }
    return null;
  });
  const el = document.createElement("div");
  document.body.append(el);
  const root = createRoot(el);
  context.after(async () => { await act(async () => root.unmount()); el.remove(); });
  const flush = () => new Promise(setImmediate);

  await act(async () => {
    root.render(createElement(MacPermissions, { permissionPage: "device_control", initialPermissions: { ...status } }));
    await flush();
  });
  // 辅助功能按系统版本显示，输入监控与录屏状态清晰展示，仅未授权的录屏显示“去授权”按钮
  assert.ok(el.textContent.includes(t("mac.setup.device_control")));
  assert.ok(el.textContent.includes(t("mac.setup.input_monitoring")));
  assert.ok(el.textContent.includes(t("mac.prefs.screen_recording")));
  assert.equal(el.querySelector('[data-permission="accessibility"] button'), null);
  assert.equal(el.querySelector('[data-permission="input_monitoring"] button'), null);
  const screenBtn = el.querySelector('[data-permission="screen_recording"] button');
  assert.ok(screenBtn, "未授录屏时应提供去授权按钮");
  assert.ok(el.querySelector('[data-permission="screen_recording"]').textContent.includes(t("mac.setup.pending")));

  // 点击录屏“去授权”触发 screen_recording 授权流程
  await act(async () => { screenBtn.click(); await flush(); });
  assert.deepEqual(requested, ["screen_recording"]);

  // 系统设置里打开录屏开关后，轮询自动更新为已授权并收起按钮
  status.screen_recording = true;
  await act(async () => { context.mock.timers.tick(2000); await flush(); });
  assert.equal(el.querySelector('[data-permission="screen_recording"] button'), null);
  assert.ok(el.querySelector('[data-permission="screen_recording"]').textContent.includes(t("mac.setup.granted")));
});

test("openPermissions deep-links directly to Preferences permissions section without onboarding guide", async () => {
  const config = JSON.parse(readFileSync(new URL("../../../../tools/uitest/config.json", import.meta.url), "utf8"));
  const engine = { running: true, autostart: false, exeFound: true };
  const actionCatalog = { presets: [], defaults: {}, commonPresetIds: [], knownActionTypes: [], unknownActionKey: "preset.status.unknown" };
  mockWindows("main");
  localStorage.removeItem("mousetroke.guide.seen");
  mockIPC((cmd) => {
    switch (cmd) {
      case "init_state": return { platform: "macos", openPermissions: true, permissions: ready, permissionPage: "device_control", appName: "MousetrokeCircleDrill", configPath: "/c.json", config, configExists: true, loadError: null, engine, systemLangs: ["zh-CN"], resolvedLang: "zh-CN", actionCatalog };
      case "action_catalog": return actionCatalog;
      case "get_permissions": return ready;
      case "get_engine_status": return engine;
      case "take_permissions_request": return false;
      case "take_setup_request": return false;
      case "app_names": case "app_icons": case "apps_installed": case "pinyin_table": return {};
      default: return null;
    }
  }, { shouldMockEvents: true });
  const el = document.createElement("div");
  document.body.append(el);
  const root = createRoot(el);
  const wait = () => act(async () => new Promise((r) => setTimeout(r, 50)));
  try {
    await act(async () => root.render(createElement(App)));
    await wait();
    assert.ok(!document.querySelector(".guide"), "直达系统权限页时不应被引导弹窗遮挡");
    assert.ok(el.querySelector("#mac-permissions"), "应停在偏好设置的系统权限区域");
    assert.ok(el.querySelector('[data-permission="screen_recording"] button'), "未授录屏时可直接点去授权");
  } finally {
    await act(async () => root.unmount());
    el.remove();
  }

  // 非 macOS 的偏好设置不显示 Mac 系统权限区域
  platform.initPlatform("windows");
  const winEl = document.createElement("div");
  document.body.append(winEl);
  const winRoot = createRoot(winEl);
  try {
    await act(async () => winRoot.render(createElement(Prefs, { settings: config.settings, onChange() {}, engine, onAutostart() {} })));
    assert.equal(winEl.querySelector("#mac-permissions"), null);
  } finally {
    await act(async () => winRoot.unmount());
    winEl.remove();
  }
});

test("stale getPermissions and show-settings replies never overwrite newer operations", async (context) => {
  // 场景 1：MacPermissions 两次获焦，后发的“未授权”先返回，早发的旧“已授权”迟到时不能覆盖掉按钮
  platform.initPlatform("macos");
  const resolvers = [];
  mockIPC((cmd) => {
    if (cmd === "get_permissions") return new Promise((resolve) => resolvers.push(resolve));
    return null;
  });
  const el = document.createElement("div");
  document.body.append(el);
  const root = createRoot(el);
  context.after(async () => { await act(async () => root.unmount()); el.remove(); });
  const flush = () => new Promise(setImmediate);

  await act(async () => {
    root.render(createElement(MacPermissions, { permissionPage: "device_control", initialPermissions: { accessibility: true, input_monitoring: true, screen_recording: true, engine_ready: true } }));
    await flush();
  });
  // 第 1 次挂载请求尚未返回，触发获焦发起第 2 次请求
  await act(async () => { w.dispatchEvent(new w.Event("focus")); await flush(); });
  assert.equal(resolvers.length, 2);
  // 第 2 次（较新）先返回未授权
  await act(async () => { resolvers[1]({ accessibility: true, input_monitoring: true, screen_recording: false, engine_ready: true }); await flush(); });
  assert.ok(el.querySelector('[data-permission="screen_recording"] button'), "新结果应显示去授权按钮");
  // 第 1 次（旧请求）迟到返回已授权：必须丢弃，不得盖掉按钮
  await act(async () => { resolvers[0]({ accessibility: true, input_monitoring: true, screen_recording: true, engine_ready: true }); await flush(); });
  assert.ok(el.querySelector('[data-permission="screen_recording"] button'), "旧回复不能覆盖最新未授权状态");

  // 场景 2：慢速 show-settings 落后于后发的 show-permissions，不能再弹出首次引导盖住权限区
  const { emit } = await import("@tauri-apps/api/event");
  const config = JSON.parse(readFileSync(new URL("../../../../tools/uitest/config.json", import.meta.url), "utf8"));
  const engine = { running: true, autostart: false, exeFound: true };
  const actionCatalog = { presets: [], defaults: {}, commonPresetIds: [], knownActionTypes: [], unknownActionKey: "preset.status.unknown" };
  let slowSettingsReply, pendingPerms = false;
  mockWindows("main");
  localStorage.setItem("mousetroke.guide.seen", "1");
  mockIPC((cmd) => {
    switch (cmd) {
      case "init_state": return { platform: "macos", permissions: ready, permissionPage: "device_control", configPath: "/c.json", config, configExists: true, loadError: null, engine, systemLangs: ["zh-CN"], resolvedLang: "zh-CN", actionCatalog };
      case "action_catalog": return actionCatalog;
      case "get_permissions": return new Promise((resolve) => { if (!slowSettingsReply) slowSettingsReply = resolve; else resolve(ready); });
      case "get_engine_status": return engine;
      case "take_permissions_request": { const v = pendingPerms; pendingPerms = false; return v; }
      case "take_setup_request": return false;
      case "app_names": case "app_icons": case "apps_installed": case "pinyin_table": return {};
      default: return null;
    }
  }, { shouldMockEvents: true });
  const appEl = document.createElement("div");
  document.body.append(appEl);
  const appRoot = createRoot(appEl);
  try {
    await act(async () => appRoot.render(createElement(App)));
    await act(async () => new Promise((r) => setTimeout(r, 50)));
    // 先收到普通 show-settings（慢查询），再收到 show-permissions（直达权限区）
    await act(async () => { await emit("show-settings"); await flush(); });
    pendingPerms = true;
    await act(async () => { await emit("show-permissions"); await flush(); });
    assert.ok(appEl.querySelector("#mac-permissions"), "已切到系统权限区");
    // 迟到的 show-settings 回复报未就绪：必须丢弃，不能弹首次引导盖住权限区
    await act(async () => { slowSettingsReply(missing); await flush(); });
    assert.equal(document.querySelector(".guide"), null, "旧 show-settings 回复不能用首次引导盖住权限区");
  } finally {
    await act(async () => appRoot.unmount());
    appEl.remove();
  }
});
