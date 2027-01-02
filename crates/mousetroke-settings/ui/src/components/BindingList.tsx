import { primaryModifier } from "../platform";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { Binding, FullscreenPolicy, MouseButton, Scope, Step } from "../types";
import { actionKeys, presetDefinition, presetTypeLabel } from "../actions";
import { EDGE, actionDetail, actionSummary, buttonName, decompose, describePattern, edgeName, fileName, hasConflictPattern } from "../gesture";
import { currentLang, displayName, t } from "../i18n";
import { has } from "../platform";
import { PatternGlyph } from "./Glyph";
import { AppIcon, EdgeIcon, EditIcon, GroupIcon, MouseIcon, TrashIcon } from "./Icons";
import { Caps } from "./KeysInput";
import { scopeTitle } from "./Sidebar";
import { useShownMembers } from "./Groups";
import { InfoTip } from "./Tip";
import { RenameInput } from "./RenameInput";
import { api } from "../api";
import { LIST_SORTS, sortRows, usageTotals, type ListSort } from "../listOrder";
import { matchText } from "../pinyin";

const SORT_KEY = "mousetroke.list.sort";

/** 列表排序方式记在本机（所有作用域共用），不写进配置。 */
function useListSort(): [ListSort, (s: ListSort) => void] {
  const [sort, setSort] = useState<ListSort>(() => {
    try {
      const saved = localStorage.getItem(SORT_KEY) as ListSort | null;
      return saved && LIST_SORTS.includes(saved) ? saved : "manual";
    } catch {
      return "manual";
    }
  });
  return [sort, (next) => {
    setSort(next);
    try {
      localStorage.setItem(SORT_KEY, next);
    } catch {
      // 存不了就只在本次会话里记住
    }
  }];
}

/** 列表分类：鼠标手势（按住某个键画）/ 触发角（推到屏幕边角）。 */
export type ListTab = "gesture" | "edge";
/** 筛选："all" | `btn:<键>` | `edge:<位标志>` */
export type ListFilter = string;

const BUTTON_ORDER: MouseButton[] = ["right", "middle", "x1", "x2", "left"];
const EDGE_ORDER = [EDGE.leftTop, EDGE.top, EDGE.rightTop, EDGE.left, EDGE.right, EDGE.leftBottom, EDGE.bottom, EDGE.rightBottom];

/** 绑定的分类与筛选键。 */
function classify(b: Binding): { tab: ListTab; key: string } {
  const t0 = decompose(b.pattern).trigger;
  return t0.kind === "edge" ? { tab: "edge", key: `edge:${t0.edge}` } : { tab: "gesture", key: `btn:${t0.button}` };
}

/** 可以按程序禁用的鼠标键（#290）；左键按下本来就交给程序，不提供。 */
const DISABLABLE: MouseButton[] = ["right", "middle", "x1", "x2"];

/** 起手的鼠标键：第一个按下的鼠标键（含“边 + 键”），与 `cheatsheet::sheet` 一致。 */
function firstButton(b: Binding): MouseButton | undefined {
  const press = b.pattern.find((s) => s.type === "press" && s.key.startsWith("mouse:"));
  return press?.type === "press" ? (press.key.slice(6) as MouseButton) : undefined;
}

