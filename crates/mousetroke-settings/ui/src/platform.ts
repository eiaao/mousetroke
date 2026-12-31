import type { Action } from "./types";
import { isAdvancedAction } from "./types";

export type Platform = "windows" | "macos" | "linux";
// 只接受 init_state 的平台字段；Windows 作为旧版冒烟桥的兼容默认值。
let platform: Platform = "windows";
export function initPlatform(value: Platform) { platform = value; }
export function isMac() { return platform === "macos"; }
export function currentPlatform(): Platform { return platform; }

/** 不是每个平台都有的功能。组件只问 `has(...)`，不自己判断平台。 */
export type Feature =
  | "edges" | "keyboard_steps" | "ignore_keys" | "pause_hotkey" // 触发：屏幕边角、键盘参与的手势、快捷键
  | "tray_switch" | "self_update" | "webdav" | "labs" | "strokesplus" // 应用：托盘开关、自动下载并安装更新、同步、实验功能、导入
  | "fun" | "menu" | "lua" | "elevate" | "text_method" | "brightness"; // 动作
const MISSING: Record<Platform, readonly Feature[]> = {
  windows: [],
  macos: ["elevate", "strokesplus"],
  linux: [
    "edges", "keyboard_steps", "ignore_keys", "pause_hotkey", "tray_switch", "self_update", "labs", "strokesplus",
    "fun", "menu", "lua", "elevate", "text_method", "brightness",
  ],
};
/** 程序用标识登记（mac 的 bundle id、Linux 的 .desktop 名称），显示名要另取；Windows 直接用文件名。 */
export function appsHaveNames() { return platform !== "windows"; }
/** 输入框里的示例，各语言相同。 */
export function example(kind: "app" | "shell"): string {
  const linux = { app: "org.kde.konsole", shell: "notify-send \"%MS_SELECTED_TEXT%\"" };
  return (platform === "linux" ? linux : { app: "C:\\Program Files\\…\\app.exe", shell: "taskkill /F /PID %MS_PID%" })[kind];
}
export function has(feature: Feature): boolean { return !MISSING[platform].includes(feature); }
export function primaryModifier(e: { ctrlKey: boolean; metaKey: boolean }) { return isMac() ? e.metaKey : e.ctrlKey; }
export function appIdentity(value: string) {
  if (isMac()) return value;
  const name = value.split(/[\\/]/).pop() ?? value;
  // 标识本身可以这样结尾（org.telegram.desktop），只有文件路径才去后缀
  return platform === "linux" && value.includes("/") ? name.replace(/\.desktop$/, "") : name;
}

/** 保留导入的原值并明确提示，用户点击修复后才移除不支持的选项。
 *  规则以 mousetroke_core::caps 为准，两端共用 mac-caps.json、linux-caps.json 用例校验。 */
export function unsupportedAction(a: Action): boolean {
  if (!isAdvancedAction(a)) return false;
  if (platform === "windows") return false;
  switch (a.type) {
    case "window_op": return (isMac() && a.op === "toggle_topmost") || !!a.allow_child;
    case "launch_app": return !!(a.elevate || a.if_running === "send_keys" || a.win_class || a.win_title || a.regex);
    case "key_sequence": return !!(a.mode && a.mode !== "down_up") || (platform === "linux" && /\{(?:MOUSE_|[HV]?WHEEL)/i.test(a.keys));
    case "menu": return !has("menu") || a.columns > 1;
    case "lua": return !has("lua");
    default: return false;
  }
}
export function supportedAction(a: Action): Action {
  if (!isAdvancedAction(a)) return a;
  switch (a.type) {
    case "window_op": return { ...a, op: isMac() && a.op === "toggle_topmost" ? "minimize" : a.op, allow_child: false };
    case "launch_app": return { ...a, elevate: false, if_running: a.if_running === "send_keys" ? "activate" : a.if_running, win_class: null, win_title: null, regex: false };
    case "key_sequence": return { ...a, mode: "down_up", keys: platform === "linux" ? a.keys.replace(/\{(?:MOUSE_|[HV]?WHEEL)[^}]*\}/gi, "") : a.keys };
    case "menu": return { ...a, columns: 1 };
    default: return a;
  }
}
