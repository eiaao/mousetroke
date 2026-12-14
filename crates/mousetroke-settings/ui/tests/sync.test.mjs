import assert from "node:assert/strict";
import { after, test } from "node:test";
import { readFileSync } from "node:fs";
import { createServer } from "vite";
import { act, createElement } from "react";
import { JSDOM } from "jsdom";

const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const { DataPage, mergeConfigs } = await server.ssrLoadModule("/src/components/Dialogs.tsx");
const { Prefs } = await server.ssrLoadModule("/src/components/Prefs.tsx");
const { initLang, t } = await server.ssrLoadModule("/src/i18n/index.ts");
const { api } = await server.ssrLoadModule("/src/api.ts");
const { initPlatform } = await server.ssrLoadModule("/src/platform.ts");
initPlatform("windows");

const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://localhost/" });
Object.assign(globalThis, { window: dom.window, document: dom.window.document, HTMLElement: dom.window.HTMLElement, HTMLInputElement: dom.window.HTMLInputElement, Event: dom.window.Event, location: dom.window.location, IS_REACT_ACT_ENVIRONMENT: true });
initLang({ setting: "en-US" });
Object.defineProperty(globalThis, "navigator", { value: dom.window.navigator, configurable: true });
const { createRoot } = await import("react-dom/client");
after(() => dom.window.close());

async function mount(element) {
  const el = document.createElement("div");
  document.body.append(el);
  const root = createRoot(el);
  const render = async (value) => act(async () => root.render(value));
  await render(element);
  return { el, render, async close() { await act(async () => root.unmount()); el.remove(); } };
}

const baseConf = () => ({ version: 3, settings: { ...JSON.parse(readFileSync(new URL("../../../../tools/uitest/config.json", import.meta.url), "utf8")).settings, webdav: { enabled: true, url: "https://dav.example.com/dav/", username: "u", password: "p", path: "a/b.json" } }, gestures: [], scopes: [], trusted: false });

test("Prefs sync fields write through and test the typed-in values", async () => {
  let settings = baseConf().settings;
  const calls = [];
  api.webdavTest = async (w) => { calls.push(w); };
  const props = () => ({ settings, onChange: (f) => { settings = f(settings); }, engine: { running: false, autostart: false, exeFound: true }, onAutostart() {} });
  const view = await mount(createElement(Prefs, props()));
  try {
    const group = [...view.el.querySelectorAll(".pref-group")].find((el) => el.textContent.includes(t("ui.sync.title")));
    assert.ok(group);
    const password = group.querySelector('input[type="password"]');
    assert.equal(password.value, "p");
    assert.equal(password.type, "password");
    const pathInput = [...group.querySelectorAll("input")].find((el) => el.value === "a/b.json");
    const set = async (el, value) => act(async () => {
      Object.getOwnPropertyDescriptor(dom.window.HTMLInputElement.prototype, "value").set.call(el, value);
      el.dispatchEvent(new dom.window.Event("input", { bubbles: true }));
    });
    await set(pathInput, "team/config.json");
    assert.equal(settings.webdav.path, "team/config.json");
    await view.render(createElement(Prefs, props()));
    const group2 = [...view.el.querySelectorAll(".pref-group")].find((el) => el.textContent.includes(t("ui.sync.title")));
    const test = [...group2.querySelectorAll("button")].find((el) => el.textContent === t("ui.sync.test"));
    await act(async () => test.click());
    assert.deepEqual(calls, [{ enabled: true, url: "https://dav.example.com/dav/", username: "u", password: "p", path: "team/config.json" }]);
    assert.match(group2.textContent, new RegExp(t("ui.sync.test_ok")));
  } finally { await view.close(); }
});