export function BindingList({
  scope,
  allScopes,
  pauseOnFullscreen,
  tab,
  onTab,
  filter,
  onFilter,
  selected,
  onSelect,
  onOpen,
  onAdd,
  onDelete,
  onDuplicate,
  onTransfer,
  onRename,
  onToggle,
  onMove,
  onScopeChange,
  onDeleteScope,
  clash,
  groupPanel,
  scopeExtra,
  group,
  onIconClick,
}: {
  scope: Scope;
  /** 全部作用域：分组成员里单独设置过的程序照常计数（与侧栏一致）。 */
  allScopes: Scope[];
  pauseOnFullscreen: boolean;
  tab: ListTab;
  onTab: (t: ListTab) => void;
  filter: ListFilter;
  onFilter: (f: ListFilter) => void;
  selected: number | null;
  onSelect: (i: number | null) => void;
  /** 打开编辑面板（双击、Enter、编辑按钮、右键菜单）。 */
  onOpen: (i: number) => void;
  /** 新建：按当前分类/筛选给出初始模式。 */
  onAdd: (pattern: Step[]) => void;
  onDelete: (i: number) => void;
  onDuplicate: (i: number) => void;
  onTransfer: (i: number) => void;
  /** 在列表里改了手势的名字（#193）。 */
  onRename: (i: number, name: string) => void;
  onToggle: (i: number) => void;
  /** 手动排序：把 from 处的绑定移到 to 处的前面（to = 数量时放到最后）。 */
  onMove: (from: number, to: number) => void;
  onScopeChange: (f: (s: Scope) => Scope, coalesce?: string) => void;
  onDeleteScope: () => void;
  /** 冲突表（由上层计算一次，编辑面板与列表共用）。 */
  clash: Map<number, number[]>;
  /** 分组页的成员区、程序页的所属分组（由上层组合）。 */
  groupPanel?: React.ReactNode;
  /** 设置栏里追加的一项（程序页的“所属分组”）。 */
  scopeExtra?: React.ReactNode;
  /** 程序所属的分组（“全屏时”跟随分组；分组禁用的鼠标键在程序页锁定）。 */
  group?: Scope;
  /** 分组页点图标：打开图标选择。 */
  onIconClick?: () => void;
}) {
  const [query, setQuery] = useState("");
  // 按 uiId 记住目标：菜单打开期间撤销会改变下标
  const [context, setContext] = useState<{ uiId: string; x: number; y: number } | null>(null);
  // 在行里改名的手势（按 uiId 记，撤销会改变下标）
  const [renaming, setRenaming] = useState<string | null>(null);
  // 选中手势时按 F2 改名；在输入框里、有对话框时不接
  useEffect(() => {
    const uiId = selected != null ? scope.bindings[selected]?.uiId : undefined;
    if (!uiId) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "F2" || e.defaultPrevented) return;
      const el = e.target as HTMLElement | null;
      if (el?.closest?.("input, textarea, select, [contenteditable=true]") || document.querySelector("[role=dialog]")) return;
      e.preventDefault();
      setRenaming(uiId);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [selected, scope.bindings]);
  const contextIndex = context ? scope.bindings.findIndex((b) => b.uiId === context.uiId) : -1;
  useEffect(() => {
    if (context && contextIndex < 0) setContext(null);
  }, [context, contextIndex]);
  const search = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLUListElement>(null);
  const contextRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!context) return;
    contextRef.current?.querySelector<HTMLButtonElement>("button")?.focus();
    const close = (e: MouseEvent) => { if (!contextRef.current?.contains(e.target as Node)) setContext(null); };
    const escape = (e: KeyboardEvent) => { if (e.key === "Escape") { e.stopPropagation(); setContext(null); } };
    window.addEventListener("mousedown", close);
    window.addEventListener("keydown", escape, true);
    return () => { window.removeEventListener("mousedown", close); window.removeEventListener("keydown", escape, true); };
  }, [context]);
  useLayoutEffect(() => {
    if (!context || !contextRef.current) return;
    const rect = contextRef.current.getBoundingClientRect();
    const x = Math.max(8, Math.min(context.x, window.innerWidth - rect.width - 8));
    const y = Math.max(8, Math.min(context.y, window.innerHeight - rect.height - 8));
    if (x !== context.x || y !== context.y) setContext({ ...context, x, y });
  }, [context]);

  const classes = useMemo(() => scope.bindings.map(classify), [scope.bindings]);
  const tabCount = (t0: ListTab) => classes.filter((c) => c.tab === t0).length;
  // 边角分类不显示时（平台不支持又没有这类绑定）不能停在上面
  const edgeHidden = !has("edges") && tabCount("edge") === 0;
  useEffect(() => {
    if (edgeHidden && tab === "edge") onTab("gesture");
  }, [edgeHidden, tab]); // eslint-disable-line react-hooks/exhaustive-deps

  // 当前分类下出现过的筛选项及数量（按固定顺序）
  const filters = useMemo(() => {
    const count = new Map<string, number>();
    classes.forEach((c) => c.tab === tab && count.set(c.key, (count.get(c.key) ?? 0) + 1));
    const keys = tab === "gesture" ? BUTTON_ORDER.map((b) => `btn:${b}`) : EDGE_ORDER.map((e) => `edge:${e}`);
    const off = scope.bindings.filter((b, i) => b.disabled && !b.draft && classes[i].tab === tab).length;
    return [...keys.filter((k) => count.has(k)).map((k) => ({ key: k, n: count.get(k)! })), ...(off ? [{ key: "off", n: off }] : [])];
  }, [classes, tab, scope.bindings]);
  const activeFilter = filters.some((f) => f.key === filter) ? filter : "all";

  const lang = currentLang();
  const [sort, setSort] = useListSort();
  // 使用次数：选了按使用次数排序时才读统计
  const [usage, setUsage] = useState<Record<string, number> | undefined>(undefined);
  useEffect(() => {
    if (sort !== "usage") return;
    let live = true;
    api.usageStats().then((st) => live && setUsage(usageTotals(st)), () => live && setUsage({}));
    return () => {
      live = false;
    };
  }, [sort]);
  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return scope.bindings
      .map((b, i) => ({ b, i }))
      .filter(({ b, i }) => classes[i].tab === tab && (activeFilter === "all" || classes[i].key === activeFilter || (activeFilter === "off" && !!b.disabled && !b.draft)))
      // 按界面上显示的名字搜（内置名随语言翻译，b.name 只是导入时那种语言的文字）
      .filter(
        ({ b }) =>
          !q ||
          matchText(displayName(b.name, b.name_key), q) ||
          matchText(describePattern(b.pattern), q) ||
          matchText(actionSummary(b.action), q) ||
          (!b.secured && matchText(searchDetail(b), q)),
      );
    // lang：画法描述、动作摘要、内置名都随语言变化，切换语言后要重新匹配
  }, [scope.bindings, classes, tab, activeFilter, query, lang]);
  const visible = useMemo(() => sortRows(filtered, sort, { name: (b) => displayName(b.name, b.name_key), lang, usage }), [filtered, sort, lang, usage]);

  // 拖拽调整顺序（#170）：只在手动顺序、没有搜索时可用。用指针事件实现：
  // 窗口开着文件拖入（把程序拖进来添加），原生 HTML 拖放在 WebView2 里会被拦下。
  const canDrag = sort === "manual" && !query.trim() && visible.length > 1;
  const drag = useRef<{ from: number; y: number; active: boolean } | null>(null);
  const [dragging, setDraggingState] = useState<{ from: number; to: number } | null>(null);
  const draggingRef = useRef<{ from: number; to: number } | null>(null);
  const setDragging = (next: { from: number; to: number } | null) => {
    draggingRef.current = next;
    setDraggingState(next);
  };
  const suppressClick = useRef(false);
  const dropTarget = (y: number): number | null => {
    const rows = [...(listRef.current?.querySelectorAll<HTMLElement>(".row[data-index]") ?? [])];
    if (!rows.length) return null;
    for (const row of rows) {
      const r = row.getBoundingClientRect();
      if (y < r.top + r.height / 2) return Number(row.dataset.index);
    }
    return Number(rows[rows.length - 1].dataset.index) + 1;
  };
  const dragHandlers = (i: number) =>
    canDrag
      ? {
          onPointerDown: (e: React.PointerEvent<HTMLLIElement>) => {
            if (e.button !== 0 || (e.target as Element).closest("button, input, a")) return;
            drag.current = { from: i, y: e.clientY, active: false };
            // 按下就捕获指针：快速拖动会一步离开这一行（甚至整段列表），
            // 等挪动 4px 激活时再捕获就跟丢、拖不动了
            e.currentTarget.setPointerCapture(e.pointerId);
          },
          onPointerMove: (e: React.PointerEvent<HTMLLIElement>) => {
            const d = drag.current;
            if (!d) return;
            // 左键已不在按着（异常时序）就放弃这次拖动
            if (!(e.buttons & 1)) {
              drag.current = null;
              setDragging(null);
              return;
            }
            if (!d.active) {
              if (Math.abs(e.clientY - d.y) < 4) return;
              d.active = true;
            }
            const to = dropTarget(e.clientY);
            const cur = draggingRef.current;
            if (to != null && (cur?.to !== to || cur.from !== d.from)) setDragging({ from: d.from, to });
          },
          onPointerUp: () => {
            const d = drag.current;
            drag.current = null;
            if (!d?.active) return;
            // 拖完松手时浏览器紧接着会派发一次点击，不当作选中；没派发也在下一轮清掉
            suppressClick.current = true;
            setTimeout(() => (suppressClick.current = false));
            const cur = draggingRef.current;
            setDragging(null);
            if (cur) onMove(cur.from, cur.to);
          },
          onPointerCancel: () => {
            drag.current = null;
            setDragging(null);
          },
        }
      : {};

  const add = () => {
    const [kind, val] = activeFilter.split(":");
    if (tab === "edge") onAdd([{ type: "edge", edge: kind === "edge" ? Number(val) : EDGE.leftBottom }]);
    else onAdd([{ type: "press", key: `mouse:${kind === "btn" ? val : "right"}` }]);
  };
  const addLabel = tab === "edge" ? t("ui.list.add_edge") : t("ui.list.add_gesture");

  // Ctrl+F 聚焦搜索
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (primaryModifier(e) && e.key.toLowerCase() === "f") {
        e.preventDefault();
        search.current?.focus();
        search.current?.select();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // 选中项滚动到可见
  useEffect(() => {
    listRef.current?.querySelector(".row.on")?.scrollIntoView({ block: "nearest" });
  }, [selected]);

  const onListKey = (e: React.KeyboardEvent) => {
    const pos = visible.findIndex((v) => v.i === selected);
    if ((e.key === "ArrowDown" || e.key === "ArrowUp") && e.altKey) {
      // Alt+↑/↓：手动顺序下把选中的手势上移或下移一位
      e.preventDefault();
      if (!canDrag || pos < 0) return;
      const other = visible[pos + (e.key === "ArrowDown" ? 1 : -1)];
      if (other) onMove(visible[pos].i, e.key === "ArrowDown" ? other.i + 1 : other.i);
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const next = visible[Math.min(visible.length - 1, Math.max(0, pos + (e.key === "ArrowDown" ? 1 : -1)))];
      if (next) onSelect(next.i);
    } else if (e.key === "Enter" && selected != null && e.target === e.currentTarget) {
      // 焦点在行内按钮上时交给按钮自己处理
      e.preventDefault();
      onOpen(selected);
    } else if (e.key === " " && selected != null && e.target === e.currentTarget) {
      e.preventDefault();
      onToggle(selected);
    } else if (e.key === "Delete" && selected != null) {
      e.preventDefault();
      onDelete(selected);
    } else if (e.key.toLowerCase() === "d" && primaryModifier(e) && selected != null) {
      e.preventDefault();
      onDuplicate(selected);
    }
  };

  const isApp = scope.kind !== "global";

  // 分类标签的滑块：量出选中标签的位置，用 transform 平滑滑过去
  const tabsRef = useRef<HTMLDivElement>(null);
  const [pill, setPill] = useState<{ x: number; w: number } | null>(null);
  useLayoutEffect(() => {
    const el = tabsRef.current?.querySelector<HTMLElement>(".tab.on");
    if (el) setPill({ x: el.offsetLeft, w: el.offsetWidth });
  }, [tab, classes.length]);
  const off = isApp && !!scope.disabled;
  const where = scope.kind === "app" ? fileName(scope.app?.exe ?? "") : scope.kind === "group" ? scopeTitle(scope) : t("scope.desktop");
  const isDesktop = scope.kind === "special" && scope.special === "desktop";
  const isGroupScope = scope.kind === "group";
  const { shown: shownMembers } = useShownMembers(isGroupScope ? (scope.members ?? []).map((m) => m.exe) : [], allScopes);
  const removeKey = scope.kind === "app" ? "ui.list.remove_app" : isGroupScope ? "ui.groups.delete" : isDesktop ? "ui.list.remove_desktop" : "common.delete";
  // 分组禁用的键：程序不沿用分组，或分组关了手势时不算（与 `matcher::resolve_scopes` 一致）
  const groupButtons = (group && scope.inherit_global !== false && !group.disabled && group.disabled_buttons) || [];
  const isBlocked = (b?: MouseButton) => !!b && (groupButtons.includes(b) || !!scope.disabled_buttons?.includes(b));
  const toggleButton = (b: MouseButton) =>
    onScopeChange((s) => {
      const next = DISABLABLE.filter((x) => (x === b) !== !!s.disabled_buttons?.includes(x));
      return { ...s, disabled_buttons: next.length ? next : undefined };
    });
  const setOff = (v: boolean) => onScopeChange((s) => ({ ...s, disabled: v ? true : undefined }));

  return (
    <section className="list-pane" aria-label={t("ui.list.aria")}>
      <header className="list-head">
        {scope.kind === "app" && (
          <span className="list-app-icon">
            <AppIcon exe={scope.app?.exe} size={32} />
          </span>
        )}
        {isGroupScope && (
          <button type="button" className="list-app-icon group-icon-btn" aria-label={t("ui.groups.icon_title")} data-tip={t("ui.groups.icon_title")} onClick={onIconClick}>
            <GroupIcon icon={scope.icon} size={28} />
          </button>
        )}
        <div className="list-title">
          {scope.kind === "app" || isGroupScope ? (
            <input
              className="title-input"
              value={displayName(scope.name, scope.name_key)}
              aria-label={t("ui.list.name_aria")}
              onChange={(e) => onScopeChange((s) => ({ ...s, name: e.target.value, name_key: undefined }), "scope-name")}
            />
          ) : (
            <h1>{scopeTitle(scope)}</h1>
          )}
          <p className="list-sub">
            {scope.kind === "global"
              ? t("ui.list.sub_global")
              : isGroupScope
                ? (off ? t("ui.groups.sub_off") : t("ui.groups.sub", { count: shownMembers.length }))
              : scope.kind === "special"
                ? t("ui.list.sub_special")
                : off
                  ? t("ui.list.sub_off", { where })
                  : t("ui.list.sub_app", { where })}
          </p>
        </div>
        {scope.kind !== "global" && (
          <button type="button" className="btn icon subtle remove-scope" aria-label={t(removeKey)} data-tip={t(removeKey)} onClick={onDeleteScope}>
            <TrashIcon />
          </button>
        )}
      </header>

      {isApp && (
        <div className={`scope-props ${off ? "off" : ""}`}>
          <label className="scope-prop scope-prop-main">
            <span className="scope-prop-text">
              <b>{t("ui.list.use_gestures")}</b>
            </span>
            <input type="checkbox" className="switch" checked={!off} onChange={(e) => setOff(!e.target.checked)} />
          </label>
          <label className="scope-prop">
            <span className="scope-prop-text">
              <b>{t("ui.list.inherit_global")}</b>
            </span>
            <input
              type="checkbox"
              className="switch"
              disabled={off}
              checked={scope.inherit_global !== false}
              onChange={(e) => onScopeChange((s) => ({ ...s, inherit_global: e.target.checked }))}
            />
          </label>
          {(scope.kind === "app" || isGroupScope) && (
            <label className="scope-prop">
              <span className="scope-prop-text">
                <b>
                  {t("ui.list.fullscreen")}
                  <InfoTip text={t(scope.fullscreen_policy ? "ui.list.fullscreen_help_custom" : "ui.list.fullscreen_help_inherit")} />
                </b>
              </span>
              <select
                className="scope-select"
                disabled={off}
                value={scope.fullscreen_policy ?? "inherit"}
                onChange={(e) => {
                  const policy = e.target.value as FullscreenPolicy;
                  onScopeChange((s) => ({ ...s, fullscreen_policy: policy === "inherit" ? undefined : policy }));
                }}
              >
                <option value="inherit">{group ? t("ui.groups.fullscreen_inherit") : t("ui.list.fullscreen_inherit", { state: t(pauseOnFullscreen ? "ui.list.fullscreen_state_pause" : "ui.list.fullscreen_state_allow") })}</option>
                <option value="allow">{t("ui.list.fullscreen_allow")}</option>
                <option value="pause">{t("ui.list.fullscreen_pause")}</option>
              </select>
            </label>
          )}
          {scopeExtra}
          {(scope.kind === "app" || isGroupScope) && (
            <div className="scope-prop scope-prop-wide" role="group" aria-label={t("ui.list.disabled_buttons")}>
              <span className="scope-prop-text">
                <b>
                  {t("ui.list.disabled_buttons")}
                  <InfoTip text={t(isGroupScope ? "ui.groups.disabled_buttons_help" : "ui.list.disabled_buttons_help")} />
                </b>
              </span>
              <span className="filters">
                {DISABLABLE.map((b) => {
                  const locked = !!group && groupButtons.includes(b);
                  return (
                    <button
                      key={b}
                      type="button"
                      className={`filter ${isBlocked(b) ? "on" : ""}`}
                      aria-pressed={isBlocked(b)}
                      disabled={off}
                      aria-disabled={locked || undefined}
                      data-tip={locked ? t("ui.groups.button_disabled_by", { group: scopeTitle(group) }) : undefined}
                      onClick={locked ? undefined : () => toggleButton(b)}
                    >
                      <MouseIcon button={b} />
                      {buttonName(b)}
                    </button>
                  );
                })}
              </span>
            </div>
          )}
        </div>
      )}
      {groupPanel}

      <div className={`list-toolbar ${off ? "dimmed" : ""}`}>
        <div className="tabs" role="tablist" aria-label={t("ui.list.tabs_aria")} ref={tabsRef}>
          {pill && <span className="tab-pill" style={{ transform: `translateX(${pill.x}px)`, width: pill.w }} aria-hidden />}
          {(["gesture", "edge"] as const).filter((tt) => tt === "gesture" || has("edges") || tabCount(tt) > 0).map((tt) => (
            <button
              key={tt}
              type="button"
              role="tab"
              aria-selected={tab === tt}
              className={`tab ${tab === tt ? "on" : ""}`}
              onClick={() => {
                onTab(tt);
                onSelect(null);
              }}
            >
              {tt === "gesture" ? <MouseIcon /> : <EdgeIcon edge={EDGE.leftTop} />}
              {tt === "gesture" ? t("ui.list.tab_gestures") : t("ui.list.tab_edges")}
              <span className="tab-count">{tabCount(tt)}</span>
            </button>
          ))}
        </div>
        <input ref={search} className="search" type="search" placeholder={t("ui.list.search_ph")} value={query} onChange={(e) => setQuery(e.target.value)} />
        <button type="button" className="btn primary toolbar-add" onClick={add}>
          {addLabel}
        </button>
      </div>

      {(filters.length > 1 || tabCount(tab) > 1) && (
      <div className={`filter-bar ${off ? "dimmed" : ""}`}>
        {filters.length > 1 && <div className="filters" role="radiogroup" aria-label={tab === "edge" ? t("ui.list.filter_edges") : t("ui.list.filter_buttons")}>
          <button type="button" role="radio" aria-checked={activeFilter === "all"} className={`filter ${activeFilter === "all" ? "on" : ""}`} onClick={() => onFilter("all")}>
            {t("common.all")}
            <span className="filter-count">{tabCount(tab)}</span>
          </button>
          {filters.map(({ key, n }) => {
            const [kind, val] = key.split(":");
            if (kind === "off")
              return (
                <button key={key} type="button" role="radio" aria-checked={activeFilter === key} className={`filter filter-off ${activeFilter === key ? "on" : ""}`} onClick={() => onFilter(key)}>
                  {t("ui.list.off_filter")}
                  <span className="filter-count">{n}</span>
                </button>
              );
            return (
              <button key={key} type="button" role="radio" aria-checked={activeFilter === key} className={`filter ${activeFilter === key ? "on" : ""}`} onClick={() => onFilter(key)}>
                {kind === "btn" ? <MouseIcon button={val as MouseButton} /> : <EdgeIcon edge={Number(val)} />}
                {kind === "btn" ? buttonName(val as MouseButton) : edgeName(Number(val))}
                <span className="filter-count">{n}</span>
              </button>
            );
          })}
        </div>}
        <label className="list-sort" data-tip={t("ui.list.sort_tip")}>
          <span>{t("ui.list.sort_label")}</span>
          <select className="scope-select" value={sort} onChange={(e) => setSort(e.target.value as ListSort)}>
            {LIST_SORTS.map((k) => (
              <option key={k} value={k}>{t(`ui.list.sort.${k}`)}</option>
            ))}
          </select>
        </label>
      </div>
      )}

      {visible.length === 0 && !query ? (
        <div className="empty">
          <p>
            {tab === "edge"
              ? t("ui.list.empty_edges")
              : scope.kind === "global"
                ? t("ui.list.empty_gestures")
                : (() => {
                    // 作用域名用强调色：按占位符切开译文，名称单独包一层
                    const [before, after = ""] = t("ui.list.empty_app", { scope: "\u0000" }).split("\u0000");
                    return <>{before}<span className="empty-scope">{scopeTitle(scope)}</span>{after}</>;
                  })()}
          </p>
          <p className="muted">
            {tab === "edge"
              ? t("ui.list.empty_edges_hint")
              : scope.kind === "global"
                ? t("ui.list.empty_gestures_hint")
                : t("ui.list.empty_app_hint")}
          </p>
          <button type="button" className="btn primary" onClick={add}>
            {addLabel}
          </button>
        </div>
      ) : visible.length === 0 ? (
        <div className="empty">
          <p>{t("ui.list.no_match", { query })}</p>
        </div>
      ) : (
        <ul key={`${tab}-${activeFilter}`} ref={listRef} className={`rows ${off ? "dimmed" : ""} ${canDrag ? "can-drag" : ""} ${dragging ? "dragging" : ""}`} role="listbox" aria-label={t("ui.list.rows_aria")} tabIndex={0} onKeyDown={onListKey}>
          {visible.map(({ b, i }, n) => (
            <Row key={b.uiId ?? i} n={n} i={i} b={b} on={selected === i} menu={!!b.uiId && context?.uiId === b.uiId} clash={clash.has(i)} blocked={isBlocked(firstButton(b))}
              renaming={!!b.uiId && renaming === b.uiId}
              onRenamed={(name) => {
                setRenaming(null);
                if (name) onRename(i, name);
              }}
              drop={dragging && dragging.to !== dragging.from && dragging.to !== dragging.from + 1 ? (dragging.to === i ? "before" : n === visible.length - 1 && dragging.to === i + 1 ? "after" : undefined) : undefined}
              lifted={dragging?.from === i}
              drag={dragHandlers(i)}
              onClick={() => {
                if (suppressClick.current) {
                  suppressClick.current = false;
                  return;
                }
                onSelect(i);
              }} onOpen={() => onOpen(i)} onToggle={() => onToggle(i)}
              onContextMenu={(x, y) => {
                // 右键只弹菜单，不选中（不打开详情面板）
                if (b.uiId) setContext({ uiId: b.uiId, x, y });
              }} />
          ))}
        </ul>
      )}
      {context && contextIndex >= 0 && createPortal(
        <div ref={contextRef} className="gesture-context-menu popover" role="menu" style={{ position: "fixed", left: context.x, top: context.y, zIndex: 1000 }}>
          <button type="button" role="menuitem" onClick={() => { onOpen(contextIndex); setContext(null); }}>{t("ui.list.edit")}</button>
          <button type="button" role="menuitem" onClick={() => { setRenaming(context.uiId); setContext(null); }}>{t("ui.list.rename")}</button>
          <button type="button" role="menuitem" onClick={() => { onDuplicate(contextIndex); setContext(null); }}>{t("ui.editor.duplicate")}</button>
          {!scope.bindings[contextIndex]?.draft && (
            <button type="button" role="menuitem" onClick={() => { onTransfer(contextIndex); setContext(null); }}>{t("ui.transfer.open")}</button>
          )}
          <div className="popover-separator" role="separator" />
          <button type="button" role="menuitem" className="context-danger" onClick={() => { onDelete(contextIndex); setContext(null); }}>{t("common.delete")}</button>
        </div>, document.body,
      )}
    </section>
  );
}

