import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, test } from "node:test";
import { createServer } from "vite";
import { act, createElement, useState } from "react";
import { JSDOM } from "jsdom";

const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const { LlmDialog, LlmEngine } = await server.ssrLoadModule("/src/components/LlmDialog.tsx");
const { initLang, t } = await server.ssrLoadModule("/src/i18n/index.ts");
const { initPinyin } = await server.ssrLoadModule("/src/pinyin.ts");
const { api } = await server.ssrLoadModule("/src/api.ts");
const { initPlatform } = await server.ssrLoadModule("/src/platform.ts");
initPlatform("windows");

const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://localhost/" });
Object.assign(globalThis, { window: dom.window, document: dom.window.document, HTMLElement: dom.window.HTMLElement, HTMLInputElement: dom.window.HTMLInputElement, Event: dom.window.Event, location: dom.window.location, IS_REACT_ACT_ENVIRONMENT: true });
initLang({ setting: "zh-CN" });
Object.defineProperty(globalThis, "navigator", { value: dom.window.navigator, configurable: true });
const { createRoot } = await import("react-dom/client");
after(() => dom.window.close());

const { vendors } = JSON.parse(readFileSync(new URL("../../../mousetroke-core/assets/llm-vendors.json", import.meta.url), "utf8"));
const view = (over = {}) => ({ vendors, choice: null, saved: {}, ...over });
const settle = (ms = 0) => act(async () => { await new Promise((r) => setTimeout(r, ms)); });

async function mount(element) {
  const el = document.createElement("div");
  document.body.append(el);
  const root = createRoot(el);
  await act(async () => root.render(element));
  await settle();
  return { el, async close() { await act(async () => root.unmount()); el.remove(); } };
}
const set = (el, value) => act(async () => {
  Object.getOwnPropertyDescriptor(dom.window.HTMLInputElement.prototype, "value").set.call(el, value);
  el.dispatchEvent(new dom.window.Event("input", { bubbles: true }));
});
const button = (el, key) => [...el.querySelectorAll("button")].find((b) => b.textContent === t(key));
const click = (el, key) => act(async () => button(el, key).click());
const key = (el, k) => act(async () => el.dispatchEvent(new dom.window.KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true })));
const popup = () => document.querySelector(".combo-popup");
const options = () => [...(popup()?.querySelectorAll("[role=option]") ?? [])];
/** 打开下拉框，输入 `text`，返回剩下的选项文字。 */
const filter = async (el, text) => { await act(async () => el.click()); await set(el, text); return options().map((o) => o.querySelector(".combo-label").textContent); };
const choose = async (el, text) => { await filter(el, text); await act(async () => options()[0].click()); };
const vendorBox = (el) => el.querySelector("#llm-vendor");
const modelBox = (el) => el.querySelector("#llm-model");
const dialog = async (over) => {
  const log = { saved: 0, closed: 0 };
  const v = await mount(createElement(LlmDialog, { view: view(over), onSaved: () => { log.saved += 1; }, onClose: () => { log.closed += 1; } }));
  return { ...v, log };
};

