import { Fragment, useEffect, useMemo, useRef, useState } from "react";
import type { Action, ActionPreset } from "../types";
import {
  ADVANCED_PICKS,
  CATEGORY_ORDER,
  cleanPresetParams,
  findPreset,
  pickerInitial,
  presetName,
  presetKeys,
  presetDescription,
  visibleParams,
  matchAdvancedPick,
  missingRequiredParams,
  openPresets,
  pickerNav,
  presetParamValues,
  paramChoices,
  presetParamDisplay,
  baseDescription,
  defaultPrompt,
  presetParamRequired,
  presetPlatformStatus,
  presetStatusReason,
  rememberCategory,
  visiblePresets,
  type PickerCategory,
} from "../actions";
import { defaultAction } from "../gesture";
import { currentLang, displayName, t, type MsgKey } from "../i18n";
import { api, errText, type Msg } from "../api";
import { LaunchAppPicker, Modal } from "./Dialogs";
import { Combo } from "./Combo";
import { LlmEngine, LlmRow } from "./LlmDialog";
import { currentPlatform, has } from "../platform";
import { Caps, KeysInput } from "./KeysInput";
import { QuickIcon } from "./Icons";

/**
 * 动作选择器：按"我想做什么"选动作。搜索框自动聚焦；
 * 上下键移动、回车确认、Esc 关闭。三栏大小固定：分类、动作列表、当前动作的说明和配置。
 */
