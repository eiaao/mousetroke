// 偏好设置 · 外观里的“画手势时的反馈”小节：动态预览、三个互相独立的图层（轨迹、方向箭头、手势名）、两栏样式。
import { useEffect, useRef, useState } from "react";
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

type Change = (f: (s: Settings) => Settings, coalesce?: string) => void;

// ---------------------------------------------------------------- 预览

const VIEW_W = 690;
const VIEW_H = 188;
const PATH: [number, number][] = [[250, 34], [250, 136], [440, 136]];
const DRAW = 1500;
const HOLD = 450;
const SHOW = 1100;
const FADE = 450;
const PAUSE = 500;
const CYCLE = DRAW + HOLD + SHOW + FADE + PAUSE;
const L1 = PATH[1][1] - PATH[0][1];
const TOTAL = L1 + (PATH[2][0] - PATH[1][0]);

/** 动画第 t 毫秒的画面：轨迹点、已识别段数、是否对上 / 松开 / 淡出程度。 */
function frameAt(t: number) {
  const d = Math.min(1, t / DRAW) * TOTAL;
  const pts: [number, number][] = d <= L1 ? [PATH[0], [PATH[0][0], PATH[0][1] + d]] : [PATH[0], PATH[1], [PATH[1][0] + d - L1, PATH[1][1]]];
  const seg = d <= L1 ? (d > 24 ? 1 : 0) : d - L1 > 24 ? 2 : 1;
  const release = DRAW + HOLD;
  const released = t >= release;
  // 轨迹松开就淡出（引擎同样在松开时淡出或清空）；手势名再停一会儿
  const trailFade = released ? Math.max(0, 1 - (t - release) / FADE) : 1;
  const fadeStart = release + SHOW;
  const fade = t < fadeStart ? 1 : Math.max(0, 1 - (t - fadeStart) / FADE);
  return { pts, seg, matched: seg === 2 && d > TOTAL * 0.8, released, trailFade, fade, gone: t >= fadeStart + FADE };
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

/** 循环播放：画 ↓ 再 →，对上“关闭标签页”，松开后轨迹淡出、手势名稍后淡出。显示规则与引擎一致。 */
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
  const elapsed = (now - t0) % CYCLE;
  const f = frameAt(elapsed);
  const showTrail = s.trail.show;
  const arrows = s.label.arrows ?? true;
  const names = s.label.show;
  const none = !showTrail && !arrows && !names;

  const [trailColor, trailAlpha] = splitColor(s.trail.color_normal);
  // 关掉“完成后淡出”时，引擎松开即清空轨迹
  const trailOpacity = !f.released ? 1 : s.trail.fade_out ? f.trailFade : 0;
  const arrowText = f.seg === 0 ? "" : f.seg === 1 ? "↓" : "↓ →";
  const name = t("builtin.gesture.close_tab");
  const text = f.released ? (names ? name : "") : f.matched && names ? name : arrows ? arrowText : "";
  const textColor = css(s.label.color_normal);
  const tip = f.pts[f.pts.length - 1];

  return (
    <div className="fb-stage">
      <div className="fb-stage-art" aria-hidden>
        <span className="fb-stage-tag">{t("ui.prefs.preview")}</span>
        <svg viewBox={`0 0 ${VIEW_W} ${VIEW_H}`} preserveAspectRatio="xMidYMid meet">
          {showTrail && (
            <g className="fb-trail" opacity={trailOpacity} fill="none" stroke={trailColor} strokeLinecap="round" strokeLinejoin="round">
              {trailLayers(s.trail, trailAlpha).map(([width, opacity]) => (
                <polyline key={width} points={f.pts.map((p) => p.join(",")).join(" ")} strokeWidth={width} strokeOpacity={opacity} />
              ))}
            </g>
          )}
          <circle cx={tip[0]} cy={tip[1]} r={5} className="fb-cursor" opacity={f.released ? 0.35 : 1} />
        </svg>
        {text && !f.gone && (
          <span className="fb-bubble" style={{ color: textColor, fontSize: (s.label.font_size ?? 24) / 2, opacity: f.released ? f.fade : 1 }}>
            {text}
          </span>
        )}
        {none && <span className="fb-empty">{t("ui.prefs.preview_none")}</span>}
      </div>
      <button type="button" className="fb-replay" onClick={() => setT0(performance.now())}>
        ↻ {t("ui.prefs.replay")}
      </button>
    </div>
  );
}

// ---------------------------------------------------------------- 控件

function Layer({ icon, title, sub, aria, checked, onChange }: { icon: React.ReactNode; title: string; sub: string; aria: string; checked: boolean; onChange: (v: boolean) => void }) {
  return (
    <label className={`fb-layer ${checked ? "on" : ""}`}>
      <span className="fb-layer-ico">{icon}</span>
      <span className="fb-layer-text">
        <b>{title}</b>
        <small>{sub}</small>
      </span>
      <input type="checkbox" className="switch small" aria-label={aria} checked={checked} onChange={(e) => onChange(e.target.checked)} />
    </label>
  );
}

function Field({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="fb-field">
      <span>{label}</span>
      {children}
    </div>
  );
}

function Switch({ label, checked, onChange }: { label: string; checked: boolean; onChange: (v: boolean) => void }) {
  return (
    <Field label={label}>
      <input type="checkbox" className="switch small" aria-label={label} checked={checked} onChange={(e) => onChange(e.target.checked)} />
    </Field>
  );
}

