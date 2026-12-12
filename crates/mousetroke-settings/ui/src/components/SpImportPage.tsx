import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { Action, Config, SpBindingItem, SpNote, SpPlan, SpScopeItem, SpStatus } from "../types";
import { actionSummary, describePattern, fileName } from "../gesture";
import { displayName, t, type MsgKey } from "../i18n";
import { conflictsFor, groupMoves, initialSelection, itemTitle, skippedGroups, type ImportMode } from "../spPreview";
import { PatternGlyph } from "./Glyph";
import { Caps } from "./KeysInput";
import { NavIcon, ScopeIcon } from "./Icons";
import { ScrollPane } from "./ScrollPane";

type Tab = SpStatus | "library";
const tabs = { ready: "ui.sp.status_ready", review: "ui.sp.status_review", unsupported: "ui.sp.skipped" } as const;
const noteText = (n: SpNote) => t(n.key as MsgKey, { arg: n.arg ?? "" });

function title(s: SpScopeItem) {
  switch (s.target?.type) {
    case "global": return t("ui.sp.target_global");
    case "desktop": return t("ui.sp.target_desktop");
    case "app": return s.name || fileName(s.target.exe);
    case "group": return s.name || t("ui.sp.target_group", { members: s.target.members.join(", ") });
    default: return s.name;
  }
}