export function ActionPicker({
  current,
  depth = 0,
  initialId,
  onPick,
  onClose,
}: {
  /** 当前动作：是同 id 的预置动作时，参数表单预填现有值。 */
  current?: Action;
  /** 弹出菜单里不能再嵌套弹出菜单（depth > 0 时"高级"隐藏 menu）。 */
  depth?: number;
  /** 打开时选中某个动作，并把焦点放进它的配置（"更换"流程用）。 */
  initialId?: string;
  onPick: (a: Action) => void;
  onClose: () => void;
}) {
  const initial = pickerInitial(current, initialId);
  const [q, setQ] = useState("");
  const [cat, setCat] = useState<PickerCategory>(initial.category);
  const [active, setActive] = useState(initial.active);
  /** 列表上面那排按钮打开的配置：发送快捷键，或某个“打开”动作；为空时右栏显示列表里选中的动作。 */
  const [quick, setQuick] = useState<string | null>(null);
  /** 各动作改过的参数，换到别的动作再回来还在。 */
  const [edits, setEdits] = useState<Record<string, Record<string, string>>>({});
  const [announce, setAnnounce] = useState("");
  const [formError, setFormError] = useState("");
  const [submitting, setSubmitting] = useState(false);
  /** 必填提示等用户改过参数或按回车确认之后再显示，刚打开时不报错。 */
  const [tried, setTried] = useState(false);
  /** 「发送快捷键」：就地录制一个组合键，选用后即按键序列动作。 */
  const customOpen = quick === SEND_KEYS;
  const [customKeys, setCustomKeys] = useState<string>(() => {
    const keys = current?.type === "key_sequence" ? current.keys : undefined;
    return typeof keys === "string" ? keys : "";
  });
  const [customError, setCustomError] = useState("");
  const submission = useRef<{ id: string } | null>(null);
  const listRef = useRef<HTMLUListElement>(null);
  const bodyRef = useRef<HTMLDivElement>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  // 首次挂载（含 initialId）不重置分类/表单
  const mounted = useRef(false);

  // 发送按键由上方「发送快捷键」就地录制，不再单列一行（避免选中后按键为空）
  const advanced = useMemo(() => ADVANCED_PICKS.filter((a) => a.type !== "key_sequence" && (a.type !== "lua" || has("lua")) && !(depth > 0 && a.type === "menu")), [depth]);
  const presets = useMemo(() => visiblePresets(cat, q), [cat, q]);
  const searching = q.trim() !== "";
  const advancedVisible = searching
    ? advanced.filter((a) => matchAdvancedPick(a.nameKey, a.descKey, q))
    : cat === "advanced" ? advanced : [];
  const rowCount = presets.length + advancedVisible.length;
  const selectable = useMemo(() => {
    return [...presets.map((p) => presetPlatformStatus(p) === "implemented"), ...advancedVisible.map(() => true)];
  }, [presets, advancedVisible]);
  const activeRow = Math.min(active, Math.max(0, rowCount - 1));
  const quickPreset = quick && !customOpen ? findPreset(quick) : undefined;
  const shownPreset = customOpen ? undefined : quickPreset ?? presets[activeRow];
  const shownAdvanced = quick ? undefined : advancedVisible[activeRow - presets.length];
  const blocked = shownPreset && presetPlatformStatus(shownPreset) !== "implemented" ? shownPreset : undefined;
  const formPreset = shownPreset && !blocked && shownPreset.params.length ? shownPreset : undefined;
  const values = shownPreset ? edits[shownPreset.id] ?? presetParamValues(shownPreset, current) : {};
  const missing = formPreset ? missingRequiredParams(formPreset, values) : [];

  const invalidateValidation = () => {
    submission.current = null;
    setSubmitting(false);
    setFormError("");
  };
  /** 换右栏显示的内容：`id` 是上面那排按钮打开的配置，为空则回到列表里选中的动作。 */
  const show = (id: string | null) => {
    invalidateValidation();
    setQuick(id);
    setTried(false);
    setCustomError("");
  };
  const opened = (name: string) => setAnnounce(t("ui.actpick.form_opened", { name }));
  // 「打开」类：和发送快捷键并排固定一行；「打开」分类本身已经列出，搜索时按搜索结果走
  const quickOpen = openPresets();
  const openVisible = !searching && cat !== "open" && quickOpen.length > 0;
  const customVisible = !searching || matchAdvancedPick("ui.actpick.send_keys", "ui.actpick.send_keys_desc", q) || matchAdvancedPick("action.key_sequence", "ui.actpick.adv_key_sequence", q);
  const openCustom = () => {
    show(SEND_KEYS);
    opened(t("ui.actpick.send_keys"));
  };
  const applyCustom = async () => {
    const keys = customKeys.trim();
    if (!keys) return;
    const error = await api.validateKeys(keys);
    if (error) {
      setCustomError(error);
      return;
    }
    onPick({ type: "key_sequence", keys });
  };
  const closePicker = () => {
    invalidateValidation();
    onClose();
  };

  // 打开时显式聚焦搜索框（不依赖 Modal 的默认聚焦）
  useEffect(() => {
    searchRef.current?.focus();
    return () => { submission.current = null; };
  }, []);

  // 换分类或改搜索词时回到第一行（跳过首次挂载）
  useEffect(() => {
    if (!mounted.current) {
      mounted.current = true;
      return;
    }
    setActive(0);
    show(null);
  }, [cat, q]);

  // 高亮行滚动到可见
  useEffect(() => {
    listRef.current?.querySelector(`#actpick-opt-${activeRow}`)?.scrollIntoView({ block: "nearest" });
  }, [activeRow, cat, q]);

  const announceBlocked = (p: ActionPreset) => {
    const reason = presetStatusReason(p);
    setAnnounce(reason ? t(reason) : t("preset.status.unknown"));
  };

  const applyForm = async (p: ActionPreset) => {
    if (submission.current?.id === p.id) return;
    const missing = missingRequiredParams(p, values);
    if (missing.length) {
      setTried(true);
      // 校验不通过：就地提示并聚焦第一个缺项
      const first = missing[0];
      const el = bodyRef.current?.querySelector<HTMLElement>(`[data-param="${first}"]`);
      el?.focus();
      return;
    }
    const params = cleanPresetParams(p, values);
    const attempt = { id: p.id };
    submission.current = attempt;
    setSubmitting(true);
    setFormError("");
    try {
      await api.validatePreset(p.id, params, currentLang());
    } catch (error) {
      if (submission.current !== attempt) return;
      submission.current = null;
      setSubmitting(false);
      setFormError(errText(error));
      const param = error && typeof error === "object" && "params" in error ? (error as Msg).params?.param : undefined;
      if (param) Array.from(bodyRef.current?.querySelectorAll<HTMLElement>("[data-param]") ?? []).find((el) => el.dataset.param === param)?.focus();
      return;
    }
    // 换表单、修改输入或关闭后，晚到的校验结果不能再选用旧动作。
    if (submission.current !== attempt) return;
    setSubmitting(false);
    onPick({ type: "preset", id: p.id, ...(p.params.length ? { params } : {}) });
  };

  /** 点一行：无参数的动作直接选中，其他的在右栏显示配置。 */
  const activate = (index: number) => {
    setActive(index);
    show(null);
    const p = presets[index];
    if (!p) return pickAdvanced(index);
    if (presetPlatformStatus(p) !== "implemented") return announceBlocked(p);
    if (!p.params.length) return void applyForm(p);
    opened(presetName(p));
    // 有必填的空着，直接放好光标
    setFocusMissing((n) => n + 1);
  };
  const pickAdvanced = (index: number) => {
    const adv = advancedVisible[index - presets.length];
    if (adv) { invalidateValidation(); onPick(defaultAction(adv.type)); }
  };
  const confirm = () => {
    if (customOpen) void applyCustom();
    else if (blocked) announceBlocked(blocked);
    else if (shownPreset) void applyForm(shownPreset);
    else pickAdvanced(activeRow);
  };
  /** Esc：先收起上面那排按钮打开的配置，或从右栏回到搜索框；都没有才关闭窗口。 */
  const back = () => {
    if (!quick && !(document.activeElement as HTMLElement | null)?.closest(".act-pane")) return false;
    show(null);
    searchRef.current?.focus();
    return true;
  };

  const onKeyDown = (e: React.KeyboardEvent) => {
    // 输入法选词时的按键不归这里管
    if (e.nativeEvent.isComposing) return;
    const target = e.target as HTMLElement;
    const inForm = !!target.closest(".act-form");
    if (e.key === "Escape") {
      e.stopPropagation();
      if (!back()) closePicker();
      return;
    }
    if (e.key === "Enter") {
      if (inForm && target.closest(".act-custom-form")) {
        if (target.tagName === "INPUT") {
          e.preventDefault();
          void applyCustom();
        }
        return;
      }
      if (inForm) {
        if (target.tagName === "TEXTAREA") {
          if ((e.ctrlKey || e.metaKey) && formPreset) {
            e.preventDefault();
            applyForm(formPreset);
          }
          return;
        }
        if (target.tagName === "SELECT") return;
        if (target.tagName === "INPUT") {
          e.preventDefault();
          if (formPreset) applyForm(formPreset);
          return;
        }
        return;
      }
      // 搜索框、列表里的回车：选用右栏正在显示的动作
      if (target === searchRef.current || target.closest(".act-list")) {
        e.preventDefault();
        confirm();
      }
      return;
    }
    if (target !== searchRef.current && target !== listRef.current && !target.closest(".act-list")) return;
    const next = pickerNav(activeRow, rowCount, e.key, selectable);
    if (next !== null && next !== activeRow) {
      e.preventDefault();
      show(null);
      setActive(next);
      setAnnounce("");
    }
  };

  // “更换”和上面那排按钮：焦点放进配置的第一个输入
  useEffect(() => {
    if (initialId || (quick && !customOpen)) bodyRef.current?.querySelector<HTMLElement>('.act-pane [data-param]:not([role="radio"]), .act-pane [role="radio"][aria-checked="true"]')?.focus();
  }, [quick]);
  const [focusMissing, setFocusMissing] = useState(0);
  useEffect(() => {
    if (focusMissing && missing.length) bodyRef.current?.querySelector<HTMLElement>(`[data-param="${missing[0]}"]`)?.focus();
  }, [focusMissing]);

  const isOn = (index: number) => !quick && index === activeRow;
  const heading = customOpen ? t("ui.actpick.send_keys") : shownPreset ? presetName(shownPreset) : shownAdvanced ? t(shownAdvanced.nameKey) : "";
  const description = customOpen ? t("ui.actpick.send_keys_desc") : shownPreset ? presetDescription(shownPreset) : shownAdvanced ? t(shownAdvanced.descKey) : "";
  const blockedReason = blocked && presetStatusReason(blocked);
  const confirmDisabled = customOpen ? !customKeys.trim() : submitting || missing.length > 0 || !!blocked || !(shownPreset || shownAdvanced);
  // “截图”分类：每行写一句区别，按谁做的分两组
  const explained = cat === "capture" && !searching;
  const own = (p: ActionPreset) => { const impl = p[currentPlatform()]; return impl.status === "implemented" && impl.value.type === "native"; };
  const grouped = explained && presets.some(own);
  const change = (patch: Record<string, string>) => {
    if (!formPreset) return;
    invalidateValidation();
    setTried(true);
    setEdits((old) => ({ ...old, [formPreset.id]: { ...values, ...old[formPreset.id], ...patch } }));
  };
  const field = (param: ActionPreset["params"][number]) => {
    if (param.kind.type === "prompt") return <PromptField key={param.name} param={param} task={formPreset!.params.find((p) => p.name === "task")!} values={values} showRequired={tried} onChange={change} />;
    // 和“具体要求”画在一起
    if (param.name === "task" && formPreset!.params.some((p) => p.kind.type === "prompt")) return null;
    return <ParamField key={param.name} param={param} value={values[param.name] ?? ""} showRequired={tried} onChange={(v) => change({ [param.name]: v })} />;
  };
  const params = formPreset ? visibleParams(formPreset, values) : [];
  const folded = params.filter((param) => FOLDED[formPreset!.id]?.names.includes(param.name));

  return (
    <Modal
      title={t("ui.actpick.title")}
      onClose={closePicker}
      className="act-modal"
      onEscape={back}
      head={
        <input
          ref={searchRef}
          className="search"
          type="search"
          role="combobox"
          aria-expanded="true"
          aria-controls="actpick-list"
          aria-activedescendant={rowCount > 0 ? `actpick-opt-${activeRow}` : undefined}
          aria-label={t("ui.actpick.search_ph")}
          placeholder={t("ui.actpick.search_ph")}
          value={q}
          onChange={(e) => { invalidateValidation(); setQ(e.target.value); }}
          onKeyDown={onKeyDown}
        />
      }
    >
      <div ref={bodyRef} className="act-pick" onKeyDown={onKeyDown}>
        <div className="act-cats" role="group" aria-label={t("ui.actpick.cat_aria")}>
          {CATEGORY_ORDER.filter((c) => c !== "fun" || has("fun")).map((c) => (
            <button
              key={c}
              type="button"
              aria-pressed={!searching && cat === c}
              data-label={t(categoryKey(c))}
              className={`act-cat ${!searching && cat === c ? "on" : ""}`}
              onClick={() => { invalidateValidation(); setQ(""); setCat(c); rememberCategory(c); }}
            >
              {t(categoryKey(c))}
            </button>
          ))}
        </div>
        <div className="act-mid">
          <div className="act-quick">
            {customVisible && (
              <button
                type="button"
                className={`act-quick-btn act-custom-head ${customOpen ? "on" : ""}`}
                aria-pressed={customOpen}
                title={t("ui.actpick.send_keys_desc")}
                onClick={() => (customOpen ? show(null) : openCustom())}
              >
                <QuickIcon kind="keys" />{t("ui.actpick.send_keys")}
              </button>
            )}
            {openVisible && quickOpen.map((p) => (
              <button
                key={p.id}
                type="button"
                className={`act-quick-btn ${quick === p.id ? "on" : ""}`}
                aria-pressed={quick === p.id}
                disabled={presetPlatformStatus(p) !== "implemented"}
                title={presetName(p)}
                onClick={() => { if (quick === p.id) return show(null); show(p.id); opened(presetName(p)); }}
              >
                {t(`ui.actpick.${p.id.replace(".", "_")}` as MsgKey)}
              </button>
            ))}
            <span className="act-search-hint muted" aria-live="polite">{searching && t("ui.actpick.search_all_cats")}</span>
          </div>
          <ul ref={listRef} id="actpick-list" className="act-list" role="listbox" tabIndex={0} aria-label={t("ui.actpick.list_aria")}>
            {presets.map((p, i) => {
              const status = presetPlatformStatus(p);
              const reason = presetStatusReason(p);
              const head = grouped && (i === 0 || own(p) !== own(presets[i - 1])) && <li className="act-group" role="presentation">{t(own(p) ? "ui.actpick.group_own" : "ui.actpick.group_system")}</li>;
              return (
                <Fragment key={p.id}>
                {head}
                <li id={`actpick-opt-${i}`} className={isOn(i) ? "on" : ""} role="option" aria-selected={isOn(i)}>
                  <button type="button" tabIndex={-1} disabled={status !== "implemented"} onClick={() => activate(i)}>
                    {explained
                      ? <span className="act-text"><span className="act-name">{presetName(p)}</span><small>{difference(p)}</small></span>
                      : <span className="act-name">{presetName(p)}{p.params.length ? "…" : ""}</span>}
                    {status === "implemented" && presetKeys(p) && <Caps keys={presetKeys(p)!} compact />}
                    {status !== "implemented" && <span className="act-desc">{status === "pending" ? t("ui.actpick.soon") : reason && t(reason)}</span>}
                  </button>
                </li>
                </Fragment>
              );
            })}
            {advancedVisible.length > 0 && searching && <li className="act-group" role="presentation">{t("ui.actpick.cat_advanced")}</li>}
            {advancedVisible.map((a, j) => {
              const i = presets.length + j;
              return (
                <li key={a.type} id={`actpick-opt-${i}`} className={isOn(i) ? "on" : ""} role="option" aria-selected={isOn(i)}>
                  <button type="button" tabIndex={-1} onClick={() => activate(i)}>
                    <span className="act-name">{t(a.nameKey)}</span>
                  </button>
                </li>
              );
            })}
            {rowCount === 0 && !customVisible && <li className="muted act-none">{t("ui.actpick.no_match")}</li>}
          </ul>
        </div>
        <section className={`act-pane ${customOpen || formPreset ? "act-form" : ""} ${customOpen ? "act-custom-form" : ""}`} aria-label={heading || undefined}>
          <div className="act-pane-body">
            {heading && <h3>{heading}</h3>}
            {description && <p className="act-detail muted">{description}</p>}
            {blocked && <p className="field-warn">{blockedReason ? t(blockedReason) : t("ui.actpick.soon")}</p>}
            {customOpen && (
              <div className="field">
                <KeysInput single value={customKeys} onChange={(v) => { setCustomKeys(v); setCustomError(""); }} />
                <p className="field-help">{t("ui.actpick.send_keys_hint")}</p>
              </div>
            )}
            {params.filter((param) => !folded.includes(param)).map(field)}
            {folded.length > 0 && (
              <details className="act-more" key={formPreset!.id} onToggle={(e) => e.currentTarget.open && e.currentTarget.scrollIntoView({ block: "nearest" })}>
                <summary>
                  {t(FOLDED[formPreset!.id].label)}
                  <span>{FOLDED[formPreset!.id].summary.map((name) => presetParamDisplay(formPreset!, name, values[name])).join(" · ")}</span>
                </summary>
                {folded.map((param) => (
                  <Fragment key={param.name}>
                    {field(param)}
                    {param.name === "service" && values.engine === "ocr_llm" && <p className="field-help">{t("ui.actpick.llm_translates")}</p>}
                  </Fragment>
                ))}
              </details>
            )}
          </div>
          <div className="act-form-foot">
            {/* 出错写在按钮上面，不用滚动就能看到；缺项写在那个字段下面 */}
            {customOpen && customError && <p className="field-error" role="alert">{customError}</p>}
            {formError && <p className="field-error" role="alert">{formError}</p>}
            <button type="button" className="btn" onClick={closePicker}>{t("common.cancel")}</button>
            <button type="button" className="btn primary" disabled={confirmDisabled} onClick={confirm}>{t("ui.actpick.apply")}</button>
          </div>
        </section>
        <div aria-live="polite" className="sr-only">{announce}</div>
      </div>
    </Modal>
  );
}

