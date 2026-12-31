import { useEffect, useRef, useState } from "react";
import { api, errText } from "../api";
import { currentLang, t, type MsgKey } from "../i18n";
import type { LlmChoice, LlmModel, LlmVendor, LlmView } from "../types";
import { Combo, type ComboItem } from "./Combo";
import { Modal } from "./Dialogs";

const CUSTOM = "custom";

/** 图标当图片引用：各自独立，同一页里渐变的 id 不会冲突。 */
const ICONS = import.meta.glob<string>("../assets/vendors/*.svg", { eager: true, query: "?url", import: "default" });

/** 服务商图标，没有图标的用首字。 */
function VendorIcon({ id, name }: { id: string; name: string }) {
  const src = ICONS[`../assets/vendors/${id}.svg`];
  return <span className="vendor-icon" aria-hidden>{src ? <img src={src} alt="" /> : Array.from(name)[0]}</span>;
}

const vendorName = (v: LlmVendor | undefined) => (!v ? t("ui.llm.custom") : currentLang().startsWith("zh") ? v.name : v.name_en);

function originOf(url: string): string {
  try {
    return new URL(url.trim()).origin;
  } catch {
    return "";
  }
}

/** 现在用的是哪家的哪个模型。设置是全局一份，几个动作共用。 */
function useLlm(active = true) {
  const [view, setView] = useState<LlmView | null>(null);
  const [error, setError] = useState("");
  const load = () => api.llmGet().then((v) => { setView(v); setError(""); }, (e) => setError(errText(e)));
  useEffect(() => { if (active) void load(); }, [active]);
  const choice = view?.choice;
  const vendor = view?.vendors.find((v) => v.id === choice?.vendor);
  const model = choice && (vendor?.models.find((m) => m.id === choice.model)?.name ?? choice.model);
  const text = `${vendorName(vendor)} · ${model}`;
  const line = choice && <span className="llm-name" title={text}><VendorIcon id={choice.vendor} name={vendorName(vendor)} /><span>{text}</span></span>;
  return { view, load, choice, line: error ? <span className="field-error" role="alert">{error}</span> : line };
}

const changeButton = (configured: boolean, onClick: () => void) => <button type="button" className="link llm-change" onClick={onClick}>{t(configured ? "ui.llm.change" : "ui.llm.set_up")}</button>;

/**
 * “大模型”这个识别引擎：`children` 收到要显示的模型（没设置过时为空）和“更改/设置”按钮。
 * 没设置过就选它时弹窗，取消则退回原来的引擎。
 */
export function LlmEngine({ value, onChange, children }: { value: string; onChange: (v: string) => void; children: (line: React.ReactNode, action: React.ReactNode) => React.ReactNode }) {
  const on = value === "ocr_llm";
  const { view, load, choice, line } = useLlm(on);
  const [open, setOpen] = useState(false);
  // 从别的引擎换过来时记住原来的；打开时就已经是大模型的，没有可退回的
  const last = useRef(value);
  const before = useRef<string | null>(null);
  useEffect(() => {
    if (last.current === value) return;
    before.current = on ? last.current : null;
    last.current = value;
    if (!on) setOpen(false);
  }, [value]);
  useEffect(() => {
    if (on && before.current !== null && view && !choice) setOpen(true);
  }, [on, view]);
  return (
    <>
      {children(on && line, on && view ? changeButton(!!choice, () => setOpen(true)) : null)}
      {open && view && (
        <LlmDialog
          view={view}
          onSaved={() => { setOpen(false); void load(); }}
          onClose={() => {
            setOpen(false);
            if (!choice && before.current !== null) onChange(before.current);
          }}
        />
      )}
    </>
  );
}

/** 单独一行：正在用的大模型和“更改/设置”。 */
export function LlmRow() {
  const { view, load, choice, line } = useLlm();
  const [open, setOpen] = useState(false);
  return (
    <div className="llm-row">
      {line ?? <span className="muted">{view && t("ui.llm.not_set")}</span>}
      {view && changeButton(!!choice, () => setOpen(true))}
      {open && view && <LlmDialog view={view} onSaved={() => { setOpen(false); void load(); }} onClose={() => setOpen(false)} />}
    </div>
  );
}

