import type { Platform } from "./platform";
// 与 mousetroke-core::schema 一一对应（snake_case JSON）。

/** 内置的"建议禁用手势"程序。`path` = 本机找到的位置（未安装为 null）。 */
export interface PresetApp {
  exe: string;
  name: string;
  category: string;
  /** 显示名的词条键（preset.app.*）；界面按它翻译，name 只作回落。 */
  name_key?: string;
  /** 类别的词条键（preset.category.*）。 */
  category_key?: string;
  path: string | null;
}

export interface AppInfo {
  version: string;
  exePath: string;
  configPath: string;
  logPath: string;
  /** 便携版：数据保存在 exe 旁的 data 文件夹（或 mousetroke.ini 指定的目录）。 */
  portable: boolean;
  /** 运行数据（日志、统计、界面缓存）所在文件夹：便携版 `local=` 指定的本机文件夹，否则为配置文件夹。 */
  runtimeDir: string;
  /** runtimeDir 是否由 `local=` 指定（不随便携版文件夹同步）。 */
  runtimeLocal: boolean;
}

export type MouseButton = "left" | "right" | "middle" | "x1" | "x2";

/** 序列化的键标签：`mouse:right` / `kb:<VK>` / `wheel:<±1>` */
export type KeyTag = string;

export type Step =
  | { type: "press"; key: KeyTag }
  | { type: "trace"; points: number[] }
  | { type: "shape"; templates: number[][] }
  | { type: "edge"; edge: number }
  | { type: "wheel"; horizontal: boolean }
  /** 侧键长按（#209）：只跟在侧键（可带修饰键）后面，作为最后一步。 */
  | { type: "long_press" };

export type SendMode = "down_up" | "mapping" | "toggle" | "down" | "up";
export type IfRunning = "activate" | "send_keys" | "run_again";
export type WindowOpKind = "toggle_maximize" | "minimize" | "close" | "toggle_topmost";

export type AdvancedAction =
  | { type: "key_sequence"; keys: string; mode?: SendMode; secured?: boolean }
  | { type: "shell"; script: string }
  | { type: "lua"; code: string }
  | { type: "open_url"; url_template: string; browser?: string | null; search?: boolean }
  | { type: "menu"; columns: number; items: MenuItem[] }
  | {
      type: "launch_app";
      exe: string;
      args?: string | null;
      elevate?: boolean;
      win_class?: string | null;
      win_title?: string | null;
      regex?: boolean;
      if_running?: IfRunning;
      activate_by_identity?: boolean;
    }
  | { type: "window_op"; op: WindowOpKind; allow_child?: boolean }
  | { type: "system_key"; key: string; step?: number };

export interface PresetAction { type: "preset"; id: string; params?: Record<string, unknown> }
/** 原始未来类型直接往返；界面通过类型守卫展示只读卡片，不增加 JSON 包装。 */
export interface UnknownAction { type: string; [key: string]: unknown }
export type Action = AdvancedAction | PresetAction | UnknownAction;

export const ADVANCED_ACTION_TYPES = ["key_sequence", "shell", "lua", "open_url", "menu", "launch_app", "window_op", "system_key"] as const;
export function isAdvancedAction(action: Action): action is AdvancedAction {
  return (ADVANCED_ACTION_TYPES as readonly string[]).includes(action.type);
}
export function isPresetAction(action: Action): action is PresetAction {
  return action.type === "preset" && "id" in action && typeof action.id === "string";
}

export type PresetParamKind =
  | { type: "text" | "multiline_text" | "url" | "app" | "elevate" | "prompt" | "llm" }
  | { type: "choice"; choices: { value: string; label_key: string }[] }
  | { type: "number"; min: number; max: number; step: number }
  | { type: "path"; kind: "folder" | "file" };
export type PresetImplementation =
  | { status: "implemented"; value: { type: string; value?: unknown } }
  | { status: "unsupported" | "pending"; value: { reason_key: string } };
