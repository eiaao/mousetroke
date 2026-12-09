// 程序分组（#148）的界面部件：新建分组弹窗、图标选择、成员列表、程序页的所属分组。
import { useEffect, useMemo, useState } from "react";
import type { Config, GroupTemplate } from "../types";
import { api } from "../api";
import { displayName, t } from "../i18n";
import { isMac } from "../platform";
import { fileName } from "../gesture";
import { groupIndexOf, identityKey, isGroup, otherGroupsOf } from "../groups";
import { Modal } from "./Dialogs";
import { AppIcon, GROUP_ICON_CATEGORIES, GroupIcon, TrashIcon } from "./Icons";
import { scopeTitle } from "./Sidebar";

// ---------------------------------------------------------------- 成员显示名

const nameCache = new Map<string, string | null>();

/** 成员程序的显示名：Windows 用 exe 文件名（去掉 .exe），Mac 用访达里的名称（取不到时用 bundle id）。 */
export function useAppName(exe: string): string {
  const fallback = isMac() ? exe : fileName(exe).replace(/\.exe$/i, "");
  const [name, setName] = useState<string | null | undefined>(() => (isMac() ? nameCache.get(exe) : null));
  useEffect(() => {
    if (!isMac() || nameCache.has(exe)) return;
    let live = true;
    api.appNames([exe]).then((r) => {
      nameCache.set(exe, r[exe] ?? null);
      if (live) setName(r[exe] ?? null);
    }, () => {});
    return () => {
      live = false;
    };
  }, [exe]);
  return name || fallback;
}

function AppName({ exe }: { exe: string }) {
  return <>{useAppName(exe)}</>;
}

// ---------------------------------------------------------------- 新建分组

/** 选模板（或空白）→ 确认成员 → 创建。成员默认只勾本机找得到的。 */
export function NewGroupDialog({
  config,
  onCreate,
  onClose,
}: {
  config: Config;
  onCreate: (g: { name: string; nameKey?: string; icon: string; members: string[] }) => void;
  onClose: () => void;
}) {
  const [templates, setTemplates] = useState<GroupTemplate[] | null>(null);
  const [picked, setPicked] = useState<GroupTemplate | "blank" | null>(null);
  const [checked, setChecked] = useState<Set<string>>(new Set());
  const [name, setName] = useState("");
  const [icon, setIcon] = useState("folder");
  const [iconPicking, setIconPicking] = useState(false);
  useEffect(() => {
    api.groupTemplates().then(setTemplates, () => setTemplates([]));
  }, []);
  const existing = new Set(config.scopes.filter(isGroup).map((s) => s.name_key).filter(Boolean));
  const choose = (tp: GroupTemplate | "blank") => {
    setPicked(tp);
    if (tp === "blank") {
      setName(t("ui.groups.new_name"));
      setIcon("folder");
      setChecked(new Set());
    } else {
      setName(displayName(tp.name, tp.name_key));
      setIcon(tp.icon);
      setChecked(new Set(tp.members.filter((m) => m.installed).map((m) => m.exe)));
    }
  };

  if (picked === null) {
    return (
      <Modal title={t("ui.groups.new_title")} onClose={onClose}>
        <div className="modal-body">
          <p className="muted">{t("ui.groups.new_hint")}</p>
          <ul className="app-list group-templates">
            {templates === null && <li className="muted">{t("ui.picker.loading")}</li>}
            {templates?.map((tp) => {
              const found = tp.members.filter((m) => m.installed).length;
              return (
                <li key={tp.id}>
                  <button type="button" onClick={() => choose(tp)}>
                    <span className="app-ico app-ico-generic" style={{ width: 24, height: 24 }}><GroupIcon icon={tp.icon} size={20} /></span>
                    <strong>{displayName(tp.name, tp.name_key)}</strong>
                    <span className="muted">
                      {existing.has(tp.name_key) ? t("ui.groups.template_added") + " · " : ""}
                      {t("ui.groups.template_found", { count: found })}
                    </span>
                  </button>
                </li>
              );
            })}
            <li>
              <button type="button" onClick={() => choose("blank")}>
                <span className="app-ico app-ico-generic" style={{ width: 24, height: 24 }}><GroupIcon icon="folder" size={20} /></span>
                <strong>{t("ui.groups.blank")}</strong>
                <span className="muted">{t("ui.groups.blank_hint")}</span>
              </button>
            </li>
          </ul>
        </div>
      </Modal>
    );
  }

  const members = picked === "blank" ? [] : picked.members;
  const toggle = (exe: string) => setChecked((c) => {
    const n = new Set(c);
    if (n.has(exe)) n.delete(exe);
    else n.add(exe);
    return n;
  });
  return (
    <Modal title={t("ui.groups.new_title")} onClose={onClose}>
      <div className="modal-body">
        <div className="group-name-field">
          <span>{t("ui.groups.name_label")}</span>
          <div className="group-name-row">
            <button type="button" className="icon-cell group-new-icon" aria-label={t("ui.groups.icon_title")} data-tip={t("ui.groups.icon_title")} onClick={() => setIconPicking(true)}>
              <GroupIcon icon={icon} size={22} />
            </button>
            <input className="group-name-input" aria-label={t("ui.groups.name_label")} value={name} onChange={(e) => setName(e.target.value)} />
          </div>
        </div>
        {iconPicking && (
          <IconPicker
            value={icon}
            members={members.map((m) => m.exe).filter((e) => checked.has(e))}
            onClose={() => setIconPicking(false)}
            onPick={(k) => {
              setIcon(k);
              setIconPicking(false);
            }}
          />
        )}
        {members.length > 0 && (
          <ul className="app-list group-members-pick">
            {members.map((m) => {
              const other = groupIndexOf(config, m.exe);
              return (
                <li key={m.exe} className={m.installed ? "" : "not-installed"}>
                  <label className="group-member-check">
                    <input type="checkbox" checked={checked.has(m.exe)} onChange={() => toggle(m.exe)} />
                    <AppIcon exe={m.exe} size={20} />
                    <strong><AppName exe={m.exe} /></strong>
                    <span className="muted">
                      {other >= 0 ? t("ui.groups.in_another", { group: scopeTitle(config.scopes[other]) }) : m.installed ? "" : t("ui.groups.not_found")}
                    </span>
                  </label>
                </li>
              );
            })}
          </ul>
        )}
        {picked === "blank" && <p className="muted">{t("ui.groups.blank_members_hint")}</p>}
      </div>
      <footer className="modal-foot btn-row">
        <button type="button" className="btn" onClick={() => setPicked(null)}>{t("ui.groups.back")}</button>
        <button
          type="button"
          className="btn primary"
          disabled={!name.trim()}
          onClick={() => {
            const tp = picked === "blank" ? null : picked;
            const keepKey = tp && name === displayName(tp.name, tp.name_key);
            onCreate({ name: name.trim(), nameKey: keepKey ? tp!.name_key : undefined, icon, members: members.map((m) => m.exe).filter((e) => checked.has(e)) });
          }}
        >
          {t("ui.groups.create")}
        </button>
      </footer>
    </Modal>
  );
}

