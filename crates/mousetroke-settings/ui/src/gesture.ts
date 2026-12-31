import { currentPlatform, has, isMac } from "./platform";
import type { Action, AdvancedAction, Binding, Config, KeyTag, MouseButton, Step } from "./types";
import { isAdvancedAction } from "./types";
import { presetDefinition, presetName, presetSummary } from "./actions";
import { currentLang, t } from "./i18n";
import type { MsgKey } from "./i18n";

/** 键盘事件中录制需要的字段（DOM 与 React 事件通用）。 */
export type KeyLike = Pick<KeyboardEvent, "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey"> & { key?: string };

// ---------------------------------------------------------------- 边角

/** 与 mousetroke-core::edge 一致的位标志编码。 */
export const EDGE = { top: 1, right: 2, bottom: 4, left: 8, rightTop: 3, rightBottom: 6, leftTop: 9, leftBottom: 12 } as const;

/** 边/角名（词条键就是位标志数字，与 mousetroke-core::edge 一致）。 */
export function edgeName(edge: number): string {
  return t(`edge.${edge}` as MsgKey);
}

// ---------------------------------------------------------------- 键

/** 鼠标键名（按需取词条：模块加载时就求值的常量表不会随语言切换更新）。 */
export function buttonName(b: MouseButton): string {
  return t(`button.${b}` as MsgKey);
}

/** 动词短语单独翻译，避免把独立按钮名直接塞进需要变格或冠词的句子。 */
export function buttonPhrase(b: MouseButton, action: "hold" | "click"): string {
  return t(`ui.pattern.${action}_btn.${b}`);
}

/** VK → 显示名。通用符号（F5、←…）不进词条；描述性的（空格、小键盘）和各语言写法不同的（Ctrl 在德语是 Strg）要进。 */
export function vkName(vk: number): string {
  if (isMac()) {
    if ([0x5b, 0x5c].includes(vk)) return t("mac.key.command");
    if ([0x10, 0xa0, 0xa1].includes(vk)) return t("mac.key.shift");
    if ([0x11, 0xa2, 0xa3].includes(vk)) return t("mac.key.control");
    if ([0x12, 0xa4, 0xa5].includes(vk)) return t("mac.key.option");
    const macNamed: Partial<Record<number, string>> = { 0x08: "⌫", 0x0d: "↩", 0x1b: "⎋", 0x25: "←", 0x26: "↑", 0x27: "→", 0x28: "↓", 0x2e: "⌦", 0x09: "⇥" };
    if (macNamed[vk]) return macNamed[vk]!;
  }
  // 不分左右的修饰键（导入的配置、修饰键勾选写入的）
  const named: Partial<Record<number, MsgKey>> = {
    0x10: "key.shift", 0x11: "key.ctrl", 0x12: "key.alt", 0x5b: "key.win",
    0x20: "key.space", 0x5c: "key.win_right", 0xa0: "key.shift_left", 0xa1: "key.shift_right",
    0xa2: "key.ctrl_left", 0xa3: "key.ctrl_right", 0xa4: "key.alt_left", 0xa5: "key.alt_right",
  };
  if (named[vk]) return t(named[vk]!);
  if ((vk >= 0x30 && vk <= 0x39) || (vk >= 0x41 && vk <= 0x5a)) return String.fromCharCode(vk);
  if (vk >= 0x70 && vk <= 0x87) return `F${vk - 0x6f}`;
  if (vk >= 0x60 && vk <= 0x69) return t("key.numpad", { n: vk - 0x60 });
  return t("key.vk", { vk });
}

export function keyTagName(tag: KeyTag): string {
  const [kind, val] = tag.split(":");
  if (kind === "mouse") return val in { left: 1, right: 1, middle: 1, x1: 1, x2: 1 } ? buttonName(val as MouseButton) : val;
  if (kind === "kb") return vkName(Number(val));
  if (kind === "wheel") return Number(val) < 0 ? t("key.wheel_up") : t("key.wheel_down");
  return tag;
}

