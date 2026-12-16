import assert from "node:assert/strict";
import { after, test } from "node:test";
import { createServer } from "vite";
import { act, createElement, useState } from "react";
import { JSDOM } from "jsdom";

// #193：侧栏点整行展开收起、列表内重命名、右键菜单；自定义图标的裁剪；没改过的新手势自动丢掉。
const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());

const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://localhost/" });
Object.assign(globalThis, { window: dom.window, document: dom.window.document, HTMLElement: dom.window.HTMLElement, HTMLInputElement: dom.window.HTMLInputElement, Node: dom.window.Node, Element: dom.window.Element, Event: dom.window.Event, localStorage: dom.window.localStorage, location: dom.window.location, requestAnimationFrame: (fn) => setTimeout(fn, 0), IS_REACT_ACT_ENVIRONMENT: true });
Object.defineProperty(globalThis, "navigator", { value: dom.window.navigator, configurable: true });
globalThis.ResizeObserver = class { observe() {} disconnect() {} };
dom.window.HTMLElement.prototype.scrollIntoView = function () {};
const { createRoot } = await import("react-dom/client");
after(() => dom.window.close());

const { initPlatform } = await server.ssrLoadModule("/src/platform.ts");
const { t } = await server.ssrLoadModule("/src/i18n/index.ts");
const { api } = await server.ssrLoadModule("/src/api.ts");
const { Sidebar } = await server.ssrLoadModule("/src/components/Sidebar.tsx");
const gesture = await server.ssrLoadModule("/src/gesture.ts");
const store = await server.ssrLoadModule("/src/store.ts");
const crop = await server.ssrLoadModule("/src/iconCrop.ts");
const { BindingList } = await server.ssrLoadModule("/src/components/BindingList.tsx");
initPlatform("windows");
api.appsInstalled = async (exes) => Object.fromEntries(exes.map((e) => [e, true]));
api.groupTemplates = async () => [];
api.appNames = async (exes) => Object.fromEntries(exes.map((e) => [e, null]));
api.updateHint = async () => null;

const scopes = [
  { id: "all", name: "", kind: "global", bindings: [] },
  { id: "desk", name: "", kind: "special", special: "desktop", bindings: [] },
  { id: "web", name: "Web", kind: "group", members: [{ exe: "firefox.exe" }, { exe: "chrome.exe" }], bindings: [] },
  { id: "ch", name: "Chrome", kind: "app", app: { exe: "chrome.exe", regex: false }, bindings: [] },
  { id: "np", name: "Notepad", kind: "app", app: { exe: "notepad.exe", regex: false }, bindings: [] },
  { id: "dev", name: "Dev", kind: "group", members: [], bindings: [], disabled: true },
];

async function mountSidebar(initial = { kind: "scope", index: 0 }, extra = {}) {
  localStorage.clear();
  const calls = [];
  let setView;
  function Harness() {
    const [view, set] = useState(initial);
    setView = set;
    return createElement(Sidebar, {
      scopes, view, gestureCount: 0, gesturesNew: false, engine: { running: true, exeFound: true }, saveState: "idle",
      onView: (v) => { calls.push(["view", v]); set(v); },
      onAddApp: () => calls.push(["add_app"]), onAddGroup: () => calls.push(["add_group"]), onStartEngine() {},
      onRename: (i, name) => calls.push(["rename", i, name]),
      onMenu: (cmd) => calls.push(["menu", cmd]),
      ...extra,
    });
  }
  const el = document.createElement("div");
  document.body.append(el);
  const root = createRoot(el);
  await act(async () => root.render(createElement(Harness)));
  return { el, calls, setView: (v) => act(async () => setView(v)), close: () => act(async () => root.unmount()).then(() => el.remove()) };
}
const row = (el, label) => [...el.querySelectorAll(".nav-tree .nav-item")].find((b) => b.querySelector(".nav-label")?.textContent === label);
const folder = (el, label) => row(el, label)?.closest(".nav-folder");
const click = (el) => act(async () => el.click());
const key = (el, value, extra = {}) => act(async () => el.dispatchEvent(new dom.window.KeyboardEvent("keydown", { key: value, bubbles: true, cancelable: true, ...extra })));
const context = (el) => act(async () => el.dispatchEvent(new dom.window.MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 10, clientY: 10 })));
const menuItems = () => [...document.querySelectorAll(".nav-context-menu [role=menuitem], .nav-context-menu [role=menuitemcheckbox]")].filter((b) => !b.closest(".nav-context-sub")).map((b) => b.textContent);
const menuItem = (text) => [...document.querySelectorAll(".nav-context-menu [role^=menuitem]")].find((b) => b.textContent === text);
async function type(input, value) {
  await act(async () => {
    Object.getOwnPropertyDescriptor(dom.window.HTMLInputElement.prototype, "value").set.call(input, value);
    input.dispatchEvent(new dom.window.Event("input", { bubbles: true }));
  });
}

