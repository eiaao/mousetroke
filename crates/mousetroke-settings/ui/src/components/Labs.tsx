import { useEffect, useState } from "react";
import { api } from "../api";
import { t, type MsgKey } from "../i18n";
import { isMac } from "../platform";
import type { LabsSettings } from "../types";
import { Wardrobe } from "./Wardrobe";
import { Modal } from "./Dialogs";
import "./Labs.css";

const tr = (id: string) => t(("labs." + id) as MsgKey);
const corners = ["bottom_left", "bottom_right", "top_left", "top_right"];
const sizes = ["small", "medium", "large"];
const defaults: LabsSettings = {
  acknowledged: false,
  keyviz: { enabled: false, mode: "shortcuts", clicks: false, wheel: false, collapse: true,
    position: "bottom_left", size: 1, light: false, opacity: 90, hold_ms: 1200, rows: 1 },
  pet: { enabled: false, key_mode: "shortcuts", show_keys: true, show_mouse: true, show_pad: true, click_through: false,
    character: "niangao-cat", mouse: "milk", pad: "ocean", board: "sky",
    layout: "auto", enter: "auto", legends: "auto", size: 1, position: "bottom_right", display: "", offset: [0, 0] },
  excluded_apps: ["1Password", "Bitwarden", "KeePass", "KeePassXC", "Dashlane", "Enpass"],
};
type Pet = LabsSettings["pet"];
type Feature = "pet" | "keyviz";

function Example({ cfg }: { cfg: LabsSettings["keyviz"] }) {
  const [step, advance] = useState(0);
  useEffect(() => {
    const id = setInterval(() => advance(n => n + 1), cfg.hold_ms + 150);
    return () => clearInterval(id);
  }, [cfg.hold_ms]);
  const mod = isMac() ? "⌘" : "Ctrl+";
  const samples = [mod + "C", isMac() ? "⇧⌘T" : "Ctrl+Shift+T"];
  if (cfg.mode !== "shortcuts") samples.push("Esc");
  if (cfg.mode === "all") samples.push("A");
  if (cfg.clicks) samples.push(t("button.left"));
  if (cfg.wheel) samples.push(tr("up"));
  if (cfg.collapse) samples[0] += " ×3";
  for (const letter of ["V", "Z", "F", "S"]) {
    if (samples.length >= cfg.rows) break;
    samples.push(mod + letter);
  }
  return <div className="labs-demo labs-key-preview" data-position={cfg.position} aria-label={tr("preview")}>
    {samples.slice(0, cfg.rows).map((_, i) =>
      <kbd key={step + i} className={cfg.light ? "light" : ""} style={{ opacity: cfg.opacity / 100, fontSize: [13, 16, 20][cfg.size] }}>
        {samples[(step + i) % samples.length]}
      </kbd>)}
  </div>;
}

