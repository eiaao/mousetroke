import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { EngineStatus, Scope } from "../types";
import { fileName } from "../gesture";
import { currentLang, displayName, t } from "../i18n";
import { AppIcon, NavIcon, ScopeIcon } from "./Icons";
import { groupIndexOf, identityKey } from "../groups";
import { filterTree, groupOfSelection, memberFallbackName, sidebarTree, type NavChild, type NavNode } from "../sidebarTree";
import { useUpdateHint } from "../updateHint";
import { has } from "../platform";
import { ScrollPane } from "./ScrollPane";
import { cachedAppName, useAppName, useAppNames, useShownMembers } from "./Groups";
import { SidebarMenu, type NavCommand, type NavTarget } from "./SidebarMenu";
import { RenameInput } from "./RenameInput";
import { dropAt, memberKey, reordered, type DragSource, type Drop, type FolderBox, type RowBox } from "../sidebarDrag";

export type { NavCommand } from "./SidebarMenu";

/** `member`：分组里还没有单独设置的程序（没有独立手势），按程序标识打开。 */
export type View = { kind: "scope"; index: number } | { kind: "member"; exe: string } | { kind: "gestures" } | { kind: "prefs" } | { kind: "labs" } | { kind: "data" } | { kind: "stats" } | { kind: "about" };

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
function MemberItem({ exe, regex, on, onClick, menu, extra = "" }: { exe: string; regex: boolean; on: boolean; onClick: () => void; menu?: React.HTMLAttributes<HTMLButtonElement>; extra?: string }) {
  const name = useAppName(exe);
  const label = regex ? exe : name;
  return (
    <button type="button" className={`nav-item nav-child ${on ? "on" : ""} ${extra}`} onClick={onClick} data-tip={regex ? exe : [name, exe].join("\n")} {...menu}>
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
  onRename,
  onMenu,
  gestureSelected = false,
}: {
  /** 手势列表里选中了手势：F2 归手势列表（改手势名）。 */
  gestureSelected?: boolean;
  /** 在列表里改了分组或程序的名字。 */
  onRename: (index: number, name: string) => void;
  /** 右键菜单里的操作。 */
  onMenu: (cmd: NavCommand) => void;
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

  const [renaming, setRenaming] = useState<number | null>(null);
  const [menu, setMenu] = useState<{ target: NavTarget; x: number; y: number } | null>(null);
  const closeMenu = useCallback(() => setMenu(null), []);
  /** 右键或键盘（Shift+F10、菜单键）打开菜单。 */
  const menuProps = (target: NavTarget): React.HTMLAttributes<HTMLElement> => ({
    onContextMenu: (e) => {
      e.preventDefault();
      setMenu({ target, x: e.clientX, y: e.clientY });
    },
    onKeyDown: (e) => {
      if (e.key !== "ContextMenu" && !(e.key === "F10" && e.shiftKey)) return;
      e.preventDefault();
      const r = e.currentTarget.getBoundingClientRect();
      setMenu({ target, x: r.left + 12, y: r.bottom });
    },
  });
  // 拖动（#193）：程序拖进、拖出分组，分组之间调整顺序。用指针事件做：窗口开着文件拖入，
  // 原生 HTML 拖放在 WebView2 里会被拦下（与手势列表的拖动排序同样原因）
  type Dragging = { source: DragSource; scope?: Scope; exe?: string; label: string; x: number; y: number; drop: Drop | null };
  const pending = useRef<{ source: DragSource; scope?: Scope; exe?: string; label: string; x0: number; y0: number; active: boolean; drop: Drop | null } | null>(null);
  const [dragging, setDragging] = useState<Dragging | null>(null);
  const suppressClick = useRef(false);
  const onMenuRef = useRef(onMenu);
  onMenuRef.current = onMenu;
  // 拖动监听只挂一次，算顺序时要读最新的作用域列表
  const scopesRef = useRef(scopes);
  scopesRef.current = scopes;
  // 松手时按侧栏当前显示的顺序算新顺序（拖动只在没有搜索时可用，这里就是完整的列表）
  const nodesRef = useRef<NavNode[]>([]);
  useEffect(() => {
    let scroller = 0;
    const stopScroll = () => { window.clearInterval(scroller); scroller = 0; };
    const cancel = () => { pending.current = null; stopScroll(); setDragging(null); };
    const move = (e: PointerEvent) => {
      const p = pending.current;
      if (!p) return;
      if (!(e.buttons & 1)) return cancel();
      if (!p.active) {
        if (Math.hypot(e.clientX - p.x0, e.clientY - p.y0) < 5) return;
        p.active = true;
      }
      const treeEl = sidebar.current?.querySelector<HTMLElement>(".nav-tree");
      if (!treeEl) return;
      const tree = treeEl.getBoundingClientRect();
      const rows = (els: Iterable<HTMLElement>): RowBox[] => [...els].map((el) => {
        const r = el.getBoundingClientRect();
        return { key: el.dataset.app!, top: r.top, bottom: r.bottom };
      });
      const folders: FolderBox[] = [...treeEl.querySelectorAll<HTMLElement>(".nav-folder[data-group]")].map((f) => {
        const r = f.getBoundingClientRect();
        return { index: Number(f.dataset.group), top: r.top, head: f.querySelector(".nav-folder-row")!.getBoundingClientRect().bottom, bottom: r.bottom, rows: rows(f.querySelectorAll<HTMLElement>("[data-app]")) };
      });
      const tops = rows([...treeEl.querySelectorAll<HTMLElement>("[data-app]")].filter((el) => !el.closest(".nav-folder")));
      p.drop = dropAt(p.source, e.clientX, e.clientY, folders, tops, tree);
      setDragging({ source: p.source, scope: p.scope, exe: p.exe, label: p.label, x: e.clientX, y: e.clientY, drop: p.drop });
      // 贴着列表上下边时自动滚动
      const dir = e.clientY < tree.top + 24 ? -1 : e.clientY > tree.bottom - 24 ? 1 : 0;
      stopScroll();
      const view = treeEl.querySelector<HTMLElement>(".scroll-view");
      if (dir && view) scroller = window.setInterval(() => (view.scrollTop += dir * 8), 16);
    };
    const up = () => {
      const p = pending.current;
      cancel();
      if (!p?.active) return;
      suppressClick.current = true; // 松手后紧跟的点击不算选中
      const d = p.drop;
      if (!d) return;
      if (d.kind === "place" && p.source.kind === "app") {
        onMenuRef.current({ type: "place", exe: p.source.exe, group: d.group, keys: reordered(containerKeys(nodesRef.current, d.group), p.source.key, d.before) });
      } else if (d.kind === "order" && p.source.kind === "group") {
        const groups = nodesRef.current.flatMap((n) => (n.type === "group" ? [n.index] : []));
        onMenuRef.current({ type: "order", groups: reordered(groups, p.source.index, d.before) });
      }
    };
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || !pending.current?.active) return;
      e.stopPropagation();
      cancel();
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("keydown", key, true);
    return () => {
      cancel();
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("keydown", key, true);
    };
  }, []);
  /** 可拖动的条目：按下记下起点，移动超过 5 像素才算拖动。 */
  /** 一个列表（分组 `group` 的组内程序，-1 = 不在分组里的程序）在侧栏里的先后。 */
  const containerKeys = (all: NavNode[], group: number): string[] => {
    if (group >= 0) return (all.find((n) => n.type === "group" && n.index === group) as Extract<NavNode, { type: "group" }> | undefined)?.children.map(childKey) ?? [];
    return all.flatMap((n) => (n.type === "scope" && scopesRef.current[n.index]?.kind === "app" ? [memberKey(scopesRef.current[n.index].app!)] : []));
  };
  const dragProps = (source: DragSource, label: string, icon: { scope?: Scope; exe?: string }): React.HTMLAttributes<HTMLButtonElement> => ({
    onPointerDown: (e) => {
      suppressClick.current = false;
      // 搜索时列表只显示一部分，排出的序号会不完整
      if (e.button !== 0 || filtering) return;
      pending.current = { source, ...icon, label, x0: e.clientX, y0: e.clientY, active: false, drop: null };
    },
  });
  /** 拖完松手时浏览器紧接着派发的点击不当作选中。 */
  const clicked = (f: () => void) => () => {
    if (suppressClick.current) {
      suppressClick.current = false;
      return;
    }
    f();
  };
  const place = dragging?.drop?.kind === "place" && dragging.source.kind === "app" ? { ...dragging.drop, from: dragging.source.group, key: dragging.source.key } : null;
  // 换了列表才高亮：移进别的分组时高亮那个分组，移出分组时给列表加框
  const dropInto = place && place.group !== place.from ? place.group : null;
  const dropBefore = dragging?.drop?.kind === "order" ? dragging.drop.before : undefined;
  /** 插入线画在哪一行：`before` 那一行的上边，放到末尾时画在最后一行的下边。 */
  const lineAt = (key: string, container: number): "drop-before" | "drop-after" | "" => {
    if (!place || place.group !== container) return "";
    if (place.before === key) return "drop-before";
    if (place.before == null && containerKeys(nodesRef.current, container).filter((k) => k !== place.key).at(-1) === key) return "drop-after";
    return "";
  };

  const renamable = (i: number) => scopes[i]?.kind === "group" || scopes[i]?.kind === "app";
  // 选中分组或程序时按 F2 在列表里改名；在输入框里、有对话框时不接
  const viewIndex = view.kind === "scope" ? view.index : -1;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "F2" || e.defaultPrevented || gestureSelected || viewIndex < 0 || !renamable(viewIndex)) return;
      const el = e.target as HTMLElement | null;
      if (el?.closest?.("input, textarea, select, [contenteditable=true]") || document.querySelector("[role=dialog]")) return;
      e.preventDefault();
      setRenaming(viewIndex);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }); // eslint-disable-line react-hooks/exhaustive-deps
  const renameInput = (i: number) => (
    <div className={`nav-item nav-renaming ${scopes[i].kind === "app" && groupOfSelection({ scopes }, { index: i }) >= 0 ? "nav-child" : ""}`}>
      <ScopeIcon scope={scopes[i]} />
      <RenameInput initial={scopeTitle(scopes[i])} onDone={(name) => {
        setRenaming(null);
        if (name) onRename(i, name);
      }} />
    </div>
  );

  const closeSearch = () => { setQuery(""); setSearching(false); };
  const choose = (v: View) => { closeSearch(); onView(v); };
  const [expanded, setExpanded] = useExpanded();
  // 与分组页同一规则：内置模板带来、本机没装的成员不列出；用户自己加的程序照常列出（#170）
  const memberExes = useMemo(() => [...new Set(scopes.flatMap((s) => (s.kind === "group" ? (s.members ?? []).filter((m) => !m.regex).map((m) => m.exe) : [])))], [scopes]);
  const { shown } = useShownMembers(memberExes, scopes);
  const shownSet = new Set(shown);
  const nodes = sidebarTree({ scopes }, scopeTitle, currentLang(), (exe) => !shownSet.has(exe));
  nodesRef.current = nodes;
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

  const scopeItem = (i: number, child = false, container = -1) => {
    const s = scopes[i];
    if (renaming === i) return <div key={s.id}>{renameInput(i)}</div>;
    return (
      <button
        key={s.id}
        type="button"
        className={`nav-item ${child ? "nav-child" : ""} ${view.kind === "scope" && view.index === i ? "on" : ""} ${s.disabled ? "off" : ""} ${s.kind === "app" && s.app ? lineAt(memberKey(s.app), container) : ""}`}
        onClick={clicked(() => choose({ kind: "scope", index: i }))}
        data-tip={[scopeTitle(s), s.app?.exe].filter(Boolean).join("\n")}
        {...menuProps({ kind: "scope", index: i })}
        {...(s.kind === "app" && s.app ? { "data-app": memberKey(s.app) } : {})}
        {...(s.kind === "app" && s.app && !s.app.regex ? dragProps({ kind: "app", key: memberKey(s.app), exe: s.app.exe, group: groupIndexOf({ scopes }, s.app.exe) }, scopeTitle(s), { scope: s }) : {})}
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
  const childKey = (c: NavChild) => (c.type === "scope" ? memberKey(scopesRef.current[c.index].app!) : c.regex ? `re:${c.exe}` : memberKey({ exe: c.exe }));
  const childItem = (c: NavChild, group: number) =>
    c.type === "scope" ? (
      scopeItem(c.index, true, group)
    ) : (
      <MemberItem
        key={`m:${c.exe}`}
        exe={c.exe}
        regex={c.regex}
        on={!c.regex && view.kind === "member" && identityKey(view.exe) === identityKey(c.exe)}
        extra={lineAt(childKey(c), group)}
        menu={{ "data-app": childKey(c), ...(c.regex ? {} : { ...menuProps({ kind: "member", exe: c.exe }), ...dragProps({ kind: "app", key: childKey(c), exe: c.exe, group }, cachedAppName(c.exe) || memberFallbackName(c.exe), { exe: c.exe }) }) } as React.HTMLAttributes<HTMLButtonElement>}
        onClick={clicked(() => {
          if (c.regex) {
            const g = scopes.findIndex((s) => s.kind === "group" && (s.members ?? []).some((m) => m.regex && m.exe === c.exe));
            if (g >= 0) choose({ kind: "scope", index: g });
          } else choose({ kind: "member", exe: c.exe });
        })}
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

      <ScrollPane className={`nav-tree ${dropInto === -1 ? "drop-out" : ""}`} onContextMenu={(e) => {
        // 条目自己的右键菜单已处理（preventDefault）；这里只接空白处
        if (e.defaultPrevented) return;
        e.preventDefault();
        setMenu({ target: { kind: "blank" }, x: e.clientX, y: e.clientY });
      }}>
        {filtering && !tree.length && <p className="field-help">{t("ui.list.no_match", { query })}</p>}
        {tree.map((node) => {
          if (node.type === "scope") return scopeItem(node.index);
          const g = scopes[node.index];
          const open = filtering ? !folded.has(g.id) : expanded.has(g.id);
          const title = scopeTitle(g);
          return (
            <Fragment key={g.id}>
            {dropBefore === node.index && <div className="nav-drop-line" aria-hidden />}
            <div className={`nav-folder ${open ? "open" : ""} ${dropInto === node.index ? "drop-into" : ""}`} data-group={node.index}>
              <div className="nav-folder-row">
                {renaming === node.index ? renameInput(node.index) : <button
                  type="button"
                  className={`nav-item nav-folder-item ${view.kind === "scope" && view.index === node.index ? "on" : ""} ${g.disabled ? "off" : ""}`}
                  onClick={clicked(() => {
                    // 点已选中的分组：展开、收起来回切换；点别的分组：选中并展开（#193）
                    if (view.kind === "scope" && view.index === node.index) return toggleGroup(g.id, !open);
                    choose({ kind: "scope", index: node.index });
                    if (filtering || !open) setExpanded(g.id, true);
                  })}
                  data-tip={title}
                  {...menuProps({ kind: "scope", index: node.index })}
                  {...dragProps({ kind: "group", index: node.index }, title, { scope: g })}
                >
                  <ScopeIcon scope={g} />
                  <span className="nav-label">{title}</span>
                  {g.disabled ? (
                    <span className="nav-count nav-off" data-tip={t("ui.sidebar.disabled_badge")}>{t("ui.sidebar.disabled_badge")}</span>
                  ) : (
                    g.bindings.length > 0 && <span className="nav-count" data-tip={t("ui.sidebar.gesture_count", { count: g.bindings.length })}>{g.bindings.length}</span>
                  )}
                </button>}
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
              {open && node.children.length > 0 && <div className="nav-children" role="group" aria-label={title}>{node.children.map((c) => childItem(c, node.index))}</div>}
            </div>
            </Fragment>
          );
        })}
        {dropBefore === null && <div className="nav-drop-line" aria-hidden />}
      </ScrollPane>
      {dragging && createPortal(
        <div className="nav-drag-ghost" style={{ left: dragging.x + 14, top: dragging.y + 10 }} aria-hidden>
          {dragging.scope ? <ScopeIcon scope={dragging.scope} /> : <AppIcon exe={dragging.exe} size={16} />}
          <span>{dragging.label}</span>
          {dropInto != null && (
            <span className="nav-drag-hint">{dropInto < 0 ? t("ui.sidebar.drop_out") : t("ui.sidebar.drop_into", { group: scopeTitle(scopes[dropInto]) })}</span>
          )}
        </div>,
        document.body,
      )}
      {menu && (
        <SidebarMenu scopes={scopes} target={menu.target} x={menu.x} y={menu.y} title={scopeTitle} onClose={closeMenu} onCommand={onMenu}
          onRename={(i) => {
            if (filtering) closeSearch();
            const g = groupOfSelection({ scopes }, { index: i });
            if (g >= 0) setExpanded(scopes[g].id, true);
            setRenaming(i);
          }}
          onOpenMember={(exe) => choose({ kind: "member", exe })}
          onAddApp={onAddApp}
          onAddGroup={onAddGroup} />
      )}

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
        {has("labs") && <button type="button" className={`nav-item ${view.kind === "labs" ? "on" : ""}`} onClick={() => choose({ kind: "labs" })}>
          <NavIcon kind="labs" />
          <span className="nav-label" title={t("labs.title")}>{t("labs.title")}</span>
        </button>}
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