test("实验性功能紧跟统计，点选后切换页面", async () => {
  const v = await mountSidebar({ kind: "stats" });
  try {
    const items = [...v.el.querySelectorAll(".nav-bottom .nav-item")];
    const stats = items.findIndex(b => b.textContent === t("ui.sidebar.stats"));
    assert.ok(stats >= 0);
    const labs = items[stats + 1];
    assert.equal(labs.textContent, t("labs.title"));
    await click(labs);
    assert.deepEqual(v.calls, [["view", { kind: "labs" }]]);
    assert.ok(labs.classList.contains("on"));
  } finally {
    await v.close();
  }
});

test("点没选中的分组：选中并展开；再点已选中的分组：收起，再点展开", async () => {
  const v = await mountSidebar();
  assert.ok(!folder(v.el, "Web").classList.contains("open"));
  await click(row(v.el, "Web"));
  assert.deepEqual(v.calls.splice(0), [["view", { kind: "scope", index: 2 }]]);
  assert.ok(folder(v.el, "Web").classList.contains("open"));
  await click(row(v.el, "Web"));
  assert.ok(!folder(v.el, "Web").classList.contains("open"), "点已选中的分组收起");
  await click(row(v.el, "Web"));
  assert.ok(folder(v.el, "Web").classList.contains("open"), "再点展开");
  await v.close();
});

test("F2 在列表里重命名选中的分组：回车保存、Esc 取消、清空不改", async () => {
  const v = await mountSidebar({ kind: "scope", index: 2 });
  await key(document.body, "F2");
  let input = v.el.querySelector(".nav-tree input.nav-rename");
  assert.ok(input, "F2 后出现输入框");
  assert.equal(input.value, "Web");
  await type(input, "网站");
  await context(input);
  assert.deepEqual(menuItems(), [], "输入框里右键用系统菜单，不弹侧栏菜单");
  await key(input, "Enter", { isComposing: true });
  assert.ok(v.el.querySelector(".nav-tree input.nav-rename"), "输入法选字的回车不算确认");
  assert.deepEqual(v.calls, []);
  await key(input, "Enter");
  assert.deepEqual(v.calls.splice(0), [["rename", 2, "网站"]]);
  assert.equal(v.el.querySelector(".nav-tree input.nav-rename"), null);

  await key(document.body, "F2");
  input = v.el.querySelector(".nav-tree input.nav-rename");
  await type(input, "别的");
  await key(input, "Escape");
  assert.equal(v.el.querySelector(".nav-tree input.nav-rename"), null);
  await key(document.body, "F2");
  input = v.el.querySelector(".nav-tree input.nav-rename");
  await type(input, "  ");
  await key(input, "Enter");
  assert.deepEqual(v.calls.splice(0), [], "Esc 和清空都不改名");
  await v.close();
});

test("F2 也能重命名程序；通用、在别的输入框里按 F2 不进入重命名", async () => {
  const v = await mountSidebar({ kind: "scope", index: 4 });
  await key(document.body, "F2");
  assert.equal(v.el.querySelector(".nav-tree input.nav-rename")?.value, "Notepad");
  await key(v.el.querySelector(".nav-tree input.nav-rename"), "Escape");
  await v.setView({ kind: "scope", index: 0 });
  await key(document.body, "F2");
  assert.equal(v.el.querySelector(".nav-tree input.nav-rename"), null);
  await v.setView({ kind: "scope", index: 4 });
  const other = document.createElement("input");
  document.body.append(other);
  await key(other, "F2");
  assert.equal(v.el.querySelector(".nav-tree input.nav-rename"), null);
  other.remove();
  await v.close();
});

