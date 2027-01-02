import { persistedConfig } from "./store";
import { invoke } from "@tauri-apps/api/core";
import type { Action, ActionCatalog, AppInfo, Config, EngineStatus, ImportPlan, ImportSource, InitState, PermissionName, PermissionStatus, PresetApp, RunningApp, Scope, GroupTemplate, MenuStyle, SpPlan, WebDav, ConfigImportPreview, LlmChoice, LlmModel, LlmView } from "./types";
import type { UsageStats } from "./stats";
import { t, type MsgKey } from "./i18n";
import type { KeyLike } from "./gesture";
import zh from "../../../../i18n/zh-CN.json";

/** 后端错误（词条键 + 参数），前端翻译。 */
export interface Msg {
  key: string;
  params: Record<string, string>;
}

// 后端命令的薄封装（命令定义见 src/main.rs）。
export const api = {
  initState: () => invoke<InitState>("init_state"),
  actionCatalog: () => invoke<ActionCatalog>("action_catalog"),
  pinyinTable: () => invoke<Record<string, string[]>>("pinyin_table"),
  /** 在鼠标所在的显示器上播放趣味特效（设置窗口里的「试一下」）。 */
  previewEffect: (id: string) => invoke<void>("preview_effect", { id }),
  expandPreset: (id: string, params: Record<string, unknown>, uiLang: string) => invoke<Action>("expand_preset", { id, params, uiLang }),
  validatePreset: (id: string, params: Record<string, string>, uiLang: string) => invoke<void>("validate_preset", { id, params, uiLang }),
  saveConfig: (config: Config) => invoke<void>("save_config", { config: persistedConfig(config) }),
  /** 配置文件在设置窗口之外被改过时返回新内容（#162），否则 null。 */
  reloadIfChanged: () => invoke<Config | null>("reload_if_changed"),
  setRecorderArea: (rect: { x: number; y: number; w: number; h: number } | null) => invoke<void>("set_recorder_area", { rect, page: [window.innerWidth, window.innerHeight] }),
  engineStatus: () => invoke<EngineStatus>("get_engine_status"),
  setUiLang: (tag: string) => invoke<void>("set_ui_lang", { tag }),
  /** 校验结果直接给出已翻译的错误文本；合法返回 null。 */
  /** 录制快捷键时由后端拦下按键（Windows，#202）；返回 false 时用浏览器按键。 */
  keysCapture: (on: boolean) => invoke<boolean>("keys_capture", { on }),
  keysCaptureNext: () => invoke<KeyLike | null>("keys_capture_next"),
  validateKeys: (keys: string) =>
    invoke<Msg | null>("validate_keys", { keys }).then((m) => (m ? msgText(m) : null)),
  recordTrace: (points: [number, number][], grid: number) => invoke<number[]>("record_trace", { points, grid }),
  classifyStroke: (points: [number, number][]) => invoke<"trace" | "shape">("classify_stroke", { points }),
  shapeSample: (points: [number, number][]) => invoke<number[]>("shape_sample", { points }),
  shapeCompare: (a: number[], b: number[]) => invoke<number>("shape_compare", { a, b }),
  shapeLimits: (sample: number[]) => invoke<{ accept: number; margin: number }>("shape_limits", { sample }),
  analyzeGestureImport: (config: Config, source: ImportSource) => invoke<ImportPlan>("analyze_gesture_import", { config: persistedConfig(config), source }),
  importLegacy: (gestures: string, prefs: string | null) => invoke<Config>("import_legacy", { gestures, prefs }),
  spAnalyze: (path: string) => invoke<SpPlan>("sp_analyze", { path }),
  spApply: (config: Config, plan: SpPlan, selected: string[], mode: "merge" | "replace") =>
    invoke<Config>("sp_apply", { config: persistedConfig(config), plan, selected, mode }),
  loadConfigFile: (path: string) => invoke<Config>("load_config_file", { path }),
  configImportAnalyze: (path: string, config: Config) => invoke<ConfigImportPreview>("config_import_analyze", { path, config: persistedConfig(config) }),
  configImportApply: (config: Config, incoming: Config, selected: string[], includeSettings: boolean) =>
    invoke<Config>("config_import_apply", { config: persistedConfig(config), incoming, selected, includeSettings }),
  exportConfig: (path: string, config: Config) => invoke<void>("export_config", { path, config: persistedConfig(config) }),
  pickFile: (kind: "json" | "exe" | "any", save: boolean, title: string) =>
    invoke<string | null>("pick_file", { kind, save, title }),
  /** 悬浮按钮预览：用和屏幕上相同的绘制代码画出按钮，返回 PNG data URL。image 为空时是默认图标。 */
  floaterPreview: (image: string, side: number) => invoke<string>("floater_preview", { image, side }),
  pickFolder: (title: string) => invoke<string | null>("pick_folder", { title }),
  recoverConfig: (config?: Config) => invoke<Config>("recover_config", { config: config ? persistedConfig(config) : null }),
  runningApps: () => invoke<RunningApp[]>("running_apps"),
  /** 程序显示名（mac 由 bundle id 取访达显示名；Windows 为 null）。 */
  appNames: (exes: string[]) => invoke<Record<string, string | null>>("app_names", { exes }),
  usageStats: () => invoke<UsageStats>("usage_stats"),
  /** 已安装的程序（Windows 开始菜单快捷方式；mac“应用程序”文件夹）。title 为显示名。 */
  installedApps: () => invoke<RunningApp[]>("installed_apps"),
  resolveApp: (path: string) => invoke<string>("resolve_app", { path }),
  /** desktop = 点在了桌面上（Windows、Mac），此时 exe 为空。 */
  pickWindow: () => invoke<{ exe: string; title: string; desktop?: boolean } | null>("pick_window"),
  /** 内置的“桌面”作用域（mac 为 null）；手势按画法对上当前手势库。 */
  desktopScope: (config: Config) => invoke<Scope | null>("desktop_scope", { config: persistedConfig(config) }),
  presetApps: () => invoke<PresetApp[]>("preset_apps"),
  /** 新建分组的推荐模板（成员带本机安装检测）。 */
  groupTemplates: () => invoke<GroupTemplate[]>("group_templates"),
  /** 弹出菜单的样式，第一项是默认。 */
  menuStyles: () => invoke<MenuStyle[]>("menu_styles"),
  /** 网站图标：读本机存下的、从网站取原图（取不到为 null）、存下解码好的 PNG。 */
  siteIcons: (hosts: string[]) => invoke<Record<string, { url: string | null; stale: boolean }>>("site_icons", { hosts }),
  fetchSiteIcon: (host: string) => invoke<string | null>("fetch_site_icon", { host }),
  saveSiteIcon: (host: string, image: string) => invoke<void>("save_site_icon", { host, image }),
  /** 一批程序是否在本机找得到。 */
  appsInstalled: (exes: string[]) => invoke<Record<string, boolean>>("apps_installed", { exes }),
  appInfo: () => invoke<AppInfo>("app_info"),
  /** 生成诊断信息（保存并复制），再按 target 选中文件、打开预填 issue 或邮件程序。 */
  exportDiagnostics: (target: "file" | "github" | "email") => invoke<string>("export_diagnostics", { target }),
  checkUpdate: () => invoke<{ current: string; latest: string; newer: boolean; notes_url: string; notes: string[] }>("check_update"),
  downloadUpdate: () => invoke<void>("download_update"),
  installUpdate: () => invoke<void>("install_update"),
  /** 取消连接或下载并等清理完；没有在更新时立即返回。 */
  cancelUpdate: () => invoke<void>("cancel_update"),
  takeAboutRequest: () => invoke<boolean>("take_about_request"),
  /** 需要提示的新版本（不联网），无则为 null。 */
  updateHint: () => invoke<string | null>("update_hint"),
  /** 忽略此版本，不再提示。 */
  ignoreUpdate: (version: string) => invoke<void>("ignore_update", { version }),
  takeSetupRequest: () => invoke<boolean>("take_setup_request"),
  takePermissionsRequest: () => invoke<boolean>("take_permissions_request"),
  getPermissions: () => invoke<PermissionStatus>("get_permissions"),
  restartEngine: () => invoke<void>("restart_engine"),
  requestPermission: (permission: PermissionName) => invoke<void>("request_permission", { permission }),
  openPath: (what: "log" | "config_dir" | "runtime_dir" | "homepage" | "github" | "issues" | "author_x" | "releases" | "lua_basics" | "lua_api" | "lua_examples" | "variables" | "key_sequences") => invoke<void>("open_path", { what }),
  appIcons: (exes: string[]) => invoke<Record<string, string | null>>("app_icons", { exes }),
  setAutostart: (on: boolean) => invoke<EngineStatus>("set_autostart", { on }),
  startEngine: () => invoke<EngineStatus>("start_engine"),
  revealConfig: () => invoke<void>("reveal_config"),
  /** 大模型接口：密钥只写不读，`key` 为空表示沿用这家、这个域名已存的。 */
  llmGet: () => invoke<LlmView>("llm_get"),
  llmSave: (choice: LlmChoice, key: string) => invoke<void>("llm_save", { choice, key }),
  /** 返回模型有没有认对测试图片。 */
  llmTest: (choice: LlmChoice, key: string) => invoke<boolean>("llm_test", { choice, key }),
  /** 打开服务商的密钥申请页或隐私说明。 */
  llmOpen: (vendor: string, page: "key" | "privacy") => invoke<void>("llm_open", { vendor, page }),
  /** 从服务商读能看图的模型，从新到旧。 */
  llmModels: (choice: LlmChoice, key: string) => invoke<LlmModel[]>("llm_models", { choice, key }),
  /** 用界面里当前的地址与账号测试连接，不需要先保存。 */
  webdavTest: (webdav: WebDav) => invoke<void>("webdav_test", { webdav }),
  /** 上传整份配置（含偏好设置）。 */
  webdavUpload: (config: Config, webdav: WebDav) =>
    invoke<void>("webdav_upload", { config: persistedConfig(config), webdav }),
  /** 下载并写入本机配置；返回的新配置替换界面状态。 */
  webdavDownload: (webdav: WebDav) => invoke<Config>("webdav_download", { webdav }),
};

/** Msg → 文本。`reason` 参数本身也是词条键（keyseq 错误），连同其余参数一起翻译。 */
export function msgText(m: Msg): string {
  const values: Record<string, string | number> = { ...m.params };
  const reason = m.params.reason;
  if (reason !== undefined && reason in zh) {
    values.reason = t(reason as MsgKey, values);
  }
  return t(m.key as MsgKey, values);
}

/** 公网 http 还没确认过（后端没有发出请求）：返回要问用户的“主机名:端口”，其他错误返回 null。 */
export function httpToConfirm(e: unknown): string | null {
  const m = e as Partial<Msg> | null;
  return m?.key === "ui.sync.http.ask" ? m.params!.host : null;
}

/** 后端错误 → 可显示文本：先识别 Msg 结构，再兼容旧的纯字符串。 */
export function errText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e && typeof e === "object" && "key" in e && "params" in e) return msgText(e as Msg);
  return e instanceof Error ? e.message : JSON.stringify(e);
}
