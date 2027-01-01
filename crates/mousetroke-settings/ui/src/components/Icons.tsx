import { useEffect, useState } from "react";
import type { MouseButton } from "../types";
import { api } from "../api";
import { ICON_DATA_PREFIX } from "../iconCrop";
import icons from "../../../../mousetroke-core/assets/icons.json";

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
        <path className="ico-line" d={ICON_PATHS[{ file: "office", folder: "folder", website: "globe" }[kind]]} />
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

/** 六点拖拽把手图标。 */
export function GripIcon() {
  return (
    <svg className="ico" width="14" height="14" viewBox="0 0 16 16" aria-hidden>
      <circle cx="5.5" cy="3.5" r="1.15" fill="currentColor" />
      <circle cx="10.5" cy="3.5" r="1.15" fill="currentColor" />
      <circle cx="5.5" cy="8" r="1.15" fill="currentColor" />
      <circle cx="10.5" cy="8" r="1.15" fill="currentColor" />
      <circle cx="5.5" cy="12.5" r="1.15" fill="currentColor" />
      <circle cx="10.5" cy="12.5" r="1.15" fill="currentColor" />
    </svg>
  );
}

/** 更换动作图标。 */
export function SwapIcon() {
  return (
    <svg className="ico" width="15" height="15" viewBox="0 0 16 16" aria-hidden>
      <path className="ico-line" d="M3 5.5h9.5m0 0-2.5-2.5m2.5 2.5-2.5 2.5M13 10.5H3.5m0 0 2.5-2.5m-2.5 2.5 2.5 2.5" />
    </svg>
  );
}

/** 预览（眼睛）图标。 */
export function EyeIcon() {
  return (
    <svg className="ico" width="15" height="15" viewBox="0 0 16 16" aria-hidden>
      <path className="ico-line" d="M1.6 8s2.4-4.2 6.4-4.2S14.4 8 14.4 8s-2.4 4.2-6.4 4.2S1.6 8 1.6 8Z" />
      <circle className="ico-line" cx="8" cy="8" r="1.9" />
    </svg>
  );
}

/** 轻量关闭 / 删除小叉图标。 */
export function CloseIcon({ size = 14 }: { size?: number }) {
  return (
    <svg className="ico" width={size} height={size} viewBox="0 0 16 16" aria-hidden>
      <path className="ico-line" d="m4.2 4.2 7.6 7.6M11.8 4.2l-7.6 7.6" />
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
        api.appIcons(batch).then((res) => settle(res ?? {}), () => settle({}));
      }, 0);
    }
  });
}

/** 程序自己的图标；取不到时显示 `fallback`，默认是通用窗口图标。 */
export function AppIcon({ exe, size = 16, fallback }: { exe?: string | null; size?: number; fallback?: React.ReactNode }) {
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
  if (fallback) return fallback;
  return (
    <span className="app-ico app-ico-generic" style={{ width: size, height: size }}>
      <NavIcon kind="app" />
    </span>
  );
}

/** 内置图标（键写进分组和菜单项的 `icon`）：路径、分类和搜索词，与引擎共用一份数据。 */
export const ICON_CATEGORIES = icons.categories;
const ICON_PATHS: Record<string, string> = icons.paths;

/** 只认自己定义的图标名：手改配置里的 "__proto__" 等不会取到原型对象。 */
export const isBuiltinIcon = (name: string) => Object.hasOwn(ICON_PATHS, name);

/** 分组图标：内置图标键，或 "app:<程序身份>" 用成员程序的图标；未知键回落为文件夹。 */
export function GroupIcon({ icon, size = 16 }: { icon?: string | null; size?: number }) {
  if (icon?.startsWith("app:")) return <AppIcon exe={icon.slice(4)} size={size} />;
  if (icon?.startsWith(ICON_DATA_PREFIX)) return <img className="ico ico-img" src={icon} width={size} height={size} alt="" aria-hidden />;
  return (
    <svg className="ico" width={size} height={size} viewBox="0 0 16 16" aria-hidden>
      <path className="ico-line" d={ICON_PATHS[icon && isBuiltinIcon(icon) ? icon : "folder"]} />
    </svg>
  );
}

/** 作用域图标：程序用自己的图标，分组用所选图标，其他用侧栏图标。 */
export function ScopeIcon({ scope, size = 16 }: { scope: { kind: string; app?: { exe: string } | null; icon?: string | null }; size?: number }) {
  if (scope.kind === "app") return <AppIcon exe={scope.app?.exe} size={size} />;
  if (scope.kind === "group") return <GroupIcon icon={scope.icon} size={size} />;
  return <NavIcon kind={scope.kind === "global" ? "global" : "desktop"} />;
}
