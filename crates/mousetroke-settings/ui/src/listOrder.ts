// 手势列表的排序与手动调整顺序（#170）。纯函数，便于测试。
import type { Binding, Step } from "./types";
import type { UsageStats } from "./stats";

/** manual = 配置里的顺序（可拖拽调整）；其余只改变显示顺序。 */
export type ListSort = "manual" | "added" | "name" | "shape" | "usage";
export const LIST_SORTS: ListSort[] = ["manual", "added", "name", "shape", "usage"];

const BUTTON_RANK = ["right", "middle", "x1", "x2", "left"];
// 方向按顺时针编号，画法开头相同的排在一起
const DIRS: Record<string, string> = { "0,-1": "0", "1,-1": "1", "1,0": "2", "1,1": "3", "0,1": "4", "-1,1": "5", "-1,0": "6", "-1,-1": "7" };

function directions(points: number[]): string {
  let out = "";
  for (let i = 2; i + 1 < points.length; i += 2) {
    const d = DIRS[`${Math.sign(points[i] - points[i - 2])},${Math.sign(points[i + 1] - points[i - 1])}`];
    if (d) out += d;
  }
  return out;
}

/** 按画法排序用的键：先触发方式（鼠标键或边角），再依次是笔画方向、自绘形状、组合键。 */
export function shapeKey(pattern: Step[]): string {
  const [first, ...rest] = pattern;
  const head = first?.type === "edge" ? `e${first.edge}` : first?.type === "press" && first.key.startsWith("mouse:") ? `b${BUTTON_RANK.indexOf(first.key.slice(6))}` : "z";
  const parts = rest.map((s) => (s.type === "trace" ? `t${directions(s.points)}` : s.type === "shape" ? "s" : s.type === "press" ? `k${s.key}` : s.type === "wheel" ? "w" : s.type === "long_press" ? "l" : `e${s.edge}`));
  return [head, ...parts].join("|");
}

/** 使用统计里每个绑定的累计次数（全部日期）。 */
export function usageTotals(stats: UsageStats | null | undefined): Record<string, number> {
  const out: Record<string, number> = {};
  for (const day of Object.values(stats?.days ?? {})) {
    for (const [id, n] of Object.entries(day.bindings ?? {})) out[id] = (out[id] ?? 0) + n;
  }
  return out;
}

const bindingId = (b: Binding) => b.uiId ?? b.id ?? "";

/**
 * 按方式排序列表行（`i` 是在作用域里的位置，同值时按它保持原顺序）。
 * 最近添加：新的在前，没有添加时间的（内置、导入、旧配置）按原顺序排在最后。
 */
export function sortRows<T extends { b: Binding; i: number }>(
  rows: T[],
  sort: ListSort,
  opts: { name: (b: Binding) => string; lang: string; usage?: Record<string, number> },
): T[] {
  if (sort === "manual") return rows;
  const byIndex = (a: T, b: T) => a.i - b.i;
  const byName = (a: T, b: T) => opts.name(a.b).localeCompare(opts.name(b.b), opts.lang);
  const cmp: Record<Exclude<ListSort, "manual">, (a: T, b: T) => number> = {
    added: (a, b) => (b.b.added_at ?? -1) - (a.b.added_at ?? -1) || byIndex(a, b),
    name: (a, b) => byName(a, b) || byIndex(a, b),
    shape: (a, b) => {
      const ka = shapeKey(a.b.pattern);
      const kb = shapeKey(b.b.pattern);
      return (ka < kb ? -1 : ka > kb ? 1 : 0) || byName(a, b) || byIndex(a, b);
    },
    usage: (a, b) => (opts.usage?.[bindingId(b.b)] ?? 0) - (opts.usage?.[bindingId(a.b)] ?? 0) || byIndex(a, b),
  };
  return [...rows].sort(cmp[sort]);
}

/** 把 from 处的元素移到 to 处元素的前面（to = 长度时放到最后）；返回新数组与它的新位置。 */
export function moveItem<T>(list: T[], from: number, to: number): { list: T[]; index: number } {
  if (from < 0 || from >= list.length || to < 0 || to > list.length || to === from || to === from + 1) return { list, index: from };
  const next = [...list];
  const [item] = next.splice(from, 1);
  const index = to > from ? to - 1 : to;
  next.splice(index, 0, item);
  return { list: next, index };
}
