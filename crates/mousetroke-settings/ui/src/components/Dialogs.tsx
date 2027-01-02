import { appIdentity, appsHaveNames, has } from "../platform";
import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal, flushSync } from "react-dom";
import { AppIcon, GroupIcon, NavIcon } from "./Icons";
import type { Config, ConfigImportPreview, PresetApp, RunningApp, Scope, Settings, SpPlan, WebDav } from "../types";
import { DEFAULT_WEBDAV, WebDavSettings } from "./Prefs";
import type { DownloadSent } from "../sync";
import { SpImportPage } from "./SpImportPage";
import { ConfigImportPage } from "./ConfigImportPage";
import { api, errText, httpToConfirm } from "../api";
import { fileName, quoteJoin } from "../gesture";
import { displayName, t } from "../i18n";
import { mergeLibraries } from "../library";
import { matchText } from "../pinyin";

/** 通用模态框：Esc 关闭、点遮罩关闭、打开时聚焦第一个输入。 */
export function Modal({ title, onClose, children, wide, className, head, onEscape }: {
  title: string;
  onClose: () => void;
  children: React.ReactNode;
  wide?: boolean;
  className?: string;
  /** 放在标题和关闭按钮之间的内容。 */
  head?: React.ReactNode;
  onEscape?: () => boolean;
}) {
  const box = useRef<HTMLDivElement>(null);
  const closeRef = useRef(onClose);
  closeRef.current = onClose;
  useEffect(() => {
    // 优先聚焦标了 data-focus 的，其次输入框（关闭按钮排在前面，但打开后多半是要输入）
    ((box.current?.querySelector("[data-focus]") ?? box.current?.querySelector("input:not([hidden])") ?? box.current?.querySelector("button")) as HTMLElement | null)?.focus();
  }, []);
  return (
    <div className="modal-backdrop" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div ref={box} className={`modal ${wide ? "wide" : ""} ${className ?? ""}`} role="dialog" aria-modal aria-label={title} onKeyDown={(e) => {
        if (e.key === "Escape") { e.stopPropagation(); e.preventDefault(); if (!onEscape?.()) closeRef.current(); }
      }}>
        <header className="modal-head">
          <h2>{title}</h2>
          {head}
          <button type="button" className="icon-btn" aria-label={t("common.close")} onClick={onClose}>
            ×
          </button>
        </header>
        {children}
      </div>
    </div>
  );
}