export interface ActionPreset {
  id: string;
  category: "browser" | "edit" | "text" | "window" | "desktop" | "capture" | "media" | "open" | "fun" | "mousetroke";
  name_key: string;
  description_key: string;
  linux_description_key?: string | null;
  aliases_key: string;
  platform_notes?: Record<Platform, string | null>;
  params: { name: string; label_key: string; kind: PresetParamKind; visible_when?: { param: string; equals: string } | null; default: { kind: "literal"; value: string } | { kind: "search_engine" } | { kind: "optional" } }[];
  windows: PresetImplementation;
  macos: PresetImplementation;
  linux: PresetImplementation;
  advanced_expansion: Record<Platform, boolean> & { reason_key: string };
}
export interface ActionCatalog {
  presets: ActionPreset[];
  defaults: Record<string, Record<string, unknown>>;
  /** "常用"分类：内置默认配置用到的预置动作，加上输入文字、搜索选中文字、打开网站。 */
  commonPresetIds: string[];
  knownActionTypes: string[];
  unknownActionKey: string;
}

export interface MenuItem {
  label: string;
  action: Action;
  /** 图标：内置图标名、"app:<程序身份>"、PNG 图片数据，或 "none" 不显示；不写为自动（见 menuIcon.ts）。 */
  icon?: string;
  /** 上方有分隔线。 */
  divider?: boolean;
}

export interface Binding {
  /** 持久标识（使用统计按它累计）；界面里与 uiId 相同，写盘时由 uiId 写回。 */
  id?: string;
  /** 界面标识：载入时取 id，新建/复制时换新；写入时作为 id 保存。 */
  uiId?: string;
  actionUnselected?: boolean;
  /** 仅界面使用；标记从磁盘载入的绑定（加载/导入），未形成手势时仍允许保持启用（导入的单击手势）。 */
  loaded?: boolean;
  /** 草稿：持久化为停用，模式完成且已选动作后自动启用。 */
  draft?: boolean;
  name: string;
  /** 内置名称的词条键；存在且未被用户改名时按当前语言显示。 */
  name_key?: string;
  /** 上一次自动填入的动作名（用户没改名时跟随新动作）。 */
  lastActionName?: string;
  /** 引用的手势库 id；缺省 = 本程序专用。有引用时 pattern 必须与库中一致（见 library.ts）。 */
  gesture?: string;
  pattern: Step[];
  action: Action;
  execute_on_match: boolean;
  hide_label: boolean;
  secured: boolean;
  /** 停用：保留但不参与识别。缺省 = 启用 */
  disabled?: boolean;
  /** 添加时间（Unix 秒），按“最近添加”排序用；内置、导入和旧配置里的没有。 */
  added_at?: number;
}

export type ScopeKind = "global" | "app" | "special" | "group";

export interface AppMatch {
  exe: string;
  win_class?: string | null;
  win_title?: string | null;
  regex?: boolean;
  /** 分组成员在侧栏组内的手动排序序号（#193）；没有时按名称排。 */
  order?: number;
}

export type FullscreenPolicy = "inherit" | "allow" | "pause";

export interface Scope {
  id: string;
  name: string;
  /** 内置名称的词条键（builtin.scope.*）。 */
  name_key?: string;
  kind: ScopeKind;
  app?: AppMatch;
  special?: "desktop" | "taskbar";
  /** 分组成员（kind = group）。 */
  members?: AppMatch[];
  /** 分组图标：内置图标键，或 "app:<成员程序身份>"。 */
  icon?: string;
  /** 缺省 = true */
  inherit_global?: boolean;
  fullscreen_policy?: FullscreenPolicy;
  /** 侧栏手动排序的序号（分组之间、不在分组里的程序之间，#193）；没有时按名称（分组按配置顺序）。 */
  order?: number;
  /** 在这个程序里禁用所有手势（含通用手势与屏幕边角）。缺省 = false */
  disabled?: boolean;
  /** 直接交给程序、不触发手势的鼠标键（#290）；程序与分组取并集。 */
  disabled_buttons?: MouseButton[];
  bindings: Binding[];
}

