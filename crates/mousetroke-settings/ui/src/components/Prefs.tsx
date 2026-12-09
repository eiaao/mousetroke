import type { EngineStatus, Settings } from "../types";
import { KeysInput } from "./KeysInput";
import { LANGS, t, useLang, type Lang, type LangSetting, type MsgKey } from "../i18n";
import { isMac } from "../platform";
import { FeedbackSettings } from "./Feedback";

function Toggle({ label, help, checked, disabled, onChange }: { label: string; help?: string; checked: boolean; disabled?: boolean; onChange: (v: boolean) => void }) {
  return (
    <label className="pref-row toggle-row">
      <span className="pref-label">
        {label}
        {help && <small>{help}</small>}
      </span>
      <input type="checkbox" className="switch" checked={checked} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />
    </label>
  );
}

function Slider({ label, help, value, min, max, step, unit, onChange }: { label: string; help?: string; value: number; min: number; max: number; step: number; unit: string; onChange: (v: number) => void }) {
  return (
    <div className="pref-row">
      <span className="pref-label">
        {label}
        {help && <small>{help}</small>}
      </span>
      <span className="slider">
        <input type="range" min={min} max={max} step={step} value={value} onChange={(e) => onChange(Number(e.target.value))} />
        <span className="num">
          {value}
          {unit}
        </span>
      </span>
    </div>
  );
}

/** 语言选项用它自己的语言显示名称（English 永远显示 English）。 */
const TAG_TO_NAME: Record<Lang, MsgKey> = {
  "zh-CN": "lang.name.zh_cn",
  "zh-TW": "lang.name.zh_tw",
  "en-US": "lang.name.en_us",
  "es-ES": "lang.name.es_es",
  "fr-FR": "lang.name.fr_fr",
  "de-DE": "lang.name.de_de",
  "ja-JP": "lang.name.ja_jp",
  "pt-BR": "lang.name.pt_br",
  "ru-RU": "lang.name.ru_ru",
  "it-IT": "lang.name.it_it",
  "ko-KR": "lang.name.ko_kr",
  "qps-ploc": "lang.name.en_us",
};

function langSelfName(l: Lang): string {
  return t(TAG_TO_NAME[l]);
}