function Result({ action }: { action: Action }) {
  if (action.type === "key_sequence" && typeof action.keys === "string" && action.keys.length < 100) {
    return <Caps keys={action.keys} compact />;
  }
  return <>{actionSummary(action)}</>;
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

function Group({ label, icon, count, check, open, onToggle, children, tip }: {
  label: string; icon: ReactNode; count: string | number; check?: ReactNode; open: boolean;
  onToggle: () => void; children: ReactNode; tip?: string;
}) {
  return (
    <section className="sp-group">
      <div className="sp-line">
        {check}
        <button type="button" className="sp-expand" data-tip={tip} aria-expanded={open} onClick={onToggle}>
          <span className="sp-icon">{icon}</span>
          <strong>{label}</strong>
          <span className="sp-count">{count}</span>
          <Arrow />
        </button>
      </div>
      {open && children}
    </section>
  );
}

export function SpImportPage({ config, filename, plan, busy, onApply, onClose }: {
  config: Config;
  filename: string;
  plan: SpPlan;
  busy: boolean;
  onApply: (selected: string[], mode: ImportMode) => void;
  onClose: () => void;
}) {
  const [mode, setMode] = useState<ImportMode>("merge");
  const [selected, setSelected] = useState(() => initialSelection(config, plan, "merge"));
  const [hideUnused, setHideUnused] = useState(true);
  const [detail, setDetail] = useState<string>();
  const [expanded, setExpanded] = useState<string | null>();
  const [reason, setReason] = useState<string>();
  const [requestedTab, setTab] = useState<Tab>();
  const [returnTab, setReturnTab] = useState<Tab>("ready");
  const page = useRef<HTMLElement>(null);

  const conflicts = useMemo(() => conflictsFor(config, plan, mode, selected), [config, plan, mode, selected]);
  const skipped = useMemo(() => skippedGroups(plan, t("ui.sp.disabled_apps")), [plan]);
  const status = (b: SpBindingItem) => conflicts.has(b.id) ? "review" : b.status;
  const actions = plan.scopes.flatMap((s) => s.bindings).filter((b) => b.status !== "unsupported");
  const disabledApps = plan.disabled_apps.filter((a) => a.status !== "unsupported");
  const visible = (b: SpBindingItem) => !hideUnused || b.match_count > 0 || selected.has(b.id);
  const total = (kind: SpStatus) => actions.filter((b) => status(b) === kind).length + disabledApps.filter((a) => a.status === kind).length;
  const counts = { ready: total("ready"), review: total("review"), unsupported: skipped.reduce((n, g) => n + g.length, 0) };
  const tab = requestedTab ?? (counts.ready ? "ready" : counts.review ? "review" : counts.unsupported ? "unsupported" : "library");
  const scopes = plan.scopes.map((s) => ({ ...s, bindings: s.bindings.filter((b) => status(b) === tab && visible(b)) })).filter((s) => s.target && s.bindings.length);
  const apps = disabledApps.filter((a) => a.status === tab);
  const library = plan.library.filter((g) => !hideUnused || g.used || selected.has(g.id));
  const hasUnused = tab === "library" ? plan.library.some((g) => !g.used) : actions.some((b) => status(b) === tab && !b.match_count);
  const checked = (items: { id: string }[]) => items.filter((b) => selected.has(b.id)).length;
  const drawings = checked(plan.library);
  const picked = checked(actions) + checked(disabledApps);
  const open = expanded === undefined ? scopes.find((s) => s.bindings.length <= 4)?.id ?? (scopes.length === 1 ? scopes[0].id : !scopes.length && apps.length ? "apps" : null) : expanded;
  const toggle = (id: string) => setExpanded(id === open ? null : id);

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || busy || document.querySelector('[role="dialog"]')) return;
      if (tab === "library") setTab(returnTab);
      else onClose();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [onClose, busy, tab, returnTab]);

  useEffect(() => {
    page.current?.querySelector(".scroll-view")?.scrollTo?.(0, 0);
  }, [tab]);

  function switchTab(next: Tab) {
    if (next === "library") setReturnTab(tab);
    setExpanded(undefined);
    setDetail(undefined);
    setTab(next);
  }
  function choose(items: { id: string }[], on: boolean) {
    setSelected((prev) => {
      const next = new Set(prev);
      for (const { id } of items) {
        if (on) next.add(id); else next.delete(id);
      }
      // 批量选择时，两个原先都没勾选的动作可能互相冲突。
      if (on && tab === "ready" && items.length > 1) {
        for (const id of conflictsFor(config, plan, mode, next).keys()) if (!prev.has(id)) next.delete(id);
      }
      return next;
    });
  }
  function changeMode(next: ImportMode) {
    const before = initialSelection(config, plan, mode);
    const after = initialSelection(config, plan, next);
    // 切换模式时跟随默认值变化，保留手动修改过的勾选。
    for (const id of before) if (!selected.has(id)) after.delete(id);
    for (const id of selected) if (!before.has(id)) after.add(id);
    setMode(next);
    setSelected(selected.size ? after : new Set());
    switchTab("ready");
    setTab(undefined);
  }

  const multi = (name: string, items: { id: string }[]) => {
    const n = checked(items);
    return <Check name={name} checked={n > 0 && n === items.length} mixed={n > 0 && n < items.length} onChange={(on) => choose(items, on)} />;
  };
  const summary = (items: { id: string }[]) => `${checked(items)} / ${items.length}`;
  const row = (b: SpBindingItem) => {
    const name = itemTitle(b);
    const show = detail === b.id;
    const clash = conflicts.get(b.id);
    return (
      <div key={b.id} className="sp-row">
        <div className="sp-line">
          <Check name={name} checked={selected.has(b.id)} onChange={(on) => choose([b], on)} />
          <button type="button" className="sp-expand" aria-expanded={show} onClick={() => setDetail(show ? undefined : b.id)}
            data-tip={b.binding ? describePattern(b.binding.pattern) : name}>
            {b.binding && <PatternGlyph pattern={b.binding.pattern} size={30} />}
            <span className="sp-name">{name}<small>{t("ui.sp.used", { count: b.match_count })}</small>{!b.sp_active && <small>{t("ui.sp.sp_off")}</small>}</span>
            {b.binding && <span className="sp-result"><Result action={b.binding.action} /></span>}
            <Arrow />
          </button>
        </div>
        {clash && <p className="sp-note">{t("ui.transfer.conflict", { names: clash })}</p>}
        {b.notes?.map((n, i) => <p key={i} className="sp-note">{noteText(n)}</p>)}
        {show && (
          <div className="sp-detail">
            {b.binding && describePattern(b.binding.pattern)}
            {b.source && <pre aria-label={t("ui.sp.source")}>{b.source}</pre>}
          </div>
        )}
      </div>
    );
  };

  const showLibrary = tab === "library";
  const showActions = tab === "ready" || tab === "review";
  const empty = showActions ? !scopes.length && !apps.length : showLibrary ? !library.length : !skipped.length;
  // 当前页签（可导入／需确认）里显示的条目；已勾选的总会显示，所以“全不选”不会漏掉隐藏的
  const tabItems = [...scopes.flatMap((s) => s.bindings), ...apps];
  const onlyLibrary = !picked && drawings > 0;
  const label = onlyLibrary ? t("ui.gestures.will_add", { count: drawings }) :
    checked(disabledApps) ? t("ui.sp.import", { count: picked }) : t("ui.sp.actions", { count: picked });
  return (
    <section ref={page} className="sp-page" aria-label={t("ui.sp.title")}>
      <button type="button" className="sp-back" disabled={busy} onClick={onClose}><Arrow />{t("ui.data.title")}</button>
      <header className="sp-header">
        <h1>{t("ui.sp.title")}</h1>
        <span data-tip={t("ui.sp.version", { version: plan.version })}>{filename}</span>
      </header>
      <div className="sp-sheet">
        <div className="sp-tabs">
          {showLibrary ? (
            <button type="button" className="sp-back" onClick={() => switchTab(returnTab)}><Arrow />{t("ui.sp.back")}</button>
          ) : (Object.keys(tabs) as SpStatus[]).map((id) => (
            <button key={id} type="button" className={`sp-tab ${id}`} aria-pressed={tab === id} onClick={() => switchTab(id)}>
              {t(tabs[id])}<span>{counts[id]}</span>
            </button>
          ))}
          {hasUnused && tab !== "unsupported" && <label className="check inline sp-hide"><input type="checkbox" checked={hideUnused} onChange={(e) => setHideUnused(e.target.checked)} />{t("ui.sp.hide_unused")}</label>}
        </div>
        <ScrollPane className="sp-scroll">
          {empty && <p className="field-help">{t("ui.sp.empty")}</p>}
          {showActions && <>
            {tab === "review" && scopes.length > 0 && <p className="field-help">{t("ui.sp.review_help")}</p>}
            {scopes.map((s) => {
              const name = title(s);
              const target = s.target!;
              const info = target.type === "group" ? target.members.join(", ") : target.type === "app" ? target.exe : "";
              return (
                <Group key={s.id} label={name} tip={info || undefined} count={summary(s.bindings)}
                  icon={<ScopeIcon scope={{ kind: target.type, app: target.type === "app" ? target : undefined }} size={18} />}
                  check={multi(name, s.bindings)} open={s.id === open} onToggle={() => toggle(s.id)}>
                  {groupMoves(config, target, mode).map(({ group, apps }) => (
                    <p key={group.id} className="sp-note">{t("ui.sp.group_moves", { apps: apps.join(", "), group: displayName(group.name, group.name_key) })}</p>
                  ))}
                  {s.notes?.map((n, i) => <p key={i} className="sp-note">{noteText(n)}</p>)}
                  {s.bindings.map(row)}
                </Group>
              );
            })}
            {apps.length > 0 && (
              <Group label={t("ui.sp.disabled_apps")} icon={<NavIcon kind="app" />} count={summary(apps)}
                check={multi(t("ui.sp.disabled_apps"), apps)} open={open === "apps"} onToggle={() => toggle("apps")}>
                {apps.map((a) => (
                  <div key={a.id} className="sp-row">
                    <div className="sp-line">
                      <Check name={a.name} checked={selected.has(a.id)} onChange={(on) => choose([a], on)} />
                      <span className="sp-name">{a.name} <small>{a.exes?.join(", ")}</small></span>
                    </div>
                    {a.notes?.map((n, i) => <p key={i} className="sp-note">{noteText(n)}</p>)}
                  </div>
                ))}
              </Group>
            )}
          </>}
          {tab === "unsupported" && skipped.map((items) => {
            const { note } = items[0];
            return (
              <Group key={note.key} label={noteText(note)} count={items.length} icon={<span aria-hidden>−</span>}
                open={reason === note.key} onToggle={() => setReason(reason === note.key ? undefined : note.key)}>
                {items.map((u, i) => (
                  <details key={i} className="sp-skip">
                    <summary>{u.name} <small>{u.where}</small></summary>
                    <div className="sp-detail">{noteText(u.note)}{u.source && <pre>{u.source}</pre>}</div>
                  </details>
                ))}
              </Group>
            );
          })}
          {showLibrary && <>
            <p className="field-help">{t("ui.sp.library_help")}</p>
            <div className="sp-grid">
              {library.map((g) => (
                <label key={g.id} className="check inline">
                  <input type="checkbox" checked={selected.has(g.id)} onChange={(e) => choose([g], e.target.checked)} />
                  <PatternGlyph pattern={g.pattern} size={28} />{g.name}
                </label>
              ))}
            </div>
          </>}
        </ScrollPane>
        {showActions && tabItems.length > 0 && (
          <div className="sp-tools">
            <button type="button" className="link" onClick={() => choose(tabItems, true)}>{t("ui.sp.select_all")}</button>
            <button type="button" className="link" onClick={() => choose(tabItems, false)}>{t("ui.sp.select_none")}</button>
            <button type="button" className="link" onClick={() => setSelected(initialSelection(config, plan, mode))}>{t("ui.sp.select_default")}</button>
          </div>
        )}
      </div>
      {!!plan.library.length && (
        <div className="sp-library sp-line">
          <Check name={t("ui.sp.add_library")} checked={drawings > 0} onChange={(on) => choose(on ? library : plan.library, on)} />
          <button type="button" className="sp-expand" aria-expanded={showLibrary} onClick={() => switchTab(showLibrary ? returnTab : "library")}>
            <span className="sp-icon"><NavIcon kind="gestures" /></span>
            <strong>{t("ui.sp.add_library")}</strong>
            <span className="sp-count">{t("ui.sp.drawings", { count: drawings })}</span>
            <Arrow />
          </button>
        </div>
      )}
      {mode === "replace" && <div className="sp-warning" role="alert">{t("ui.sp.replace_warning")}</div>}
      <footer className="sp-footer">
        <select value={mode} aria-label={t("ui.sp.mode")} disabled={busy} onChange={(e) => changeMode(e.target.value as ImportMode)}>
          <option value="merge">{t("ui.sp.mode_merge")}</option>
          <option value="replace">{t("ui.sp.mode_replace")}</option>
        </select>
        <button type="button" className="btn subtle" disabled={busy} onClick={onClose}>{t("common.cancel")}</button>
        <button type="button" className="btn primary" disabled={busy || !selected.size || (mode === "replace" && onlyLibrary)} onClick={() => onApply([...selected], mode)}>{label}</button>
      </footer>
    </section>
  );
}