test("右键菜单：各类条目列出能做的操作，点了发出对应命令", async () => {
  const v = await mountSidebar();
  await context(row(v.el, "Web"));
  assert.deepEqual(menuItems(), [t("ui.list.add_gesture"), t("ui.sidebar.menu.rename"), t("ui.sidebar.menu.icon"), t("ui.sidebar.menu.add_members"), t("ui.sidebar.menu.disable"), t("ui.list.inherit_global"), t("ui.groups.delete")]);
  await click(menuItem(t("ui.sidebar.menu.icon")));
  assert.deepEqual(v.calls.splice(0), [["menu", { type: "icon", index: 2 }]]);
  assert.deepEqual(menuItems(), [], "点完菜单关闭");

  await context(row(v.el, "Web"));
  await click(menuItem(t("ui.sidebar.menu.rename")));
  assert.equal(v.el.querySelector(".nav-tree input.nav-rename")?.value, "Web", "右键重命名在列表里改");
  await key(v.el.querySelector(".nav-tree input.nav-rename"), "Escape");

  await context(row(v.el, "Notepad"));
  assert.deepEqual(menuItems(), [t("ui.list.add_gesture"), t("ui.sidebar.menu.rename"), t("ui.sidebar.menu.move"), t("ui.sidebar.menu.disable"), t("ui.list.inherit_global"), t("ui.list.remove_app")]);
  await click(menuItem(t("ui.sidebar.menu.move")));
  const sub = [...document.querySelectorAll(".nav-context-sub [role=menuitemradio]")];
  assert.deepEqual(sub.map((b) => [b.textContent, b.getAttribute("aria-checked")]), [[t("ui.groups.no_group"), "true"], ["Web", "false"], ["Dev", "false"]]);
  await click(sub[2]);
  assert.deepEqual(v.calls.splice(0), [["menu", { type: "move", exe: "notepad.exe", group: 5 }]]);

  await context(row(v.el, "Notepad"));
  await click(menuItem(t("ui.list.inherit_global")));
  assert.deepEqual(v.calls.splice(0), [["menu", { type: "inherit", index: 4 }]]);

  await context(row(v.el, t("scope.global")));
  assert.deepEqual(menuItems(), [t("ui.list.add_gesture")]);
  await click(menuItem(t("ui.list.add_gesture")));
  assert.deepEqual(v.calls.splice(0), [["menu", { type: "new_gesture", index: 0 }]]);

  await context(row(v.el, t("scope.desktop")));
  assert.deepEqual(menuItems(), [t("ui.list.add_gesture"), t("ui.sidebar.menu.disable"), t("ui.list.inherit_global")]);
  await key(document.body, "Escape");
  assert.deepEqual(menuItems(), []);
  await v.close();
});

test("右键列表空白处：添加程序、新建分组；右键条目时不弹这个菜单", async () => {
  const v = await mountSidebar();
  const blank = v.el.querySelector(".nav-tree .scroll-content");
  await context(blank);
  assert.deepEqual(menuItems(), [t("ui.sidebar.add_app"), t("ui.sidebar.add_group")]);
  await click(menuItem(t("ui.sidebar.add_group")));
  await context(blank);
  await click(menuItem(t("ui.sidebar.add_app")));
  assert.deepEqual(v.calls.splice(0), [["add_group"], ["add_app"]]);
  await context(row(v.el, "Notepad"));
  assert.ok(!menuItems().includes(t("ui.sidebar.add_app")), "条目上的右键是条目菜单");
  await key(document.body, "Escape");
  await v.close();
});