function categoryKey(c: PickerCategory): MsgKey {
  return (c === "advanced" ? "ui.actpick.cat_advanced" : c === "common" ? "preset.category.common" : `preset.category.${c}`) as MsgKey;
}

/** 列表里名称下面的一句区别，不带句尾的句号。 */
const difference = (p: ActionPreset) => baseDescription(p).replace(/[\u3002.]$/, "");

/** “发送快捷键”的配置。 */
const SEND_KEYS = "keys";

/** 平时用不着改的参数收在一行里，右边显示当前值。 */
const FOLDED: Record<string, { label: MsgKey; names: string[]; summary: string[] }> = {
  "capture.ocr": { label: "ui.actpick.translate_search", names: ["service", "target_language", "search_engine"], summary: ["service", "search_engine"] },
};

/** 右栏里一排分段按钮、下拉框里一项文字能用的宽度。 */
const SEGMENTED_WIDTH = 300;
const COMBO_WIDTH = 250;

/** 估算一段文字的宽度（12.5px 字号）：全角字约 13px，其他约 7px。 */
const textWidth = (s: string) => Array.from(s).reduce((w, c) => w + (/[\u1100-\u11ff\u2e80-\u9fff\uac00-\ud7af\uf900-\ufaff\uff00-\uff60]/.test(c) ? 13 : 7), 0);

