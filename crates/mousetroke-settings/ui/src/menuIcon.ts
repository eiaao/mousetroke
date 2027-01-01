import icons from "../../../mousetroke-core/assets/icons.json";
import type { Action, Config, MenuItem } from "./types";
import { isAdvancedAction, isPresetAction } from "./types";
import { ICON_DATA_PREFIX } from "./iconCrop";

// 弹出菜单项的图标（#328）：与引擎的 mousetroke-core menu_icon.rs 同一规则、同一份数据，
// 两边共用 tests/fixtures/menu-icons.json 的用例。

export type MenuIcon =
  | { kind: "none" }
  | { kind: "builtin"; name: string }
  | { kind: "app"; id: string; or: MenuIcon }
  | { kind: "image"; src: string }
  | { kind: "site"; host: string; letter: string };

const builtin = (name: string): MenuIcon => ({ kind: "builtin", name });
const rule = (rules: Record<string, string>, key: string): string | undefined => (Object.hasOwn(rules, key) ? rules[key] : undefined);

export function menuIcon(item: MenuItem): MenuIcon {
  const { icon } = item;
  if (icon === "none") return { kind: "none" };
  if (icon?.startsWith(ICON_DATA_PREFIX)) return { kind: "image", src: icon };
  if (icon?.startsWith("app:")) return { kind: "app", id: icon.slice(4), or: autoIcon(item) };
  return icon && Object.hasOwn(icons.paths, icon) ? builtin(icon) : autoIcon(item);
}

export function autoIcon({ label, action }: MenuItem): MenuIcon {
  const { actions, keys, values, presets } = icons.auto;
  const site = (url: string): MenuIcon => {
    const host = siteHost(url);
    return host ? { kind: "site", host, letter: (Array.from(label.trim())[0] ?? host[0]).toUpperCase() } : builtin("globe");
  };
  const app = (id: string): MenuIcon => (id.trim() ? { kind: "app", id: id.trim(), or: builtin("window") } : builtin("window"));
  if (isPresetAction(action)) {
    const param = (name: string) => String(action.params?.[name] ?? "");
    if (action.id === "open.website") return site(param("url"));
    if (action.id === "open.app") return app(param("app"));
    return builtin(rule(presets, action.id) ?? rule(presets, action.id.split(".")[0]) ?? actions.preset);
  }
  if (!isAdvancedAction(action)) return builtin(actions.preset);
  const a = action;
  switch (a.type) {
    case "open_url": return site(a.url_template);
    case "launch_app": return app(a.exe);
    case "key_sequence": return builtin(rule(keys, a.keys.trim().toLowerCase()) ?? actions.key_sequence);
    case "window_op": return builtin(rule(values, a.op) ?? actions.window_op);
    case "system_key": return builtin(rule(values, a.key.toLowerCase()) ?? actions.system_key);
    default: return builtin(rule(actions, a.type) ?? actions.preset);
  }
}

/** 网址里可以去取图标的域名；域名含变量、带端口或不是普通域名时为 null。路径和参数在这里就丢掉了。 */
export function siteHost(url: string): string | null {
  const parts = url.trim().split("://");
  if (parts.length > 1 && !/^https?$/i.test(parts[0])) return null;
  const host = (parts.length > 1 ? parts.slice(1).join("://") : parts[0]).split(/[/?#\\]/)[0].split("@").pop()!.replace(/\.+$/, "").toLowerCase();
  return host.length <= 253 && /^(?:[a-z0-9][a-z0-9-]*\.)+[a-z][a-z0-9-]*$/.test(host) ? host : null;
}

/** 首字色块的底色，同一网站总是同一种。 */
export function tileColor(host: string): string {
  return icons.tiles[Array.from(host).reduce((sum, c) => sum + c.charCodeAt(0), 0) % icons.tiles.length];
}

/** 全部弹出菜单里要用网站图标的域名，不重复。 */
export function menuSites(config: Config): string[] {
  const hosts = new Set<string>();
  const visit = (action: Action) => {
    if (!isAdvancedAction(action) || action.type !== "menu") return;
    for (const item of action.items) {
      const icon = menuIcon(item);
      if (icon.kind === "site") hosts.add(icon.host);
      visit(item.action);
    }
  };
  config.scopes.forEach((s) => s.bindings.forEach((b) => visit(b.action)));
  return [...hosts].sort();
}

/** 把第 i 项移到 i + d；分隔线留在原来的位置。 */
export function moveItem(items: MenuItem[], i: number, d: number): MenuItem[] {
  const moved = [...items];
  [moved[i], moved[i + d]] = [moved[i + d], moved[i]];
  return withDividers(moved, items.map((it) => !!it.divider));
}

/** 删除第 i 项；它上方的分隔线留给下一项。 */
export function removeItem(items: MenuItem[], i: number): MenuItem[] {
  const dividers = items.map((it) => !!it.divider);
  if (i + 1 < items.length) dividers[i + 1] ||= dividers[i];
  return withDividers(items.filter((_, j) => j !== i), dividers.filter((_, j) => j !== i));
}

/** 新分隔线放在最后一项上方；那里已有时放到再上面的空位。没有空位时为 -1。 */
export function dividerSlot(items: MenuItem[]): number {
  for (let i = items.length - 1; i > 0; i--) if (!items[i].divider) return i;
  return -1;
}

/** 按位置重设分隔线，第一项上方不放；没变的项保持原对象。 */
export function withDividers(items: MenuItem[], dividers: boolean[]): MenuItem[] {
  return items.map((it, i) => {
    const divider = i > 0 && dividers[i];
    if (!!it.divider === divider) return it;
    const { divider: _, ...rest } = it;
    return divider ? { ...rest, divider } : rest;
  });
}
