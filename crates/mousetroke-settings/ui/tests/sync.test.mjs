import assert from "node:assert/strict";
import { after, test } from "node:test";
import { readFileSync } from "node:fs";
import { createServer } from "vite";
import { act, createElement, useState } from "react";
import { JSDOM } from "jsdom";

const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const { DataPage, mergeConfigs } = await server.ssrLoadModule("/src/components/Dialogs.tsx");
const { downloadIsFresh } = await server.ssrLoadModule("/src/sync.ts");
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

// 同步设置与上传、下载放在“导入与导出”页；DataPage 测试共用的其余属性。
const dataBase = () => ({ configPath: "/tmp/config.json", hasIncomplete: false, revision: 0, onReplace: async () => {}, onReplaceDownloaded: async () => false, notify: () => {} });

test("Prefs no longer shows sync settings", async () => {
  const settings = baseConf().settings;
  const view = await mount(createElement(Prefs, { settings, onChange() {}, engine: { running: false, autostart: false, exeFound: true }, onAutostart() {} }));
  try {
    assert.ok(!view.el.textContent.includes(t("ui.sync.title")));
    assert.equal([...view.el.querySelectorAll("button")].some((el) => el.textContent === t("ui.sync.test")), false);
  } finally { await view.close(); }
});

test("DataPage sections: config file, sync, StrokesPlus, gestures.json", async () => {
  const settings = baseConf().settings;
  const view = await mount(createElement(DataPage, { ...dataBase(), config: { ...baseConf(), settings }, onChangeSettings() {} }));
  try {
    const titles = [...view.el.querySelectorAll(".pref-group > h2")].map((el) => el.textContent);
    assert.deepEqual(titles, ["ui.data.config_group", "ui.sync.title", "ui.data.sp_group", "ui.data.legacy_group"].map((k) => t(k)));
    assert.equal(t("ui.data.legacy_group"), "Import from gestures.json");
  } finally { await view.close(); }
});

test("DataPage sync collapses fields until enabled", async () => {
  const settings = { ...baseConf().settings, webdav: { ...baseConf().settings.webdav, enabled: false } };
  const view = await mount(createElement(DataPage, { ...dataBase(), config: { ...baseConf(), settings }, onChangeSettings() {} }));
  try {
    const group = [...view.el.querySelectorAll(".pref-group")].find((el) => el.textContent.includes(t("ui.sync.title")));
    assert.ok(group.textContent.includes(t("ui.sync.enabled")));
    assert.equal(group.querySelectorAll("input[type=text], input[type=password]").length, 0);
    assert.equal([...group.querySelectorAll("button")].some((el) => el.textContent === t("ui.sync.test")), false);
    assert.ok(!group.textContent.includes(t("ui.sync.not_configured")), "未启用时不提示去填写");
    for (const k of ["ui.sync.upload_help", "ui.sync.download_warn"]) assert.ok(!group.textContent.includes(t(k)), k);
  } finally { await view.close(); }
});

test("DataPage sync fields write through and test the typed-in values", async () => {
  let settings = baseConf().settings;
  const calls = [];
  api.webdavTest = async (w) => { calls.push(w); };
  const props = () => ({ ...dataBase(), config: { ...baseConf(), settings }, onChangeSettings: (f) => { settings = f(settings); } });
  const view = await mount(createElement(DataPage, props()));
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
    await view.render(createElement(DataPage, props()));
    const group2 = [...view.el.querySelectorAll(".pref-group")].find((el) => el.textContent.includes(t("ui.sync.title")));
    const test = [...group2.querySelectorAll("button")].find((el) => el.textContent === t("ui.sync.test"));
    await act(async () => test.click());
    assert.deepEqual(calls, [{ enabled: true, url: "https://dav.example.com/dav/", username: "u", password: "p", path: "team/config.json" }]);
    assert.match(group2.textContent, new RegExp(t("ui.sync.test_ok")));
  } finally { await view.close(); }
});

