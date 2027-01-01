use mousetroke_core::gradient::Palette;
use mousetroke_core::schema::{Action, MouseButton};
use mousetroke_core::vars::Vars;

/// 手势开始时锁定的目标数据；窗口标识由宿主解释，不携带平台句柄类型。
#[derive(Debug, Clone)]
pub struct Target {
    /// 平台窗口标识，仅原样回传宿主与写入 MS_WID。
    pub wid: usize,
    pub pid: u32,
    /// 目标程序完整路径（可能取不到）。
    pub exe: Option<String>,
    pub is_desktop: bool,
    /// 目标窗口类别，用于捕获日志。
    pub class: String,
    /// 按键发给当前前台窗口，不先激活这个目标（触发角：角落下的窗口不是要操作的对象，#166）。
    pub keep_focus: bool,
}

/// 轨迹/标签绘制面。全部方法在引擎线程调用；输入回调内须快速返回，
/// 不得等待、无界分配或 panic；绘制与标签实现沿用宿主的有界缓冲策略。
pub trait Canvas {
    /// 设置轨迹颜色；配置更新或捕获开始/结束时调用。
    fn set_color(&mut self, color: &str);
    /// 把本次已画的轨迹连同之后要画的都换成 `color`（#274）；输入回调调用，须快速返回。
    /// `gradient` 为真时恢复 [`Self::set_gradient`] 的渐变（没设就是纯色），否则整条都用 `color`。
    fn recolor(&mut self, color: &str, gradient: bool);
    /// 设置沿轨迹渐变的颜色（#276），`None` 为纯色；不透明度仍取自轨迹颜色。配置更新时调用。
    /// `recolors` 表示画的过程中可能换色，恢复渐变所需的内存在这里准备，不在输入回调里分配。
    fn set_gradient(&mut self, palette: Option<Box<Palette>>, recolors: bool);
    /// 设置轨迹宽度；配置更新时调用。
    fn set_width(&mut self, width_px: f64);
    /// 设置轨迹是否带光晕（#269）；配置更新时调用。本来就只画纯色线的平台不用实现。
    fn set_glow(&mut self, _on: bool) {}
    /// 设置提示文字大小；配置更新时调用。
    fn set_label_font_size(&mut self, size_px: u32);
    /// 设置文字提示的背景颜色（#331），`outline` 为真时，太淡就由宿主给文字描边；配置更新时调用。
    fn set_label_background(&mut self, color: &str, outline: bool);
    /// 在屏幕坐标开始一次绘制；输入回调调用，须快速返回。
    fn start_session(&mut self, x: i32, y: i32);
    /// 追加屏幕坐标轨迹点；高频输入回调调用，不得无界扩容。
    fn line_to(&mut self, x: i32, y: i32);
    /// 立即清除本次轨迹；输入回调或计时器调用。
    fn finish(&mut self);
    /// 开始轨迹淡出；输入回调调用，不得等待动画完成。
    fn fade_out(&mut self);
    /// 推进一帧淡出；引擎线程的绘制定时器调用。
    fn tick_fade(&mut self);
    /// 在屏幕坐标绘制标签；输入回调或提示定时器调用，须快速返回。
    fn draw_label(&mut self, text: &str, x: i32, y: i32, color: &str);
    /// 在屏幕坐标 (x, y) 所在的屏幕上显示音量（%），取代当前标签（#315）；清除用 [`Self::clear_label`]。
    /// 同一位置已经显示着同样的音量时不必重画。彩蛋会给出 0..=100 以外的值（-100..=200）。
    /// 只有 [`Host::volume_bar_hidden_at`] 会返回 true 的平台用得到。
    fn draw_volume(&mut self, _level: i32, _x: i32, _y: i32) {}
    /// 音量彩蛋走满（刚画完 200 或 -100）：提示就地烧毁或摔碎，轨迹一并清掉。动画自行播放，不得等待。
    fn end_volume(&mut self) {}
    /// 清除标签；输入回调或计时器调用。
    fn clear_label(&mut self);
    /// 返回缓存的虚拟屏矩形 (x, y, w, h)；输入回调内频繁查询。
    fn virtual_rect(&self) -> (i32, i32, i32, i32);
}