test("右键分组里没单独设置的程序：单独设置、移到分组、从分组移出", async () => {
  const v = await mountSidebar();
  await click(row(v.el, "Web"));
  v.calls.splice(0);
  await context(row(v.el, "firefox"));
  assert.deepEqual(menuItems(), [t("ui.sidebar.menu.open_member"), t("ui.sidebar.menu.move"), t("ui.sidebar.menu.remove_member")]);
  await click(menuItem(t("ui.sidebar.menu.open_member")));
  assert.deepEqual(v.calls.splice(0), [["view", { kind: "member", exe: "firefox.exe" }]]);
  // 鼠标先悬停展开子菜单再点“移到分组”：子菜单保持打开
  await context(row(v.el, "firefox"));
  const moveRow = document.querySelector(".nav-context-move");
  await act(async () => moveRow.dispatchEvent(new dom.window.MouseEvent("mouseover", { bubbles: true, relatedTarget: document.body })));
  await click(menuItem(t("ui.sidebar.menu.move")));
  assert.ok(document.querySelector(".nav-context-sub"), "点击不会把悬停打开的子菜单关掉");
  await key(document.body, "Escape");
  await context(row(v.el, "firefox"));
  await click(menuItem(t("ui.sidebar.menu.remove_member")));
  assert.deepEqual(v.calls.splice(0), [["menu", { type: "remove_member", exe: "firefox.exe" }]]);
  await v.close();
});

test("键盘打开右键菜单：Shift+F10 和菜单键", async () => {
  const v = await mountSidebar();
  await key(row(v.el, "Dev"), "F10", { shiftKey: true });
  assert.equal(menuItems()[0], t("ui.list.add_gesture"));
  assert.ok(menuItems().includes(t("ui.sidebar.menu.enable")), "已禁用的显示“启用”");
  await key(document.body, "Escape");
  await key(row(v.el, "Dev"), "ContextMenu");
  assert.equal(menuItems()[0], t("ui.list.add_gesture"));
  await key(document.body, "Escape");
  await v.close();
});

// ---------------------------------------------------------------- 没改过的新手势

const fresh = (extra = {}) => ({ ...gesture.newBinding(), ...extra });

test("新建后没选动作、没加步骤、名字没改才算没改过", () => {
  assert.equal(gesture.untouchedNew(fresh()), true);
  assert.equal(gesture.untouchedNew(fresh({ pattern: [{ type: "press", key: "mouse:middle" }] })), true, "只换了起手键也算没改");
  assert.equal(gesture.untouchedNew(fresh({ pattern: [{ type: "edge", edge: 12 }], name: t("ui.app.new_edge") })), true);
  assert.equal(gesture.untouchedNew(fresh({ actionUnselected: undefined, action: { type: "key_sequence", keys: "^c" } })), false, "选了动作");
  assert.equal(gesture.untouchedNew(fresh({ pattern: [{ type: "press", key: "mouse:right" }, { type: "press", key: "mouse:left" }] })), false, "加了步骤");
  assert.equal(gesture.untouchedNew(fresh({ name: "复制" })), false, "改了名字");
  assert.equal(gesture.untouchedNew(fresh({ draft: undefined, disabled: false })), false, "不是草稿");
});

test("加载配置时清掉没改过的新手势，其余保留", () => {
  const keep = fresh({ name: "留着" });
  const drop = fresh();
  const persisted = store.persistedConfig({ scopes: [{ id: "g", kind: "global", bindings: [keep, drop] }] });
  const loaded = store.loadedConfig(persisted);
  assert.deepEqual(loaded.scopes[0].bindings.map((b) => b.name), ["留着"]);
});

// ---------------------------------------------------------------- 图标裁剪

test("裁剪：初始铺满、拖动不留空、缩小到完整显示时居中、输出区域按比例换算", () => {
  const c0 = crop.initialCrop(400, 200);
  assert.deepEqual(c0, { scale: crop.CROP_VIEW / 200, x: (crop.CROP_VIEW - 480) / 2, y: 0 });
  assert.deepEqual(crop.moveCrop(c0, 400, 200, 500, 50), { ...c0, x: 0, y: 0 }, "拖到头就停，不露出空白");
  assert.deepEqual(crop.moveCrop(c0, 400, 200, -500, 0), { ...c0, x: crop.CROP_VIEW - 480 });
  const small = crop.zoomCrop(c0, 400, 200, 0.01, crop.CROP_VIEW / 2, crop.CROP_VIEW / 2);
  assert.equal(small.scale, crop.CROP_VIEW / 400, "最小到整张图放得下");
  assert.deepEqual([small.x, small.y], [0, (crop.CROP_VIEW - 120) / 2], "短边居中");
  assert.deepEqual(crop.outputRect(small, 400, 200), { x: 0, y: 32, w: 128, h: 64 });
  const big = crop.zoomCrop(crop.moveCrop(c0, 400, 200, 500, 0), 400, 200, 1000, 0, 0);
  assert.equal(big.scale, (crop.CROP_VIEW / 200) * 8, "最大放大 8 倍");
  assert.deepEqual([big.x, big.y], [0, 0], "以按住的点为中心缩放");
});

