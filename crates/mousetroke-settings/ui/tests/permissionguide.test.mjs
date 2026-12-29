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
const { App } = await server.ssrLoadModule("/src/App.tsx");
const { t } = await server.ssrLoadModule("/src/i18n/index.ts");

const missing = { accessibility: false, input_monitoring: false, engine_ready: false };
const ready = { accessibility: true, input_monitoring: true, engine_ready: true };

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
    text: (key) => el.textContent.includes(t(key)),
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
