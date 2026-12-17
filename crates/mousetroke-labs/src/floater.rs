//! 悬浮按钮的按下判定（#215），纯逻辑：按下后是起笔画手势、长按移动按钮、长按弹菜单，还是轻点。
//!
//! - 长按时长之内离按下点超过阈值：起笔，把按下以来的点全部交出去（识别从按下点算起，不截掉按钮里那一小段）。
//! - 到长按时长还没超过：进入移动（锁定时改为等松开弹菜单）；移动中没拖动就松开也弹菜单。
//! - 长按时长之内松开、没超过阈值：轻点，什么都不做。
//!
//! 时间用输入事件自带的毫秒时间戳，不用处理消息时的时钟：消息排队时不会把起笔误判成长按。
//! 坐标是屏幕像素；阈值由调用方按起笔处显示器的缩放换算好传进来。

/// 起笔阈值（逻辑像素）：静止按住时手指的自然抖动不到这么大。
pub const START_DIP: f32 = 10.;

#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// 起笔：从按下点开始的全部点（第一个是按下点）。
    Begin(Vec<(i32, i32)>),
    /// 画手势中的新点。
    Draw(i32, i32),
    /// 抬起，交给识别。
    End,
    /// 中途被打断（指针被系统收回等）：不识别、不执行。
    Cancel,
    /// 进入移动状态（按钮放大一点提示）。
    MoveStart,
    /// 按钮左上角跟着手指走：(dx, dy) 是相对按下点的位移。
    MoveTo(i32, i32),
    /// 移动结束；拖动过才需要保存位置。
    MoveEnd { moved: bool },
    /// 弹出菜单。
    Menu,
}

#[derive(Debug, Clone, PartialEq)]
enum Phase {
    Idle,
    /// 按下了，还不知道是起笔、长按还是轻点。
    Pending { points: Vec<(i32, i32)> },
    Drawing,
    Moving { moved: bool },
    /// 锁定时长按到时：等松开弹菜单。
    Held,
}

#[derive(Debug, Clone)]
pub struct Press {
    phase: Phase,
    origin: (i32, i32),
    start: u64,
    /// 起笔阈值（屏幕像素）。
    threshold: f32,
    long_ms: u64,
    locked: bool,
}

impl Default for Press {
    fn default() -> Self {
        Self { phase: Phase::Idle, origin: (0, 0), start: 0, threshold: START_DIP, long_ms: 500, locked: false }
    }
}

impl Press {
    pub fn idle(&self) -> bool {
        self.phase == Phase::Idle
    }

    pub fn drawing(&self) -> bool {
        self.phase == Phase::Drawing
    }

    /// 按下。`threshold` 为起笔阈值（屏幕像素），`long_ms` 为长按时长。已有一次按下在进行时忽略（只认第一根手指）。
    pub fn down(&mut self, x: i32, y: i32, at: u64, threshold: f32, long_ms: u64, locked: bool) -> bool {
        if !self.idle() {
            return false;
        }
        *self = Self { phase: Phase::Pending { points: vec![(x, y)] }, origin: (x, y), start: at, threshold, long_ms, locked };
        true
    }

    /// 时间到了长按时长（定时器或新事件到来时调用）：还在判定中就转成移动或等菜单。
    pub fn tick(&mut self, at: u64) -> Option<Out> {
        if !matches!(self.phase, Phase::Pending { .. }) || at.saturating_sub(self.start) < self.long_ms {
            return None;
        }
        if self.locked {
            self.phase = Phase::Held;
            None
        } else {
            self.phase = Phase::Moving { moved: false };
            Some(Out::MoveStart)
        }
    }

    pub fn moved(&mut self, x: i32, y: i32, at: u64) -> Vec<Out> {
        let mut out: Vec<Out> = self.tick(at).into_iter().collect();
        let (dx, dy) = (x - self.origin.0, y - self.origin.1);
        let far = ((dx * dx + dy * dy) as f32).sqrt() >= self.threshold;
        match &mut self.phase {
            Phase::Pending { points } => {
                points.push((x, y));
                if far {
                    let points = std::mem::take(points);
                    self.phase = Phase::Drawing;
                    out.push(Out::Begin(points));
                }
            }
            Phase::Drawing => out.push(Out::Draw(x, y)),
            Phase::Moving { moved } => {
                *moved |= far;
                if *moved {
                    out.push(Out::MoveTo(dx, dy));
                }
            }
            Phase::Idle | Phase::Held => {}
        }
        out
    }