test("vendors are grouped, models run from new to old with the recommended one selected", async () => {
  api.llmModels = async () => { throw new Error("offline"); };
  const v = await dialog();
  try {
    const vendor = vendorBox(v.el);
    await act(async () => vendor.click());
    assert.deepEqual([...popup().querySelectorAll("[role=group]")].map((g) => g.getAttribute("aria-label")), ["common", "cn", "cloud", "global", "local", "misc"].map((g) => t(`ui.llm.group_${g}`)));
    assert.equal(options().length, vendors.length + 1);
    assert.equal(options().at(-1).textContent.endsWith(t("ui.llm.custom")), true);
    assert.equal(popup().querySelectorAll("img").length, vendors.length - 2, "UCloud、金山云和自定义用首字");
    await key(vendor, "Escape");
    assert.equal(popup(), null);
    assert.equal(modelBox(v.el).value, "Qwen3.8 Flash");
    await act(async () => modelBox(v.el).click());
    const on = popup().querySelector("[aria-selected=true]");
    assert.equal(on.textContent, `Qwen3.8 Flash${t("ui.llm.tag_recommended")}2026-08`);
    await key(modelBox(v.el), "Escape");
    assert.ok(button(v.el, "ui.llm.test_save").disabled, "还没有密钥");
    assert.ok(!v.el.querySelector(".llm-privacy").classList.contains("warn"));
    await choose(vendor, "deepseek");
    assert.ok(v.el.querySelector(".llm-privacy").classList.contains("warn"), "可能用于训练的要醒目");
    // 只有需要的服务商才多出输入框
    const names = () => [...v.el.querySelectorAll("input:not([role=combobox])")].map((i) => i.name || i.id);
    for (const [id, inputs] of [["openai", ["llm-key"]], ["azure-foundry", ["resource", "deployment", "llm-key"]], ["aws-bedrock", ["region", "llm-key"]], ["cloudflare-workers-ai", ["account_id", "llm-key"]], ["custom", ["url", "llm-key", "llm-model"]]]) {
      await choose(vendor, id === "custom" ? t("ui.llm.custom") : id);
      assert.deepEqual(names(), inputs, id);
    }
    await choose(vendor, "ollama");
    await settle(650);
    assert.deepEqual(names(), ["url", "llm-model"], "本机服务不要密钥");
    assert.ok(v.el.textContent.includes(t("ui.llm.models_failed_local")));
    // 本机服务商填了别的电脑的地址，不能说截图不离开这台电脑
    const url = v.el.querySelector("[name=url]");
    for (const [address, stays] of [["http://127.0.0.1:11434/v1", true], ["https://127.0.0.1.example.com/v1", false], ["http://localhost:11434/v1", true], ["https://192.168.1.9/v1", false]]) {
      await set(url, address);
      const said = v.el.querySelector(".llm-privacy").textContent;
      assert.deepEqual([said.includes(t("ui.llm.training_local")), said.includes(t("ui.llm.sends_custom"))], [stays, !stays], address);
    }
  } finally { await v.close(); }
});

test("test and save: failures explain why and still allow saving; edits drop stale results", async () => {
  const calls = [];
  api.llmModels = async () => { throw new Error("offline"); };
  api.llmSave = async (...a) => { calls.push(a); };
  const v = await dialog();
  try {
    const key = v.el.querySelector("#llm-key");
    assert.equal(key.type, "password");
    await set(key, "sk-new");
    for (const [result, text] of [[async () => false, "ui.llm.test_misread"], [async () => { throw { key: "llm.error.payment", params: {} }; }, "llm.error.payment"]]) {
      api.llmTest = result;
      await click(v.el, "ui.llm.test_save");
      assert.equal(v.el.querySelector("[role=alert]").textContent, t(text));
      assert.equal(calls.length, 0);
      assert.ok(button(v.el, "ui.llm.save_anyway"));
    }
    let finish;
    api.llmTest = () => new Promise((r) => { finish = r; });
    await click(v.el, "ui.llm.test_save");
    assert.ok(button(v.el, "ui.llm.testing").disabled);
    await choose(modelBox(v.el), "qwen4 max");
    await act(async () => finish(true));
    assert.deepEqual([calls.length, v.log.saved], [0, 0], "测试途中改过内容，旧结果不作数");
    api.llmTest = async () => { throw { key: "llm.error.network", params: {} }; };
    await click(v.el, "ui.llm.test_save");
    await click(v.el, "ui.llm.save_anyway");
    assert.deepEqual(calls, [[{ vendor: "aliyun-cn", model: "qwen4-max", url: "", fields: {} }, "sk-new"]]);
    assert.equal(v.log.saved, 1);
  } finally { await v.close(); }
});

test("a saved key is offered only for its own vendor and domain", async () => {
  api.llmModels = async () => { throw new Error("offline"); };
  const v = await dialog({ choice: { vendor: "custom", model: "m", url: "https://a.example.com/v1", fields: {} }, saved: { custom: "https://a.example.com", "aws-bedrock": "https://bedrock-runtime.us-east-1.amazonaws.com" } });
  try {
    const hint = () => v.el.querySelector("#llm-key").placeholder;
    assert.equal(hint(), t("ui.llm.key_saved"));
    await set(v.el.querySelector("[name=url]"), "https://b.example.com/v1");
    assert.equal(hint(), "");
    await set(v.el.querySelector("#llm-key"), "sk-typed");
    await choose(vendorBox(v.el), "bedrock");
    assert.equal(v.el.querySelector("#llm-key").value, "", "换服务商时清掉刚输入的密钥");
    await set(v.el.querySelector("[name=region]"), "us-east-1");
    assert.equal(hint(), t("ui.llm.key_saved"));
    await set(v.el.querySelector("[name=region]"), "eu-west-1");
    assert.equal(hint(), "");
  } finally { await v.close(); }
});