export interface LabsSettings {
  acknowledged: boolean;
  excluded_apps: string[];
  keyviz: {
    enabled: boolean;
    mode: "shortcuts" | "controls" | "all";
    clicks: boolean;
    wheel: boolean;
    collapse: boolean;
    position: string;
    size: number;
    light: boolean;
    opacity: number;
    hold_ms: number;
    rows: number;
  };
  pet: {
    enabled: boolean;
    key_mode?: LabsSettings["keyviz"]["mode"];
    show_keys: boolean;
    show_mouse: boolean;
    show_pad: boolean;
    click_through: boolean;
    character: string;
    mouse: string;
    pad: string;
    board: string;
    layout: string;
    enter: string;
    legends: string;
    size: number;
    position: string;
    display: string;
    offset: [number, number];
  };
  floater: {
    enabled: boolean;
    size: number;
    idle_opacity: number;
    drawing_opacity: number;
    position: string;
    display: string;
    offset: [number, number];
    button: "right" | "middle" | "x1" | "x2";
    locked: boolean;
    image: string;
  };
}

export interface Settings {
  labs?: LabsSettings;
  update_check?: boolean;
  /** 发现新版本时是否打开窗口提示。缺省 = true */
  update_notify?: boolean;
  /** 彩蛋：乱画到手势超长时扔一颗炸弹。缺省 = true */
  scribble_bomb?: boolean;
  /** 弹出菜单的样式标识，缺省 = 第一种；不认识的也按第一种显示 */
  menu_style?: string;
  /** 缺省 = standard */
  menu_size?: "compact" | "standard" | "large";
  /** auto | zh-CN | en-US */
  language?: string;
  /** 缺省 = system */
  theme?: "system" | "light" | "dark";
  drag_timeout_ms: number;
  drag_timeout_hint: boolean;
  /** 没写时引擎按 500ms（默认值不写出）。 */
  long_press_ms?: number;
  /** 画出轨迹后停住不动超过此时间就取消手势。没写时按 10000ms（默认值不写出），0 = 关闭。 */
  stall_cancel_ms?: number;
  min_stroke_px: number;
  pause_hotkey: string;
  /** 忽略键（#249）：不分左右的修饰键码，按住时按下鼠标键不触发手势。缺省 = 无。 */
  ignore_keys?: number[];
  /** 反转普通鼠标滚轮的竖直方向（#266），仅 macOS。缺省 = false */
  mac_reverse_wheel?: boolean;
  pause_on_fullscreen?: boolean;
  show_tray: boolean;
  trail: { show: boolean; width: number; border: number; /** 轨迹外围的光晕（#269），仅 Windows、Linux，缺省为开。 */ glow?: boolean; /** 还没对上手势时轨迹显示为灰色（#274），缺省为关。 */ gray_unmatched?: boolean; fade_out: boolean; color_normal: string; /** 沿轨迹渐变（#276），缺省为纯色。 */ gradient?: "rainbow" | "duo"; /** 双色渐变的第二种颜色 #RRGGBB，缺省见 Feedback.tsx 的 COLOR_END。 */ color_end?: string };
  label: { show: boolean; /** 画的过程中显示方向箭头（#152），缺省为开。 */ arrows?: boolean; font_size: number; pos: number; border: number; color_normal: string; /** 所有文字提示共用的背景（#331），缺省 #14181CC8。 */ background?: string; /** 背景太淡时给文字描边（#331），缺省为开。 */ outline?: boolean; /** 结束提示停留毫秒（#204），缺省 600。 */ hold_ms?: number };
  /** WebDAV 配置同步（默认坚果云），只在「导入与导出」里手动上传/下载。 */
  webdav?: WebDav;
}

