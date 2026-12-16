import { useEffect, useState } from "react";
import type { MouseButton } from "../types";
import { api } from "../api";
import { ICON_DATA_PREFIX } from "../iconCrop";

/** 关于页的 GitHub Star 图标。 */
export function StarIcon() {
  return (
    <svg className="ico" width="16" height="16" viewBox="0 0 16 16" aria-hidden>
      <path className="ico-line" d="m8 1.5 2 4.1 4.5.7-3.3 3.2.8 4.5-4-2.1L4 14l.8-4.5L1.5 6.3l4.5-.7Z" />
    </svg>
  );
}

/** 删除（移除程序）图标。 */
export function TrashIcon() {
  return (
    <svg className="ico" width="16" height="16" viewBox="0 0 16 16" aria-hidden>
      <path className="ico-line" d="M2.5 4h11M6.5 4V2.5h3V4M4 4l.7 9.5h6.6L12 4M6.8 6.5v4.5M9.2 6.5v4.5" />
    </svg>
  );
}

/** 选动作弹窗里的快捷入口图标：发送快捷键、打开程序 / 文件 / 文件夹 / 网站。 */
export function QuickIcon({ kind }: { kind: "keys" | "app" | "file" | "folder" | "website" }) {
  return (
    <svg className="ico" width="14" height="14" viewBox="0 0 16 16" aria-hidden>
      {kind === "keys" ? (
        <>
          <rect className="ico-line" x="1.5" y="3.5" width="13" height="9" rx="1.5" />
          <path className="ico-line" d="M4 6.3h.01M6.7 6.3h.01M9.3 6.3h.01M12 6.3h.01M4 8.3h.01M12 8.3h.01M5.5 10.3h5" />
        </>
      ) : kind === "app" ? (
        <>
          <rect className="ico-line" x="1.5" y="2.5" width="13" height="11" rx="2" />
          <path className="ico-line" d="M1.5 5.5h13" />
        </>
      ) : (
        GROUP_ICON_PATHS[{ file: "office", folder: "folder", website: "globe" }[kind]]
      )}
    </svg>
  );
}

/** 编辑（铅笔）图标。 */
export function EditIcon() {
  return (
    <svg className="ico" width="16" height="16" viewBox="0 0 16 16" aria-hidden>
      <path className="ico-line" d="M10.5 2.5l3 3L5.5 13.5H2.5v-3ZM9 4l3 3" />
    </svg>
  );
}

/** 小鼠标图标，高亮指定按键（筛选标签、触发方式用）。 */
export function MouseIcon({ button, size = 16 }: { button?: MouseButton; size?: number }) {
  return (
    <svg className="ico" width={size} height={size} viewBox="0 0 16 16" aria-hidden>
      {button === "left" && <path className="ico-hot" d="M8 1.5H7.2A4.7 4.7 0 0 0 3.3 6.2V7H8Z" />}
      {button === "right" && <path className="ico-hot" d="M8 1.5h.8a4.7 4.7 0 0 1 3.9 4.7V7H8Z" />}
      {button === "middle" && <rect className="ico-hot" x="7" y="3" width="2" height="3.4" rx="1" />}
      {button === "x1" && <rect className="ico-hot" x="1.4" y="8.2" width="2.2" height="2.4" rx="1" />}
      {button === "x2" && <rect className="ico-hot" x="1.4" y="5.4" width="2.2" height="2.4" rx="1" />}
      <rect className="ico-line" x="3.3" y="1.5" width="9.4" height="13" rx="4.7" />
      <path className="ico-line" d="M3.3 7h9.4M8 1.5V7" />
    </svg>
  );
}