test("vendors are found by either name, alias or pinyin, with the match highlighted", async () => {
  api.llmModels = async () => { throw new Error("offline"); };
  initPinyin({ 智: ["zhi"], 谱: ["pu"], 腾: ["teng"], 讯: ["xun"], 混: ["hun"], 元: ["yuan"] });
  const v = await dialog();
  try {
    const box = vendorBox(v.el);
    for (const [q, name] of [["zhipu", "智谱"], ["alibaba", "阿里云百炼"], ["通义", "阿里云百炼"], ["txhy", "腾讯混元"], ["moonshot", "Kimi"]]) assert.equal((await filter(box, q))[0], name, q);
    await filter(box, "混元");
    assert.equal(popup().querySelector("mark").textContent, "混元");
    assert.deepEqual(await filter(box, "没有这家"), []);
    assert.equal(popup().textContent, t("ui.combo.empty"));
    await key(box, "Enter");
    assert.equal(box.value, "没有这家", "没有匹配时回车什么也不做");
    await key(box, "Escape");
    assert.equal(box.value, "阿里云百炼");
  } finally { initPinyin({}); await v.close(); }
});

test("the combo box works from the keyboard and never submits or closes the dialog", async () => {
  api.llmModels = async () => { throw new Error("offline"); };
  let tests = 0;
  api.llmTest = async () => { tests += 1; return false; };
  const v = await dialog();
  try {
    const box = vendorBox(v.el);
    const active = () => document.getElementById(box.getAttribute("aria-activedescendant"))?.querySelector(".combo-label").textContent;
    await set(v.el.querySelector("#llm-key"), "sk-x");
    assert.deepEqual([box.getAttribute("role"), box.getAttribute("aria-expanded")], ["combobox", "false"]);
    await key(box, "ArrowDown");
    assert.deepEqual([box.getAttribute("aria-expanded"), box.getAttribute("aria-controls"), active()], ["true", popup().id, "阿里云百炼"], "打开时在当前项");
    await key(box, "ArrowDown");
    assert.equal(active(), "火山方舟（豆包）");
    await key(box, "ArrowUp");
    await key(box, "ArrowUp");
    assert.equal(active(), t("ui.llm.custom"), "到头后回到另一头");
    await key(box, "Escape");
    assert.deepEqual([popup(), v.log.closed, box.value], [null, 0, "阿里云百炼"]);
    await set(box, "zai");
    await key(box, "Enter");
    assert.deepEqual([box.value, modelBox(v.el).value, tests], ["Z.AI（智谱国际）", "GLM-4.6V Flash", 0], "换服务商后选好推荐模型");
    assert.equal(v.el.querySelector("#llm-key").value, "");
    // 离开输入框就收起
    await act(async () => { box.focus(); box.click(); });
    assert.ok(popup());
    await act(async () => v.el.querySelector("#llm-key").focus());
    assert.equal(popup(), null);
    await key(box, "Escape");
    assert.equal(v.log.closed, 1, "收起后 Esc 才关弹窗");
  } finally { await v.close(); }
});

test("typing a full model name picks exactly that model, by Enter or by leaving the box", async () => {
  const v = await dialog();
  try {
    await choose(vendorBox(v.el), "openai");
    const box = modelBox(v.el);
    await set(box, "gpt-4o");
    await key(box, "Enter");
    assert.equal(box.value, "GPT-4o", "清单里 mini 排在前面");
    await set(box, "GPT-4o-MINI");
    await act(async () => { box.focus(); v.el.querySelector("#llm-key").focus(); });
    assert.equal(box.value, "GPT-4o mini");
  } finally { await v.close(); }
});