// ---------------------------------------------------------------- 图标选择

export function IconPicker({ value, members, onPick, onClose }: { value?: string; members: string[]; onPick: (icon: string) => void; onClose: () => void }) {
  return (
    <Modal title={t("ui.groups.icon_title")} onClose={onClose}>
      <div className="modal-body icon-picker-body">
        {GROUP_ICON_CATEGORIES.map((c) => (
          <div key={c.id} className="icon-cat">
            <p className="muted icon-grid-sub">{t(`ui.groups.icon_cat.${c.id}`)}</p>
            <div className="icon-grid" role="listbox" aria-label={t(`ui.groups.icon_cat.${c.id}`)}>
              {c.icons.map((k) => (
                <button key={k} type="button" role="option" aria-selected={value === k} className={`icon-cell ${value === k ? "on" : ""}`} onClick={() => onPick(k)}>
                  <GroupIcon icon={k} size={22} />
                </button>
              ))}
            </div>
          </div>
        ))}
        {members.length > 0 && (
          <>
            <p className="muted icon-grid-sub">{t("ui.groups.icon_from_app")}</p>
            <div className="icon-grid">
              {members.map((exe) => (
                <button key={exe} type="button" className={`icon-cell ${value === `app:${exe}` ? "on" : ""}`} data-tip={exe} onClick={() => onPick(`app:${exe}`)}>
                  <AppIcon exe={exe} size={22} />
                </button>
              ))}
            </div>
          </>
        )}
      </div>
    </Modal>
  );
}

// ---------------------------------------------------------------- 分组页：成员