/** 屏幕缩略图，高亮指定边/角（位标志：上1 右2 下4 左8）。 */
export function EdgeIcon({ edge, size = 16 }: { edge?: number; size?: number }) {
  const e = edge ?? 0;
  const corner = [3, 6, 9, 12].includes(e);
  const hot: React.ReactNode[] = [];
  if (corner) {
    const x = e & 2 ? 10.5 : 1.5;
    const y = e & 4 ? 9.5 : 2.5;
    hot.push(<rect key="c" className="ico-hot" x={x} y={y} width="4" height="4" rx="1" />);
  } else if (e === 1) hot.push(<rect key="t" className="ico-hot" x="1.5" y="2.5" width="13" height="2.2" rx="1" />);
  else if (e === 4) hot.push(<rect key="b" className="ico-hot" x="1.5" y="11.3" width="13" height="2.2" rx="1" />);
  else if (e === 8) hot.push(<rect key="l" className="ico-hot" x="1.5" y="2.5" width="2.2" height="11" rx="1" />);
  else if (e === 2) hot.push(<rect key="r" className="ico-hot" x="12.3" y="2.5" width="2.2" height="11" rx="1" />);
  return (
    <svg className="ico" width={size} height={size} viewBox="0 0 16 16" aria-hidden>
      {hot}
      <rect className="ico-line" x="1.5" y="2.5" width="13" height="11" rx="2" />
    </svg>
  );
}

/** 侧栏图标。 */
export function NavIcon({ kind }: { kind: "search" | "global" | "desktop" | "app" | "gestures" | "prefs" | "labs" | "data" | "stats" | "add" | "add-app" | "add-group" | "pick" | "about" }) {
  const p = {
    search: (
      <>
        <circle className="ico-line" cx="6.8" cy="6.8" r="5.1" />
        <path className="ico-line" d="m10.6 10.6 3.9 3.9" />
      </>
    ),
    global: (
      <>
        <circle className="ico-line" cx="8" cy="8" r="6.2" />
        <path className="ico-line" d="M1.8 8h12.4M8 1.8c2 2 2 10.4 0 12.4M8 1.8c-2 2-2 10.4 0 12.4" />
      </>
    ),
    desktop: (
      <>
        <rect className="ico-line" x="1.5" y="2.5" width="13" height="9" rx="1.6" />
        <path className="ico-line" d="M5.5 14h5M8 11.5V14" />
      </>
    ),
    app: (
      <>
        <rect className="ico-line" x="1.5" y="2.5" width="13" height="11" rx="2" />
        <path className="ico-line" d="M1.5 5.5h13" />
      </>
    ),
    gestures: (
      <>
        <rect className="ico-line" x="1.5" y="1.5" width="5.5" height="5.5" rx="1.4" />
        <rect className="ico-line" x="9" y="1.5" width="5.5" height="5.5" rx="1.4" />
        <rect className="ico-line" x="1.5" y="9" width="5.5" height="5.5" rx="1.4" />
        <path className="ico-line" d="M10 13.5 13.5 10M10 10.6V10h.6" />
      </>
    ),
    labs: <path className="ico-line" d="M5.4 1.8h5.2M6.4 2v4.1l-4 6.1a1.3 1.3 0 0 0 1.1 2h9a1.3 1.3 0 0 0 1.1-2l-4-6.1V2M4.6 9h6.8" />,
    prefs: (
      <>
        <path className="ico-line" d="M2 4.5h7M12 4.5h2M2 11.5h2M7 11.5h7" />
        <circle className="ico-line" cx="10.5" cy="4.5" r="1.6" />
        <circle className="ico-line" cx="5.5" cy="11.5" r="1.6" />
      </>
    ),
    data: <path className="ico-line" d="M8 2v8M4.8 6.8 8 10l3.2-3.2M2.5 11.5v1.2c0 .7.6 1.3 1.3 1.3h8.4c.7 0 1.3-.6 1.3-1.3v-1.2" />,
    stats: <path className="ico-line" d="M2.5 13.5h11M4.5 11V8M8 11V3.5M11.5 11V6" />,
    add: <path className="ico-line" d="M8 3v10M3 8h10" />,
    "add-app": (
      <>
        <rect className="ico-line" x="1.5" y="2.5" width="13" height="11" rx="1.8" />
        <path className="ico-line" d="M1.5 5.5h13M8 7.7v3.8M6.1 9.6h3.8" />
      </>
    ),
    "add-group": (
      <>
        <path className="ico-line" d="M1.5 4.4c0-.8.6-1.4 1.4-1.4h3.2l1.6 1.7h5.4c.8 0 1.4.6 1.4 1.4v6.5c0 .8-.6 1.4-1.4 1.4H2.9c-.8 0-1.4-.6-1.4-1.4z" />
        <path className="ico-line" d="M8 7.2v4M6 9.2h4" />
      </>
    ),
    about: (
      <>
        <circle className="ico-line" cx="8" cy="8" r="6.2" />
        <path className="ico-line" d="M8 7.2v4M8 4.9v.1" />
      </>
    ),
    pick: (
      <>
        <circle className="ico-line" cx="8" cy="8" r="4.6" />
        <path className="ico-line" d="M8 1v3.2M8 11.8V15M1 8h3.2M11.8 8H15" />
      </>
    ),
  }[kind];
  return (
    <svg className="ico" width="16" height="16" viewBox="0 0 16 16" aria-hidden>
      {p}
    </svg>
  );
}

