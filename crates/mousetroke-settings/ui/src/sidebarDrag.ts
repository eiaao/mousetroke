// 侧栏拖动（#193）：程序拖进、拖出分组并排序，分组之间排序。纯函数，便于测试。
// 排序只写序号（Scope.order、分组成员的 order），不改配置里的先后，不影响哪个手势生效。
import type { AppMatch, Config, Scope } from "./types";
import { groupIndexOf, identityKey } from "./groups";

/** 侧栏里一个程序条目的标识：正则成员按规则，其余按程序身份。 */
export function memberKey(m: AppMatch): string {
  return m.regex ? `re:${m.exe}` : identityKey(m.exe);
}

/** 拖的是程序（`group` = 现在所在的分组，-1 = 不在分组里），还是分组。 */
export type DragSource = { kind: "app"; key: string; exe: string; group: number } | { kind: "group"; index: number };
/** 放下的结果：程序放进某个列表（分组，-1 = 不在分组里的程序）的 `before` 前面（null = 末尾），或把分组排到 `before` 前面。 */
export type Drop = { kind: "place"; group: number; before: string | null } | { kind: "order"; before: number | null };
export type RowBox = { key: string; top: number; bottom: number };
/** 分组在屏幕上的位置：整块从 top 到 bottom，标题行到 head 为止；rows = 展开时组内的程序。 */
export type FolderBox = { index: number; top: number; head: number; bottom: number; rows: RowBox[] };
export type Box = { top: number; bottom: number; left: number; right: number };

/** 落在哪一行前面：按行的上下半，跳过拖着的那一行。 */
function beforeRow(rows: RowBox[], y: number, skip: string): string | null {
  return rows.find((r) => r.key !== skip && y < (r.top + r.bottom) / 2)?.key ?? null;
}

/** 放下后顺序没变（原地、或自己后面一个的上半）时返回 true。 */
function unchanged(rows: RowBox[], key: string, before: string | null): boolean {
  const i = rows.findIndex((r) => r.key === key);
  if (i < 0) return false;
  const next = rows.slice(i + 1)[0]?.key ?? null;
  return before === next;
}

export function dropAt(source: DragSource, x: number, y: number, folders: FolderBox[], tops: RowBox[], tree: Box): Drop | null {
  if (x < tree.left || x >= tree.right || y < tree.top || y >= tree.bottom) return null;
  if (source.kind === "app") {
    const f = folders.find((b) => y >= b.top && y < b.bottom);
    const group = f ? f.index : -1;
    const rows = f ? f.rows : tops;
    // 落在分组标题上：放到组末
    const before = f && y < f.head ? null : beforeRow(rows, y, source.key);
    if (group === source.group && unchanged(rows, source.key, before)) return null;
    return { kind: "place", group, before };
  }
  // 分组只在分组之间排：按标题行的上下半决定插在哪个分组前面
  const at = folders.findIndex((f) => y < (f.top + f.head) / 2);
  const before = at < 0 ? null : folders[at].index;
  const self = folders.findIndex((f) => f.index === source.index);
  const next = self + 1 < folders.length ? folders[self + 1].index : null;
  return before === source.index || before === next ? null : { kind: "order", before };
}

/** 新顺序：从 `list` 里拿掉 `key`，插到 `before` 前面（null = 末尾）。 */
export function reordered<T>(list: T[], item: T, before: T | null): T[] {
  const rest = list.filter((x) => x !== item);
  const at = before == null ? rest.length : rest.indexOf(before);
  rest.splice(at < 0 ? rest.length : at, 0, item);
  return rest;
}

/** 给一个列表按 `keys` 的先后编序号：分组 `group` 的组内程序，或（-1）不在分组里的程序。 */
export function setOrder(c: Config, group: number, keys: string[]): Config {
  const pos = (key: string) => keys.indexOf(key);
  if (group >= 0) {
    return { ...c, scopes: c.scopes.map((s, i) => (i === group ? { ...s, members: (s.members ?? []).map((m) => (pos(memberKey(m)) < 0 ? m : { ...m, order: pos(memberKey(m)) })) } : s)) };
  }
  return {
    ...c,
    scopes: c.scopes.map((s) => {
      if (s.kind !== "app" || !s.app || (!s.app.regex && groupIndexOf(c, s.app.exe) >= 0)) return s;
      const p = pos(memberKey(s.app));
      return p < 0 ? s : { ...s, order: p };
    }),
  };
}

/** 分组按 `groups`（作用域位置）的先后编序号。 */
export function setGroupOrder(c: Config, groups: number[]): Config {
  return { ...c, scopes: c.scopes.map((s: Scope, i) => (groups.includes(i) ? { ...s, order: groups.indexOf(i) } : s)) };
}
