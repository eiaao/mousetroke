import assert from "node:assert/strict";
import { after, test } from "node:test";
import { createServer } from "vite";

// 程序分组（#148）的纯函数：一个程序只属于一个分组、按文件名认同一程序、移动与清除。
const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const { initPlatform } = await server.ssrLoadModule("/src/platform.ts");
const g = await server.ssrLoadModule("/src/groups.ts");
initPlatform("windows");

const scope = (id, kind, extra = {}) => ({ id, name: id, kind, bindings: [], ...extra });
const base = () => ({
  version: 3,
  settings: {},
  gestures: [],
  scopes: [
    scope("global", "global"),
    scope("chrome", "app", { app: { exe: "C:\\Apps\\Chrome\\chrome.exe" } }),
    scope("browsers", "group", { members: [{ exe: "chrome.exe" }, { exe: "firefox.exe" }] }),
    scope("work", "group", { members: [{ exe: "WINWORD.EXE" }] }),
  ],
});
const names = (c, i) => (c.scopes[i].members ?? []).map((m) => m.exe);

test("按文件名认同一程序：完整路径的程序作用域也能找到所属分组", () => {
  assert.equal(g.groupIndexOf(base(), "C:\\Apps\\Chrome\\chrome.exe"), 2);
  assert.equal(g.groupIndexOf(base(), "CHROME.EXE"), 2);
  assert.equal(g.groupIndexOf(base(), "notepad.exe"), -1);
});

test("加入分组会从原分组移出，已在本组的不重复", () => {
  const c = g.addMembers(base(), 3, ["D:\\x\\Chrome.exe", "winword.exe", "excel.exe"]);
  assert.deepEqual(names(c, 2), ["firefox.exe"]);
  assert.deepEqual(names(c, 3), ["WINWORD.EXE", "Chrome.exe", "excel.exe"]);
});

test("程序页切换所属分组与移出", () => {
  let c = g.setAppGroup(base(), "C:\\Apps\\Chrome\\chrome.exe", 3);
  assert.deepEqual(names(c, 2), ["firefox.exe"]);
  assert.ok(names(c, 3).includes("chrome.exe"));
  c = g.setAppGroup(c, "chrome.exe", -1);
  assert.equal(g.groupIndexOf(c, "chrome.exe"), -1);
});

test("清除成员与冲突检测", () => {
  const c = g.removeMembers(base(), 2, ["FIREFOX.exe"]);
  assert.deepEqual(names(c, 2), ["chrome.exe"]);
  const dup = base();
  dup.scopes[3].members.push({ exe: "chrome.exe" });
  assert.deepEqual(g.otherGroupsOf(dup, "chrome.exe", 3), [2]);
  assert.deepEqual(g.otherGroupsOf(base(), "chrome.exe", 2), []);
});
