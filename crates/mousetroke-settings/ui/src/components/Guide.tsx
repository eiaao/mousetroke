import { currentPlatform, has, isMac } from "../platform";
import { useEffect, useRef, useState } from "react";
import type { PermissionName, PermissionPage, PermissionStatus, PresetApp } from "../types";
import { api, errText } from "../api";
import { T, displayName, t, type MsgKey } from "../i18n";
import { AppIcon } from "./Icons";
import { Caps } from "./KeysInput";

const SEEN_KEY = "mousetroke.guide.seen";
/** 点“授权…”后多久仍未生效才突出显示处理办法：留够找到开关、输完密码的时间。 */
const STUCK_MS = 45_000;

/** 是否还没看过使用引导（本机浏览器存储；读不到时当作看过，不打扰）。 */
export function guideUnseen(): boolean {
  try {
    return localStorage.getItem(SEEN_KEY) !== "1";
  } catch {
    return false;
  }
}

function markSeen() {
  try {
    localStorage.setItem(SEEN_KEY, "1");
  } catch {
    /* 存不了就下次再显示 */
  }
}

/** 最近一次点“授权…”的进展；没有请求或已有结果时为 null。每次请求是一个新对象，迟到的回执据此认出自己已经过期。 */
type GrantRequest = { permission: PermissionName; phase: "sending" | "waiting" | "stuck" } | { permission: PermissionName; phase: "failed"; error: string };

/**
 * 使用引导：四步，每步一个循环播放的小动画。
 * 第三步列出本机找到的"建议禁用"程序（默认勾选），完成时一并禁用。
 */
