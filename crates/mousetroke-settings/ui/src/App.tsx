import { initPlatform, primaryModifier, appIdentity, appsHaveNames, isMac } from "./platform";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import type { Action, Binding, Config, EngineStatus, ImportPlan, InitState, Scope, Step } from "./types";
import { api, errText } from "./api";
import { initActionCatalog } from "./actions";
import { actionSummary, conflicts, decompose, fileName, gestureName, ignoreKeyConflicts, keyseqToCaps, newBinding, nowSeconds, uid, untouchedNew } from "./gesture";
import { displayName, initLang, t, useLang } from "./i18n";
import { updateBinding, updateScope, useConfigStore } from "./store";
import { useSiteIconSync } from "./siteIcons";
import { downloadIsFresh, type DownloadSent } from "./sync";
import { presetDefinition, presetName } from "./actions";
import {
  addGesture, applyImportPlan, assignGesture, canAdopt, categoryOf, deepEqual, deleteGesture, detach, gestureById, gestureUses, gesturesOf,
  keepChangeHere, link, promote, renameGesture, setBindingPattern, setGesturePattern, type BindingRef, type GroupChoice,
} from "./library";
import { GestureDetail, GestureLibrary, conflictLines, placeText, type LibraryFilter, type LibraryTab } from "./components/GestureLibrary";
import { GesturePicker } from "./components/GesturePicker";
import { ImportWizard } from "./components/ImportWizard";
import { Sidebar, scopeTitle, type NavCommand, type View } from "./components/Sidebar";
import { StatsPage } from "./components/StatsPage";
import { Labs } from "./components/Labs";
import { BindingList, type ListFilter, type ListTab } from "./components/BindingList";
import { Editor } from "./components/Editor";
import { TransferDialog } from "./components/TransferDialog";
import { transferBinding, transferTargets, type ConflictChoice, type TransferMode } from "./transfer";
import { moveItem } from "./listOrder";
import { Prefs } from "./components/Prefs";
import { AppPicker, DataPage, Toast, type ToastExtra } from "./components/Dialogs";
import { NavIcon } from "./components/Icons";
import { AppGroupSelect, DeleteGroupDialog, GroupMembers, IconPicker, NewGroupDialog, cachedAppName } from "./components/Groups";
import { addMembers, groupIndexOf, newGroupScope, removeMembers, setAppGroup } from "./groups";
import { appScopeIndex, memberFallbackName } from "./sidebarTree";
import { setGroupOrder, setOrder } from "./sidebarDrag";
import { TipLayer } from "./components/Tip";
import { Guide, guideUnseen, permissionsReady } from "./components/Guide";
import { About } from "./components/About";
import { ignoreUpdateVersion, refreshUpdateHint, useUpdateHint } from "./updateHint";
import { initPinyin } from "./pinyin";

export function App() {
  const [init, setInit] = useState<InitState | null>(null);
  const [fatal, setFatal] = useState<string | null>(null);

  useEffect(() => {
    api.initState().then(
      (s) => {
        initPlatform(s.platform ?? "windows");
        initActionCatalog(s.actionCatalog);
        document.documentElement.dataset.platform = s.platform ?? "windows";
        applyTheme(s.config.settings.theme);
        initLang({ setting: s.config.settings.language, systemLangs: s.systemLangs });
        setInit(s);
        // 读音表约 450KB，不放进启动数据；拿不到时搜索只按文字匹配
        api.pinyinTable().then(initPinyin, (e) => console.error("pinyin_table", e));
      },
      (e) => setFatal(errText(e)),
    );
  }, []);

  // 首帧渲染后再显示窗口，避免白屏闪烁
  useEffect(() => {
    if (init || fatal) requestAnimationFrame(async () => {
      const w = getCurrentWindow();
      await w.show();
      // 用手势打开时引擎不在前台，只 show 会被压在当前窗口后面（#298）
      await w.setFocus();
    });
  }, [init, fatal]);

  if (fatal) return <div className="fatal">{t("ui.app.fatal", { error: fatal })}</div>;
  if (!init) return null;
  return <Main init={init} />;
}

function applyTheme(theme: "system" | "light" | "dark" | undefined) {
  const explicit = theme === "light" || theme === "dark" ? theme : null;
  if (explicit) document.documentElement.dataset.theme = explicit;
  else delete document.documentElement.dataset.theme;
  getCurrentWindow().setTheme(explicit).catch(() => {});
}

type SaveState = "idle" | "saving" | "saved" | "error" | "incomplete";

/** 尚未录完的笔画留在编辑状态，不能触发自动保存或关闭时写盘（手势库条目同样检查）。 */
function hasIncompleteStroke(config: Config): boolean {
  const incomplete = (pattern: Step[]) => pattern.some((s) => (s.type === "shape" && s.templates.length === 0) || (s.type === "trace" && s.points.length < 4));
  return config.scopes.some((s) => s.bindings.some((b) => incomplete(b.pattern))) || gesturesOf(config).some((g) => incomplete(g.pattern));
}

const GESTURES_SEEN_KEY = "mousetroke.gestures.seen";
function gesturesSeen(): boolean {
  try {
    return localStorage.getItem(GESTURES_SEEN_KEY) === "1";
  } catch {
    return true;
  }
}
function markGesturesSeen() {
  try {
    localStorage.setItem(GESTURES_SEEN_KEY, "1");
  } catch {
    // 无痕/受限存储：只影响"新"标记
  }
}

interface ToastMsg {
  id: number;
  text: string;
  action?: string;
  onAction?: () => void;
  extra?: ToastExtra;
  /** 带撤销的提示出现时的配置版本；之后再有修改，撤销就不再对应这次操作。 */
  rev?: number;
}

/** 分组里还没单独设置的程序第一次写进配置时用的程序项。 */
function memberScopeOf(exe: string, id: string): Scope {
  return { id, name: cachedAppName(exe) || memberFallbackName(exe), kind: "app", app: { exe: appIdentity(exe), regex: false }, bindings: [] };
}