/** KeyboardEvent.code → VK（录制"附加键"用）。 */
export function codeToVk(e: KeyLike): number | null {
  const c = e.code;
  if (isMac() && c === "NumpadEnter") return 0x0d;
  if (/^Key[A-Z]$/.test(c)) return c.charCodeAt(3);
  if (/^Digit[0-9]$/.test(c)) return c.charCodeAt(5);
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(c)) return 0x6f + Number(c.slice(1));
  if (/^Numpad[0-9]$/.test(c)) return 0x60 + Number(c.slice(6));
  const map: Record<string, number> = {
    Backspace: 0x08, Tab: 0x09, Enter: 0x0d, Escape: 0x1b, Space: 0x20, PageUp: 0x21, PageDown: 0x22,
    End: 0x23, Home: 0x24, ArrowLeft: 0x25, ArrowUp: 0x26, ArrowRight: 0x27, ArrowDown: 0x28,
    Insert: 0x2d, Delete: 0x2e, ShiftLeft: 0xa0, ShiftRight: 0xa1, ControlLeft: 0xa2, ControlRight: 0xa3,
    AltLeft: 0xa4, AltRight: 0xa5, MetaLeft: 0x5b, MetaRight: 0x5c, Semicolon: 0xba, Equal: 0xbb,
    Comma: 0xbc, Minus: 0xbd, Period: 0xbe, Slash: 0xbf, Backquote: 0xc0, BracketLeft: 0xdb,
    Backslash: 0xdc, BracketRight: 0xdd, Quote: 0xde, CapsLock: 0x14, PrintScreen: 0x2c, Pause: 0x13,
  };
  return map[c] ?? null;
}

/**
 * 键盘组合 → 按键序列语法（keyseq）。只按了修饰键时返回 null。
 * 例：Ctrl+Shift+T → `^+t`，Alt+F4 → `%{F4}`，Win+D → `#d`。
 */
export function comboToKeyseq(e: KeyLike): string | null {
  const c = e.code;
  if (/^(Shift|Control|Alt|Meta)(Left|Right)$/.test(c)) return null;
  let key: string | null = null;
  // Linux 按字符在当前布局里找键位，所以记字符：法语键盘的 Ctrl+A 在美式 Q 的位置上
  const symbol = currentPlatform() === "linux" && (/^[-`=[\]\\;',./]$/.test(e.key ?? "") || (!c.startsWith("Digit") && /^[_:"<>?]$/.test(e.key ?? "")));
  if (symbol) key = e.key!;
  else if (currentPlatform() === "linux" && /^[a-z]$/i.test(e.key ?? "")) key = e.key!.toLowerCase();
  else if (/^Key[A-Z]$/.test(c)) key = c.slice(3).toLowerCase();
  else if (/^Digit[0-9]$/.test(c)) key = c.slice(5);
  else if (/^F([1-9]|1[0-9]|2[0-4])$/.test(c)) key = `{${c}}`;
  else if (/^Numpad[0-9]$/.test(c)) key = `{N${c.slice(6)}}`;
  else if (isMac() && c === "NumpadEnter") key = "{ENTER}";
  else {
    const map: Record<string, string> = {
      Backspace: "{BACKSPACE}", Tab: "{TAB}", Enter: "{ENTER}", Escape: "{ESC}", Space: "{SPACE}",
      PageUp: "{PGUP}", PageDown: "{PGDN}", End: "{END}", Home: "{HOME}", ArrowLeft: "{LEFT}",
      ArrowUp: "{UP}", ArrowRight: "{RIGHT}", ArrowDown: "{DOWN}", Insert: "{INS}", Delete: "{DEL}",
      PrintScreen: "{PRTSC}", CapsLock: "{CAPSLOCK}", Semicolon: ";", Equal: "=", Comma: ",", Minus: "-",
      Period: ".", Slash: "/", Backquote: "`", BracketLeft: "[", Backslash: "\\", BracketRight: "]", Quote: "'",
    };
    key = map[c] ?? null;
  }
  if (!key) return null;
  const mods = (e.ctrlKey ? "^" : "") + (e.altKey ? "%" : "") + (e.shiftKey && !symbol ? "+" : "") + (e.metaKey ? "#" : ""); // 标点自身要按的 Shift 由播放时补
  return mods + key;
}

/** 把按键序列拆成可读的键帽组（仅用于展示，不做完整解析）。
 *  只翻译"描述性"的键名（空格、滚轮、鼠标键、等待）；Ctrl、Enter、F5 等保持原样。 */
