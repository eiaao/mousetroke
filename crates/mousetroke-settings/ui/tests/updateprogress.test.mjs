import assert from "node:assert/strict";
import { after, afterEach, test } from "node:test";
import { createServer } from "vite";
import { act, createElement } from "react";
import { JSDOM } from "jsdom";

// 应用内更新的进度对话框：各阶段的显示、取消、失败重试；还没收到进度事件时保持原来的转圈。
const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://localhost/" });
Object.assign(globalThis, { window: dom.window, document: dom.window.document, HTMLElement: dom.window.HTMLElement, Node: dom.window.Node, Element: dom.window.Element, Event: dom.window.Event, localStorage: dom.window.localStorage, location: dom.window.location, IS_REACT_ACT_ENVIRONMENT: true });
Object.defineProperty(globalThis, "navigator", { value: dom.window.navigator, configurable: true });
const { createRoot } = await import("react-dom/client");
after(() => dom.window.close());
const { mockIPC } = await import("@tauri-apps/api/mocks");
const { emit } = await import("@tauri-apps/api/event");

const { initPlatform } = await server.ssrLoadModule("/src/platform.ts");
const { t } = await server.ssrLoadModule("/src/i18n/index.ts");
const { About } = await server.ssrLoadModule("/src/components/About.tsx");

let close = null;
afterEach(() => close?.());

/** 打开关于页并查到新版本；install_update 由测试决定何时结束。 */
async function mount(platform, { before = async () => true } = {}) {
  initPlatform(platform);
  const calls = [], notices = [];
  let install;
  mockIPC((cmd, args) => {
    calls.push(cmd === "open_path" ? `${cmd}:${args.what}` : cmd);
    if (cmd === "check_update") return { current: "0.4.15", latest: "0.4.16", newer: true, notes_url: "", notes: ["note"] };
    if (cmd === "app_info") return { version: "0.4.15" };
    if (cmd === "install_update") return new Promise((resolve, reject) => { install = { resolve, reject }; });
    return null;
  }, { shouldMockEvents: true });
  const el = document.createElement("div");
  document.body.append(el);
  const root = createRoot(el);
  await act(async () => root.render(createElement(About, { engine: { running: true }, onShowGuide() {}, onBeforeUpdate: before, onUpdateDialog() {}, notify: (m) => notices.push(m) })));
  close = async () => { close = null; await act(async () => root.unmount()); el.remove(); };
  await click(el.querySelector(".update-check"));
  return { el, calls, notices, fail: (key) => act(async () => install.reject({ key, params: {} })) };
}
const click = (b) => act(async () => b.click());
const send = (payload) => act(async () => { await emit("update-progress", payload); });
const dialog = () => document.querySelector("[role=dialog]");
const button = (key) => [...dialog().querySelectorAll("button")].find((b) => b.textContent === t(key));
const bar = () => dialog().querySelector("[role=progressbar]").getAttribute("aria-valuenow");

test("without progress events the page keeps the plain spinner", async () => {
  for (const platform of ["windows", "macos"]) {
    const { el, fail } = await mount(platform);
    await click(el.querySelector(".update-install"));
    assert.equal(dialog(), null);
    assert.ok(el.querySelector(".update-status").textContent.includes(t("ui.update.installing")));
    await fail("update.error.checksum");
    assert.equal(dialog(), null);
    assert.ok(el.querySelector(".update-status").textContent.includes(t("update.error.checksum")));
    await close();
  }
});

test("each phase shows its own text and only the network phases can be cancelled", async () => {
  const { el, calls, notices, fail } = await mount("macos");
  await click(el.querySelector(".update-install"));
  await send({ phase: "connecting", mirror: false });
  assert.ok(dialog().textContent.includes(t("ui.update.title", { version: "0.4.16" })));
  assert.ok(dialog().textContent.includes(t("ui.update.connecting")));
  assert.equal(bar(), null);
  await send({ phase: "downloading", received: 8_200_000, total: 16_838_869, mirror: false });
  assert.ok(dialog().textContent.includes("8.2 / 16.8 MB"));
  assert.equal(bar(), "48");
  assert.ok(!dialog().textContent.includes(t("ui.update.mirror")));
  // 改走镜像：回到连接，进度归零，说明留到下载结束
  await send({ phase: "connecting", mirror: true });
  assert.ok(dialog().textContent.includes(t("ui.update.mirror")));
  await send({ phase: "downloading", received: 0, total: 16_838_869, mirror: true });
  assert.equal(bar(), "0");
  assert.ok(dialog().textContent.includes(t("ui.update.mirror")));
  await send({ phase: "downloading", received: 8_200_000, total: null, mirror: true });
  assert.ok(dialog().textContent.includes(t("ui.update.size_unknown", { received: "8.2" })));
  assert.equal(bar(), null);
  await click(button("common.cancel"));
  assert.ok(button("common.cancel").disabled);
  assert.equal(calls.filter((c) => c === "cancel_update").length, 1);
  for (const [phase, key] of [["verifying", "ui.update.verifying"], ["installing", "ui.update.replacing"], ["restarting", "ui.update.restarting"]]) {
    await send({ phase });
    assert.ok(dialog().textContent.includes(t(key)), phase);
    assert.equal(button("common.cancel"), undefined, phase);
    assert.ok(!dialog().textContent.includes(t("ui.update.mirror")), phase);
  }
  await fail("update.error.cancelled");
  assert.equal(dialog(), null);
  assert.deepEqual(notices, [t("update.error.cancelled")]);
  assert.ok(el.querySelector(".update-install"), "取消后可以重新更新");
});