test("sync test reports the backend message and skips incomplete fields", async () => {
  let settings = { ...baseConf().settings, webdav: { enabled: true, url: "https://dav.example.com/dav/", username: "", password: "", path: "a/b.json" } };
  let calls = 0;
  api.webdavTest = async () => { calls++; };
  const props = () => ({ ...dataBase(), config: { ...baseConf(), settings }, onChangeSettings: (f) => { settings = f(settings); } });
  const view = await mount(createElement(DataPage, props()));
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
    await view.render(createElement(DataPage, props()));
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
  const sent = [];
  const props = () => ({
    config, configPath: "/tmp/config.json", hasIncomplete: false, revision: 7,
    onReplace: async (c, msg) => { replaced.push({ c, msg }); },
    onReplaceDownloaded: async (c, s) => { sent.push(s); replaced.push({ c, msg: t("ui.sync.downloaded") }); return true; },
    notify: (m) => notes.push(m),
  });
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
    assert.equal(sent.length, 1);
    assert.equal(sent[0].revision, 7);
    assert.equal(sent[0].webdav.username, "u");
    assert.equal(replaced.length, 1);
    assert.equal(replaced[0].msg, t("ui.sync.downloaded"));
    assert.equal(document.querySelector('[role="dialog"]'), null);
  } finally { await view.close(); }
});

test("DataPage keeps sync actions disabled until configured", async () => {
  const config = { ...baseConf(), settings: { ...baseConf().settings, webdav: { enabled: true, url: "", username: "", password: "", path: "" } } };
  const props = () => ({ config, configPath: "/tmp/config.json", hasIncomplete: false, revision: 0, onReplace: async () => {}, onReplaceDownloaded: async () => false, notify: () => {} });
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
  const props = () => ({ config, configPath: "/tmp/config.json", hasIncomplete: true, revision: 0, onReplace: async () => {}, onReplaceDownloaded: async () => false, notify: () => {} });
  const view = await mount(createElement(DataPage, props()));
  try {
    const download = [...view.el.querySelectorAll("button")].find((el) => el.textContent === t("ui.sync.download"));
    assert.equal(download.disabled, true);
    assert.match(view.el.textContent, new RegExp(t("ui.sync.need_finish")));
    assert.equal(downloadCalls, 0);
  } finally { await view.close(); }
});

test("downloadIsFresh rejects results stale from edits or account changes", () => {
  const webdav = { enabled: true, url: "https://dav.example.com/dav/", username: "u", password: "p", path: "a/b.json" };
  const sent = { revision: 3, webdav };
  // 同一状态：接受。
  assert.equal(downloadIsFresh({ revision: 3, webdav }, sent), true);
  // 等待期间编辑了配置（修订号变化）：丢弃。
  assert.equal(downloadIsFresh({ revision: 4, webdav }, sent), false);
  // 等待期间换了同步账号：丢弃，避免把界面里的新账号覆盖回旧值。
  assert.equal(downloadIsFresh({ revision: 3, webdav: { ...webdav, password: "p2" } }, sent), false);
  // 没有同步配置：丢弃。
  assert.equal(downloadIsFresh({ revision: 3, webdav: undefined }, sent), false);
});

test("DataPage captures revision and account when the download starts", async () => {
  const config = baseConf();
  let release;
  api.webdavDownload = () => new Promise((resolve) => { release = resolve; });
  let sent = null;
  const props = () => ({
    config, configPath: "/tmp/config.json", hasIncomplete: false, revision: 11,
    onReplace: async () => { throw new Error("downloads must not take the plain replace path"); },
    onReplaceDownloaded: async (_c, s) => { sent = s; return false; },
    notify: () => {},
  });
  const view = await mount(createElement(DataPage, props()));
  try {
    const download = [...view.el.querySelectorAll("button")].find((el) => el.textContent === t("ui.sync.download"));
    await act(async () => download.click());
    const dialog = document.querySelector('[role="dialog"]');
    await act(async () => [...dialog.querySelectorAll("button")].find((el) => el.textContent === t("ui.sync.download")).click());
    // 等待期间父组件带着新的修订号与账号重渲染：请求仍按发起时的状态核对。
    await view.render(createElement(DataPage, props()));
    await act(async () => release(config));
    assert.deepEqual(sent, { revision: 11, webdav: config.settings.webdav });
  } finally { await view.close(); }
});