/**
 * 单选参数：有说明（词条 `<选项词条>_help`）的竖着排；三项以内、一排放得下的用分段按钮；
 * 其余用可以输入匹配的下拉框，长得下拉框也放不下的句子才竖着排。
 */
function ChoiceInput({ param, choices, label, value, onChange }: { param: ActionPreset["params"][number]; choices: { value: string; label_key: string }[]; label: string; value: string; onChange: (v: string) => void }) {
  const items = choices.map((c) => ({ value: c.value, label: t(c.label_key as MsgKey), help: displayName("", `${c.label_key}_help`) }));
  const plain = !items.some((x) => x.help);
  const segmented = plain && items.length <= 3 && items.reduce((w, x) => w + textWidth(x.label) + 16, 0) <= SEGMENTED_WIDTH;
  if (plain && !segmented && items.every((x) => textWidth(x.label) <= COMBO_WIDTH)) {
    return <Combo label={label} param={param.name} value={value} items={items.map((x) => ({ id: x.value, label: x.label }))} onPick={onChange} />;
  }
  const radio = (x: (typeof items)[number], body: React.ReactNode) => (
    <button key={x.value} type="button" role="radio" aria-checked={value === x.value} tabIndex={value === x.value ? 0 : -1} className={value === x.value ? "on" : ""} data-param={param.name} onClick={() => onChange(x.value)}>{body}</button>
  );
  // 方向键换选项，焦点跟着走
  const onKeyDown = (e: React.KeyboardEvent) => {
    const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
    const next = step && items[items.findIndex((x) => x.value === value) + step];
    if (!step) return;
    e.preventDefault();
    if (!next) return;
    onChange(next.value);
    e.currentTarget.querySelectorAll<HTMLElement>("[role=radio]")[items.indexOf(next)]?.focus();
  };
  const group = { role: "radiogroup", "aria-labelledby": `param-label-${param.name}`, onKeyDown };
  if (segmented) return <div className="segmented fill" {...group}>{items.map((x) => radio(x, x.label))}</div>;
  const card = (x: (typeof items)[number], line?: React.ReactNode, action?: React.ReactNode) => (
    <div key={x.value} className={`radio-card ${value === x.value ? "on" : ""}`}>
      {radio(x, <span><b>{x.label}</b>{(line || x.help) && <small>{line || x.help}</small>}</span>)}
      {action}
    </div>
  );
  return (
    <div className="radio-cards" {...group}>
      {items.map((x) => x.value === "ocr_llm" ? <LlmEngine key={x.value} value={value} onChange={onChange}>{(line, action) => card(x, line, action)}</LlmEngine> : card(x))}
    </div>
  );
}

