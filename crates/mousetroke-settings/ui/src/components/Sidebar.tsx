import type { EngineStatus, Scope } from "../types";
import { fileName } from "../gesture";
import { currentLang, displayName, t } from "../i18n";
import { NavIcon, ScopeIcon } from "./Icons";
import { groupIndexOf } from "../groups";
import { useUpdateHint } from "../updateHint";

export type View = { kind: "scope"; index: number } | { kind: "gestures" } | { kind: "prefs" } | { kind: "data" } | { kind: "stats" } | { kind: "about" };

export function scopeTitle(s: Scope): string {
  if (s.kind === "global") return t("scope.global");
  if (s.kind === "special") return s.special === "taskbar" ? t("scope.taskbar") : t("scope.desktop");
  if (s.kind === "group") return displayName(s.name, s.name_key) || t("ui.groups.unnamed");
  return displayName(s.name, s.name_key) || fileName(s.app?.exe ?? "") || t("scope.unnamed_app");
}

function Logo() {
  return (
    <svg width="22" height="22" viewBox="0 0 32 32" aria-hidden>
      <rect width="32" height="32" rx="7" fill="var(--trail)" />
      <polyline points="7,11 13.5,21 19,13 25,21" fill="none" stroke="#fff" strokeWidth="3.4" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

export function Sidebar({
  scopes,
  view,
  onView,
  onAddApp,
  onAddGroup,
  engine,
  onStartEngine,
  saveState,
  gestureCount,
  gesturesNew,
}: {
  /** 手势库中的手势数。 */
  gestureCount: number;
  /** 老用户还没建库、也没看过手势库页时显示"新"标记。 */
  gesturesNew: boolean;
  scopes: Scope[];
  view: View;
  onView: (v: View) => void;
  onAddApp: () => void;
  onAddGroup: () => void;
  engine: EngineStatus;
  onStartEngine: () => void;
  saveState: "idle" | "saving" | "saved" | "error" | "incomplete";
}) {
  const updateHint = useUpdateHint();
  // 通用在最前，其次特殊区域，然后分组（按配置顺序，与引擎取第一个命中的分组一致），再按名称排列应用（排序跟随当前语言）
  const order = scopes
    .map((s, i) => ({ s, i }))
    .sort((a, b) => {
      const rank = (s: Scope) => (s.kind === "global" ? 0 : s.kind === "special" ? 1 : s.kind === "group" ? 2 : 3);
      if (a.s.kind === "group" && b.s.kind === "group") return a.i - b.i;
      return rank(a.s) - rank(b.s) || scopeTitle(a.s).localeCompare(scopeTitle(b.s), currentLang());
    });
  return (
    <nav className="sidebar" aria-label={t("ui.sidebar.aria")}>
      <div className="brand">
        <Logo />
        <span>Mousetroke</span>
      </div>

      <div className="nav-group">
        <div className="nav-heading">{t("ui.sidebar.where")}</div>
        <div className="nav-actions" role="group" aria-label={t("ui.sidebar.where")}>
          <button type="button" className="nav-action" onClick={onAddApp} aria-label={t("ui.sidebar.add_app")} data-tip={t("ui.sidebar.add_app")}>
            <NavIcon kind="add-app" />
            <span>{t("ui.sidebar.add_app_short")}</span>
          </button>
          <button type="button" className="nav-action" onClick={onAddGroup} aria-label={t("ui.sidebar.add_group")} data-tip={t("ui.sidebar.add_group")}>
            <NavIcon kind="add-group" />
            <span>{t("ui.sidebar.add_group_short")}</span>
          </button>
        </div>
        {order.map(({ s, i }) => (
          <button
            key={s.id}
            type="button"
            className={`nav-item ${view.kind === "scope" && view.index === i ? "on" : ""} ${s.disabled ? "off" : ""}`}
            onClick={() => onView({ kind: "scope", index: i })}
            data-tip={[scopeTitle(s), s.app?.exe].filter(Boolean).join("\n")}
          >
            <ScopeIcon scope={s} />
            <span className="nav-label">{scopeTitle(s)}</span>
            {s.kind === "app" && s.app && (() => {
              const g = groupIndexOf({ scopes }, s.app.exe);
              return g >= 0 ? <span className="nav-group-tag" data-tip={t("ui.groups.tag_tip", { group: scopeTitle(scopes[g]) })}>{scopeTitle(scopes[g])}</span> : null;
            })()}
            {s.disabled ? <span className="nav-count nav-off" data-tip={t("ui.sidebar.disabled_badge")}>{t("ui.sidebar.disabled_badge")}</span> : <span className="nav-count">{s.bindings.length}</span>}
          </button>
        ))}
      </div>

      <div className="nav-group nav-bottom">
        <button type="button" className={`nav-item ${view.kind === "gestures" ? "on" : ""}`} onClick={() => onView({ kind: "gestures" })}>
          <NavIcon kind="gestures" />
          <span className="nav-label">{t("ui.sidebar.gestures")}</span>
          {gesturesNew ? <span className="nav-count nav-new">{t("ui.sidebar.new_badge")}</span> : gestureCount > 0 && <span className="nav-count">{gestureCount}</span>}
        </button>
        <button type="button" className={`nav-item ${view.kind === "prefs" ? "on" : ""}`} onClick={() => onView({ kind: "prefs" })}>
          <NavIcon kind="prefs" />
          {t("ui.sidebar.prefs")}
        </button>
        <button type="button" className={`nav-item ${view.kind === "data" ? "on" : ""}`} onClick={() => onView({ kind: "data" })}>
          <NavIcon kind="data" />
          {t("ui.sidebar.data")}
        </button>
        <button type="button" className={`nav-item ${view.kind === "stats" ? "on" : ""}`} onClick={() => onView({ kind: "stats" })}>
          <NavIcon kind="stats" />
          {t("ui.sidebar.stats")}
        </button>
        <button type="button" className={`nav-item ${view.kind === "about" ? "on" : ""}`} onClick={() => onView({ kind: "about" })}>
          <NavIcon kind="about" />
          {t("ui.sidebar.about")}
          {updateHint && <span className="nav-update-dot" role="img" aria-label={t("ui.sidebar.update_badge")} data-tip={t("ui.sidebar.update_badge")} />}
        </button>
      </div>

      <div className="status">
        <div className={`status-engine ${engine.running ? "ok" : "off"}`}>
          <span className="dot" aria-hidden />
          {engine.running ? t("ui.sidebar.engine_on") : t("ui.sidebar.engine_off")}
          {!engine.running && engine.exeFound && (
            <button type="button" className="link" onClick={onStartEngine}>
              {t("ui.sidebar.start_engine")}
            </button>
          )}
        </div>
        <div className="status-save" aria-live="polite">
          {saveState === "saving" ? t("ui.sidebar.saving") : saveState === "saved" ? t("ui.sidebar.saved") : saveState === "error" ? t("ui.sidebar.save_failed") : saveState === "incomplete" ? t("ui.pattern.unsaved") : ""}
        </div>
      </div>
    </nav>
  );
}
