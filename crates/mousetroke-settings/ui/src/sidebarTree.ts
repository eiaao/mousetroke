// 侧栏“在哪里生效”的树（#170）：分组是文件夹，成员程序挂在分组下面。
// 纯函数，标题与排序语言由调用方传入，便于测试。
import type { Config, Scope } from "./types";
import { groupIndexOf, identityKey, isGroup } from "./groups";
import { appIdentity, appsHaveNames } from "./platform";
import { fileName } from "./gesture";
import { matchText } from "./pinyin";

/** 分组下的一行：有单独设置的程序（作用域），或只是分组成员（没有独立手势）。 */
export type NavChild =
  | { type: "scope"; index: number }
  | { type: "member"; exe: string; regex: boolean };

export type NavNode =
  | { type: "scope"; index: number }
  | { type: "group"; index: number; children: NavChild[] };

/** 成员没有作用域时的显示名（与新建程序作用域时的默认名一致）。 */
export function memberFallbackName(exe: string): string {
  return appsHaveNames() ? exe : fileName(exe).replace(/\.exe$/i, "");
}

/** 程序作用域在配置里的位置（按文件名或 bundle id 认同一程序）。 */
export function appScopeIndex(c: Pick<Config, "scopes">, exe: string): number {
  const key = identityKey(exe);
  return c.scopes.findIndex((s) => s.kind === "app" && !!s.app && !s.app.regex && identityKey(s.app.exe) === key);
}

/**
 * 顺序：所有程序 → 特殊区域 → 分组（配置顺序，与引擎取第一个命中的分组一致）→ 不在分组里的程序。
 * 一个程序同时在多个分组里时（手改的配置）只挂在第一个分组下，与引擎一致。
 */
export function sidebarTree(c: Pick<Config, "scopes">, title: (s: Scope) => string, lang: string, hidden: (exe: string) => boolean = () => false): NavNode[] {
  const cmp = (a: string, b: string) => a.localeCompare(b, lang);
  // 手动排过的（有序号）在前按序号，没排过的在后按名称（#193）
  const byOrder = (a?: number, b?: number) => (a ?? Infinity) - (b ?? Infinity) || 0;
  const rank = (s: Scope) => (s.kind === "global" ? 0 : s.kind === "special" ? 1 : 2);
  const top: NavNode[] = c.scopes
    .map((s, index) => ({ s, index }))
    .filter(({ s }) => s.kind === "global" || s.kind === "special")
    .sort((a, b) => rank(a.s) - rank(b.s) || cmp(title(a.s), title(b.s)))
    .map(({ index }) => ({ type: "scope", index }));

  const placed = new Set<number>();
  const groups = c.scopes.map((g, gi) => ({ g, gi })).filter(({ g }) => isGroup(g));
  groups.sort((a, b) => byOrder(a.g.order, b.g.order) || a.gi - b.gi);
  groups.forEach(({ g, gi }) => {
    const seen = new Set<string>();
    const children: { child: NavChild; name: string; order?: number }[] = [];
    for (const m of g.members ?? []) {
      if (m.regex) {
        children.push({ child: { type: "member", exe: m.exe, regex: true }, name: m.exe, order: m.order });
        continue;
      }
      const key = identityKey(m.exe);
      if (seen.has(key) || groupIndexOf(c, m.exe) !== gi) continue;
      seen.add(key);
      const ai = appScopeIndex(c, m.exe);
      if (ai >= 0) {
        placed.add(ai);
        children.push({ child: { type: "scope", index: ai }, name: title(c.scopes[ai]), order: m.order });
      } else if (!hidden(m.exe)) children.push({ child: { type: "member", exe: appIdentity(m.exe), regex: false }, name: memberFallbackName(m.exe), order: m.order });
    }
    children.sort((a, b) => byOrder(a.order, b.order) || cmp(a.name, b.name));
    top.push({ type: "group", index: gi, children: children.map((x) => x.child) });
  });

  c.scopes
    .map((s, index) => ({ s, index }))
    .filter(({ s, index }) => s.kind === "app" && !placed.has(index))
    .sort((a, b) => byOrder(a.s.order, b.s.order) || cmp(title(a.s), title(b.s)))
    .forEach(({ index }) => top.push({ type: "scope", index }));
  return top;
}

/** 当前选中项所在的分组（用于自动展开）：分组下的程序作用域或成员。 */
export function groupOfSelection(c: Pick<Config, "scopes">, sel: { index?: number; exe?: string }): number {
  if (sel.exe) return groupIndexOf(c, sel.exe);
  const s = sel.index != null ? c.scopes[sel.index] : undefined;
  return s?.kind === "app" && s.app && !s.app.regex ? groupIndexOf(c, s.app.exe) : -1;
}

/** 搜索时保留命中成员的父分组；命中组名则显示整组。 */
export function filterTree(nodes: NavNode[], scopes: Scope[], title: (s: Scope) => string, query: string, appName: (exe: string) => string | undefined): NavNode[] {
  const q = query.trim().toLowerCase();
  if (!q) return nodes;
  const matches = (...labels: (string | undefined)[]) => labels.some((s) => !!s && matchText(s, q));
  const matchScope = (i: number) => matches(title(scopes[i]), scopes[i].app?.exe);
  return nodes.flatMap((node): NavNode[] => {
    if (matchScope(node.index)) return [node];
    if (node.type === "scope") return [];
    const children = node.children.filter((c) => c.type === "scope" ? matchScope(c.index) : matches(c.exe, appName(c.exe)));
    return children.length ? [{ ...node, children }] : [];
  });
}
