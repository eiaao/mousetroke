import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { api, errText, httpToConfirm } from "../api";
import type { EngineStatus, PermissionName, PermissionPage, PermissionStatus, Settings, WebDav } from "../types";
import { KeysInput } from "./KeysInput";
import { LANGS, t, useLang, type Lang, type LangSetting, type MsgKey } from "../i18n";
import { modName, quoteJoin } from "../gesture";
import { has, isMac } from "../platform";
import { FeedbackSettings } from "./Feedback";
import { MenuLook } from "./MenuLook";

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

function accessibilityTitleKey(page: PermissionPage): MsgKey {
  if (page === "device_control") return "mac.setup.device_control";
  if (page === "add_app") return "mac.setup.control_mac";
  return "mac.setup.accessibility";
}

/** 偏好设置里的系统权限状态与去授权入口（仅 macOS）。 */
export function MacPermissions({
  permissionPage = "accessibility",
  initialPermissions,
  focusSignal = 0,
}: {
  permissionPage?: PermissionPage;
  initialPermissions?: PermissionStatus;
  /** 非 0 时滚入视口并短暂高亮，用于从录屏未授权提醒跳转进来。 */
  focusSignal?: number;
}) {
  const [status, setStatus] = useState<PermissionStatus | undefined>(initialPermissions);
  const [busy, setBusy] = useState<PermissionName | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [highlighted, setHighlighted] = useState(false);
  const groupRef = useRef<HTMLDivElement>(null);
  // 权限刷新单调序号：获焦与轮询统一经此核对，迟到的旧回复不会覆盖更新的权限状态。
  const refreshGen = useRef(0);

  const accessibilityGranted = status?.accessibility === true;
  const inputMonitoringGranted = status ? (status.engine_ready === true || (status.input_monitoring && status.engine_ready !== false)) : false;
  const screenRecordingGranted = status?.screen_recording === true;
  const allGranted = !!status && accessibilityGranted && inputMonitoringGranted && screenRecordingGranted;

  const refresh = useCallback(async () => {
    const gen = ++refreshGen.current;
    try {
      const next = await api.getPermissions();
      if (gen !== refreshGen.current) return;
      setStatus(next);
      setError(null);
    } catch (e) {
      if (gen !== refreshGen.current) return;
      setError(errText(e));
    }
  }, []);

  useEffect(() => {
    const onFocus = () => void refresh();
    void refresh();
    window.addEventListener("focus", onFocus);
    return () => {
      refreshGen.current += 1;
      window.removeEventListener("focus", onFocus);
    };
  }, [focusSignal, refresh]);

  useEffect(() => {
    if (allGranted) return;
    let disposed = false;
    let timer: ReturnType<typeof setTimeout>;
    const poll = async () => {
      if (!document.hidden) {
        await refresh();
      }
      if (!disposed) timer = setTimeout(poll, 2000);
    };
    timer = setTimeout(poll, 2000);
    return () => {
      disposed = true;
      clearTimeout(timer);
    };
  }, [allGranted, refresh]);

  useEffect(() => {
    if (!focusSignal) return;
    groupRef.current?.scrollIntoView({ behavior: "smooth", block: "start" });
    setHighlighted(true);
    const timer = setTimeout(() => setHighlighted(false), 1800);
    return () => clearTimeout(timer);
  }, [focusSignal]);

  const grant = async (permission: PermissionName) => {
    if (busy !== null) return;
    setBusy(permission);
    setError(null);
    try {
      await api.requestPermission(permission);
    } catch (e) {
      setError(errText(e));
    } finally {
      setBusy(null);
    }
  };

  const rows: { id: PermissionName; name: string; why: string; granted: boolean }[] = [
    {
      id: "accessibility",
      name: t(accessibilityTitleKey(permissionPage)),
      why: t("mac.setup.accessibility_why"),
      granted: accessibilityGranted,
    },
    {
      id: "input_monitoring",
      name: t("mac.setup.input_monitoring"),
      why: t("mac.setup.input_monitoring_why"),
      granted: inputMonitoringGranted,
    },
    {
      id: "screen_recording",
      name: t("mac.prefs.screen_recording"),
      why: t("mac.prefs.screen_recording_why"),
      granted: screenRecordingGranted,
    },
  ];

  return (
    <div ref={groupRef} id="mac-permissions" className={`pref-group permissions-group${highlighted ? " highlight" : ""}`}>
      <h2>{t("mac.prefs.permissions_group")}</h2>
      <p className="muted permissions-help">{t("mac.prefs.permissions_help")}</p>
      {rows.map((row) => (
        <div className="pref-row perm-status-row" key={row.id} data-permission={row.id}>
          <span className="pref-label">
            {row.name}
            <small>{row.why}</small>
          </span>
          <span className="perm-status-side">
            <span className={!status ? "muted" : row.granted ? "permission-granted" : "permission-pending"} role="status">
              {!status ? t("mac.setup.checking") : row.granted ? `✓ ${t("mac.setup.granted")}` : t("mac.setup.pending")}
            </span>
            {status && !row.granted && (
              <button
                type="button"
                className="btn small primary"
                disabled={busy !== null}
                aria-label={t("mac.setup.grant_named", { permission: row.name })}
                onClick={() => void grant(row.id)}
              >
                {t("mac.prefs.grant")}
              </button>
            )}
          </span>
        </div>
      ))}
      {error && <p className="field-error" role="alert">{error}</p>}
    </div>
  );
}

