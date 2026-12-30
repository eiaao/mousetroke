import { useId, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { t } from "../i18n";
import { matchRange } from "../pinyin";

export interface ComboItem {
  id: string;
  label: string;
  /** 同组的挨着放，组名显示在第一项前面。 */
  group?: string;
  /** 除显示名外也能搜到的词。 */
  words?: string[];
  /** 名称前面的图标。 */
  lead?: React.ReactNode;
  /** 名称后面的标签、日期。 */
  trail?: React.ReactNode;
}

const MAX_HEIGHT = 264;
const GAP = 4;

/** 输入内容命中的部分加粗（拼音命中时是对应的汉字）。 */
function Marked({ text, query }: { text: string; query: string }) {
  const hit = query ? matchRange(text, query) : null;
  if (!hit) return <>{text}</>;
  const chars = Array.from(text);
  return <>{chars.slice(0, hit[0]).join("")}<mark>{chars.slice(hit[0], hit[1]).join("")}</mark>{chars.slice(hit[1]).join("")}</>;
}

/** ID 或名称与输入完全一致的那一项，没有时是 -1。 */
function exactAt(items: ComboItem[], text: string) {
  const q = text.trim().toLowerCase();
  return items.findIndex((x) => x.id.toLowerCase() === q || x.label.toLowerCase() === q);
}

/** 可以输入文字过滤的下拉框。`onCustom`：列表里没有的内容也可以直接用。 */
export function Combo({ id, label, value, text, items, placeholder, param, onPick, onCustom }: {
  id?: string;
  label: string;
  value: string;
  /** 收起时显示的文字；不给时取当前项的名称。 */
  text?: string;
  items: ComboItem[];
  placeholder?: string;
  /** 动作参数名（选用失败时按它聚焦）。 */
  param?: string;
  onPick: (id: string) => void;
  onCustom?: (text: string) => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  const popup = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const listId = useId();
  const [open, setOpen] = useState(false);
  /** 正在输入的内容；null 表示打开后还没输入，显示全部。 */
  const [query, setQuery] = useState<string | null>(null);
  /** 用方向键或鼠标移到的那一项；null 表示还没移过，跟着输入的内容和列表走。 */
  const [active, setActive] = useState<number | null>(null);
  const [place, setPlace] = useState<React.CSSProperties | null>(null);

  const current = items.find((x) => x.id === value);
  const q = query?.trim() ?? "";
  const shown = q ? items.filter((x) => [x.label, ...(x.words ?? [])].some((w) => matchRange(w, q))) : items;
  const custom = !!onCustom && q !== "" && !items.some((x) => x.id === q || x.label === q);
  const count = shown.length + (custom ? 1 : 0);
  const at = Math.min(active ?? Math.max(0, q ? exactAt(shown, q) : items.findIndex((x) => x.id === value)), Math.max(0, count - 1));

  const show = () => {
    if (open) return;
    setQuery(null);
    setActive(null);
    setOpen(true);
    input.current?.select();
  };
  const hide = () => { setOpen(false); setQuery(null); };
  const pick = (index: number) => {
    if (index < shown.length) onPick(shown[index].id);
    else if (custom) onCustom!(q);
    else return;
    hide();
  };

  // 弹出层挂在 body 上，不会被窗口裁掉；下面放不下就向上展开
  useLayoutEffect(() => {
    if (!open) return setPlace(null);
    const update = () => {
      const r = box.current!.getBoundingClientRect();
      const need = Math.min(MAX_HEIGHT, popup.current?.scrollHeight ?? MAX_HEIGHT);
      const below = window.innerHeight - r.bottom - GAP * 2;
      const above = r.top - GAP * 2;
      const up = below < need && above > below;
      setPlace({
        left: r.left,
        width: r.width,
        maxHeight: Math.min(MAX_HEIGHT, up ? above : below),
        ...(up ? { bottom: window.innerHeight - r.top + GAP } : { top: r.bottom + GAP }),
      });
    };
    update();
    window.addEventListener("resize", update);
    window.addEventListener("scroll", update, true);
    return () => {
      window.removeEventListener("resize", update);
      window.removeEventListener("scroll", update, true);
    };
  }, [open, count]);

  const placed = place !== null;
  useLayoutEffect(() => {
    if (placed) popup.current?.querySelector(".combo-item.on")?.scrollIntoView?.({ block: query === null ? "center" : "nearest" });
  }, [placed]);
  const move = (index: number) => {
    setActive(index);
    popup.current?.querySelector(`[data-index="${index}"]`)?.scrollIntoView?.({ block: "nearest" });
  };

  const onKeyDown = (e: React.KeyboardEvent) => {
    if (e.nativeEvent.isComposing) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (!open) show();
      else if (count) move((at + (e.key === "ArrowDown" ? 1 : count - 1)) % count);
    } else if (open && (e.key === "Enter" || e.key === "Escape")) {
      // 只收起下拉框，不提交表单、不关窗口
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Enter") pick(at);
      else hide();
    }
  };

  const option = (index: number, item: ComboItem, body: React.ReactNode) => (
    <div
      key={item.id}
      id={`${listId}-${index}`}
      data-index={index}
      role="option"
      aria-selected={item.id === value}
      className={`combo-item ${index === at ? "on" : ""}`}
      onMouseMove={() => index !== at && setActive(index)}
      onClick={() => pick(index)}
    >
      {body}
    </div>
  );
  const groups: { name?: string; from: number; items: ComboItem[] }[] = [];
  shown.forEach((x, i) => {
    if (groups.at(-1)?.name === x.group && groups.length) groups.at(-1)!.items.push(x);
    else groups.push({ name: x.group, from: i, items: [x] });
  });
  return (
    <div ref={box} className={`combo ${open ? "open" : ""}`} onMouseDown={(e) => { if (e.target !== input.current) { e.preventDefault(); input.current?.focus(); open ? hide() : show(); } }}>
      {/* 正在输入时不显示当前项的图标，免得和输入的内容对不上 */}
      {query === null && current?.lead}
      <input
        ref={input}
        id={id}
        type="text"
        role="combobox"
        aria-label={label}
        aria-autocomplete="list"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        aria-activedescendant={open && count ? `${listId}-${at}` : undefined}
        data-param={param}
        autoComplete="off"
        spellCheck={false}
        placeholder={placeholder}
        value={query ?? text ?? current?.label ?? ""}
        onClick={show}
        onChange={(e) => { setQuery(e.target.value); setActive(null); setOpen(true); }}
        onKeyDown={onKeyDown}
        onBlur={() => {
          // 没有匹配项又离开了：输入的就是自定义内容，不丢掉
          const exact = open && query !== null ? shown[exactAt(shown, q)] : undefined;
          if (exact) onPick(exact.id);
          else if (open && custom && shown.length === 0) onCustom!(q);
          hide();
        }}
      />
      <span className="combo-arrow" aria-hidden />
      {open && createPortal(
        <div ref={popup} id={listId} role="listbox" aria-label={label} className="combo-popup" style={place ?? { visibility: "hidden" }} onMouseDown={(e) => { e.preventDefault(); e.stopPropagation(); }}>
          {groups.map((g) => (
            <div key={`${g.name}${g.from}`} role={g.name ? "group" : "presentation"} aria-label={g.name}>
              {g.name && <div className="combo-group" aria-hidden>{g.name}</div>}
              {g.items.map((x, i) => option(g.from + i, x, <>{x.lead}<span className="combo-label"><Marked text={x.label} query={q} /></span>{x.trail}</>))}
            </div>
          ))}
          {custom && option(shown.length, { id: "\u0000custom", label: q }, <span className="combo-label">{t("ui.combo.use", { text: q })}</span>)}
          {count === 0 && <div className="combo-group" role="status">{t("ui.combo.empty")}</div>}
        </div>,
        document.body,
      )}
    </div>
  );
}