export function Guide({ pauseHotkey, setup = false, permissionPage = "accessibility", appName = "Mousetroke", initialPermissions, onDisableApps, onClose }: { pauseHotkey: string; setup?: boolean; permissionPage?: PermissionPage; appName?: string; initialPermissions?: PermissionStatus; onDisableApps: (apps: PresetApp[]) => void; onClose: () => void }) {
  const [step, setStep] = useState(0);
  const [dir, setDir] = useState<1 | -1>(1);
  const [presets, setPresets] = useState<PresetApp[] | null>(null);
  const [chosen, setChosen] = useState<Set<string>>(new Set());
  const [permissions, setPermissions] = useState(initialPermissions);
  const [permissionStep, setPermissionStep] = useState(() => isMac() && (setup || !!initialPermissions && !permissionsReady(initialPermissions)));
  const [restartError, setRestartError] = useState<string | null>(null);
  const [pollError, setPollError] = useState<string | null>(null);
  const autoRestarted = useRef(false);
  const mounted = useRef(true);
  const [restartAttempted, setRestartAttempted] = useState(false);
  const [request, setRequest] = useState<GrantRequest | null>(null);
  const dialog = useRef<HTMLDivElement>(null);
  const nextButton = useRef<HTMLButtonElement>(null);
  const [restartOffered, setRestartOffered] = useState(false);
  const [restarting, setRestarting] = useState(false);
  const [showInputMonitoring, setShowInputMonitoring] = useState(false);
  const granted = permissions?.accessibility === true;
  const ready = !!permissions && permissionsReady(permissions) && !restarting;
  const needsInputMonitoring = granted && !ready && (permissions?.input_monitoring === false || permissions?.engine_ready === false);
  const canRestart = granted && permissions?.input_monitoring === true;
  // 查不到最新状态时不提示“没有变化”，上一次的结果可能已经过时。
  const stuck = request?.phase === "stuck" && !pollError;
  const waiting = request?.phase === "waiting" || request?.phase === "stuck";
  const permissionError = (request?.phase === "failed" ? request.error : null) ?? restartError ?? pollError;

  /** 收下最新的权限结果；已授权就结束对应的请求，清掉它留下的等待和错误。 */
  const accept = (status: PermissionStatus) => {
    setPermissions(status);
    setPollError(null);
    if (permissionsReady(status)) { setRequest(null); setRestartError(null); }
    else if (status.accessibility) setRequest((r) => (r?.permission === "accessibility" ? null : r));
  };

  useEffect(() => {
    mounted.current = true;
    return () => { mounted.current = false; };
  }, []);

  useEffect(() => {
    if (!isMac()) return;
    let disposed = false;
    api.getPermissions().then((status) => {
      if (disposed) return;
      accept(status);
      if (!permissionsReady(status)) { setPermissionStep(true); setStep(0); }
    }, (error) => { if (!disposed) setPollError(errText(error)); });
    return () => { disposed = true; };
  }, []);

  useEffect(() => {
    if (!permissionStep) return;
    let disposed = false;
    let timer: ReturnType<typeof setTimeout>;
    // 前一次查询结束后再计时，避免原生调用较慢时并发堆积；关闭引导即停止。
    const poll = async () => {
      try {
        const status = await api.getPermissions();
        if (!disposed) accept(status);
      } catch (error) {
        if (!disposed) setPollError(errText(error));
      }
      if (!disposed) timer = setTimeout(poll, 1000);
    };
    void poll();
    return () => { disposed = true; clearTimeout(timer); };
  }, [permissionStep]);

  useEffect(() => {
    if (request?.phase !== "waiting") return;
    const timer = setTimeout(() => setRequest({ ...request, phase: "stuck" }), STUCK_MS);
    return () => clearTimeout(timer);
  }, [request]);

  useEffect(() => {
    if (!permissionStep || step !== 0) return;
    // 回车应触发当前该做的事：没授权时是“授权…”，授权后那个按钮会禁用，焦点交给“下一步”。
    (granted ? nextButton.current : dialog.current?.querySelector<HTMLElement>(".permission-row button"))?.focus();
  }, [permissionStep, granted]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    setShowInputMonitoring(false);
    if (!permissionStep || !needsInputMonitoring) return;
    // 先等引擎正常安装；旧系统仍缺监听或 tap 持续失败时才追加输入监控。
    const timer = setTimeout(() => setShowInputMonitoring(true), 4000);
    return () => clearTimeout(timer);
  }, [permissionStep, needsInputMonitoring]);

  useEffect(() => {
    if (!permissionStep || !canRestart || permissions?.engine_ready !== false || autoRestarted.current) return;
    // 先留一轮正常安装机会；负预检缓存仍未解除时，每次打开引导只自动重启一次。
    const timer = setTimeout(async () => {
      autoRestarted.current = true;
      setRestartAttempted(true);
      setRestarting(true);
      try { await api.restartEngine(); }
      catch (error) { if (mounted.current) setRestartError(errText(error)); }
      finally { if (mounted.current) setRestarting(false); }
    }, 2300);
    return () => clearTimeout(timer);
  }, [permissionStep, canRestart, permissions?.engine_ready]);

  useEffect(() => {
    setRestartOffered(false);
    if (!permissionStep || !restartAttempted || restarting || permissions?.engine_ready === true) return;
    // 自动重启后仍未装好 tap 才提供手动兜底；重启空档的空快照也不能当作成功。
    const timer = setTimeout(() => setRestartOffered(true), 6000);
    return () => clearTimeout(timer);
  }, [permissionStep, restartAttempted, restarting, permissions?.engine_ready]);

  useEffect(() => {
    if (!permissionStep || step !== 0 || !ready) return;
    // 留出读到“准备就绪”的时间，再自动进入原有使用引导。
    const timer = setTimeout(() => { setDir(1); setStep(1); }, 1800);
    return () => clearTimeout(timer);
  }, [permissionStep, step, ready]);

  const grant = async (permission: PermissionName) => {
    if (request?.phase === "sending") return;
    const sent: GrantRequest = { permission, phase: "sending" };
    const settle = (next: GrantRequest | null) => setRequest((r) => (r === sent ? next : r));
    setRequest(sent);
    setRestartError(null);
    try {
      await api.requestPermission(permission);
      settle(permission === "accessibility" ? { permission, phase: "waiting" } : null);
    }
    catch (error) { settle({ permission, phase: "failed", error: errText(error) }); }
  };
  const restart = async () => {
    setRestarting(true);
    try { await api.restartEngine(); setRestartOffered(false); }
    catch (error) { setRestartError(errText(error)); }
    finally { setRestarting(false); }
  };

  useEffect(() => {
    api.presetApps().then(
      (list) => {
        const installed = list.filter((p) => p.path);
        setPresets(installed);
        setChosen(new Set(installed.map((p) => p.exe)));
      },
      () => setPresets([]),
    );
  }, []);

  const finish = () => {
    markSeen();
    if (chosen.size) onDisableApps((presets ?? []).filter((p) => chosen.has(p.exe)));
    onClose();
  };
  const skip = () => {
    markSeen();
    onClose();
  };
  const go = (to: number) => {
    setDir(to > step ? 1 : -1);
    setStep(to);
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") (e.stopPropagation(), skip());
      else if (e.key === "ArrowRight" && step < STEPS - 1) go(step + 1);
      else if (e.key === "ArrowLeft" && step > 0) go(step - 1);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  });

  const pages = [
    {
      art: <GestureArt />,
      title: t("ui.guide.p1_title"),
      body: <T k="ui.guide.p1_body" />,
    },
    ...(has("edges") ? [{
      art: <EdgeArt />,
      title: t("ui.guide.p2_title"),
      body: <T k="ui.guide.p2_body" />,
    }] : []),
    {
      art: <AppsArt presets={presets} />,
      title: t("ui.guide.p3_title"),
      body:
        presets && presets.length > 0 ? (
          <>
            <p>{t("ui.guide.p3_body_installed")}</p>
            <div className="guide-apps">
              {presets.map((p) => (
                <label key={p.exe} className="guide-app">
                  <input
                    type="checkbox"
                    checked={chosen.has(p.exe)}
                    onChange={(e) =>
                      setChosen((s) => {
                        const n = new Set(s);
                        e.target.checked ? n.add(p.exe) : n.delete(p.exe);
                        return n;
                      })
                    }
                  />
                  <AppIcon exe={p.path ?? p.exe} size={20} />
                  {displayName(p.name, p.name_key)}
                </label>
              ))}
            </div>
          </>
        ) : (
          <p>{t("ui.guide.p3_body_none")}</p>
        ),
    },
    {
      art: <TrayArt />,
      title: t("ui.guide.p4_title"),
      body: (
        <>
          <p>{t("ui.guide.p4_body")}</p>
          {has("pause_hotkey") && <div className="guide-keys">
            <Caps keys={pauseHotkey} />
          </div>}
          <p className="muted">{t("ui.guide.p4_note")}</p>
          {isMac() && <p className="guide-try">{t("mac.setup.try")}</p>}
        </>
      ),
    },
  ];
  if (permissionStep) pages.unshift({
    art: ready ? <div className="permission-symbol" aria-hidden>✓</div> : <PermissionArt page={permissionPage} on={granted} appName={appName} />,
    title: t("mac.setup.permissions"),
    body: <>
      <PermissionRows page={permissionPage} appName={appName} waiting={waiting} status={permissions} showInputMonitoring={showInputMonitoring && needsInputMonitoring} onGrant={(permission) => void grant(permission)} />
      {permissionError && <p className="error" role="alert">{permissionError}</p>}
      {!granted && <>
        {waiting && <PermissionHelp page={permissionPage} appName={appName} stuck={stuck} />}
        <PermissionSteps page={permissionPage} appName={appName} waiting={waiting} />
      </>}
      {!waiting && <p className="muted permission-later">{t("mac.setup.later")}</p>}
    </>,
  });
  const STEPS = pages.length;
  const page = pages[step];
  const last = step === STEPS - 1;

  return (
    <div className="modal-backdrop guide-backdrop">
      <div ref={dialog} className={`guide${permissionStep && step === 0 ? ` guide-permissions${stuck ? " stuck" : ""}` : ""}`} role="dialog" aria-modal aria-label={t("ui.guide.aria")}>
        <div className="guide-art" key={`art-${step}`}>
          {page.art}
        </div>
        <div className={`guide-text ${dir > 0 ? "fwd" : "back"}`} key={`text-${step}`}>
          <div className="guide-step">{t("ui.guide.step", { step: step + 1, total: STEPS })}</div>
          <h2>{page.title}</h2>
          {permissionStep && granted && <p className={ready ? "permission-ready" : "permission-starting"} role="status">{ready ? "✓ " : ""}{t(ready ? "mac.setup.ready" : "mac.setup.starting")}</p>}
          {restartOffered && <div className="permission-restart"><p>{t("mac.setup.restart_hint")}</p><button type="button" className="btn" disabled={restarting} onClick={() => void restart()}>{t("mac.setup.restart")}</button></div>}
          {permissionError && step !== 0 && <p className="error" role="alert">{permissionError}</p>}
          {page.body}
        </div>
        <footer className="guide-foot">
          <div className="guide-dots" role="tablist" aria-label={t("ui.guide.steps_aria")}>
            {pages.map((p, i) => (
              <button key={i} type="button" role="tab" aria-selected={i === step} aria-label={p.title} className={i === step ? "on" : ""} onClick={() => go(i)} />
            ))}
          </div>
          <button type="button" className="btn subtle" onClick={step === 0 ? skip : () => go(step - 1)}>
            {step === 0 ? t("ui.guide.skip") : t("ui.guide.prev")}
          </button>
          <button ref={nextButton} type="button" className={permissionStep && step === 0 && !granted ? "btn" : "btn primary"} onClick={last ? finish : () => go(step + 1)} autoFocus={!permissionStep}>
            {last ? (chosen.size ? t("ui.guide.finish_disable", { count: chosen.size }) : t("ui.guide.finish")) : t("ui.guide.next")}
          </button>
        </footer>
      </div>
    </div>
  );
}

