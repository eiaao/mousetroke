import { useEffect, useMemo, useRef, useState } from "react";
import type { EngineStatus, Scope } from "../types";
import { fileName } from "../gesture";
import { currentLang, displayName, t } from "../i18n";
import { AppIcon, NavIcon, ScopeIcon } from "./Icons";
import { identityKey } from "../groups";
import { filterTree, groupOfSelection, sidebarTree, type NavChild } from "../sidebarTree";
import { useUpdateHint } from "../updateHint";
import { ScrollPane } from "./ScrollPane";
import { cachedAppName, useAppName, useAppNames, useShownMembers } from "./Groups";

/** `member`：分组里还没有单独设置的程序（没有独立手势），按程序标识打开。 */
export type View = { kind: "scope"; index: number } | { kind: "member"; exe: string } | { kind: "gestures" } | { kind: "prefs" } | { kind: "data" } | { kind: "stats" } | { kind: "about" };

const EXPANDED_KEY = "mousetroke.sidebar.expanded";

/** 展开的分组（按分组 id 记在本机，不写进配置）。 */
function useExpanded(): [Set<string>, (id: string, open: boolean) => void] {
  const [open, setOpen] = useState<Set<string>>(() => {
    try {
      return new Set(JSON.parse(localStorage.getItem(EXPANDED_KEY) ?? "[]"));
    } catch {
      return new Set();
    }
  });
  const set = (id: string, on: boolean) =>
    setOpen((prev) => {
      if (prev.has(id) === on) return prev;
      const next = new Set(prev);
      if (on) next.add(id);
      else next.delete(id);
      try {
        localStorage.setItem(EXPANDED_KEY, JSON.stringify([...next]));
      } catch {
        // 存不了就只在本次会话里记住
      }
      return next;
    });
  return [open, set];
}

