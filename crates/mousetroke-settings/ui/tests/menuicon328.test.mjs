import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, test } from "node:test";
import { createServer } from "vite";

// 弹出菜单项的图标与分隔线（#328）
const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const { defaultMenuItemLabel, dividerSlot, iconTip, isMenuActionUsable, menuIcon, menuSites, moveItem, moveMenuItem, removeItem } = await server.ssrLoadModule("/src/menuIcon.ts");

const text = (i) => ({ none: () => "none", builtin: () => i.name, app: () => `app:${i.id}|${text(i.or)}`, image: () => "image", site: () => `site:${i.host}:${i.letter}` })[i.kind]();

test("icons follow the cases shared with the engine", () => {
  const cases = JSON.parse(readFileSync(new URL("../../../mousetroke-core/tests/fixtures/menu-icons.json", import.meta.url), "utf8"));
  for (const [item, expected] of cases) assert.equal(text(menuIcon(item)), expected, JSON.stringify(item));
});

test("dividers stay in place when items move and are never lost or left at the top", () => {
  const list = (s) => s.split("").reduce((out, c) => (c === "-" ? { ...out, line: true } : { items: [...out.items, { label: c, ...(out.line ? { divider: true } : {}) }], line: false }), { items: [], line: false }).items;
  const show = (items) => items.map((i) => (i.divider ? "-" : "") + i.label).join("");
  assert.equal(show(moveItem(list("a-bc"), 1, -1)), "b-ac");
  assert.equal(show(removeItem(list("a-bc"), 1)), "a-c");
  assert.equal(show(removeItem(list("a-bc"), 0)), "bc");
  assert.equal(show(removeItem(list("ab-c"), 2)), "ab");
  assert.deepEqual([dividerSlot(list("abc")), dividerSlot(list("ab-c")), dividerSlot(list("a-b")), dividerSlot(list("a"))], [2, 1, -1, -1]);
});

test("dark site icons are told apart by their opaque part", async () => {
  const { isDark } = await server.ssrLoadModule("/src/siteIcons.ts");
  assert.equal(isDark([27, 31, 35, 255, 255, 255, 255, 0]), true);
  assert.equal(isDark([230, 0, 18, 255]), false);
});

test("only sites shown in menus are fetched, by host alone", () => {
  const url = (u) => ({ type: "open_url", url_template: u });
  const config = { scopes: [{ bindings: [
    { action: url("https://not-in-a-menu.com/") },
    { action: { type: "menu", columns: 1, items: [
      { label: "a", action: url("https://b.com/search?q=secret") },
      { label: "b", icon: "star", action: url("https://custom-icon.com/") },
      { label: "c", action: { type: "menu", columns: 1, items: [{ label: "d", action: url("https://a.com/x") }, { label: "e", action: url("https://b.com/") }] } },
    ] } },
  ] }] };
  assert.deepEqual(menuSites(config), ["a.com", "b.com"]);
});

test("menu item helpers cover auto-naming, usability, drag-reorder with dividers, and icon tips", () => {
  assert.equal(defaultMenuItemLabel({ type: "open_url", url_template: "https://www.github.com/org/repo" }), "github.com");
  assert.equal(defaultMenuItemLabel({ type: "launch_app", exe: "/Applications/Safari.app" }), "Safari");
  assert.equal(defaultMenuItemLabel({ type: "launch_app", exe: "C:\\Tools\\code.exe" }), "code");
  assert.equal(defaultMenuItemLabel({ type: "key_sequence", keys: "^c" }), "Ctrl+C");
  // Shell/Lua 自动命名只用本地化动作名，不泄漏脚本首行
  assert.doesNotMatch(defaultMenuItemLabel({ type: "shell", script: "echo SECRET_TOKEN\necho 2" }), /SECRET_TOKEN/);
  assert.equal(isMenuActionUsable({ type: "key_sequence", keys: "" }), false);
  assert.equal(isMenuActionUsable({ type: "key_sequence", keys: " " }), true);
  assert.equal(isMenuActionUsable({ type: "shell", script: "  " }), false);
  assert.equal(isMenuActionUsable({ type: "shell", script: "echo hi" }), true);
  const items = [{ label: "a" }, { label: "b", divider: true }, { label: "c" }];
  const reordered = moveMenuItem(items, 2, 0);
  assert.equal(reordered.map((i) => (i.divider ? "-" : "") + i.label).join(""), "c-ab");
  assert.equal(iconTip("copy", "zh-CN"), "复制");
  assert.equal(iconTip("copy", "en-US"), "Copy");
  assert.equal(iconTip("half", "zh-CN"), "半屏");
  assert.equal(iconTip("half", "en-US"), "Half");
});