export function permissionsReady(status: PermissionStatus): boolean {
  return status.engine_ready === true;
}

/** 默认只请求辅助功能；持续缺少监听时追加兜底授权，可访问名称包含对应权限。 */
export function PermissionRows({ page = "accessibility", appName = "Mousetroke", waiting = false, status, showInputMonitoring = false, onGrant }: { page?: PermissionPage; appName?: string; waiting?: boolean; status?: PermissionStatus; showInputMonitoring?: boolean; onGrant: (permission: PermissionName) => void }) {
  const rows: PermissionName[] = ["accessibility"];
  if (showInputMonitoring) rows.push("input_monitoring");
  return <div className="permission-rows">
    {rows.map((permission) => {
      // tap 安装失败时即使预检为 true，兜底按钮仍须允许用户打开系统面板。
      const granted = permission === "accessibility" && (status?.accessibility ?? false);
      const checking = !status || permission === "input_monitoring" && status.input_monitoring;
      const name = t(permission === "accessibility" ? PAGE_TEXT[page].name : "mac.setup.input_monitoring");
      const awaiting = permission === "accessibility" && waiting && !granted;
      return <div className="permission-row" key={permission}>
        <div>
          <strong>{name}</strong>
          <p>{t(permission === "accessibility" ? "mac.setup.accessibility_why" : "mac.setup.input_monitoring_why")}</p>
          <span className={granted ? "permission-granted" : awaiting ? "permission-waiting" : "muted"} role="status">{granted ? `✓ ${t("mac.setup.granted")}` : t(awaiting ? PAGE_TEXT[page].waiting : checking ? "mac.setup.checking" : "mac.setup.pending", { app: appName })}</span>
        </div>
        <button type="button" className={granted || awaiting ? "btn" : "btn primary"} disabled={granted} aria-label={t("mac.setup.grant_named", { permission: name })} onClick={() => onGrant(permission)}>{t("mac.setup.grant")}</button>
      </div>;
    })}
  </div>;
}