test("选图标：已有的自定义图标显示为当前；GIF 直接提示读不了，不换图标", async () => {
  const { IconPicker } = await server.ssrLoadModule("/src/components/Groups.tsx");
  const picked = [];
  const png = `${crop.ICON_DATA_PREFIX}AAAA`;
  const el = document.createElement("div");
  document.body.append(el);
  const root = createRoot(el);
  await act(async () => root.render(createElement(IconPicker, { value: png, members: [], onPick: (i) => picked.push(i), onClose() {} })));
  const current = el.querySelector(".icon-cell.on img");
  assert.equal(current?.getAttribute("src"), png, "自定义图标显示为当前");
  const fileInput = el.querySelector("input[type=file]");
  assert.ok(!fileInput.accept.includes("gif"));
  const gif = new dom.window.File(["GIF89a"], "a.gif", { type: "image/gif" });
  Object.defineProperty(fileInput, "files", { value: [gif], configurable: true });
  await act(async () => fileInput.dispatchEvent(new dom.window.Event("change", { bubbles: true })));
  await act(async () => new Promise((r) => setTimeout(r, 0)));
  assert.equal(el.querySelector("[role=alert]")?.textContent, t("ui.groups.icon_load_failed", { name: "a.gif" }));
  assert.deepEqual(picked, []);
  await act(async () => root.unmount());
  el.remove();
});

test("读上传的图片用设置窗口安全规则允许的地址（img-src），否则所有格式都读不出", async () => {
  const { loadImage } = await server.ssrLoadModule("/src/components/IconCropper.tsx");
  const { readFileSync } = await import("node:fs");
  const conf = JSON.parse(readFileSync(new URL("../../tauri.conf.json", import.meta.url), "utf8"));
  const imgSrc = conf.app.security.csp.split(";").map((s) => s.trim()).find((s) => s.startsWith("img-src")).split(/\s+/).slice(1);
  const OriginalImage = globalThis.Image;
  let src;
  globalThis.Image = class { set src(v) { src = v; this.naturalWidth = 10; this.naturalHeight = 20; setTimeout(() => this.onload()); } get src() { return src; } };
  globalThis.FileReader = dom.window.FileReader;
  const { createObjectURL, revokeObjectURL } = URL;
  Object.assign(URL, { createObjectURL: () => "blob:http://localhost/1", revokeObjectURL() {} });
  try {
    const jpg = new dom.window.File([new Uint8Array([0xff, 0xd8, 0xff])], "a.jpg", { type: "image/jpeg" });
    const r = await loadImage(jpg);
    assert.deepEqual([r.w, r.h], [10, 20]);
    const scheme = src.slice(0, src.indexOf(":") + 1);
    assert.ok(imgSrc.includes(scheme) || (imgSrc.includes("'self'") && src.startsWith("/")), `${scheme} 不在 img-src ${imgSrc.join(" ")} 里`);
  } finally {
    globalThis.Image = OriginalImage;
    Object.assign(URL, { createObjectURL, revokeObjectURL });
  }
});

// ---------------------------------------------------------------- 侧栏拖动与排序

const drag = await server.ssrLoadModule("/src/sidebarDrag.ts");
const sidebarTree = await server.ssrLoadModule("/src/sidebarTree.ts");
// 屏幕位置：Web 分组（标题 100–130，组内 chrome 130–160、firefox 160–190），Dev 分组 190–220（收起），
// 不在分组里的程序 notepad 220–250、zed 250–280
const rowBox = (key, top) => ({ key, top, bottom: top + 30 });
const folders = [
  { index: 2, top: 100, head: 130, bottom: 190, rows: [rowBox("chrome.exe", 130), rowBox("firefox.exe", 160)] },
  { index: 5, top: 190, head: 220, bottom: 220, rows: [] },
];
const tops = [rowBox("notepad.exe", 220), rowBox("zed.exe", 250)];
const tree = { top: 0, bottom: 400, left: 0, right: 200 };
const app = (key, group) => ({ kind: "app", key, exe: key, group });

