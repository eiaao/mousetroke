import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { Action, Binding, Config, ConfigImportBinding, ConfigImportPreview, ConfigImportScope } from "../types";
import { actionDetail, actionSummary, describePattern } from "../gesture";
import { findPreset } from "../actions";
import { displayName, t, type MsgKey } from "../i18n";
import { PatternGlyph } from "./Glyph";
import { NavIcon, ScopeIcon } from "./Icons";
import { ScrollPane } from "./ScrollPane";
import { scopeTitle } from "./Sidebar";

/**
 * 导入 Mousetroke 配置文件：按作用域列出导入文件里的手势，勾选后合并进现有配置。
 * 计划由 core 的 config_import 算好；这里只负责显示和勾选。外观沿用 StrokesPlus 导入页（sp-* 样式）。
 */
type Tab = "ready" | "review" | "conflict";
const tabs: Record<Tab, MsgKey> = { ready: "ui.cimport.status_ready", review: "ui.cimport.status_review", conflict: "ui.cimport.status_conflict" };
const reviewKinds: Record<string, MsgKey> = {
  shell: "ui.cimport.kind_shell",
  lua: "ui.cimport.kind_lua",
  launch_app: "ui.cimport.kind_launch",
  open: "ui.cimport.kind_open",
  llm: "ui.cimport.kind_llm",
  unknown: "ui.cimport.kind_unknown",
};

const statusOf = (b: ConfigImportBinding): Tab => (b.conflicts?.length ? "conflict" : b.review?.length ? "review" : "ready");

/** 网页地址：交给系统打开时只会打开浏览器（与 core 的 is_web 一致）。 */
const isWeb = (url: string) => /^https?:\/\//i.test(url.trim());

/** 需确认的动作要能看到完整内容：命令、脚本、程序路径，菜单里的逐项列出。 */
export function actionSource(a: Action, prefix = ""): string[] {
  const raw = a as unknown as Record<string, unknown>;
  switch (raw.type) {
    case "shell":
      return [prefix + String(raw.script ?? "")];
    case "lua":
      return [prefix + String(raw.code ?? "")];
    case "launch_app":
      return [prefix + [raw.exe, raw.args].filter(Boolean).join(" ")];
    case "menu":
      return (raw.items as { label: string; action: Action }[]).flatMap((i) => actionSource(i.action, `${prefix}${i.label} → `));
    case "preset":
      if (raw.id === "open.app" || raw.id === "open.file") return [prefix + Object.values((raw.params ?? {}) as Record<string, unknown>).join(" ")];
      if (raw.id === "open.folder") return [prefix + Object.values((raw.params ?? {}) as Record<string, unknown>).join(" ")];
      if (raw.id === "capture.llm" && (raw.params as Record<string, unknown> | undefined)?.prompt) return [prefix + String((raw.params as Record<string, unknown>).prompt)];
      // 这个版本不认识的预置动作：显示原始内容
      if (!findPreset(String(raw.id))) return [prefix + JSON.stringify(a)];
      {
        const url = (raw.params as Record<string, unknown> | undefined)?.url;
        return typeof url === "string" && !isWeb(url) ? [prefix + url] : [];
      }
    case "open_url": {
      // 指定了浏览器时，浏览器当程序运行、网址当参数；不是网页地址时显示网址本身
      const browser = String(raw.browser ?? "").trim();
      const url = String(raw.url_template ?? "");
      return browser ? [prefix + `${browser} ${url}`] : isWeb(url) ? [] : [prefix + url];
    }
    case "key_sequence":
    case "window_op":
    case "system_key":
      return [];
    default:
      return [prefix + JSON.stringify(a)];
  }
}

function Arrow() {
  return <svg className="sp-arrow" width="14" height="14" viewBox="0 0 16 16" aria-hidden><path className="ico-line" d="m6 3 5 5-5 5" /></svg>;
}

function Check({ name, checked, mixed, onChange }: { name: string; checked: boolean; mixed?: boolean; onChange: (on: boolean) => void }) {
  return (
    <label className="sp-check">
      <input type="checkbox" aria-label={name} checked={checked} ref={(el) => { if (el) el.indeterminate = !!mixed; }} onChange={(e) => onChange(e.target.checked)} />
    </label>
  );
}

function Group({ label, note, icon, count, check, open, onToggle, children }: {
  label: string; note: string; icon: ReactNode; count: string; check: ReactNode; open: boolean; onToggle: () => void; children: ReactNode;
}) {
  return (
    <section className="sp-group">
      <div className="sp-line">
        {check}
        <button type="button" className="sp-expand" aria-expanded={open} onClick={onToggle}>
          <span className="sp-icon">{icon}</span>
          <strong>{label}</strong>
          <small className="muted">{note}</small>
          <span className="sp-count">{count}</span>
          <Arrow />
        </button>
      </div>
      {open && children}
    </section>
  );
}