    pub fn up(&mut self, at: u64) -> Vec<Out> {
        let mut out: Vec<Out> = self.tick(at).into_iter().collect();
        match std::mem::replace(&mut self.phase, Phase::Idle) {
            Phase::Drawing => out.push(Out::End),
            Phase::Moving { moved: true } => out.push(Out::MoveEnd { moved: true }),
            Phase::Moving { moved: false } => {
                out.push(Out::MoveEnd { moved: false });
                out.push(Out::Menu);
            }
            Phase::Held => out.push(Out::Menu),
            Phase::Idle | Phase::Pending { .. } => {}
        }
        out
    }

    /// 被打断：画到一半的取消，移动中的放弃（调用方恢复原位置）。
    pub fn cancel(&mut self) -> Option<Out> {
        match std::mem::replace(&mut self.phase, Phase::Idle) {
            Phase::Drawing => Some(Out::Cancel),
            Phase::Moving { .. } => Some(Out::MoveEnd { moved: false }),
            _ => None,
        }
    }
}

// ------------------------------------------------------------ 绘制

use resvg::tiny_skia as sk;
pub use sk::Pixmap;

/// 配置里自定义图片的前缀：设置页裁剪后存成 PNG 图片数据（和分组图标同一套）。
pub const DATA_PREFIX: &str = "data:image/png;base64,";

/// 自定义图片（`data:image/png;base64,…`）解码成像素；空、格式不对或解不出时返回 `None`（用默认图标）。
pub fn decode(data_url: &str) -> Option<sk::Pixmap> {
    let png = base64_decode(data_url.trim().strip_prefix(DATA_PREFIX)?)?;
    sk::Pixmap::decode_png(&png).ok()
}

