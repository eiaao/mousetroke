// 程序分组（#148）的界面部件：新建分组弹窗、图标选择、成员列表、程序页的所属分组。
import { useEffect, useMemo, useRef, useState } from "react";
import type { Config, GroupTemplate, Scope } from "../types";
import { api } from "../api";
import { displayName, t } from "../i18n";
import { appsHaveNames } from "../platform";
import { fileName } from "../gesture";
import { groupIndexOf, identityKey, isGroup, otherGroupsOf, shownTemplates } from "../groups";
import { appScopeIndex } from "../sidebarTree";
import { Modal } from "./Dialogs";
import { AppIcon, GROUP_ICON_CATEGORIES, GroupIcon, NavIcon, TrashIcon } from "./Icons";
import { ICON_ACCEPT, IconCropper, loadImage } from "./IconCropper";
import { ICON_DATA_PREFIX } from "../iconCrop";
import { scopeTitle } from "./Sidebar";
import { InfoTip } from "./Tip";

// ---------------------------------------------------------------- 成员显示名

const nameCache = new Map<string, string | null>();

/** 已取到的显示名（Mac 访达名称、Linux .desktop 名称）；还没取过或取不到时为空。 */
export function cachedAppName(exe: string): string | undefined {
  return nameCache.get(exe) ?? undefined;
}

/** 成员程序的显示名：Windows 用 exe 文件名（去掉 .exe），Mac 用访达里的名称，Linux 用 .desktop 里的名称（取不到时用标识）。 */
export function useAppName(exe: string): string {
  const fallback = appsHaveNames() ? exe : fileName(exe).replace(/\.exe$/i, "");
  const [name, setName] = useState<string | null | undefined>(() => (appsHaveNames() ? nameCache.get(exe) : null));
  useEffect(() => {
    if (!appsHaveNames() || nameCache.has(exe)) return;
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

/**
 * 搜索用：一次取齐这些程序的显示名（Mac 访达名称、Linux .desktop 名称），让没展开过的分组里的程序也能按名称搜到。
 * 返回值在取到新名称后变化，用来触发重新过滤。Windows 显示名就是文件名，不用取。
 */
export function useAppNames(exes: string[], enabled: boolean): number {
  const [tick, setTick] = useState(0);
  const key = exes.join("\n");
  useEffect(() => {
    if (!enabled || !appsHaveNames()) return;
    const todo = exes.filter((e) => !nameCache.has(e));
    if (!todo.length) return;
    let live = true;
    api.appNames(todo).then((r) => {
      for (const e of todo) nameCache.set(e, r[e] ?? null);
      if (live) setTick((n) => n + 1);
    }, () => {});
    return () => {
      live = false;
    };
  }, [key, enabled]); // eslint-disable-line react-hooks/exhaustive-deps
  return tick;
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
  const shown = useMemo(() => shownTemplates(templates ?? [], config), [templates, config]);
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
        <div className="modal-body group-templates-body">
          <p className="muted">{t("ui.groups.new_hint")}</p>
          <ul className="app-list group-templates">
            <li>
              <button type="button" onClick={() => choose("blank")}>
                <span className="app-ico app-ico-generic" style={{ width: 24, height: 24 }}><GroupIcon icon="folder" size={20} /></span>
                <strong>{t("ui.groups.blank")}</strong>
                <span className="muted">{t("ui.groups.blank_hint")}</span>
              </button>
            </li>
            {templates === null && <li className="muted">{t("ui.picker.loading")}</li>}
            {shown.length > 0 && (
              <li className="app-group">
                <span>{t("ui.groups.recommended")}</span>
                <span className="muted">{t("ui.groups.recommended_hint")}</span>
              </li>
            )}
            {shown.map(({ template: tp, found, added }) => (
              <li key={tp.id}>
                <button type="button" onClick={() => choose(tp)}>
                  <span className="app-ico app-ico-generic" style={{ width: 24, height: 24 }}><GroupIcon icon={tp.icon} size={20} /></span>
                  <strong>{displayName(tp.name, tp.name_key)}</strong>
                  <span className="muted">
                    {added ? t("ui.groups.template_added") + " · " : ""}
                    {t("ui.groups.template_found", { count: found })}
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </div>
      </Modal>
    );
  }

  // 本机未检测到的不列出、也不加入：装了以后可以再从分组页添加
  const members = picked === "blank" ? [] : picked.members.filter((m) => m.installed);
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
                <li key={m.exe}>
                  <label className="group-member-check">
                    <input type="checkbox" checked={checked.has(m.exe)} onChange={() => toggle(m.exe)} />
                    <AppIcon exe={m.exe} size={20} />
                    <strong><AppName exe={m.exe} /></strong>
                    <span className="muted">
                      {other >= 0 ? t("ui.groups.in_another", { group: scopeTitle(config.scopes[other]) }) : ""}
                    </span>
                  </label>
                </li>
              );
            })}
          </ul>
        )}
        {members.length === 0 && <p className="muted">{t("ui.groups.blank_members_hint")}</p>}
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