// ---------------------------------------------------------------- 程序图标

/** 已取到的图标（键 = 小写 exe；null = 取不到，用通用图标）。 */
const iconCache = new Map<string, string | null>();
const iconWaiters = new Map<string, ((v: string | null) => void)[]>();
let iconBatch: string[] = [];

/** 同一帧内的请求合并成一次后端调用。 */
function loadIcon(exe: string): Promise<string | null> {
  const key = exe.toLowerCase();
  if (iconCache.has(key)) return Promise.resolve(iconCache.get(key)!);
  return new Promise((resolve) => {
    const waiting = iconWaiters.get(key);
    if (waiting) return void waiting.push(resolve);
    iconWaiters.set(key, [resolve]);
    if (iconBatch.push(exe) === 1) {
      setTimeout(() => {
        const batch = iconBatch;
        iconBatch = [];
        const settle = (res: Record<string, string | null>) =>
          batch.forEach((e) => {
            const k = e.toLowerCase();
            iconCache.set(k, res[e] ?? null);
            iconWaiters.get(k)?.forEach((r) => r(res[e] ?? null));
            iconWaiters.delete(k);
          });
        api.appIcons(batch).then(settle, () => settle({}));
      }, 0);
    }
  });
}

/** 程序自己的图标；取不到时显示通用窗口图标。 */
export function AppIcon({ exe, size = 16 }: { exe?: string | null; size?: number }) {
  const key = exe?.toLowerCase() ?? "";
  const [src, setSrc] = useState<string | null | undefined>(() => (exe ? iconCache.get(key) : null));
  useEffect(() => {
    if (!exe) return setSrc(null);
    let live = true;
    setSrc(iconCache.get(key));
    loadIcon(exe).then((v) => live && setSrc(v));
    return () => {
      live = false;
    };
  }, [exe, key]);
  if (src) return <img className="app-ico" src={src} width={size} height={size} alt="" draggable={false} />;
  return (
    <span className="app-ico app-ico-generic" style={{ width: size, height: size }}>
      <NavIcon kind="app" />
    </span>
  );
}

/** 分组可选的内置图标（键写进配置 `icon`），按类别分组显示。 */
export const GROUP_ICON_CATEGORIES = [
  { id: "common", icons: ["folder", "star", "heart", "bookmark", "flag", "bolt", "home", "grid", "layers", "search", "bell", "settings"] },
  { id: "work", icons: ["browser", "globe", "office", "table", "chart", "note", "mail", "chat", "calendar", "clock", "work", "study", "users", "phone", "cloud", "download"] },
  { id: "dev", icons: ["code", "terminal", "database", "server", "git", "bug", "box", "puzzle", "tool", "shield", "lock", "key", "rocket", "robot"] },
  { id: "media", icons: ["media", "music", "video", "image", "camera", "mic", "headphones", "design", "palette", "shapes", "game", "book"] },
  { id: "life", icons: ["cart", "wallet", "gift", "coffee", "map", "travel", "leaf", "sun", "moon", "smile", "trophy", "fire"] },
] as const;

export const GROUP_ICONS = GROUP_ICON_CATEGORIES.flatMap((c) => c.icons);