/** 搜索用：具体内容与悬停全文。 */
function searchDetail(b: Binding): string {
  const d = actionDetail(b.action);
  return d ? `${d.text}\n${d.tip ?? ""}`.toLowerCase() : "";
}

function Row({ n, i, b, on, menu, clash, blocked, renaming, onRenamed, drop, lifted, drag, onClick, onOpen, onToggle, onContextMenu }: { n: number; i: number; b: Binding; on: boolean; menu: boolean; clash: boolean; blocked: boolean; renaming: boolean; onRenamed: (name: string | null) => void; drop?: "before" | "after"; lifted?: boolean; drag: React.HTMLAttributes<HTMLLIElement>; onClick: () => void; onOpen: () => void; onToggle: () => void; onContextMenu: (x: number, y: number) => void }) {
  const name = displayName(b.name, b.name_key);
  const enabled = !b.disabled || !!b.draft;
  const incomplete = !!b.draft && !hasConflictPattern(b.pattern);
  const detail = b.secured ? undefined : actionDetail(b.action);
  return (
    <li
      role="option"
      aria-selected={on}
      className={`row ${on ? "on" : ""} ${menu ? "ctx" : ""} ${!enabled ? "off" : ""} ${drop ? `drop-${drop}` : ""} ${lifted ? "lifted" : ""}`}
      style={{ "--i": Math.min(n, 12) } as React.CSSProperties}
      data-index={i}
      {...drag}
      onClick={onClick}
      onDoubleClick={onOpen}
      onContextMenu={(e) => { e.preventDefault(); onContextMenu(e.clientX, e.clientY); }}
    >
      <span className="row-glyph">
        <PatternGlyph pattern={b.pattern} size={36} />
      </span>
      <span className="row-main">
        <span className="row-name">
          {renaming ? <RenameInput initial={name} onDone={onRenamed} /> : name || <em className="muted">{t("ui.list.unnamed")}</em>}
          {!enabled && <span className="badge">{t("ui.list.off_badge")}</span>}
          {b.draft && (
            <span className="badge" data-tip={t("ui.list.inactive_tip")}>
              {t("ui.list.inactive_badge")}
            </span>
          )}
          {blocked && enabled && !b.draft && <span className="badge">{t("ui.list.button_disabled_badge")}</span>}
          {clash && (
            <span className="badge warn" data-tip={t("ui.list.dup_tip")}>
              {t("ui.list.dup_badge")}
            </span>
          )}
        </span>
        <span className="row-pattern">{describePattern(b.pattern)}</span>
      </span>
      <span className="row-action">
        {incomplete || b.actionUnselected ? <span className="row-action-text muted">{[incomplete && t(b.pattern[0]?.type === "press" && b.pattern[0].key === "mouse:left" ? "ui.pattern.left_keys_empty" : "ui.list.no_stroke"), b.actionUnselected && t("ui.actpick.unselected")].filter(Boolean).join(" · ")}</span> : actionKeys(b.action) !== undefined && !b.secured ? <Caps keys={actionKeys(b.action)!} compact /> : b.secured ? <span className="row-action-text">••••</span> : detail ? <span className={`row-action-text ${detail.muted ? "muted" : ""}`} data-tip={detail.tip}>{detail.text}</span> : <span className="row-action-text">{actionSummary(b.action) === name && presetDefinition(b.action) ? presetTypeLabel(presetDefinition(b.action)!) : actionSummary(b.action)}</span>}
      </span>
      <button
        type="button"
        className="btn icon subtle row-edit"
        data-tip={t("ui.list.edit_tip")}
        aria-label={t("ui.list.edit_aria", { name: name || t("ui.list.unnamed") })}
        onClick={(e) => { e.stopPropagation(); onOpen(); }}
        onDoubleClick={(e) => e.stopPropagation()}
      >
        <EditIcon />
      </button>
      <input
        type="checkbox"
        className="switch small"
        checked={enabled}
        data-tip={enabled ? t("ui.list.on_toggle_tip") : t("ui.list.off_toggle_tip")}
        aria-label={enabled ? t("ui.list.disable_aria", { name }) : t("ui.list.enable_aria", { name })}
        onClick={(e) => e.stopPropagation()}
        onDoubleClick={(e) => e.stopPropagation()}
        onChange={onToggle}
      />
    </li>
  );
}