export function keyseqToCaps(keys: string): string[][] {
  const out: string[][] = [];
  let mods: string[] = [];
  const modName: Record<string, string> = isMac()
    ? { "^": t("mac.key.control"), "%": t("mac.key.option"), "+": t("mac.key.shift"), "#": t("mac.key.command") }
    : { "^": "Ctrl", "%": "Alt", "+": "Shift", "#": currentPlatform() === "linux" ? "Meta" : "Win" };
  const nice = (k: string) => {
    const u = k.toUpperCase();
    const named: Partial<Record<string, MsgKey>> = {
      SPACE: "key.space",
      BROWSER_BACK: "preset.action.browser.back.name", BROWSER_FORWARD: "preset.action.browser.forward.name",
      BROWSER_REFRESH: "preset.action.browser.reload.name",
      MOUSE_LEFT: "button.left", MOUSE_RIGHT: "button.right", MOUSE_MIDDLE: "button.middle",
      MEDIA_NEXT: "syskey.next", MEDIA_PREV: "syskey.previous",
      MEDIA_PLAY_PAUSE: "syskey.play_pause", MEDIA_PLAY: "syskey.play_pause",
      VOLUME_UP: "syskey.volume_up", VOLUME_DOWN: "syskey.volume_down", VOLUME_MUTE: "syskey.mute",
    };
    if (isMac()) {
      const macNames: Record<string, string> = { WIN: t("mac.key.command"), LWIN: t("mac.key.command"), RWIN: t("mac.key.command"), ALT: t("mac.key.option"), CTRL: t("mac.key.control"), SHIFT: t("mac.key.shift"), LEFT: "←", RIGHT: "→", UP: "↑", DOWN: "↓", BACKSPACE: "⌫", DEL: "⌦", DELETE: "⌦", ENTER: "↩", RETURN: "↩", TAB: "⇥", ESC: "⎋" };
      if (macNames[u]) return macNames[u];
    }
    if (named[u]) return t(named[u]!);
    if (u.startsWith("SLEEP")) return t("keyseq.wait_ms", { ms: u.slice(5).trim() });
    if (k === "\t") return "Tab";
    return k.length === 1 ? k.toUpperCase() : k;
  };
  let i = 0;
  while (i < keys.length) {
    const ch = keys[i];
    if (modName[ch]) {
      mods.push(modName[ch]);
      i++;
    } else if (ch === "{") {
      const end = keys.indexOf("}", i + 2);
      const body = end < 0 ? keys.slice(i + 1) : keys.slice(i + 1, end);
      // {LCtrl}(f)：键名写法的修饰键后面紧跟组时是按住，等于 ^(f)
      const held = end >= 0 && keys[end + 1] === "(" ? /^[LR]?(CTRL|ALT|SHIFT|WIN)$/i.exec(body) : null;
      if (held) {
        mods.push(modName[{ CTRL: "^", ALT: "%", SHIFT: "+", WIN: "#" }[held[1].toUpperCase()]!]);
        i = end + 1;
        continue;
      }
      // {键名 次数}：音量+ ×2（SLEEP 的参数是毫秒，滚轮的是带正负号的滚动量，都不是次数）
      const wheel = /^(MOUSE_H?WHEEL)\s+([+-]?\d+)$/i.exec(body);
      const m = /^(\S+)\s+(\d+)$/.exec(body);
      out.push([...mods, wheel ? `${wheel[1]} ${Number(wheel[2]) > 0 ? "+" : ""}${Number(wheel[2])}` : m && !/^sleep$/i.test(m[1]) ? `${nice(m[1])}${Number(m[2]) > 1 ? ` ×${m[2]}` : ""}` : nice(body)]);
      mods = [];
      i = end < 0 ? keys.length : end + 1;
    } else if (ch === "(") {
      // 找匹配的右括号（支持嵌套，跳过 {…} 内的字符）
      let depth = 0, end = -1;
      for (let j = i; j < keys.length; j++) {
        const c = keys[j];
        if (c === "{") {
          const close = keys.indexOf("}", j + 2);
          if (close < 0) break;
          j = close;
        } else if (c === "(") depth++;
        else if (c === ")" && --depth === 0) {
          end = j;
          break;
        }
      }
      const inner = end < 0 ? keys.slice(i + 1) : keys.slice(i + 1, end);
      for (const g of keyseqToCaps(inner)) out.push([...mods, ...g]);
      mods = [];
      i = end < 0 ? keys.length : end + 1;
    } else {
      out.push([...mods, nice(ch)]);
      mods = [];
      i++;
    }
  }
  return out;
}