/** 分组成员（没有单独设置）的一行：显示名在 Mac 上要异步取。 */
function MemberItem({ exe, regex, on, onClick }: { exe: string; regex: boolean; on: boolean; onClick: () => void }) {
  const name = useAppName(exe);
  const label = regex ? exe : name;
  return (
    <button type="button" className={`nav-item nav-child ${on ? "on" : ""}`} onClick={onClick} data-tip={regex ? exe : [name, exe].join("\n")}>
      <AppIcon exe={regex ? undefined : exe} size={16} />
      <span className="nav-label">{label}</span>
    </button>
  );
}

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
  const [query, setQuery] = useState("");
  const [searching, setSearching] = useState(false);
  const [adding, setAdding] = useState(false);
  const [showSaved, setShowSaved] = useState(false);
  const header = useRef<HTMLDivElement>(null);
  const sidebar = useRef<HTMLElement>(null);
  const filtering = !!query.trim();

  useEffect(() => {
    setShowSaved(saveState === "saved");
    if (saveState !== "saved") return;
    const timer = window.setTimeout(() => setShowSaved(false), 2000);
    return () => window.clearTimeout(timer);
  }, [saveState]);

  useEffect(() => {
    if (!adding) return;
    const dismiss = (e: PointerEvent) => {
      if (!header.current?.contains(e.target as Node)) setAdding(false);
    };
    document.addEventListener("pointerdown", dismiss);
    return () => document.removeEventListener("pointerdown", dismiss);
  }, [adding]);

  const closeSearch = () => { setQuery(""); setSearching(false); };
  const choose = (v: View) => { closeSearch(); onView(v); };
  const [expanded, setExpanded] = useExpanded();
  // 与分组页同一规则：内置模板带来、本机没装的成员不列出；用户自己加的程序照常列出（#170）
  const memberExes = useMemo(() => [...new Set(scopes.flatMap((s) => (s.kind === "group" ? (s.members ?? []).filter((m) => !m.regex).map((m) => m.exe) : [])))], [scopes]);
  const { shown } = useShownMembers(memberExes, scopes);
  const shownSet = new Set(shown);
  const nodes = sidebarTree({ scopes }, scopeTitle, currentLang(), (exe) => !shownSet.has(exe));
  useAppNames(memberExes, searching);
  const tree = filterTree(nodes, scopes, scopeTitle, query, cachedAppName);
  const [folded, setFolded] = useState<Set<string>>(new Set());
  const toggleGroup = (id: string, open: boolean) => {
    if (!filtering) return setExpanded(id, open);
    const next = new Set(folded);
    if (open) next.delete(id); else next.add(id);
    setFolded(next);
  };
  // 选中分组里的程序时展开它所在的分组（之后仍可手动收起）
  const selGroup = view.kind === "scope" ? groupOfSelection({ scopes }, { index: view.index }) : view.kind === "member" ? groupOfSelection({ scopes }, { exe: view.exe }) : -1;
  const selGroupId = selGroup >= 0 ? scopes[selGroup]?.id : undefined;
  useEffect(() => {
    if (selGroupId) setExpanded(selGroupId, true);
  }, [selGroupId]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    if (!filtering) sidebar.current?.querySelector(".nav-tree .nav-item.on")?.scrollIntoView?.({ block: "nearest" });
  }, [view, filtering, selGroupId && expanded.has(selGroupId)]);

  const scopeItem = (i: number, child = false) => {
    const s = scopes[i];
    return (
      <button
        key={s.id}
        type="button"
        className={`nav-item ${child ? "nav-child" : ""} ${view.kind === "scope" && view.index === i ? "on" : ""} ${s.disabled ? "off" : ""}`}
        onClick={() => choose({ kind: "scope", index: i })}
        data-tip={[scopeTitle(s), s.app?.exe].filter(Boolean).join("\n")}
      >
        <ScopeIcon scope={s} />
        <span className="nav-label">{scopeTitle(s)}</span>
        {s.disabled ? (
          <span className="nav-count nav-off" data-tip={t("ui.sidebar.disabled_badge")}>{t("ui.sidebar.disabled_badge")}</span>
        ) : (
          s.bindings.length > 0 && <span className="nav-count" data-tip={t("ui.sidebar.gesture_count", { count: s.bindings.length })}>{s.bindings.length}</span>
        )}
      </button>
    );
  };
  const childItem = (c: NavChild) =>
    c.type === "scope" ? (
      scopeItem(c.index, true)
    ) : (
      <MemberItem
        key={`m:${c.exe}`}
        exe={c.exe}
        regex={c.regex}
        on={!c.regex && view.kind === "member" && identityKey(view.exe) === identityKey(c.exe)}
        onClick={() => {
          if (c.regex) {
            const g = scopes.findIndex((s) => s.kind === "group" && (s.members ?? []).some((m) => m.regex && m.exe === c.exe));
            if (g >= 0) choose({ kind: "scope", index: g });
          } else choose({ kind: "member", exe: c.exe });
        }}
      />
    );

  return (
    <nav ref={sidebar} className="sidebar" aria-label={t("ui.sidebar.aria")}>
      <div className="brand">
        <Logo />
        <span>Mousetroke</span>
      </div>

      <div className="nav-heading" ref={header}
        onBlur={(e) => { if (!e.currentTarget.contains(e.relatedTarget)) setAdding(false); }}
        onKeyDown={(e) => {
          if (e.key === "Escape" && (searching || adding)) {
            e.stopPropagation();
            if (searching) closeSearch();
            else { setAdding(false); header.current?.querySelector<HTMLButtonElement>("[aria-expanded]")?.focus(); }
          }
        }}>
        {searching ? (
          <div className="nav-search">
            <NavIcon kind="search" />
            <input autoFocus value={query} placeholder={t("ui.sidebar.search")} aria-label={t("ui.sidebar.search")}
              onChange={(e) => {
                setQuery(e.target.value);
                setFolded(new Set());
                sidebar.current?.querySelector(".nav-tree .scroll-view")?.scrollTo?.(0, 0);
              }} />
            <button type="button" className="icon-btn" onClick={closeSearch} aria-label={t("common.close")}>×</button>
          </div>
        ) : (
          <>
            <span className="nav-label">{t("ui.sidebar.where")}</span>
            <button type="button" className="icon-btn" onClick={() => { setSearching(true); setAdding(false); }}
              aria-label={t("ui.sidebar.search")} data-tip={t("ui.sidebar.search")}><NavIcon kind="search" /></button>
            <button type="button" className="icon-btn" onClick={() => setAdding(!adding)} aria-expanded={adding}
              aria-label={t("ui.sidebar.add")} data-tip={t("ui.sidebar.add")}><NavIcon kind="add" /></button>
            {adding && (
              <div className="nav-add" role="group" aria-label={t("ui.sidebar.add")}>
                <button type="button" onClick={() => { setAdding(false); onAddApp(); }}><NavIcon kind="add-app" />{t("ui.sidebar.add_app")}</button>
                <button type="button" onClick={() => { setAdding(false); onAddGroup(); }}><NavIcon kind="add-group" />{t("ui.sidebar.add_group")}</button>
              </div>
            )}
          </>
        )}
      </div>

      <ScrollPane className="nav-tree">
        {filtering && !tree.length && <p className="field-help">{t("ui.list.no_match", { query })}</p>}
        {tree.map((node) => {
          if (node.type === "scope") return scopeItem(node.index);
          const g = scopes[node.index];
          const open = filtering ? !folded.has(g.id) : expanded.has(g.id);
          const title = scopeTitle(g);
          return (
            <div key={g.id} className={`nav-folder ${open ? "open" : ""}`}>
              <div className="nav-folder-row">
                <button
                  type="button"
                  className={`nav-item nav-folder-item ${view.kind === "scope" && view.index === node.index ? "on" : ""} ${g.disabled ? "off" : ""}`}
                  onClick={() => {
                    choose({ kind: "scope", index: node.index });
                    if (filtering || !open) setExpanded(g.id, true);
                  }}
                  data-tip={title}
                >
                  <ScopeIcon scope={g} />
                  <span className="nav-label">{title}</span>
                  {g.disabled ? (
                    <span className="nav-count nav-off" data-tip={t("ui.sidebar.disabled_badge")}>{t("ui.sidebar.disabled_badge")}</span>
                  ) : (
                    g.bindings.length > 0 && <span className="nav-count" data-tip={t("ui.sidebar.gesture_count", { count: g.bindings.length })}>{g.bindings.length}</span>
                  )}
                </button>
                <button
                  type="button"
                  className="nav-twisty"
                  aria-expanded={open}
                  aria-label={t(open ? "ui.sidebar.collapse" : "ui.sidebar.expand", { name: title })}
                  data-tip={t(open ? "ui.sidebar.collapse" : "ui.sidebar.expand", { name: title })}
                  onClick={() => toggleGroup(g.id, !open)}
                >
                  <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden>
                    <path d="M3.5 2 6.5 5 3.5 8" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
                  </svg>
                </button>
              </div>
              {open && node.children.length > 0 && <div className="nav-children" role="group" aria-label={title}>{node.children.map(childItem)}</div>}
            </div>
          );
        })}
      </ScrollPane>

      <div className="nav-group nav-bottom">
        <button type="button" className={`nav-item ${view.kind === "gestures" ? "on" : ""}`} onClick={() => choose({ kind: "gestures" })}>
          <NavIcon kind="gestures" />
          <span className="nav-label">{t("ui.sidebar.gestures")}</span>
          {gesturesNew ? <span className="nav-count nav-new">{t("ui.sidebar.new_badge")}</span> : gestureCount > 0 && <span className="nav-count">{gestureCount}</span>}
        </button>
        <button type="button" className={`nav-item ${view.kind === "prefs" ? "on" : ""}`} onClick={() => choose({ kind: "prefs" })}>
          <NavIcon kind="prefs" />
          {t("ui.sidebar.prefs")}
        </button>
        <button type="button" className={`nav-item ${view.kind === "data" ? "on" : ""}`} onClick={() => choose({ kind: "data" })}>
          <NavIcon kind="data" />
          {t("ui.sidebar.data")}
        </button>
        <button type="button" className={`nav-item ${view.kind === "stats" ? "on" : ""}`} onClick={() => choose({ kind: "stats" })}>
          <NavIcon kind="stats" />
          {t("ui.sidebar.stats")}
        </button>
        <button type="button" className={`nav-item ${view.kind === "about" ? "on" : ""}`} onClick={() => choose({ kind: "about" })}>
          <NavIcon kind="about" />
          {t("ui.sidebar.about")}
          {updateHint && <span className="nav-update-dot" role="img" aria-label={t("ui.sidebar.update_badge")} data-tip={t("ui.sidebar.update_badge")} />}
        </button>
      </div>

      <div className="status" aria-live="polite">
        <div hidden={engine.running && (showSaved || (saveState !== "idle" && saveState !== "saved"))} className={`status-engine ${engine.running ? "ok" : "off"}`}>
          <span className="dot" aria-hidden />
          {engine.running ? t("ui.sidebar.engine_on") : t("ui.sidebar.engine_off")}
          {!engine.running && engine.exeFound && (
            <button type="button" className="link" onClick={onStartEngine}>
              {t("ui.sidebar.start_engine")}
            </button>
          )}
        </div>
        <div className={`status-save ${saveState}`}>
          {saveState === "saving" ? t("ui.sidebar.saving") : saveState === "saved" && showSaved ? t("ui.sidebar.saved") : saveState === "error" ? t("ui.sidebar.save_failed") : saveState === "incomplete" ? t("ui.pattern.unsaved") : ""}
        </div>
      </div>
    </nav>
  );
}
