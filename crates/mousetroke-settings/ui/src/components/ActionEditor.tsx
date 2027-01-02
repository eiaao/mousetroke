import { currentPlatform, example, has, isMac, unsupportedAction, supportedAction } from "../platform";
import { Fragment, useEffect, useRef, useState } from "react";
import type { Action, ActionPreset, AdvancedAction, MenuItem, MenuStyle, PresetAction, Settings } from "../types";
import { isAdvancedAction, isPresetAction } from "../types";
import { actionKeys, presetCanExpand, presetDefinition, presetName, presetKeys, presetDescription, presetParamDisplay, presetParamValues, visibleParams } from "../actions";
import { ACTION_ORDER, SYSTEM_KEYS, WINDOW_OPS, actionDetail, actionName, actionSummary, defaultAction } from "../gesture";
import { currentLang, t, type MsgKey } from "../i18n";
import { api, errText } from "../api";
import { moveItem as moveListItem } from "../listOrder";
import { Caps, KeysInput } from "./KeysInput";
import { ActionPicker } from "./ActionPicker";
import { LaunchAppPicker } from "./Dialogs";
import { CloseIcon, EyeIcon, GripIcon, GroupIcon, SwapIcon, TrashIcon } from "./Icons";
import { MenuIconButton } from "./MenuIcons";
import { DEFAULT_MENU_STYLE, MenuPreviewCard, isDarkTheme } from "./MenuLook";
import { defaultMenuItemLabel, isMenuActionUsable, menuIcon, moveItem, moveMenuItem, removeItem, withDividers } from "../menuIcon";

export interface MenuLookConfig {
  style?: string;
  size?: Settings["menu_size"];
  theme?: Settings["theme"];
}

const VARS: { v: string; key: "ui.var.selected_text" | "ui.var.clipboard" | "ui.var.app_name" | "ui.var.pid" | "ui.var.win_title" }[] = [
  { v: "%MS_SELECTED_TEXT%", key: "ui.var.selected_text" },
  { v: "%MS_CLIPBOARD_TEXT%", key: "ui.var.clipboard" },
  { v: "%MS_APP_NAME%", key: "ui.var.app_name" },
  { v: "%MS_PID%", key: "ui.var.pid" },
  { v: "%MS_WIN_NAME%", key: "ui.var.win_title" },
];

type AdvancedMemory = Partial<Record<AdvancedAction["type"], AdvancedAction>>;

/**
 * 动作选择器返回新动作时的合并规则：
 * - 带已录内容的高级动作（如录好按键的 key_sequence）直接采用；
 * - 重选同一种高级动作且未带新内容（如 Shell/Lua 默认值）时保留原配置，返回 null；
 * - 切换高级类型时记住当前配置，切回时从 memory 恢复。
 */
function pickAction(current: Action, picked: Action, memory: AdvancedMemory, unselected = false): Action | null {
  const configured = isAdvancedAction(picked) && JSON.stringify(picked) !== JSON.stringify(defaultAction(picked.type));
  if (configured) {
    if (isAdvancedAction(current) && picked.type !== current.type) memory[current.type] = current;
    return picked;
  }
  if (!isAdvancedAction(current)) {
    return isAdvancedAction(picked) ? (memory[picked.type] ?? picked) : picked;
  }
  if (unselected || !isAdvancedAction(picked) || picked.type !== current.type) {
    memory[current.type] = current;
    return isAdvancedAction(picked) ? (memory[picked.type] ?? picked) : picked;
  }
  return null;
}

/**
 * 动作编辑。切换类型时记住各类型上次的内容（切回来不丢），
 * 记忆按 `memoryKey`（通常是绑定标识）隔离。
 */