export function IconPicker({ value, members: all, onPick, onClose }: { value?: string; members: string[]; onPick: (icon: string) => void; onClose: () => void }) {
  const { shown: members } = useShownMembers(all);
  // 上传自己的图片（#193）：选文件 → 裁剪 → 存成 PNG 图片数据
  const file = useRef<HTMLInputElement>(null);
  const [image, setImage] = useState<{ img: HTMLImageElement; w: number; h: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const choose = () => file.current?.click();
  const fileInput = (
    <input ref={file} type="file" accept={ICON_ACCEPT} hidden onChange={(e) => {
      const f = e.target.files?.[0];
      e.target.value = "";
      if (!f) return;
      setError(null);
      loadImage(f).then(setImage, (err: Error) => setError(err.message));
    }} />
  );
  if (image) {
    return (
      <Modal title={t("ui.groups.icon_crop_title")} onClose={onClose} onEscape={() => (setImage(null), true)}>
        {fileInput}
        <IconCropper key={image.img.src} {...image} onDone={onPick} onRechoose={choose} onCancel={() => setImage(null)} />
      </Modal>
    );
  }
  const custom = value?.startsWith(ICON_DATA_PREFIX) ? value : null;
  return (
    <Modal title={t("ui.groups.icon_title")} onClose={onClose}>
      <div className="modal-body icon-picker-body">
        <div className="icon-cat">
          <p className="muted icon-grid-sub">{t("ui.groups.icon_custom")}</p>
          <div className="icon-grid">
            {custom && (
              <button type="button" role="option" aria-selected className="icon-cell on" onClick={() => onPick(custom)}>
                <GroupIcon icon={custom} size={22} />
              </button>
            )}
            <button type="button" className="icon-cell icon-upload" aria-label={t("ui.groups.icon_upload")} data-tip={t("ui.groups.icon_upload")} onClick={choose}>
              <NavIcon kind="add" />
            </button>
          </div>
          {error && <p className="field-warn" role="alert">{error}</p>}
          {fileInput}
        </div>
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
                <button key={exe} type="button" className={`icon-cell ${value === `app:${exe}` ? "on" : ""}`} aria-label={exe} data-tip={exe} onClick={() => onPick(`app:${exe}`)}>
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

let templateKeys: Promise<Set<string>> | null = null;
let templateKeysDone: Set<string> | null = null;
/**
 * 检测到已安装的程序，各处共用：侧栏和分组页同一份，切换页面不用重新等待；任何一处检测到都通知其余各处。
 * 只记“已安装”：没检测到的每次重新检测，免得程序后来装上或启动了，还按旧结果提示清除。
 */
const installedCache = new Set<string>();
const installedListeners = new Set<(found: Record<string, boolean>) => void>();

/** 所有内置模板成员的 identityKey（只取一次；没有成员要判断时不取）。 */
function useTemplateKeys(needed: boolean): Set<string> | null {
  const [keys, setKeys] = useState<Set<string> | null>(templateKeysDone);
  useEffect(() => {
    if (!needed || keys) return;
    templateKeys ??= api.groupTemplates().then(
      (ts) => (templateKeysDone = new Set((ts ?? []).flatMap((tp) => tp.members.map((m) => identityKey(m.exe))))),
      () => (templateKeysDone = new Set<string>()),
    );
    let live = true;
    templateKeys.then((k) => live && setKeys(k));
    return () => {
      live = false;
    };
  }, [needed]); // eslint-disable-line react-hooks/exhaustive-deps
  return needed ? keys : EMPTY;
}

const EMPTY = new Set<string>();

/**
 * 分组里要列出的成员。模板带来的成员（默认分组、按模板新建的）本机没装就不列出，装了以后自动生效；
 * 用户自己加的程序即使检测不到（便携版没在运行）也照常列出，以便查看和移除。
 * 模板成员在检测出已安装之前不列出，避免未安装的闪一下；增删成员时其余行不跟着重排。
 * 给出 scopes 时，单独设置过手势的程序（如导入的）即使本机没装也列出，与侧栏把它挂在分组下一致。
 */
export function useShownMembers(exes: string[], scopes: Scope[] = []) {
  const [found, setFound] = useState<Record<string, boolean>>(() => Object.fromEntries([...installedCache].map((e) => [e, true])));
  const tplKeys = useTemplateKeys(exes.length > 0);
  const key = exes.join("\n");
  useEffect(() => {
    const onFound = (r: Record<string, boolean>) => setFound((f) => ({ ...f, ...r }));
    installedListeners.add(onFound);
    return () => void installedListeners.delete(onFound);
  }, []);
  useEffect(() => {
    if (!exes.length) return;
    let live = true;
    api.appsInstalled(exes).then((r) => {
      if (!live) return;
      setFound((f) => ({ ...f, ...r }));
      const hits = Object.fromEntries(Object.entries(r).filter(([e, ok]) => ok && !installedCache.has(e)));
      Object.keys(hits).forEach((e) => installedCache.add(e));
      if (Object.keys(hits).length) installedListeners.forEach((l) => l(hits));
    }, () => {});
    return () => {
      live = false;
    };
  }, [key]); // eslint-disable-line react-hooks/exhaustive-deps
  const ready = tplKeys !== null;
  const shown = ready ? exes.filter((e) => found[e] || !tplKeys.has(identityKey(e)) || appScopeIndex({ scopes }, e) >= 0) : [];
  return { shown, found, ready };
}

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
  const exes = (config.scopes[index]?.members ?? []).map((m) => m.exe);
  const key = exes.join("\n");
  const { shown, found, ready } = useShownMembers(exes, config.scopes);
  const members = shown.map((exe) => ({ exe }));
  const missing = shown.filter((e) => found[e] === false);
  // 同一程序也在别的分组（手改或导入的配置）：按侧栏顺序以第一个为准
  const conflicts = useMemo(() => new Map(exes.map((e) => [e, otherGroupsOf(config, e, index)])), [config, index, key]); // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <section className="group-members" aria-label={t("ui.groups.members")}>
      <header className="group-members-head">
        <b>{t("ui.groups.members")}</b>
        {ready && <span className="muted">{t("ui.groups.members_count", { count: members.length })}</span>}
        <span className="spacer" />
        {missing.length > 0 && (
          <button type="button" className="btn small subtle" onClick={() => onRemove(missing)}>
            {t("ui.groups.clear_missing", { count: missing.length })}
          </button>
        )}
        <button type="button" className="btn small" onClick={onAdd}>{t("ui.groups.add_member")}</button>
      </header>
      {!ready ? null : members.length === 0 ? (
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
        <b>
          {t("ui.groups.app_group")}
          <InfoTip text={current >= 0 ? t("ui.groups.app_group_help") : t("ui.groups.app_group_none_help")} />
        </b>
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
  const { shown: members } = useShownMembers((group?.members ?? []).map((m) => m.exe), config.scopes);
  const own = (exe: string) => config.scopes.some((s) => s.kind === "app" && !!s.app && identityKey(s.app.exe) === identityKey(exe));
  return (
    <Modal title={t("ui.groups.delete_title", { name: scopeTitle(group) })} onClose={onClose}>
      <div className="modal-body">
        <p>{t("ui.groups.delete_gestures", { count: group.bindings.length })}</p>
        {members.length > 0 && (
          <>
            <p className="muted">{t("ui.groups.delete_members", { count: members.length })}</p>
            <ul className="group-member-list delete-group-members">
              {members.map((exe) => (
                <li key={exe}>
                  <AppIcon exe={exe} size={20} />
                  <span className="group-member-name" data-tip={exe}><AppName exe={exe} /></span>
                  {own(exe) && <span className="muted">{t("ui.groups.delete_has_own")}</span>}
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
