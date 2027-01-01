// 偏好设置 · 外观里的“画手势时的反馈”小节：动态预览，控件浮在图里：上方标签选轨迹、方向箭头或手势名，下方一条工具条放它的选项。
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Settings } from "../types";
import { t } from "../i18n";
import { isMac } from "../platform";

/** #RRGGBBAA ⇄ (#RRGGBB, alpha 0..1) */
export function splitColor(c: string): [string, number] {
  const hex = c.replace("#", "");
  const rgb = `#${hex.slice(0, 6).padEnd(6, "0")}`;
  const a = hex.length >= 8 ? parseInt(hex.slice(6, 8), 16) / 255 : 1;
  return [rgb, a];
}
export function joinColor(rgb: string, a: number): string {
  return `${rgb}${Math.round(a * 255).toString(16).padStart(2, "0")}`.toUpperCase();
}
const css = (c: string) => {
  const [rgb, a] = splitColor(c);
  const n = parseInt(rgb.slice(1), 16);
  return `rgba(${n >> 16},${(n >> 8) & 255},${n & 255},${a})`;
};

/** 与引擎一致（mousetroke-core 的 gradient.rs、schema.rs）：渐变走完一圈的距离，双色缺省的第二种颜色。 */
const CYCLE = 300;
const COLOR_END = "#FF4D8D";

/** 渐变一圈依次经过的颜色，等距排列、首尾相接；纯色时没有。 */
function gradientStops(s: Settings["trail"]): string[] | null {
  if (s.gradient === "rainbow") return RAINBOW;
  if (s.gradient !== "duo") return null;
  const first = splitColor(s.color_normal)[0];
  return [first, colorEnd(s), first];
}
const colorEnd = (s: Settings["trail"]) => splitColor(s.color_end ?? COLOR_END)[0];
const RAINBOW = ["#FF0000", "#FFFF00", "#00FF00", "#00FFFF", "#0000FF", "#FF00FF", "#FF0000"];

/** 与 schema.rs 的默认值一致。 */
const TEXT_COLOR = "#FFFFFFE6";
const BACKGROUND = "#14181CC8";
const background = (s: Settings) => s.label.background ?? BACKGROUND;

/** 背景够淡才会描边。 */
const canOutline = (s: Settings) => splitColor(background(s))[1] < 0.5;

/** 背景较淡时的文字描边，规则与引擎一致（mousetroke-core 的 label.rs）；描边一半被文字盖住，所以线宽是两倍。 */
function outline(s: Settings): React.CSSProperties | undefined {
  const [rgb, a] = splitColor(s.label.color_normal);
  if (!canOutline(s) || s.label.outline === false) return undefined;
  const n = parseInt(rgb.slice(1), 16);
  const light = (n >> 16) * 299 + ((n >> 8) & 255) * 587 + (n & 255) * 114 >= 128000;
  return { WebkitTextStroke: `${Math.min(Math.max((s.label.font_size ?? 24) / 16, 1.25), 3)}px ${css(joinColor(light ? "#14181C" : "#FFFFFF", a))}`, paintOrder: "stroke fill" };
}

type Change = (f: (s: Settings) => Settings, coalesce?: string) => void;

// ---------------------------------------------------------------- 预览

const VIEW_W = 690;
const VIEW_H = 300;
// 上面让出标签，下面让出提示文字和工具条
const PATH: [number, number][] = [[250, 66], [250, 142], [440, 142]];
const DRAW = 1500;
const HOLD = 450;
const RELEASE = DRAW + HOLD;
const FADE = 200;
const PAUSE = 900;
const L1 = PATH[1][1] - PATH[0][1];
const TOTAL = L1 + (PATH[2][0] - PATH[1][0]);

/** 动画第 t 毫秒的画面：轨迹点、已识别段数、是否对上 / 松开。 */
function frameAt(t: number) {
  const d = Math.min(1, t / DRAW) * TOTAL;
  const pts: [number, number][] = d <= L1 ? [PATH[0], [PATH[0][0], PATH[0][1] + d]] : [PATH[0], PATH[1], [PATH[1][0] + d - L1, PATH[1][1]]];
  const seg = d <= L1 ? (d > 24 ? 1 : 0) : d - L1 > 24 ? 2 : 1;
  return { pts, seg, matched: seg === 2 && d > TOTAL * 0.8, sinceRelease: t - RELEASE };
}

