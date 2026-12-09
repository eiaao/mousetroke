// 偏好设置 · 画手势时的反馈：动态预览、三个互相独立的图层（轨迹、方向箭头、手势名）、两栏样式。
import { useEffect, useRef, useState } from "react";
import type { Settings } from "../types";
import { t } from "../i18n";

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
  const released = t >= DRAW + HOLD;
  const fadeStart = DRAW + HOLD + SHOW;
  const fade = t < fadeStart ? 1 : Math.max(0, 1 - (t - fadeStart) / FADE);
  return { pts, seg, matched: seg === 2 && d > TOTAL * 0.8, released, fade, gone: t >= fadeStart + FADE };
}

/** 循环播放：画 ↓ 再 →，对上“关闭标签页”，松开后变成识别成功的颜色并淡出。显示规则与引擎一致。 */
function Preview({ s }: { s: Settings }) {
  const reduced = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
  const [t0, setT0] = useState(() => performance.now());
  const [now, setNow] = useState(() => performance.now());
  const raf = useRef(0);
  useEffect(() => {
    if (reduced || typeof requestAnimationFrame !== "function") return;
    const tick = (n: number) => {
      setNow(n);
      raf.current = requestAnimationFrame(tick);
    };
    raf.current = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf.current);
  }, [reduced]);
  // 减弱动态效果：固定显示“对上手势、还没松开”的一帧
  const elapsed = reduced ? DRAW + HOLD - 1 : (now - t0) % CYCLE;
  const f = frameAt(elapsed);
  const showTrail = s.trail.show;
  const arrows = s.label.arrows ?? true;
  const names = s.label.show;
  const none = !showTrail && !arrows && !names;

  const trailColor = css(f.released ? s.trail.color_matched : s.trail.color_normal);
  const trailOpacity = f.gone ? 0 : s.trail.fade_out ? f.fade : 1;
  const arrowText = f.seg === 0 ? "" : f.seg === 1 ? "↓" : "↓ →";
  const name = t("builtin.gesture.close_tab");
  const text = f.released ? (names ? name : "") : f.matched && names ? name : arrows ? arrowText : "";
  const textColor = css(f.released ? s.label.color_matched : s.label.color_normal);
  const tip = f.pts[f.pts.length - 1];

  return (
    <div className="fb-stage" aria-hidden>
      <span className="fb-stage-tag">{t("ui.prefs.preview")}</span>
      {!reduced && (
        <button type="button" className="fb-replay" onClick={() => setT0(performance.now())} tabIndex={-1}>
          ↻ {t("ui.prefs.replay")}
        </button>
      )}
      <svg viewBox={`0 0 ${VIEW_W} ${VIEW_H}`} preserveAspectRatio="xMidYMid meet">
        {showTrail && (
          <polyline
            points={f.pts.map((p) => p.join(",")).join(" ")}
            fill="none"
            stroke={trailColor}
            strokeOpacity={trailOpacity}
            strokeWidth={s.trail.width}
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        )}
        <circle cx={tip[0]} cy={tip[1]} r={5} className="fb-cursor" opacity={f.released ? 0.35 : 1} />
      </svg>
      {text && !f.gone && (
        <span
          className="fb-bubble"
          style={{ color: textColor, fontSize: (s.label.font_size ?? 24) / 2, opacity: f.released ? f.fade : 1 }}
        >
          {text}
        </span>
      )}
      {none && <span className="fb-empty">{t("ui.prefs.preview_none")}</span>}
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

/** 一对颜色：画的时候 → 识别成功。只改颜色，不透明度由下面的滑块统一设置。 */
function ColorPair({ what, normal, matched, onNormal, onMatched }: { what: string; normal: string; matched: string; onNormal: (c: string) => void; onMatched: (c: string) => void }) {
  const drawing = t("ui.prefs.while_drawing");
  const hit = t("ui.prefs.on_match");
  return (
    <Field label={t("ui.prefs.color")}>
      <span className="fb-pair">
        <Swatch value={normal} label={`${what} · ${drawing}`} onChange={(rgb) => onNormal(joinColor(rgb, splitColor(normal)[1]))} />
        {drawing}
        <span aria-hidden>→</span>
        <Swatch value={matched} label={`${what} · ${hit}`} onChange={(rgb) => onMatched(joinColor(rgb, splitColor(matched)[1]))} />
        {hit}
      </span>
    </Field>
  );
}

/** 一对颜色共用的不透明度：显示“画的时候”的值，拖动时两种颜色一起改。 */
function Opacity({ normal, matched, onChange }: { normal: string; matched: string; onChange: (normal: string, matched: string) => void }) {
  const a = splitColor(normal)[1];
  return (
    <Range
      label={t("ui.prefs.opacity")}
      value={Math.round(a * 20) / 20}
      min={0.1}
      max={1}
      step={0.05}
      text={`${Math.round(a * 100)}%`}
      onChange={(v) => onChange(joinColor(splitColor(normal)[0], v), joinColor(splitColor(matched)[0], v))}
    />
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
  const arrows = s.label.arrows ?? true;
  const textOff = !arrows && !s.label.show;
  return (
    <div className="pref-group fb">
      <div className="fb-head">
        <h2>{t("ui.prefs.group_feedback")}</h2>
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
          <ColorPair what={t("ui.prefs.layer_trail")} normal={s.trail.color_normal} matched={s.trail.color_matched} onNormal={(c) => trail({ color_normal: c }, "tc")} onMatched={(c) => trail({ color_matched: c }, "tm")} />
          <Opacity normal={s.trail.color_normal} matched={s.trail.color_matched} onChange={(n, m) => trail({ color_normal: n, color_matched: m }, "ta")} />
          <Field label={t("ui.prefs.fade_out")}>
            <input type="checkbox" className="switch small" aria-label={t("ui.prefs.fade_out")} checked={s.trail.fade_out} onChange={(e) => trail({ fade_out: e.target.checked })} />
          </Field>
        </fieldset>
        <fieldset className="fb-col" disabled={textOff}>
          <h3>
            {t("ui.prefs.text_style")} <span className="fb-shared">· {t("ui.prefs.text_style_shared")}</span>
          </h3>
          <Range label={t("ui.prefs.size")} value={s.label.font_size ?? 24} min={16} max={96} step={4} text={`${s.label.font_size ?? 24} px`} onChange={(v) => label({ font_size: v }, "lfs")} />
          <ColorPair what={t("ui.prefs.text_style")} normal={s.label.color_normal} matched={s.label.color_matched} onNormal={(c) => label({ color_normal: c }, "lc")} onMatched={(c) => label({ color_matched: c }, "lm")} />
          <Opacity normal={s.label.color_normal} matched={s.label.color_matched} onChange={(n, m) => label({ color_normal: n, color_matched: m }, "la")} />
          {textOff && <p className="fb-note">{t("ui.prefs.text_style_off")}</p>}
        </fieldset>
      </div>
    </div>
  );
}
