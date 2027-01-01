import { Fragment, useEffect, useState } from "react";
import { api } from "../api";
import type { MenuColors, MenuStyle, Settings } from "../types";
import { t, type MsgKey } from "../i18n";
import { type MenuIcon } from "../menuIcon";
import { GroupIcon } from "./Icons";
import { MenuItemIcon } from "./MenuIcons";

const css = (color: number) => `#${color.toString(16).padStart(6, "0")}`;

/** 与后端 mousetroke-core::menu_style::MenuSize::metrics 一致。 */
export const MENU_METRICS = {
  compact: { row: 28, font: 13, padX: 10, icon: 16, iconGap: 10, divider: 3 },
  standard: { row: 34, font: 14, padX: 12, icon: 16, iconGap: 12, divider: 4 },
  large: { row: 44, font: 16, padX: 14, icon: 20, iconGap: 14, divider: 5 },
} as const;

/** 后端未返回样式前（及 macOS 抽屉预览用）的系统默认色板，与 menu_style.rs 一致。 */
export const DEFAULT_MENU_STYLE: MenuStyle = {
  id: "system",
  name_key: "menu_style.system",
  light: { background: 0xfcfcfc, border: 0xd4d4d4, text: 0x1b1b1b, dim: 0x5d5d5d, disabled: 0x8a8a8a, divider: 0xe3e3e3, icon: 0x3d3d3d, hover: 0xe9e9e9, hover_text: 0x1b1b1b, hover_dim: 0x5d5d5d },
  dark: { background: 0x2b2b2b, border: 0x454545, text: 0xf3f3f3, dim: 0xb8b8b8, disabled: 0x858585, divider: 0x434343, icon: 0xd8d8d8, hover: 0x404040, hover_text: 0xffffff, hover_dim: 0xc8c8c8 },
};

export function isDarkTheme(theme?: Settings["theme"]): boolean {
  if (theme === "dark") return true;
  if (theme === "light") return false;
  return typeof window !== "undefined" && typeof window.matchMedia === "function" && window.matchMedia("(prefers-color-scheme: dark)").matches;
}

export interface MenuPreviewRow {
  key: string | number;
  label: string;
  icon: MenuIcon;
  divider?: boolean;
  disabled?: boolean;
  sub?: boolean;
}

/** 高还原度的模拟弹出菜单卡片：MenuLook 舞台与编辑抽屉内预览共用。 */
export function MenuPreviewCard({
  colors: c,
  size = "standard",
  rows,
  defaultHovered = -1,
  dark = false,
}: {
  colors: MenuColors;
  size?: "compact" | "standard" | "large";
  rows: MenuPreviewRow[];
  defaultHovered?: number;
  dark?: boolean;
}) {
  const [hovered, setHovered] = useState<number | null>(null);
  const m = MENU_METRICS[size];
  const hasIcons = rows.some((r) => r.icon.kind !== "none");
  const active = hovered ?? (defaultHovered >= 0 && !rows[defaultHovered]?.disabled ? defaultHovered : -1);
  return (
    <div
      className={`menu-card-preview ${dark ? "is-dark" : "is-light"}`}
      data-size={size}
      style={{
        background: css(c.background),
        borderColor: css(c.border),
        color: css(c.text),
      }}
      onMouseLeave={() => setHovered(null)}
    >
      {rows.map((row, i) => {
        const on = !row.disabled && active === i;
        return (
          <Fragment key={row.key}>
            {i > 0 && row.divider && (
              <div
                className="menu-card-divider"
                style={{ background: css(c.divider), margin: `${m.divider}px 0` }}
                aria-hidden
              />
            )}
            <div
              className={`menu-card-row ${on ? "on" : ""} ${row.disabled ? "disabled" : ""}`}
              style={{
                height: m.row,
                padding: `0 ${m.padX}px`,
                gap: m.iconGap,
                fontSize: m.font,
                background: on ? css(c.hover) : undefined,
                color: row.disabled ? css(c.disabled) : on ? css(c.hover_text) : css(c.text),
              }}
              onMouseEnter={() => setHovered(row.disabled ? null : i)}
            >
              {hasIcons && (
                <span
                  className="menu-card-ico"
                  style={{
                    width: m.icon,
                    height: m.icon,
                    color: row.disabled ? css(c.disabled) : css(c.icon),
                    opacity: row.disabled ? 0.45 : 1,
                  }}
                >
                  <MenuItemIcon icon={row.icon} size={m.icon} />
                </span>
              )}
              <span className="menu-card-label">{row.label}</span>
              {row.sub && (
                <svg className="menu-card-sub" width="12" height="12" viewBox="0 0 16 16" style={{ color: row.disabled ? css(c.disabled) : on ? css(c.hover_dim) : css(c.dim) }} aria-hidden>
                  <path className="ico-line" d="m6 3.5 4.5 4.5L6 12.5" />
                </svg>
              )}
            </div>
          </Fragment>
        );
      })}
    </div>
  );
}