/** 轨迹由外到内的各层 [线宽, 不透明度]，粗细和浓淡与引擎一致（Windows overlay.rs 的 stroke）；macOS 只画纯色线。 */
function trailLayers(s: Settings["trail"], alpha: number): [number, number][] {
  if (isMac() || !(s.glow ?? true)) return [[s.width, alpha]];
  const w = Math.max(s.width + 0.8, 2);
  let under = 0;
  return ([[w * 4, 36 / 255], [w * 2, 110 / 255], [w, 1]] as const).map(([width, level]) => {
    // 引擎各层取最大值，SVG 是叠加：扣掉下面已有的浓度，叠出来才一样
    const target = level * alpha;
    const opacity = under < 1 ? (target - under) / (1 - under) : 0;
    under = target;
    return [width, opacity];
  });
}

/** SVG 没有沿路径的渐变：预览的轨迹只有横竖两段，各用一个从已画距离接着走的直线渐变。 */
function LegGradients({ stops }: { stops: string[] }) {
  return (
    <defs>
      {[0, L1].map((start, i) => {
        const dir = [Math.sign(PATH[i + 1][0] - PATH[i][0]), Math.sign(PATH[i + 1][1] - PATH[i][1])];
        const at = (d: number) => [PATH[i][0] + dir[0] * d, PATH[i][1] + dir[1] * d];
        const [[x1, y1], [x2, y2]] = [at(-start), at(CYCLE - start)];
        return (
          <linearGradient key={i} id={`fb-leg${i}`} gradientUnits="userSpaceOnUse" x1={x1} y1={y1} x2={x2} y2={y2} spreadMethod="repeat">
            {stops.map((c, k) => (
              <stop key={k} offset={k / (stops.length - 1)} stopColor={c} />
            ))}
          </linearGradient>
        );
      })}
    </defs>
  );
}

/** 循环播放：画 ↓ 再 →，对上“关闭标签页”后松开。显示规则与引擎一致（engine.rs 的 show_live、end_visuals）。 */
function Preview({ s }: { s: Settings }) {
  // 预览就是为了看动画，不跟随系统的“减弱动态效果”（Windows 关掉动画效果时 WebView 会报 reduce）
  const [t0, setT0] = useState(() => performance.now());
  const [now, setNow] = useState(() => performance.now());
  const raf = useRef(0);
  useEffect(() => {
    if (typeof requestAnimationFrame !== "function") return;
    const tick = (n: number) => {
      setNow(n);
      raf.current = requestAnimationFrame(tick);
    };
    raf.current = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf.current);
  }, []);
  const showTrail = s.trail.show;
  const arrows = s.label.arrows ?? true;
  const names = s.label.show;
  const none = !showTrail && !arrows && !names;
  const holdMs = holdSeconds(s) * 1000;
  const f = frameAt((now - t0) % (RELEASE + Math.max(FADE, names ? holdMs : 0) + PAUSE));
  const released = f.sinceRelease >= 0;

  const [normalColor, trailAlpha] = splitColor(s.trail.color_normal);
  // 灰色与变灰时机和引擎一致（engine.rs 的 UNMATCHED_RGB、show_live）
  const gray = s.trail.gray_unmatched && f.seg > 0 && !f.matched;
  const trailColor = gray ? "#8C8C8C" : normalColor;
  const stops = gray ? null : gradientStops(s.trail);
  // 要保留手势名，或关掉“完成后淡出”时，引擎松开即清空轨迹
  const trailOpacity = !released ? 1 : names || !s.trail.fade_out ? 0 : Math.max(0, 1 - f.sinceRelease / FADE);
  const arrowText = f.seg === 0 ? "" : f.seg === 1 ? "↓" : "↓ →";
  const name = t("builtin.gesture.close_tab");
  const text = released ? (names && f.sinceRelease < holdMs ? name : "") : f.matched && names ? name : arrows ? arrowText : "";
  const textColor = css(s.label.color_normal);
  const tip = f.pts[f.pts.length - 1];

  return (
    <>
      <div className="fb-stage-art" aria-hidden>
        <svg viewBox={`0 0 ${VIEW_W} ${VIEW_H}`} preserveAspectRatio="xMidYMid meet">
          {showTrail && (
            <g className="fb-trail" opacity={trailOpacity} fill="none" stroke={trailColor} strokeLinecap="round" strokeLinejoin="round">
              {stops && <LegGradients stops={stops} />}
              {trailLayers(s.trail, trailAlpha).map(([width, opacity]) =>
                stops ? (
                  // 两段各用一个渐变；不透明度设在组上，拐角重叠处才不会变深
                  <g key={width} strokeWidth={width} opacity={opacity}>
                    {f.pts.slice(1).map((p, i) => (
                      <polyline key={i} points={`${f.pts[i].join(",")} ${p.join(",")}`} stroke={`url(#fb-leg${i})`} />
                    ))}
                  </g>
                ) : (
                  <polyline key={width} points={f.pts.map((p) => p.join(",")).join(" ")} strokeWidth={width} strokeOpacity={opacity} />
                ),
              )}
            </g>
          )}
          <circle cx={tip[0]} cy={tip[1]} r={5} className="fb-cursor" opacity={released ? 0.35 : 1} />
        </svg>
        {text && (
          <span className="fb-bubble" style={{ color: textColor, background: css(background(s)), fontSize: (s.label.font_size ?? 24) / 2, ...outline(s) }}>
            {text}
          </span>
        )}
        {none && <span className="fb-empty">{t("ui.prefs.preview_none")}</span>}
      </div>
      <button type="button" className="fb-replay" aria-label={t("ui.prefs.replay")} title={t("ui.prefs.replay")} onClick={() => setT0(performance.now())}>
        ↻
      </button>
    </>
  );
}

