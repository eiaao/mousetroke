import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { Scope } from "../types";
import { t } from "../i18n";
import { groupIndexOf } from "../groups";

/** 侧栏右键菜单发给上层的操作（#193）；重命名、打开成员页由侧栏自己处理。 */
export type NavCommand =
  | { type: "new_gesture"; index: number }
  | { type: "icon"; index: number }
  | { type: "add_members"; index: number }
  | { type: "off"; index: number }
  | { type: "inherit"; index: number }
  | { type: "delete"; index: number }
  | { type: "move"; exe: string; group: number }
  | { type: "place"; exe: string; group: number; keys: string[] }
  | { type: "order"; groups: number[] }
  | { type: "remove_member"; exe: string };

/** 右键的对象：作用域（通用、桌面、分组、程序），或分组里还没单独设置的程序。 */
export type NavTarget = { kind: "scope"; index: number } | { kind: "member"; exe: string } | { kind: "blank" };

export function SidebarMenu({ scopes, target, x, y, title, onCommand, onRename, onOpenMember, onAddApp, onAddGroup, onClose }: {
  scopes: Scope[];
  target: NavTarget;
  x: number;
  y: number;
  title: (s: Scope) => string;
  onCommand: (cmd: NavCommand) => void;
  onRename: (index: number) => void;
  onOpenMember: (exe: string) => void;
  onAddApp: () => void;
  onAddGroup: () => void;
  onClose: () => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState({ x, y });
  const [moving, setMoving] = useState(false);
  useEffect(() => {
    box.current?.querySelector<HTMLButtonElement>("button")?.focus();
    const close = (e: MouseEvent) => { if (!box.current?.contains(e.target as Node)) onClose(); };
    const escape = (e: KeyboardEvent) => { if (e.key === "Escape") { e.stopPropagation(); onClose(); } };
    window.addEventListener("mousedown", close);
    window.addEventListener("keydown", escape, true);
    return () => { window.removeEventListener("mousedown", close); window.removeEventListener("keydown", escape, true); };
  }, [onClose]);
  // 贴着窗口边时往里收
  useLayoutEffect(() => {
    const rect = box.current?.getBoundingClientRect();
    if (!rect) return;
    setPos({ x: Math.max(8, Math.min(x, window.innerWidth - rect.width - 8)), y: Math.max(8, Math.min(y, window.innerHeight - rect.height - 8)) });
  }, [x, y]);

  const run = (f: () => void) => () => { onClose(); f(); };
  const item = (label: string, f: () => void, danger = false) => (
    <button key={label} type="button" role="menuitem" className={danger ? "context-danger" : undefined} onClick={run(f)}>{label}</button>
  );
  const check = (label: string, on: boolean, f: () => void, disabled = false) => (
    <button key={label} type="button" role="menuitemcheckbox" aria-checked={on} className="context-check" disabled={disabled} onClick={run(f)}>{label}</button>
  );
  const sep = (k: string) => <div key={k} className="popover-separator" role="separator" />;
  const move = (exe: string) => {
    const current = groupIndexOf({ scopes }, exe);
    const groups = scopes.map((s, i) => [s, i] as const).filter(([s]) => s.kind === "group");
    return (
      <div key="move" className="nav-context-move" onMouseEnter={() => setMoving(true)} onMouseLeave={() => setMoving(false)}>
        <button type="button" role="menuitem" aria-haspopup="menu" aria-expanded={moving} className="context-sub"
          onClick={() => setMoving(!moving)} onKeyDown={(e) => { if (e.key === "ArrowRight") { e.preventDefault(); setMoving(true); } }}>
          {t("ui.sidebar.menu.move")}
        </button>
        {moving && (
          <div className="nav-context-sub popover" role="menu" onKeyDown={(e) => { if (e.key === "ArrowLeft") { e.preventDefault(); setMoving(false); } }}>
            {[[-1, t("ui.groups.no_group")] as const, ...groups.map(([s, i]) => [i, title(s)] as const)].map(([g, label]) => (
              <button key={g} type="button" role="menuitemradio" aria-checked={g === current} className="context-check" onClick={run(() => onCommand({ type: "move", exe, group: g }))}>{label}</button>
            ))}
          </div>
        )}
      </div>
    );
  };

  let items: React.ReactNode[];
  if (target.kind === "blank") {
    items = [item(t("ui.sidebar.add_app"), onAddApp), item(t("ui.sidebar.add_group"), onAddGroup)];
  } else if (target.kind === "member") {
    const exe = target.exe;
    items = [item(t("ui.sidebar.menu.open_member"), () => onOpenMember(exe)), move(exe), sep("s"), item(t("ui.sidebar.menu.remove_member"), () => onCommand({ type: "remove_member", exe }), true)];
  } else {
    const index = target.index;
    const s = scopes[index];
    const add = item(t("ui.list.add_gesture"), () => onCommand({ type: "new_gesture", index }));
    const switches = [
      item(t(s.disabled ? "ui.sidebar.menu.enable" : "ui.sidebar.menu.disable"), () => onCommand({ type: "off", index })),
      check(t("ui.list.inherit_global"), s.inherit_global !== false, () => onCommand({ type: "inherit", index }), !!s.disabled),
    ];
    const rename = item(t("ui.sidebar.menu.rename"), () => onRename(index));
    if (s.kind === "global") items = [add];
    else if (s.kind === "special") items = [add, sep("s"), ...switches];
    else if (s.kind === "group") {
      items = [add, rename, item(t("ui.sidebar.menu.icon"), () => onCommand({ type: "icon", index })), item(t("ui.sidebar.menu.add_members"), () => onCommand({ type: "add_members", index })),
        sep("s1"), ...switches, sep("s2"), item(t("ui.groups.delete"), () => onCommand({ type: "delete", index }), true)];
    } else {
      const exe = s.app && !s.app.regex ? s.app.exe : null;
      items = [add, rename, ...(exe ? [move(exe)] : []), sep("s1"), ...switches, sep("s2"), item(t("ui.list.remove_app"), () => onCommand({ type: "delete", index }), true)];
    }
  }

  return createPortal(
    <div ref={box} className="nav-context-menu gesture-context-menu popover" role="menu" style={{ position: "fixed", left: pos.x, top: pos.y, zIndex: 1000 }}
      onContextMenu={(e) => e.preventDefault()}>
      {items}
    </div>,
    document.body,
  );
}