const GROUP_ICON_PATHS: Record<string, React.ReactNode> = {
  folder: <path className="ico-line" d="M1.5 4V13h13V5.5H8L6.5 3.5h-5Z" />,
  star: <path className="ico-line" d="m8 1.5 2 4.1 4.5.7-3.3 3.2.8 4.5-4-2.1L4 14l.8-4.5L1.5 6.3l4.5-.7Z" />,
  heart: <path className="ico-line" d="M8 13.5S1.8 10 1.8 5.8A3 3 0 0 1 8 4.3a3 3 0 0 1 6.2 1.5C14.2 10 8 13.5 8 13.5Z" />,
  bookmark: <path className="ico-line" d="M4 1.8h8v12.4l-4-3-4 3Z" />,
  flag: <path className="ico-line" d="M3.5 14.5v-13M3.5 2h9l-2 3 2 3h-9" />,
  bolt: <path className="ico-line" d="M9 1.5 3.5 9H8l-1 5.5L12.5 7H8Z" />,
  home: <path className="ico-line" d="M2 7.5 8 2.5l6 5M3.5 6.5v7h9v-7M6.5 13.5v-4h3v4" />,
  grid: <><rect className="ico-line" x="2" y="2" width="5" height="5" rx="1" /><rect className="ico-line" x="9" y="2" width="5" height="5" rx="1" /><rect className="ico-line" x="2" y="9" width="5" height="5" rx="1" /><rect className="ico-line" x="9" y="9" width="5" height="5" rx="1" /></>,
  layers: <path className="ico-line" d="m8 2 6.5 3.3L8 8.6 1.5 5.3ZM1.5 8 8 11.3 14.5 8M1.5 10.7 8 14l6.5-3.3" />,
  search: <><circle className="ico-line" cx="7" cy="7" r="4.5" /><path className="ico-line" d="m10.3 10.3 4 4" /></>,
  bell: <path className="ico-line" d="M4 11V7a4 4 0 0 1 8 0v4l1.3 1.5H2.7ZM6.5 14h3" />,
  settings: <><path className="ico-line" d="M2 4.5h3.5M8.5 4.5H14M2 11.5h7M12 11.5h2" /><circle className="ico-line" cx="7" cy="4.5" r="1.5" /><circle className="ico-line" cx="10.5" cy="11.5" r="1.5" /></>,
  browser: <><rect className="ico-line" x="1.5" y="2.5" width="13" height="11" rx="2" /><path className="ico-line" d="M1.5 6h13M4 4.3h.01M6 4.3h.01" /></>,
  globe: <><circle className="ico-line" cx="8" cy="8" r="6.2" /><path className="ico-line" d="M1.8 8h12.4M8 1.8c2 2 2 10.4 0 12.4M8 1.8c-2 2-2 10.4 0 12.4" /></>,
  office: <path className="ico-line" d="M4 1.5h5.5l3 3v10h-8.5ZM9.5 1.5v3h3M6 8h4.5M6 10.5h4.5" />,
  table: <><rect className="ico-line" x="1.5" y="2.5" width="13" height="11" rx="1.5" /><path className="ico-line" d="M1.5 6.2h13M1.5 9.8h13M6 2.5v11" /></>,
  chart: <path className="ico-line" d="M2 14h12M4 14V9M7.3 14V5M10.6 14V7.5M13.5 14V3" />,
  note: <path className="ico-line" d="M3.5 1.5h9v13h-9ZM6 1.5v13M8 5h2.5M8 7.5h2.5" />,
  mail: <><rect className="ico-line" x="1.5" y="3.5" width="13" height="9" rx="1.5" /><path className="ico-line" d="m2 4.5 6 4.5 6-4.5" /></>,
  chat: <path className="ico-line" d="M2.5 3h11v7.5H7.5L4.5 13v-2.5h-2ZM5.5 6.8h.01M8 6.8h.01M10.5 6.8h.01" />,
  calendar: <><rect className="ico-line" x="1.5" y="3" width="13" height="11" rx="1.5" /><path className="ico-line" d="M1.5 6.5h13M5 1.5V4M11 1.5V4" /></>,
  clock: <><circle className="ico-line" cx="8" cy="8" r="6.2" /><path className="ico-line" d="M8 4.5V8l2.5 1.5" /></>,
  work: <><rect className="ico-line" x="1.5" y="4.5" width="13" height="9" rx="1.5" /><path className="ico-line" d="M5.5 4.5v-2h5v2M1.5 8.5h13" /></>,
  study: <path className="ico-line" d="M1.5 3.5c2.5 0 4.6.4 6.5 1.8 1.9-1.4 4-1.8 6.5-1.8v9c-2.5 0-4.6.4-6.5 1.8-1.9-1.4-4-1.8-6.5-1.8ZM8 5.3v8.5" />,
  users: <><circle className="ico-line" cx="6" cy="5.5" r="2.5" /><path className="ico-line" d="M1.5 13.5a4.5 4.5 0 0 1 9 0M10.5 3.2a2.5 2.5 0 0 1 0 4.6M12 9.4a4.5 4.5 0 0 1 2.5 4.1" /></>,
  phone: <><rect className="ico-line" x="4" y="1.5" width="8" height="13" rx="1.8" /><path className="ico-line" d="M7 12.3h2" /></>,
  cloud: <path className="ico-line" d="M4.5 12.5a3 3 0 0 1-.4-6 4 4 0 0 1 7.7-.8 3.4 3.4 0 0 1 .2 6.8Z" />,
  download: <path className="ico-line" d="M8 2v8M4.8 7 8 10.2 11.2 7M2.5 11.5v2h11v-2" />,
  code: <path className="ico-line" d="M5.5 4.5 2 8l3.5 3.5M10.5 4.5 14 8l-3.5 3.5M9.2 3 6.8 13" />,
  terminal: <><rect className="ico-line" x="1.5" y="2.5" width="13" height="11" rx="2" /><path className="ico-line" d="m4.5 6 2 2-2 2M8.5 10.5h3" /></>,
  database: <path className="ico-line" d="M2.5 3.5c0-1.1 2.5-2 5.5-2s5.5.9 5.5 2v9c0 1.1-2.5 2-5.5 2s-5.5-.9-5.5-2ZM2.5 3.5c0 1.1 2.5 2 5.5 2s5.5-.9 5.5-2M2.5 8c0 1.1 2.5 2 5.5 2s5.5-.9 5.5-2" />,
  server: <><rect className="ico-line" x="2" y="2" width="12" height="5" rx="1.2" /><rect className="ico-line" x="2" y="9" width="12" height="5" rx="1.2" /><path className="ico-line" d="M4.5 4.5h.01M4.5 11.5h.01" /></>,
  git: <><circle className="ico-line" cx="4.5" cy="3.5" r="1.7" /><circle className="ico-line" cx="4.5" cy="12.5" r="1.7" /><circle className="ico-line" cx="11.5" cy="6" r="1.7" /><path className="ico-line" d="M4.5 5.2v5.6M11.5 7.7c0 2.3-2 3-5.4 3.6" /></>,
  bug: <path className="ico-line" d="M5.5 5.5h5v4.5a2.5 2.5 0 0 1-5 0ZM6 5.5a2 2 0 0 1 4 0M2.5 7.5h3M10.5 7.5h3M2.5 11h3M10.5 11h3M8 7v5.5" />,
  box: <path className="ico-line" d="M8 1.5 14 4.8v6.4L8 14.5 2 11.2V4.8ZM2 4.8 8 8l6-3.2M8 8v6.5" />,
  puzzle: <path className="ico-line" d="M2.5 5h3a1.5 1.5 0 1 1 3 0h3v3a1.5 1.5 0 1 1 0 3v3h-9Z" />,
  tool: <path className="ico-line" d="M10.5 1.8a3.3 3.3 0 0 0-3.2 4.3L2 11.4 4.6 14l5.3-5.3a3.3 3.3 0 0 0 4.3-3.2l-1.9 1.9-2.1-.6-.6-2.1Z" />,
  shield: <path className="ico-line" d="M8 1.5 13.5 3.5V8c0 3.2-2.3 5.5-5.5 6.5C4.8 13.5 2.5 11.2 2.5 8V3.5Z" />,
  lock: <><rect className="ico-line" x="3" y="7" width="10" height="7.5" rx="1.5" /><path className="ico-line" d="M5 7V5a3 3 0 0 1 6 0v2" /></>,
  key: <><circle className="ico-line" cx="5" cy="10.5" r="3" /><path className="ico-line" d="m7.2 8.3 6.3-6.3M11 4.5l2 2M12.5 3l1.2 1.2" /></>,
  rocket: <><path className="ico-line" d="M8 1.5c3 1.7 4 4.6 3.4 8L9.5 11.5h-3L4.6 9.5C4 6.1 5 3.2 8 1.5ZM6.5 11.5 5 14.5M9.5 11.5l1.5 3M4.6 9.5 2.5 11M11.4 9.5 13.5 11" /><circle className="ico-line" cx="8" cy="6" r="1.2" /></>,
  robot: <><rect className="ico-line" x="3" y="5" width="10" height="8" rx="2" /><path className="ico-line" d="M8 2.5V5M6 9h.01M10 9h.01M1.5 8.5v2M14.5 8.5v2" /></>,
  media: <><rect className="ico-line" x="1.5" y="3" width="13" height="10" rx="2" /><path className="ico-line" d="M6.5 5.8v4.4L10.3 8Z" /></>,
  music: <><path className="ico-line" d="M6 12V3.5l7-1.5V10.5" /><circle className="ico-line" cx="4.3" cy="12" r="1.7" /><circle className="ico-line" cx="11.3" cy="10.5" r="1.7" /></>,
  video: <><rect className="ico-line" x="1.5" y="4" width="9" height="8" rx="1.5" /><path className="ico-line" d="m10.5 7 4-2v6l-4-2" /></>,
  image: <><rect className="ico-line" x="1.5" y="2.5" width="13" height="11" rx="1.5" /><circle className="ico-line" cx="5.5" cy="6" r="1.3" /><path className="ico-line" d="m2 12 4-4 3 3 2-2 3.5 3.5" /></>,
  camera: <><path className="ico-line" d="M1.5 5h3l1.3-2h4.4L11.5 5h3v8.5h-13Z" /><circle className="ico-line" cx="8" cy="9" r="2.5" /></>,
  mic: <><rect className="ico-line" x="5.5" y="1.5" width="5" height="8" rx="2.5" /><path className="ico-line" d="M3 7.5a5 5 0 0 0 10 0M8 12.5v2" /></>,
  headphones: <><path className="ico-line" d="M2 11V8a6 6 0 0 1 12 0v3" /><rect className="ico-line" x="2" y="9.5" width="3" height="4.5" rx="1" /><rect className="ico-line" x="11" y="9.5" width="3" height="4.5" rx="1" /></>,
  design: <path className="ico-line" d="M10.5 2.5 13.5 5.5 6 13H3v-3ZM9 4l3 3" />,
  palette: <path className="ico-line" d="M8 1.8a6.2 6.2 0 0 0 0 12.4c1 0 1.4-.6 1.1-1.4-.4-1 .2-1.8 1.3-1.8h1.4a2.4 2.4 0 0 0 2.4-2.4C14.2 4.9 11.4 1.8 8 1.8ZM4.8 8h.01M6 5h.01M9.5 4.6h.01" />,
  shapes: <><circle className="ico-line" cx="5" cy="5.5" r="3.5" /><rect className="ico-line" x="8" y="8" width="6.5" height="6.5" rx="1" /></>,
  game: <><rect className="ico-line" x="1.5" y="4.5" width="13" height="7.5" rx="3.5" /><path className="ico-line" d="M4.5 8.2h3M6 6.7v3M10.2 7.4h.01M11.6 8.9h.01" /></>,
  book: <path className="ico-line" d="M3 2.5h8.5a1.5 1.5 0 0 1 1.5 1.5v10H4.5A1.5 1.5 0 0 1 3 12.5ZM3 12.5A1.5 1.5 0 0 1 4.5 11H13" />,
  cart: <><path className="ico-line" d="M1.5 2h2l1.8 8h7.2l1.5-5.5H4.3" /><circle className="ico-line" cx="6" cy="13" r="1" /><circle className="ico-line" cx="11.5" cy="13" r="1" /></>,
  wallet: <><rect className="ico-line" x="1.5" y="3.5" width="13" height="10" rx="1.5" /><path className="ico-line" d="M10.5 7.5h4v3h-4a1.5 1.5 0 0 1 0-3Z" /></>,
  gift: <><rect className="ico-line" x="2" y="6" width="12" height="3" rx="0.8" /><path className="ico-line" d="M3 9v5h10V9M8 6v8M8 6C6.5 3 4 3.3 4.5 5 4.8 6 8 6 8 6Zm0 0c1.5-3 4-2.7 3.5-1-.3 1-3.5 1-3.5 1Z" /></>,
  coffee: <path className="ico-line" d="M2.5 6h9v4a3.5 3.5 0 0 1-3.5 3.5H6A3.5 3.5 0 0 1 2.5 10ZM11.5 7h1a1.8 1.8 0 0 1 0 3.6h-1.2M5 1.8v2M8 1.8v2" />,
  map: <><path className="ico-line" d="M8 14.5s-4.5-4-4.5-7.5a4.5 4.5 0 0 1 9 0c0 3.5-4.5 7.5-4.5 7.5Z" /><circle className="ico-line" cx="8" cy="7" r="1.6" /></>,
  travel: <path className="ico-line" d="M14 2 2 7l5 2 2 5Z" />,
  leaf: <path className="ico-line" d="M3 13C3 6 7 2.5 13.5 2.5 13.5 9 10 13 3 13ZM3 13l6-6" />,
  sun: <><circle className="ico-line" cx="8" cy="8" r="3" /><path className="ico-line" d="M8 1.5v1.5M8 13v1.5M1.5 8H3M13 8h1.5M3.4 3.4l1 1M11.6 11.6l1 1M3.4 12.6l1-1M11.6 4.4l1-1" /></>,
  moon: <path className="ico-line" d="M13.5 9.5A6 6 0 1 1 6.5 2.5a4.8 4.8 0 0 0 7 7Z" />,
  smile: <><circle className="ico-line" cx="8" cy="8" r="6.2" /><path className="ico-line" d="M5.5 9.5a3 3 0 0 0 5 0M6 6.3h.01M10 6.3h.01" /></>,
  trophy: <path className="ico-line" d="M4.5 2h7v4a3.5 3.5 0 0 1-7 0ZM4.5 3.5h-2a2.5 2.5 0 0 0 2.3 3.3M11.5 3.5h2a2.5 2.5 0 0 1-2.3 3.3M8 9.5v2.5M5 14h6l-.8-2H5.8Z" />,
  fire: <path className="ico-line" d="M8 14.5a4.5 4.5 0 0 1-4.5-4.5C3.5 6.5 7 5.5 7 1.5c2.5 1.5 5.5 4.5 5.5 8.5A4.5 4.5 0 0 1 8 14.5ZM8 14.5a2 2 0 0 1-2-2c0-1.5 2-2.5 2-4 1 .8 2 2.2 2 4a2 2 0 0 1-2 2Z" />,
};

