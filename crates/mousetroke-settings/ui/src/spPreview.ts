import type { Config, Scope, SpBindingItem, SpNote, SpPlan, SpTarget } from "./types";
import { displayName } from "./i18n";
import { describePattern, fileName } from "./gesture";
import { deepEqual } from "./library";

export type ImportMode = "merge" | "replace";

function matches(rule: string, exe: string) {
  return rule.toLowerCase() === (/[\\/]/.test(rule) ? exe : fileName(exe)).toLowerCase();
}

// 与 core 的 find_or_add_scope 一致。多条规则可以落在同一个程序或分组。
function destination(s: Scope, target: SpTarget) {
  switch (target.type) {
    case "global": return s.kind === "global";
    case "desktop": return s.kind === "special" && s.special === "desktop";
    case "app": return s.kind === "app" && s.app && matches(s.app.exe, target.exe);
    case "group": return s.kind === "group" && s.members?.length === target.members.length &&
      target.members.every((exe) => s.members?.some((m) => matches(m.exe, exe)));
  }
}

export const itemTitle = (b: SpBindingItem) => b.name || describePattern(b.binding?.pattern ?? []);

/** 按实际写入顺序检查；未勾选、停用和需确认项都不占用画法。 */
export function conflictsFor(config: Config, plan: SpPlan, mode: ImportMode, selected: Set<string>) {
  const conflicts = new Map<string, string>();
  const scopes = (mode === "merge" ? config.scopes : []).map((s) => ({
    ...s, bindings: s.bindings.filter((b) => !b.disabled),
  }));
  for (const { target, bindings } of plan.scopes) {
    if (!target) continue;
    let scope = scopes.find((s) => destination(s, target));
    for (const b of bindings) {
      if (!b.binding || b.status !== "ready") continue;
      const hit = scope?.bindings.find((other) => deepEqual(other.pattern, b.binding!.pattern));
      if (hit) {
        conflicts.set(b.id, displayName(hit.name, hit.name_key) || describePattern(hit.pattern));
      } else if (selected.has(b.id)) {
        if (!scope) {
          const kind = target.type === "desktop" ? "special" : target.type;
          scope = { kind, id: "", name: "", bindings: [] };
          if (target.type === "desktop") scope.special = "desktop";
          if (target.type === "app") scope.app = { exe: target.exe };
          if (target.type === "group") {
            for (const group of scopes) {
              if (group.kind === "group") group.members = group.members?.filter((m) => !target.members.some((exe) => matches(m.exe, exe)));
            }
            scope.members = target.members.map((exe) => ({ exe }));
          }
          scopes.push(scope);
        }
        scope.bindings.push(b.binding);
      }
    }
  }
  return conflicts;
}

export function initialSelection(config: Config, plan: SpPlan, mode: ImportMode) {
  const picked = new Set(plan.default_selected);
  const conflicts = conflictsFor(config, plan, mode, picked);
  for (const id of conflicts.keys()) picked.delete(id);
  return picked;
}

interface Skipped { name: string; where: string; source?: string; note: SpNote }

/** 摘要数字和展开的内容使用同一份数据，包含无法转换的禁用规则。 */
export function skippedGroups(plan: SpPlan, disabledLabel: string) {
  const groups = new Map<string, Skipped[]>();
  const add = (row: Skipped) => {
    const key = row.note.key;
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key)!.push(row);
  };
  for (const s of plan.scopes) {
    for (const b of s.bindings) {
      if (b.status === "unsupported") add({ name: b.name, where: s.name, source: b.source, note: b.notes?.[0] ?? { key: "sp.reason.rule" } });
    }
  }
  for (const a of plan.disabled_apps) {
    if (a.status === "unsupported") add({ name: a.name, where: disabledLabel, source: a.rule, note: a.notes?.[0] ?? { key: "sp.reason.rule" } });
  }
  for (const u of plan.unsupported) add({ ...u, where: "" });
  return [...groups.values()];
}