test("sync settings default to a Jianguoyun sync folder and explain the path field", async () => {
  // webdav 缺失时回退到默认值：路径必须是同步文件夹里的文件，而不是根目录。
  let settings = { ...baseConf().settings };
  delete settings.webdav;
  const props = () => ({ ...dataBase(), config: { ...baseConf(), settings }, onChangeSettings: (f) => { settings = f(settings); } });
  const view = await mount(createElement(DataPage, props()));
  try {
    // 默认未启用，先打开开关才展开设置
    const toggle = [...view.el.querySelectorAll(".pref-group")].find((el) => el.textContent.includes(t("ui.sync.title"))).querySelector('input[type="checkbox"]');
    await act(async () => toggle.click());
    await view.render(createElement(DataPage, props()));
    const group = [...view.el.querySelectorAll(".pref-group")].find((el) => el.textContent.includes(t("ui.sync.title")));
    assert.ok(group);
    const pathInput = [...group.querySelectorAll("input")].find((el) => el.getAttribute("aria-label") === t("ui.sync.path"));
    assert.equal(pathInput.value, "我的坚果云/mousetroke-config.json");
    const help = group.querySelector(".sync-path-help");
    assert.ok(help);
    assert.equal(help.textContent, t("ui.sync.path_help"));
    assert.match(help.textContent, /我的坚果云\/mousetroke-config\.json/);
  } finally { await view.close(); }
});

test("sync test shows the missing folder name in the error", async () => {
  let settings = { ...baseConf().settings, webdav: { enabled: true, url: "https://dav.example.com/dav/", username: "u", password: "p", path: "我的坚果云/mousetroke-config.json" } };
  api.webdavTest = async () => { throw { key: "ui.sync.error.missing_folder", params: { folder: "我的坚果云" } }; };
  const props = () => ({ ...dataBase(), config: { ...baseConf(), settings }, onChangeSettings: (f) => { settings = f(settings); } });
  const view = await mount(createElement(DataPage, props()));
  try {
    const group = [...view.el.querySelectorAll(".pref-group")].find((el) => el.textContent.includes(t("ui.sync.title")));
    const test = [...group.querySelectorAll("button")].find((el) => el.textContent === t("ui.sync.test"));
    await act(async () => test.click());
    const err = group.querySelector(".field-error");
    assert.ok(err);
    assert.equal(err.textContent, t("ui.sync.error.missing_folder", { folder: "我的坚果云" }));
    assert.match(err.textContent, /我的坚果云/);
    assert.ok(!err.textContent.includes("{folder}"));
  } finally { await view.close(); }
});

test("public http asks once, defaults to cancel, and retries with the address remembered", async () => {
  const http = { ...baseConf().settings.webdav, url: "http://dav.example.com/dav/" };
  let state = { settings: { ...baseConf().settings, webdav: http }, revision: 3 };
  const host = "dav.example.com:80";
  const calls = [];
  const gate = (name) => async (w) => { calls.push([name, w.http_ok]); if (w.http_ok !== host) throw { key: "ui.sync.http.ask", params: { host } }; return baseConf(); };
  api.webdavTest = gate("test");
  api.webdavUpload = (_c, w) => gate("upload")(w);
  api.webdavDownload = gate("download");
  const sent = [];
  // 与 App 一样：改设置会让修订号加一并重新渲染
  const Host = () => {
    const [s, set] = useState(state);
    state = s;
    return createElement(DataPage, { ...dataBase(), config: { ...baseConf(), settings: s.settings }, revision: s.revision,
      onChangeSettings: (f) => set((x) => ({ settings: f(x.settings), revision: x.revision + 1 })),
      onReplaceDownloaded: async (_c, d) => { sent.push([d.revision, state.revision]); return true; } });
  };
  const click = (root, key) => act(async () => [...root.querySelectorAll("button")].find((el) => el.textContent === t(key)).click());
  const dialog = () => document.querySelector('[role="dialog"]');
  for (const name of ["test", "upload", "download"]) {
    state = { settings: { ...baseConf().settings, webdav: http }, revision: 3 };
    calls.length = 0;
    const view = await mount(createElement(Host));
    const start = async () => { await click(view.el, `ui.sync.${name}`); if (name === "download") await click(dialog(), "ui.sync.download"); };
    try {
      assert.ok(view.el.textContent.includes(t("ui.sync.http.note")));
      await start();
      assert.ok(dialog().textContent.includes(host));
      assert.equal(document.activeElement.textContent, t("common.cancel"));
      await click(dialog(), "common.cancel");
      assert.deepEqual([calls, state.settings.webdav.http_ok], [[[name, undefined]], undefined]);
      await start();
      await click(dialog(), "ui.sync.http.continue");
      assert.equal(dialog(), null);
      assert.equal(state.settings.webdav.http_ok, host);
      await start();
      assert.deepEqual(calls, [[name, undefined], [name, undefined], [name, host], [name, host]]);
    } finally { await view.close(); }
  }
  assert.deepEqual(sent, [[4, 4], [4, 4]], "the retried download must not look stale");
});

