//! 文字提示的描边（#331）：背景很淡或没有时，给文字加一圈反差色，浅色、深色画面上都看得清。
//! 设置界面的预览用同一套规则，见 Feedback.tsx 的 outline。

/// 描边颜色 [a, r, g, b]；背景不透明度达到 50% 时不用描边。`text` 同为 [a, r, g, b]。
pub fn outline_color([a, r, g, b]: [u8; 4], background_alpha: u8) -> Option<[u8; 4]> {
    if background_alpha >= 128 {
        return None;
    }
    let light = r as u32 * 299 + g as u32 * 587 + b as u32 * 114 >= 128_000;
    let [r, g, b] = if light { [0x14, 0x18, 0x1C] } else { [0xFF; 3] };
    Some([a, r, g, b])
}

/// 描边宽度，与字号同单位：小字细一些，免得笔画糊在一起；再细就太淡，白底上看不清。
pub fn outline_width(font_size: f64) -> f64 {
    (font_size / 16.0).clamp(1.25, 3.0)
}

/// 把文字的覆盖率 `mask`（宽 `width`，行优先）向外扩 `radius` 像素，四周各留 `pad`（横、竖），供画在文字下面。
pub fn spread(mask: &[u8], width: usize, (pad_x, pad_y): (usize, usize), radius: f64) -> Vec<u8> {
    let height = mask.len() / width.max(1);
    let (w, h) = (width + pad_x * 2, height + pad_y * 2);
    let reach = radius.ceil() as i32;
    let brush: Vec<(i32, i32, u32)> = (-reach..=reach)
        .flat_map(|y| (-reach..=reach).map(move |x| (x, y)))
        .map(|(x, y)| (x, y, ((radius + 0.5 - (x as f64).hypot(y as f64)).clamp(0.0, 1.0) * 255.0) as u32))
        .filter(|(_, _, k)| *k > 0)
        .collect();
    let mut out = vec![0u8; w * h];
    for (i, a) in mask.iter().enumerate().filter(|(_, a)| **a > 0) {
        let (x, y) = ((i % width + pad_x) as i32, (i / width + pad_y) as i32);
        for (dx, dy, k) in &brush {
            let (x, y) = (x + dx, y + dy);
            if (0..w as i32).contains(&x) && (0..h as i32).contains(&y) {
                let p = &mut out[y as usize * w + x as usize];
                *p = (*p).max((*a as u32 * k / 255) as u8);
            }
        }
    }
    out
}
