import * as React from "react";
import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import { comboToKeyseq, keyseqToCaps, type KeyLike } from "../gesture";
import { t } from "../i18n";
import { isMac } from "../platform";

export function Caps({ keys, compact }: { keys: string; compact?: boolean }) {
  const groups = keyseqToCaps(keys);
  if (!groups.length) return null;
  return (
    <span className="caps">
      {groups.map((g, i) => (
        <span key={i} className="cap-group">
          {g.map((k, j) => (
            <kbd key={j} title={compact && isMac() ? k : undefined}>{compact && isMac() ? /^([⌘⌥⌃⇧]) /.exec(k)?.[1] ?? k : k}</kbd>
          ))}
        </span>
      ))}
    </span>
  );
}

/**
 * 按键序列输入。两种方式：
 * - 点「录制」后直接按组合键，点「完成」或点别处结束；再按一组就替换，保留最后一组
 * - 直接编辑语法文本（要发送多组按键时用）（^Ctrl %Alt +Shift #Win，{F5} {SLEEP 100} 等），实时校验
 */
export function KeysInput({ value, onChange, single }: { value: string; onChange: (v: string) => void; single?: boolean }) {
  const [recording, setRecording] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const btn = useRef<HTMLButtonElement>(null);
  /** 本次录制是否已记下至少一组（决定追加还是覆盖原值）。 */
  const recordingStarted = useRef(false);

  useEffect(() => {
    if (!value) {
      setError(null);
      return;
    }
    const t = setTimeout(() => api.validateKeys(value).then(setError), 200);
    return () => clearTimeout(t);
  }, [value]);

  const record = (e: KeyLike) => {
    const k = comboToKeyseq(e);
    if (!k) return;
    // 三处录制一致：点「完成」（或点别处）才结束，再按一组就替换。要发一串按键直接编辑文本。
    onChange(k);
    recordingStarted.current = true;
  };
  const recordRef = useRef(record);
  recordRef.current = record;
  /** 后端拦下了按键时，浏览器收不到按键，不能再按浏览器按键记一遍。 */
  const captured = useRef(false);

  // 录制期间由引擎临时拦下按键，系统和其他程序占用的组合键（Win+Tab、Cmd+Tab 等）也录得到（#202）。
  useEffect(() => {
    if (!recording) return;
    let alive = true;
    void (async () => {
      const ok = await api.keysCapture(true).catch(() => false);
      if (!alive) {
        if (ok) void api.keysCapture(false);
        return;
      }
      captured.current = ok;
      while (ok && alive) {
        let k: KeyLike | null;
        try {
          k = await api.keysCaptureNext();
        } catch {
          // 引擎退出或断开：不再向引擎要键，改用浏览器按键接着录
          if (alive) captured.current = false;
          return;
        }
        if (k && alive) recordRef.current(k);
      }
    })();
    // 切到别的程序就结束录制。Mac 的 WebView 切走时按钮不失焦，只有窗口失焦
    const stop = () => setRecording(false);
    window.addEventListener("blur", stop);
    return () => {
      alive = false;
      captured.current = false;
      window.removeEventListener("blur", stop);
      void api.keysCapture(false).catch(() => {});
    };
  }, [recording]);

  const onKey = (e: React.KeyboardEvent) => {
    if (!recording) return;
    e.preventDefault();
    e.stopPropagation();
    if (!captured.current) record(e);
  };
  const toggle = () => {
    recordingStarted.current = false;
    setRecording((r) => !r);
    btn.current?.focus(); // 按键事件发到按钮上
  };

  return (
    <div className="keys-input">
      <div className={`keys-row ${error ? "invalid" : ""}`}>
        {recording ? (
          <div className="keys-recording" aria-live="polite">
            {value && recordingStarted.current ? <Caps keys={value} /> : <span className="muted">{t("ui.keys.recording_hint")}</span>}
          </div>
        ) : (
          <input
            className="mono-input"
            value={value}
            spellCheck={false}
            placeholder={single ? t("ui.keys.ph_single") : t("ui.keys.ph")}
            onChange={(e) => onChange(e.target.value)}
            aria-invalid={!!error}
          />
        )}
        <button
          ref={btn}
          type="button"
          className={`btn small ${recording ? "rec" : ""}`}
          // Mac 的 WebKit 按下鼠标时会把焦点从按钮移走，先失焦停录、松开再点击又开始；不让按下改焦点
          onMouseDown={(e) => e.preventDefault()}
          onClick={toggle}
          onKeyDown={onKey}
          onKeyUp={(e) => recording && e.preventDefault()}
          onBlur={() => setRecording(false)}
        >
          {recording ? t("ui.keys.done") : t("ui.keys.record")}
        </button>
      </div>
      {!recording && value && !error && (
        <div className="keys-preview">
          <Caps keys={value} />
        </div>
      )}
      {error && <div className="field-error">{error}</div>}
    </div>
  );
}