/** 交给大模型的要求：点一个常用要求，文字可以再改。换来换去时，各要求改过的文字都留着。 */
function PromptField({ param, task, values, showRequired, onChange }: { param: ActionPreset["params"][number]; task: ActionPreset["params"][number]; values: Record<string, string>; showRequired: boolean; onChange: (patch: Record<string, string>) => void }) {
  const text = values[param.name] ?? "";
  const draft = (id: string) => `${param.name}/${id}`;
  const pick = (id: string) => onChange({ task: id, [draft(values.task)]: text, [param.name]: values[draft(id)] ?? defaultPrompt(id) });
  return (
    <div className="field">
      <span className="field-label" id="param-label-task">{t(task.label_key as MsgKey)}</span>
      <div className="act-chips" role="group" aria-labelledby="param-label-task">
        {task.kind.type === "choice" && task.kind.choices.map((c) => (
          <button key={c.value} type="button" className={values.task === c.value ? "on" : ""} aria-pressed={values.task === c.value} data-param="task" onClick={() => c.value !== values.task && pick(c.value)}>{t(c.label_key as MsgKey)}</button>
        ))}
      </div>
      <textarea rows={3} aria-label={t(param.label_key as MsgKey)} value={text} aria-required aria-invalid={!text.trim()} data-param={param.name} onChange={(e) => onChange({ [param.name]: e.target.value })} />
      <div className="act-prompt-foot">
        {!text.trim() && showRequired && <span className="field-error">{t("ui.actpick.required")}</span>}
        {text.trim() !== defaultPrompt(values.task) && <button type="button" className="link" onClick={() => onChange({ [param.name]: defaultPrompt(values.task) })}>{t("ui.actpick.prompt_reset")}</button>}
      </div>
    </div>
  );
}