// ---------------------------------------------------------------- 控件

/** 引擎按 0.3–3 秒执行，手改配置的超范围值也按实际生效的时长显示。 */
const holdSeconds = (s: Settings) => Math.min(3, Math.max(0.3, (s.label.hold_ms ?? 600) / 1000));

/** 可点选的小块：开着时有底色并打勾。 */
function Chip({ label, short, title, disabled, checked, onChange }: { label: string; /** 放不下时改用的短名称。 */ short?: string; title?: string; disabled?: boolean; checked: boolean; onChange: (v: boolean) => void }) {
  return (
    <label className="fb-chip" title={title ?? (short && label)}>
      <input type="checkbox" aria-label={label} disabled={disabled} checked={checked} onChange={(e) => onChange(e.target.checked)} />
      <svg width="15" height="15" viewBox="0 0 15 15" aria-hidden>
        <path d="M4.2 7.8l2.2 2.2 4.4-4.8" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
      </svg>
      {short ? (
        <>
          <span className="fb-long">{label}</span>
          <span className="fb-short">{short}</span>
        </>
      ) : (
        label
      )}
    </label>
  );
}

/** 加减数值：可点按钮、按上下方向键，也可直接输入。现有数值照原样显示，没改过就不写回。 */
function Stepper({ label, value, min, max, step, digits, unit, onChange }: { label: string; value: number; min: number; max: number; step: number; digits: number; unit: string; onChange: (v: number) => void }) {
  const [draft, setDraft] = useState<string | null>(null);
  const shown = String(Number(value.toFixed(3)));
  const set = (v: number) => onChange(Number(Math.min(max, Math.max(min, v)).toFixed(digits)));
  const parse = (text: string) => parseFloat(text.replace(",", "."));
  const commit = () => {
    if (draft === null) return;
    setDraft(null);
    const v = parse(draft);
    if (Number.isFinite(v) && v !== Number(shown)) set(v);
  };
  const nudge = (dir: number) => {
    const typed = draft === null ? NaN : parse(draft);
    setDraft(null);
    set((Number.isFinite(typed) ? typed : value) + dir * step);
  };
  return (
    <span className="fb-step" title={label}>
      <span className="fb-text">{label}</span>
      <span className="fb-step-box">
        <button type="button" tabIndex={-1} aria-label={`${label} −`} disabled={value <= min} onClick={() => nudge(-1)}>
          −
        </button>
        <input
          type="text"
          inputMode="decimal"
          role="spinbutton"
          aria-label={label}
          aria-valuenow={value}
          aria-valuemin={min}
          aria-valuemax={max}
          aria-valuetext={`${shown} ${unit}`}
          value={draft ?? shown}
          onFocus={(e) => e.target.select()}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => {
            if (e.key === "Enter") commit();
            else if (e.key === "Escape") setDraft(null);
            else if (e.key === "ArrowUp" || e.key === "ArrowDown") {
              e.preventDefault();
              nudge(e.key === "ArrowUp" ? 1 : -1);
            }
          }}
        />
        <span className="fb-unit">{unit}</span>
        <button type="button" tabIndex={-1} aria-label={`${label} +`} disabled={value >= max} onClick={() => nudge(1)}>
          +
        </button>
      </span>
    </span>
  );
}