// ---------------------------------------------------------------- 模式

export type TriggerSpec = { kind: "button"; button: MouseButton } | { kind: "edge"; edge: number };

/** 触发之后的有序步骤；保留非 press 步骤的原始编码，编辑其他步骤时无损往返。 */
export type PatternItem =
  | { kind: "key"; key: KeyTag; step?: Extract<Step, { type: "edge" | "wheel" }> }
  | { kind: "trace"; points: number[] }
  | { kind: "shape"; templates: number[][] };

export interface PatternModel {
  trigger: TriggerSpec;
  items: PatternItem[];
  /** 侧键长按（#209），对应模式末尾的 `long_press`。 */
  long?: boolean;
}

export function decompose(pattern: Step[]): PatternModel {
  const long = pattern.at(-1)?.type === "long_press";
  const [first, ...rest] = long ? pattern.slice(0, -1) : pattern;
  let trigger: TriggerSpec = { kind: "button", button: "right" };
  if (first?.type === "edge") trigger = { kind: "edge", edge: first.edge };
  else if (first?.type === "press" && first.key.startsWith("mouse:"))
    trigger = { kind: "button", button: first.key.slice(6) as MouseButton };
  const items = rest.flatMap((s): PatternItem[] => {
    switch (s.type) {
      case "trace": return [{ kind: "trace", points: s.points }];
      case "shape": return [{ kind: "shape", templates: s.templates }];
      case "press": return [{ kind: "key", key: s.key }];
      case "wheel": return [{ kind: "key", key: "wheel:1", step: s }];
      case "edge": return [{ kind: "key", key: `edge:${s.edge}`, step: s }];
      // 长按只在末尾，上面已经取出
      case "long_press": return [];
    }
  });
  return long ? { trigger, items, long } : { trigger, items };
}

export function compose(m: PatternModel): Step[] {
  const first: Step =
    m.trigger.kind === "edge" ? { type: "edge", edge: m.trigger.edge } : { type: "press", key: `mouse:${m.trigger.button}` };
  return [first, ...m.items.map((it): Step => {
    switch (it.kind) {
      case "trace": return { type: "trace", points: it.points };
      case "shape": return { type: "shape", templates: it.templates };
      case "key": return it.step ?? { type: "press", key: it.key };
    }
  }), ...(m.long ? [{ type: "long_press" } as const] : [])];
}

export function traceOf(pattern: Step[]): number[] | null {
  const t = pattern.find((s) => s.type === "trace");
  return t && t.type === "trace" ? t.points : null;
}

/** 轨迹点 → 方向箭头串（↑→↓←↗…）。 */
export function arrows(points: number[]): string {
  const dirs: string[] = [];
  for (let i = 2; i + 1 < points.length; i += 2) {
    const dx = Math.sign(points[i] - points[i - 2]);
    const dy = Math.sign(points[i + 1] - points[i - 1]);
    const a = ({ "0,-1": "↑", "1,-1": "↗", "1,0": "→", "1,1": "↘", "0,1": "↓", "-1,1": "↙", "-1,0": "←", "-1,-1": "↖" } as Record<string, string>)[`${dx},${dy}`];
    if (a) dirs.push(a);
  }
  return dirs.join("");
}

/** 模式的文字描述（列表次要信息、冲突提示用）。按钮和边角使用完整短语。
 *  紧跟触发键的修饰键写在最前面：“Ctrl + 按住右键 + 画 ↓”，只有修饰键时写“Shift + 点右键”。 */
export function describePattern(pattern: Step[]): string {
  const m = decompose(pattern);
  const mods = leadingMods(m);
  const items = m.items.slice(mods.length);
  const head =
    m.trigger.kind === "edge"
      ? t(`ui.pattern.move_to_edge.${m.trigger.edge}` as MsgKey)
      : m.long
        ? t(`ui.pattern.long_btn.${m.trigger.button}` as MsgKey)
        : buttonPhrase(m.trigger.button, items.length === 0 && (mods.length > 0 || isSideButton(m.trigger.button)) ? "click" : "hold");
  const parts = items.map((it) => (it.kind === "trace" ? t("ui.pattern.draw", { arrows: arrows(it.points) || t("ui.pattern.stroke") }) : it.kind === "shape" ? t("ui.pattern.draw_shape") : it.key.startsWith("mouse:") ? buttonPhrase(it.key.slice(6) as MouseButton, "click") : keyTagName(it.key)));
  return [...mods.map(modName), head, ...parts].join(t("ui.pattern.join"));
}