/** 各系统版本的授权页名称和步骤。 */
const SWITCH_TEXT = { waiting: "mac.setup.waiting", stillOff: "mac.setup.stuck_off", stillOn: "mac.setup.stuck_on" } as const;
const PAGE_TEXT: Record<PermissionPage, { name: MsgKey; find: MsgKey; turnOn: MsgKey; waiting: MsgKey; stillOff: MsgKey; stillOn: MsgKey }> = {
  checkbox: { name: "mac.setup.accessibility", find: "mac.setup.step_find_checkbox", turnOn: "mac.setup.step_turn_on_checkbox", waiting: "mac.setup.waiting_checkbox", stillOff: "mac.setup.stuck_off_checkbox", stillOn: "mac.setup.stuck_on_checkbox" },
  accessibility: { name: "mac.setup.accessibility", find: "mac.setup.step_find", turnOn: "mac.setup.step_turn_on", ...SWITCH_TEXT },
  device_control: { name: "mac.setup.device_control", find: "mac.setup.step_find_device_control", turnOn: "mac.setup.step_turn_on", ...SWITCH_TEXT },
  add_app: { name: "mac.setup.control_mac", find: "mac.setup.step_find_add_app", turnOn: "mac.setup.step_turn_on_add_app", ...SWITCH_TEXT },
};