/** 大模型设置：服务商、密钥、模型。密钥加密后单独保存，不在配置里，也不参与撤销。 */
export function LlmDialog({ view, onSaved, onClose }: { view: LlmView; onSaved: () => void; onClose: () => void }) {
  const [form, setForm] = useState<LlmChoice>(() => {
    if (view.choice) return view.choice;
    return pickVendor(view, currentLang().startsWith("zh") ? view.vendors[0]?.id : "openai");
  });
  const [key, setKey] = useState("");
  const [fetched, setFetched] = useState<LlmModel[] | "loading" | "failed" | null>(null);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<{ text: string; canSave: boolean } | null>(null);
  // 改过内容或关掉弹窗后，还没返回的旧测试结果不再使用
  const gen = useRef(0);
  useEffect(() => () => { gen.current += 1; }, []);

  const vendor = view.vendors.find((v) => v.id === form.vendor);
  const local = vendor?.group === "local";
  // 中文、日文的句子之间不加空格
  const gap = /^(zh|ja)/.test(currentLang()) ? "" : " ";
  const fields = vendor?.fields ?? [];
  const deployment = fields.includes("deployment");
  const showUrl = !vendor || local;
  const base = showUrl ? form.url : fields.reduce((b, f) => b.replace(`{${f}}`, form.fields[f]?.trim() ?? ""), vendor.base);
  const saved = !!view.saved[form.vendor] && view.saved[form.vendor] === originOf(base);
  const hasKey = saved || key.trim() !== "";

  const edit = (patch: Partial<LlmChoice>) => {
    gen.current += 1;
    setBusy(false);
    setProblem(null);
    setForm((f) => ({ ...f, ...patch }));
  };

  // 能从接口读模型列表的：填好密钥（公开的和本机的不用）后读一次，读不到就用内置清单
  const readable = !!vendor && (local || (!!vendor.api && (!!vendor.api.public || hasKey)));
  useEffect(() => {
    setFetched(null);
    if (!readable) return;
    let live = true;
    setFetched("loading");
    const timer = setTimeout(() => {
      api.llmModels(form, key).then(
        (list) => {
          if (!live) return;
          setFetched(list);
          // 推荐款账号里用不了，或本机还没选过：换成列表里的
          setForm((f) => {
            if (f.vendor !== form.vendor || list.some((m) => m.id === f.model)) return f;
            if (local && !f.model) return { ...f, model: list[0].id };
            return !local && f.model && f.model === vendor?.default ? { ...f, model: "" } : f;
          });
        },
        () => live && setFetched("failed"),
      );
    }, key || local ? 600 : 0);
    return () => { live = false; clearTimeout(timer); };
  }, [form.vendor, readable, key, local ? form.url : ""]);

  const list = Array.isArray(fetched) ? fetched : vendor?.models ?? [];
  const waiting = fetched === "loading" && !vendor?.models.length;

  const run = async (test: boolean) => {
    gen.current += 1;
    const mine = gen.current;
    setBusy(true);
    setProblem(null);
    try {
      if (test && !(await api.llmTest(form, key))) {
        if (mine === gen.current) setProblem({ text: t("ui.llm.test_misread"), canSave: true });
        return;
      }
      if (mine !== gen.current) return;
      await api.llmSave(form, key);
      if (mine === gen.current) onSaved();
    } catch (e) {
      if (mine === gen.current) setProblem({ text: errText(e), canSave: test });
    } finally {
      if (mine === gen.current) setBusy(false);
    }
  };
  const ready = form.model.trim() !== "" && (local || !vendor || hasKey) && (showUrl ? form.url.trim() !== "" : fields.every((f) => f === "deployment" || form.fields[f]?.trim()));

  const vendorItem = (v: LlmVendor, group: string): ComboItem => ({
    id: v.id,
    label: vendorName(v),
    group,
    words: [v.name, v.name_en, v.id, ...(v.search?.split(" ") ?? [])],
    lead: <VendorIcon id={v.id} name={vendorName(v)} />,
  });
  const vendorItems: ComboItem[] = [
    ...view.vendors.filter((v) => v.common).map((v) => vendorItem(v, t("ui.llm.group_common"))),
    ...(["cn", "cloud", "global", "local"] as const).flatMap((g) => view.vendors.filter((v) => v.group === g && !v.common).map((v) => vendorItem(v, t(`ui.llm.group_${g}` as MsgKey)))),
    { id: CUSTOM, label: t("ui.llm.custom"), group: t("ui.llm.group_misc"), lead: <VendorIcon id={CUSTOM} name={t("ui.llm.custom")} /> },
  ];
  const training = vendor?.training;
  // 本机服务商也能填别的电脑的地址
  const stays = local && isLoopback(form.url);
  return (
    <Modal title={t("ui.llm.title")} onClose={onClose} className="llm-modal">
      {/* 弹窗开在动作选择器里面，按键不能再传给它（回车会直接选用动作） */}
      <form className="llm-form" onKeyDown={(e) => e.key !== "Escape" && e.stopPropagation()} onSubmit={(e) => { e.preventDefault(); if (ready && !busy) void run(true); }}>
        <div className="modal-body">
          <div className="field">
            <label className="field-label" htmlFor="llm-vendor">{t("ui.llm.vendor")}</label>
            <Combo id="llm-vendor" label={t("ui.llm.vendor")} value={form.vendor} items={vendorItems} onPick={(id) => { if (id === form.vendor) return; edit(pickVendor(view, id)); setKey(""); }} />
          </div>
          {showUrl && (
            <label className="field">
              <span className="field-label">{t("ui.llm.url")}</span>
              <input type="text" className="mono-input" name="url" value={form.url} spellCheck={false} placeholder="https://…/v1" onChange={(e) => edit({ url: e.target.value })} />
            </label>
          )}
          {fields.map((f) => (
            <label key={f} className="field">
              <span className="field-label">{t(`ui.llm.field_${f}` as MsgKey)}</span>
              <input
                type="text"
                name={f}
                value={f === "deployment" ? form.model : form.fields[f] ?? ""}
                spellCheck={false}
                placeholder={f === "region" ? "us-east-1" : t(`ui.llm.field_${f}_ph` as MsgKey)}
                onChange={(e) => edit(f === "deployment" ? { model: e.target.value } : { fields: { ...form.fields, [f]: e.target.value } })}
              />
            </label>
          ))}
          {!local && (
            <div className="field">
              <label className="field-label" htmlFor="llm-key">{t("ui.llm.key")}</label>
              <div className="input-row">
                <input id="llm-key" type="password" autoComplete="off" value={key} placeholder={saved ? t("ui.llm.key_saved") : undefined} onChange={(e) => { edit({}); setKey(e.target.value); }} />
                {vendor?.key_url && <button type="button" className="btn small" onClick={() => void api.llmOpen(vendor.id, "key")}>{t("ui.llm.key_apply")}</button>}
              </div>
            </div>
          )}
          {!deployment && (
            <div className="field">
              <label className="field-label" htmlFor="llm-model">{t("ui.llm.model")}</label>
              {list.length > 0 ? (
                <Combo
                  id="llm-model"
                  label={t("ui.llm.model")}
                  value={form.model}
                  text={list.find((m) => m.id === form.model)?.name ?? form.model}
                  placeholder={t("ui.llm.model_pick")}
                  items={list.map((m) => ({ id: m.id, label: m.name, words: [m.id], trail: <ModelTags model={m} recommended={m.id === vendor?.default} /> }))}
                  onPick={(model) => edit({ model })}
                  onCustom={(model) => edit({ model })}
                />
              ) : !waiting && (
                <input type="text" id="llm-model" value={form.model} spellCheck={false} placeholder={t("ui.llm.model_name")} onChange={(e) => edit({ model: e.target.value })} />
              )}
              {waiting && <p className="field-help">{t("ui.llm.models_loading")}</p>}
              {fetched === "failed" && !vendor?.models.length && <p className="field-help">{t(local ? "ui.llm.models_failed_local" : "ui.llm.models_failed")}</p>}
              {Array.isArray(fetched) && vendor?.api && !vendor.api.vision && <p className="field-help">{t("ui.llm.models_unsure")}</p>}
            </div>
          )}
          <p className={`llm-privacy ${training === "may" ? "warn" : "muted"}`}>
            {!stays && (vendor && !local ? t("ui.llm.sends", { name: vendorName(vendor) }) : t("ui.llm.sends_custom"))}{gap}
            {training && (!local || stays) && t(`ui.llm.training_${training}` as MsgKey)}{gap}
            {vendor?.privacy_url && <button type="button" className="link" onClick={() => void api.llmOpen(vendor.id, "privacy")}>{t("ui.llm.training_link")}</button>}
          </p>
        </div>
        <div className="modal-foot llm-foot">
          {/* 错误放在滚动区外面，窗口矮的时候也看得到 */}
          {problem ? <p role="alert" className="field-error modal-foot-hint">{problem.text}</p> : <span className="muted modal-foot-hint">{!local && t("ui.llm.test_hint")}</span>}
          <span className="btn-row">
            {problem?.canSave && <button type="button" className="btn" disabled={busy} onClick={() => void run(false)}>{t("ui.llm.save_anyway")}</button>}
            <button type="submit" className="btn primary" disabled={busy || !ready}>{t(busy ? "ui.llm.testing" : "ui.llm.test_save")}</button>
          </span>
        </div>
      </form>
    </Modal>
  );
}

