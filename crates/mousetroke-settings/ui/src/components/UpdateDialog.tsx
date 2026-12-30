import { useEffect, useRef } from "react";
import type { UpdateProgress } from "../types";
import { errText, type Msg } from "../api";
import { currentLang, t, type MsgKey } from "../i18n";
import { isMac } from "../platform";

const LABEL: Record<UpdateProgress["phase"], MsgKey> = {
  connecting: "ui.update.connecting",
  downloading: "ui.update.downloading",
  verifying: "ui.update.verifying",
  installing: "ui.update.replacing",
  restarting: "ui.update.restarting",
};

const FAILED: Record<UpdateProgress["phase"], MsgKey> = {
  connecting: "ui.update.failed_connect",
  downloading: "ui.update.failed_download",
  verifying: "ui.update.failed_verify",
  installing: "ui.update.failed_install",
  restarting: "ui.update.failed_restart",
};

const megabytes = (bytes: number) => (bytes / 1e6).toLocaleString(currentLang(), { minimumFractionDigits: 1, maximumFractionDigits: 1 });

/** 应用内更新的进度：盖住设置窗口，避免更新结束时改到一半被关掉。`error` 有值时停在失败的那一步。 */
export function UpdateDialog({ version, progress, error, canCancel, cancelling, onCancel, onRetry, onDownload, onClose }: {
  version: string;
  progress: UpdateProgress;
  error: unknown;
  canCancel: boolean;
  /** 已请求取消、后端还没停下：Windows 卡在连接或读取时要等它超时。 */
  cancelling: boolean;
  onCancel: () => void;
  onRetry: () => void;
  onDownload: () => void;
  onClose: () => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  // 焦点从“立即更新”移进来，按键不再落到被盖住的页面上
  useEffect(() => box.current?.focus(), [error]);
  const { phase } = progress;
  const downloading = phase === "downloading" ? progress : null;
  const percent = phase === "restarting" ? 100 : downloading?.total ? (downloading.received / downloading.total) * 100 : null;
  // 连接阶段也会验证当前应用的签名：不是网络错误时不说“连接失败”
  const failedKey = phase === "connecting" && (error as Msg)?.key !== "update.error.network" ? "ui.update.failed" : FAILED[phase];
  const title = error ? t(failedKey) : t("ui.update.title", { version });
  return (
    <div className="modal-backdrop">
      <div ref={box} tabIndex={-1} className="modal update-dialog" role="dialog" aria-modal aria-label={title} onKeyDown={(e) => {
        if (e.key === "Escape" && error) { e.stopPropagation(); onClose(); }
      }}>
        <header className="modal-head"><h2>{title}</h2></header>
        {error ? <>
          <div className="modal-body">
            <p className="update-error" role="alert">{errText(error)}</p>
            {/* 重启失败发生在替换之后，恢复旧应用本身也可能失败，不作保证 */}
            {phase !== "restarting" && <p className="update-help">{t("ui.update.unchanged")}</p>}
          </div>
          <footer className="modal-foot">
            <button type="button" className="btn" onClick={onClose}>{t("common.close")}</button>
            <button type="button" className="btn" onClick={onDownload}>{t(isMac() ? "mac.ui.update.download" : "ui.update.download")}</button>
            <button type="button" className="btn primary" onClick={onRetry}>{t("ui.update.retry")}</button>
          </footer>
        </> : <>
          <div className="modal-body">
            <div className="update-line">
              <span role="status">{t(cancelling && "mirror" in progress ? "ui.update.cancelling" : LABEL[phase])}</span>
              {downloading && <span className="update-size">{downloading.total
                ? t("ui.update.size", { received: megabytes(downloading.received), total: megabytes(downloading.total) })
                : t("ui.update.size_unknown", { received: megabytes(downloading.received) })}</span>}
            </div>
            <div className={percent == null ? "update-bar waiting" : "update-bar"} role="progressbar" aria-label={t(LABEL[phase])}
              aria-valuemin={0} aria-valuemax={100} aria-valuenow={percent == null ? undefined : Math.floor(percent)}>
              <i style={percent == null ? undefined : { width: `${percent}%` }} />
            </div>
            {"mirror" in progress && progress.mirror && <p className="update-mirror">{t("ui.update.mirror")}</p>}
            <p className="update-help">{t(phase === "restarting" ? "ui.update.restart_help" : "ui.update.locked_help")}</p>
          </div>
          <footer className="modal-foot">
            {"mirror" in progress && <button type="button" className="btn" disabled={!canCancel} onClick={onCancel}>{t("common.cancel")}</button>}
          </footer>
        </>}
      </div>
    </div>
  );
}