/** 分组图标：内置图标键，或 "app:<程序身份>" 用成员程序的图标；未知键回落为文件夹。 */
export function GroupIcon({ icon, size = 16 }: { icon?: string | null; size?: number }) {
  if (icon?.startsWith("app:")) return <AppIcon exe={icon.slice(4)} size={size} />;
  if (icon?.startsWith(ICON_DATA_PREFIX)) return <img className="ico ico-img" src={icon} width={size} height={size} alt="" aria-hidden />;
  return (
    <svg className="ico" width={size} height={size} viewBox="0 0 16 16" aria-hidden>
      {/* 只认自己定义的图标名：手改配置里的 "__proto__" 等不会取到原型对象 */}
      {(icon && Object.hasOwn(GROUP_ICON_PATHS, icon) ? GROUP_ICON_PATHS[icon] : null) ?? GROUP_ICON_PATHS.folder}
    </svg>
  );
}

/** 作用域图标：程序用自己的图标，分组用所选图标，其他用侧栏图标。 */
export function ScopeIcon({ scope, size = 16 }: { scope: { kind: string; app?: { exe: string } | null; icon?: string | null }; size?: number }) {
  if (scope.kind === "app") return <AppIcon exe={scope.app?.exe} size={size} />;
  if (scope.kind === "group") return <GroupIcon icon={scope.icon} size={size} />;
  return <NavIcon kind={scope.kind === "global" ? "global" : "desktop"} />;
}