/** 颜色按钮上的样子：渐变只画一圈的前半，彩虹去掉重复的红色。 */
function swatch(s: Settings["trail"]): string {
  const stops = gradientStops(s);
  return stops ? `linear-gradient(90deg, ${stops.slice(0, s.gradient === "duo" ? 2 : -1).join(", ")})` : css(s.color_normal);
}

const PRESETS = ["#00C2FF", "#2F80FF", "#8B5CF6", "#FF4D8D", "#FF8A00", "#FFC400", "#22C55E", "#FFFFFF"];
/** 背景多一个默认的深灰。 */
const BACKGROUNDS = ["#14181C", ...PRESETS];

/** 换颜色时就地替换工具条：常用色、自定义颜色、不透明度（#RRGGBBAA 的 AA）。换颜色不动不透明度，反过来也一样，撤销也各算一步。 */
function Palette({ value, presets = PRESETS, minOpacity = 0.1, onReset, extra, onChange, onClose, trail, onGradient }: { value: string; presets?: string[]; minOpacity?: number; /** 恢复默认的颜色和不透明度。 */ onReset?: () => void; /** 跟在不透明度后面的选项；有它时分两行。 */ extra?: React.ReactNode; onChange: (color: string, part: "c" | "a") => void; onClose: () => void; /** 只有轨迹能选渐变（#276）。 */ trail?: Settings["trail"]; onGradient: (patch: Partial<Settings["trail"]>, coalesce?: string) => void }) {
  const [rgb, a] = splitColor(value);
  const solid = !trail || !gradientStops(trail);
  const custom = solid && !presets.includes(rgb.toUpperCase());
  const customLabel = t("ui.prefs.color_custom");
  const opacity = t("ui.prefs.opacity");
  const colors = (
    <>
      <button type="button" className="fb-back" autoFocus onClick={onClose}>
        ‹ {t("ui.keys.done")}
      </button>
      {presets.map((c) => (
        <button key={c} type="button" className="fb-dot" aria-label={c} aria-pressed={solid && rgb.toUpperCase() === c} style={{ background: c }} onClick={() => onChange(joinColor(c, a), "c")} />
      ))}
      <span className={`fb-dot any ${custom ? "on" : ""}`} title={customLabel}>
        <span style={custom ? { background: rgb } : undefined} />
        <input type="color" value={rgb} aria-label={customLabel} onChange={(e) => onChange(joinColor(e.target.value, a), "c")} />
      </span>
      {trail && (
        <>
          <span className="fb-sep" />
          {(["rainbow", "duo"] as const).map((g) => {
            const name = t(`ui.prefs.color_${g}`);
            return <button key={g} type="button" className="fb-dot" aria-label={name} title={name} aria-pressed={trail.gradient === g} style={{ background: swatch({ ...trail, gradient: g }) }} onClick={() => onGradient({ gradient: g })} />;
          })}
          {trail.gradient === "duo" &&
            ([
              [t("ui.prefs.color_first"), rgb, (c: string) => onGradient({ color_normal: joinColor(c, a) }, "tf")],
              [t("ui.prefs.color_second"), colorEnd(trail), (c: string) => onGradient({ color_end: c.toUpperCase() }, "te")],
            ] as const).map(([name, color, set]) => (
              <span key={name} className="fb-dot fb-end" title={name} style={{ background: color }}>
                <input type="color" value={color} aria-label={name} onChange={(e) => set(e.target.value)} />
              </span>
            ))}
        </>
      )}
    </>
  );
  const rest = (
    <>
      <label className="fb-alpha" title={opacity}>
        <span className="fb-text">{opacity}</span>
        <input type="range" min={minOpacity} max={1} step={0.05} value={Math.round(a * 20) / 20} aria-label={opacity} onChange={(e) => onChange(joinColor(rgb, Number(e.target.value)), "a")} />
        <span className="num">{Math.round(a * 100)}%</span>
      </label>
      {extra}
      {onReset && (
        <button type="button" className="fb-back" onClick={onReset}>
          {t("ui.prefs.color_reset")}
        </button>
      )}
    </>
  );
  return extra ? (
    <>
      <div className="fb-row">{colors}</div>
      <div className="fb-row">{rest}</div>
    </>
  ) : (
    <>
      {colors}
      <span className="fb-sep" />
      {rest}
    </>
  );
}