/** 地址是不是这台电脑。 */
function isLoopback(url: string) {
  try {
    const host = new URL(url.trim()).hostname;
    return host === "localhost" || host === "[::1]" || /^127(\.\d+){3}$/.test(host);
  } catch {
    return false;
  }
}

/** 换到某个服务商：选上推荐的模型，本机服务带上默认地址。 */
function pickVendor(view: LlmView, id: string): LlmChoice {
  const v = view.vendors.find((x) => x.id === id);
  if (view.choice?.vendor === id) return view.choice;
  return { vendor: id, model: v?.default ?? "", url: v?.group === "local" ? v.base : "", fields: {} };
}

/** 模型名后面的标签和发布年月。 */
function ModelTags({ model: m, recommended }: { model: LlmModel; recommended: boolean }) {
  return (
    <>
      {recommended && <span className="tag strong">{t("ui.llm.tag_recommended")}</span>}
      {m.free && <span className="tag">{t("ui.llm.tag_free")}</span>}
      {m.ocr && <span className="tag">{t("ui.llm.tag_ocr")}</span>}
      {m.preview && <span className="tag">{t("ui.llm.tag_preview")}</span>}
      {m.retires && <span className="tag warn">{t("ui.llm.tag_retires", { date: m.retires.slice(0, 7) })}</span>}
      {m.released && <time>{m.released.slice(0, 7)}</time>}
    </>
  );
}