/** 选择程序：列出正在运行的窗口，或浏览 exe。 */
export function AppPicker({
  scopes,
  setupOnly = false,
  memberOf,
  onPick,
  onPickDesktop,
  onPickMany,
  onClose,
  defaultGroup = -1,
}: {
  scopes: Scope[];
  /** 添加程序时默认放进的分组（作用域位置，-1 = 不放进分组）。 */
  defaultGroup?: number;
  /** Adding a destination from a gesture transfer always creates an enabled app scope. */
  setupOnly?: boolean;
  /** 给分组添加成员：标题改为“添加到分组”，已在本组的置灰。 */
  memberOf?: Scope;
  /** `group`：要放进的分组（作用域位置），-1 或缺省 = 不放进分组。 */
  onPick: (exe: string, disable: boolean, name?: string, group?: number) => void;
  /** 选中桌面。 */
  onPickDesktop?: (disable: boolean) => void;
  /** 一次禁用多个（建议清单「全部禁用」）。 */
  onPickMany: (apps: PresetApp[]) => void;
  onClose: () => void;
}) {
  // 添加后的用途：单独设置手势，还是在里面禁用手势（远程桌面、3D 软件常用）
  const [disable, setDisable] = useState(false);
  // 放进分组（#170）：只在添加程序、单独设置手势时提供
  const groups = setupOnly || memberOf ? [] : scopes.flatMap((s, i) => (s.kind === "group" ? [{ i, s }] : []));
  const [group, setGroup] = useState(groups.some((g) => g.i === defaultGroup) ? defaultGroup : -1);
  const pickOne = (exe: string) => onPick(exe, disable, undefined, disable ? -1 : group);
  const [apps, setApps] = useState<RunningApp[] | null>(null);
  const [presets, setPresets] = useState<PresetApp[] | null>(null);
  const [q, setQ] = useState("");
  const [picking, setPicking] = useState(false);
  const [pickError, setPickError] = useState<string | null>(null);
  useEffect(() => {
    api.runningApps().then(setApps, () => setApps([]));
    api.presetApps().then(setPresets, () => setPresets([]));
  }, []);
  const pickWindow = async () => {
    setPicking(true);
    setPickError(null);
    try {
      const p = await api.pickWindow();
      if (p?.desktop) onPickDesktop?.(disable);
      else if (p) pickOne(p.exe);
    } catch (e) {
      setPickError(errText(e));
    } finally {
      setPicking(false);
    }
  };
  const k = q.trim().toLowerCase();
  const desktopScope = scopes.find((s) => s.kind === "special" && s.special === "desktop");
  const showDesktop = !!onPickDesktop && (!k || matchText(t("scope.desktop"), k) || "desktop".includes(k));
  const desktopDone = disable ? !!desktopScope?.disabled : !!desktopScope;
  const shown = useMemo(() => (apps ?? []).filter((a) => !k || matchText(a.exe, k) || matchText(a.title, k)), [apps, k]);
  const scopeOf = (exe: string) => scopes.find((s) => s.kind === "app" && appIdentity(s.app?.exe ?? "").toLowerCase() === appIdentity(exe).toLowerCase());
  const inGroup = (exe: string) => !!memberOf?.members?.some((m) => appIdentity(m.exe).toLowerCase() === appIdentity(exe).toLowerCase());
  const taken = (exe: string) => (memberOf ? inGroup(exe) : !!scopeOf(exe));
  const isOff = (exe: string) => !!scopeOf(exe)?.disabled;
  // 建议清单：只列本机检测到的（#162）；搜索时一起过滤
  const suggestions = useMemo(
    () => (presets ?? []).filter((p) => p.path && (!k || matchText(displayName(p.name, p.name_key), k) || matchText(p.exe, k))),
    [presets, k],
  );
  // 直接输入程序文件名（Windows，#162）：按文件名全匹配、不分大小写，装在哪里都算；
  // 没写 .exe 时自动补上（输到一半的 .e/.ex 也算），逗号、分号或空白分隔可一次添加多个。
  // 写了 .exe 总是给出这一行；没写时只在搜不到任何程序时才给出
  const typed = useMemo(() => {
    if (appsHaveNames()) return { names: [] as string[], explicit: false };
    const seen = new Set<string>();
    // 空格只在 .exe 之后才算分隔，带空格的程序名（Cinema 4D.exe）保持完整
    const tokens = q.replace(/\.exe\s+/gi, ".exe,").split(/[,;\uff0c\uff1b\u3001]+/).map((s) => s.trim()).filter((s) => /^[^\\/:*?|\u0022\u003c\u003e]+$/.test(s));
    const names = tokens
      .map((s) => (/\.exe$/i.test(s) ? s : s.replace(/\.(ex?)?$/i, "") + ".exe"))
      .filter((s) => s.length > 4 && !seen.has(s.toLowerCase()) && seen.add(s.toLowerCase()));
    return { names, explicit: tokens.some((s) => /\.exe$/i.test(s)) };
  }, [q]);
  const nothingFound = apps !== null && shown.length === 0 && !(disable && suggestions.length > 0) && !showDesktop;
  const typedNew = typed.names.filter((exe) => !(disable ? isOff(exe) : taken(exe)));
  const typedRow = typed.names.length > 0 && (typed.explicit || nothingFound) && (typed.names.length === 1 || disable || !!memberOf);
  const installedToDisable = suggestions.filter((p) => p.path && !isOff(p.exe));
  return (
    <Modal title={memberOf ? t("ui.groups.add_member_title", { group: displayName(memberOf.name, memberOf.name_key) }) : t("ui.picker.title")} onClose={onClose}>
      <div className="modal-body">
        {!setupOnly && <div className="segmented picker-mode" role="radiogroup" aria-label={t("ui.picker.mode_aria")}>
          <button type="button" role="radio" aria-checked={!disable} className={!disable ? "on" : ""} onClick={() => setDisable(false)}>
            {t("ui.picker.mode_set")}
          </button>
          <button type="button" role="radio" aria-checked={disable} className={disable ? "on" : ""} onClick={() => setDisable(true)}>
            {t("ui.picker.mode_disable")}
          </button>
        </div>}
        <div className="picker-search-row">
          <input className="search" type="search" placeholder={disable ? t("ui.picker.search_off") : t("ui.picker.search_on")} value={q} onChange={(e) => setQ(e.target.value)} />
          {!disable && groups.length > 0 && (
            <label className={"picker-group" + (group >= 0 ? " on" : "")} data-tip={t("ui.picker.into_group")}>
              <GroupIcon icon={group >= 0 ? groups.find((g) => g.i === group)?.s.icon : "folder"} size={15} />
              <select aria-label={t("ui.picker.into_group")} value={group} onChange={(e) => setGroup(Number(e.target.value))}>
                <option value={-1}>{t("ui.picker.no_group")}</option>
                {groups.map(({ i, s }) => (
                  <option key={s.id} value={i}>{displayName(s.name, s.name_key) || t("ui.groups.unnamed")}</option>
                ))}
              </select>
            </label>
          )}
        </div>
        <ul className="app-list">
          {typedRow && (
            <li>
              <button
                type="button"
                className="picker-typed"
                disabled={typedNew.length === 0}
                onClick={() => (typedNew.length === 1 ? pickOne(typedNew[0]) : onPickMany(typedNew.map((exe) => ({ exe, name: exe, category: "", path: null }))))}
              >
                <span className="app-ico app-ico-generic" style={{ width: 24, height: 24 }}><NavIcon kind="add-app" /></span>
                <strong>{t("ui.picker.add_typed", { names: quoteJoin(typed.names) })}</strong>
                <span className="muted">{typedNew.length === 0 ? (disable ? t("ui.picker.already_off") : t("ui.picker.added")) : t("ui.picker.add_typed_hint")}</span>
              </button>
            </li>
          )}
          {disable && suggestions.length > 0 && (
            <>
              <li className="app-group">
                <span>{t("ui.picker.suggest_group")}</span>
                <span className="muted">{t("ui.picker.suggest_hint")}</span>
                {installedToDisable.length > 1 && (
                  <button type="button" className="link" onClick={() => onPickMany(installedToDisable)}>
                    {t("ui.picker.disable_all_installed", { count: installedToDisable.length })}
                  </button>
                )}
              </li>
              {suggestions.map((p) => (
                <li key={p.exe}>
                  <button type="button" disabled={isOff(p.exe)} onClick={() => onPick(p.exe, true, p.name_key)}>
                    <AppIcon exe={p.path ?? p.exe} size={24} />
                    <strong>{displayName(p.name, p.name_key)}</strong>
                    <span className="muted">
                      {isOff(p.exe) ? t("ui.picker.already_off") : t("ui.picker.cat_installed", { category: displayName(p.category, p.category_key) })}
                    </span>
                  </button>
                </li>
              ))}
              <li className="app-group">
                <span>{t("ui.picker.running_group")}</span>
              </li>
            </>
          )}
          {showDesktop && (
            <li>
              <button type="button" disabled={desktopDone} onClick={() => onPickDesktop!(disable)}>
                <span className="app-ico app-ico-generic" style={{ width: 24, height: 24 }}><NavIcon kind="desktop" /></span>
                <strong>{t("scope.desktop")}</strong>
                <span className="muted">
                  {desktopDone ? (disable ? t("ui.picker.already_off") : t("ui.picker.added")) : t("ui.picker.desktop_sub")}
                </span>
              </button>
            </li>
          )}
          {apps === null && <li className="muted">{t("ui.picker.loading")}</li>}
          {apps !== null && shown.length === 0 && !typedRow && <li className="muted">{t("ui.picker.no_match")}</li>}
          {shown.map((a) => (
            <li key={a.exe}>
              <button type="button" disabled={disable ? isOff(a.exe) : taken(a.exe)} onClick={() => pickOne(a.exe)}>
                <AppIcon exe={a.exe} size={24} />
                <strong>{appsHaveNames() ? a.title || a.exe : fileName(a.exe)}</strong>
                <span className="muted">
                  {disable && isOff(a.exe) ? t("ui.picker.already_off") : taken(a.exe) ? (memberOf ? t("ui.groups.already_member") : disable ? t("ui.picker.added_switch_off") : t("ui.picker.added")) : a.title}
                </span>
              </button>
            </li>
          ))}
        </ul>
      </div>
      <footer className="modal-foot picker-foot">
        <span className="muted picker-hint">{pickError ?? t("ui.picker.drop_hint")}</span>
        <button type="button" className="btn" disabled={picking} onClick={pickWindow} data-tip={t("ui.picker.pick_tip")}>
          <NavIcon kind="pick" />
          {picking ? t("ui.picker.picking") : t("ui.picker.pick_window")}
        </button>
        <button
          type="button"
          className="btn"
          onClick={async () => {
            const p = await api.pickFile("exe", false, t("ui.picker.title"));
            if (p) pickOne(p);
          }}
        >
          {t("common.browse")}
        </button>
      </footer>
    </Modal>
  );
}