export function GroupMembers({
  config,
  index,
  onAdd,
  onRemove,
}: {
  config: Config;
  index: number;
  onAdd: () => void;
  onRemove: (exes: string[]) => void;
}) {
  const members = config.scopes[index]?.members ?? [];
  const exes = members.map((m) => m.exe);
  const [found, setFound] = useState<Record<string, boolean>>({});
  const key = exes.join("\n");
  useEffect(() => {
    if (!exes.length) return;
    let live = true;
    api.appsInstalled(exes).then((r) => live && setFound(r), () => {});
    return () => {
      live = false;
    };
  }, [key]); // eslint-disable-line react-hooks/exhaustive-deps
  const missing = exes.filter((e) => found[e] === false);
  // 同一程序也在别的分组（手改或导入的配置）：按侧栏顺序以第一个为准
  const conflicts = useMemo(() => new Map(exes.map((e) => [e, otherGroupsOf(config, e, index)])), [config, index, key]); // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <section className="group-members" aria-label={t("ui.groups.members")}>
      <header className="group-members-head">
        <b>{t("ui.groups.members")}</b>
        <span className="muted">{t("ui.groups.members_count", { count: members.length })}</span>
        <span className="spacer" />
        {missing.length > 0 && (
          <button type="button" className="btn small subtle" onClick={() => onRemove(missing)}>
            {t("ui.groups.clear_missing", { count: missing.length })}
          </button>
        )}
        <button type="button" className="btn small" onClick={onAdd}>{t("ui.groups.add_member")}</button>
      </header>
      {members.length === 0 ? (
        <p className="muted group-members-empty">{t("ui.groups.members_empty")}</p>
      ) : (
        <ul className="group-member-list">
          {members.map((m) => {
            const others = conflicts.get(m.exe) ?? [];
            const first = Math.min(index, ...others);
            return (
              <li key={m.exe} className={found[m.exe] === false ? "not-installed" : ""}>
                <AppIcon exe={m.exe} size={20} />
                <span className="group-member-name" data-tip={m.exe}><AppName exe={m.exe} /></span>
                {found[m.exe] === false && <span className="muted">{t("ui.groups.not_found")}</span>}
                {others.length > 0 && (
                  <span className="group-member-warn">
                    {t("ui.groups.conflict", { group: scopeTitle(config.scopes[others[0]]), winner: scopeTitle(config.scopes[first]) })}
                  </span>
                )}
                <button type="button" className="btn icon subtle" aria-label={t("ui.groups.remove_member")} data-tip={t("ui.groups.remove_member")} onClick={() => onRemove([m.exe])}>
                  <TrashIcon />
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}

// ---------------------------------------------------------------- 程序页：所属分组

export function AppGroupSelect({ config, exe, onChange }: { config: Config; exe: string; onChange: (group: number) => void }) {
  const current = groupIndexOf(config, exe);
  const groups = config.scopes.map((s, i) => ({ s, i })).filter(({ s }) => isGroup(s));
  return (
    <label className="scope-prop">
      <span className="scope-prop-text">
        <b>{t("ui.groups.app_group")}</b>
        <small>{current >= 0 ? t("ui.groups.app_group_help") : t("ui.groups.app_group_none_help")}</small>
      </span>
      <select className="scope-select" value={current} onChange={(e) => onChange(Number(e.target.value))}>
        <option value={-1}>{t("ui.groups.no_group")}</option>
        {groups.map(({ s, i }) => (
          <option key={s.id} value={i}>{scopeTitle(s)}</option>
        ))}
      </select>
    </label>
  );
}

/** 程序作用域对应的分组名（侧栏小标签用）。 */
export function appGroupName(config: Config, exe: string | undefined): string | null {
  if (!exe) return null;
  const i = groupIndexOf(config, exe);
  return i >= 0 ? scopeTitle(config.scopes[i]) : null;
}


// ---------------------------------------------------------------- 删除分组确认

/** 分组里有手势时，删除前确认：说明会删掉多少手势，并列出受影响的组内程序。 */
export function DeleteGroupDialog({ config, index, onConfirm, onClose }: { config: Config; index: number; onConfirm: () => void; onClose: () => void }) {
  const group = config.scopes[index];
  const members = group?.members ?? [];
  const own = (exe: string) => config.scopes.some((s) => s.kind === "app" && !!s.app && identityKey(s.app.exe) === identityKey(exe));
  return (
    <Modal title={t("ui.groups.delete_title", { name: scopeTitle(group) })} onClose={onClose}>
      <div className="modal-body">
        <p>{t("ui.groups.delete_gestures", { count: group.bindings.length })}</p>
        {members.length > 0 && (
          <>
            <p className="muted">{t("ui.groups.delete_members", { count: members.length })}</p>
            <ul className="group-member-list delete-group-members">
              {members.map((m) => (
                <li key={m.exe}>
                  <AppIcon exe={m.exe} size={20} />
                  <span className="group-member-name" data-tip={m.exe}><AppName exe={m.exe} /></span>
                  {own(m.exe) && <span className="muted">{t("ui.groups.delete_has_own")}</span>}
                </li>
              ))}
            </ul>
          </>
        )}
      </div>
      <footer className="modal-foot btn-row">
        <button type="button" className="btn" onClick={onClose}>{t("common.cancel")}</button>
        <button type="button" className="btn danger" onClick={onConfirm}>{t("ui.groups.delete")}</button>
      </footer>
    </Modal>
  );
}