export function Prefs({
  settings,
  onChange,
  engine,
  onAutostart,
}: {
  settings: Settings;
  onChange: (f: (s: Settings) => Settings, coalesce?: string) => void;
  engine: EngineStatus;
  onAutostart: (on: boolean) => void;
}) {
  const s = settings;
  const [lang, setLang] = useLang();
  const onLanguage = (l: LangSetting) => {
    setLang(l);
    onChange((x) => ({ ...x, language: l }));
  };
  return (
    <section className="prefs" aria-label={t("ui.prefs.title")}>
      <h1>{t("ui.prefs.title")}</h1>

      <div className="pref-group">
        <h2>{t("ui.prefs.group_startup")}</h2>
        <div className="pref-row">
          <span className="pref-label">{t("ui.prefs.language")}</span>
          <span className="pref-control">
            <select className="lang-select" value={s.language ?? "auto"} onChange={(e) => onLanguage(e.target.value as LangSetting)}>
              <option value="auto">{t("lang.auto", { lang: langSelfName(lang) })}</option>
              {LANGS.map((l) => (
                <option key={l} value={l}>{langSelfName(l)}</option>
              ))}
            </select>
          </span>
        </div>
        <Toggle
          label={t("ui.prefs.autostart")}
          help={engine.exeFound ? undefined : t("ui.prefs.autostart_help")}
          checked={engine.autostart}
          onChange={onAutostart}
        />
        <Toggle label={t("ui.prefs.show_tray")} checked={s.show_tray} onChange={(v) => onChange((x) => ({ ...x, show_tray: v }))} />
        <div className="update-preference">
          <Toggle label={t("ui.prefs.update_check")} help={t("ui.prefs.update_check_help")} checked={s.update_check ?? true} onChange={(v) => onChange((x) => ({ ...x, update_check: v }))} />
          {/* macOS 不发系统通知，新版本只在菜单栏菜单和设置窗口中标记 */}
          {!isMac() && <Toggle label={t("ui.prefs.update_notify")} help={t("ui.prefs.update_notify_help")} checked={s.update_notify ?? true} disabled={s.update_check === false} onChange={(v) => onChange((x) => ({ ...x, update_notify: v }))} />}
        </div>
        <div className="pref-row">
          <span className="pref-label">
            {t("ui.prefs.pause_hotkey")}
            <small>{t("ui.prefs.pause_hotkey_help")}</small>
          </span>
          <span className="pref-control">
            <KeysInput single value={s.pause_hotkey} onChange={(v) => onChange((x) => ({ ...x, pause_hotkey: v }), "hotkey")} />
          </span>
        </div>
        <Toggle
          label={t("ui.prefs.pause_on_fullscreen")}
          help={t("ui.prefs.pause_on_fullscreen_help")}
          checked={s.pause_on_fullscreen ?? true}
          onChange={(v) => onChange((x) => ({ ...x, pause_on_fullscreen: v }))}
        />
      </div>

      <div className="pref-group">
        <h2>{t("ui.prefs.group_recognition")}</h2>
        <Slider
          label={t("ui.prefs.drag_timeout")}
          help={t("ui.prefs.drag_timeout_help")}
          value={s.drag_timeout_ms}
          min={150}
          max={1500}
          step={50}
          unit=" ms"
          onChange={(v) => onChange((x) => ({ ...x, drag_timeout_ms: v }), "drag")}
        />
        <Slider
          label={t("ui.prefs.stroke_px")}
          help={t("ui.prefs.stroke_px_help")}
          value={s.min_stroke_px}
          min={10}
          max={80}
          step={2}
          unit=" px"
          onChange={(v) => onChange((x) => ({ ...x, min_stroke_px: v }), "stroke")}
        />
        <div className="pref-row">
          <span className="pref-label">{t("ui.prefs.target_mode")}</span>
          <div className="segmented" role="radiogroup">
            {(
              [
                ["under_cursor", "ui.prefs.target_under_cursor"],
                ["focused", "ui.prefs.target_focused"],
              ] as const
            ).map(([v, k]) => (
              <button key={v} type="button" role="radio" aria-checked={s.target_mode === v} className={s.target_mode === v ? "on" : ""} onClick={() => onChange((x) => ({ ...x, target_mode: v }))}>
                {t(k)}
              </button>
            ))}
          </div>
        </div>
      </div>

      <div className="pref-group">
        <h2>{t("ui.prefs.group_appearance")}</h2>
        <div className="pref-row">
          <span className="pref-label" id="pref-theme-label">
            {t("ui.prefs.theme")}
            <small>{t("ui.prefs.theme_help")}</small>
          </span>
          <div className="segmented" role="radiogroup" aria-labelledby="pref-theme-label">
            {(
              [
                ["system", "ui.prefs.theme_system"],
                ["light", "ui.prefs.theme_light"],
                ["dark", "ui.prefs.theme_dark"],
              ] as const
            ).map(([v, k]) => (
              <button key={v} type="button" role="radio" aria-checked={(s.theme ?? "system") === v} className={(s.theme ?? "system") === v ? "on" : ""} onClick={() => onChange((x) => ({ ...x, theme: v === "system" ? undefined : v }))}>
                {t(k)}
              </button>
            ))}
          </div>
        </div>
      </div>

      <FeedbackSettings settings={s} onChange={onChange} />

      <div className="pref-group">
        <Toggle label={t("ui.prefs.scribble_bomb")} help={t("ui.prefs.scribble_bomb_help")} checked={s.scribble_bomb ?? true} onChange={(v) => onChange((x) => ({ ...x, scribble_bomb: v }))} />
      </div>
    </section>
  );
}