export function ActionEditor({ action, onChange, depth = 0, autoPick, unselected = false, onPickerShown, menuLook, onNotifyUndo, sharedMemory }: { action: Action; onChange: (a: Action, coalesce?: string) => void; depth?: number; autoPick?: boolean; unselected?: boolean; onPickerShown?: () => void; menuLook?: MenuLookConfig; onNotifyUndo?: (text: string) => void; sharedMemory?: AdvancedMemory }) {
  const localMemory = useRef<AdvancedMemory>({});
  const memory = sharedMemory ?? localMemory.current;
  const [picking, setPicking] = useState(!!autoPick);
  const shownRef = useRef(onPickerShown);
  shownRef.current = onPickerShown;
  useEffect(() => { if (autoPick) shownRef.current?.(); }, []);
  /** 选择器里选了别的动作：高级类型走记忆，预置/未知动作直接替换。 */
  const pick = (a: Action) => {
    setPicking(false);
    const next = pickAction(action, a, memory, unselected);
    if (next) onChange(next);
  };
  if (!isAdvancedAction(action)) {
    const preset = presetDefinition(action);
    if (isPresetAction(action) && preset) return <PresetCard action={action} preset={preset} onChange={onChange} onPick={pick} depth={depth} />;
    return <UnknownActionCard action={action} onPick={pick} depth={depth} />;
  }
  const switchTo = (tp: AdvancedAction["type"]) => {
    if (tp === action.type) return;
    memory[action.type] = action;
    onChange(memory[tp] ?? defaultAction(tp));
  };
  // 新手势的显式界面标记，不影响已选中的空按键动作。
  if (unselected) {
    return (
      <div className="action-editor">
        <div className="action-card">
          <p className="field-help">{t("ui.actpick.empty_hint")}</p>
          <div className="action-card-tools">
            <button type="button" className="btn primary small" onClick={() => setPicking(true)}>
              {t("ui.actpick.choose")}
            </button>
          </div>
        </div>
        {picking && <ActionPicker current={action} depth={depth} onPick={pick} onClose={() => setPicking(false)} />}
      </div>
    );
  }
  return (
    <div className="action-editor">
      <div className="action-picker-bar">
        <button type="button" className="btn small" onClick={() => setPicking(true)}>
          {t("ui.actpick.change")}
        </button>
      </div>
      {picking && <ActionPicker current={action} depth={depth} onPick={pick} onClose={() => setPicking(false)} />}
      <details className="action-types-fold">
        <summary className="muted">{t("ui.actpick.change_type")}</summary>
        <div className={`action-types ${depth ? "compact" : ""}`} role="radiogroup" aria-label={t("ui.action.type_aria")}>
          {ACTION_ORDER.filter((tp) => !(depth && tp === "menu") && (tp !== "lua" || has("lua"))).map((tp) => (
            <button key={tp} type="button" role="radio" aria-checked={action.type === tp} className={action.type === tp ? "on" : ""} onClick={() => switchTo(tp)}>
              {actionName(tp)}
            </button>
          ))}
        </div>
      </details>
      {unsupportedAction(action) && <div className="field-warn" role="alert">
        <p>{t(isMac() ? "mac.ui.action.unsupported" : "linux.ui.action.unsupported")}</p>
        {!unsupportedAction(supportedAction(action)) && <button type="button" className="btn small" onClick={() => onChange(supportedAction(action))}>{t("mac.ui.action.repair")}</button>}
      </div>}
      <ActionFields action={action} onChange={onChange} depth={depth} menuLook={menuLook} onNotifyUndo={onNotifyUndo} />
    </div>
  );
}