function stepKey(s: Step): string {
  switch (s.type) {
    case "press":
      // 左右修饰键按同一个键算，与引擎匹配一致
      return modClass(s.key) !== null ? `kb:${modClass(s.key)}` : s.key;
    case "edge":
      return `edge:${s.edge}`;
    case "wheel":
      return "wheel:any";
    case "trace":
      return `trace:${arrows(s.points)}`;
    case "shape":
      return `shape:${JSON.stringify(s.templates)}`;
    case "long_press":
      return "long";
  }
}

/** 模式指纹：相同指纹 = 互相冲突（同一作用域内后者生效）。 */
export function patternKey(pattern: Step[]): string {
  return pattern.map(stepKey).join(" ");
}

/** 冲突检查还须排除尚未录完的空轨迹和无采样形状。 */
/** 修饰键（Shift/Ctrl/Alt/Win 及左右区分），与引擎 `is_modifier_vk` 一致。 */
export function isModifierVk(vk: number): boolean {
  return (vk >= 0x10 && vk <= 0x12) || vk === 0x5b || vk === 0x5c || (vk >= 0xa0 && vk <= 0xa5);
}

/** 修饰键的类别（不分左右），与引擎 `matcher::modifier_class` 一致；非修饰键为 null。 */
export function modClass(key: string): number | null {
  if (!key.startsWith("kb:")) return null;
  const vk = Number(key.slice(3));
  if (vk === 0x10 || vk === 0xa0 || vk === 0xa1) return 0x10;
  if (vk === 0x11 || vk === 0xa2 || vk === 0xa3) return 0x11;
  if (vk === 0x12 || vk === 0xa4 || vk === 0xa5) return 0x12;
  if (vk === 0x5b || vk === 0x5c) return 0x5b;
  return null;
}

/** 修饰键勾选的候选，顺序与引擎 `held_modifiers` 一致（按位置匹配）。
 *  Windows 不提供 Win：按住 Win 再点鼠标，松开时可能弹出开始菜单。 */
export function modChoices(): number[] {
  if (!has("keyboard_steps")) return [];
  return isMac() ? [0x11, 0x10, 0x12, 0x5b] : [0x11, 0x10, 0x12];
}

/** 修饰键短名：Windows 用 Ctrl/Shift/Alt/Win，macOS 用 ⌃⇧⌥⌘。 */
export function modName(cls: number): string {
  if (isMac()) return ({ 0x10: "⇧", 0x11: "⌃", 0x12: "⌥", 0x5b: "⌘" } as Record<number, string>)[cls] ?? vkName(cls);
  return vkName(cls);
}

/** 紧跟鼠标键触发（左键除外）的修饰键类别：按下鼠标键之前或之后按住都算（引擎两种都认）。 */
export function leadingMods(m: PatternModel): number[] {
  if (m.trigger.kind !== "button" || m.trigger.button === "left") return [];
  const out: number[] = [];
  for (const it of m.items) {
    const c = it.kind === "key" && !it.step ? modClass(it.key) : null;
    if (c === null) break;
    out.push(c);
  }
  return out;
}

/** 与忽略键冲突的手势（#249）：忽略键 → 要先按住它的已启用手势。有冲突的忽略键不生效，
 *  与引擎 `matcher::active_ignore_keys` 一致；Windows 的手势不认先按住的 Win，所以它不会冲突。 */
export function ignoreKeyConflicts(config: Config): Map<number, { scope: number; binding: number }[]> {
  const out = new Map<number, { scope: number; binding: number }[]>();
  const keys = (config.settings.ignore_keys ?? []).filter((k) => modChoices().includes(k));
  if (!keys.length) return out;
  config.scopes.forEach((s, scope) => {
    if (s.disabled) return;
    s.bindings.forEach((b, binding) => {
      if (b.disabled) return;
      const mods = leadingMods(decompose(b.pattern));
      for (const k of keys) if (mods.includes(k)) out.set(k, [...(out.get(k) ?? []), { scope, binding }]);
    });
  });
  return out;
}