/** 给"打开程序"选程序：正在运行的在前，开始菜单里已安装的在后；也能点选窗口或浏览 exe。
 *  挂到 body 上，按键不冒泡到外层动作选择器（避免 Enter/方向键触发外层列表）。 */
export function LaunchAppPicker({ onPick, onClose }: { onPick: (exe: string) => void; onClose: () => void }) {
  const [running, setRunning] = useState<RunningApp[] | null>(null);
  const [installed, setInstalled] = useState<RunningApp[] | null>(null);
  const [q, setQ] = useState("");
  const [picking, setPicking] = useState(false);
  const [pickError, setPickError] = useState<string | null>(null);
  useEffect(() => {
    api.runningApps().then(setRunning, () => setRunning([]));
    api.installedApps().then(setInstalled, () => setInstalled([]));
  }, []);
  const k = q.trim().toLowerCase();
  const match = (a: RunningApp) => !k || matchText(a.exe, k) || matchText(a.title, k);
  const shownRunning = useMemo(() => (running ?? []).filter(match), [running, k]);
  // 已在上面列出的不重复（只按当前显示的运行项去重，搜索已安装名时仍能找到）
  const shownInstalled = useMemo(() => {
    const seen = new Set(shownRunning.map((a) => a.exe.toLowerCase()));
    return (installed ?? []).filter((a) => !seen.has(a.exe.toLowerCase()) && match(a));
  }, [installed, shownRunning, k]);
  const pick = (exe: string) => { onPick(exe); onClose(); };
  const pickWindow = async () => {
    setPicking(true);
    setPickError(null);
    try {
      const p = await api.pickWindow();
      if (p && !p.desktop) pick(p.exe); // 桌面不是能打开的程序
    } catch (e) {
      setPickError(errText(e));
    } finally {
      setPicking(false);
    }
  };
  const row = (a: RunningApp, name: string, detail: string) => (
    <li key={a.exe}>
      <button type="button" onClick={() => pick(a.exe)} title={a.exe}>
        <AppIcon exe={a.exe} size={24} />
        <strong>{name}</strong>
        <span className="muted">{detail}</span>
      </button>
    </li>
  );
  const loading = running === null || installed === null;
  return createPortal(
    <div onKeyDown={(e) => e.stopPropagation()}>
      <Modal title={t("ui.picker.title")} onClose={onClose}>
        <div className="modal-body">
          <input className="search" type="search" placeholder={t("ui.picker.search_off")} value={q} onChange={(e) => setQ(e.target.value)} />
          <ul className="app-list">
            {shownRunning.length > 0 && <li className="app-group"><span>{t("ui.picker.running_group")}</span></li>}
            {shownRunning.map((a) => row(a, appsHaveNames() ? a.title || a.exe : fileName(a.exe), a.title))}
            {shownInstalled.length > 0 && <li className="app-group"><span>{t("ui.picker.installed_group")}</span></li>}
            {shownInstalled.map((a) => row(a, a.title, fileName(a.exe)))}
            {loading && <li className="muted">{t("ui.picker.loading")}</li>}
            {!loading && shownRunning.length + shownInstalled.length === 0 && <li className="muted">{t("ui.picker.no_match")}</li>}
          </ul>
        </div>
        <footer className="modal-foot picker-foot">
          <span className="muted picker-hint">{pickError ?? ""}</span>
          <button type="button" className="btn" disabled={picking} onClick={pickWindow}>
            <NavIcon kind="pick" />
            {picking ? t("ui.picker.picking") : t("ui.picker.pick_window")}
          </button>
          <button
            type="button"
            className="btn"
            onClick={async () => {
              const p = await api.pickFile("exe", false, t("ui.action.pick_exe"));
              if (p) pick(p);
            }}
          >
            {t("common.browse")}
          </button>
        </footer>
      </Modal>
    </div>,
    document.body,
  );
}