export function Labs({ value, onChange }: { value?: LabsSettings; onChange: (value?: LabsSettings) => void }) {
  const raw = value ?? defaults;
  // Freeze the old shared mode before either panel changes it.
  const cfg = raw.pet.key_mode == null
    ? { ...raw, pet: { ...raw.pet, key_mode: raw.keyviz.mode } } : raw;
  const { pet: p, keyviz: k, excluded_apps: apps } = cfg;
  const [active, setActive] = useState<Feature>(k.enabled && !p.enabled ? "keyviz" : "pet");
  const [confirm, setConfirm] = useState<Feature | "mode" | "pet_mode" | "reset">();
  const [resetCount, setResetCount] = useState(0);
  const [manual, setManual] = useState("");
  const [running, setRunning] = useState<string[]>([]);
  const update = (next: Partial<LabsSettings>) => onChange({ ...cfg, ...next });
  const key = (next: Partial<typeof k>) => update({ keyviz: { ...k, ...next } });
  const pet = (next: Partial<Pet>) => update({ pet: { ...p, ...next } });
  const add = (name: string) => {
    name = name.trim();
    if (name && !apps.some(x => x.toLowerCase() === name.toLowerCase())) update({ excluded_apps: [...apps, name] });
    setManual("");
  };
  const toggle = (id: Feature, enabled: boolean) => {
    if (enabled && !cfg.acknowledged) return setConfirm(id);
    if (enabled) setActive(id);
    update({ [id]: { ...cfg[id], enabled } });
  };
  const check = (id: string, checked: boolean, change: (v: boolean) => void) =>
    <input className="switch" aria-label={tr(id)} type="checkbox" checked={checked} onChange={e => change(e.target.checked)} />;
  const modeSelect = (id: "mode" | "pet_mode") => (
    <label>{tr(id)}<select className="lang-select" aria-label={tr(id)}
      value={id === "pet_mode" ? p.key_mode : k.mode} onChange={e => {
        const mode = e.target.value as typeof k.mode;
        if (mode === "all") setConfirm(id);
        else if (id === "pet_mode") pet({ key_mode: mode });
        else key({ mode });
      }}>
      <option value="shortcuts">{tr("shortcuts")}</option>
      <option value="controls">{tr("controls")}</option>
      <option value="all">{tr(id === "pet_mode" ? "actual_keys" : "all")}</option>
    </select></label>
  );
  const select = (id: string, v: string, options: string[], change: (v: string) => void, literal = false) =>
    <label>{tr(id)}<select aria-label={tr(id)} className="lang-select" value={v} onChange={e => change(e.target.value)}>
      {options.map(o => <option key={o} value={o}>{literal && o !== "auto" ? o.toUpperCase() : tr(o)}</option>)}
    </select></label>;
  const range = (id: string, v: number, min: number, max: number, step: number, suffix: string, change: (v: number) => void) =>
    <label>{tr(id)}<span><input aria-label={tr(id)} type="range" min={min} max={max} step={step} value={v} onChange={e => change(+e.target.value)} />
      <output>{v}{suffix}</output></span></label>;
  const feature = (id: Feature) => (
    <div className="labs-feature" data-selected={active === id}>
      <button type="button" aria-pressed={active === id} aria-controls="labs-settings"
        onClick={() => setActive(id)}>
        <svg width="22" height="22" viewBox="0 0 24 24" aria-hidden>
          {id === "pet" ? <>
            <ellipse cx="5" cy="10" rx="2" ry="2.6" /><ellipse cx="19" cy="10" rx="2" ry="2.6" />
            <ellipse cx="9.5" cy="5.5" rx="2" ry="2.6" /><ellipse cx="14.5" cy="5.5" rx="2" ry="2.6" />
            <path d="M12 11c-3 0-7 5-7 7.4 0 2.1 2.3 3.2 4.3 2.4q2.7-1.2 5.4 0c2 .8 4.3-.3 4.3-2.4C19 16 15 11 12 11Z"/>
          </> : <>
            <rect x="2" y="5" width="20" height="14" rx="3"/>
            <path d="M6 9h.1m3.9 0h.1m3.9 0h.1m3.9 0h.1M6 12h.1m3.9 0h.1m3.9 0h.1m3.9 0h.1M8 15h8"/>
          </>}
        </svg>
        <span><strong>{tr(id)}</strong><small>{tr(id + "_hint")}</small></span>
      </button>
      {check(id, cfg[id].enabled, v => toggle(id, v))}
    </div>
  );
  return <div className="prefs labs">
    <div className="labs-page" key={resetCount}>
      <header className="labs-heading">
        <div>
          <h1>{tr("title")}</h1>
          <p>{tr("intro")}</p>
        </div>
        <button type="button" className="link labs-reset" onClick={() => setConfirm("reset")}>{tr("reset")}</button>
      </header>
      <div className="labs-body">
      <div className="labs-features" role="group" aria-label={tr("title")}>
        {feature("pet")}
        {feature("keyviz")}
      </div>
      <section id="labs-settings" className="labs-settings" aria-label={tr(active)} key={active}>
        {active === "pet" ? <>
          <Wardrobe pet={p} onChange={pet} />
          <div className="labs-grid labs-basics">
            {select("size", sizes[p.size], sizes, v => pet({ size: sizes.indexOf(v) }))}
            {select("position", p.position, p.position === "custom" ? [...corners, "custom"] : corners,
              position => pet({ position, display: "", offset: [0,0] }))}
            {modeSelect("pet_mode")}
            <label>{tr("show_keys")}{check("show_keys", p.show_keys, show_keys => pet({ show_keys }))}</label>
          </div>
          <details className="labs-advanced">
            <summary>{tr("advanced_pet")}</summary>
            <div className="labs-grid">
              {select("layout", p.layout, ["auto","60","65","75","tkl","98","100"], layout => pet({ layout }), true)}
              {select("enter", p.enter, ["auto","ansi","iso"], enter => pet({ enter }), true)}
              {select("legends", p.legends, ["auto","us","de","fr"], legends => pet({ legends }), true)}
              <label>{tr("click_through")}{check("click_through", p.click_through, click_through => pet({ click_through }))}</label>
            </div>
            <p>{tr("drag_hint")}</p>
          </details>
        </> : <>
          <Example cfg={k} />
          <div className="labs-grid">
            {modeSelect("mode")}
            {select("position", k.position, [...corners, "bottom_center", "follow"], position => key({ position }))}
            {(["clicks", "wheel"] as const).map(id =>
              <label key={id}>{tr(id)}{check(id, k[id], v => key({ [id]: v }))}</label>)}
          </div>
          <details className="labs-advanced">
            <summary>{tr("advanced_keys")}</summary>
            <div className="labs-grid">
              {select("font", sizes[k.size], sizes, v => key({ size: sizes.indexOf(v) }))}
              {select("color", k.light ? "light" : "dark", ["light", "dark"], v => key({ light: v === "light" }))}
              {range("opacity", k.opacity, 20, 100, 5, "%", opacity => key({ opacity }))}
              {range("hold", k.hold_ms, 200, 10000, 100, " ms", hold_ms => key({ hold_ms }))}
              {range("rows", k.rows, 1, 6, 1, "", rows => key({ rows }))}
              <label>{tr("collapse")}{check("collapse", k.collapse, collapse => key({ collapse }))}</label>
            </div>
          </details>
        </>}
        {/* 排除的程序和录屏提醒只和按键有关：桌宠、按键显示共用同一份列表 */}
        <details className="labs-exclusions">
          <summary>
            <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden>
              <path d="M12 2c3 2 6 3 9 3v6q0 7-9 11-9-4-9-11V5c3 0 6-1 9-3ZM8.5 12l2.5 2.5 5-5"/>
            </svg>
            {tr("excluded")}<span>{apps.length}</span>
          </summary>
          <form onSubmit={e => { e.preventDefault(); add(manual); }}>
            <input value={manual} aria-label={tr("placeholder")} placeholder={tr("placeholder")} onChange={e => setManual(e.target.value)} />
            <button className="btn" disabled={!manual.trim()}>{tr("add")}</button>
            <select className="lang-select" value="" aria-label={tr("running")}
              onFocus={() => api.runningApps().then(list => setRunning([...new Set(list.map(a => a.exe))].sort())).catch(() => setRunning([]))}
              onChange={e => add(e.target.value)}>
              <option value="">{tr("running")}</option>
              {running.map(exe => <option key={exe}>{exe}</option>)}
            </select>
          </form>
          <div className="labs-tags">{apps.map((name, i) => <button className="btn" type="button" key={i}
            aria-label={tr("remove") + " " + name} onClick={() => update({ excluded_apps: apps.filter((_, j) => i !== j) })}>{name} ×</button>)}</div>
        </details>
        <p className="labs-warning">{tr("warning")}</p>
      </section>
      </div>
    </div>
    {confirm && <Modal title={tr(confirm)} onClose={() => setConfirm(undefined)}>
      <div className="modal-body">
        <p>{tr(confirm === "reset" ? "reset_hint" : "warning")}</p>
        {confirm === "mode" && <p>{tr("expose")}</p>}
        {confirm === "pet_mode" && <p>{tr("pet_expose")}</p>}
      </div>
      <footer className="modal-foot btn-row">
        <button type="button" className="btn" onClick={() => setConfirm(undefined)}>{t("common.cancel")}</button>
        <button type="button" className="btn primary" onClick={() => {
          if (confirm === "reset") {
            setResetCount(n => n + 1);
            setActive("pet");
            setManual("");
            onChange(undefined);
          } else if (confirm === "mode") key({ mode: "all" });
          else if (confirm === "pet_mode") pet({ key_mode: "all" });
          else {
            setActive(confirm);
            update({ [confirm]: { ...cfg[confirm], enabled: true }, acknowledged: true });
          }
          setConfirm(undefined);
        }}>{t("common.ok")}</button>
      </footer>
    </Modal>}
  </div>;
}
