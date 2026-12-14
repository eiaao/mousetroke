import type { WebDav } from "./types";

/** 下载请求发出时的状态快照：配置修订号与当时的同步账号。 */
export interface DownloadSent {
  revision: number;
  webdav: WebDav;
}

/**
 * 下载结果回来时是否仍对应「发起那一刻」的状态：期间没有编辑/替换配置，同步账号也没改。
 * 任一变化都说明结果已过期——用它替换会覆盖用户刚做的编辑、或把账号换回旧值。
 */
export function downloadIsFresh(current: { revision: number; webdav?: WebDav }, sent: DownloadSent): boolean {
  if (current.revision !== sent.revision) return false;
  const w = current.webdav;
  return (
    !!w &&
    w.url === sent.webdav.url &&
    w.username === sent.webdav.username &&
    w.password === sent.webdav.password &&
    w.path === sent.webdav.path
  );
}