/** 导入与导出页。 */
export function DataPage({
  config,
  configPath,
  hasIncomplete,
  revision,
  onReplace,
  onReplaceDownloaded,
  onChangeSettings,
  notify,
}: {
  config: Config;
  configPath: string;
  /** 有未完成的手势时自动保存被挂起，下载替换无法可靠写盘，需要先完成。 */
  hasIncomplete: boolean;
  /** 配置修订号：随每次编辑/替换变化，用来识别下载等待期间是否被改过。 */
  revision: number;
  onReplace: (c: Config, message: string) => Promise<void>;
  /** 下载结果可能已过期（等待期间改了手势、换了同步账号或配置损坏）：由上层核对现状后决定替换或丢弃。 */
  onReplaceDownloaded: (c: Config, sent: DownloadSent) => Promise<boolean>;
  /** 同步账号设置与上传下载放在同一处，改动走与偏好设置相同的撤销合并。 */
  onChangeSettings: (f: (s: Settings) => Settings, coalesce?: string) => void;
  notify: (msg: string) => void;
}) {
  const [busy, setBusy] = useState(false);
  const [confirmSync, setConfirmSync] = useState(false);
  const sync = config.settings.webdav;
  const syncReady = !!sync?.enabled && sync.url.trim() !== "" && sync.username.trim() !== "" && sync.password !== "" && sync.path.trim() !== "";
  const run = async (f: () => Promise<void>) => {
    setBusy(true);
    try {
      await f();
    } catch (e) {
      notify(errText(e));
    } finally {
      setBusy(false);
    }
  };

  /** 公网 http 地址第一次使用时的确认；`retry` 接着做刚才的操作。 */
  const [confirmHttp, setConfirmHttp] = useState<{ host: string; retry: (w: WebDav) => void } | null>(null);
  const acceptHttp = () => {
    const { host, retry } = confirmHttp!;
    const next = { ...sync!, http_ok: host };
    // 立即生效：下载重试要用记住地址之后的修订号，否则结果会被当成过期
    flushSync(() => {
      onChangeSettings((s) => ({ ...s, webdav: next }));
      setConfirmHttp(null);
    });
    retry(next);
  };
  const latestRevision = useRef(revision);
  latestRevision.current = revision;
  // 发起时记下修订号：等后端判断公网 http 期间改了地址或账号，收到的询问就作废，不弹框、不重试，
  // 用户再点一次即可。确认框弹出后挡住了编辑，不需要在“仍然使用”时再核对；
  // 确认后的重试重新发起、记新的修订号，acceptHttp 写入 http_ok 引起的变化不会把它误判成过期。
  const runSync = (w: WebDav, f: (w: WebDav) => Promise<void>) => {
    const started = latestRevision.current;
    return run(async () => {
      try {
        await f(w);
      } catch (e) {
        const host = httpToConfirm(e);
        if (!host) throw e;
        if (latestRevision.current !== started) return;
        setConfirmHttp({ host, retry: (next) => void runSync(next, f) });
      }
    });
  };

  /** StrokesPlus.net：先分析出导入计划，预览勾选后再写入（#72）。 */
  const [preview, setPreview] = useState<{ plan: SpPlan; filename: string } | null>(null);
  const pickStrokesPlus = () =>
    run(async () => {
      const path = await api.pickFile("json", false, t("ui.data.sp_group"));
      if (path) setPreview({ plan: await api.spAnalyze(path), filename: fileName(path) });
    });
  const applyStrokesPlus = (plan: SpPlan, selected: string[], mode: "merge" | "replace") =>
    run(async () => {
      const ids = new Set(selected);
      const count = selected.length - plan.library.filter((g) => ids.has(g.id)).length;
      const next = await api.spApply(config, plan, selected, mode);
      await onReplace(next, count ? t("ui.sp.imported", { count }) : t("ui.gestures.imported", { count: selected.length }));
      setPreview(null);
    });

  /** Mousetroke 配置文件：先分析，预览勾选后合并（别人分享的配置）。 */
  const [configPreview, setConfigPreview] = useState<{ preview: ConfigImportPreview; filename: string } | null>(null);
  const pickConfigImport = () =>
    run(async () => {
      const p = await api.pickFile("json", false, t("ui.data.pick_import"));
      if (p) setConfigPreview({ preview: await api.configImportAnalyze(p, config), filename: fileName(p) });
    });
  const applyConfigImport = ({ incoming, plan }: ConfigImportPreview, selected: string[], includeSettings: boolean) =>
    run(async () => {
      const next = await api.configImportApply(config, incoming, selected, includeSettings);
      const ids = new Set(selected);
      const count = plan.scopes.reduce((n, s) => n + s.bindings.filter((b) => ids.has(b.id)).length + (s.disable_id && ids.has(s.disable_id) ? 1 : 0), 0);
      await onReplace(next, count > 0 ? t("ui.cimport.imported", { count }) : t("ui.cimport.imported_settings"));
      setConfigPreview(null);
    });
  /** 从备份恢复：整份替换，但同步账号是这台电脑自己的（导出时已清掉），保留本机的。 */
  const [confirmRestore, setConfirmRestore] = useState(false);
  const restoreBackup = () =>
    run(async () => {
      const p = await api.pickFile("json", false, t("ui.data.pick_import"));
      if (!p) return;
      const c = await api.loadConfigFile(p);
      await onReplace({ ...c, settings: { ...c.settings, webdav: config.settings.webdav } }, t("ui.data.config_imported"));
    });

  /** 导入旧格式（gestures.json + 同目录可选的 prefs.json）。 */
  const pickLegacy = (mode: "replace" | "merge") =>
    run(async () => {
      const gestures = await api.pickFile("json", false, t("ui.data.pick_gestures"));
      if (!gestures) return;
      // 同目录的 prefs.json 存在就一并导入（后端会忽略不存在的文件）
      const incoming = await api.importLegacy(gestures, gestures.replace(/gestures\.json$/i, "prefs.json"));
      const n = incoming.scopes.reduce((a, s) => a + s.bindings.length, 0);
      if (mode === "replace") await onReplace(incoming, t("ui.data.imported", { count: n }));
      else await onReplace(mergeConfigs(config, incoming), t("ui.data.merged", { count: n }));
    });

  if (configPreview) {
    return (
      <ConfigImportPage {...configPreview} config={config} busy={busy}
        onApply={(selected, includeSettings) => applyConfigImport(configPreview.preview, selected, includeSettings)}
        onClose={() => setConfigPreview(null)} />
    );
  }

  if (preview) {
    return (
      <SpImportPage {...preview} config={config} busy={busy}
        onApply={(selected, mode) => applyStrokesPlus(preview.plan, selected, mode)}
        onClose={() => setPreview(null)} />
    );
  }

  return (
    <section className="prefs" aria-label={t("ui.data.title")}>
      <h1>{t("ui.data.title")}</h1>

      <div className="pref-group">
        <h2>{t("ui.data.config_group")}</h2>
        <p className="muted path">{configPath}</p>
        <div className="btn-row">
          <button
            type="button"
            className="btn"
            disabled={busy}
            onClick={() =>
              run(async () => {
                const p = await api.pickFile("json", true, t("ui.data.pick_export"));
                if (!p) return;
                await api.exportConfig(p, config);
                notify(t("ui.data.exported", { path: p }));
              })
            }
          >
            {t("ui.data.export")}
          </button>
          <button type="button" className="btn" disabled={busy} onClick={pickConfigImport}>
            {t("ui.data.import_config")}
          </button>
          <button type="button" className="btn" disabled={busy} onClick={() => setConfirmRestore(true)}>
            {t("ui.data.restore_backup")}
          </button>
          <button type="button" className="btn subtle" onClick={() => api.revealConfig()}>
            {t("ui.data.reveal")}
          </button>
        </div>
      </div>

      {has("webdav") && <div className="pref-group">
        <h2>{t("ui.sync.title")}</h2>
        <WebDavSettings
          webdav={sync ?? DEFAULT_WEBDAV}
          onChange={onChangeSettings}
          onConfirmHttp={(host, retry) => setConfirmHttp({ host, retry })}
          actions={
            <>
              <button
                type="button"
                className="btn primary"
                disabled={busy || !syncReady}
                onClick={() => runSync(sync!, async (w) => {
                  await api.webdavUpload(config, w);
                  notify(t("ui.sync.uploaded"));
                })}
              >
                {t("ui.sync.upload")}
              </button>
              <button type="button" className="btn" disabled={busy || !syncReady || hasIncomplete} onClick={() => setConfirmSync(true)}>
                {t("ui.sync.download")}
              </button>
            </>
          }
        />
        {/* 没启用时整组只留开关：上传、下载的说明随设置一起收起 */}
        {sync?.enabled && <>
          <p className="field-help">{t("ui.sync.upload_help")}</p>
          <p className="field-help">{t("ui.sync.download_warn")}</p>
          {hasIncomplete && <p className="field-help">{t("ui.sync.need_finish")}</p>}
          {!syncReady && <p className="field-help">{t("ui.sync.not_configured")}</p>}
        </>}
      </div>}

      {confirmRestore && createPortal(
        <Modal title={t("ui.data.restore_backup")} onClose={() => setConfirmRestore(false)}>
          <p>{t("ui.data.restore_warn")}</p>
          <footer className="modal-foot">
            <button type="button" className="btn" onClick={() => setConfirmRestore(false)}>
              {t("common.cancel")}
            </button>
            <button type="button" className="btn primary" onClick={() => { setConfirmRestore(false); restoreBackup(); }}>
              {t("ui.data.restore_backup")}
            </button>
          </footer>
        </Modal>,
        document.body,
      )}

      {confirmSync && sync && createPortal(
        <Modal title={t("ui.sync.download")} onClose={() => setConfirmSync(false)}>
          <p>{t("ui.sync.download_warn")}</p>
          <footer className="modal-foot">
            <button type="button" className="btn" onClick={() => setConfirmSync(false)}>
              {t("common.cancel")}
            </button>
            <button
              type="button"
              className="btn primary"
              onClick={() => {
                setConfirmSync(false);
                if (hasIncomplete) {
                  notify(t("ui.sync.need_finish"));
                  return;
                }
                void runSync(sync, async (webdav) => {
                  // 记下发起下载那一刻的修订号与账号；结果回来时由上层核对是否仍是最新状态。
                  const sent: DownloadSent = { revision: latestRevision.current, webdav };
                  const c = await api.webdavDownload(sent.webdav);
                  await onReplaceDownloaded(c, sent);
                });
              }}
            >
              {t("ui.sync.download")}
            </button>
          </footer>
        </Modal>,
        document.body,
      )}

      {confirmHttp && createPortal(
        <Modal title={t("ui.sync.http.title")} className="http-confirm" onClose={() => setConfirmHttp(null)}>
          <div className="modal-body">
            <p>{t("ui.sync.http.ask", { host: confirmHttp.host })}</p>
            <ul>
              <li>{t("ui.sync.http.risk_password")}</li>
              <li>{t("ui.sync.http.risk_config")}</li>
            </ul>
            <p>{t("ui.sync.http.advice")}</p>
          </div>
          <footer className="modal-foot btn-row">
            <button type="button" className="btn primary" data-focus onClick={() => setConfirmHttp(null)}>
              {t("common.cancel")}
            </button>
            <button type="button" className="btn" onClick={acceptHttp}>
              {t("ui.sync.http.continue")}
            </button>
          </footer>
        </Modal>,
        document.body,
      )}

      {/* StrokesPlus.net 只有 Windows 版，程序规则按 exe 名，其他平台上对不上（#176 审查） */}
      {has("strokesplus") && <div className="pref-group">
        <h2>{t("ui.data.sp_group")}</h2>
        <p>{t("ui.data.sp_help")}</p>
        <div className="btn-row">
          <button type="button" className="btn" disabled={busy} onClick={pickStrokesPlus}>
            {t("ui.data.sp_pick")}
          </button>
        </div>
      </div>}

      <div className="pref-group">
        <h2>{t("ui.data.legacy_group")}</h2>
        <p>{t("ui.data.legacy_help")}</p>
        <div className="btn-row">
          <button type="button" className="btn primary" disabled={busy} onClick={() => pickLegacy("replace")}>
            {t("ui.data.import_replace")}
          </button>
          <button type="button" className="btn" disabled={busy} onClick={() => pickLegacy("merge")}>
            {t("ui.data.import_merge")}
          </button>
        </div>
        <p className="field-help">{t("ui.data.undo_help")}</p>
      </div>
    </section>
  );
}