const TrailIcon = () => (
  <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden>
    <path d="M3 3v7.5c0 1.4 1.1 2.5 2.5 2.5H13" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
  </svg>
);

/** 工具条始终一行：放不下就逐级收紧（1 省掉文字标签，2 用短名称，3 缩小间距），具体样式见 styles.css。 */
function useFit() {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const bar = ref.current;
    if (!bar?.parentElement) return;
    const fit = () => {
      for (let level = 0; level <= 3; level++) {
        bar.dataset.tight = String(level);
        // scrollWidth 不算右侧内边距，直接看最靠右一项的位置
        const room = bar.getBoundingClientRect().right - Math.max(...[...bar.children].map((c) => c.getBoundingClientRect().right));
        if (room >= 8) break;
      }
    };
    fit();
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(fit);
    ro.observe(bar.parentElement);
    return () => ro.disconnect();
  });
  return ref;
}

// ---------------------------------------------------------------- 主体

const TABS = ["trail", "arrows", "names"] as const;
type Tab = (typeof TABS)[number];

export function FeedbackSettings({ settings: s, onChange }: { settings: Settings; onChange: Change }) {
  const trail = (patch: Partial<Settings["trail"]>, coalesce?: string) => onChange((x) => ({ ...x, trail: { ...x.trail, ...patch } }), coalesce);
  const label = (patch: Partial<Settings["label"]>, coalesce?: string) => onChange((x) => ({ ...x, label: { ...x.label, ...patch } }), coalesce);
  const [tab, setTab] = useState<Tab>("trail");
  /** 正在改哪种颜色；轨迹只有 color。 */
  const [coloring, setColoring] = useState<"color" | "background" | null>(null);
  const bar = useFit();
  const tabs = useRef<HTMLDivElement>(null);
  const refocus = useRef<typeof coloring>(null);
  useEffect(() => {
    if (coloring || !refocus.current) return;
    bar.current?.querySelector<HTMLElement>(`[data-color="${refocus.current}"]`)?.focus();
    refocus.current = null;
  }, [coloring, bar]);

  const items = {
    trail: { name: t("ui.prefs.layer_trail"), aria: t("ui.prefs.show_trail"), title: undefined, icon: <TrailIcon />, on: s.trail.show, set: (v: boolean) => trail({ show: v }) },
    arrows: { name: t("ui.prefs.layer_arrows"), aria: t("ui.prefs.show_arrows"), title: undefined, icon: "↓→", on: s.label.arrows ?? true, set: (v: boolean) => label({ arrows: v }) },
    names: { name: t("ui.prefs.layer_names"), aria: t("ui.prefs.show_label"), title: t("ui.prefs.layer_names_sub"), icon: "Aa", on: s.label.show, set: (v: boolean) => label({ show: v }) },
  };
  const cur = items[tab];
  const isTrail = tab === "trail";
  const colors = isTrail
    ? [{ key: "color" as const, name: t("ui.prefs.color"), swatch: swatch(s.trail) }]
    : [
        { key: "color" as const, name: t("ui.prefs.text_color"), swatch: css(s.label.color_normal) },
        { key: "background" as const, name: t("ui.prefs.background"), swatch: css(background(s)) },
      ];
  const pick = (next: Tab) => {
    setTab(next);
    setColoring(null);
  };
  const closeColors = () => {
    refocus.current = coloring;
    setColoring(null);
  };
  const onTabKey = (e: React.KeyboardEvent) => {
    const dir = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
    if (!dir) return;
    e.preventDefault();
    const i = (TABS.indexOf(tab) + dir + TABS.length) % TABS.length;
    pick(TABS[i]);
    tabs.current?.querySelectorAll<HTMLElement>("button")[i].focus();
  };
  const hint = coloring === "background" ? t("ui.prefs.background_note") : !isTrail ? t("ui.prefs.text_shared") : s.trail.show && s.trail.fade_out && s.label.show ? t("ui.prefs.fade_note") : "";

  return (
    <div className="fb">
      <h3>{t("ui.prefs.group_feedback")}</h3>
      <div className="fb-stage">
        <Preview s={s} />
        <div className="fb-tabs" role="tablist" aria-label={t("ui.prefs.group_feedback")} ref={tabs} onKeyDown={onTabKey}>
          {TABS.map((k) => (
            <button
              key={k}
              type="button"
              role="tab"
              aria-selected={tab === k}
              aria-label={items[k].on ? items[k].name : `${items[k].name}, ${t("cli.state_off")}`}
              title={items[k].title}
              tabIndex={tab === k ? 0 : -1}
              className={items[k].on ? undefined : "off"}
              onClick={() => pick(k)}
            >
              <span className="fb-tab-ico" aria-hidden>
                {items[k].icon}
              </span>
              <span className="fb-tab-name">{items[k].name}</span>
            </button>
          ))}
        </div>
        <div
          key={tab}
          className={coloring === "background" ? "fb-bar two-rows" : "fb-bar"}
          role="tabpanel"
          aria-label={coloring ? `${cur.name} · ${colors.find((c) => c.key === coloring)?.name}` : cur.name}
          ref={bar}
          onKeyDown={(e) => {
            if (coloring && e.key === "Escape") closeColors();
          }}
        >
          {coloring === "background" ? (
            <Palette value={background(s)} presets={BACKGROUNDS} minOpacity={0} onReset={() => label({ background: BACKGROUND, outline: true })} extra={<Chip label={t("ui.prefs.outline")} disabled={!canOutline(s)} checked={s.label.outline ?? true} onChange={(v) => label({ outline: v })} />} onGradient={trail} onChange={(c, part) => label({ background: c }, `b${part}`)} onClose={closeColors} />
          ) : coloring && isTrail ? (
            <Palette value={s.trail.color_normal} trail={s.trail} onGradient={trail} onChange={(c, part) => trail(part === "a" ? { color_normal: c } : { color_normal: c, gradient: undefined }, `t${part}`)} onClose={closeColors} />
          ) : coloring ? (
            <Palette value={s.label.color_normal} onReset={() => label({ color_normal: TEXT_COLOR })} onGradient={trail} onChange={(c, part) => label({ color_normal: c }, `l${part}`)} onClose={closeColors} />
          ) : (
            <>
              <input type="checkbox" className="switch small" aria-label={cur.aria} title={cur.aria} checked={cur.on} onChange={(e) => cur.set(e.target.checked)} />
              <span className="fb-sep" />
              <fieldset className="fb-opts" disabled={!cur.on}>
                {isTrail ? (
                  <Stepper label={t("ui.prefs.width")} value={s.trail.width} min={1} max={10} step={0.5} digits={2} unit="px" onChange={(v) => trail({ width: v }, "tw")} />
                ) : (
                  <Stepper label={t("ui.prefs.size")} value={s.label.font_size ?? 24} min={16} max={96} step={4} digits={0} unit="px" onChange={(v) => label({ font_size: v }, "lfs")} />
                )}
                {colors.map((c) => (
                  <button key={c.key} type="button" className={isTrail ? "fb-color" : "fb-color named"} data-color={c.key} aria-label={`${cur.name} · ${c.name}`} title={c.name} onClick={() => setColoring(c.key)}>
                    <span className="fb-swatch">
                      <span style={{ background: c.swatch }} />
                    </span>
                    <span className="fb-text">{c.name}</span>
                  </button>
                ))}
                {isTrail && !isMac() && <Chip label={t("ui.prefs.trail_glow")} checked={s.trail.glow ?? true} onChange={(v) => trail({ glow: v })} />}
                {isTrail && <Chip label={t("ui.prefs.trail_gray")} title={t("ui.prefs.trail_gray_help")} checked={s.trail.gray_unmatched ?? false} onChange={(v) => trail({ gray_unmatched: v })} />}
                {isTrail && <Chip label={t("ui.prefs.fade_out")} short={t("ui.prefs.fade_out_short")} checked={s.trail.fade_out} onChange={(v) => trail({ fade_out: v })} />}
                {/* 结束提示（命中的手势名、未识别）停留多久（#204） */}
                {tab === "names" && <Stepper label={t("ui.prefs.label_hold")} value={holdSeconds(s)} min={0.3} max={3} step={0.1} digits={3} unit="s" onChange={(v) => label({ hold_ms: Math.round(v * 1000) }, "lh")} />}
              </fieldset>
            </>
          )}
        </div>
      </div>
      <p className="fb-note">{hint}</p>
    </div>
  );
}