test("sync test reports the backend message and skips incomplete fields", async () => {
  let settings = { ...baseConf().settings, webdav: { enabled: false, url: "https://dav.example.com/dav/", username: "", password: "", path: "a/b.json" } };
  let calls = 0;
  api.webdavTest = async () => { calls++; };
  const props = () => ({ settings, onChange: (f) => { settings = f(settings); }, engine: { running: false, autostart: false, exeFound: true }, onAutostart() {} });
  const view = await mount(createElement(Prefs, props()));
  try {
    const group = [...view.el.querySelectorAll(".pref-group")].find((el) => el.textContent.includes(t("ui.sync.title")));
    const test = [...group.querySelectorAll("button")].find((el) => el.textContent === t("ui.sync.test"));
    await act(async () => test.click());
    assert.equal(calls, 0);
    assert.match(group.textContent, new RegExp(t("ui.sync.incomplete")));
    api.webdavTest = async () => { calls++; throw { key: "ui.sync.error.auth", params: {} }; };
    await act(async () => {
      const user = [...group.querySelectorAll('input[type="text"]')].find((el) => el.value === "");
      Object.getOwnPropertyDescriptor(dom.window.HTMLInputElement.prototype, "value").set.call(user, "u");
      user.dispatchEvent(new dom.window.Event("input", { bubbles: true }));
    });
    const pw = group.querySelector('input[type="password"]');
    await act(async () => {
      Object.getOwnPropertyDescriptor(dom.window.HTMLInputElement.prototype, "value").set.call(pw, "x");
      pw.dispatchEvent(new dom.window.Event("input", { bubbles: true }));
    });
    await view.render(createElement(Prefs, props()));
    const group2 = [...view.el.querySelectorAll(".pref-group")].find((el) => el.textContent.includes(t("ui.sync.title")));
    assert.equal(settings.webdav.username, "u");
    assert.equal(settings.webdav.password, "x");
    await act(async () => [...group2.querySelectorAll("button")].find((el) => el.textContent === t("ui.sync.test")).click());
    assert.equal(calls, 1);
    // 后端返回的错误对象应被翻译成提示文案显示出来（而不是原样抛字符串）。
    assert.match(group2.textContent, new RegExp(t("ui.sync.error.auth")));
  } finally { await view.close(); }
});

test("DataPage uploads the current config and downloads only after confirming", async () => {
  const config = baseConf();
  const uploaded = [];
  let resolved = null;
  api.webdavUpload = async (c, w) => { uploaded.push({ c, w }); };
  api.webdavDownload = async (w) => { resolved = w; return { ...config, settings: { ...config.settings, language: "en-US" } }; };
  const replaced = [];
  const notes = [];
  const props = () => ({ config, configPath: "/tmp/config.json", hasIncomplete: false, onReplace: async (c, msg) => { replaced.push({ c, msg }); }, notify: (m) => notes.push(m) });
  const view = await mount(createElement(DataPage, props()));
  try {
    const buttons = [...view.el.querySelectorAll("button")];
    const upload = buttons.find((el) => el.textContent === t("ui.sync.upload"));
    const download = buttons.find((el) => el.textContent === t("ui.sync.download"));
    assert.ok(upload && download);
    await act(async () => upload.click());
    assert.equal(uploaded.length, 1);
    assert.equal(uploaded[0].w.password, "p");
    assert.equal(uploaded[0].c.settings.webdav.username, "u");
    assert.deepEqual(notes, [t("ui.sync.uploaded")]);
    assert.equal(replaced.length, 0);
    await act(async () => download.click());
    assert.equal(replaced.length, 0, "a click must not replace before confirming");
    const dialog = document.querySelector('[role="dialog"]');
    assert.ok(dialog);
    const confirm = [...dialog.querySelectorAll("button")].find((el) => el.textContent === t("ui.sync.download"));
    await act(async () => confirm.click());
    assert.equal(resolved.username, "u");
    assert.equal(replaced.length, 1);
    assert.equal(replaced[0].msg, t("ui.sync.downloaded"));
    assert.equal(document.querySelector('[role="dialog"]'), null);
  } finally { await view.close(); }
});

test("DataPage keeps sync actions disabled until configured", async () => {
  const config = { ...baseConf(), settings: { ...baseConf().settings, webdav: { enabled: false, url: "", username: "", password: "", path: "" } } };
  const props = () => ({ config, configPath: "/tmp/config.json", hasIncomplete: false, onReplace: async () => {}, notify: () => {} });
  const view = await mount(createElement(DataPage, props()));
  try {
    for (const label of [t("ui.sync.upload"), t("ui.sync.download")]) {
      const button = [...view.el.querySelectorAll("button")].find((el) => el.textContent === label);
      assert.equal(button.disabled, true);
    }
    assert.match(view.el.textContent, new RegExp(t("ui.sync.not_configured")));
  } finally { await view.close(); }
});


test("DataPage blocks downloading while a gesture is incomplete", async () => {
  let downloadCalls = 0;
  api.webdavDownload = async () => { downloadCalls++; return baseConf(); };
  const config = baseConf();
  const props = () => ({ config, configPath: "/tmp/config.json", hasIncomplete: true, onReplace: async () => {}, notify: () => {} });
  const view = await mount(createElement(DataPage, props()));
  try {
    const download = [...view.el.querySelectorAll("button")].find((el) => el.textContent === t("ui.sync.download"));
    assert.equal(download.disabled, true);
    assert.match(view.el.textContent, new RegExp(t("ui.sync.need_finish")));
    assert.equal(downloadCalls, 0);
  } finally { await view.close(); }
});