export function Prefs({
  settings,
  ignoreConflicts,
  onChange,
  engine,
  onAutostart,
  permissionPage,
  initialPermissions,
  permissionsFocus,
}: {
  settings: Settings;
  /** 有冲突、因此不生效的忽略键 → 冲突手势的名称（#249）。 */
  ignoreConflicts?: Map<number, string[]>;
  onChange: (f: (s: Settings) => Settings, coalesce?: string) => void;
  engine: EngineStatus;
  onAutostart: (on: boolean) => void;
  permissionPage?: PermissionPage;
  initialPermissions?: PermissionStatus;
  permissionsFocus?: number;
}) {
  const s = settings;
  const ignoreKeys = s.ignore_keys ?? [];
  const [lang, setLang] = useLang();
  const onLanguage = (l: LangSetting) => {
    setLang(l);
    onChange((x) => ({ ...x, language: l }));
  };
  return (
    <section className="prefs" aria-label={t("ui.prefs.title")}>
      <h1>{t("ui.prefs.title")}</h1>

      {isMac() && (
        <MacPermissions
          permissionPage={permissionPage}
          initialPermissions={initialPermissions}
          focusSignal={permissionsFocus}
        />
      )}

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
        {has("tray_switch") && <Toggle label={t("ui.prefs.show_tray")} checked={s.show_tray} onChange={(v) => onChange((x) => ({ ...x, show_tray: v }))} />}
        <div className="update-preference">
          <Toggle label={t("ui.prefs.update_check")} help={t("ui.prefs.update_check_help")} checked={s.update_check ?? true} onChange={(v) => onChange((x) => ({ ...x, update_check: v }))} />
          {/* macOS 不发系统通知，新版本只在菜单栏菜单和设置窗口中标记 */}
          {!isMac() && <Toggle label={t("ui.prefs.update_notify")} help={t("ui.prefs.update_notify_help")} checked={s.update_notify ?? true} disabled={s.update_check === false} onChange={(v) => onChange((x) => ({ ...x, update_notify: v }))} />}
        </div>
        {has("pause_hotkey") && <div className="pref-row">
          <span className="pref-label">
            {t("ui.prefs.pause_hotkey")}
            <small>{t("ui.prefs.pause_hotkey_help")}</small>
          </span>
          <span className="pref-control">
            <KeysInput single value={s.pause_hotkey} onChange={(v) => onChange((x) => ({ ...x, pause_hotkey: v }), "hotkey")} />
          </span>
        </div>}
        {has("ignore_keys") && <div className="pref-row ignore-keys-row">
          <span className="pref-label">
            {t("ui.prefs.ignore_keys")}
            <small>{t("ui.prefs.ignore_keys_help", { key: modName(0x5b) })}</small>
            {[...(ignoreConflicts ?? [])].map(([k, names]) => (
              <small key={k} className="field-warn" role="status">
                {t("ui.prefs.ignore_keys_conflict", { key: modName(k), names: quoteJoin(names.slice(0, 3)) + (names.length > 3 ? "…" : "") })}
              </small>
            ))}
          </span>
          <span className="pattern-mods" role="group" aria-label={t("ui.prefs.ignore_keys")}>
            {[0x11, 0x10, 0x12, 0x5b].map((k) => {
              const on = ignoreKeys.includes(k);
              return (
                <button key={k} type="button" className="chip chip-mod" aria-pressed={on} onClick={() => onChange((x) => ({ ...x, ignore_keys: on ? ignoreKeys.filter((v) => v !== k) : [...ignoreKeys, k] }))}>
                  {modName(k)}
                </button>
              );
            })}
          </span>
        </div>}
        <Toggle
          label={t("ui.prefs.pause_on_fullscreen")}
          help={t("ui.prefs.pause_on_fullscreen_help")}
          checked={s.pause_on_fullscreen ?? true}
          onChange={(v) => onChange((x) => ({ ...x, pause_on_fullscreen: v }))}
        />
        {isMac() && <Toggle label={t("mac.ui.prefs.reverse_wheel")} help={t("mac.ui.prefs.reverse_wheel_help")} checked={s.mac_reverse_wheel ?? false} onChange={(v) => onChange((x) => ({ ...x, mac_reverse_wheel: v }))} />}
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
          label={t("ui.prefs.stall_cancel")}
          help={t("ui.prefs.stall_cancel_help")}
          value={(s.stall_cancel_ms ?? 10000) / 1000}
          min={1}
          max={10}
          step={0.5}
          unit=" s"
          onChange={(v) => onChange((x) => ({ ...x, stall_cancel_ms: v * 1000 }), "stall")}
        />
        <Slider
          label={t("ui.prefs.long_press")}
          help={t("ui.prefs.long_press_help")}
          value={s.long_press_ms ?? 500}
          min={200}
          max={2000}
          step={50}
          unit=" ms"
          onChange={(v) => onChange((x) => ({ ...x, long_press_ms: v }), "long_press")}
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
        <FeedbackSettings settings={s} onChange={onChange} />
        {has("menu_look") && <MenuLook settings={s} onChange={onChange} />}
        {has("fun") && <Toggle label={t("ui.prefs.scribble_bomb")} help={t("ui.prefs.scribble_bomb_help")} checked={s.scribble_bomb ?? true} onChange={(v) => onChange((x) => ({ ...x, scribble_bomb: v }))} />}
      </div>
    </section>
  );
}