/**
 * 合并：同名作用域（按 kind + exe，分组按成员）追加绑定，其余作用域整体加入；设置保持当前。
 * 一个程序只能在一个分组里：新加入的分组带来的成员从原来的分组移出。
 * 两份配置的手势库各自编号，先合并手势库并改写导入绑定的引用，避免指向当前库里的另一个手势。
 */
export function mergeConfigs(base: Config, incoming: Config): Config {
  const exeKey = (exe: string) => fileName(exe).toLowerCase();
  const membersOf = (s: Config["scopes"][0]) => (s.members ?? []).map((m) => exeKey(m.exe)).sort();
  const keyOf = (s: Config["scopes"][0]) => `${s.kind}|${exeKey(s.app?.exe ?? "")}|${s.special ?? ""}|${membersOf(s).join("|")}`;
  const { gestures, remap } = mergeLibraries(base, incoming);
  const relinked = incoming.scopes.map((s) => ({ ...s, bindings: s.bindings.map((b) => (b.gesture ? { ...b, gesture: remap.get(b.gesture) } : b)) }));
  const scopes = base.scopes.map((s) => ({ ...s, bindings: [...s.bindings] }));
  for (const s of relinked) {
    const hit = scopes.find((x) => keyOf(x) === keyOf(s));
    if (hit) hit.bindings.push(...s.bindings);
    else {
      const moved = new Set(membersOf(s));
      if (moved.size) for (const g of scopes) if (g.members) g.members = g.members.filter((m) => !moved.has(exeKey(m.exe)));
      // 导入过的分组改了成员后再导入：id 已被占用，换一个
      let id = s.id;
      for (let n = 2; scopes.some((x) => x.id === id); n++) id = `${s.id}-${n}`;
      scopes.push({ ...s, id });
    }
  }
  return { ...base, gestures, scopes };
}

