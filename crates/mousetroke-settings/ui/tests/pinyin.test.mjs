import assert from "node:assert/strict";
import { after, test } from "node:test";
import { createServer } from "vite";

// 搜索框的拼音匹配：用例与 mousetroke-core cheatsheet::rank 的测试一致，两边规则要保持相同。
const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const { initPinyin, matchRange, matchText } = await server.ssrLoadModule("/src/pinyin.ts");

/** 后端 pinyin_table 的一小段（真实读音）。 */
const table = { 关: ["guan"], 闭: ["bi"], 标: ["biao"], 签: ["qian"], 页: ["ye"], 重: ["zhong", "chong", "tong"], 新: ["xin"], 打: ["da"], 开: ["kai"] };

test("without the reading table only text matches", () => {
  initPinyin({});
  assert.ok(matchText("关闭标签页", "标签"));
  assert.ok(!matchText("关闭标签页", "gbbqy"));
});

test("names match by text and pinyin like the gesture list panel", () => {
  initPinyin(table);
  // 全拼、首字母、两者混用，以及打到一半的拼音
  for (const q of ["gbbqy", "guanbi", "GBB", "gua", "guanbbqy", "guan bi", "关闭"]) assert.ok(matchText("关闭标签页", q), q);
  // 子串：从中间某个字开始
  for (const q of ["biaoqian", "bqy", "标签"]) assert.ok(matchText("关闭标签页", q), q);
  for (const q of ["xyz", "gbx", "bg"]) assert.ok(!matchText("关闭标签页", q), q);
  // 多音字：任一读音命中即可
  assert.ok(matchText("重新打开", "cxdk"));
  assert.ok(matchText("重新打开", "zhongxin"));
  // 西文不区分大小写
  assert.ok(matchText("Close tab", "CLO"));
  assert.ok(matchText("Close tab", "tab"));
  assert.ok(matchText("Close tab", "close tab"));
  assert.ok(matchText("Close tab", ""));
  assert.ok(!matchText("", "a"));
});

test("the matched characters are reported for highlighting", () => {
  initPinyin(table);
  for (const [q, range] of [["标签", [2, 4]], ["biaoq", [2, 4]], ["guanbi", [0, 2]], ["bqy", [2, 5]], ["xyz", null]]) assert.deepEqual(matchRange("关闭标签页", q), range, q);
  assert.deepEqual(matchRange("Google Gemini", "gem"), [7, 10]);
});