export function PermissionSteps({ page, appName = "Mousetroke", waiting }: { page: PermissionPage; appName?: string; waiting: boolean }) {
  const steps: MsgKey[] = ["mac.setup.step_open", PAGE_TEXT[page].find, PAGE_TEXT[page].turnOn, "mac.setup.step_back"];
  const current = waiting ? 1 : 0;
  return <ol className="permission-steps">
    {steps.map((key, i) => <li key={key} className={i < current ? "done" : ""} aria-current={i === current ? "step" : undefined}>
      <span className="permission-step-mark" aria-hidden>{i < current ? "✓" : i + 1}</span>
      <span>{t(key, { app: appName })}</span>
    </li>)}
  </ol>;
}

/**
 * 迟迟没有生效时的处理办法，等得久了才展开并突出。界面不知道开关是什么状态，由用户按看到的情况选；
 * 删除重加只用于开关已打开仍不生效（系统可能留着旧签名的记录）。
 */
export function PermissionHelp({ page, appName = "Mousetroke", stuck }: { page: PermissionPage; appName?: string; stuck: boolean }) {
  const params = { app: appName };
  return <details className={`permission-help${stuck ? " stuck" : ""}`} open={stuck}>
    <summary>{t("mac.setup.stuck_title")}</summary>
    <ul>
      <li><T k={PAGE_TEXT[page].stillOff} params={params} /></li>
      <li><T k="mac.setup.stuck_missing" params={params} /></li>
      <li><T k={PAGE_TEXT[page].stillOn} params={params} /></li>
    </ul>
  </details>;
}

// ---------------------------------------------------------------- 插图（纯 SVG + CSS 动画，循环播放）

function GestureArt() {
  return (
    <svg viewBox="0 0 320 180" className="art art-gesture" aria-hidden>
      <rect className="art-window" x="20" y="14" width="280" height="152" rx="10" />
      <rect className="art-bar" x="20" y="14" width="280" height="22" rx="10" />
      <circle className="art-dot" cx="36" cy="25" r="3" />
      <circle className="art-dot" cx="46" cy="25" r="3" />
      <circle className="art-dot" cx="56" cy="25" r="3" />
      <polyline className="art-trail" points="128,56 128,110 196,110" pathLength="100" />
      <circle className="art-start" cx="128" cy="56" r="4.5" />
      <g className="art-label">
        <rect x="110" y="132" width="100" height="24" rx="8" />
        <text x="160" y="148" textAnchor="middle">
          {t("ui.guide.art_close")}
        </text>
      </g>
    </svg>
  );
}