/** 按参数类型渲染表单字段；路径带"浏览"，程序带"浏览/点选窗口"。 */
function ParamField({ param, value, showRequired, onChange }: { param: ActionPreset["params"][number]; value: string; showRequired: boolean; onChange: (v: string) => void }) {
  const inputRef = useRef<HTMLInputElement>(null);
  const [listOpen, setListOpen] = useState(false);
  const label = t(param.label_key as MsgKey);
  const selectionLabel = `{${t("ui.var.selected_text")}}`;
  const customUrl = param.label_key === "preset.param.search_url";
  const displayValue = customUrl ? value.replaceAll("%MS_SELECTED_TEXT%", selectionLabel) : value;
  const required = presetParamRequired(param);
  const placeholder = currentPlatform() === "macos" && param.label_key === "preset.param.snip_folder"
    ? "~/Pictures/Mousetroke" : displayName("", `${param.label_key}_ph`) || undefined;
  const help = displayName("", `${param.label_key}_help`);
  const empty = required && !(param.kind.type === "multiline_text" ? value : value.trim());
  const error = empty && showRequired ? <span className="field-error">{t("ui.actpick.required")}</span> : null;
  switch (param.kind.type) {
    case "number":
      return (
        <div className="field">
          <label className="field-label" htmlFor={`param-${param.name}`}>{label}</label>
          <input
            id={`param-${param.name}`}
            type="number"
            min={param.kind.min}
            max={param.kind.max}
            step={param.kind.step}
            value={value}
            aria-required={required}
            aria-invalid={empty}
            data-param={param.name}
            onChange={(e) => onChange(e.target.value)}
          />
          {error}
        </div>
      );
    case "choice":
      return (
        <div className="field">
          <span className="field-label" id={`param-label-${param.name}`}>{label}</span>
          <ChoiceInput param={param} choices={paramChoices(param, value)} label={label} value={value} onChange={onChange} />
        </div>
      );
    case "multiline_text":
      return (
        <div className="field">
          <label className="field-label" htmlFor={`param-${param.name}`}>{label}</label>
          <textarea
            id={`param-${param.name}`}
            rows={3}
            value={value}
            spellCheck={false}
            aria-required={required}
            aria-invalid={empty}
            data-param={param.name}
            onChange={(e) => onChange(e.target.value)}
          />
          {error}
        </div>
      );
    case "path":
      return (
        <div className="field">
          <label className="field-label" htmlFor={`param-${param.name}`}>{label}</label>
          <div className="input-row">
            <input
              id={`param-${param.name}`}
              value={value}
              placeholder={placeholder}
              spellCheck={false}
              aria-required={required}
              aria-invalid={empty}
              data-param={param.name}
              onChange={(e) => onChange(e.target.value)}
            />
            <button
              type="button"
              className="btn small"
              onClick={async () => {
                const p = param.kind.type === "path" && param.kind.kind === "folder" ? await api.pickFolder(label) : await api.pickFile("any", false, label);
                if (p) onChange(p);
              }}
            >
              {t("common.browse")}
            </button>
          </div>
          {help && <p className="field-help">{help}</p>}
          {error}
        </div>
      );
    case "app":
      return (
        <div className="field">
          <label className="field-label" htmlFor={`param-${param.name}`}>{label}</label>
          <div className="input-row">
            <input
              id={`param-${param.name}`}
              value={value}
              spellCheck={false}
              aria-required={required}
              aria-invalid={empty}
              data-param={param.name}
              onChange={(e) => onChange(e.target.value)}
            />
            <button type="button" className="btn small" onClick={() => setListOpen(true)}>
              {t("ui.picker.from_list")}
            </button>
          </div>
          {listOpen && <LaunchAppPicker onPick={onChange} onClose={() => setListOpen(false)} />}
          {error}
        </div>
      );
    case "llm":
      return <div className="field"><span className="field-label">{label}</span><LlmRow /></div>;
    case "elevate":
      // 只有 Windows 能提权
      return !has("elevate") ? null : (
        <label className="check">
          <input type="checkbox" checked={value === "true"} data-param={param.name} onChange={(e) => onChange(e.target.checked ? "true" : "false")} />
          {label}
        </label>
      );
    default:
      // text / url
      return (
        <div className="field">
          <label className="field-label" htmlFor={`param-${param.name}`}>{label}</label>
          <input
            ref={inputRef}
            id={`param-${param.name}`}
            value={displayValue}
            spellCheck={false}
            aria-required={required}
            aria-invalid={empty}
            data-param={param.name}
            onChange={(e) => onChange(customUrl ? e.target.value.replaceAll(selectionLabel, "%MS_SELECTED_TEXT%") : e.target.value)}
          />
          {customUrl && <div className="field-help">
            <p>{t("ui.actpick.selected_text_hint", { selection: selectionLabel })}</p>
            <button type="button" className="chip chip-var" onClick={() => {
              const el = inputRef.current;
              const start = el?.selectionStart ?? displayValue.length, end = el?.selectionEnd ?? start;
              const variable = selectionLabel;
              onChange((displayValue.slice(0, start) + variable + displayValue.slice(end)).replaceAll(selectionLabel, "%MS_SELECTED_TEXT%"));
              requestAnimationFrame(() => { el?.focus(); el?.setSelectionRange(start + variable.length, start + variable.length); });
            }}>{t("ui.actpick.insert_selected_text")}</button>
          </div>}
          {error}
        </div>
      );
  }
}