/** 换掉开头的修饰键，按引擎顺序写入不分左右的键。 */
export function withMods(m: PatternModel, mods: number[]): PatternModel {
  const rest = m.items.slice(leadingMods(m).length);
  const sorted = modChoices().filter((c) => mods.includes(c));
  return { ...m, items: [...sorted.map((c): PatternItem => ({ kind: "key", key: `kb:${c}` })), ...rest] };
}

/** 可用作“按住左键”后续步骤的键标签：非修饰键的键盘键，或左键以外的鼠标键（#190）。 */
export function isLeftKeyTag(key: string): boolean {
  if (key.startsWith("mouse:")) return key !== "mouse:left";
  return key.startsWith("kb:") && !isModifierVk(Number(key.slice(3)));
}

/** “按住左键 + 键”手势（#163、#190），或单独一步“按住左键 + 滚轮”（#217），与引擎 `is_left_keys_pattern` 一致。 */
export function isLeftKeysPattern(pattern: Step[]): boolean {
  const [first, ...rest] = pattern;
  if (!(first?.type === "press" && first.key === "mouse:left")) return false;
  if (rest.length === 1 && rest[0].type === "press" && rest[0].key.startsWith("wheel:")) return true;
  return rest.length > 0 && rest.every((s) => s.type === "press" && isLeftKeyTag(s.key));
}

/** 侧键：单独按下就能触发（短按、长按，#209）。 */
export function isSideButton(b: MouseButton): boolean {
  return b === "x1" || b === "x2";
}

export function hasConflictPattern(pattern: Step[]): boolean {
  // 左键开头的只有“左键 + 键”或“左键 + 滚轮”能生效，缺键或混了别的步骤都算未完成
  if (pattern[0]?.type === "press" && pattern[0].key === "mouse:left") return isLeftKeysPattern(pattern);
  // 侧键单独按（可带修饰键、可长按）就是完整的手势
  const m = decompose(pattern);
  if (m.trigger.kind === "button" && isSideButton(m.trigger.button) && pattern[0]?.type === "press" && leadingMods(m).length === m.items.length) return true;
  return pattern.some((step) => step.type === "edge" || step.type === "wheel" || (step.type === "trace" && step.points.length >= 4) || (step.type === "shape" && step.templates.some((sample) => sample.length > 0))) || pattern.filter((step) => step.type === "press").length > 1;
}

/** 作用域内的冲突：指纹 → 绑定下标列表（仅含 ≥2 个的）。 */
export function conflicts(bindings: Binding[]): Map<number, number[]> {
  const groups = new Map<string, number[]>();
  bindings.forEach((b, i) => {
    if (b.disabled || !hasConflictPattern(b.pattern)) return; // 停用的不参与，也就不算重复
    const k = patternKey(b.pattern);
    groups.set(k, [...(groups.get(k) ?? []), i]);
  });
  const out = new Map<number, number[]>();
  for (const idxs of groups.values()) if (idxs.length > 1) for (const i of idxs) out.set(i, idxs.filter((j) => j !== i));
  return out;
}

// ---------------------------------------------------------------- 动作

/** 动作类型的显示名（按需取词条）。 */
export function actionName(type: AdvancedAction["type"]): string {
  return t(`action.${type}` as MsgKey);
}

export const ACTION_ORDER: AdvancedAction["type"][] = [
  "key_sequence",
  "window_op",
  "launch_app",
  "open_url",
  "shell",
  "system_key",
  "menu",
  "lua",
];

export function defaultAction(type: AdvancedAction["type"]): AdvancedAction {
  switch (type) {
    case "key_sequence":
      return { type, keys: "" };
    case "window_op":
      return { type, op: "minimize", allow_child: false };
    case "launch_app":
      return { type, exe: "", args: null, elevate: false, regex: false, if_running: "activate" };
    case "open_url":
      return { type, url_template: "https://www.bing.com/search?q=%MS_SELECTED_TEXT%", browser: null };
    case "shell":
      return { type, script: "" };
    case "system_key":
      return { type, key: "PLAY_PAUSE" };
    case "menu":
      return { type, columns: 1, items: [] };
    case "lua":
      return { type, code: "function ms_action()\n  ms.show_toast(\"Hello\", 1000)\nend\n" };
  }
}

