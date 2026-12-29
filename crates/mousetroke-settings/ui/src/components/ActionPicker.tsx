import { useEffect, useMemo, useRef, useState } from "react";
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
  presetParamRequired,
  presetPickResult,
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
import { LlmEngine } from "./LlmDialog";
import { has } from "../platform";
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
  /** 打开时直接展开某个带参数动作的表单（测试与"更换"流程用）。 */
  initialId?: string;
  onPick: (a: Action) => void;
  onClose: () => void;
}) {
  const initial = pickerInitial(current, initialId);
  const [q, setQ] = useState("");
  const [cat, setCat] = useState<PickerCategory>(initial.category);
  const [active, setActive] = useState(initial.active);
  const [formId, setFormId] = useState<string | null>(initialId && initial.preset?.params.length ? initial.preset.id : null);
  const [values, setValues] = useState<Record<string, string>>(() => initial.preset ? presetParamValues(initial.preset, current) : {});
  const [announce, setAnnounce] = useState("");
  const [formError, setFormError] = useState("");
  const [submitting, setSubmitting] = useState(false);
  /** 必填提示等用户改过参数或按回车确认之后再显示，刚打开时不报错。 */
  const [tried, setTried] = useState(false);
  /** 「发送快捷键」：就地录制一个组合键，选用后即按键序列动作。 */
  const [customOpen, setCustomOpen] = useState(false);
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
  const advanced = useMemo(() => ADVANCED_PICKS.filter((a) => a.type !== "key_sequence" && (a.type !== "menu" || has("menu")) && (a.type !== "lua" || has("lua")) && !(depth > 0 && a.type === "menu")), [depth]);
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
  const formPreset = formId ? findPreset(formId) : undefined;
  const missing = formPreset ? missingRequiredParams(formPreset, values) : [];

  const invalidateValidation = () => {
    submission.current = null;
    setSubmitting(false);
    setFormError("");
  };
  const closeForm = () => {
    invalidateValidation();
    setFormId(null);
    setValues({});
    setTried(false);
    setCustomOpen(false);
    setCustomError("");
  };
  // 「打开」类：和发送快捷键并排固定一行；「打开」分类本身已经列出，搜索时按搜索结果走
  const quickOpen = openPresets();
  const openVisible = !searching && cat !== "open" && quickOpen.length > 0;
  const customVisible = !searching || matchAdvancedPick("ui.actpick.send_keys", "ui.actpick.send_keys_desc", q) || matchAdvancedPick("action.key_sequence", "ui.actpick.adv_key_sequence", q);
  const openCustom = () => {
    closeForm();
    setCustomOpen(true);
    setAnnounce(t("ui.actpick.form_opened", { name: t("ui.actpick.send_keys") }));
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

  // 换分类或改搜索词时回到第一行，收起参数表单（跳过首次挂载）
  useEffect(() => {
    if (!mounted.current) {
      mounted.current = true;
      return;
    }
    setActive(0);
    closeForm();
  }, [cat, q]);

  // 高亮行滚动到可见
  useEffect(() => {
    listRef.current?.querySelector(`#actpick-opt-${activeRow}`)?.scrollIntoView({ block: "nearest" });
  }, [activeRow, cat, q]);

  const openForm = (p: ActionPreset) => {
    invalidateValidation();
    setCustomOpen(false);
    setCustomError("");
    setTried(false);
    const base = presetParamValues(p, current);
    setFormId(p.id);
    setValues(base);
    setAnnounce(t("ui.actpick.form_opened", { name: presetName(p) }));
  };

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

  /** 确认一行：无参数的动作直接选中；带参数的展开表单，再按一次回车/点"选用"确认。 */
  const activate = (index: number) => {
    setActive(index);
    if (index < presets.length) {
      const p = presets[index];
      switch (presetPickResult(p, formId === p.id, values)) {
        case "pick":
          if (formId) closeForm();
          applyForm(p);
          break;
        case "form":
          openForm(p);
          break;
        case "apply-form":
          applyForm(p);
          break;
        case "invalid":
          setFormId(p.id);
          applyForm(p);
          break;
        case "blocked":
          announceBlocked(p);
          break;
      }
    } else {
      const adv = advancedVisible[index - presets.length];
      if (adv) { invalidateValidation(); onPick(defaultAction(adv.type)); }
    }
  };

  const onKeyDown = (e: React.KeyboardEvent) => {
    const target = e.target as HTMLElement;
    const inForm = !!target.closest(".act-form");
    if (e.key === "Escape") {
      e.stopPropagation();
      // 有展开的表单时先收起表单并把焦点回到搜索框；没有表单时才关闭
      if (formId || customOpen) {
        closeForm();
        searchRef.current?.focus();
      } else {
        closePicker();
      }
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
      // 搜索框/列表区域的回车：表单打开时提交表单（避免误选高亮行），否则激活高亮行
      if (target === searchRef.current || target === listRef.current) {
        e.preventDefault();
        if (formPreset) applyForm(formPreset);
        else activate(activeRow);
      }
      return;
    }
    // 参数表单内的多行文字框里上下键是编辑文本；choice 的 radiogroup 用左右键切换
    if (inForm && (target.tagName === "TEXTAREA" || target.tagName === "SELECT" || target.closest("[role=radiogroup]"))) return;
    if (target !== searchRef.current && target !== listRef.current && !target.closest(".act-list")) return;
    const next = pickerNav(activeRow, rowCount, e.key, selectable);
    if (next !== null && next !== activeRow) {
      e.preventDefault();
      // 右栏跟着换到新的一行
      if (formId || customOpen) closeForm();
      setActive(next);
      setAnnounce("");
    }
  };

  // 打开参数表单后聚焦表单里的第一个输入
  useEffect(() => {
    if (formId) bodyRef.current?.querySelector<HTMLElement>('.act-form [data-param]:not([role="radio"]), .act-form [role="radio"][aria-checked="true"]')?.focus();
  }, [formId]);

  // 右栏显示谁：打开了配置的动作，否则是当前行（鼠标移到哪行就是哪行）
  const formOpen = !!formPreset || customOpen;
  const isOn = (index: number) => (formOpen ? !!formPreset && presets[index]?.id === formId : index === activeRow);
  const hover = (index: number) => { if (!formOpen && index !== activeRow) setActive(index); };
  const shownPreset = formPreset ?? presets[activeRow];
  const shownAdvanced = advancedVisible[activeRow - presets.length];
  const heading = customOpen ? t("ui.actpick.send_keys") : shownPreset ? presetName(shownPreset) : shownAdvanced ? t(shownAdvanced.nameKey) : "";
  const description = customOpen ? t("ui.actpick.send_keys_desc") : shownPreset ? presetDescription(shownPreset) : shownAdvanced ? t(shownAdvanced.descKey) : "";
  const blocked = !customOpen && shownPreset && presetPlatformStatus(shownPreset) !== "implemented" ? shownPreset : undefined;
  const blockedReason = blocked && presetStatusReason(blocked);
  const confirm = () => {
    if (customOpen) void applyCustom();
    else if (formPreset) void applyForm(formPreset);
    else activate(activeRow);
  };
  const confirmDisabled = customOpen ? !customKeys.trim() : formPreset ? submitting || missing.length > 0 : rowCount === 0 || !!blocked;

  return (
    <Modal
      title={t("ui.actpick.title")}
      onClose={closePicker}
      className="act-modal"
      onEscape={() => {
        if (!formId && !customOpen) return false;
        closeForm(); searchRef.current?.focus(); return true;
      }}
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
                onClick={() => (customOpen ? closeForm() : openCustom())}
              >
                <QuickIcon kind="keys" />{t("ui.actpick.send_keys")}
              </button>
            )}
            {openVisible && quickOpen.map((p) => (
              <button
                key={p.id}
                type="button"
                className={`act-quick-btn ${formId === p.id ? "on" : ""}`}
                aria-pressed={formId === p.id}
                disabled={presetPlatformStatus(p) !== "implemented"}
                title={presetName(p)}
                onClick={() => (formId === p.id ? closeForm() : openForm(p))}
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
              return (
                <li key={p.id} id={`actpick-opt-${i}`} className={isOn(i) ? "on" : ""} role="option" aria-selected={isOn(i)} onMouseMove={() => hover(i)}>
                  <button type="button" tabIndex={-1} disabled={status !== "implemented"} onClick={() => activate(i)}>
                    <span className="act-name">{presetName(p)}{p.params.length ? "…" : ""}</span>
                    {status === "implemented" && presetKeys(p) && <Caps keys={presetKeys(p)!} compact />}
                    {status !== "implemented" && <span className="act-desc">{status === "pending" ? t("ui.actpick.soon") : reason && t(reason)}</span>}
                  </button>
                </li>
              );
            })}
            {advancedVisible.length > 0 && searching && <li className="act-group" role="presentation">{t("ui.actpick.cat_advanced")}</li>}
            {advancedVisible.map((a, j) => {
              const i = presets.length + j;
              return (
                <li key={a.type} id={`actpick-opt-${i}`} className={isOn(i) ? "on" : ""} role="option" aria-selected={isOn(i)} onMouseMove={() => hover(i)}>
                  <button type="button" tabIndex={-1} onClick={() => activate(i)}>
                    <span className="act-name">{t(a.nameKey)}</span>
                  </button>
                </li>
              );
            })}
            {rowCount === 0 && !customVisible && <li className="muted act-none">{t("ui.actpick.no_match")}</li>}
          </ul>
        </div>
        <section className={`act-pane ${formOpen ? "act-form" : ""} ${customOpen ? "act-custom-form" : ""}`} aria-label={heading || undefined}>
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
            {formPreset && visibleParams(formPreset, values).map((param) => (
              <ParamField
                key={param.name}
                param={param}
                value={values[param.name] ?? ""}
                showRequired={tried}
                onChange={(v) => { invalidateValidation(); setTried(true); setValues((old) => ({ ...old, [param.name]: v })); }}
              />
            ))}
          </div>
          <div className="act-form-foot">
            {/* 出错和缺项写在按钮上面，不用滚动就能看到 */}
            {customOpen && customError && <p className="field-error" role="alert">{customError}</p>}
            {formError && <p className="field-error" role="alert">{formError}</p>}
            {!formError && tried && missing.length > 0 && <p className="field-error">{t("ui.actpick.fill_required")}</p>}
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

/** 右栏里一排分段按钮能用的宽度。 */
const SEGMENTED_WIDTH = 300;
/** 选项多过这个数就用下拉框。 */
const MAX_LISTED = 8;

/** 估算一段文字的宽度（12.5px 字号）：全角字约 13px，其他约 7px。 */
const textWidth = (s: string) => Array.from(s).reduce((w, c) => w + (/[\u1100-\u11ff\u2e80-\u9fff\uac00-\ud7af\uf900-\ufaff\uff00-\uff60]/.test(c) ? 13 : 7), 0);

/**
 * 单选参数：选项少而短的用一排分段按钮；有说明（词条 `<选项词条>_help`）或一排放不下的竖着排；很多的用下拉框。
 */
function ChoiceInput({ param, choices, label, value, onChange }: { param: ActionPreset["params"][number]; choices: { value: string; label_key: string }[]; label: string; value: string; onChange: (v: string) => void }) {
  const items = choices.map((c) => ({ value: c.value, label: t(c.label_key as MsgKey), help: displayName("", `${c.label_key}_help`) }));
  if (items.length > MAX_LISTED) return <Combo label={label} param={param.name} value={value} items={items.map((x) => ({ id: x.value, label: x.label }))} onPick={onChange} />;
  const radio = (x: (typeof items)[number], body: React.ReactNode) => (
    <button key={x.value} type="button" role="radio" aria-checked={value === x.value} className={value === x.value ? "on" : ""} data-param={param.name} onClick={() => onChange(x.value)}>{body}</button>
  );
  const group = { role: "radiogroup", "aria-labelledby": `param-label-${param.name}` };
  if (!items.some((x) => x.help) && items.reduce((w, x) => w + textWidth(x.label) + 16, 0) <= SEGMENTED_WIDTH) {
    return <div className="segmented fill" {...group}>{items.map((x) => radio(x, x.label))}</div>;
  }
  return (
    <div className="radio-cards" {...group}>
      {items.map((x) => (
        <div key={x.value} className="radio-card">
          {radio(x, <span><b>{x.label}</b>{x.help && <small>{x.help}</small>}</span>)}
          {x.value === "ocr_llm" && <LlmEngine value={value} onChange={onChange} />}
        </div>
      ))}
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
          <ChoiceInput param={param} choices={param.kind.choices} label={label} value={value} onChange={onChange} />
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