function Range({ label, value, min, max, step, text, onChange }: { label: string; value: number; min: number; max: number; step: number; text: string; onChange: (v: number) => void }) {
  return (
    <Field label={label}>
      <span className="fb-range">
        <input type="range" min={min} max={max} step={step} value={value} aria-label={label} onChange={(e) => onChange(Number(e.target.value))} />
        <span className="num">{text}</span>
      </span>
    </Field>
  );
}

function Swatch({ value, label, onChange }: { value: string; label: string; onChange: (rgb: string) => void }) {
  return (
    <span className="swatch fb-swatch" style={{ background: css(value) }}>
      <input type="color" value={splitColor(value)[0]} aria-label={label} onChange={(e) => onChange(e.target.value)} />
    </span>
  );
}

/** 颜色的不透明度（#RRGGBBAA 的 AA）。 */
function Opacity({ value, onChange }: { value: string; onChange: (color: string) => void }) {
  const [rgb, a] = splitColor(value);
  return (
    <Range label={t("ui.prefs.opacity")} value={Math.round(a * 20) / 20} min={0.1} max={1} step={0.05} text={`${Math.round(a * 100)}%`} onChange={(v) => onChange(joinColor(rgb, v))} />
  );
}

const TrailIcon = () => (
  <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden>
    <path d="M3 3v7.5c0 1.4 1.1 2.5 2.5 2.5H13" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
  </svg>
);

// ---------------------------------------------------------------- 主体

export function FeedbackSettings({ settings: s, onChange }: { settings: Settings; onChange: Change }) {
  const trail = (patch: Partial<Settings["trail"]>, coalesce?: string) => onChange((x) => ({ ...x, trail: { ...x.trail, ...patch } }), coalesce);
  const label = (patch: Partial<Settings["label"]>, coalesce?: string) => onChange((x) => ({ ...x, label: { ...x.label, ...patch } }), coalesce);
  // 引擎按 0.3–3 秒执行，手改配置的超范围值也按实际生效的时长显示
  const holdS = Math.min(3, Math.max(0.3, (s.label.hold_ms ?? 600) / 1000));
  const arrows = s.label.arrows ?? true;
  const textOff = !arrows && !s.label.show;
  return (
    <div className="fb">
      <div className="fb-head">
        <h3>{t("ui.prefs.group_feedback")}</h3>
        <span className="muted">{t("ui.prefs.feedback_sub")}</span>
      </div>
      <Preview s={s} />
      <div className="fb-layers">
        <Layer icon={<TrailIcon />} title={t("ui.prefs.layer_trail")} sub={t("ui.prefs.layer_trail_sub")} aria={t("ui.prefs.show_trail")} checked={s.trail.show} onChange={(v) => trail({ show: v })} />
        <Layer icon="↓→" title={t("ui.prefs.layer_arrows")} sub={t("ui.prefs.layer_arrows_sub")} aria={t("ui.prefs.show_arrows")} checked={arrows} onChange={(v) => label({ arrows: v })} />
        <Layer icon="Aa" title={t("ui.prefs.layer_names")} sub={t("ui.prefs.layer_names_sub")} aria={t("ui.prefs.show_label")} checked={s.label.show} onChange={(v) => label({ show: v })} />
      </div>
      <div className="fb-styles">
        <fieldset className="fb-col" disabled={!s.trail.show}>
          <h3>{t("ui.prefs.trail_style")}</h3>
          <Range label={t("ui.prefs.width")} value={s.trail.width} min={1} max={10} step={0.5} text={`${s.trail.width} px`} onChange={(v) => trail({ width: v }, "tw")} />
          <Field label={t("ui.prefs.color")}>
            <Swatch value={s.trail.color_normal} label={`${t("ui.prefs.layer_trail")} · ${t("ui.prefs.color")}`} onChange={(rgb) => trail({ color_normal: joinColor(rgb, splitColor(s.trail.color_normal)[1]) }, "tc")} />
          </Field>
          <Opacity value={s.trail.color_normal} onChange={(c) => trail({ color_normal: c }, "ta")} />
          <div className="fb-switches">
            {!isMac() && <Switch label={t("ui.prefs.trail_glow")} checked={s.trail.glow ?? true} onChange={(v) => trail({ glow: v })} />}
            <Switch label={t("ui.prefs.fade_out")} checked={s.trail.fade_out} onChange={(v) => trail({ fade_out: v })} />
          </div>
        </fieldset>
        <fieldset className="fb-col" disabled={textOff}>
          <h3>
            {t("ui.prefs.text_style")} <span className="fb-shared">· {t("ui.prefs.text_style_shared")}</span>
          </h3>
          <Range label={t("ui.prefs.size")} value={s.label.font_size ?? 24} min={16} max={96} step={4} text={`${s.label.font_size ?? 24} px`} onChange={(v) => label({ font_size: v }, "lfs")} />
          <Field label={t("ui.prefs.color")}>
            <Swatch value={s.label.color_normal} label={`${t("ui.prefs.text_style")} · ${t("ui.prefs.color")}`} onChange={(rgb) => label({ color_normal: joinColor(rgb, splitColor(s.label.color_normal)[1]) }, "lc")} />
          </Field>
          <Opacity value={s.label.color_normal} onChange={(c) => label({ color_normal: c }, "la")} />
          {/* 结束提示（命中的手势名、未识别）停留多久（#204） */}
          <Range label={t("ui.prefs.label_hold")} value={holdS} min={0.3} max={3} step={0.1} text={`${holdS.toFixed(1)} s`} onChange={(v) => label({ hold_ms: Math.round(v * 1000) }, "lh")} />
          {textOff && <p className="fb-note">{t("ui.prefs.text_style_off")}</p>}
        </fieldset>
      </div>
    </div>
  );
}