/** 底部提示条（可带"撤销"）。 */
/** 提示条上撤销之外的另一个操作（如「去设置」）。 */
export interface ToastExtra {
  label: string;
  run: () => void;
}

/**
 * 底部提示条。带操作（撤销）的 15 秒、普通提示 4 秒后自动关闭；右侧关闭按钮外圈是倒计时圆环。
 * 倒计时就是圆环的 CSS 动画本身（animationend 即关闭），鼠标悬停时动画与计时一起暂停。
 */
export function Toast({ text, action, onAction, extra, onDone }: { text: string; action?: string; onAction?: () => void; extra?: ToastExtra; onDone: () => void }) {
  const [leaving, setLeaving] = useState(false);
  // 父组件每次渲染都会给新的 onDone：放进 ref，不让它重置倒计时（曾因此永远不消失）
  const done = useRef(onDone);
  done.current = onDone;
  const close = () => setLeaving(true);
  const seconds = action ? 15 : 4;
  return (
    <div
      className={`toast ${leaving ? "leaving" : ""}`}
      role="status"
      style={{ "--toast-life": `${seconds}s` } as React.CSSProperties}
      onAnimationEnd={(e) => e.animationName === "toast-out" && done.current()}
    >
      <span className="toast-text">{text}</span>
      {extra && (
        <button
          type="button"
          className="toast-action subtle"
          onClick={() => {
            extra.run();
            close();
          }}
        >
          {extra.label}
        </button>
      )}
      {action && (
        <button
          type="button"
          className="toast-action"
          onClick={() => {
            onAction?.();
            close();
          }}
        >
          {action}
        </button>
      )}
      <button type="button" className="toast-close" aria-label={t("ui.toast.close_aria", { seconds })} onClick={close}>
        <svg viewBox="0 0 28 28" width="28" height="28" aria-hidden>
          <circle className="toast-ring-track" cx="14" cy="14" r="12" />
          <circle className="toast-ring" cx="14" cy="14" r="12" pathLength="100" onAnimationEnd={close} />
          <path className="toast-x" d="M10.5 10.5l7 7M17.5 10.5l-7 7" />
        </svg>
      </button>
    </div>
  );
}