/** 后端的 WebDav 默认值与 schema.rs 保持一致（旧配置没有这一项时）。 */
export const DEFAULT_WEBDAV: WebDav = {
  enabled: false,
  url: "https://dav.jianguoyun.com/dav/",
  username: "",
  password: "",
  // 坚果云根目录不能直接放文件；与 schema.rs::WebDav::default() 保持一致。
  path: "我的坚果云/mousetroke-config.json", // i18n:allow 坚果云同步文件夹名，不翻译
};

/** 同步设置。测试连接总是用输入框里的值，不要求先保存。 */
/** `actions`：上传、下载按钮，和测试连接排在同一行（测试在左，同步操作靠右）。
    `onConfirmHttp`：公网 http 地址需要用户确认，确认后用新的设置重试。 */
export function WebDavSettings({ webdav, onChange, actions, onConfirmHttp }: { webdav: WebDav; onChange: (f: (s: Settings) => Settings, coalesce?: string) => void; actions?: ReactNode; onConfirmHttp: (host: string, retry: (w: WebDav) => void) => void }) {
  const [testing, setTesting] = useState(false);
  const [ok, setOk] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  // 每次改字段都作废进行中的测试结果：换了密码后，旧请求的成功/失败都不能再显示。
  const gen = useRef(0);
  const patch = (p: Partial<WebDav>, coalesce?: string) => {
    gen.current += 1;
    setOk(null);
    setError(null);
    setTesting(false); // 旧请求作废，按钮恢复可用
    onChange((x) => ({ ...x, webdav: { ...DEFAULT_WEBDAV, ...x.webdav, ...p } }), coalesce);
  };
  const complete = webdav.url.trim() !== "" && webdav.username.trim() !== "" && webdav.password !== "";
  const test = async (w = webdav) => {
    if (!complete) {
      setOk(null);
      setError(t("ui.sync.incomplete"));
      return;
    }
    const myGen = gen.current;
    setTesting(true);
    setOk(null);
    setError(null);
    try {
      await api.webdavTest(w);
      // 期间字段被改过就丢弃这次结果（结果已过期）。
      if (myGen === gen.current) setOk(t("ui.sync.test_ok"));
    } catch (e) {
      if (myGen !== gen.current) return;
      const host = httpToConfirm(e);
      if (host) onConfirmHttp(host, test);
      else setError(errText(e));
    } finally {
      if (myGen === gen.current) setTesting(false);
    }
  };
  return (
    <>
      <Toggle label={t("ui.sync.enabled")} help={t("ui.sync.enabled_help")} checked={webdav.enabled} onChange={(v) => patch({ enabled: v })} />
      {/* 没启用时只留开关，下面的服务器设置和按钮都收起来 */}
      {webdav.enabled && <>
      <div className="pref-row">
        <span className="pref-label">{t("ui.sync.url")}</span>
        <span className="pref-control">
          <input type="text" aria-label={t("ui.sync.url")} className="mono-input" value={webdav.url} spellCheck={false} onChange={(e) => patch({ url: e.target.value }, "sync-url")} />
        </span>
      </div>
      {webdav.url.trim().startsWith("http://") && <p className="field-warn sync-path-help">{t("ui.sync.http.note")}</p>}
      <div className="pref-row">
        <span className="pref-label">{t("ui.sync.username")}</span>
        <span className="pref-control">
          <input type="text" aria-label={t("ui.sync.username")} value={webdav.username} spellCheck={false} autoComplete="off" onChange={(e) => patch({ username: e.target.value }, "sync-username")} />
        </span>
      </div>
      <div className="pref-row">
        <span className="pref-label">
          {t("ui.sync.password")}
          <small>{t("ui.sync.password_help")}</small>
        </span>
        <span className="pref-control">
          <input type="password" aria-label={t("ui.sync.password")} value={webdav.password} autoComplete="off" onChange={(e) => patch({ password: e.target.value }, "sync-password")} />
        </span>
      </div>
      <div className="pref-row">
        <span className="pref-label">{t("ui.sync.path")}</span>
        <span className="pref-control">
          <input type="text" aria-label={t("ui.sync.path")} className="mono-input" value={webdav.path} spellCheck={false} onChange={(e) => patch({ path: e.target.value }, "sync-path")} />
        </span>
      </div>
      <p className="field-help sync-path-help">{t("ui.sync.path_help")}</p>
      <div className="btn-row sync-actions">
        <button type="button" className="btn" disabled={testing} onClick={() => test()}>
          {t("ui.sync.test")}
        </button>
        {actions && <span className="sync-actions-main">{actions}</span>}
      </div>
      {ok && <p className="field-help sync-ok">{ok}</p>}
      {error && <p className="field-error">{error}</p>}
      </>}
    </>
  );
}