test("拖程序：落在组内两行之间就插到那里，落在分组标题上就放到组末，落在分组外面就排进不分组的程序", () => {
  assert.deepEqual(drag.dropAt(app("notepad.exe", -1), 50, 135, folders, tops, tree), { kind: "place", group: 2, before: "chrome.exe" });
  assert.deepEqual(drag.dropAt(app("notepad.exe", -1), 50, 170, folders, tops, tree), { kind: "place", group: 2, before: "firefox.exe" });
  assert.deepEqual(drag.dropAt(app("notepad.exe", -1), 50, 110, folders, tops, tree), { kind: "place", group: 2, before: null }, "标题上：组末");
  assert.deepEqual(drag.dropAt(app("notepad.exe", -1), 50, 200, folders, tops, tree), { kind: "place", group: 5, before: null }, "收起的分组：组末");
  assert.deepEqual(drag.dropAt(app("chrome.exe", 2), 50, 300, folders, tops, tree), { kind: "place", group: -1, before: null }, "分组外面：移出");
  assert.deepEqual(drag.dropAt(app("chrome.exe", 2), 50, 225, folders, tops, tree), { kind: "place", group: -1, before: "notepad.exe" });
  assert.deepEqual(drag.dropAt(app("chrome.exe", 2), 50, 185, folders, tops, tree), { kind: "place", group: 2, before: null }, "组内往下排");
  assert.deepEqual(drag.dropAt(app("zed.exe", -1), 50, 225, folders, tops, tree), { kind: "place", group: -1, before: "notepad.exe" }, "分组外的程序之间排");
  assert.equal(drag.dropAt(app("chrome.exe", 2), 50, 140, folders, tops, tree), null, "原位不动");
  assert.equal(drag.dropAt(app("chrome.exe", 2), 50, 165, folders, tops, tree), null, "自己后面一个的上半：也没动");
  assert.equal(drag.dropAt(app("chrome.exe", 2), 250, 300, folders, tops, tree), null, "拖出列表取消");
});

test("拖分组：按分组标题的上下半决定插到哪，只在分组之间排", () => {
  const g = (index) => ({ kind: "group", index });
  assert.deepEqual(drag.dropAt(g(5), 50, 105, folders, tops, tree), { kind: "order", before: 2 });
  assert.deepEqual(drag.dropAt(g(2), 50, 300, folders, tops, tree), { kind: "order", before: null }, "最后一个分组下面：排到最后");
  assert.equal(drag.dropAt(g(2), 50, 20, folders, tops, tree), null, "排在自己前面等于没动");
  assert.equal(drag.dropAt(g(2), 50, 195, folders, tops, tree), null, "自己后面一个的上半：也没动");
  assert.equal(drag.dropAt(g(5), 50, 300, folders, tops, tree), null);
});

test("排序序号：拖动后给整个列表按新顺序编号，只改序号不改配置里的位置", () => {
  const c = { scopes: [
    { id: "all", kind: "global", bindings: [] },
    { id: "web", kind: "group", members: [{ exe: "chrome.exe" }, { exe: "firefox.exe" }, { exe: "^edge", regex: true }], bindings: [] },
    { id: "np", kind: "app", app: { exe: "notepad.exe" }, bindings: [] },
    { id: "zed", kind: "app", app: { exe: "C:\\Zed\\zed.exe" }, bindings: [] },
    { id: "dev", kind: "group", members: [], bindings: [] },
  ] };
  const inGroup = drag.setOrder(c, 1, ["re:^edge", "firefox.exe", "chrome.exe"]);
  assert.deepEqual(inGroup.scopes[1].members.map((m) => [m.exe, m.order]), [["chrome.exe", 2], ["firefox.exe", 1], ["^edge", 0]]);
  const top = drag.setOrder(c, -1, ["zed.exe", "notepad.exe"]);
  assert.deepEqual(top.scopes.map((s) => s.order), [undefined, undefined, 1, 0, undefined]);
  const groups = drag.setGroupOrder(c, [4, 1]);
  assert.deepEqual(groups.scopes.map((s) => s.id), c.scopes.map((s) => s.id), "配置里的位置不变");
  assert.deepEqual(groups.scopes.map((s) => s.order), [undefined, 1, undefined, undefined, 0]);
});