test("a failure names the step, reassures only before the swap, and can be retried", async () => {
  const { el, calls, fail } = await mount("macos");
  const cases = [
    [{ phase: "connecting", mirror: false }, "update.error.network", "ui.update.failed_connect", true],
    [{ phase: "connecting", mirror: false }, "mac.update.error.signature", "ui.update.failed", true],
    [{ phase: "downloading", received: 1, total: 2, mirror: true }, "update.error.network", "ui.update.failed_download", true],
    [{ phase: "verifying" }, "update.error.checksum", "ui.update.failed_verify", true],
    [{ phase: "installing" }, "update.error.replace", "ui.update.failed_install", true],
    [{ phase: "restarting" }, "update.error.restart", "ui.update.failed_restart", false],
  ];
  await click(el.querySelector(".update-install"));
  for (const [progress, error, title, unchanged] of cases) {
    await send(progress);
    await fail(error);
    assert.equal(dialog().querySelector("h2").textContent, t(title));
    assert.ok(dialog().textContent.includes(t(error)));
    assert.equal(dialog().textContent.includes(t("ui.update.unchanged")), unchanged, error);
    await click(button("ui.update.retry"));
    assert.ok(dialog().textContent.includes(t("ui.update.connecting")), "重试时对话框不消失");
    // 后端还没开始：这时取消会落空，所以按钮要等第一个真实事件
    assert.ok(button("common.cancel").disabled, "未开始时不能取消");
    await send({ phase: "connecting", mirror: false });
    assert.ok(!button("common.cancel").disabled, "开始后可以取消");
  }
  assert.equal(calls.filter((c) => c === "install_update").length, cases.length + 1);
  await fail("update.error.network");
  await click(button("mac.ui.update.download"));
  assert.ok(calls.includes("open_path:releases"));
  await click(button("common.close"));
  assert.equal(dialog(), null);
});

test("the update does not start while changes cannot be saved, and can be started afterwards", async () => {
  let savable = false;
  const { el, calls } = await mount("macos", { before: async () => savable });
  await click(el.querySelector(".update-install"));
  assert.ok(!calls.includes("install_update"));
  savable = true;
  await click(el.querySelector(".update-install"));
  assert.equal(calls.filter((c) => c === "install_update").length, 1, "保存不了时标记要解除");
});

test("clicking update or retry twice while the save is pending starts one installation", async () => {
  let saved;
  const { el, calls, fail } = await mount("macos", { before: () => new Promise((resolve) => { saved = resolve; }) });
  const installs = () => calls.filter((c) => c === "install_update").length;
  const twice = async (b) => {
    await click(b);
    const first = saved;
    await click(b);
    await act(async () => { first(true); saved(true); });
  };
  await twice(el.querySelector(".update-install"));
  assert.equal(installs(), 1);
  await send({ phase: "connecting", mirror: false });
  await fail("update.error.network");
  await twice(button("ui.update.retry"));
  assert.equal(installs(), 2);
});

test("Windows shows that cancelling is still waiting, and offers its own download page", async () => {
  const { el, calls, fail } = await mount("windows");
  await click(el.querySelector(".update-install"));
  await send({ phase: "downloading", received: 1, total: 2, mirror: false });
  await click(button("common.cancel"));
  assert.ok(dialog().textContent.includes(t("ui.update.cancelling")));
  // 取消来得太晚：显示实际的步骤
  await send({ phase: "verifying" });
  assert.ok(!dialog().textContent.includes(t("ui.update.cancelling")));
  assert.ok(dialog().textContent.includes(t("ui.update.verifying")));
  await fail("update.error.checksum");
  await click(button("ui.update.retry"));
  await send({ phase: "connecting", mirror: false });
  assert.ok(dialog().textContent.includes(t("ui.update.connecting")), "重试后不残留取消状态");
  assert.ok(!calls.includes("open_path:releases"));
  await fail("update.error.not_writable");
  assert.equal(calls.filter((c) => c === "open_path:releases").length, 1, "目录不可写时仍自动打开下载页");
  await click(button("ui.update.download"));
  assert.equal(calls.filter((c) => c === "open_path:releases").length, 2);
  await click(button("common.close"));
  assert.equal(dialog(), null);
});