export const WINDOW_OPS: { op: string; key: MsgKey }[] = [
  { op: "minimize", key: "window_op.minimize" },
  { op: "toggle_maximize", key: "window_op.toggle_maximize" },
  { op: "close", key: "window_op.close" },
  { op: "toggle_topmost", key: "window_op.toggle_topmost" },
];

export const SYSTEM_KEYS: { key: string; i18n: MsgKey }[] = [
  { key: "PLAY_PAUSE", i18n: "syskey.play_pause" },
  { key: "NEXT", i18n: "syskey.next" },
  { key: "PREVIOUS", i18n: "syskey.previous" },
  { key: "VOLUME_UP", i18n: "syskey.volume_up" },
  { key: "VOLUME_DOWN", i18n: "syskey.volume_down" },
  { key: "MUTE", i18n: "syskey.mute" },
  { key: "BRIGHTNESS_UP", i18n: "syskey.brightness_up" },
  { key: "BRIGHTNESS_DOWN", i18n: "syskey.brightness_down" },
];

/** 动作的一行摘要。 */
export function actionSummary(a: Action): string {
  if (!isAdvancedAction(a)) return presetSummary(a);
  switch (a.type) {
    case "key_sequence":
      return isMac() ? keyseqToCaps(a.keys).map((group) => group.join("+")).join(" ") : a.keys;
    case "window_op":
      return t(WINDOW_OPS.find((w) => w.op === a.op)?.key ?? "action.window_op");
    case "launch_app":
      return fileName(a.exe) || t("ui.action.no_app");
    case "open_url":
      return a.url_template;
    case "shell":
      return a.script.split("\n")[0];
    case "system_key":
      return t(SYSTEM_KEYS.find((k) => k.key === a.key.toUpperCase())?.i18n ?? "action.system_key");
    case "menu":
      return t("ui.action.menu_items", { count: a.items.length });
    case "lua":
      return t("ui.action.lua_summary");
  }
}

/** 列表行右侧显示的具体内容（#164）。`undefined` 表示沿用原来的显示（按键标签或摘要）。 */
export interface ActionDetail {
  text: string;
  /** 悬停全文：“类型：完整内容”。 */
  tip?: string;
  muted?: boolean;
}

export function actionDetail(a: Action): ActionDetail | undefined {
  const withTip = (type: string, text: string, full = text): ActionDetail => ({ text, tip: t("ui.list.detail_tip", { type, value: full }) });
  if (isAdvancedAction(a)) {
    switch (a.type) {
      case "launch_app": {
        if (!a.exe) return undefined;
        const args = a.args?.trim() ? ` ${a.args.trim()}` : "";
        const admin = has("elevate") && a.elevate ? ` · ${t("ui.list.detail_admin")}` : "";
        return withTip(t("action.launch_app"), appName(a.exe) + args + admin, a.exe + args);
      }
      case "open_url":
        return a.url_template ? withTip(t("action.open_url"), urlHost(a.url_template), a.url_template) : undefined;
      case "menu": {
        const labels = a.items.map((i) => i.label).filter(Boolean);
        if (!labels.length) return undefined;
        return { text: quoteJoin(labels.slice(0, 3)) + (labels.length > 3 ? "…" : ""), tip: t("ui.list.detail_tip", { type: t("ui.action.menu_items", { count: a.items.length }), value: quoteJoin(labels) }) };
      }
      // 脚本只显示类型，不展示内容
      case "shell":
        return { text: t("action.shell") };
      case "lua":
        return { text: t("action.lua") };
    }
    return undefined;
  }
  const p = presetDefinition(a);
  if (!p?.params.length || !("id" in a)) return undefined;
  const raw = (a as { params?: Record<string, unknown> }).params ?? {};
  const param = (name: string): string => {
    const v = raw[name];
    if (v != null) return String(v).trim();
    const d = p.params.find((x) => x.name === name)?.default;
    if (d?.kind === "literal") return d.value;
    return d?.kind === "search_engine" ? (currentLang() === "zh-CN" ? "baidu" : "google") : "";
  };
  const choice = (name: string): string => {
    const kind = p.params.find((x) => x.name === name)?.kind;
    const key = kind?.type === "choice" ? kind.choices.find((c) => c.value === param(name))?.label_key : undefined;
    return key ? t(key as MsgKey) : param(name);
  };
  const label = presetName(p);
  const unset: ActionDetail = { text: t("ui.list.not_set"), muted: true };
  switch (p.id) {
    case "open.website":
      return param("url") ? withTip(label, urlHost(param("url")), param("url")) : unset;
    case "text.search":
      if (param("engine") !== "custom") return withTip(label, choice("engine"));
      return param("url") ? withTip(label, urlHost(param("url")), param("url")) : unset;
    case "text.translate":
      return withTip(label, t("ui.list.detail_translate", { service: choice("service"), lang: choice("target_language") }));
    case "text.type": {
      const text = param("text");
      if (!text) return unset;
      const first = text.split(/\r?\n/).find((l) => l.trim()) ?? text;
      return withTip(label, quote(first.trim() + (first.trim() !== text.trim() ? "…" : "")), text.length > 400 ? `${text.slice(0, 400)}…` : text);
    }
    case "capture.llm":
      return param("prompt") ? withTip(label, quote(t("ask.custom")), param("prompt")) : withTip(label, choice("task"));
    case "text.datetime":
      return withTip(label, param("format") === "custom" ? param("custom_format") || t("ui.list.not_set") : choice("format"));
    case "open.folder":
    case "open.file":
      return param("path") ? withTip(label, pathLeaf(param("path")), param("path")) : unset;
    case "open.app": {
      const app = param("app");
      if (!app) return unset;
      const admin = has("elevate") && param("elevate") === "true" ? ` · ${t("ui.list.detail_admin")}` : "";
      return withTip(label, appName(app) + admin, app);
    }
  }
  return undefined;
}