/** 弹出菜单的样式和大小（#328）。单舞台实时预览 + 样式/大小联动。 */
export function MenuLook({ settings: s, onChange }: { settings: Settings; onChange: (f: (s: Settings) => Settings) => void }) {
  const [styles, setStyles] = useState<MenuStyle[]>([]);
  const [previewDark, setPreviewDark] = useState(() => isDarkTheme(s.theme));
  useEffect(() => {
    setPreviewDark(isDarkTheme(s.theme));
  }, [s.theme]);
  useEffect(() => {
    api.menuStyles().then((list) => setStyles(list ?? []), () => {});
  }, []);

  // 不认识的标识按第一种显示，只在用户选了别的时才改配置
  const activeStyle = styles.find((x) => x.id === s.menu_style) ?? styles[0];
  const current = activeStyle?.id;
  const size = s.menu_size ?? "standard";
  const previewColors = (activeStyle ?? DEFAULT_MENU_STYLE)[previewDark ? "dark" : "light"];

  const sampleRows: MenuPreviewRow[] = [
    { key: "copy", label: t("preset.action.edit.copy.name"), icon: { kind: "builtin", name: "copy" } },
    { key: "folder", label: t("preset.action.open.folder.name"), icon: { kind: "builtin", name: "folder" }, sub: true },
    { key: "site", label: "GitHub", icon: { kind: "site", host: "github.com", letter: "G" }, divider: true },
  ];

  return (
    <div className="ml">
      <h3>{t("ui.prefs.menu_look_title")}</h3>
      <div className={`ml-stage ${previewDark ? "preview-dark" : "preview-light"}`}>
        <div className="ml-mode" role="group" aria-label={t("ui.prefs.theme")}>
          <button
            type="button"
            aria-pressed={!previewDark}
            className={!previewDark ? "on" : ""}
            onClick={() => setPreviewDark(false)}
          >
            <GroupIcon icon="sun" size={13} />
            {t("ui.prefs.theme_light")}
          </button>
          <button
            type="button"
            aria-pressed={previewDark}
            className={previewDark ? "on" : ""}
            onClick={() => setPreviewDark(true)}
          >
            <GroupIcon icon="moon" size={13} />
            {t("ui.prefs.theme_dark")}
          </button>
        </div>
        <MenuPreviewCard colors={previewColors} size={size} rows={sampleRows} defaultHovered={1} dark={previewDark} />
      </div>

      <div className="pref-row ml-row">
        <span className="pref-label" id="pref-menu-style-label">
          {t("ui.prefs.menu_style")}
          <small>{t("ui.prefs.menu_style_help")}</small>
        </span>
        <div className="menu-styles" role="radiogroup" aria-labelledby="pref-menu-style-label">
          {styles.map((x) => {
            const c = x[previewDark ? "dark" : "light"];
            return (
              <button
                key={x.id}
                type="button"
                role="radio"
                aria-checked={x.id === current}
                className={x.id === current ? "on" : ""}
                onClick={() => onChange((v) => ({ ...v, menu_style: x.id }))}
              >
                <span className="menu-style-swatch" aria-hidden style={{ background: css(c.background), borderColor: css(c.border) }}>
                  <i style={{ background: css(c.hover) }} />
                  <b style={{ background: css(c.icon) }} />
                </span>
                {t(x.name_key as MsgKey)}
              </button>
            );
          })}
        </div>
      </div>

      <div className="pref-row ml-row">
        <span className="pref-label" id="pref-menu-size-label">
          {t("ui.prefs.menu_size")}
          <small>{t("ui.prefs.menu_size_help")}</small>
        </span>
        <div className="segmented" role="radiogroup" aria-labelledby="pref-menu-size-label">
          {(["compact", "standard", "large"] as const).map((v) => (
            <button
              key={v}
              type="button"
              role="radio"
              aria-checked={size === v}
              className={size === v ? "on" : ""}
              onClick={() => onChange((x) => ({ ...x, menu_size: v }))}
            >
              {t(`ui.prefs.menu_size_${v}`)}
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}
