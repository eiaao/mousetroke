import { useState } from "react";
import { createPortal } from "react-dom";
import icons from "../../../../mousetroke-core/assets/icons.json";
import { ICON_DATA_PREFIX } from "../iconCrop";
import { currentLang, t, type MsgKey } from "../i18n";
import { autoIcon, iconTip, menuIcon, tileColor, type MenuIcon } from "../menuIcon";
import { matchText } from "../pinyin";
import { useSiteIcon } from "../siteIcons";
import type { MenuItem } from "../types";
import { LaunchAppPicker, Modal } from "./Dialogs";
import { AppIcon, GroupIcon, ICON_CATEGORIES } from "./Icons";
import { useIconUpload } from "./IconCropper";

/** 上传的图片存成多大：菜单里最大 20 逻辑像素，3 倍缩放也够用，配置不会变大很多。 */
const OUT = 64;

const KEYWORDS: Record<string, string> = icons.keywords;

/** 弹出菜单项的图标，与实际菜单里的一致。 */
export function MenuItemIcon({ icon, size = 16 }: { icon: MenuIcon; size?: number }) {
  const site = useSiteIcon(icon.kind === "site" ? icon.host : undefined);
  switch (icon.kind) {
    case "none": return null;
    case "builtin": return <GroupIcon icon={icon.name} size={size} />;
    case "app": return <AppIcon exe={icon.id} size={size} fallback={<MenuItemIcon icon={icon.or} size={size} />} />;
    case "image": return <img className="ico-img" src={icon.src} width={size} height={size} alt="" aria-hidden />;
    case "site": return site
      ? <img className={`ico-img ${site.dark ? "dark-icon" : ""}`} src={site.url} width={size} height={size} alt="" aria-hidden />
      : <span className="site-tile" style={{ width: size, height: size, fontSize: size * 0.66, background: tileColor(icon.host) }} aria-hidden>{icon.letter}</span>;
  }
}

function NoIcon({ size = 16 }: { size?: number }) {
  return (
    <svg className="ico" width={size} height={size} viewBox="0 0 16 16" aria-hidden>
      <path className="ico-line" d="M1.8 8a6.2 6.2 0 1 0 12.4 0a6.2 6.2 0 1 0-12.4 0ZM3.6 12.4l8.8-8.8" />
    </svg>
  );
}

/** 菜单项名称左边的图标按钮，点开选图标。`undefined` 表示自动。 */
export function MenuIconButton({ item, onChange }: { item: MenuItem; onChange: (icon: string | undefined) => void }) {
  const [open, setOpen] = useState(false);
  const icon = menuIcon(item);
  return (
    <>
      <button type="button" className={`menu-icon-btn ${icon.kind === "none" ? "none" : ""}`} aria-label={t("ui.menuicon.change")} data-tip={t("ui.menuicon.change")} onClick={() => setOpen(true)}>
        {icon.kind === "none" ? <NoIcon /> : <MenuItemIcon icon={icon} size={18} />}
      </button>
      {open && createPortal(
        // 弹窗挂在编辑区外面；键盘事件不再冒泡到编辑区的快捷键
        <div onKeyDown={(e) => e.stopPropagation()}>
          <MenuIconPicker item={item} onClose={() => setOpen(false)} onPick={(v) => { setOpen(false); onChange(v); }} />
        </div>,
        document.body,
      )}
    </>
  );
}

function MenuIconPicker({ item, onPick, onClose }: { item: MenuItem; onPick: (icon: string | undefined) => void; onClose: () => void }) {
  const [q, setQ] = useState("");
  const [apps, setApps] = useState(false);
  const { choose, fileInput, error, cropper } = useIconUpload(onPick, onClose, { out: OUT, previews: [20, 16] });
  if (cropper) return cropper;
  if (apps) return <LaunchAppPicker onPick={(exe) => onPick(`app:${exe}`)} onClose={() => setApps(false)} />;
  const icon = menuIcon(item);
  const chosen = item.icon === undefined ? "auto" : icon.kind;
  const k = q.trim();
  const shown = ICON_CATEGORIES.map((c) => ({ ...c, icons: c.icons.filter((name) => !k || KEYWORDS[name].split(" ").some((w) => matchText(w, k))) })).filter((c) => c.icons.length);
  const source = (kind: string, label: MsgKey, picture: React.ReactNode, onClick: () => void) => (
    <button type="button" aria-pressed={chosen === kind} className={chosen === kind ? "on" : ""} onClick={onClick}>
      {picture}
      <span>{t(label)}</span>
    </button>
  );
  return (
    <Modal title={t("ui.groups.icon_title")} onClose={onClose} className="menu-icon-modal">
      <div className="modal-body menu-icon-picker">
        <div className="icon-sources">
          {source("auto", "ui.menuicon.auto", <MenuItemIcon icon={autoIcon(item)} size={22} />, () => onPick(undefined))}
          {source("none", "ui.menuicon.none", <NoIcon size={22} />, () => onPick("none"))}
          {source("app", "ui.menuicon.app", chosen === "app" ? <MenuItemIcon icon={icon} size={22} /> : <GroupIcon icon="window" size={22} />, () => setApps(true))}
          {source("image", "ui.groups.icon_upload", item.icon?.startsWith(ICON_DATA_PREFIX) ? <MenuItemIcon icon={icon} size={22} /> : <GroupIcon icon="image" size={22} />, choose)}
        </div>
        {error && <p className="field-warn" role="alert">{error}</p>}
        {fileInput}
        <input className="search" type="search" aria-label={t("ui.menuicon.search")} placeholder={t("ui.menuicon.search")} value={q} onChange={(e) => setQ(e.target.value)} />
        <div className="menu-icon-list">
          {shown.map((c) => (
            <div key={c.id} className="icon-cat">
              <p className="muted icon-grid-sub">{t(`ui.groups.icon_cat.${c.id}` as MsgKey)}</p>
              <div className="icon-grid" role="listbox" aria-label={t(`ui.groups.icon_cat.${c.id}` as MsgKey)}>
                {c.icons.map((name) => {
                  const tip = iconTip(name, currentLang());
                  return (
                    <button key={name} type="button" role="option" aria-selected={item.icon === name} aria-label={tip} data-tip={tip} className={`icon-cell ${item.icon === name ? "on" : ""}`} onClick={() => onPick(name)}>
                      <GroupIcon icon={name} size={20} />
                    </button>
                  );
                })}
              </div>
            </div>
          ))}
          {!shown.length && <p className="muted">{t("ui.menuicon.no_match")}</p>}
        </div>
      </div>
    </Modal>
  );
}