test("an http ask that arrives after the address changed is dropped, not retried", async () => {
  // 等后端判断 A 期间把地址换掉：回来的公网询问不能弹框，也不能拿新设置重试；这次操作作废，再点一次按当前地址重新发起。
  const host = "a.test:80";
  for (const name of ["upload", "download"]) {
    let state = { settings: { ...baseConf().settings, webdav: { enabled: true, url: "http://a.test/dav/", username: "u", password: "p", path: "a/b.json" } }, revision: 3 };
    const calls = [];
    let rejectAsk;
    const gate = (w) => new Promise((_, reject) => { calls.push(w.url); rejectAsk = () => reject({ key: "ui.sync.http.ask", params: { host } }); });
    api.webdavUpload = (_c, w) => gate(w);
    api.webdavDownload = gate;
    // 与 App 一样：改设置会让修订号加一并重新渲染
    const Host = () => {
      const [s, set] = useState(state);
      state = s;
      return createElement(DataPage, { ...dataBase(), config: { ...baseConf(), settings: s.settings }, revision: s.revision,
        onChangeSettings: (f) => set((x) => ({ settings: f(x.settings), revision: x.revision + 1 })),
        onReplaceDownloaded: async () => true });
    };
    const click = (root, key) => act(async () => [...root.querySelectorAll("button")].find((el) => el.textContent === t(key)).click());
    const dialog = () => document.querySelector('[role="dialog"]');
    const view = await mount(createElement(Host));
    try {
      await click(view.el, `ui.sync.${name}`);
      if (name === "download") await click(dialog(), "ui.sync.download");
      assert.deepEqual(calls, ["http://a.test/dav/"]);
      // 等待期间把地址换成局域网 B
      const url = [...view.el.querySelectorAll("input")].find((el) => el.getAttribute("aria-label") === t("ui.sync.url"));
      await act(async () => {
        Object.getOwnPropertyDescriptor(dom.window.HTMLInputElement.prototype, "value").set.call(url, "http://192.168.1.5/dav/");
        url.dispatchEvent(new dom.window.Event("input", { bubbles: true }));
      });
      assert.equal(state.revision, 4);
      await act(async () => rejectAsk());
      // 失败断言的 actual 不能是挂载中的元素（生成错误消息会遍历 React 挂上去的内部对象），用布尔值比较
      assert.equal(!!dialog(), false, "the ask must not open a dialog after the address changed");
      assert.equal(state.settings.webdav.http_ok, undefined);
      assert.deepEqual(calls, ["http://a.test/dav/"], "the stale operation must not retry with the new address");
      // 作废后用户再点一次：按当前地址重新发起
      await click(view.el, `ui.sync.${name}`);
      if (name === "download") await click(dialog(), "ui.sync.download");
      assert.deepEqual(calls, ["http://a.test/dav/", "http://192.168.1.5/dav/"]);
    } finally { await view.close(); }
  }
});
