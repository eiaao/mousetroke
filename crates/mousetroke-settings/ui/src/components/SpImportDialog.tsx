import { useMemo, useState } from "react";
import type { SpBindingItem, SpNote, SpPlan, SpScopeItem, SpStatus, SpTarget } from "../types";
import { actionSummary, describePattern, fileName } from "../gesture";
import { t, type MsgKey } from "../i18n";
import { Modal } from "./Dialogs";
import { PatternGlyph } from "./Glyph";

export function spNoteText(n: SpNote): string {
  return t(n.key as MsgKey, { arg: n.arg ?? "" });
}

function targetText(target: SpTarget | undefined, name: string): string {
  switch (target?.type) {
    case "global": return t("ui.sp.target_global");
    case "desktop": return t("ui.sp.target_desktop");
    case "app": return t("ui.sp.target_app", { exe: fileName(target.exe) });
    case "group": return t("ui.sp.target_group", { members: target.members.join(", ") });
    default: return name;
  }
}

const STATUS_KEY: Record<SpStatus, MsgKey> = { ready: "ui.sp.status_ready", review: "ui.sp.status_review", unsupported: "ui.sp.status_unsupported" };

function Badge({ status }: { status: SpStatus }) {
  return <span className={`sp-badge sp-${status}`}>{t(STATUS_KEY[status])}</span>;
}

