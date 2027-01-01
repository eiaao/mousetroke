import { currentPlatform, example, has, isMac, unsupportedAction, supportedAction } from "../platform";
import { Fragment, useEffect, useRef, useState } from "react";
import type { Action, ActionPreset, AdvancedAction, MenuItem, PresetAction } from "../types";
import { isAdvancedAction, isPresetAction } from "../types";
import { actionKeys, presetCanExpand, presetDefinition, presetName, presetKeys, presetDescription, presetParamDisplay, presetParamValues, visibleParams } from "../actions";
import { ACTION_ORDER, SYSTEM_KEYS, WINDOW_OPS, actionDetail, actionName, actionSummary, defaultAction } from "../gesture";
import { currentLang, t, type MsgKey } from "../i18n";
import { api, errText } from "../api";
import { Caps, KeysInput } from "./KeysInput";
import { ActionPicker } from "./ActionPicker";
import { LaunchAppPicker } from "./Dialogs";
import { MenuIconButton } from "./MenuIcons";
import { dividerSlot, moveItem, removeItem, withDividers } from "../menuIcon";

const VARS: { v: string; key: "ui.var.selected_text" | "ui.var.clipboard" | "ui.var.app_name" | "ui.var.pid" | "ui.var.win_title" }[] = [
  { v: "%MS_SELECTED_TEXT%", key: "ui.var.selected_text" },
  { v: "%MS_CLIPBOARD_TEXT%", key: "ui.var.clipboard" },
  { v: "%MS_APP_NAME%", key: "ui.var.app_name" },
  { v: "%MS_PID%", key: "ui.var.pid" },
  { v: "%MS_WIN_NAME%", key: "ui.var.win_title" },
];

/**
 * 动作编辑。切换类型时记住各类型上次的内容（切回来不丢），
 * 记忆按 `memoryKey`（通常是绑定标识）隔离。
 */
export function ActionEditor({ action, onChange, depth = 0, autoPick, unselected = false, onPickerShown }: { action: Action; onChange: (a: Action, coalesce?: string) => void; depth?: number; autoPick?: boolean; unselected?: boolean; onPickerShown?: () => void }) {
  const memory = useRef<Partial<Record<AdvancedAction["type"], AdvancedAction>>>({});
  const [picking, setPicking] = useState(!!autoPick);
  const shownRef = useRef(onPickerShown);
  shownRef.current = onPickerShown;
  useEffect(() => { if (autoPick) shownRef.current?.(); }, []);
  if (!isAdvancedAction(action)) {
    const preset = presetDefinition(action);
    if (isPresetAction(action) && preset) return <PresetCard action={action} preset={preset} onChange={onChange} depth={depth} />;
    return <UnknownActionCard action={action} onChange={onChange} depth={depth} />;
  }
  const switchTo = (tp: AdvancedAction["type"]) => {
    if (tp === action.type) return;
    memory.current[action.type] = action;
    onChange(memory.current[tp] ?? defaultAction(tp));
  };
  /** 选择器里选了别的动作：高级类型走记忆，预置/未知动作直接替换。 */
  const pick = (a: Action) => {
    setPicking(false);
    // 「发送快捷键」带着已录好的按键回来：直接采用，不被记忆里的旧值覆盖
    const configured = isAdvancedAction(a) && JSON.stringify(a) !== JSON.stringify(defaultAction(a.type));
    if (configured) {
      if (a.type !== action.type) memory.current[action.type] = action;
      onChange(a);
    } else if (unselected || !isAdvancedAction(a) || a.type !== action.type) {
      if (isAdvancedAction(a)) {
        memory.current[action.type] = action;
        onChange(memory.current[a.type] ?? a);
      } else {
        onChange(a);
      }
    }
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
      <ActionFields action={action} onChange={onChange} depth={depth} />
    </div>
  );
}

/** 预置动作卡片："名称 · 说明"，可更换或转为高级动作（单向，需确认）。 */
function PresetCard({ action, preset, onChange, depth = 0 }: { action: PresetAction; preset: ActionPreset; onChange: (a: Action, coalesce?: string) => void; depth?: number }) {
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
      {picking && <ActionPicker current={action} depth={depth} initialId={action.id} onPick={(a) => (setPicking(false), onChange(a))} onClose={() => setPicking(false)} />}
    </div>
  );
}