function Main({ init }: { init: InitState }) {
  const store = useConfigStore(init.config);
  const { config, edit } = store;
  useSiteIconSync(config);
  // 快捷键撤销／重做后，页面和选中项跟着原来的作用域和手势走（#170）：
  // 调整顺序后撤销，按位置会选到别的手势；组内程序第一次修改后撤销，按位置会落到别的作用域上。
  // 提示条里的“撤销”自己指定撤销后的页面和选中，直接调 store.undo，不走这里
  type Follow = { scope?: string; exe?: string; sel?: string };
  const here = useRef<Follow>({});
  const follow = useRef<Follow | null>(null);
  // 更新对话框打开期间整个界面不可操作（根节点 inert，使用引导也这样，所以两者都挂在 body 上）：改了配置会丢，离开关于页对话框会消失。
  // inert 管不到窗口级的快捷键和拖入，它们另外看这个标记
  const [updateDialog, setUpdateDialog] = useState(false);
  const updateDialogRef = useRef(updateDialog);
  updateDialogRef.current = updateDialog;
  // 导航请求单调序号：慢速异步回复（如 show-settings 的权限探测）不能盖过后发的新操作。
  const navGen = useRef(0);
  // 更新锁定期间收到的权限直达请求先暂存，解除锁定后再消费。
  const pendingPermissions = useRef(false);
  const wasUpdating = useRef(false);
  // 没有可撤销／重做的内容时不记，否则会留到下一次修改时把页面拉回去
  const undo = useCallback(() => {
    if (store.canUndo) follow.current = here.current;
    store.undo();
  }, [store.undo, store.canUndo]); // eslint-disable-line react-hooks/exhaustive-deps
  const redo = useCallback(() => {
    if (store.canRedo) follow.current = here.current;
    store.redo();
  }, [store.redo, store.canRedo]); // eslint-disable-line react-hooks/exhaustive-deps
  const configRef = useRef(config);
  configRef.current = config;
  // 语言订阅放在根组件：切换语言时整棵树重渲染（t() 在渲染期取词条）
  const [lang] = useLang();
  useEffect(() => applyTheme(config.settings.theme), [config.settings.theme]);
  const updateHint = useUpdateHint();
  // 启动时读一次本地记录的新版本提示
  useEffect(() => { refreshUpdateHint(); }, []);
  const globalIdx = Math.max(0, config.scopes.findIndex((s) => s.kind === "global"));
  const [view, setView] = useState<View>(init.about ? { kind: "about" } : init.openPermissions ? { kind: "prefs" } : { kind: "scope", index: globalIdx });
  const [permissionsFocus, setPermissionsFocus] = useState(() => (init.openPermissions ? 1 : 0));
  // 再次打开设置（如托盘「关于」）时由后端推送，不再轮询
  useEffect(() => {
    const off = listen("show-about", () => {
      navGen.current += 1;
      api.takeAboutRequest().catch(() => {});
      if (!updateDialogRef.current) setView({ kind: "about" });
    });
    return () => void off.then((f) => f());
  }, []);
  // 单击只选中；双击、Enter、编辑按钮才打开编辑面板（#164）。取消选中时面板一并关闭。
  const [selected, setSelectedRaw] = useState<number | null>(null);
  const [editorOpen, setEditorOpen] = useState(false);
  const setSelected = (i: number | null) => {
    setSelectedRaw(i);
    if (i == null) setEditorOpen(false);
  };
  const openBinding = (i: number) => {
    setSelectedRaw(i);
    setEditorOpen(true);
  };
  // 按作用域 id 与绑定 uiId 记住来源：对话框打开期间撤销会改变下标
  const [transferRef, setTransferRef] = useState<{ scopeId: string; uiId: string } | null>(null);
  const [transferAddingApp, setTransferAddingApp] = useState(false);
  // 手势库：选中的手势（"new" = 新建）、分类与筛选、弹窗
  const [libSelected, setLibSelected] = useState<string | null>(null);
  const [libTab, setLibTab] = useState<LibraryTab>("gesture");
  const [libFilter, setLibFilter] = useState<LibraryFilter>("all");
  const [seen, setSeen] = useState(gesturesSeen);
  const [wizard, setWizard] = useState(false);
  const [gesturePicker, setGesturePicker] = useState(false);
  const [assignScope, setAssignScope] = useState<number | null>(null);
  // 「在其他程序中使用」：打开该手势详情时直接弹出程序选择
  const [assignFor, setAssignFor] = useState<string | null>(null);
  const [pendingAssign, setPendingAssign] = useState(false);
  const [autoPickKey, setAutoPickKey] = useState<string | null>(null);
  // 分类与筛选跨作用域保留（切到某个程序时仍停在「触发角」）
  const [listTab, setListTab] = useState<ListTab>("gesture");
  const [listFilter, setListFilter] = useState<ListFilter>("all");
  const [engine, setEngine] = useState<EngineStatus>(init.engine);
  const [saveState, setSaveState] = useState<SaveState>("idle");
  const [toast, setToast] = useState<ToastMsg | null>(null);
  /** 刚在「在其他程序中使用」里新建的绑定（手势详情里高亮这一行）。 */
  const [justAssigned, setJustAssigned] = useState<string | null>(null);
  useEffect(() => {
    if (!justAssigned) return;
    const timer = setTimeout(() => setJustAssigned(null), 2500);
    return () => clearTimeout(timer);
  }, [justAssigned]);
  const [picking, setPicking] = useState(false);
  // 程序分组（#148）：新建分组弹窗、图标选择、给分组添加成员（分组的位置）
  const [newGroup, setNewGroup] = useState(false);
  const [iconPicking, setIconPicking] = useState(false);
  const [memberPicking, setMemberPicking] = useState<number | null>(null);
  const [confirmDeleteGroup, setConfirmDeleteGroup] = useState(false);
  const [loadError, setLoadError] = useState(init.loadError);
  const [recovering, setRecovering] = useState(false);
  const [setup, setSetup] = useState(() => !init.openPermissions && isMac() && (!!init.setup || !!init.permissions && !permissionsReady(init.permissions)));
  const [guide, setGuide] = useState(() => !init.openPermissions && (guideUnseen() || (isMac() && (!!init.setup || !!init.permissions && !permissionsReady(init.permissions)))));
  const [guideRequest, setGuideRequest] = useState(0);
  const guideOpen = useRef(guide);
  guideOpen.current = guide;
  const openPermissions = useCallback(() => {
    if (updateDialogRef.current) {
      pendingPermissions.current = true;
      return;
    }
    pendingPermissions.current = false;
    setView({ kind: "prefs" });
    setPermissionsFocus((n) => n + 1);
    if (guideOpen.current) {
      guideOpen.current = false;
      setGuide(false);
      setSetup(false);
    }
  }, []);
  useEffect(() => {
    if (updateDialog) {
      wasUpdating.current = true;
      return;
    }
    if (!wasUpdating.current) return;
    wasUpdating.current = false;
    if (pendingPermissions.current) {
      pendingPermissions.current = false;
      navGen.current += 1;
      openPermissions();
      return;
    }
    // 对话框关闭、界面恢复后，把焦点放回版本这一行
    document.querySelector<HTMLElement>(".update-check")?.focus();
  }, [updateDialog, openPermissions]);
  useEffect(() => {
    if (!isMac()) return;
    // 先订阅再消费暂存请求，覆盖 init_state 返回到 React 订阅之间的启动竞态。
    let disposed = false;
    const openSetup = () => {
      if (disposed || updateDialogRef.current) return;
      guideOpen.current = true;
      setSetup(true);
      setGuide(true);
      setGuideRequest((n) => n + 1);
    };
    const consumeSetup = () => {
      if (disposed) return;
      const gen = ++navGen.current;
      api.takeSetupRequest().then((requested) => {
        if (disposed || gen !== navGen.current || !requested) return;
        openSetup();
      }).catch(() => {});
    };
    const consumePermissions = () => {
      if (disposed) return;
      const gen = ++navGen.current;
      api.takePermissionsRequest().then((requested) => {
        if (disposed || gen !== navGen.current || !requested) return;
        openPermissions();
      }).catch(() => {});
    };
    const off = listen("show-setup", consumeSetup);
    const offPermissions = listen("show-permissions", consumePermissions);
    const offSettings = listen("show-settings", () => {
      if (disposed) return;
      const gen = ++navGen.current;
      api.getPermissions().then((status) => {
        if (disposed || gen !== navGen.current || updateDialogRef.current) return;
        if (!guideOpen.current && !permissionsReady(status)) openSetup();
      }).catch(() => {});
    });
    Promise.all([off, offPermissions, offSettings]).then(() => {
      if (disposed) return;
      const initGen = navGen.current;
      api.takeSetupRequest().then((requested) => {
        if (disposed || navGen.current !== initGen || !requested) return;
        openSetup();
      }).catch(() => {});
      api.takePermissionsRequest().then((requested) => {
        if (disposed || navGen.current !== initGen || !requested) return;
        openPermissions();
      }).catch(() => {});
    }).catch(() => {});
    return () => {
      disposed = true;
      void off.then((f) => f());
      void offPermissions.then((f) => f());
      void offSettings.then((f) => f());
    };
  }, [openPermissions]);

  const notify = useCallback((text: string, action?: string, onAction?: () => void, extra?: ToastExtra) => setToast({ id: Date.now(), text, action, onAction, extra }), []);
  // 提示条上的"撤销"只撤销它报告的那次操作：记下出现时的版本，之后有任何修改（含 Ctrl+Z）就收起提示，
  // 避免点撤销却撤掉了后来的修改。连续撤销仍可用 Ctrl+Z。
  useEffect(() => {
    setToast((t) => {
      if (!t?.action) return t;
      if (t.rev === undefined) return { ...t, rev: store.revision };
      // 恢复默认配置等会清空撤销记录而不改版本：此时撤销已无对象，同样收起
      return t.rev === store.revision && store.canUndo ? t : null;
    });
  }, [toast?.id, store.revision, store.canUndo]);

  // ---- 手势库引用的兜底提示：加载时（手改配置）与编辑时（界面漏改）
  useEffect(() => {
    if (init.detachedGestureRefs) notify(t("ui.gestures.detached", { count: init.detachedGestureRefs }));
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
  const lastRepairs = useRef(store.repairs);
  useEffect(() => {
    if (store.repairs > lastRepairs.current) notify(t("ui.gestures.repaired", { count: store.repairs - lastRepairs.current }));
    lastRepairs.current = store.repairs;
  }, [store.repairs, notify]);

  // ---- 语言变化 → 后端窗口标题与少量原生文字跟着换；动作目录的默认值（搜索引擎）也按新语言重取
  useEffect(() => {
    api.setUiLang(lang).catch(() => {});
    api.actionCatalog().then(initActionCatalog).catch(() => {});
  }, [lang]);

  // ---- 自动保存（防抖；引擎约 1 秒内热加载）
  const lastSaved = useRef(store.revision);
  // 从磁盘重新载入的那次改动本来就和磁盘一致，不再写回（否则引擎又热加载、弹“配置已更新”）
  const reloaded = useRef(false);
  useEffect(() => {
    if (reloaded.current) {
      reloaded.current = false;
      lastSaved.current = store.revision;
      return;
    }
    if (loadError || store.revision === lastSaved.current) return;
    if (hasIncompleteStroke(config)) {
      setSaveState("incomplete");
      return;
    }
    setSaveState("saving");
    const t0 = setTimeout(async () => {
      try {
        await api.saveConfig(config);
        lastSaved.current = store.revision;
        setSaveState("saved");
        setLoadError(null);
      } catch (e) {
        setSaveState("error");
        notify(t("ui.app.save_failed", { error: errText(e) }));
      }
    }, 350);
    return () => clearTimeout(t0);
  }, [store.revision, config, notify, loadError]);

  // ---- 引擎也会改配置（用手势在某程序里禁用手势，#162）：窗口回到前台时重新载入，免得下次保存把它覆盖
  useEffect(() => {
    const onFocus = () =>
      api.reloadIfChanged().then((c) => {
        if (!c) return;
        reloaded.current = true;
        store.load(c, true);
        setLoadError(null); // 外面修好了损坏的配置：解除保存锁定
        notify(t("ui.app.reloaded"));
      }, () => {});
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [store.load, notify]); // eslint-disable-line react-hooks/exhaustive-deps

  // ---- 应用内更新前：防抖中尚未写盘的修改先存掉；存不了就不开始，免得重启后丢失
  const saveBeforeUpdate = async () => {
    if (loadError || store.revision === lastSaved.current) return true;
    if (hasIncompleteStroke(config)) {
      notify(t("ui.update.need_finish"));
      return false;
    }
    try {
      await api.saveConfig(config);
      lastSaved.current = store.revision;
      setSaveState("saved");
      return true;
    } catch (e) {
      setSaveState("error");
      notify(t("ui.app.save_failed", { error: errText(e) }));
      return false;
    }
  };
  useEffect(() => {
    if (init.updated) notify(t("ui.update.done", { version: init.updated }));
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  // ---- 关闭窗口前（含托盘「退出」）把防抖中尚未写盘的修改存掉
  const pending = useRef({ config, revision: store.revision, loadError });
  pending.current = { config, revision: store.revision, loadError };
  useEffect(() => {
    const off = getCurrentWindow().onCloseRequested(async () => {
      // 正在更新：先取消并等清理完；已经在安装时等它做完，由更新流程重启
      await api.cancelUpdate().catch(() => {});
      if (!pending.current.loadError && pending.current.revision !== lastSaved.current && !hasIncompleteStroke(pending.current.config)) {
        await api.saveConfig(pending.current.config).catch(() => {});
      }
    });
    return () => void off.then((f) => f());
  }, []);

  // ---- 引擎状态轮询
  useEffect(() => {
    // 窗口隐藏时不轮询；状态未变时保持同一对象，避免整棵树每 3 秒重渲染
    const t0 = setInterval(() => {
      if (document.hidden) return;
      // 引擎在窗口打开期间发现的新版本也要及时显示（只读本地文件）
      refreshUpdateHint();
      api.engineStatus().then(
        (next) => setEngine((prev) => (prev.running === next.running && prev.autostart === next.autostart && prev.exeFound === next.exeFound ? prev : next)),
        () => {},
      );
    }, 3000);
    return () => clearInterval(t0);
  }, []);

  // ---- 全局快捷键：撤销/重做（文本框内交给原生）、Esc 关闭编辑面板
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (updateDialogRef.current) return;
      const el = e.target as HTMLElement;
      const typing = el.tagName === "INPUT" || el.tagName === "TEXTAREA";
      if (primaryModifier(e) && !typing) {
        const k = e.key.toLowerCase();
        if (k === "z" && !e.shiftKey) (e.preventDefault(), undo());
        else if (k === "y" || (k === "z" && e.shiftKey)) (e.preventDefault(), redo());
      }
      if (e.key === "Escape" && !typing && selected != null) {
        if (editorOpen) setEditorOpen(false);
        else setSelected(null);
      }
      if (e.key === "Escape" && !typing && libSelected != null) setLibSelected(null);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [undo, redo, selected, editorOpen, libSelected]);

  // 来源手势被撤销删除后关闭复制／移动对话框
  useEffect(() => {
    if (!transferRef) return;
    const s = config.scopes.find((x) => x.id === transferRef.scopeId);
    if (!s?.bindings.some((b) => b.uiId === transferRef.uiId)) setTransferRef(null);
  }, [config, transferRef]);

  // 浮動編輯器：點擊其餘介面時收起；清單項目與其他浮動介面保留各自的互動。
  useEffect(() => {
    if (selected == null && libSelected == null) return;
    const onMouseDown = (e: MouseEvent) => {
      if (!(e.target instanceof Element) || e.target.closest(".editor, .modal-backdrop, .popover, .toast, [role='option']")) return;
      // 正在列表里改名：先提交名字，免得刚新建的手势被当成没改过的丢掉
      const active = document.activeElement;
      if (active instanceof HTMLElement && active.classList.contains("nav-rename")) active.blur();
      if (selected != null) setSelected(null);
      if (libSelected != null) setLibSelected(null);
    };
    document.addEventListener("mousedown", onMouseDown);
    return () => document.removeEventListener("mousedown", onMouseDown);
  }, [selected, libSelected]);

  // 分组里还没有单独设置的程序（#170）：先用临时的程序作用域显示，第一次修改时才写进配置
  const memberExe = view.kind === "member" ? view.exe : null;
  const memberId = useMemo(() => uid(), [memberExe]); // eslint-disable-line react-hooks/exhaustive-deps
  const memberScope = useMemo<Scope | undefined>(() => (memberExe ? memberScopeOf(memberExe, memberId) : undefined), [memberExe, memberId]);
  /** 成员视图下先补上程序作用域（放在最后），其余视图原样返回。 */
  const withMemberScope = (c: Config): Config => (memberScope && appScopeIndex(c, memberScope.app!.exe) < 0 ? { ...c, scopes: [...c.scopes, memberScope] } : c);
  // 写进配置后切到真正的程序页；不再是任何分组的成员时（移出、撤销）回到所有程序
  useEffect(() => {
    if (!memberExe) return;
    const i = appScopeIndex(config, memberExe);
    if (i >= 0) setView({ kind: "scope", index: i });
    else if (groupIndexOf(config, memberExe) < 0) {
      setView({ kind: "scope", index: globalIdx });
      setSelected(null);
    }
  }, [config, memberExe, globalIdx]);

  // 撤销可能删掉当前作用域/绑定：纠正越界的选择
  // 成员视图刚写进配置、还没切到程序页的那一帧，直接用配置里的程序作用域（否则选中的新手势会被当成越界而收起编辑器）
  const memberReal = memberExe ? appScopeIndex(config, memberExe) : -1;
  const scopeIdx = view.kind === "scope" ? Math.min(view.index, config.scopes.length - 1) : memberReal >= 0 ? memberReal : memberScope ? config.scopes.length : -1;
  const scope: Scope | undefined = view.kind === "scope" || memberReal >= 0 ? (scopeIdx >= 0 ? config.scopes[scopeIdx] : undefined) : memberScope;
  const sel = scope && selected != null && selected < scope.bindings.length ? selected : null;
  here.current = {
    scope: view.kind === "scope" ? scope?.id : undefined,
    exe: scope?.kind === "app" && scope.app && !scope.app.regex ? scope.app.exe : undefined,
    sel: sel != null ? scope?.bindings[sel]?.uiId : undefined,
  };
  // 绘制前纠正，不闪一下别的页面
  useLayoutEffect(() => {
    const f = follow.current;
    follow.current = null;
    if (!f) return;
    let s = scope;
    if (f.scope) {
      const i = config.scopes.findIndex((x) => x.id === f.scope);
      if (i >= 0) {
        if (view.kind !== "scope" || view.index !== i) setView({ kind: "scope", index: i });
        s = config.scopes[i];
      } else if (f.exe && groupIndexOf(config, f.exe) >= 0) {
        // 组内程序的程序项被撤销掉：回到它的成员页
        setView({ kind: "member", exe: f.exe });
        setSelected(null);
        return;
      }
    }
    if (!f.sel || !s) return;
    const j = s.bindings.findIndex((b) => b.uiId === f.sel);
    setSelected(j >= 0 ? j : null);
  }, [config]); // eslint-disable-line react-hooks/exhaustive-deps

  const clash = useMemo(() => (scope ? conflicts(scope.bindings) : new Map<number, number[]>()), [scope]);

  // ---- 绑定操作
  const addBinding = (pattern: Step[]) => {
    if (!scope) return;
    const b = { ...newBinding(), pattern, name: pattern[0]?.type === "edge" ? t("ui.app.new_edge") : t("ui.app.new_gesture") };
    edit((c) => updateScope(withMemberScope(c), scopeIdx, (s) => ({ ...s, bindings: [...s.bindings, b] })));
    openBinding(scope.bindings.length);
    setAutoPickKey(b.uiId!);
  };
  // 离开新建后什么都没改过的手势（选别的、切换页面、点空白收起）时直接丢掉（#193）
  const curBinding = scope && sel != null ? scope.bindings[sel]?.uiId : undefined;
  const leaving = useRef<{ scope: string; uiId: string } | null>(null);
  useEffect(() => {
    const prev = leaving.current;
    leaving.current = scope && curBinding ? { scope: scope.id, uiId: curBinding } : null;
    if (!prev || (prev.scope === scope?.id && prev.uiId === curBinding)) return;
    const si = config.scopes.findIndex((x) => x.id === prev.scope);
    const bi = si >= 0 ? config.scopes[si].bindings.findIndex((b) => b.uiId === prev.uiId) : -1;
    if (bi < 0 || !untouchedNew(config.scopes[si].bindings[bi])) return;
    edit((c) => updateScope(c, si, (x) => ({ ...x, bindings: x.bindings.filter((b) => b.uiId !== prev.uiId) })));
    if (si === scopeIdx && sel != null && bi < sel) setSelectedRaw(sel - 1);
  }, [scope?.id, curBinding]); // eslint-disable-line react-hooks/exhaustive-deps
  const deleteBinding = (i: number) => {
    if (!scope) return;
    const name = displayName(scope.bindings[i]?.name, scope.bindings[i]?.name_key);
    edit((c) => updateScope(c, scopeIdx, (s) => ({ ...s, bindings: s.bindings.filter((_, j) => j !== i) })));
    setSelected(null);
    notify(t("ui.app.deleted", { name }), t("common.undo"), () => {
      store.undo();
      setSelected(i);
    });
  };
  const toggleBinding = (i: number) => {
    if (!scope) return;
    edit((c) => updateBinding(c, scopeIdx, i, (b) => ({ ...b, disabled: b.draft || !b.disabled ? true : undefined, draft: undefined })));
  };
  const duplicateBinding = (i: number) => {
    if (!scope) return;
    const src = scope.bindings[i];
    // 副本改为本程序专用：复制通常是为了改手势，保留引用会让改副本同时改到原绑定
    const copy: Binding = { ...structuredClone(src), uiId: uid(), added_at: nowSeconds(), gesture: undefined, name: t("ui.app.copy_of", { name: displayName(src.name, src.name_key) }), name_key: undefined };
    edit((c) => updateScope(c, scopeIdx, (s) => ({ ...s, bindings: [...s.bindings.slice(0, i + 1), copy, ...s.bindings.slice(i + 1)] })));
    openBinding(i + 1);
  };

  /** 手动调整顺序（#170）：选中项跟着原来的手势走。 */
  const moveBinding = (from: number, to: number) => {
    if (!scope) return;
    const keep = sel != null ? scope.bindings[sel]?.uiId : undefined;
    const moved = moveItem(scope.bindings, from, to);
    if (moved.list === scope.bindings) return;
    edit((c) => updateScope(c, scopeIdx, (s) => ({ ...s, bindings: moveItem(s.bindings, from, to).list })));
    if (keep) setSelected(moved.list.findIndex((b) => b.uiId === keep));
  };

  // ---- 作用域操作
  /**
   * 添加程序（已存在的直接跳过去）；多个时跳到第一个。`disable` = 在这些程序里禁用手势；
   * `names` = 内置清单程序的词条键（preset.app.*），缺省用 exe 文件名。
   */
  const addApps = (exes: string[], disable = false, navigate = true, names: Record<string, string> = {}, group = -1): number => {
    setPicking(false);
    const same = (s: Scope, exe: string) => s.kind === "app" && appIdentity(s.app?.exe ?? "").toLowerCase() === appIdentity(exe).toLowerCase();
    const scopes = [...config.scopes];
    let first = -1;
    for (const exe of exes) {
      let i = scopes.findIndex((s) => same(s, exe));
      if (i < 0) {
        const nameKey = names[exe];
        const fallback = fileName(exe).replace(/\.exe$/i, "");
        const name = nameKey ? displayName(fallback, nameKey) : fallback;
        scopes.push({
          id: uid(),
          name,
          ...(nameKey ? { name_key: nameKey } : {}),
          kind: "app",
          app: { exe: appIdentity(exe), regex: false },
          bindings: [],
          ...(disable ? { disabled: true } : {}),
        });
        i = scopes.length - 1;
      } else if (disable && !scopes[i].disabled) {
        scopes[i] = { ...scopes[i], disabled: true };
      }
      if (first < 0) first = i;
    }
    if (first < 0) return -1;
    const intoGroup = group >= 0 && config.scopes[group]?.kind === "group";
    if (intoGroup || scopes.some((s, i) => s !== config.scopes[i])) {
      const key = `add-apps-${uid()}`;
      // 放进分组与添加程序合为一步撤销（#170）
      edit((c) => {
        const next = { ...c, scopes: [...c.scopes.map((s, i) => (disable && scopes[i]?.id === s.id ? scopes[i] : s)), ...scopes.slice(c.scopes.length)] };
        return intoGroup ? addMembers(next, group, exes) : next;
      }, key);
      // mac 的 bundle id、Linux 的 .desktop 名称：换成系统里的显示名（与添加合并为一步撤销）
      const fallback = (exe: string) => fileName(exe).replace(/\.exe$/i, "");
      const added = scopes.slice(config.scopes.length).filter((s) => !s.name_key && s.app && s.name === fallback(s.app.exe));
      if (appsHaveNames() && added.length) {
        api.appNames(added.map((s) => s.app!.exe)).then((names) => {
          const rename = new Map(added.flatMap((s) => (names[s.app!.exe] ? [[s.id, names[s.app!.exe]!]] : [])));
          // 查到名字前已撤销添加（或已改名）时不提交空修改，免得清掉重做记录
          if (rename.size) edit((c) => {
            const hit = (s: Scope) => rename.has(s.id) && s.name === fallback(s.app?.exe ?? "") && s.name !== rename.get(s.id);
            return c.scopes.some(hit) ? { ...c, scopes: c.scopes.map((s) => (hit(s) ? { ...s, name: rename.get(s.id)! } : s)) } : c;
          }, key);
        }, () => {});
      }
    }
    if (!navigate) return first;
    setView({ kind: "scope", index: first });
    setSelected(null);
    return first;
  };
  const addApp = (exe: string, disable = false, nameKey?: string, group = -1) => {
    // 「在其他程序中使用 → 添加程序」：加完直接为它选动作，留在手势库页
    if (pendingAssign) {
      setPendingAssign(false);
      const idx = addApps([exe], false, false, nameKey ? { [exe]: nameKey } : {}, group);
      if (idx >= 0) setAssignScope(idx);
      return;
    }
    addApps([exe], disable, true, nameKey ? { [exe]: nameKey } : {}, group);
  };

  /**
   * 添加“桌面”作用域：已有的直接跳过去；新建时在 Windows 上带上内置的桌面手势，Mac、Linux 上是空的。
   * `navigate = false` 时只返回位置（手势库“在其他程序中使用”、转移手势的目标）。
   */
  const addDesktop = async (disable: boolean, navigate = true): Promise<number> => {
    setPicking(false);
    const isDesk = (s: Scope) => s.kind === "special" && s.special === "desktop";
    let idx = config.scopes.findIndex(isDesk);
    if (idx < 0) {
      const builtin = await api.desktopScope(config).catch(() => null);
      // 等待期间配置可能又变了（添加了程序、撤销了手势库修改）：按最新配置定位置、对手势库
      const latest = configRef.current;
      idx = latest.scopes.findIndex(isDesk);
      if (idx < 0) {
        const base: Scope = builtin ?? { id: "desktop", name: t("scope.desktop"), name_key: "builtin.scope.desktop", kind: "special", special: "desktop", bindings: [] };
        const library = latest.gestures ?? [];
        const scope: Scope = {
          ...base,
          id: latest.scopes.some((s) => s.id === base.id) ? uid() : base.id,
          ...(disable ? { disabled: true } : {}),
          bindings: base.bindings.map((b) => ({
            ...b,
            id: undefined,
            uiId: uid(),
            loaded: true,
            gesture: library.find((g) => deepEqual(g.pattern, b.pattern))?.id,
          })),
        };
        idx = latest.scopes.length;
        edit((c) => (c.scopes.some(isDesk) ? c : { ...c, scopes: [...c.scopes, scope] }), `add-desktop-${uid()}`);
      }
    } else if (disable && !config.scopes[idx].disabled) {
      edit((c) => ({ ...c, scopes: c.scopes.map((s) => (isDesk(s) ? { ...s, disabled: true } : s)) }));
    }
    if (navigate) {
      setView({ kind: "scope", index: idx });
      setSelected(null);
    }
    return idx;
  };

  // ---- 把程序或快捷方式拖进窗口 → 添加
  const [dropping, setDropping] = useState(false);
  const addAppsRef = useRef(addApps);
  addAppsRef.current = addApps;
  useEffect(() => {
    const off = getCurrentWebview().onDragDropEvent(async (e) => {
      const p = e.payload;
      if (updateDialogRef.current) return setDropping(false);
      if (p.type === "enter" || p.type === "over") setDropping(true);
      else if (p.type === "leave") setDropping(false);
      else if (p.type === "drop") {
        setDropping(false);
        const ok: string[] = [];
        const bad: string[] = [];
        for (const path of p.paths) {
          try {
            ok.push(await api.resolveApp(path));
          } catch (err) {
            bad.push(errText(err));
          }
        }
        // 解析期间可能刚开始更新
        if (updateDialogRef.current) return;
        if (ok.length) addAppsRef.current(ok);
        if (bad.length) notify(bad.length === 1 ? bad[0] : t("ui.drop.skipped", { count: bad.length }));
        else if (ok.length > 1) notify(t("ui.drop.added", { count: ok.length }));
      }
    });
    return () => void off.then((f) => f());
  }, [notify]);
  /** 成员视图的“移除程序”：从所在分组移出（它本来就没有单独设置）。 */
  const removeMember = (exe: string) => {
    const g = groupIndexOf(config, exe);
    if (g < 0) return;
    const name = cachedAppName(exe) || memberFallbackName(exe);
    edit((c) => removeMembers(c, g, [exe]));
    notify(t("ui.groups.member_removed", { name, group: scopeTitle(config.scopes[g]) }), t("common.undo"), () => {
      store.undo();
      setView({ kind: "member", exe });
    });
  };
  const deleteScope = (at = scopeIdx) => {
    const target = config.scopes[at];
    if (!target) return;
    const title = scopeTitle(target);
    edit((c) => ({ ...c, scopes: c.scopes.filter((_, i) => i !== at) }));
    // 从侧栏右键删的不是当前页时留在原处（后面的位置前移一格）
    if (scopeIdx !== at) {
      if (view.kind === "scope" && view.index > at) setView({ kind: "scope", index: view.index - 1 });
    } else {
      setView({ kind: "scope", index: globalIdx > at ? globalIdx - 1 : globalIdx });
      setSelected(null);
    }
    notify(t("ui.app.deleted", { name: title }), t("common.undo"), () => {
      store.undo();
      setView({ kind: "scope", index: at });
      setSelected(null);
    });
  };
  /** 侧栏右键菜单（#193）：要打开对话框的先切到那一页，对话框按当前页工作。 */
  const navCommand = (cmd: NavCommand) => {
    const go = (index: number) => {
      if (view.kind !== "scope" || view.index !== index) openView({ kind: "scope", index });
    };
    switch (cmd.type) {
      case "new_gesture": {
        const b = { ...newBinding(), name: t("ui.app.new_gesture") };
        const at = config.scopes[cmd.index].bindings.length;
        edit((c) => updateScope(c, cmd.index, (s) => ({ ...s, bindings: [...s.bindings, b] })));
        go(cmd.index);
        setListTab("gesture");
        setListFilter("all");
        openBinding(at);
        setAutoPickKey(b.uiId!);
        return;
      }
      case "icon":
        go(cmd.index);
        setIconPicking(true);
        return;
      case "add_members":
        setMemberPicking(cmd.index);
        return;
      case "off":
        edit((c) => updateScope(c, cmd.index, (s) => ({ ...s, disabled: s.disabled ? undefined : true })));
        return;
      case "inherit":
        edit((c) => updateScope(c, cmd.index, (s) => ({ ...s, inherit_global: s.inherit_global === false })));
        return;
      case "delete":
        if (config.scopes[cmd.index].kind === "group" && config.scopes[cmd.index].bindings.length > 0) {
          go(cmd.index);
          setConfirmDeleteGroup(true);
        } else deleteScope(cmd.index);
        return;
      case "move":
      case "place": {
        const own = appScopeIndex(config, cmd.exe);
        const name = own >= 0 ? scopeTitle(config.scopes[own]) : cachedAppName(cmd.exe) || memberFallbackName(cmd.exe);
        const changed = groupIndexOf(config, cmd.exe) !== cmd.group;
        // 移出分组的成员没有单独设置时补上程序项，免得从侧栏消失（与程序页的“所属分组”一致）
        const moved = (c: Config) => (!changed ? c : setAppGroup(cmd.group < 0 && appScopeIndex(c, cmd.exe) < 0 ? { ...c, scopes: [...c.scopes, memberScopeOf(cmd.exe, uid())] } : c, cmd.exe, cmd.group));
        edit((c) => (cmd.type === "place" ? setOrder(moved(c), cmd.group, cmd.keys) : moved(c)));
        if (changed) notify(cmd.group < 0 ? t("ui.sidebar.moved_out", { name }) : t("ui.sidebar.moved_to", { name, group: scopeTitle(config.scopes[cmd.group]) }), t("common.undo"), undo);
        return;
      }
      case "order":
        edit((c) => setGroupOrder(c, cmd.groups));
        return;
      case "remove_member":
        removeMember(cmd.exe);
        return;
    }
  };

  const replaceConfig = async (c: Config, message: string) => {
    // recover_to 要么写成功要么回滚、不会部分生效；失败（如备份建不出来）时坏文件原样保留，
    // 必须让它上抛并继续显示恢复横幅，否则之后的导入和下载都会误以为已经恢复好而跳过备份。
    if (!loadError) {
      store.load(c, true);
      setView({ kind: "scope", index: Math.max(0, c.scopes.findIndex((s) => s.kind === "global")) });
      setSelected(null);
      notify(message, t("common.undo"), undo);
      return;
    }
    const applied = await api.recoverConfig(c);
    store.load(applied, true);
    setLoadError(null);
    setView({ kind: "scope", index: Math.max(0, applied.scopes.findIndex((s) => s.kind === "global")) });
    setSelected(null);
    notify(message);
  };

  /** 下载确认后调用：请求期间若有编辑或恢复状态变化，结果就过期，不替换任何内容。 */
  const replaceDownloaded = async (c: Config, sent: DownloadSent): Promise<boolean> => {
    // pending 每次渲染刷新，读到的是现在界面里的状态，而不是请求发出时捕获的那份。
    const now = pending.current;
    if (now.loadError || !downloadIsFresh({ revision: now.revision, webdav: now.config.settings.webdav }, sent)) {
      notify(t("ui.sync.need_discard"));
      return false;
    }
    const sync = now.config.settings.webdav;
    if (hasIncompleteStroke(c)) {
      notify(t("ui.sync.need_finish"));
      return false;
    }
    // 用的是现在界面里的同步账号（等待期间可能刚改过），不是请求发出时的那份。
    const next: Config = { ...c, settings: { ...c.settings, webdav: sync } };
    await replaceConfig(next, t("ui.sync.downloaded"));
    return true;
  };

  const binding = scope && sel != null ? scope.bindings[sel] : null;
  // 撤销等使选中项失效时，面板状态一并清掉，否则下次单击会直接打开面板
  useEffect(() => {
    if (sel == null && editorOpen) setEditorOpen(false);
  }, [sel, editorOpen]);
  const otherBindings = useMemo(() => scope?.bindings.filter((_, i) => i !== sel) ?? [], [scope, sel]);

  // ---- 手势库
  const bindingRef: BindingRef | null = binding && sel != null ? { scope: scopeIdx, binding: sel } : null;
  const transferAt: BindingRef | null = (() => {
    if (!transferRef) return null;
    const s = config.scopes.findIndex((x) => x.id === transferRef.scopeId);
    const b = s >= 0 ? config.scopes[s].bindings.findIndex((x) => x.uiId === transferRef.uiId) : -1;
    return b >= 0 ? { scope: s, binding: b } : null;
  })();
  const applyTransfer = (ref: BindingRef, mode: TransferMode, destinationIds: string[], choiceIds: Record<string, ConflictChoice>) => {
    // 目标同样按 id 解析为当前下标，已不存在的目标丢弃
    const indexOf = (id: string) => config.scopes.findIndex((x) => x.id === id);
    const destinations = destinationIds.map(indexOf).filter((i) => i >= 0);
    const choices: Record<number, ConflictChoice> = {};
    for (const [id, choice] of Object.entries(choiceIds)) if (indexOf(id) >= 0) choices[indexOf(id)] = choice;
    const count = transferTargets(config, ref, destinations, choices).length;
    if (!count) return;
    edit((c) => transferBinding(c, ref, destinations, mode, choices));
    setTransferRef(null);
    if (mode === "move") setSelected(null);
    notify(t(mode === "copy" ? "ui.transfer.copied" : "ui.transfer.moved", { count }), t("common.undo"), undo);
  };
  const shared = useMemo(() => {
    const g = gestureById(config, binding?.gesture);
    if (!g || sel == null) return undefined;
    const uses = gestureUses(config, g.id);
    const others = uses.filter((u) => !(u.scope === scopeIdx && u.binding === sel));
    return { gesture: g, uses: uses.length, places: others.map((u) => placeText(config, u)), conflicts: conflictLines(config, g.id, scopeIdx) };
  }, [config, binding, scopeIdx, sel]);
  const openView = (v: View) => {
    setView(v);
    setSelected(null);
    if (v.kind === "gestures" && !seen) {
      markGesturesSeen();
      setSeen(true);
    }
  };
  const showLibrary = (id: string | null) => {
    openView({ kind: "gestures" });
    setLibSelected(id);
    const g = gestureById(config, id ?? undefined);
    if (g) {
      setLibTab(categoryOf(g.pattern));
      setLibFilter("all");
    }
  };
  const jumpTo = (ref: BindingRef) => {
    setView({ kind: "scope", index: ref.scope });
    openBinding(ref.binding);
    setLibSelected(null);
  };
  const editPattern = (pattern: Step[]) => bindingRef && edit((c) => setBindingPattern(c, bindingRef, pattern));
  const keepHere = (before: Step[]) => {
    if (!bindingRef) return;
    edit((c) => keepChangeHere(c, bindingRef, before));
    notify(t("ui.gestures.kept_here"), t("common.undo"), undo);
  };
  const pickGesture = (id: string) => {
    if (!bindingRef) return;
    setGesturePicker(false);
    edit((c) => link(c, bindingRef, id));
    notify(t("ui.gestures.picked"), t("common.undo"), undo);
  };
  const pickInline = (source: BindingRef) => {
    if (!bindingRef) return;
    setGesturePicker(false);
    const place = placeText(config, source);
    edit((c) => {
      const r = promote(c, source);
      return r ? link(r.config, bindingRef, r.id) : c;
    });
    notify(t("ui.gestures.picked_shared", { place }), t("common.undo"), undo);
  };
  const recordNew = () => {
    if (!bindingRef) return;
    setGesturePicker(false);
    // 改回本程序专用并清空笔画，录制器随即就绪；未录完前按草稿停用（不会变成单击手势）
    edit((c) => {
      const d = detach(c, bindingRef);
      const b = d.scopes[bindingRef.scope].bindings[bindingRef.binding];
      if (b.pattern[0]?.type === "edge") return d;
      const press = b.pattern.find((s) => s.type === "press") ?? { type: "press", key: "mouse:right" };
      return updateBinding(setBindingPattern(d, bindingRef, [press]), bindingRef.scope, bindingRef.binding, (x) => ({ ...x, draft: true, disabled: true }));
    });
  };
  const promoteBinding = () => {
    if (!bindingRef) return;
    edit((c) => promote(c, bindingRef)?.config ?? c);
    notify(t("ui.gestures.added"));
  };
  const useElsewhere = () => {
    if (!bindingRef) return;
    const r = promote(config, bindingRef);
    if (!r) return;
    edit(() => r.config);
    showLibrary(r.id);
    setAssignFor(r.id);
  };
  const assign = (scopeIndex: number, action: Action) => {
    const id = libSelected;
    setAssignScope(null);
    if (!id || id === "new") return;
    const preset = presetDefinition(action);
    // 预置动作用动作名；高级动作（可能还没填内容）退回默认名，之后在编辑器里补全
    // 发送快捷键以组合键命名（Ctrl+Shift+K），不用原始语法
    const keyName = action.type === "key_sequence" && typeof action.keys === "string" ? keyseqToCaps(action.keys).map((g) => g.join("+")).join(" ") : "";
    const name = (preset ? presetName(preset) : keyName || actionSummary(action)) || t("ui.app.new_gesture");
    const b: Binding = { uiId: uid(), added_at: nowSeconds(), loaded: true, name, lastActionName: preset ? name : undefined, pattern: [], action, execute_on_match: false, hide_label: false, secured: false };
    edit((c) => assignGesture(c, scopeIndex, id, b));
    // 留在手势详情（常会连着分配给几个程序），新的一行高亮；提示条可直接去设置这一条
    setJustAssigned(b.uiId ?? null);
    const target = config.scopes[scopeIndex];
    const open = () => {
      const c = pending.current.config;
      const si = c.scopes.findIndex((s) => s.bindings.some((x) => x.uiId === b.uiId));
      if (si >= 0) jumpTo({ scope: si, binding: c.scopes[si].bindings.findIndex((x) => x.uiId === b.uiId) });
    };
    notify(t("ui.gestures.assigned", { scope: target ? scopeTitle(target) : "", name }), t("common.undo"), undo, { label: t("ui.gestures.go_edit"), run: open });
  };
  const removeGesture = (mode: "detach" | "cascade") => {
    const g = gestureById(config, libSelected ?? undefined);
    if (!g) return;
    const n = gestureUses(config, g.id).length;
    edit((c) => deleteGesture(c, g.id, mode));
    setLibSelected(null);
    const text = !n ? t("ui.gestures.deleted", { name: gestureName(g) }) : mode === "cascade" ? t("ui.gestures.deleted_cascade", { count: n }) : t("ui.gestures.deleted_detach", { count: n });
    notify(text, t("common.undo"), () => {
      store.undo();
      setLibSelected(g.id);
    });
  };
  const createGesture = (pattern: Step[], name: string) => {
    const r = addGesture(config, pattern, name);
    edit(() => r.config);
    setLibSelected(r.id);
    setLibTab(categoryOf(pattern));
    notify(t("ui.gestures.added"));
  };
  const applyImport = (plan: ImportPlan, choices: GroupChoice[]) => {
    const { stats } = applyImportPlan(config, plan, choices);
    setWizard(false);
    edit((c) => applyImportPlan(c, plan, choices).config);
    showLibrary(null);
    notify(t("ui.gestures.imported", { count: stats.added }), t("common.undo"), undo);
  };

  // 编辑中把触发方式改成边角（或反过来）→ 列表分类跟过去，选中项不会"消失"
  const bindingTab: ListTab | null = binding ? (decompose(binding.pattern).trigger.kind === "edge" ? "edge" : "gesture") : null;
  useEffect(() => {
    if (bindingTab && bindingTab !== listTab) {
      setListTab(bindingTab);
      setListFilter("all");
    }
  }, [bindingTab]); // eslint-disable-line react-hooks/exhaustive-deps
  const ignoreClash = ignoreKeyConflicts(config);
  const conflictNames = sel != null ? (clash.get(sel) ?? []).map((j) => displayName(scope!.bindings[j].name, scope!.bindings[j].name_key)) : [];

  return (
    <div className={`app ${binding || (view.kind === "gestures" && libSelected) ? "with-editor" : ""}`} inert={updateDialog || guide}>
      <Sidebar
        scopes={config.scopes}
        view={view}
        onView={openView}
        gestureCount={gesturesOf(config).length}
        gesturesNew={!seen && gesturesOf(config).length === 0}
        onAddApp={() => setPicking(true)}
        onAddGroup={() => setNewGroup(true)}
        onRename={(i, name) => edit((c) => updateScope(c, i, (s) => ({ ...s, name, name_key: undefined })))}
        onMenu={navCommand}
        gestureSelected={sel != null && (view.kind === "scope" || view.kind === "member")}
        engine={engine}
        onStartEngine={() => api.startEngine().then(setEngine, (e) => notify(errText(e)))}
        saveState={saveState}
      />

      <main className="main">
        {updateHint && view.kind !== "about" && (
          <div className="banner update-banner" role="status">
            <span>{t("ui.update.banner", { version: updateHint })}</span>
            <button type="button" className="btn small primary" onClick={() => setView({ kind: "about" })}>{t("ui.update.view")}</button>
            <button type="button" className="btn small" onClick={() => ignoreUpdateVersion(updateHint)}>{t("ui.update.ignore")}</button>
          </div>
        )}
        {loadError && (
          <div className="banner error" role="alert">
            <p>{t("ui.app.load_error", { error: loadError })}</p>
            <div className="action-card-tools">
              <button type="button" className="btn small" onClick={() => api.openPath("config_dir").catch((e) => notify(errText(e)))}>{t("ui.app.open_config_folder")}</button>
              <button type="button" className="btn small" disabled={recovering} onClick={async () => {
                setRecovering(true);
                try {
                  const defaults = await api.recoverConfig();
                  lastSaved.current = store.revision;
                  store.load(defaults, false);
                  setSelected(null); setAutoPickKey(null); setLoadError(null); setSaveState("saved");
                  setView({ kind: "scope", index: Math.max(0, defaults.scopes.findIndex((scope) => scope.kind === "global")) });
                } catch (e) { notify(errText(e)); }
                finally { setRecovering(false); }
              }}>{t("ui.app.recover_defaults")}</button>
            </div>
          </div>
        )}

        {(view.kind === "scope" || view.kind === "member") && scope && (
          <BindingList
            key={scope.id}
            scope={scope}
            allScopes={config.scopes}
            pauseOnFullscreen={config.settings.pause_on_fullscreen ?? true}
            tab={listTab}
            onTab={(tb) => {
              setListTab(tb);
              setListFilter("all");
            }}
            filter={listFilter}
            onFilter={setListFilter}
            selected={sel}
            onSelect={setSelected}
            onOpen={openBinding}
            onAdd={addBinding}
            onDelete={deleteBinding}
            onDuplicate={duplicateBinding}
            onMove={moveBinding}
            onTransfer={(i) => {
              const b = scope?.bindings[i];
              if (scope && b?.uiId) setTransferRef({ scopeId: scope.id, uiId: b.uiId });
            }}
            onToggle={toggleBinding}
            onRename={(i, name) => edit((c) => updateBinding(c, scopeIdx, i, (b) => ({ ...b, name, name_key: undefined })))}
            onScopeChange={(f, k) => edit((c) => updateScope(withMemberScope(c), scopeIdx, f), k)}
            onDeleteScope={() => (memberExe ? removeMember(memberExe) : scope.kind === "group" && scope.bindings.length > 0 ? setConfirmDeleteGroup(true) : deleteScope())}
            clash={clash}
            onIconClick={() => setIconPicking(true)}
            group={scope.kind === "app" && scope.app ? config.scopes[groupIndexOf(config, scope.app.exe)] : undefined}
            groupPanel={scope.kind === "group" ? (
              <GroupMembers
                config={config}
                index={scopeIdx}
                onAdd={() => setMemberPicking(scopeIdx)}
                onRemove={(exes) => {
                  edit((c) => removeMembers(c, scopeIdx, exes));
                  notify(t("ui.groups.members_removed", { count: exes.length }), t("common.undo"), undo);
                }}
              />
            ) : undefined}
            scopeExtra={scope.kind === "app" && scope.app ? (
              <AppGroupSelect config={config} exe={scope.app.exe} onChange={(g) => edit((c) => setAppGroup(g < 0 ? withMemberScope(c) : c, scope.app!.exe, g))} />
            ) : undefined}
          />
        )}
        {view.kind === "gestures" && (
          <GestureLibrary
            config={config}
            selected={libSelected}
            onSelect={setLibSelected}
            onNew={() => setLibSelected("new")}
            onImport={() => setWizard(true)}
            tab={libTab}
            onTab={(tb) => {
              setLibTab(tb);
              setLibFilter("all");
            }}
            filter={libFilter}
            onFilter={setLibFilter}
          />
        )}
        {view.kind === "labs" && (
          <Labs value={config.settings.labs} onChange={labs => edit(c => ({ ...c, settings: { ...c.settings, labs } }))} />
        )}
        {view.kind === "prefs" && (
          <Prefs
            settings={config.settings}
            ignoreConflicts={new Map([...ignoreClash].map(([k, refs]) => [k, refs.map((r) => {
              const b = config.scopes[r.scope].bindings[r.binding];
              return `${scopeTitle(config.scopes[r.scope])} · ${displayName(b.name, b.name_key)}`;
            })]))}
            onChange={(f, k) => edit((c) => ({ ...c, settings: f(c.settings) }), k && `settings-${k}`)}
            engine={engine}
            onAutostart={(on) => api.setAutostart(on).then(setEngine, (e) => notify(errText(e)))}
            permissionPage={init.permissionPage}
            initialPermissions={init.permissions}
            permissionsFocus={permissionsFocus}
          />
        )}
        {view.kind === "stats" && (
          <StatsPage config={config} onOpenBinding={(si, bi) => { setView({ kind: "scope", index: si }); openBinding(bi); }} />
        )}
        {view.kind === "about" && <About engine={engine} onShowGuide={() => setGuide(true)} onBeforeUpdate={saveBeforeUpdate} onUpdateDialog={setUpdateDialog} notify={(tt) => notify(tt)} />}
        {view.kind === "data" && (
          <DataPage config={config} configPath={init.configPath} hasIncomplete={hasIncompleteStroke(config)} revision={store.revision} onReplace={replaceConfig} onReplaceDownloaded={replaceDownloaded} onChangeSettings={(f, k) => edit((c) => ({ ...c, settings: f(c.settings) }), k && `settings-${k}`)} notify={(tt) => notify(tt)} />
        )}
      </main>

      {binding && sel != null && editorOpen && (
        <Editor
          binding={binding}
          bindingKey={binding.uiId!}
          scopeName={scopeTitle(scope!)}
          autoPickAction={autoPickKey === binding.uiId}
          onPickerShown={() => setAutoPickKey((key) => key === binding.uiId ? null : key)}
          conflictWith={conflictNames}
          ignoreClash={[...ignoreClash].filter(([, refs]) => refs.some((r) => r.scope === scopeIdx && r.binding === sel)).map(([k]) => k)}
          otherBindings={otherBindings}
          onChange={(f, k) => edit((c) => updateBinding(c, scopeIdx, sel, f), k && `b-${scopeIdx}-${sel}-${k}`)}
          onPatternChange={editPattern}
          shared={shared}
          canAdopt={canAdopt(binding)}
          onOpenPicker={() => setGesturePicker(true)}
          onPromote={promoteBinding}
          onUseElsewhere={useElsewhere}
          onShowInLibrary={(id) => showLibrary(id)}
          onKeepHere={keepHere}
          onDelete={() => deleteBinding(sel)}
          onClose={() => setEditorOpen(false)}
          menuLook={{ style: config.settings.menu_style, size: config.settings.menu_size, theme: config.settings.theme }}
          onNotifyUndo={(text) => notify(text, t("common.undo"), undo)}
        />
      )}

      {view.kind === "gestures" && libSelected && (
        <GestureDetail
          key={libSelected}
          config={config}
          id={libSelected}
          assignScope={assignScope}
          startAssign={assignFor === libSelected}
          onAssignStarted={() => setAssignFor(null)}
          onPattern={(p) => edit((c) => setGesturePattern(c, libSelected, p))}
          onRename={(name) => edit((c) => renameGesture(c, libSelected, name), `gname-${libSelected}`)}
          onCreate={createGesture}
          highlight={justAssigned}
          onJump={jumpTo}
          onAssign={assign}
          onAssignCancel={() => setAssignScope(null)}
          onAssignScope={setAssignScope}
          onAddApp={() => {
            setPendingAssign(true);
            setPicking(true);
          }}
          onDelete={removeGesture}
          onClose={() => setLibSelected(null)}
        />
      )}
      {gesturePicker && bindingRef && (
        <GesturePicker config={config} target={bindingRef} onPickGesture={pickGesture} onPickInline={pickInline} onRecordNew={recordNew} onClose={() => setGesturePicker(false)} />
      )}
      {transferRef && transferAt && (
        <TransferDialog
          key={`${transferRef.scopeId}-${transferRef.uiId}`}
          config={config}
          source={transferAt}
          onApply={(mode, destinations, choices) => applyTransfer(transferAt, mode, destinations, choices)}
          onAddApp={() => { setTransferAddingApp(true); setPicking(true); }}
          onClose={() => setTransferRef(null)}
        />
      )}
      {wizard && <ImportWizard config={config} onApply={applyImport} onClose={() => setWizard(false)} />}
      {newGroup && (
        <NewGroupDialog
          config={config}
          onClose={() => setNewGroup(false)}
          onCreate={({ name, nameKey, icon, members }) => {
            setNewGroup(false);
            const idx = config.scopes.length;
            const fresh = newGroupScope(uid(), name, icon, nameKey);
            edit((c) => addMembers({ ...c, scopes: [...c.scopes, fresh] }, c.scopes.length, members), `new-group-${fresh.id}`);
            setView({ kind: "scope", index: idx });
            setSelected(null);
            notify(t("ui.groups.created", { name }), t("common.undo"), undo);
          }}
        />
      )}
      {confirmDeleteGroup && scope?.kind === "group" && (
        <DeleteGroupDialog
          config={config}
          index={scopeIdx}
          onClose={() => setConfirmDeleteGroup(false)}
          onConfirm={() => {
            setConfirmDeleteGroup(false);
            deleteScope();
          }}
        />
      )}
      {iconPicking && scope?.kind === "group" && (
        <IconPicker
          value={scope.icon}
          members={(scope.members ?? []).map((m) => m.exe)}
          onClose={() => setIconPicking(false)}
          onPick={(icon) => {
            setIconPicking(false);
            edit((c) => updateScope(c, scopeIdx, (s) => ({ ...s, icon })));
          }}
        />
      )}
      {memberPicking !== null && config.scopes[memberPicking]?.kind === "group" && (
        <AppPicker
          scopes={config.scopes}
          setupOnly
          memberOf={config.scopes[memberPicking]}
          onPick={(exe) => {
            const g = memberPicking;
            setMemberPicking(null);
            const from = groupIndexOf(config, exe);
            edit((c) => addMembers(c, g, [exe]));
            if (from >= 0 && from !== g) notify(t("ui.groups.moved", { group: scopeTitle(config.scopes[from]) }), t("common.undo"), undo);
          }}
          onPickMany={(apps) => {
            const g = memberPicking;
            setMemberPicking(null);
            edit((c) => addMembers(c, g, apps.map((a) => a.exe)));
          }}
          onClose={() => setMemberPicking(null)}
        />
      )}
      {picking && (
        <AppPicker
          scopes={config.scopes}
          setupOnly={transferAddingApp}
          defaultGroup={view.kind === "scope" && scope?.kind === "group" ? scopeIdx : -1}
          onPick={(exe, disable, nameKey, group) => {
            if (transferAddingApp) {
              addApps([exe], false, false, nameKey ? { [exe]: nameKey } : {});
              setTransferAddingApp(false);
              setPicking(false);
            } else addApp(exe, disable, nameKey, group);
          }}
          onPickDesktop={async (disable) => {
            if (transferAddingApp) {
              await addDesktop(false, false);
              setTransferAddingApp(false);
            } else if (pendingAssign) {
              setPendingAssign(false);
              setAssignScope(await addDesktop(false, false));
            } else await addDesktop(disable);
          }}
          onPickMany={(apps) => {
            addApps(apps.map((a) => a.exe), true, true, Object.fromEntries(apps.flatMap((a) => (a.name_key ? [[a.exe, a.name_key]] : []))) as Record<string, string>);
            notify(t("toast.apps_disabled", { count: apps.length }));
          }}
          onClose={() => {
            setPicking(false);
            setPendingAssign(false);
            setTransferAddingApp(false);
          }}
        />
      )}
      {dropping && (
        <div className="drop-overlay" aria-live="polite">
          <div className="drop-card">
            <NavIcon kind="app" />
            <strong>{t("ui.drop.hint")}</strong>
            <span className="muted">{t("ui.drop.supported")}</span>
          </div>
        </div>
      )}
      {guide && createPortal(
        <Guide
          key={guideRequest}
          setup={setup}
          permissionPage={init.permissionPage}
          appName={init.appName}
          initialPermissions={setup && guideRequest === 0 ? init.permissions : undefined}
          pauseHotkey={config.settings.pause_hotkey}
          onDisableApps={(apps) => {
            addApps(apps.map((a) => a.exe), true, false, Object.fromEntries(apps.flatMap((a) => (a.name_key ? [[a.exe, a.name_key]] : []))) as Record<string, string>);
            notify(t("toast.apps_disabled", { count: apps.length }), t("common.undo"), undo);
          }}
          onClose={() => { setGuide(false); setSetup(false); }}
        />,
        document.body,
      )}
      <TipLayer />
      {toast && <Toast key={toast.id} text={toast.text} action={toast.action} onAction={toast.onAction} extra={toast.extra} onDone={() => setToast(null)} />}
    </div>
  );
}
