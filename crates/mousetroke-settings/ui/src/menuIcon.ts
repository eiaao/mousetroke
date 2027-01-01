import icons from "../../../mousetroke-core/assets/icons.json";
import type { Action, Config, MenuItem } from "./types";
import { isAdvancedAction, isPresetAction } from "./types";
import { ICON_DATA_PREFIX } from "./iconCrop";
import { missingRequiredParams, presetDefinition, presetName, presetParamValues, presetPlatformStatus } from "./actions";
import { actionName, actionSummary, keyseqToCaps, pathLeaf, urlHost } from "./gesture";
import { t, type Lang } from "./i18n";
import { moveItem as moveListItem } from "./listOrder";
import { unsupportedAction } from "./platform";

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

/** 拖拽调整顺序：把 from 处的菜单项移到 to 处的前面（to = 数量时放到最后）；分隔线留在原位。 */
export function moveMenuItem(items: MenuItem[], from: number, to: number): MenuItem[] {
  const { list } = moveListItem(items, from, to);
  return list === items ? items : withDividers(list, items.map((it) => !!it.divider));
}

/** 与引擎 menu_icon::usable 一致：未配置完整或本平台不支持的动作在弹出菜单中会变灰不可点。 */
export function isMenuActionUsable(action: Action): boolean {
  if (isPresetAction(action)) {
    const preset = presetDefinition(action);
    if (!preset || presetPlatformStatus(preset) !== "implemented") return false;
    return missingRequiredParams(preset, presetParamValues(preset, action)).length === 0;
  }
  if (!isAdvancedAction(action) || unsupportedAction(action)) return false;
  switch (action.type) {
    case "key_sequence": return action.keys.length > 0;
    case "shell": return action.script.trim().length > 0;
    case "lua": return action.code.trim().length > 0;
    case "open_url": return action.url_template.trim().length > 0;
    case "launch_app": return action.exe.trim().length > 0;
    case "menu": return action.items.length > 0;
    case "window_op":
    case "system_key":
      return true;
  }
}

function appLabel(raw: string): string {
  const leaf = pathLeaf(raw).replace(/\.(exe|app)$/i, "");
  if (!raw.includes("/") && !raw.includes("\\") && /^[a-z0-9-]+\.[a-z0-9.-]+$/i.test(leaf)) {
    return leaf.split(".").pop() || leaf;
  }
  return leaf;
}

/** 选完动作后自动填充的菜单项名称：优先用域名、程序名、文件夹/文件名、快捷键或动作名。 */
export function defaultMenuItemLabel(action: Action, fallbackIndex?: number): string {
  if (isPresetAction(action)) {
    const preset = presetDefinition(action);
    if (preset) {
      const param = (name: string) => String(action.params?.[name] ?? "").trim();
      if (preset.id === "open.website" && param("url")) return urlHost(param("url"));
      if (preset.id === "open.app" && param("app")) return appLabel(param("app"));
      if ((preset.id === "open.folder" || preset.id === "open.file") && param("path")) return pathLeaf(param("path"));
      return presetName(preset);
    }
  }
  if (isAdvancedAction(action)) {
    switch (action.type) {
      case "key_sequence": {
        const keys = action.keys.trim();
        return keys ? keyseqToCaps(keys).map((g) => g.join("+")).join(" ") : actionName("key_sequence");
      }
      case "open_url":
        return action.url_template.trim() ? urlHost(action.url_template) : actionName("open_url");
      case "launch_app":
        return action.exe.trim() ? appLabel(action.exe) : actionName("launch_app");
      case "shell":
      case "lua":
        return actionName(action.type);
      default:
        return actionSummary(action) || actionName(action.type);
    }
  }
  return fallbackIndex ? t("ui.action.menu_item", { n: fallbackIndex }) : "";
}

/** 内置图标的悬停提示：中文取中文关键词首词，其余语言取英文关键词首词并首字母大写。 */
export function iconTip(name: string, lang: Lang): string {
  const kw = (icons.keywords as Record<string, string>)[name];
  if (!kw) return name;
  const tokens = kw.trim().split(/\s+/);
  if (lang === "zh-CN" || lang === "zh-TW") return tokens[0] || name;
  const ascii = tokens.find((w) => /^[a-z0-9-]+$/i.test(w)) ?? name;
  return ascii.charAt(0).toUpperCase() + ascii.slice(1);
}