test("侧栏顺序：有序号的按序号，没有序号的排在后面按名称；分组没序号时按配置顺序", () => {
  const c = { scopes: [
    { id: "all", name: "", kind: "global", bindings: [] },
    { id: "g1", name: "G1", kind: "group", members: [{ exe: "b.exe" }, { exe: "a.exe", order: 1 }, { exe: "c.exe", order: 0 }], bindings: [] },
    { id: "g2", name: "G2", kind: "group", order: 0, members: [], bindings: [] },
    { id: "x", name: "X", kind: "app", app: { exe: "x.exe" }, bindings: [] },
    { id: "y", name: "Y", kind: "app", app: { exe: "y.exe" }, order: 0, bindings: [] },
    { id: "w", name: "W", kind: "app", app: { exe: "w.exe" }, bindings: [] },
  ] };
  const nodes = sidebarTree.sidebarTree(c, (s) => s.name, "en");
  assert.deepEqual(nodes.map((n) => c.scopes[n.index].id), ["all", "g2", "g1", "y", "w", "x"]);
  assert.deepEqual(nodes.find((n) => n.index === 1).children.map((ch) => ch.exe), ["c.exe", "a.exe", "b.exe"]);
});

async function pointer(type, target, x, y) {
  const ev = new dom.window.MouseEvent(type, { bubbles: true, cancelable: true, clientX: x, clientY: y, button: 0, buttons: type === "pointerup" ? 0 : 1 });
  await act(async () => target.dispatchEvent(ev));
}
const box = (r) => () => ({ top: r.top, bottom: r.bottom, left: 0, right: 200, width: 200, height: r.bottom - r.top, x: 0, y: r.top });
/** jsdom 不排版：按行在列表里的先后给每个条目填上 30 高的位置。 */
function layout(el) {
  el.querySelector(".nav-tree").getBoundingClientRect = box({ top: 0, bottom: 400 });
  let y = 0;
  for (const item of el.querySelectorAll(".nav-tree .nav-item")) {
    const r = { top: y, bottom: y + 30 };
    item.getBoundingClientRect = box(r);
    const row = item.closest(".nav-folder-row");
    if (row) row.getBoundingClientRect = box(r);
    y += 30;
  }
  for (const f of el.querySelectorAll(".nav-folder[data-group]")) {
    const items = [...f.querySelectorAll(".nav-item")].map((i) => i.getBoundingClientRect());
    f.getBoundingClientRect = box({ top: items[0].top, bottom: items.at(-1).bottom });
  }
}