export function ConfigImportPage({ config, filename, preview, busy, onApply, onClose }: {
  config: Config;
  filename: string;
  preview: ConfigImportPreview;
  busy: boolean;
  onApply: (selected: string[], includeSettings: boolean) => void;
  onClose: () => void;
}) {
  const { incoming, plan } = preview;
  const [selected, setSelected] = useState(() => new Set(plan.default_selected));
  const [settings, setSettings] = useState(false);
  const [detail, setDetail] = useState<string>();
  const [expanded, setExpanded] = useState<number | null>();
  const [requestedTab, setTab] = useState<Tab>();
  const page = useRef<HTMLElement>(null);

  const all = plan.scopes.flatMap((s) => s.bindings);
  const disables = plan.scopes.filter((s) => s.disable_id);
  const counts = { ready: 0, review: 0, conflict: 0 };
  for (const b of all) counts[statusOf(b)]++;
  const tab = requestedTab ?? (counts.ready || disables.length ? "ready" : counts.review ? "review" : "conflict");
  const scopes = plan.scopes.map((s) => ({ ...s, bindings: s.bindings.filter((b) => statusOf(b) === tab) })).filter((s) => s.bindings.length);
  const apps = tab === "ready" ? disables : [];
  const open = expanded === undefined ? (scopes.length === 1 ? scopes[0].index : scopes.find((s) => s.bindings.length <= 4)?.index ?? null) : expanded;
  const binding = (s: ConfigImportScope, b: ConfigImportBinding): Binding => incoming.scopes[s.index].bindings[b.index];
  const picked = all.filter((b) => selected.has(b.id)).length + disables.filter((s) => selected.has(s.disable_id!)).length;
  // 同一个库条目被多条勾选的手势引用时只新建一次
  const newDrawings = useMemo(() => {
    const ids = new Set<string>();
    for (const s of plan.scopes) for (const b of s.bindings) if (b.new_gesture && selected.has(b.id)) ids.add(binding(s, b).gesture ?? "");
    return ids.size;
  }, [plan, selected]);

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !busy && !document.querySelector('[role="dialog"]')) onClose();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [onClose, busy]);

  useEffect(() => {
    page.current?.querySelector(".scroll-view")?.scrollTo?.(0, 0);
  }, [tab]);

  function choose(ids: string[], on: boolean) {
    setSelected((prev) => {
      const next = new Set(prev);
      for (const id of ids) {
        if (on) next.add(id); else next.delete(id);
      }
      return next;
    });
  }
  const multi = (name: string, ids: string[]) => {
    const n = ids.filter((id) => selected.has(id)).length;
    return <Check name={name} checked={n > 0 && n === ids.length} mixed={n > 0 && n < ids.length} onChange={(on) => choose(ids, on)} />;
  };
  const summary = (ids: string[]) => `${ids.filter((id) => selected.has(id)).length} / ${ids.length}`;

  const row = (s: ConfigImportScope, item: ConfigImportBinding) => {
    const b = binding(s, item);
    const name = displayName(b.name, b.name_key);
    const show = detail === item.id;
    const source = actionSource(b.action);
    const local = s.target === undefined ? [] : (item.conflicts ?? []).map((i) => config.scopes[s.target!].bindings[i]);
    return (
      <div key={item.id} className="sp-row">
        <div className="sp-line">
          <Check name={name} checked={selected.has(item.id)} onChange={(on) => choose([item.id], on)} />
          <button type="button" className="sp-expand" aria-expanded={show} onClick={() => setDetail(show ? undefined : item.id)} data-tip={describePattern(b.pattern)}>
            <PatternGlyph pattern={b.pattern} size={30} />
            <span className="sp-name">{name}{b.disabled && <small>{t("ui.cimport.was_off")}</small>}</span>
            <span className="sp-result">{actionDetail(b.action)?.text ?? actionSummary(b.action)}</span>
            <Arrow />
          </button>
        </div>
        {local.length > 0 && <p className="sp-note">{t("ui.cimport.conflict", { names: local.map((x) => displayName(x.name, x.name_key)).join(t("ui.cimport.list_sep")) })}</p>}
        {!!item.review?.length && <p className="sp-note">{t("ui.cimport.review_note", { kinds: item.review.map((k) => t(reviewKinds[k] ?? reviewKinds.unknown)).join(t("ui.cimport.list_sep")) })}</p>}
        {show && (
          <div className="sp-detail">
            {describePattern(b.pattern)}
            {source.length > 0 && <pre aria-label={t("ui.cimport.content")}>{source.join("\n")}</pre>}
          </div>
        )}
      </div>
    );
  };

  return (
    <section ref={page} className="sp-page" aria-label={t("ui.cimport.title")}>
      <button type="button" className="sp-back" disabled={busy} onClick={onClose}><Arrow />{t("ui.data.title")}</button>
      <header className="sp-header">
        <h1>{t("ui.cimport.title")}</h1>
        <span>{filename}</span>
      </header>
      <div className="sp-sheet">
        <div className="sp-tabs">
          {(Object.keys(tabs) as Tab[]).map((id) => (
            <button key={id} type="button" className={`sp-tab ${id === "conflict" ? "unsupported" : id}`} aria-pressed={tab === id}
              onClick={() => { setExpanded(undefined); setDetail(undefined); setTab(id); }}>
              {t(tabs[id])}<span>{counts[id]}</span>
            </button>
          ))}
        </div>
        <ScrollPane className="sp-scroll">
          {!scopes.length && !apps.length && <p className="field-help">{t("ui.cimport.empty")}</p>}
          {tab === "review" && scopes.length > 0 && <p className="field-help">{t("ui.cimport.review_help")}</p>}
          {tab === "conflict" && scopes.length > 0 && <p className="field-help">{t("ui.cimport.conflict_help")}</p>}
          {scopes.map((s) => {
            const scope = incoming.scopes[s.index];
            const name = scopeTitle(scope);
            const ids = s.bindings.map((b) => b.id);
            return (
              <Group key={s.index} label={name} note={t(s.target === undefined ? "ui.cimport.new_scope" : "ui.cimport.merge_scope")}
                icon={<ScopeIcon scope={scope} size={18} />} count={summary(ids)} check={multi(name, ids)}
                open={s.index === open} onToggle={() => setExpanded(s.index === open ? null : s.index)}>
                {(s.moves ?? []).map((m) => (
                  <p key={m.from} className="sp-note">{t("ui.cimport.group_moves", { apps: m.apps.join(", "), group: scopeTitle(config.scopes[m.from]) })}</p>
                ))}
                {s.bindings.map((b) => row(s, b))}
              </Group>
            );
          })}
          {apps.length > 0 && (
            <Group label={t("ui.cimport.disabled_apps")} note="" icon={<NavIcon kind="app" />} count={summary(apps.map((s) => s.disable_id!))}
              check={multi(t("ui.cimport.disabled_apps"), apps.map((s) => s.disable_id!))} open={open === -1} onToggle={() => setExpanded(open === -1 ? null : -1)}>
              <p className="field-help">{t("ui.cimport.disabled_help")}</p>
              {apps.map((s) => {
                const scope = incoming.scopes[s.index];
                return (
                  <div key={s.index} className="sp-row">
                    <div className="sp-line">
                      <Check name={scopeTitle(scope)} checked={selected.has(s.disable_id!)} onChange={(on) => choose([s.disable_id!], on)} />
                      <span className="sp-name">{scopeTitle(scope)} <small>{scope.app?.exe}</small></span>
                    </div>
                  </div>
                );
              })}
            </Group>
          )}
        </ScrollPane>
        {scopes.length > 0 && (
          <div className="sp-tools">
            <button type="button" className="link" onClick={() => choose(scopes.flatMap((s) => s.bindings.map((b) => b.id)), true)}>{t("ui.cimport.select_all")}</button>
            <button type="button" className="link" onClick={() => choose(scopes.flatMap((s) => s.bindings.map((b) => b.id)), false)}>{t("ui.cimport.select_none")}</button>
            <button type="button" className="link" onClick={() => setSelected(new Set(plan.default_selected))}>{t("ui.cimport.select_default")}</button>
          </div>
        )}
      </div>
      <footer className="sp-footer">
        <label className="check inline sp-settings">
          <input type="checkbox" checked={settings} disabled={busy} onChange={(e) => setSettings(e.target.checked)} />
          {t("ui.cimport.include_settings")}
        </label>
        {newDrawings > 0 && <span className="muted">{t("ui.cimport.new_drawings", { count: newDrawings })}</span>}
        <button type="button" className="btn subtle" disabled={busy} onClick={onClose}>{t("common.cancel")}</button>
        <button type="button" className="btn primary" disabled={busy || (!picked && !settings)} onClick={() => onApply([...selected], settings)}>
          {picked ? t("ui.cimport.import", { count: picked }) : t("ui.cimport.import_settings")}
        </button>
      </footer>
    </section>
  );
}
