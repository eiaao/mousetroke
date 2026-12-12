// 程序分组（#148）的纯函数：成员归属、增删、移动。
// 界面判断“是不是同一个程序”一律用 identityKey（Windows 取文件名、Mac 用 bundle id，均小写），
// 与引擎按文件名匹配的结果一致：规则写了完整路径也能认出是同一个程序。
import type { Config, GroupTemplate, Scope } from "./types";
import { appIdentity } from "./platform";

export function identityKey(exe: string): string {
  return appIdentity(exe).toLowerCase();
}

export const isGroup = (s: Scope) => s.kind === "group";

/** 成员里有这个程序的分组（按配置顺序，与引擎一致）。 */
export function groupIndexOf(c: Pick<Config, "scopes">, exe: string): number {
  const key = identityKey(exe);
  return c.scopes.findIndex((s) => isGroup(s) && (s.members ?? []).some((m) => identityKey(m.exe) === key));
}

/** 同一程序同时在多个分组里（手改或导入的配置）：返回其他分组的位置。 */
export function otherGroupsOf(c: Config, exe: string, except: number): number[] {
  const key = identityKey(exe);
  return c.scopes.flatMap((s, i) => (i !== except && isGroup(s) && (s.members ?? []).some((m) => identityKey(m.exe) === key) ? [i] : []));
}

/** 把程序加入分组：先从其他分组移出（一个程序只属于一个分组），已在本组的跳过。 */
export function addMembers(c: Config, group: number, exes: string[]): Config {
  const keys = new Set(exes.map(identityKey));
  return {
    ...c,
    scopes: c.scopes.map((s, i) => {
      if (!isGroup(s)) return s;
      const members = (s.members ?? []).filter((m) => i === group || !keys.has(identityKey(m.exe)));
      if (i === group) {
        const have = new Set(members.map((m) => identityKey(m.exe)));
        for (const exe of exes) {
          const key = identityKey(exe);
          if (!have.has(key)) {
            have.add(key);
            members.push({ exe: appIdentity(exe), regex: false });
          }
        }
      }
      return members.length === (s.members ?? []).length && i !== group ? s : { ...s, members };
    }),
  };
}

export function removeMembers(c: Config, group: number, exes: string[]): Config {
  const keys = new Set(exes.map(identityKey));
  return { ...c, scopes: c.scopes.map((s, i) => (i === group ? { ...s, members: (s.members ?? []).filter((m) => !keys.has(identityKey(m.exe))) } : s)) };
}

/** 程序页的“所属分组”：移到 group（-1 = 不属于任何分组）。 */
export function setAppGroup(c: Config, exe: string, group: number): Config {
  const key = identityKey(exe);
  const cleared = { ...c, scopes: c.scopes.map((s) => (isGroup(s) && (s.members ?? []).some((m) => identityKey(m.exe) === key) ? { ...s, members: (s.members ?? []).filter((m) => identityKey(m.exe) !== key) } : s)) };
  return group < 0 ? cleared : addMembers(cleared, group, [exe]);
}

/** 新分组的作用域（成员稍后用 addMembers 加入，以便从其他分组移过来）。 */
export function newGroupScope(id: string, name: string, icon: string, nameKey?: string): Scope {
  return { id, name, ...(nameKey ? { name_key: nameKey } : {}), kind: "group", icon, members: [], bindings: [] };
}

/**
 * 新建分组弹窗里展示的推荐模板：本机一个成员都没找到的不展示；
 * 已有同名分组的排到最后（仍可再建一个）。其余保持内置顺序。
 */
export function shownTemplates(templates: GroupTemplate[], c: Pick<Config, "scopes">): { template: GroupTemplate; found: number; added: boolean }[] {
  const existing = new Set(c.scopes.filter(isGroup).map((s) => s.name_key).filter(Boolean));
  const shown = templates
    .map((template) => ({ template, found: template.members.filter((m) => m.installed).length, added: existing.has(template.name_key) }))
    .filter((t) => t.found > 0);
  return [...shown.filter((t) => !t.added), ...shown.filter((t) => t.added)];
}