/// 引擎对系统的查询与副作用，全部从引擎线程调用。输入回调内的方法
/// 必须快速返回，不得等待、无界分配或 panic；补发与动作执行必须异步，避免重入钩子。
pub trait Host {
    /// 各显示器的完整矩形 (x, y, w, h)，与鼠标事件同一坐标系；屏幕边角据此判定。
    /// 引擎在启动和显示器布局变化时读取并缓存，不在输入回调内调用。
    /// 空表示未知，按覆盖层的虚拟屏整体判断。
    fn screens(&self) -> Vec<mousetroke_core::edge::ScreenRect> {
        Vec::new()
    }
    /// 由桌面单独报告驻留后的角落，按键手势中的移动不参与边角识别。
    fn external_corners(&self) -> bool {
        false
    }
    /// 查询屏幕坐标下的目标；输入回调调用，须快速返回。
    fn target_at(&self, x: i32, y: i32) -> Target;
    /// 判断设置界面/系统外壳等应直接放行的目标；按键捕获前调用。
    fn ignore_target(&self, target: &Target) -> bool;
    /// 桌面手势的动作在起笔处生效（Mac）：在屏幕边上停住后沿边移开再按键，涉及桌面时以按下处的目标和坐标为准。
    fn retarget_desktop_on_edge_press(&self) -> bool {
        false
    }
    /// 目标是否为本程序的设置窗口（不含引擎自身的窗口）；录制画布区域据此放行。
    fn is_settings_target(&self, _target: &Target) -> bool {
        false
    }
    /// 查询目标标题以构建变量；捕获开始的输入回调调用，须快速返回。
    fn window_title(&self, wid: usize) -> String;
    /// 查询前台全屏目标；None 表示非全屏，目标 exe 不可读时仍返回 Some。
    /// 输入回调调用，须快速返回。
    fn fullscreen_target(&self) -> Option<Target>;
    /// 异步补发触发键：click 为按下+抬起，否则只补发按下；输入回调不得等待。
    fn replay(&self, btn: MouseButton, click: bool);
    /// 异步执行动作；输入回调只投递，实际注入、脚本、菜单等在平台工作线程执行。
    fn execute(&self, action: Action, target: Option<Target>, vars: Vars, pos: (i32, i32));
    /// “按住左键 + 键”（#163）：补发 `btn` 抬起，再执行动作（可无）。抬起会被目标程序当成单击，
    /// 动作在单击之后执行才不会被它冲掉（#181）；要读选中文字的动作（`vars::reads_selection`）
    /// 先读好再补发抬起，读取最多约 500 ms。须异步，输入回调不得等待。
    fn release_then_execute(&self, action: Option<Action>, target: Option<Target>, vars: Vars, pos: (i32, i32), btn: MouseButton);
    /// 在 (x, y) 调音量时看不到系统自带的音量条，要由手势提示显示音量（#315）；输入回调调用，须快速返回。
    fn volume_bar_hidden_at(&self, _x: i32, _y: i32) -> bool {
        false
    }
    /// 返回所在显示器工作区内的标签中心点；输入回调或提示定时器调用，须快速返回。
    fn label_anchor(&self, x: i32, y: i32) -> (i32, i32);
    /// (x, y) 所在显示器的工作区与缩放，「显示手势列表」面板据此定位、绘制；打开面板时调用，须快速返回。
    fn panel_area(&self, x: i32, y: i32) -> mousetroke_core::panel::Area;
    /// 显示或重画「显示手势列表」面板：置顶、不抢焦点（原前台窗口不变），放在 `panel.origin`。
    /// 输入回调（悬停换行、滚动、展开）内调用，须快速返回。
    fn show_panel(&self, panel: &mousetroke_core::panel::Panel);
    /// 关闭面板；输入回调内调用。
    fn hide_panel(&self);
    /// 创建绘制面；仅启动与显示器布局变化时调用，不在输入回调内重建。
    fn new_canvas(&self, color: &str, width: f64) -> Option<Box<dyn Canvas>>;
    /// 投递固定大小校准样本；输入回调调用，队列满时丢弃，不得等待或写盘。
    fn shape_sample(&self, encoded: Vec<i32>);
    /// 本地日期时间（使用统计按它分天、分小时）；触发时调用，须快速返回。None = 不记统计。
    fn local_now(&self) -> Option<mousetroke_core::action_datetime::LocalDateTime> {
        None
    }
    /// 前台窗口作为目标（悬浮按钮起笔时用，#215）；不支持的平台返回 `None`。
    fn foreground_target(&self) -> Option<Target> {
        None
    }
    /// 查询当前光标；提示定时器和打开手势列表面板时调用，须快速返回。
    fn cursor_pos(&self) -> (i32, i32);
    /// 当前按住的修饰键，统一为不分左右的虚拟键码，按 Ctrl 0x11、Shift 0x10、Alt 0x12、Win/⌘ 0x5B 的顺序（#72）。
    fn held_modifiers(&self) -> Vec<u16> {
        Vec::new()
    }
    /// 某类修饰键此刻是否按住（忽略键用，#249）；`class` 为不分左右的键码，含 Windows 的 Win 键。
    fn modifier_down(&self, class: u16) -> bool {
        self.held_modifiers().contains(&class)
    }
    /// 松开用户此刻按着的修饰键，返回松开的键码（引擎吞掉它们随后的物理抬起与自动重复）。
    /// 每次执行手势前调用，否则发出的按键会叠上它们：按着 Alt 时 Ctrl+= 成了 Ctrl+Alt+=（#72）。
    fn release_held_modifiers(&self) -> Vec<u16> {
        Vec::new()
    }
    /// 查询系统首选语言；仅启动/配置热加载调用。
    fn system_langs(&self) -> Vec<String>;
    /// 语言变化后刷新平台菜单；仅启动/配置热加载调用。
    fn refresh_texts(&self);
    /// 空闲时归还工作集；仅提示定时器调用，默认无需处理。
    fn trim_memory(&self) {}
    /// 在 (x, y) 所在的显示器上播放趣味特效（涂鸦彩蛋用）；须立即返回，正在播放时可忽略。
    fn play_effect(&self, _effect: mousetroke_core::presets::native::FunEffect, _x: i32, _y: i32) {}
}