/** 预览 StrokesPlus.net 导入计划：按作用域列出，逐条勾选；不支持的只能查看。 */
export function SpImportDialog({ plan, onApply, onClose }: { plan: SpPlan; onApply: (selected: string[], mode: "merge" | "replace") => void; onClose: () => void }) {
  const [selected, setSelected] = useState<Set<string>>(() => new Set(plan.default_selected));
  const [hideUnused, setHideUnused] = useState(true);
  const [mode, setMode] = useState<"merge" | "replace">("merge");
  const [open, setOpen] = useState<string | null>(null);
  const [showUnsupported, setShowUnsupported] = useState(false);

  const all = plan.scopes.flatMap((s) => s.bindings);
  const counts = useMemo(() => ({
    ready: all.filter((b) => b.status === "ready").length,
    review: all.filter((b) => b.status === "review").length,
    unsupported: all.filter((b) => b.status === "unsupported").length + plan.unsupported.length,
  }), [plan]);
  const visible = (b: SpBindingItem) => b.status !== "unsupported" && (!hideUnused || b.match_count > 0 || selected.has(b.id));
  const toggle = (id: string) => setSelected((s) => {
    const next = new Set(s);
    if (next.has(id)) next.delete(id); else next.add(id);
    return next;
  });
  const selectReady = () => setSelected(new Set([
    ...all.filter((b) => b.status === "ready" && visible(b)).map((b) => b.id),
    ...plan.disabled_apps.filter((a) => a.status === "ready").map((a) => a.id),
    ...plan.library.filter((g) => g.used).map((g) => g.id),
  ]));
  const libraryIds = new Set(plan.library.map((g) => g.id));
  const chosen = [...selected].filter((id) => !libraryIds.has(id)).length;
  const unsupportedRows = [
    ...plan.scopes.flatMap((s) => s.bindings.filter((b) => b.status === "unsupported").map((b) => ({ id: b.id, name: b.name, where: targetText(s.target, s.name), note: b.notes?.[0], source: b.source }))),
    ...plan.disabled_apps.filter((a) => a.status === "unsupported").map((a) => ({ id: a.id, name: a.name, where: t("ui.sp.disabled_apps"), note: a.notes?.[0], source: a.rule })),
    ...plan.unsupported.map((u, i) => ({ id: `u${i}`, name: u.name, where: "", note: u.note, source: u.source ?? "" })),
  ];

  const row = (b: SpBindingItem) => (
    <div key={b.id} className={`sp-row ${open === b.id ? "open" : ""}`}>
      <label className="check sp-row-main">
        <input type="checkbox" checked={selected.has(b.id)} onChange={() => toggle(b.id)} />
        {b.binding && <PatternGlyph pattern={b.binding.pattern} size={28} />}
        <span className="sp-name">{b.name || describePattern(b.binding?.pattern ?? [])}</span>
        <span className="sp-trigger muted">{b.binding ? describePattern(b.binding.pattern) : ""}</span>
        <span className="sp-action">{b.binding ? actionSummary(b.binding.action) : ""}</span>
        {b.status !== "ready" && <Badge status={b.status} />}
        {!b.sp_active && <small className="muted sp-off">{t("ui.sp.sp_off")}</small>}
        {b.match_count > 0 && <small className="muted sp-count">{t("ui.sp.used", { count: b.match_count })}</small>}
      </label>
      <button type="button" className="link sp-more" aria-expanded={open === b.id} onClick={() => setOpen(open === b.id ? null : b.id)}>{t("ui.sp.source")}</button>
      {open === b.id && (
        <div className="sp-detail">
          {b.notes?.map((n, i) => <p key={i} className="field-help">{spNoteText(n)}</p>)}
          {b.source && <pre className="sp-source">{b.source}</pre>}
        </div>
      )}
    </div>
  );

  const scopeBlock = (s: SpScopeItem) => {
    const rows = s.bindings.filter(visible);
    if (rows.length === 0 || !s.target) return null;
    return (
      <section key={s.id} className="sp-scope">
        <h3>{targetText(s.target, s.name)}{s.target.type !== "global" && <small className="muted"> · {s.name}</small>}</h3>
        {s.notes?.map((n, i) => <p key={i} className="field-help">{spNoteText(n)}</p>)}
        {rows.map(row)}
      </section>
    );
  };

  const library = plan.library.filter((g) => !hideUnused || g.used || selected.has(g.id));
  return (
    <Modal title={t("ui.sp.title")} onClose={onClose} wide>
      <div className="modal-body sp-import">
        <p className="field-help">
          {t("ui.sp.version", { version: plan.version })} · {t("ui.sp.summary", counts)}
        </p>
        <div className="btn-row sp-tools">
          <label className="check"><input type="checkbox" checked={hideUnused} onChange={(e) => setHideUnused(e.target.checked)} />{t("ui.sp.hide_unused")}</label>
          <button type="button" className="link" onClick={selectReady}>{t("ui.sp.select_ready")}</button>
          <button type="button" className="link" onClick={() => setSelected(new Set())}>{t("ui.sp.select_none")}</button>
        </div>
        {counts.review > 0 && <p className="field-help">{t("ui.sp.review_help")}</p>}

        {plan.scopes.map(scopeBlock)}

        {library.length > 0 && (
          <section className="sp-scope">
            <h3>{t("ui.sp.library")}</h3>
            <p className="field-help">{t("ui.sp.library_help")}</p>
            {library.map((g) => (
              <label key={g.id} className="check sp-row-main">
                <input type="checkbox" checked={selected.has(g.id)} onChange={() => toggle(g.id)} />
                <PatternGlyph pattern={g.pattern} size={28} />
                <span className="sp-name">{g.name}</span>
              </label>
            ))}
          </section>
        )}

        {plan.disabled_apps.some((a) => a.status !== "unsupported") && (
          <section className="sp-scope">
            <h3>{t("ui.sp.disabled_apps")}</h3>
            {plan.disabled_apps.filter((a) => a.status !== "unsupported").map((a) => (
              <label key={a.id} className="check sp-row-main">
                <input type="checkbox" checked={selected.has(a.id)} onChange={() => toggle(a.id)} />
                <span className="sp-name">{a.exes?.join(", ")}</span>
                <span className="muted">{a.name}</span>
                {a.status !== "ready" && <Badge status={a.status} />}
              </label>
            ))}
          </section>
        )}

        {unsupportedRows.length > 0 && (
          <section className="sp-scope">
            <button type="button" className="link" aria-expanded={showUnsupported} onClick={() => setShowUnsupported(!showUnsupported)}>
              {showUnsupported ? "▾" : "▸"} {t("ui.sp.unsupported", { count: unsupportedRows.length })}
            </button>
            {showUnsupported && (
              <>
                <p className="field-help">{t("ui.sp.unsupported_help")}</p>
                {unsupportedRows.map((u) => (
                  <div key={u.id} className={`sp-row ${open === u.id ? "open" : ""}`}>
                    <div className="sp-row-main">
                      <span className="sp-name">{u.name}</span>
                      {u.where && <span className="muted">{u.where}</span>}
                      <span className="sp-reason">{u.note ? spNoteText(u.note) : ""}</span>
                    </div>
                    {u.source && <button type="button" className="link sp-more" aria-expanded={open === u.id} onClick={() => setOpen(open === u.id ? null : u.id)}>{t("ui.sp.source")}</button>}
                    {open === u.id && u.source && <pre className="sp-source">{u.source}</pre>}
                  </div>
                ))}
              </>
            )}
          </section>
        )}
      </div>
      <footer className="modal-foot btn-row">
        <select value={mode} aria-label={t("ui.sp.mode_merge")} onChange={(e) => setMode(e.target.value as "merge" | "replace")}>
          <option value="merge">{t("ui.sp.mode_merge")}</option>
          <option value="replace">{t("ui.sp.mode_replace")}</option>
        </select>
        <button type="button" className="btn primary" disabled={chosen === 0} onClick={() => onApply([...selected], mode)}>{t("ui.sp.import", { count: chosen })}</button>
        <button type="button" className="btn" onClick={onClose}>{t("common.cancel")}</button>
      </footer>
    </Modal>
  );
}