test("a full model id still picks that model when the list arrives in another order", async () => {
  let arrive;
  api.llmModels = () => new Promise((resolve) => { arrive = resolve; });
  const v = await dialog();
  try {
    await set(v.el.querySelector("#llm-key"), "sk-x");
    await settle(650);
    const box = modelBox(v.el);
    await set(box, "qwen3.8-flash");
    const ids = ["qwen3.8-flash-a", "qwen3.8-flash-b", "qwen3.8-flash"];
    await act(async () => arrive(ids.map((id) => ({ id, name: id }))));
    await key(box, "Enter");
    assert.equal(box.value, "qwen3.8-flash");
    // 自己移过高亮的，按移到的那一项
    await set(box, "qwen3.8-flas");
    await set(box, "qwen3.8-flash");
    await key(box, "ArrowUp");
    await key(box, "Enter");
    assert.equal(box.value, "qwen3.8-flash-b");
  } finally { await v.close(); }
});

test("model lists come from the vendor once a key is there", async () => {
  const asked = [];
  api.llmModels = async (choice, key) => { asked.push([choice.vendor, key]); return [{ id: "new-vl", name: "New VL", released: "2027-01-01" }, { id: "qwen3.8-flash", name: "Qwen3.8 Flash", released: "2026-08-26" }]; };
  const v = await dialog();
  try {
    assert.deepEqual(asked, [], "没有密钥时不请求");
    await set(v.el.querySelector("#llm-key"), "sk-a");
    await set(v.el.querySelector("#llm-key"), "sk-ab");
    await settle(650);
    assert.deepEqual(asked, [["aliyun-cn", "sk-ab"]], "停下输入才请求一次");
    assert.deepEqual(await filter(modelBox(v.el), ""), ["New VL", "Qwen3.8 Flash"]);
    assert.equal(modelBox(v.el).value, "");
    await key(modelBox(v.el), "Escape");
    assert.equal(modelBox(v.el).value, "Qwen3.8 Flash");
    // 公开列表不用密钥；没有推荐款时要用户自己选
    await choose(vendorBox(v.el), "openrouter");
    await settle(10);
    assert.deepEqual(asked.at(-1), ["openrouter", ""]);
    assert.deepEqual([modelBox(v.el).value, modelBox(v.el).placeholder], ["", t("ui.llm.model_pick")]);
    // 没有匹配的：直接当作模型名用
    assert.deepEqual(await filter(modelBox(v.el), "mine/vl"), [t("ui.combo.use", { text: "mine/vl" })]);
    await key(modelBox(v.el), "Enter");
    assert.deepEqual([modelBox(v.el).value, popup()], ["mine/vl", null]);
  } finally { await v.close(); }
});

test("choosing the AI model opens the dialog until it is set up, and cancelling goes back", async () => {
  api.llmModels = async () => { throw new Error("offline"); };
  let stored = view();
  api.llmGet = async () => stored;
  api.llmTest = async () => true;
  api.llmSave = async (choice) => { stored = view({ choice, saved: { "aliyun-cn": "https://dashscope.aliyuncs.com" } }); };
  let engine, setEngine;
  const Host = () => { [engine, setEngine] = useState("ocr_wechat"); return createElement(LlmEngine, { value: engine, onChange: setEngine }, (line, action) => createElement("div", null, line, action)); };
  const v = await mount(createElement(Host));
  const shown = () => !!v.el.querySelector("[role=dialog]");
  try {
    assert.equal(v.el.textContent, "");
    await act(async () => setEngine("ocr_llm"));
    assert.ok(shown());
    await act(async () => v.el.querySelector(".modal-head .icon-btn").click());
    assert.deepEqual([shown(), engine], [false, "ocr_wechat"]);
    await act(async () => setEngine("ocr_llm"));
    await set(v.el.querySelector("#llm-key"), "sk-x");
    await click(v.el, "ui.llm.test_save");
    await settle();
    assert.deepEqual([shown(), engine], [false, "ocr_llm"]);
    assert.deepEqual([v.el.querySelector(".llm-name").textContent, !!v.el.querySelector(".llm-name img")], ["阿里云百炼 · Qwen3.8 Flash", true]);
    // 设置过就不再弹窗，取消“更改”也不退回
    await act(async () => setEngine("ocr_auto"));
    await act(async () => setEngine("ocr_llm"));
    assert.ok(!shown());
    await click(v.el, "ui.llm.change");
    await act(async () => v.el.querySelector(".modal-head .icon-btn").click());
    assert.deepEqual([shown(), engine], [false, "ocr_llm"]);
  } finally { await v.close(); }
});