/// 像素编码成 `data:image/png;base64,…`（设置页预览用）。
pub fn data_url(pm: &sk::Pixmap) -> Option<String> {
    Some(format!("{DATA_PREFIX}{}", base64_encode(&pm.encode_png().ok()?)))
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= chunk.len() { B64[((n >> (18 - 6 * i)) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let text = text.trim_end_matches('=').as_bytes();
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for c in text {
        acc = acc << 6 | B64.iter().position(|b| b == c)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// 程序图标里的折线（32 格坐标），见 mousetroke-win 的托盘图标。
const ICON_LINE: [(f32, f32); 4] = [(7., 11.), (13.5, 21.), (19., 13.), (25., 21.)];

/// 按钮图像：`side`×`side` 像素，预乘 BGRA（`A<<24 | R<<16 | G<<8 | B`）。
/// 没有自定义图片时画默认图标（和程序图标一样的蓝底白折线）；`moving` 时加一圈强调色表示正在移动。
pub fn render(side: u32, image: Option<&sk::Pixmap>, moving: bool) -> Vec<u32> {
    render_pixmap(side, image, moving).map_or_else(Vec::new, |pm| pm.pixels().iter().map(|p| u32::from_be_bytes([p.alpha(), p.red(), p.green(), p.blue()])).collect())
}

/// 同 [`render`]，直接给出像素图（设置页预览编码成 PNG 用）。
pub fn render_pixmap(side: u32, image: Option<&sk::Pixmap>, moving: bool) -> Option<sk::Pixmap> {
    let mut pm = sk::Pixmap::new(side, side)?;
    let s = side as f32;
    let paint = |r: u8, g: u8, b: u8, a: u8| {
        let mut p = sk::Paint::default();
        p.set_color_rgba8(r, g, b, a);
        p.anti_alias = true;
        p
    };
    let stroke = |width: f32| sk::Stroke { width, line_cap: sk::LineCap::Round, line_join: sk::LineJoin::Round, ..Default::default() };
    let id = sk::Transform::identity();
    match image {
        Some(img) => {
            // 等比缩放进方框、居中；透明部分保留原样（命中由平台按整个方框处理）
            let k = s / img.width().max(img.height()) as f32;
            let (x, y) = ((s - img.width() as f32 * k) / 2., (s - img.height() as f32 * k) / 2.);
            let quality = sk::PixmapPaint { quality: sk::FilterQuality::Bicubic, ..Default::default() };
            pm.draw_pixmap(0, 0, img.as_ref(), &quality, sk::Transform::from_row(k, 0., 0., k, x, y), None);
        }
        None => {
            // 和程序图标一样：蓝底 + 白色折线（↘↗），画在圆钮上
            if let Some(circle) = sk::PathBuilder::from_circle(s / 2., s / 2., s / 2. - 1.) {
                pm.fill_path(&circle, &paint(0, 158, 242, 255), sk::FillRule::Winding, id, None);
            }
            let mut pb = sk::PathBuilder::new();
            // 图标 32 格里的折线 (7,11) (13.5,21) (19,13) (25,21)，居中放进圆里
            let k = s * 0.68 / 32.;
            let (ox, oy) = (s / 2. - 16. * k, s / 2. - 16. * k);
            let mut points = ICON_LINE.iter().map(|&(x, y)| (ox + x * k, oy + y * k));
            if let Some((x, y)) = points.next() {
                pb.move_to(x, y);
            }
            for (x, y) in points {
                pb.line_to(x, y);
            }
            if let Some(path) = pb.finish() {
                pm.stroke_path(&path, &paint(255, 255, 255, 255), &stroke(3.8 * k), id, None);
            }
        }
    }
    if moving {
        // 白圈加细黑边：蓝底默认图标和各种自定义图片上都看得清
        if let Some(ring) = sk::PathBuilder::from_circle(s / 2., s / 2., s / 2. - s * 0.05) {
            pm.stroke_path(&ring, &paint(20, 20, 20, 160), &stroke(s * 0.1), id, None);
            pm.stroke_path(&ring, &paint(255, 255, 255, 255), &stroke(s * 0.06), id, None);
        }
    }
    Some(pm)
}

/// 按不透明度（%）缩放预乘像素。`keep_hit` 时把算完是 0 的像素补成 alpha 1：
/// 肉眼看不见，但分层窗口在 alpha 为 0 处会穿透，补了以后整个方框都能按到。
/// 必须先缩放再补：先补 1 再缩放，20% 时又会被算回 0。
pub fn fade(px: &mut [u32], opacity: u8, keep_hit: bool) {
    let o = opacity.min(100) as u32 * 255 / 100;
    for p in px {
        let scaled = [0, 8, 16, 24].into_iter().fold(0, |q, shift| q | ((((*p >> shift) & 255) * o + 127) / 255) << shift);
        *p = if scaled >> 24 == 0 && keep_hit { 0x0100_0000 } else { scaled };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fade_scales_premultiplied_pixels_and_keeps_the_whole_box_clickable() {
        let mut px = vec![0xff_ff_ff_ff, 0x01_01_01_01, 0, 0x80_40_20_10];
        fade(&mut px, 20, true);
        assert_eq!(px[0], 0x33_33_33_33);
        assert_eq!(px[1], 0x01_00_00_00, "极淡像素缩放后归零，补回 alpha 1");
        assert_eq!(px[2], 0x01_00_00_00, "完全透明的角也补，整个方框都能按到");
        assert_eq!(px[3], 0x1a_0d_06_03);
        let mut px = vec![0xff_ff_ff_ff, 0];
        fade(&mut px, 0, false);
        assert_eq!(px, [0, 0], "画手势时设成 0% 允许真正透明");
    }

    #[test]
    fn default_icon_is_a_round_button_and_moving_adds_a_ring() {
        let px = render(56, None, false);
        assert_eq!(px.len(), 56 * 56);
        assert_eq!(px[0] >> 24, 0, "圆外的角是透明的");
        assert!(px[28 * 56 + 10] >> 24 > 200, "圆内不透明");
        assert_ne!(render(56, None, true), px);
    }

    #[test]
    fn custom_images_round_trip_through_png_data_urls_and_fit_inside_the_box() {
        let mut img = sk::Pixmap::new(20, 10).unwrap();
        img.fill(sk::Color::from_rgba8(255, 0, 0, 255));
        let url = data_url(&img).unwrap();
        assert!(url.starts_with(DATA_PREFIX));
        let back = decode(&url).expect("png data url");
        assert_eq!((back.width(), back.height()), (20, 10));
        assert!(decode("").is_none());
        assert!(decode("data:image/jpeg;base64,AAAA").is_none(), "只认 PNG 图片数据");
        assert!(decode(&format!("{DATA_PREFIX}!!!")).is_none());
        // 宽图等比缩进方框：上下留透明，中间是图
        let px = render(40, Some(&back), false);
        assert_eq!(px[0] >> 24, 0);
        assert_eq!(px[20 * 40 + 20], 0xffff0000);
    }

    #[test]
    fn soft_edged_images_still_produce_a_preview() {
        // 圆形裁切的图片边缘是半透明的；双三次缩放在这里会略微越界，预览不能因此整张丢掉
        let mut img = sk::Pixmap::new(216, 216).unwrap();
        let mut paint = sk::Paint::default();
        paint.set_color_rgba8(250, 200, 30, 255);
        paint.anti_alias = true;
        let circle = sk::PathBuilder::from_circle(108., 108., 108.).unwrap();
        img.fill_path(&circle, &paint, sk::FillRule::Winding, sk::Transform::identity(), None);
        let url = data_url(&img).unwrap();
        for side in [40, 56, 72, 144] {
            let pm = render_pixmap(side, decode(&url).as_ref(), false).unwrap();
            assert!(data_url(&pm).is_some_and(|u| u.len() > DATA_PREFIX.len()));
        }
    }

    #[test]
    fn base64_matches_the_standard_alphabet_and_padding() {
        for (raw, text) in [(&b""[..], ""), (b"f", "Zg=="), (b"fo", "Zm8="), (b"foo", "Zm9v"), (b"foob", "Zm9vYg==")] {
            assert_eq!(base64_encode(raw), text);
            assert_eq!(base64_decode(text).unwrap(), raw);
        }
    }

    fn press(locked: bool) -> Press {
        let mut p = Press::default();
        assert!(p.down(100, 100, 1000, 10., 500, locked));
        p
    }

    #[test]
    fn moving_past_the_threshold_starts_a_stroke_from_the_press_point() {
        let mut p = press(false);
        assert_eq!(p.moved(103, 100, 1010), vec![]);
        assert_eq!(p.moved(106, 104, 1020), vec![]);
        assert_eq!(p.moved(110, 106, 1030), vec![Out::Begin(vec![(100, 100), (103, 100), (106, 104), (110, 106)])]);
        assert!(p.drawing());
        assert_eq!(p.moved(300, 106, 1800), vec![Out::Draw(300, 106)], "起笔后再久也不会转成移动");
        assert_eq!(p.up(1900), vec![Out::End]);
        assert!(p.idle());
    }

    #[test]
    fn jitter_back_and_forth_does_not_start_a_stroke() {
        let mut p = press(false);
        for (i, dx) in [9, -9, 9, -9, 9].into_iter().enumerate() {
            assert_eq!(p.moved(100 + dx, 100, 1000 + 20 * i as u64), vec![]);
        }
        assert_eq!(p.up(1200), vec![], "轻点什么都不做");
    }

    #[test]
    fn holding_still_enters_move_and_dragging_moves_the_button() {
        let mut p = press(false);
        assert_eq!(p.tick(1499), None);
        assert_eq!(p.tick(1500), Some(Out::MoveStart));
        assert_eq!(p.moved(104, 100, 1600), vec![], "移动状态下也先过阈值，手抖不算拖动");
        assert_eq!(p.moved(140, 80, 1700), vec![Out::MoveTo(40, -20)]);
        assert_eq!(p.up(1800), vec![Out::MoveEnd { moved: true }]);
    }

    #[test]
    fn a_long_press_released_without_dragging_opens_the_menu() {
        let mut p = press(false);
        // 定时器还没来得及触发，抬起事件的时间已经过了长按时长
        assert_eq!(p.up(1600), vec![Out::MoveStart, Out::MoveEnd { moved: false }, Out::Menu]);
    }

    #[test]
    fn a_late_move_event_is_judged_by_its_own_timestamp() {
        let mut p = press(false);
        // 消息排队：处理时已过长按时长，但移动事件本身发生在 490 ms
        assert_eq!(p.moved(115, 100, 1490), vec![Out::Begin(vec![(100, 100), (115, 100)])]);
        let mut p = press(false);
        assert_eq!(p.moved(115, 100, 1520), vec![Out::MoveStart, Out::MoveTo(15, 0)]);
    }

    #[test]
    fn locked_buttons_open_the_menu_on_long_press_and_never_move() {
        let mut p = press(true);
        assert_eq!(p.tick(1500), None);
        assert_eq!(p.moved(160, 100, 1600), vec![]);
        assert_eq!(p.up(1700), vec![Out::Menu]);
        // 锁定时照样能起笔
        let mut p = press(true);
        assert_eq!(p.moved(120, 100, 1100), vec![Out::Begin(vec![(100, 100), (120, 100)])]);
    }

    #[test]
    fn only_the_first_press_counts_and_cancel_reports_what_was_interrupted() {
        let mut p = press(false);
        assert!(!p.down(200, 200, 1010, 10., 500, false), "第二根手指不接管");
        p.moved(120, 100, 1020);
        assert_eq!(p.cancel(), Some(Out::Cancel));
        assert!(p.idle());
        let mut p = press(false);
        p.tick(1500);
        assert_eq!(p.cancel(), Some(Out::MoveEnd { moved: false }));
        let mut p = press(false);
        assert_eq!(p.cancel(), None);
    }
}