export interface WebDav {
  enabled: boolean;
  url: string;
  username: string;
  password: string;
  path: string;
  /** 确认过可以用明文 http 连接的公网地址（主机名:端口）。 */
  http_ok?: string;
}

/** 手势库中的一个手势：可被多个程序的绑定共享。 */
export interface Gesture {
  id: string;
  /** 用户命名；空 = 按画法自动描述。 */
  name?: string;
  pattern: Step[];
}

export interface Config {
  version: number;
  /** 手势库；为空时后端不写出此字段。 */
  gestures?: Gesture[];
  scopes: Scope[];
  settings: Settings;
}

/** 整理并导入手势的来源（与 core::library::AdoptSource 一致）。 */
export type ImportSource = "global" | "all";

export interface ImportMember {
  scope: number;
  binding: number;
  relation: "seed" | "linked" | "identical" | "equivalent" | "similar";
  /** 与组代表的相似度（相同 / 等效为 1）。 */
  score: number;
  /** 明显相似（≥ 阈值 + MARGIN）。 */
  strong: boolean;
  consistency?: number;
}

export interface ImportGroup {
  existing?: string;
  kind: "identical" | "equivalent" | "similar";
  /** 组代表的 pattern。 */
  pattern: Step[];
  consistency?: number;
  score: number;
  checked: boolean;
  /** 建议以哪个成员为准；缺省 = 组代表。 */
  choice?: number;
  members: ImportMember[];
  merged?: { templates: number[][]; consistency?: number };
}

/** 后端 analyze_gesture_import 的结果；下标对应分析时的配置。 */
export interface ImportPlan {
  source: ImportSource;
  groups: ImportGroup[];
  notes: { scope: number; first: number; second: number }[];
}

export interface EngineStatus {
  running: boolean;
  autostart: boolean;
  exeFound: boolean;
}

/** 应用内更新的进度事件（`update-progress`），对应 mousetroke-core 的 update::Progress。 */
export type UpdateProgress =
  | { phase: "connecting"; mirror: boolean }
  | { phase: "downloading"; received: number; total: number | null; mirror: boolean }
  | { phase: "verifying" | "installing" | "restarting" };

export interface InitState {
  platform: Platform;
  about?: boolean;
  /** 刚通过应用内更新重启时为当前版本号。 */
  updated?: string | null;
  setup?: boolean;
  openPermissions?: boolean;
  permissions?: PermissionStatus;
  permissionPage?: PermissionPage;
  appName?: string;
  configPath: string;
  config: Config;
  configExists: boolean;
  loadError: string | null;
  /** 加载时与手势库不一致、已改为本程序专用的绑定数。 */
  detachedGestureRefs?: number;
  engine: EngineStatus;
  /** 系统首选界面语言列表（后端用 GetUserPreferredUILanguages 取得）。 */
  systemLangs: string[];
  /** 后端按 language + 系统语言解析出的语言标签。 */
  resolvedLang: string;
  actionCatalog?: ActionCatalog;
}

export interface PermissionStatus {
  accessibility: boolean;
  // 监听访问可由辅助功能提供，不等同于单独授予输入监控。
  input_monitoring: boolean;
  screen_recording?: boolean;
  engine_ready?: boolean | null;
}

/** 辅助功能授权页的样子，由后端按 macOS 版本判断。 */
export type PermissionPage = "checkbox" | "accessibility" | "device_control" | "add_app";

export type PermissionName = "accessibility" | "input_monitoring" | "screen_recording";

export interface RunningApp {
  exe: string;
  title: string;
}

/** 弹出菜单样式的颜色（0xRRGGBB 整数）。 */
export interface MenuColors { background: number; border: number; text: number; dim: number; disabled: number; divider: number; icon: number; hover: number; hover_text: number; hover_dim: number }
/** 弹出菜单的样式（后端 menu_styles）。 */
export interface MenuStyle { id: string; name_key: string; light: MenuColors; dark: MenuColors }

