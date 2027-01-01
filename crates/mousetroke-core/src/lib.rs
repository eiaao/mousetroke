//! mousetroke-core —— Mousetroke 核心 crate。
//!
//! 命名约定：
//! - **Scope**：手势的作用域（global / app / special）
//! - **Binding**：一条手势绑定 = `Pattern + Action`
//! - **Pattern**：手势模式，由若干 `Step` 组成（press / trace / shape / edge / wheel）
//! - **Action**：识别成功后执行的动作（含预置动作与未来类型的原始 JSON）
//!
//! 模块：
//! - [`schema`]：原生配置 schema（我们自己的 snake_case JSON 格式）
//! - [`edge`]：屏幕边/角编码（与旧格式 RectEdge/RectCorner 一致）与命中判定
//! - [`legacy`]：旧格式 gestures/prefs.json → 原生配置的导入器（迁移用）
//! - [`config_import`]：导入 Mousetroke 配置文件（预览后勾选合并）
//! - [`library`]：手势库（共享手势的引用维护、内置建库、整理导入分析）
//! - [`cheatsheet`]：「显示手势列表」列出的手势（当前目标可用的，分专属和通用）
//! - [`panel`]：「显示手势列表」面板的布局、命中测试、折叠和滚动
//! - [`menu`]：弹出菜单的布局与交互（Windows、Linux 共用），[`menu_style`]：它的样式与尺寸
//! - [`gradient`]：轨迹渐变的颜色（各平台覆盖层共用）
//! - [`keyseq`]：按键序列语法解析（AutoIt/SendKeys 风格语法）
//! - [`matcher`]：捕获会话 → 步骤序列 → 作用域选择与绑定匹配
//! - [`recognizer`]：轨迹量化与折线匹配
//! - [`shape`]：曲线轨迹归一化与形状模板匹配
//! - [`snip`]：自定义截图的选区、工具条布局和标注模型（平台层负责抓屏与绘制）
//! - [`vars`]：`%MS_*%` 变量系统（含旧格式占位符转换）

pub mod action_datetime;
pub mod action_geometry;
pub mod action_text;
pub mod edge;
pub mod gradient;
pub mod i18n;
pub mod caps;
pub mod cheatsheet;
pub mod config_import;
pub mod keymap;
pub mod label;
pub mod legacy;
pub mod library;
pub mod llm;
pub mod keyseq;
pub mod matcher;
pub mod menu;
pub mod menu_icon;
pub mod menu_style;
pub mod names;
pub mod ocr;
pub mod panel;
pub mod presets;
pub mod recognizer;
pub mod schema;
pub mod shape;
pub mod snip;
pub mod stats;
pub mod strokesplus;
pub mod vars;
pub mod webdav;

pub mod update;