function EdgeArt() {
  const linux = currentPlatform() === "linux";
  return (
    <svg viewBox="0 0 320 180" className="art art-edge" aria-hidden>
      <rect className="art-window" x="20" y="14" width="280" height="152" rx="10" />
      <g transform={linux ? "translate(320 0) scale(-1 1)" : undefined}>
        <path className="art-corner" d="M20 136 v20 a10 10 0 0 0 10 10 h20" />
        <path className="art-cursor" d="M0 0 L0 15 L4 11 L7 18 L10 17 L7 10 L12 10 Z" />
      </g>
      <g className="art-label">
        <rect x={linux ? 60 : 110} y="70" width={linux ? 200 : 100} height="24" rx="8" />
        <text x="160" y="86" textAnchor="middle">
          {t(linux ? "builtin.gesture.show_desktop" : "ui.guide.art_start_menu")}
        </text>
      </g>
    </svg>
  );
}

function AppsArt({ presets }: { presets: PresetApp[] | null }) {
  const shown = (presets ?? []).slice(0, 3);
  return (
    <div className="art art-apps" aria-hidden>
      {(shown.length ? shown : [null, null, null]).map((p, i) => (
        <div key={i} className="art-app" style={{ "--i": i } as React.CSSProperties}>
          {p ? <AppIcon exe={p.path ?? p.exe} size={28} /> : <span className="art-app-blank" />}
          <span className="art-switch" />
        </div>
      ))}
    </div>
  );
}

/** 模拟系统设置的授权列表；`on` 时停在已打开的样子。步骤文字另有说明，读屏跳过整张图。 */
export function PermissionArt({ page, on, appName = "Mousetroke" }: { page: PermissionPage; on: boolean; appName?: string }) {
  const pointer = !on && <svg className="art-pointer" width="16" height="22" viewBox="-1 -1 14 21"><path d="M0 0 L0 15 L4 11 L7 18 L10 17 L7 10 L12 10 Z" /></svg>;
  const checkbox = page === "checkbox";
  const add = page === "add_app";
  return (
    <div className={`art art-permission${on ? " on" : ""}${add ? " add" : ""}`} aria-hidden>
      <span className="art-badge">{t("mac.setup.art_label")}</span>
      <div className="art-row">
        {checkbox && <span className="art-check" />}
        <span className="art-app-blank" /><span className="art-line" />
        {!checkbox && <span className="art-switch still" />}
      </div>
      <div className="art-row art-self">
        {checkbox && <span className="art-check art-target">{pointer}</span>}
        <svg width="22" height="22" viewBox="0 0 32 32">
          <rect width="32" height="32" rx="8" fill="var(--trail)" />
          <polyline points="7,11 13.5,21 19,13 25,21" fill="none" stroke="#fff" strokeWidth="3.2" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
        <strong>{appName}</strong>
        {!checkbox && <span className="art-target"><span className="art-switch" />{!add && pointer}</span>}
      </div>
      <div className="art-row art-buttons"><span className={add ? "art-target" : ""}>+{add && pointer}</span><span>−</span></div>
    </div>
  );
}

function TrayArt() {
  return (
    <svg viewBox="0 0 320 180" className={`art art-tray ${isMac() ? "art-menubar" : ""}`} aria-hidden>
      <rect className="art-taskbar" x="20" y="138" width="280" height="28" rx="6" />
      <rect className="art-tray-icon" x="246" y="145" width="14" height="14" rx="3.5" />
      <g className="art-menu">
        <rect x="186" y="62" width="104" height="70" rx="8" />
        <text x="200" y="84">{t("tray.menu.settings")}</text>
        <text x="200" y="104">{t("tray.menu.pause")}</text>
        <text x="200" y="124">{t("tray.menu.quit")}</text>
      </g>
    </svg>
  );
}