/** 新建分组的推荐模板（后端 group_templates）。 */
export interface GroupTemplate {
  id: string;
  name: string;
  name_key: string;
  icon: string;
  members: { exe: string; installed: boolean }[];
}

/** StrokesPlus.net 导入计划（#72，与 core `strokesplus::Plan` 对应）。 */
export interface SpNote { key: string; arg?: string }
export type SpStatus = "ready" | "review" | "unsupported";
export type SpTarget = { type: "global" } | { type: "desktop" } | { type: "app"; exe: string } | { type: "group"; members: string[] };
export interface SpBindingItem {
  id: string;
  name: string;
  category?: string;
  match_count: number;
  sp_active: boolean;
  status: SpStatus;
  notes?: SpNote[];
  binding?: Binding;
  library?: string;
  source: string;
}
export interface SpScopeItem {
  id: string;
  name: string;
  target?: SpTarget;
  rule: string;
  inherit_global: boolean;
  fullscreen_pause: boolean;
  disabled: boolean;
  notes?: SpNote[];
  bindings: SpBindingItem[];
}
export interface SpPlan {
  version: string;
  library: { id: string; name: string; pattern: Step[]; used: boolean }[];
  scopes: SpScopeItem[];
  disabled_apps: { id: string; name: string; rule: string; status: SpStatus; exes?: string[]; notes?: SpNote[]; sp_active: boolean }[];
  unsupported: { name: string; note: SpNote; source?: string }[];
  /** 预览里默认勾选的条目 id（由 core 按规则算好）。 */
  default_selected: string[];
}

/** 导入 Mousetroke 配置文件的计划（core 的 config_import）。位置都指向导入文件或本机配置的 scopes / bindings。 */
export interface ConfigImportBinding {
  id: string;
  index: number;
  /** 需要检查的动作种类：shell、lua、launch_app、open、unknown。 */
  review?: string[];
  /** 目标作用域里画法相同的本机手势位置；勾选即取代。 */
  conflicts?: number[];
  new_gesture?: boolean;
}
export interface ConfigImportScope {
  index: number;
  /** 合并进本机的哪个作用域；没有则新建。 */
  target?: number;
  moves?: { from: number; apps: string[] }[];
  disable_id?: string;
  bindings: ConfigImportBinding[];
}
export interface ConfigImportPreview {
  incoming: Config;
  plan: { scopes: ConfigImportScope[]; default_selected: string[] };
}

/** 大模型服务商目录里的一个模型（见 `llm-vendors.json`）。 */
export interface LlmModel {
  id: string;
  name: string;
  /** `2026-12-04` 或 `2026-12`。 */
  released?: string;
  preview?: boolean;
  /** 下线日期。 */
  retires?: string;
  /** 专门识字的模型。 */
  ocr?: boolean;
  free?: boolean;
}

export interface LlmVendor {
  id: string;
  name: string;
  name_en: string;
  group: "cn" | "cloud" | "global" | "local";
  common?: boolean;
  /** 别名，只用来搜索。 */
  search?: string;
  /** 接口地址，`{名称}` 由 `fields` 里的输入替换。 */
  base: string;
  fields?: ("resource" | "deployment" | "region" | "account_id")[];
  key_url?: string;
  /** 官方怎么说训练用途。 */
  training: "no" | "may" | "varies" | "unknown" | "local";
  privacy_url?: string;
  /** 能从接口读模型列表；没有 `vision` 表示服务商没有标明哪些能看图。 */
  api?: { public?: boolean; vision?: string };
  /** 推荐的模型。 */
  default?: string;
  models: LlmModel[];
}

export interface LlmChoice {
  vendor: string;
  model: string;
  /** 接口地址，只用于自定义和本机的服务。 */
  url: string;
  fields: Record<string, string>;
}

export interface LlmView {
  vendors: LlmVendor[];
  choice: LlmChoice | null;
  /** 存过密钥的服务商，以及密钥所属的域名。 */
  saved: Record<string, string>;
}
