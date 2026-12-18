import assert from "node:assert/strict";
import { after, test } from "node:test";
import { createServer } from "vite";

// 侧栏的树（#170）：分组是文件夹，成员程序挂在分组下面；没有单独设置的成员也列出。
const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const { initPlatform } = await server.ssrLoadModule("/src/platform.ts");
const tree = await server.ssrLoadModule("/src/sidebarTree.ts");
initPlatform("windows");

const scope = (id, kind, extra = {}) => ({ id, name: id, kind, bindings: [], ...extra });
const app = (id, exe, extra = {}) => scope(id, "app", { app: { exe, regex: false }, ...extra });
const title = (s) => s.name;
const config = () => ({
  scopes: [
    app("Notepad", "notepad.exe"),
    scope("Browsers", "group", { members: [{ exe: "firefox.exe" }, { exe: "chrome.exe" }, { exe: "msedge.exe" }] }),
    scope("All", "global"),
    app("Chrome", "C:\\Apps\\Chrome\\chrome.exe"),
    scope("Desktop", "special", { special: "desktop" }),
    scope("Work", "group", { members: [{ exe: "WINWORD.EXE" }, { exe: "CHROME.EXE" }, { exe: "^excel.*", regex: true }] }),
    app("Apple", "apple.exe"),
  ],
});

test("顺序：所有程序 → 特殊区域 → 分组（配置顺序）→ 不在分组里的程序（按名称）", () => {
  const nodes = tree.sidebarTree(config(), title, "en");
  assert.deepEqual(
    nodes.map((n) => [n.type, config().scopes[n.index].id]),
    [["scope", "All"], ["scope", "Desktop"], ["group", "Browsers"], ["group", "Work"], ["scope", "Apple"], ["scope", "Notepad"]],
  );
});

test("分组下列出全部成员：有单独设置的指向程序作用域，其余作为成员；按名称排序", () => {
  const browsers = tree.sidebarTree(config(), title, "en").find((n) => n.type === "group" && n.index === 1);
  assert.deepEqual(browsers.children, [
    { type: "scope", index: 3 },
    { type: "member", exe: "firefox.exe", regex: false },
    { type: "member", exe: "msedge.exe", regex: false },
  ]);
});

test("同一程序在多个分组里时只挂在第一个分组下，与引擎一致；正则成员照原样列出", () => {
  const work = tree.sidebarTree(config(), title, "en").find((n) => n.type === "group" && n.index === 5);
  assert.deepEqual(work.children, [
    { type: "member", exe: "^excel.*", regex: true },
    { type: "member", exe: "WINWORD.EXE", regex: false },
  ]);
});

test("按分组页同一规则隐藏的成员不列出；有单独设置的照常列出", () => {
  const hidden = (exe) => exe === "firefox.exe" || exe === "chrome.exe";
  const browsers = tree.sidebarTree(config(), title, "en", hidden).find((n) => n.type === "group" && n.index === 1);
  assert.deepEqual(browsers.children, [
    { type: "scope", index: 3 },
    { type: "member", exe: "msedge.exe", regex: false },
  ]);
});

test("程序作用域按文件名认同一程序；所在分组用于自动展开", () => {
  assert.equal(tree.appScopeIndex(config(), "chrome.exe"), 3);
  assert.equal(tree.appScopeIndex(config(), "firefox.exe"), -1);
  assert.equal(tree.groupOfSelection(config(), { index: 3 }), 1);
  assert.equal(tree.groupOfSelection(config(), { index: 0 }), -1);
  assert.equal(tree.groupOfSelection(config(), { exe: "winword.exe" }), 5);
  assert.equal(tree.memberFallbackName("C:\\Office\\WINWORD.EXE"), "WINWORD");
});

test("搜索折叠组里的独立程序、成员和显示名，不改原树", () => {
  const c = config();
  const nodes = tree.sidebarTree(c, title, "en");
  const search = (q) => tree.filterTree(nodes, c.scopes, title, q, (exe) => exe === "msedge.exe" ? "Microsoft Edge" : undefined);
  assert.deepEqual(search(" CHROME.exe "), [{ type: "group", index: 1, children: [{ type: "scope", index: 3 }] }]);
  assert.equal(search("microsoft")[0].children[0].exe, "msedge.exe");
  assert.equal(search("firefox")[0].children.length, 1);
  assert.equal(search("browsers")[0].children.length, 3);
  assert.deepEqual(search("Notepad"), [{ type: "scope", index: 0 }]);
  assert.equal(search(" "), nodes);
});

test("侧栏搜索也能按拼音找程序和分组", async () => {
  const { initPinyin } = await server.ssrLoadModule("/src/pinyin.ts");
  initPinyin({ 记: ["ji"], 事: ["shi"], 本: ["ben"], 浏: ["liu"], 览: ["lan"], 器: ["qi"] });
  try {
    const c = config();
    const zh = (s) => ({ Notepad: "记事本", Browsers: "浏览器" })[s.name] ?? s.name;
    const nodes = tree.sidebarTree(c, zh, "en");
    const search = (q) => tree.filterTree(nodes, c.scopes, zh, q, () => undefined);
    assert.deepEqual(search("jsb"), [{ type: "scope", index: 0 }]);
    assert.equal(search("liulanqi")[0].children.length, 3);
  } finally {
    initPinyin({});
  }
});