/** 未知动作（来自更新版本）：保留原始 JSON 只读展示，可"更换"成别的动作。 */
function UnknownActionCard({ action, onChange, depth = 0 }: { action: Action; onChange: (a: Action, coalesce?: string) => void; depth?: number }) {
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
      {picking && <ActionPicker depth={depth} onPick={(a) => (setPicking(false), onChange(a))} onClose={() => setPicking(false)} />}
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

function ActionFields({ action, onChange, depth }: { action: AdvancedAction; onChange: (a: Action, coalesce?: string) => void; depth: number }) {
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
      return <MenuFields action={action} onChange={onChange} depth={depth} />;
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

function MenuFields({ action, onChange, depth }: { action: Extract<Action, { type: "menu" }>; onChange: (a: Action, c?: string) => void; depth: number }) {
  // 菜单项没有标识：编号跟着对象走，修改时传给新对象，展开状态才不会串到别的项（撤销后也对得上）
  const ids = useRef(new WeakMap<MenuItem, number>());
  const nextId = useRef(0);
  const idOf = (it: MenuItem) => {
    if (!ids.current.has(it)) ids.current.set(it, nextId.current++);
    return ids.current.get(it)!;
  };
  const [opened, setOpened] = useState<number[]>(() => (action.items.length <= 2 ? action.items.map(idOf) : []));
  const toggle = (id: number) => setOpened((o) => (o.includes(id) ? o.filter((x) => x !== id) : [...o, id]));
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
  const setDividers = (dividers: boolean[]) => setItems(keepIds(withDividers(action.items, dividers), action.items));
  const dividers = action.items.map((it, i) => i > 0 && !!it.divider);
  const moveDivider = (i: number, d: number) => setDividers(dividers.map((on, j) => (j === i ? false : j === i + d ? true : on)));
  const slot = dividerSlot(action.items);
  const add = () => {
    const item: MenuItem = { label: t("ui.action.menu_item", { n: action.items.length + 1 }), action: defaultAction("key_sequence") };
    setOpened([...opened, idOf(item)]);
    setItems([...action.items, item]);
  };
  const move = (i: number, d: number) => {
    const from = [...action.items];
    [from[i], from[i + d]] = [from[i + d], from[i]];
    setItems(keepIds(moveItem(action.items, i, d), from));
  };
  /** 被删的项连同按钮一起消失：焦点先移到下一项的删除按钮，键盘可以接着操作。 */
  const remove = (i: number, el: HTMLElement) => {
    [...(el.closest(".menu-fields")?.querySelectorAll(":scope > .menu-item") ?? [])][i + 1]?.querySelector<HTMLElement>(".danger")?.focus();
    setItems(keepIds(removeItem(action.items, i), action.items.filter((_, j) => j !== i)));
  };
  return (
    <div className="fields menu-fields">
      {action.items.length === 0 && <p className="muted">{t("ui.action.menu_empty")}</p>}
      {action.items.map((it, i) => {
        const id = idOf(it);
        const open = opened.includes(id);
        return (
          <Fragment key={id}>
          {dividers[i] && (
            <div className="menu-divider" role="group" aria-label={t("ui.action.divider")}>
              <span>{t("ui.action.divider")}</span>
              <span className="menu-item-tools">
                <button type="button" className="icon-btn" aria-label={t("ui.action.move_up")} disabled={i === 1 || dividers[i - 1]} onClick={() => moveDivider(i, -1)}>
                  ↑
                </button>
                <button type="button" className="icon-btn" aria-label={t("ui.action.move_down")} disabled={i === action.items.length - 1 || dividers[i + 1]} onClick={() => moveDivider(i, 1)}>
                  ↓
                </button>
                <button type="button" className="icon-btn danger" aria-label={t("ui.action.delete_divider")} onClick={() => setDividers(dividers.map((on, j) => on && j !== i))}>
                  ×
                </button>
              </span>
            </div>
          )}
          <div className="menu-item">
            <div className="menu-item-head">
              {/* 箭头只给鼠标用；键盘和读屏用下面的动作行，免得同一件事停两次 */}
              <button type="button" className="icon-btn menu-item-arrow" tabIndex={-1} aria-hidden="true" onClick={() => toggle(id)}>
                <svg className={open ? "open" : ""} width="14" height="14" viewBox="0 0 16 16"><path className="ico-line" d="m6 3 5 5-5 5" /></svg>
              </button>
              <MenuIconButton item={it} onChange={(icon) => update(i, { icon })} />
              <input
                value={it.label}
                placeholder={t("ui.action.menu_item_ph")}
                onChange={(e) => update(i, { label: e.target.value }, `menu-label-${i}`)}
              />
              <span className="menu-item-tools">
                <button type="button" className="icon-btn" aria-label={t("ui.action.move_up")} disabled={i === 0} onClick={() => move(i, -1)}>
                  ↑
                </button>
                <button type="button" className="icon-btn" aria-label={t("ui.action.move_down")} disabled={i === action.items.length - 1} onClick={() => move(i, 1)}>
                  ↓
                </button>
                <button type="button" className="icon-btn danger" aria-label={t("ui.action.delete_item")} onClick={(e) => remove(i, e.currentTarget)}>
                  ×
                </button>
              </span>
            </div>
            <button type="button" className="menu-item-action" aria-expanded={open} data-tip={actionDetail(it.action)?.tip} onClick={() => toggle(id)}>
              <span className="sr-only">{it.label} </span>
              <MenuItemAction action={it.action} />
            </button>
            <div className="menu-item-body" hidden={!open}>
              <ActionEditor action={it.action} depth={depth + 1} onChange={(a, c) => update(i, { action: a }, c && `menu-${i}-${c}`)} />
            </div>
          </div>
          </Fragment>
        );
      })}
      <div className="btn-row">
        <button type="button" className="btn small" onClick={add}>
          {t("ui.action.add_menu_item")}
        </button>
        <button type="button" className="btn small" disabled={slot < 0} onClick={() => setDividers(dividers.map((on, j) => on || j === slot))}>
          {t("ui.action.add_divider")}
        </button>
      </div>
    </div>
  );
}