/** 网址只留主机名：去掉协议、www. 和路径。 */
export function urlHost(url: string): string {
  const host = url.trim().replace(/^[a-z][a-z0-9+.-]*:\/\//i, "").replace(/^www\./i, "").split(/[/?#]/)[0];
  return host || url;
}

/** 路径的末级名称；盘符根目录保留为 `D:\`。 */
export function pathLeaf(path: string): string {
  const trimmed = path.trim().replace(/[\\/]+$/, "");
  if (/^[a-z]:$/i.test(trimmed)) return `${trimmed}\\`;
  return fileName(trimmed) || path;
}

/** 程序显示名：文件名，mac 去掉 .app。 */
function appName(path: string): string {
  const name = pathLeaf(path);
  return isMac() ? name.replace(/\.app$/i, "") : name;
}

export function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/** 现在的 Unix 秒（绑定的添加时间）。 */
export function nowSeconds(): number {
  return Math.floor(Date.now() / 1000);
}

export function newBinding(): Binding {
  return {
    uiId: uid(),
    added_at: nowSeconds(),
    actionUnselected: true,
    disabled: true,
    draft: true,
    name: t("ui.app.new_gesture"),
    pattern: [{ type: "press", key: "mouse:right" }],
    action: defaultAction("key_sequence"),
    execute_on_match: false,
    hide_label: false,
    secured: false,
  };
}

/** 新建后什么都没改过（没选动作、没加步骤、名字还是默认的）：离开或重新打开设置时丢掉（#193）。 */
export function untouchedNew(b: Binding): boolean {
  return !!b.draft && !!b.actionUnselected && b.pattern.length === 1 && !b.name_key && (b.name === t("ui.app.new_gesture") || b.name === t("ui.app.new_edge"));
}

export function uid(): string {
  return Math.random().toString(36).slice(2, 10) + Date.now().toString(36);
}

/** 按当前语言加引号：zh「a」，en “a”（引号来自词条）。 */
export function quote(name: string): string {
  return `${t("ui.editor.q_open")}${name}${t("ui.editor.q_close")}`;
}

/** 名单逐个加引号并按语言连接。 */
export function quoteJoin(names: string[]): string {
  return names.map(quote).join(t("ui.editor.q_sep"));
}

/** 手势库条目的显示名：用户命名，否则按画法自动描述（随语言变化）。 */
export function gestureName(g: { name?: string; pattern: Step[] }): string {
  return g.name || describePattern(g.pattern);
}