/** 预置动作卡片："名称 · 说明"，可更换或转为高级动作（单向，需确认）。 */
function PresetCard({ action, preset, onChange, onPick, depth = 0 }: { action: PresetAction; preset: ActionPreset; onChange: (a: Action, coalesce?: string) => void; onPick: (a: Action) => void; depth?: number }) {
  const [picking, setPicking] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const impl = preset[currentPlatform()];
  const canExpand = presetCanExpand(preset);
  const isFun = preset.category === "fun";
  const preview = () => {
    setError(null);
    api.previewEffect(action.id).catch((e) => setError(errText(e)));
  };
  const values = presetParamValues(preset, action);
  // 管理员开关在卡片里直接切换，不进摘要文字；只有 Windows 能提权
  const elevateParam = !has("elevate") ? undefined : visibleParams(preset, values).find((param) => param.kind.type === "elevate");
  const setElevate = (on: boolean) => {
    const params = { ...(action.params ?? {}) };
    if (on) params[elevateParam!.name] = "true";
    else delete params[elevateParam!.name];
    onChange({ ...action, params });
  };
  const filled = visibleParams(preset, values)
    .filter((param) => param.kind.type !== "elevate" && param.kind.type !== "llm" && (param.kind.type !== "prompt" || action.params?.[param.name]))
    .map((param) => {
      const value = values[param.name] ?? "";
      const display = presetParamDisplay(preset, param.name, value);
      return { label: t(param.label_key as MsgKey), display };
    })
    .filter((x) => x.display.trim());
  const paramsText = filled.map((x) => `${x.label}: ${x.display.length > 40 ? `${x.display.slice(0, 40)}…` : x.display}`).join(" · ");
  const convert = async () => {
    setBusy(true);
    setError(null);
    try {
      onChange(await api.expandPreset(action.id, action.params ?? {}, currentLang()));
    } catch (e) {
      setError(errText(e));
      setConfirming(false);
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="action-editor">
      <div className="action-card">
        <div>
          <strong>{presetName(preset)}</strong>
          <span className="action-card-desc"> · {presetDescription(preset)}</span>
        </div>
        {presetKeys(preset) && <Caps keys={presetKeys(preset)!} />}
        {filled.length > 0 && (
          <p className="action-card-params">{paramsText}</p>
        )}
        {elevateParam && (
          <label className="check">
            <input type="checkbox" checked={values[elevateParam.name] === "true"} disabled={busy} data-param={elevateParam.name} onChange={(e) => setElevate(e.target.checked)} />
            {t(elevateParam.label_key as MsgKey)}
          </label>
        )}
        {impl.status !== "implemented" && (
          <p className="field-warn">{t((impl.value.reason_key as MsgKey) ?? "preset.status.pending")}</p>
        )}
        {confirming ? (
          <div className="action-card-confirm">
            <span>{t("ui.actpick.to_advanced_confirm")}</span>
            <div className="action-card-tools">
              <button type="button" className="btn small" disabled={busy} onClick={() => setConfirming(false)}>
                {t("common.cancel")}
              </button>
              <button type="button" className="btn small primary" disabled={busy} onClick={convert}>{t("common.ok")}</button>
            </div>
          </div>
        ) : (
          <div className="action-card-tools">
            <button type="button" className="btn small" onClick={() => setPicking(true)}>
              {t("ui.actpick.change")}
            </button>
            {canExpand && (
              <button type="button" className="btn small" onClick={() => setConfirming(true)}>
                {t("ui.actpick.to_advanced")}
              </button>
            )}
            {isFun && impl.status === "implemented" && (
              <button type="button" className="btn small" onClick={preview}>
                {t("ui.actpick.try_effect")}
              </button>
            )}
            {impl.status === "implemented" && !canExpand && !isFun && (
              <span className="field-help">{t(preset.advanced_expansion.reason_key as MsgKey)}</span>
            )}
          </div>
        )}
        {error && <p className="field-error">{error}</p>}
      </div>
      {picking && <ActionPicker current={action} depth={depth} initialId={action.id} onPick={(a) => (setPicking(false), onPick(a))} onClose={() => setPicking(false)} />}
    </div>
  );
}

/** 未知动作（来自更新版本）：保留原始 JSON 只读展示，可"更换"成别的动作。 */
function UnknownActionCard({ action, onPick, depth = 0 }: { action: Action; onPick: (a: Action) => void; depth?: number }) {
  const [picking, setPicking] = useState(false);
  return (
    <div className="action-editor">
      <strong>{t("preset.status.unknown")}</strong>
      {isPresetAction(action) && <p><code>{action.id}</code></p>}
      <p className="field-help">{t("preset.ui.read_only")}</p>
      <textarea readOnly rows={5} aria-label={t("preset.ui.read_only")} value={JSON.stringify(action, null, 2)} />
      <div className="action-card-tools">
        <button type="button" className="btn small" onClick={() => setPicking(true)}>
          {t("ui.actpick.change")}
        </button>
      </div>
      {picking && <ActionPicker depth={depth} onPick={(a) => (setPicking(false), onPick(a))} onClose={() => setPicking(false)} />}
    </div>
  );
}

function VarChips({ onInsert }: { onInsert: (v: string) => void }) {
  return (
    <div className="var-chips">
      <span className="muted">{t("ui.action.insert")}</span>
      {VARS.map((x) => (
        <button key={x.v} type="button" className="chip chip-var" data-tip={x.v} onClick={() => onInsert(x.v)}>
          {t(x.key)}
        </button>
      ))}
    </div>
  );
}

/** 在光标处插入文本（无光标则追加）。 */
function insertAt(el: HTMLInputElement | HTMLTextAreaElement | null, value: string, ins: string): string {
  if (!el || el.selectionStart == null) return value + ins;
  const s = el.selectionStart, e = el.selectionEnd ?? s;
  requestAnimationFrame(() => {
    el.focus();
    el.setSelectionRange(s + ins.length, s + ins.length);
  });
  return value.slice(0, s) + ins + value.slice(e);
}

function ActionFields({ action, onChange, depth, menuLook, onNotifyUndo }: { action: AdvancedAction; onChange: (a: Action, coalesce?: string) => void; depth: number; menuLook?: MenuLookConfig; onNotifyUndo?: (text: string) => void }) {
  const textRef = useRef<HTMLTextAreaElement & HTMLInputElement>(null);
  const [appList, setAppList] = useState(false);
  switch (action.type) {
    case "key_sequence":
      return (
        <div className="fields">
          <KeysInput value={action.keys} onChange={(keys) => onChange({ ...action, keys }, "keys")} />
          <p className="field-help">
            <button type="button" className="link" onClick={() => api.openPath("key_sequences")}>{t("ui.keys.syntax_help")}</button>
          </p>
        </div>
      );
    case "window_op":
      return (
        <div className="fields">
          <div className="segmented wrap" role="radiogroup">
            {WINDOW_OPS.map((w) => (
              <button key={w.op} disabled={isMac() && w.op === "toggle_topmost"} data-tip={isMac() && w.op === "toggle_topmost" ? t("mac.action.topmost_unsupported") : undefined} type="button" role="radio" aria-checked={action.op === w.op} className={action.op === w.op ? "on" : ""} onClick={() => onChange({ ...action, op: w.op as never })}>
                {t(w.key)}
              </button>
            ))}
          </div>
          <p className="field-help">{t("ui.action.window_op_help")}</p>
        </div>
      );
    case "system_key":
      return (
        <div className="fields">
          <div className="segmented wrap" role="radiogroup">
            {SYSTEM_KEYS.filter((k) => has("brightness") || !k.key.startsWith("BRIGHTNESS")).map((k) => (
              <button key={k.key} type="button" role="radio" aria-checked={action.key.toUpperCase() === k.key} className={action.key.toUpperCase() === k.key ? "on" : ""} onClick={() => onChange({ ...action, key: k.key })}>
                {t(k.i18n)}
              </button>
            ))}
          </div>
        </div>
      );
    case "launch_app":
      return (
        <div className="fields">
          <div className="field">
            <label className="field-label">{t("ui.action.exe_label")}</label>
            <div className="input-row">
              <input value={action.exe} spellCheck={false} placeholder={isMac() ? t("mac.ui.action.app_ph") : example("app")} onChange={(e) => onChange({ ...action, exe: e.target.value }, "exe")} />
              <button type="button" className="btn small" onClick={() => setAppList(true)}>
                {t("ui.picker.from_list")}
              </button>
            </div>
            {appList && <LaunchAppPicker onPick={(exe) => onChange({ ...action, exe })} onClose={() => setAppList(false)} />}
          </div>
          <div className="field">
            <label className="field-label">{t("ui.action.args_label")}</label>
            <input value={action.args ?? ""} spellCheck={false} placeholder={t("ui.action.optional")} onChange={(e) => onChange({ ...action, args: e.target.value || null }, "args")} />
          </div>
          <div className="field">
            <label className="field-label">{t("ui.action.if_running")}</label>
            <div className="segmented" role="radiogroup">
              {(
                [
                  ["activate", "ui.action.activate"],
                  ["run_again", "ui.action.run_again"],
                ] as const
              ).map(([v, k]) => (
                <button key={v} type="button" role="radio" aria-checked={(action.if_running ?? "activate") === v} className={(action.if_running ?? "activate") === v ? "on" : ""} onClick={() => onChange({ ...action, if_running: v })}>
                  {t(k)}
                </button>
              ))}
            </div>
          </div>
          {has("elevate") && <label className="check">
            <input type="checkbox" checked={!!action.elevate} onChange={(e) => onChange({ ...action, elevate: e.target.checked })} />
            {t("ui.action.elevate")}
          </label>}
        </div>
      );
    case "open_url":
      return (
        <div className="fields">
          <div className="field">
            <label className="field-label">{t("ui.action.url_label")}</label>
            <input ref={textRef} value={action.url_template} spellCheck={false} onChange={(e) => onChange({ ...action, url_template: e.target.value }, "url")} />
            <VarChips onInsert={(v) => onChange({ ...action, url_template: insertAt(textRef.current, action.url_template, v) })} />
            <p className="field-help">
              {t("ui.action.url_help")}{" "}
              <button type="button" className="link" onClick={() => api.openPath("variables")}>{t("ui.action.variables_docs")}</button>
            </p>
          </div>
          <div className="field">
            <label className="field-label">{t("ui.action.browser_label")}</label>
            <input value={action.browser ?? ""} spellCheck={false} placeholder={t("ui.action.browser_ph")} onChange={(e) => onChange({ ...action, browser: e.target.value || null }, "browser")} />
          </div>
        </div>
      );
    case "shell":
      return (
        <div className="fields">
          <textarea
            ref={textRef}
            className="code"
            rows={4}
            spellCheck={false}
            value={action.script}
            placeholder={isMac() ? t("mac.ui.action.shell_ph") : example("shell")}
            onChange={(e) => onChange({ ...action, script: e.target.value }, "script")}
          />
          <VarChips onInsert={(v) => onChange({ ...action, script: insertAt(textRef.current, action.script, v) })} />
          <p className="field-help">
            {t("ui.action.shell_help")}{" "}
            <button type="button" className="link" onClick={() => api.openPath("variables")}>{t("ui.action.variables_docs")}</button>
          </p>
        </div>
      );
    case "lua":
      return (
        <div className="fields">
          <textarea
            className="code"
            rows={10}
            spellCheck={false}
            value={action.code}
            onKeyDown={(e) => {
              if (e.key === "Tab" && !e.shiftKey) {
                e.preventDefault();
                const el = e.currentTarget;
                onChange({ ...action, code: insertAt(el, action.code, "  ") }, "lua");
              }
            }}
            onChange={(e) => onChange({ ...action, code: e.target.value }, "lua")}
          />
          <p className="field-help">
            {t("ui.action.lua_help")}{" "}
            {currentPlatform() === "linux" && <>{t("linux.lua.help")}{" "}</>}
            <button type="button" className="link" onClick={() => api.openPath("lua_basics")}>{t("ui.action.lua_docs")}</button>
            {" · "}
            <button type="button" className="link" onClick={() => api.openPath("lua_api")}>{t("ui.action.lua_api_docs")}</button>
            {" · "}
            <button type="button" className="link" onClick={() => api.openPath("lua_examples")}>{t("ui.action.lua_examples_docs")}</button>
          </p>
        </div>
      );
    case "menu":
      return <MenuFields action={action} onChange={onChange} depth={depth} menuLook={menuLook} onNotifyUndo={onNotifyUndo} />;
  }
}

/** 菜单项名称下面的一行：“动作 · 具体内容”。 */
function MenuItemAction({ action }: { action: Action }) {
  if (action.type === "key_sequence" && !action.keys) return <>{t("ui.actpick.unselected")}</>;
  const preset = presetDefinition(action);
  const name = isAdvancedAction(action) ? actionName(action.type) : preset ? presetName(preset) : t("preset.status.unknown");
  const keys = actionKeys(action);
  if (keys) return <>{name} · <Caps keys={keys} compact /></>;
  const empty = isAdvancedAction(action) && action.type === "shell" && !action.script.trim();
  const value = (empty ? "" : actionDetail(action)?.text ?? actionSummary(action)) || t("ui.list.not_set");
  return <>{value === name ? name : `${name} · ${value}`}</>;
}

function MenuFields({
  action,
  onChange,
  depth,
  menuLook,
  onNotifyUndo,
}: {
  action: Extract<Action, { type: "menu" }>;
  onChange: (a: Action, c?: string) => void;
  depth: number;
  menuLook?: MenuLookConfig;
  onNotifyUndo?: (text: string) => void;
}) {
  // 菜单项没有标识：编号跟着对象走，修改时传给新对象，展开状态才不会串到别的项（撤销后也对得上）
  const ids = useRef(new WeakMap<MenuItem, number>());
  const nextId = useRef(0);
  const idOf = (it: MenuItem) => {
    if (!ids.current.has(it)) ids.current.set(it, nextId.current++);
    return ids.current.get(it)!;
  };
  /** 自动填入的菜单项名称：用户没手改过时，更换动作后跟着更新。 */
  const autoLabels = useRef(new Map<number, string>());
  /** 每个菜单项按类型记住的高级动作内容：行内“更换”与展开区共享。 */
  const memories = useRef(new Map<number, AdvancedMemory>());
  const itemMemory = (id: number) => {
    let mem = memories.current.get(id);
    if (!mem) {
      mem = {};
      memories.current.set(id, mem);
    }
    return mem;
  };
  // 手风琴展开：同时只展开当前编辑项
  const [openedId, setOpenedId] = useState<number | null>(null);
  const [adding, setAdding] = useState(false);
  const [changing, setChanging] = useState<number | null>(null);
  const [previewing, setPreviewing] = useState(false);
  const [styles, setStyles] = useState<MenuStyle[] | null>(null);

  useEffect(() => {
    if (!previewing || styles !== null) return;
    let live = true;
    api.menuStyles().then((list) => live && setStyles(list ?? []), () => live && setStyles([]));
    return () => { live = false; };
  }, [previewing, styles]);

  const toggle = (id: number) => setOpenedId((cur) => (cur === id ? null : id));
  const setItems = (items: MenuItem[], c?: string) => onChange({ ...action, items }, c);
  /** 换成新对象的项沿用原来的编号；`from` 是它们改之前的样子，顺序与 `items` 相同。 */
  const keepIds = (items: MenuItem[], from: MenuItem[]) => {
    items.forEach((it, i) => it !== from[i] && ids.current.set(it, idOf(from[i])));
    return items;
  };
  const update = (i: number, patch: Partial<MenuItem>, c?: string) => {
    const next = { ...action.items[i], ...patch };
    setItems(keepIds(action.items.map((x, j) => (j === i ? next : x)), action.items), c);
  };
  const updateAction = (i: number, nextAction: Action, c?: string) => {
    const cur = action.items[i];
    const id = idOf(cur);
    const prevAuto = autoLabels.current.get(id);
    const shouldAutoRename = !cur.label.trim() || (prevAuto !== undefined && cur.label === prevAuto);
    if (shouldAutoRename) {
      const label = defaultMenuItemLabel(nextAction, i + 1);
      autoLabels.current.set(id, label);
      update(i, { action: nextAction, label }, c);
    } else {
      update(i, { action: nextAction }, c);
    }
  };

  const setDividers = (dividers: boolean[]) => setItems(keepIds(withDividers(action.items, dividers), action.items));
  const dividers = action.items.map((it, i) => i > 0 && !!it.divider);

  const onAddPicked = (picked: Action) => {
    setAdding(false);
    const label = defaultMenuItemLabel(picked, action.items.length + 1);
    const item: MenuItem = { label, action: picked };
    const id = idOf(item);
    autoLabels.current.set(id, label);
    setItems([...action.items, item]);
    setOpenedId(isMenuActionUsable(picked) ? null : id);
  };

  const move = (i: number, d: number) => {
    if (i + d < 0 || i + d >= action.items.length) return;
    const from = [...action.items];
    [from[i], from[i + d]] = [from[i + d], from[i]];
    setItems(keepIds(moveItem(action.items, i, d), from));
  };

  const moveTo = (from: number, to: number) => {
    const next = moveMenuItem(action.items, from, to);
    if (next === action.items) return;
    const raw = moveListItem(action.items, from, to).list;
    setItems(keepIds(next, raw));
  };

  // Pointer Events 拖拽排序（避免 WebView2 文件拖入拦截）。按下就捕获指针：
  // 快速斜拖会先一步离开手柄，等挪动 4px 激活时再捕获就跟丢、拖不动了。
  const listRef = useRef<HTMLDivElement>(null);
  const canDrag = action.items.length > 1;
  const drag = useRef<{ from: number; y: number; active: boolean } | null>(null);
  const [dragging, setDraggingState] = useState<{ from: number; to: number } | null>(null);
  const draggingRef = useRef<{ from: number; to: number } | null>(null);
  const setDragging = (next: { from: number; to: number } | null) => {
    draggingRef.current = next;
    setDraggingState(next);
  };
  const dropTarget = (y: number): number | null => {
    const rows = [...(listRef.current?.querySelectorAll<HTMLElement>(":scope > .menu-item[data-index]") ?? [])];
    if (!rows.length) return null;
    for (const row of rows) {
      const r = row.getBoundingClientRect();
      if (y < r.top + r.height / 2) return Number(row.dataset.index);
    }
    return Number(rows[rows.length - 1].dataset.index) + 1;
  };
  const handleDrag = (i: number) =>
    canDrag
      ? {
          onPointerDown: (e: React.PointerEvent<HTMLElement>) => {
            if (e.button !== 0) return;
            e.stopPropagation();
            drag.current = { from: i, y: e.clientY, active: false };
            try { e.currentTarget.setPointerCapture?.(e.pointerId); } catch {}
          },
          onPointerMove: (e: React.PointerEvent<HTMLElement>) => {
            const d = drag.current;
            if (!d) return;
            if (!(e.buttons & 1)) {
              drag.current = null;
              setDragging(null);
              return;
            }
            if (!d.active) {
              if (Math.abs(e.clientY - d.y) < 4) return;
              d.active = true;
            }
            const to = dropTarget(e.clientY);
            const cur = draggingRef.current;
            if (to != null && (cur?.to !== to || cur.from !== d.from)) setDragging({ from: d.from, to });
          },
          onPointerUp: () => {
            const d = drag.current;
            drag.current = null;
            if (!d?.active) return;
            const cur = draggingRef.current;
            setDragging(null);
            if (cur) moveTo(cur.from, cur.to);
          },
          onPointerCancel: () => {
            drag.current = null;
            setDragging(null);
          },
        }
      : {};

  /** 被删的项连同按钮一起消失：焦点移到下一项（或上一项）的删除按钮，并弹出撤销提示。 */
  const remove = (i: number, el: HTMLElement) => {
    const deleted = action.items[i];
    const items = [...(el.closest(".menu-fields")?.querySelectorAll(":scope > .menu-item") ?? [])];
    (items[i + 1] ?? items[i - 1])?.querySelector<HTMLElement>(":scope > .menu-item-head .menu-item-del")?.focus();
    if (openedId === idOf(deleted)) setOpenedId(null);
    setItems(keepIds(removeItem(action.items, i), action.items.filter((_, j) => j !== i)));
    onNotifyUndo?.(t("ui.app.deleted", { name: deleted.label.trim() || t("ui.action.menu_item_ph") }));
  };

  const previewDark = isDarkTheme(menuLook?.theme);
  const previewStyle = styles?.find((x) => x.id === menuLook?.style) ?? styles?.[0] ?? DEFAULT_MENU_STYLE;
  const previewColors = previewStyle[previewDark ? "dark" : "light"];
  const previewSize = has("menu_look") ? (menuLook?.size ?? "standard") : "standard";
  const changingItem = changing !== null ? action.items[changing] : undefined;

  return (
    <div ref={listRef} className={`fields menu-fields ${dragging ? "dragging" : ""}`}>
      {action.items.length > 0 && (
        <div className="menu-fields-bar">
          <span className="muted">{t("ui.action.menu_items", { count: action.items.length })}</span>
          <button
            type="button"
            className={`btn small subtle menu-preview-toggle ${previewing ? "on" : ""}`}
            aria-pressed={previewing}
            onClick={() => setPreviewing((v) => !v)}
          >
            <EyeIcon />
            {t("ui.action.menu_preview")}
          </button>
        </div>
      )}

      {previewing && action.items.length > 0 && (
        <div className={`menu-drawer-preview ${previewDark ? "preview-dark" : "preview-light"}`}>
          <MenuPreviewCard
            colors={previewColors}
            size={previewSize}
            dark={previewDark}
            rows={action.items.map((it) => ({
              key: idOf(it),
              label: it.label || t("ui.action.menu_item_ph"),
              icon: menuIcon(it),
              divider: !!it.divider,
              disabled: !isMenuActionUsable(it.action),
              sub: isAdvancedAction(it.action) && it.action.type === "menu",
            }))}
          />
        </div>
      )}

      {action.items.length === 0 && (
        <div className="menu-empty">
          <span className="menu-empty-ico" aria-hidden>
            <GroupIcon icon="layers" size={22} />
          </span>
          <p className="menu-empty-title">{t("ui.action.menu_empty")}</p>
          <p className="muted menu-empty-hint">{t("ui.action.menu_empty_hint")}</p>
          <button type="button" className="btn primary small" onClick={() => setAdding(true)}>
            {t("ui.action.add_menu_item")}
          </button>
        </div>
      )}

      {action.items.map((it, i) => {
        const id = idOf(it);
        const open = openedId === id;
        const usable = isMenuActionUsable(it.action);
        const drop =
          dragging && dragging.to !== dragging.from && dragging.to !== dragging.from + 1
            ? dragging.to === i
              ? "before"
              : i === action.items.length - 1 && dragging.to === i + 1
                ? "after"
                : undefined
            : undefined;
        return (
          <Fragment key={id}>
            {i > 0 && (dividers[i] ? (
              <div className="menu-divider" role="separator" aria-label={t("ui.action.divider")}>
                <span className="menu-divider-line" aria-hidden />
                <button
                  type="button"
                  className="icon-btn danger menu-divider-del"
                  aria-label={t("ui.action.delete_divider")}
                  data-tip={t("ui.action.delete_divider")}
                  onClick={() => setDividers(dividers.map((on, j) => on && j !== i))}
                >
                  <CloseIcon size={13} />
                </button>
              </div>
            ) : !dragging ? (
              <div className="menu-gap">
                <button
                  type="button"
                  className="menu-gap-btn"
                  aria-label={t("ui.action.insert_divider")}
                  onClick={() => setDividers(dividers.map((on, j) => on || j === i))}
                >
                  <span>+ {t("ui.action.insert_divider")}</span>
                </button>
              </div>
            ) : null)}
            <div
              className={`menu-item ${open ? "open" : ""} ${!usable ? "unusable" : ""} ${dragging?.from === i ? "lifted" : ""} ${drop ? `drop-${drop}` : ""}`}
              data-index={i}
              onKeyDown={(e) => {
                if (e.altKey && (e.key === "ArrowUp" || e.key === "ArrowDown")) {
                  const target = e.target as HTMLElement;
                  if (target.closest(".menu-item") !== e.currentTarget || target.closest("textarea, select")) return;
                  e.preventDefault();
                  e.stopPropagation();
                  move(i, e.key === "ArrowUp" ? -1 : 1);
                }
              }}
            >
              <div className="menu-item-head">
                <button
                  type="button"
                  className={`menu-drag-handle ${canDrag ? "" : "disabled"}`}
                  disabled={!canDrag}
                  aria-label={t("ui.action.drag_reorder")}
                  data-tip={canDrag ? t("ui.action.drag_reorder") : undefined}
                  {...handleDrag(i)}
                >
                  <GripIcon />
                </button>
                <MenuIconButton item={it} onChange={(icon) => update(i, { icon })} />
                <div className="menu-item-main">
                  <input
                    className="menu-item-name"
                    value={it.label}
                    aria-label={t("ui.action.menu_item_ph")}
                    placeholder={t("ui.action.menu_item_ph")}
                    onChange={(e) => {
                      autoLabels.current.delete(id);
                      update(i, { label: e.target.value }, `menu-label-${i}`);
                    }}
                  />
                  <button
                    type="button"
                    className={`menu-item-action ${!usable ? "unusable" : ""}`}
                    aria-expanded={open}
                    data-tip={!usable ? t("ui.action.menu_unusable_tip") : actionDetail(it.action)?.tip}
                    onClick={() => toggle(id)}
                  >
                    <span className="sr-only">{it.label} </span>
                    {!usable && <span className="menu-item-unusable-dot" aria-hidden />}
                    <span className="menu-item-action-text">
                      <MenuItemAction action={it.action} />
                    </span>
                  </button>
                </div>
                <span className="menu-item-tools">
                  <button
                    type="button"
                    className="icon-btn"
                    aria-label={t("ui.actpick.change")}
                    data-tip={t("ui.actpick.change")}
                    onClick={() => setChanging(i)}
                  >
                    <SwapIcon />
                  </button>
                  <button
                    type="button"
                    className="icon-btn menu-item-arrow"
                    tabIndex={-1}
                    aria-hidden="true"
                    onClick={() => toggle(id)}
                  >
                    <svg className={open ? "open" : ""} width="14" height="14" viewBox="0 0 16 16">
                      <path className="ico-line" d="m6 3 5 5-5 5" />
                    </svg>
                  </button>
                  <button
                    type="button"
                    className="icon-btn danger menu-item-del"
                    aria-label={t("ui.action.delete_item")}
                    data-tip={t("ui.action.delete_item")}
                    onClick={(e) => remove(i, e.currentTarget)}
                  >
                    <TrashIcon />
                  </button>
                </span>
              </div>
              <div className="menu-item-body" hidden={!open}>
                <ActionEditor
                  action={it.action}
                  depth={depth + 1}
                  menuLook={menuLook}
                  onNotifyUndo={onNotifyUndo}
                  sharedMemory={itemMemory(id)}
                  onChange={(a, c) => updateAction(i, a, c && `menu-${i}-${c}`)}
                />
              </div>
            </div>
          </Fragment>
        );
      })}

      {action.items.length > 0 && (
        <div className="btn-row menu-fields-foot">
          <button type="button" className="btn small" onClick={() => setAdding(true)}>
            {t("ui.action.add_menu_item")}
          </button>
        </div>
      )}

      {adding && (
        <ActionPicker
          depth={depth + 1}
          onPick={onAddPicked}
          onClose={() => setAdding(false)}
        />
      )}
      {changing !== null && changingItem && (
        <ActionPicker
          current={changingItem.action}
          depth={depth + 1}
          initialId={isPresetAction(changingItem.action) ? changingItem.action.id : undefined}
          onPick={(a) => {
            const idx = changing;
            setChanging(null);
            const id = idOf(changingItem);
            const next = pickAction(changingItem.action, a, itemMemory(id));
            if (!next) return;
            updateAction(idx, next);
            if (!isMenuActionUsable(next)) setOpenedId(id);
          }}
          onClose={() => setChanging(null)}
        />
      )}
    </div>
  );
}
