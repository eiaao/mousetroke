import { useEffect, useState } from "react";
import { api } from "../api";
import type { MenuColors, MenuStyle, Settings } from "../types";
import { t, type MsgKey } from "../i18n";
import { GroupIcon } from "./Icons";

const css = (color: number) => `#${color.toString(16).padStart(6, "0")}`;

/** 缩小的菜单，中间一项为悬停状态。 */
function Preview({ colors: c }: { colors: MenuColors }) {
  const items: [string, MsgKey][] = [["copy", "preset.action.edit.copy.name"], ["folder", "preset.action.open.folder.name"], ["lock", "preset.action.system.lock.name"]];
  return (
    <span className="menu-preview" style={{ background: css(c.background), borderColor: css(c.border), color: css(c.text) }}>
      {items.map(([icon, key], i) => (
        <span key={key} style={i === 1 ? { background: css(c.hover), color: css(c.hover_text) } : undefined}>
          <i style={{ color: css(c.icon) }}><GroupIcon icon={icon} size={11} /></i>
          {t(key)}
        </span>
      ))}
    </span>
  );
}

/** 弹出菜单的样式和大小（#328）。选项和预览的颜色来自后端的同一份样式数据。 */
export function MenuLook({ settings: s, onChange }: { settings: Settings; onChange: (f: (s: Settings) => Settings) => void }) {
  const [styles, setStyles] = useState<MenuStyle[]>([]);
  useEffect(() => {
    api.menuStyles().then((list) => setStyles(list ?? []), () => {});
  }, []);
  // 不认识的标识按第一种显示，只在用户选了别的时才改配置
  const current = (styles.find((x) => x.id === s.menu_style) ?? styles[0])?.id;
  const size = s.menu_size ?? "standard";
  return (
    <>
      <div className="pref-row menu-style-row">
        <span className="pref-label" id="pref-menu-style-label">
          {t("ui.prefs.menu_style")}
          <small>{t("ui.prefs.menu_style_help")}</small>
        </span>
        <div className="menu-styles" role="radiogroup" aria-labelledby="pref-menu-style-label">
          {styles.map((x) => (
            <button key={x.id} type="button" role="radio" aria-checked={x.id === current} className={x.id === current ? "on" : ""} onClick={() => onChange((v) => ({ ...v, menu_style: x.id }))}>
              <span className="menu-previews" aria-hidden>
                <Preview colors={x.light} />
                <Preview colors={x.dark} />
              </span>
              {t(x.name_key as MsgKey)}
            </button>
          ))}
        </div>
      </div>
      <div className="pref-row">
        <span className="pref-label" id="pref-menu-size-label">
          {t("ui.prefs.menu_size")}
          <small>{t("ui.prefs.menu_size_help")}</small>
        </span>
        <div className="segmented" role="radiogroup" aria-labelledby="pref-menu-size-label">
          {(["compact", "standard", "large"] as const).map((v) => (
            <button key={v} type="button" role="radio" aria-checked={size === v} className={size === v ? "on" : ""} onClick={() => onChange((x) => ({ ...x, menu_size: v }))}>
              {t(`ui.prefs.menu_size_${v}`)}
            </button>
          ))}
        </div>
      </div>
    </>
  );
}