test("侧栏里拖动：程序拖进分组的两行之间、拖出分组；分组拖到前面；不到 5 像素算点击；Esc 取消；搜索时不能拖", async () => {
  const v = await mountSidebar();
  await click(row(v.el, "Web"));
  v.calls.splice(0);
  layout(v.el);
  // 顺序：所有程序 0–30、桌面 30–60、Web 60–90、组内 Chrome 90–120、firefox 120–150、Dev 150–180、Notepad 180–210
  const y = (label) => row(v.el, label).getBoundingClientRect().top;
  assert.deepEqual([y("Web"), y("Chrome"), y("firefox"), y("Dev"), y("Notepad")], [60, 90, 120, 150, 180]);
  await pointer("pointerdown", row(v.el, "Notepad"), 50, 190);
  await pointer("pointermove", window, 50, 125);
  assert.ok(document.querySelector(".nav-drag-ghost"), "拖动时跟着鼠标显示");
  assert.ok(row(v.el, "firefox").classList.contains("drop-before"), "插入线在 firefox 前面");
  assert.ok(folder(v.el, "Web").classList.contains("drop-into"), "移进别的分组时分组高亮");
  await pointer("pointerup", window, 50, 125);
  await click(row(v.el, "Notepad"));
  assert.deepEqual(v.calls.splice(0), [["menu", { type: "place", exe: "notepad.exe", group: 2, keys: ["chrome.exe", "notepad.exe", "firefox.exe"] }]], "拖完松手不算点击");

  await pointer("pointerdown", row(v.el, "Notepad"), 50, 190);
  await pointer("pointermove", window, 52, 192);
  await pointer("pointerup", window, 52, 192);
  await click(row(v.el, "Notepad"));
  assert.deepEqual(v.calls.splice(0), [["view", { kind: "scope", index: 4 }]], "没拖开就是点击");

  await pointer("pointerdown", row(v.el, "Dev"), 50, 160);
  await pointer("pointermove", window, 50, 65);
  assert.ok(v.el.querySelector(".nav-drop-line"), "分组之间显示插入线");
  await pointer("pointerup", window, 50, 65);
  assert.deepEqual(v.calls.splice(0), [["menu", { type: "order", groups: [5, 2] }]]);

  await pointer("pointerdown", row(v.el, "Notepad"), 50, 190);
  await pointer("pointermove", window, 50, 100);
  await key(document.body, "Escape");
  assert.equal(document.querySelector(".nav-drag-ghost"), null);
  await pointer("pointerup", window, 50, 100);
  assert.deepEqual(v.calls.splice(0), [], "Esc 取消后松手什么都不做");

  // 搜索时列表只显示一部分，不能拖（编号会不完整）
  await click(v.el.querySelector(`[aria-label="${t("ui.sidebar.search")}"]`));
  await type(v.el.querySelector(".nav-search input"), "o");
  layout(v.el);
  await pointer("pointerdown", row(v.el, "Notepad"), 50, 190);
  await pointer("pointermove", window, 50, 100);
  assert.equal(document.querySelector(".nav-drag-ghost"), null, "搜索时不能拖");
  await pointer("pointerup", window, 50, 100);
  assert.deepEqual(v.calls.splice(0).filter(([k]) => k === "menu"), []);
  await v.close();
});

// ---------------------------------------------------------------- 手势列表改名

test("手势列表：右键“重命名”和 F2 在行里改名；输入框里按 Delete 不删手势；选中手势时 F2 不改侧栏的名字", async () => {
  const calls = [];
  const base = { ...gesture.newBinding(), disabled: false, draft: undefined, actionUnselected: undefined, action: { type: "key_sequence", keys: "^c" }, pattern: [{ type: "press", key: "mouse:right" }, { type: "trace", points: [0, 0, 0, 50] }] };
  const bindings = [{ ...base, uiId: "a", name: "复制" }, { ...base, uiId: "b", name: "粘贴" }];
  const props = { pauseOnFullscreen: true, scope: { id: "g", kind: "global", name: "g", bindings }, tab: "gesture", filter: "all", clash: new Map(), onSelect() {}, onOpen() {}, onTab() {}, onFilter() {}, onAdd() {}, onDuplicate() {}, onToggle() {}, onScopeChange() {}, onDeleteScope() {}, onMove() {}, onTransfer() {},
    onDelete: (i) => calls.push(["delete", i]), onRename: (i, name) => calls.push(["rename", i, name]) };
  const el = document.createElement("div");
  document.body.append(el);
  const root = createRoot(el);
  await act(async () => root.render(createElement(BindingList, { ...props, selected: null })));
  const rows = () => [...el.querySelectorAll(".rows .row")];
  await context(rows()[0]);
  await click([...document.querySelectorAll(".gesture-context-menu [role=menuitem]")].find((b) => b.textContent === t("ui.list.rename")));
  let input = el.querySelector(".row input.nav-rename");
  assert.equal(input?.value, "复制");
  await type(input, "复制文字");
  await key(input, "Enter");
  assert.deepEqual(calls.splice(0), [["rename", 0, "复制文字"]]);

  await act(async () => root.render(createElement(BindingList, { ...props, selected: 1 })));
  await key(document.body, "F2");
  input = el.querySelector(".row input.nav-rename");
  assert.equal(input?.value, "粘贴", "F2 改选中的手势");
  await key(input, "Delete");
  await key(input, "Escape");
  assert.deepEqual(calls.splice(0), [], "输入框里的 Delete 不删手势，Esc 不改名");
  await act(async () => root.unmount());
  el.remove();

  const v = await mountSidebar({ kind: "scope", index: 2 }, { gestureSelected: true });
  await key(document.body, "F2");
  assert.equal(v.el.querySelector(".nav-tree input.nav-rename"), null, "选中了手势时 F2 归手势列表");
  await v.close();
});
