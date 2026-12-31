//! 副屏音量提示的彩蛋（#315）：走到 200 时烧成灰，走到 -100 时冻住、摔碎。
//!
//! 画的是提示自己的像素：第一帧与原提示完全重合，之后的灰片、冰块都从它上面切下来。
//! 画布只比提示大一圈，提示在底边正中，画布底边就是工作区下沿（冰块摔在这里）。
use crate::canvas::{Canvas, Rgb, Rng};
use crate::Effect;
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Burn,
    Freeze,
}

/// 提示的像素（预乘 ARGB，含四周的阴影）和所在屏幕的缩放。
pub struct Hint {
    pub px: Vec<u32>,
    pub w: i32,
    pub h: i32,
    pub scale: f32,
}

impl Hint {
    /// 画布大小，以及提示在画布里的左上角。
    pub fn stage(&self) -> (i32, i32, i32, i32) {
        let size = |v: f32| (v * self.scale).round() as i32;
        let (w, h) = (size(560.0).max(self.w), size(240.0).max(self.h));
        (w, h, (w - self.w) / 2, h - self.h)
    }
}

pub fn create(ending: Ending, hint: Hint) -> Box<dyn Effect> {
    match ending {
        Ending::Burn => Box::new(Burn::new(hint)),
        Ending::Freeze => Box::new(Freeze::new(hint)),
    }
}

// ---------------------------------------------------------------- 公用

fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ h >> 15).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ h >> 12).wrapping_mul(0x297A_2D39);
    (h ^ h >> 15) as f32 / u32::MAX as f32
}

/// 平滑的值噪声，0..=1。
fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (smooth(0.0, 1.0, x - ix), smooth(0.0, 1.0, y - iy));
    let at = |dx, dy| hash(ix as i32 + dx, iy as i32 + dy, seed);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * fx;
    let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * fx;
    top + (bottom - top) * fy
}

fn fbm(x: f32, y: f32, seed: u32) -> f32 {
    noise(x, y, seed) * 0.55 + noise(x * 2.1, y * 2.1, seed + 1) * 0.3 + noise(x * 4.3, y * 4.3, seed + 2) * 0.15
}

/// 不预乘的颜色加不透明度（0..=1）。
fn split(p: u32) -> (Rgb, f32) {
    let a = (p >> 24) as f32;
    if a == 0.0 {
        return (Rgb(0.0, 0.0, 0.0), 0.0);
    }
    let c = |sh: u32| (p >> sh & 255) as f32 * 255.0 / a;
    (Rgb(c(16), c(8), c(0)), a / 255.0)
}

fn join(c: Rgb, a: f32) -> u32 {
    let (c, a) = (c.clamped(), a.clamp(0.0, 1.0));
    let ch = |v: f32| (v * a) as u32;
    ((a * 255.0) as u32) << 24 | ch(c.0) << 16 | ch(c.1) << 8 | ch(c.2)
}

/// 预乘像素盖到 `dst` 上；`k` 是整体不透明度。
fn put(dst: &mut u32, p: [f32; 4], k: f32) {
    let rest = (1.0 - p[0] * k / 255.0).max(0.0);
    let ch = |v: f32, sh: u32| ((v * k + (*dst >> sh & 255) as f32 * rest) as u32).min(255) << sh;
    *dst = ch(p[0], 24) | ch(p[1], 16) | ch(p[2], 8) | ch(p[3], 0);
}

/// 提示的底板：不透明的圆角矩形，四周是半透明的阴影。
struct Body {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    r: f32,
}

/// 不透明度高于它的像素属于底板，其余是阴影。
const SOLID: u32 = 200;

impl Body {
    fn find(h: &Hint) -> Self {
        let mut b = (h.w, h.h, 0, 0);
        for (i, _) in h.px.iter().enumerate().filter(|(_, p)| *p >> 24 > SOLID) {
            let (x, y) = (i as i32 % h.w, i as i32 / h.w);
            b = (b.0.min(x), b.1.min(y), b.2.max(x + 1), b.3.max(y + 1));
        }
        Self { x0: b.0 as f32, y0: b.1 as f32, x1: b.2 as f32, y1: b.3 as f32, r: 9.0 * h.scale }
    }

    /// 到底板边缘的距离，里面为负。
    fn distance(&self, x: f32, y: f32) -> f32 {
        let (hw, hh) = ((self.x1 - self.x0) / 2.0, (self.y1 - self.y0) / 2.0);
        let qx = (x - self.x0 - hw).abs() - hw + self.r;
        let qy = (y - self.y0 - hh).abs() - hh + self.r;
        qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - self.r
    }
}

const NONE: u16 = u16::MAX;

/// 从图上切下来的一片。
struct Piece {
    /// 重心和外框（图内坐标）。
    c: (f32, f32),
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    area: f32,
}

impl Piece {
    fn whole(w: i32, h: i32) -> Self {
        Self { c: (w as f32 / 2.0, h as f32 / 2.0), x0: 0, y0: 0, x1: w, y1: h, area: (w * h) as f32 }
    }
}

/// 把 `inside` 的像素切成大小不一的碎片：打乱的网格上取最近点，再随机把相邻的并起来。返回每个像素属于哪片。
fn cut(w: i32, h: i32, cell: f32, merge: f32, seed: u32, inside: impl Fn(usize) -> bool) -> (Vec<u16>, Vec<Piece>) {
    let (gw, gh) = ((w as f32 / cell) as i32 + 1, (h as f32 / cell) as i32 + 1);
    let owner = |gx: i32, gy: i32| {
        let r = hash(gx, gy, seed + 7);
        let (gx, gy) = if r < merge * 0.6 { (gx + 1, gy) } else if r < merge { (gx, gy + 1) } else { (gx, gy) };
        (gy.clamp(0, gh) * (gw + 1) + gx.clamp(0, gw)) as usize
    };
    let mut ids = vec![NONE; (w * h) as usize];
    let mut index = vec![NONE; ((gw + 1) * (gh + 1)) as usize];
    let mut pieces: Vec<Piece> = Vec::new();
    for i in (0..ids.len()).filter(|i| inside(*i)) {
        let (x, y) = (i as i32 % w, i as i32 / w);
        let (fx, fy) = (x as f32 / cell, y as f32 / cell);
        let mut best = (f32::MAX, 0, 0);
        for gy in fy as i32 - 1..=fy as i32 + 1 {
            for gx in fx as i32 - 1..=fx as i32 + 1 {
                let (sx, sy) = (gx as f32 + 0.05 + 0.9 * hash(gx, gy, seed), gy as f32 + 0.05 + 0.9 * hash(gx, gy, seed + 1));
                let d = (sx - fx).powi(2) + (sy - fy).powi(2);
                if d < best.0 {
                    best = (d, gx, gy);
                }
            }
        }
        let slot = &mut index[owner(best.1, best.2)];
        if *slot == NONE {
            *slot = pieces.len() as u16;
            pieces.push(Piece { c: (0.0, 0.0), x0: x, y0: y, x1: x, y1: y, area: 0.0 });
        }
        ids[i] = *slot;
        let p = &mut pieces[*slot as usize];
        (p.x0, p.y0, p.x1, p.y1) = (p.x0.min(x), p.y0.min(y), p.x1.max(x + 1), p.y1.max(y + 1));
        p.c = (p.c.0 + x as f32 + 0.5, p.c.1 + y as f32 + 0.5);
        p.area += 1.0;
    }
    for p in &mut pieces {
        p.c = (p.c.0 / p.area, p.c.1 / p.area);
    }
    (ids, pieces)
}

/// 一片此刻的样子：重心位置、转角、沿自身两轴的缩放（翻滚时一轴变窄）、不透明度、明暗和反光。
struct Pose {
    at: (f32, f32),
    angle: f32,
    scale: (f32, f32),
    alpha: f32,
    /// 红、绿、蓝各乘多少。
    shade: [f32; 3],
    glint: f32,
}

/// 按 `pose` 画一片（反向映射、双线性取色，边缘自然抗锯齿）。`ids` 为 None 时画整张图。
fn draw(c: &mut Canvas, tex: &[u32], (tw, th): (i32, i32), ids: Option<(&[u16], u16)>, p: &Piece, pose: &Pose) {
    let (sx, sy) = pose.scale;
    if pose.alpha <= 0.004 || sx.abs() < 0.02 || sy.abs() < 0.02 {
        return;
    }
    let (sin, cos) = pose.angle.sin_cos();
    let corner = |x: i32, y: i32| {
        let (lx, ly) = ((x as f32 - p.c.0) * sx, (y as f32 - p.c.1) * sy);
        (pose.at.0 + lx * cos - ly * sin, pose.at.1 + lx * sin + ly * cos)
    };
    let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
    for (x, y) in [(p.x0, p.y0), (p.x1, p.y0), (p.x0, p.y1), (p.x1, p.y1)].map(|(x, y)| corner(x, y)) {
        lo = (lo.0.min(x), lo.1.min(y));
        hi = (hi.0.max(x), hi.1.max(y));
    }
    let (x0, x1) = ((lo.0 as i32 - 1).max(0), (hi.0 as i32 + 2).min(c.w));
    let (y0, y1) = ((lo.1 as i32 - 1).max(0), (hi.1 as i32 + 2).min(c.h));
    let (light, gleam) = (pose.shade, pose.glint * 255.0);
    for y in y0..y1 {
        for x in x0..x1 {
            let (dx, dy) = (x as f32 + 0.5 - pose.at.0, y as f32 + 0.5 - pose.at.1);
            let u = (dx * cos + dy * sin) / sx + p.c.0 - 0.5;
            let v = (dy * cos - dx * sin) / sy + p.c.1 - 0.5;
            let (iu, iv) = (u.floor(), v.floor());
            let (fu, fv) = (u - iu, v - iv);
            let mut sum = [0.0f32; 4];
            for (ox, oy, k) in [(0, 0, (1.0 - fu) * (1.0 - fv)), (1, 0, fu * (1.0 - fv)), (0, 1, (1.0 - fu) * fv), (1, 1, fu * fv)] {
                let (tx, ty) = (iu as i32 + ox, iv as i32 + oy);
                if tx < p.x0 || ty < p.y0 || tx >= p.x1.min(tw) || ty >= p.y1.min(th) {
                    continue;
                }
                let i = (ty * tw + tx) as usize;
                if ids.is_some_and(|(ids, id)| ids[i] != id) {
                    continue;
                }
                let t = tex[i];
                for (s, sh) in sum.iter_mut().zip([24, 16, 8, 0]) {
                    *s += (t >> sh & 255) as f32 * k;
                }
            }
            if sum[0] < 1.0 {
                continue;
            }
            let a = sum[0];
            for (s, light) in sum[1..].iter_mut().zip(light) {
                *s = (*s * light + gleam * a / 255.0).min(a);
            }
            put(&mut c.px[(y * c.w + x) as usize], sum, pose.alpha);
        }
    }
}

// ---------------------------------------------------------------- 200：烧成灰

const BURN_END: f32 = 2.5;
/// 火焰的热量网格，每格多少逻辑像素。
const HEAT_CELL: f32 = 1.5;

struct Ash {
    piece: Piece,
    /// 整片烧透、开始卷缩的时刻，以及脱落前再等多久。
    burnt: f32,
    hold: f32,
    at: (f32, f32),
    v: (f32, f32),
    spin: f32,
    angle: f32,
    phase: f32,
    life: f32,
}

struct Spark {
    at: (f32, f32),
    v: (f32, f32),
    size: f32,
    age: f32,
    life: f32,
    /// 余烬发光，否则是一粒灰。
    hot: bool,
}

struct Burn {
    hint: Hint,
    off: (f32, f32),
    /// 每个像素烧到的时刻；阴影为无穷大。
    when: Vec<f32>,
    /// 每个像素烧成灰以后的颜色，以及余烬的强弱。
    ash: Vec<(Rgb, f32)>,
    /// 细条像素着火的时刻；不是细条的为无穷大。
    lit: Vec<f32>,
    ids: Vec<u16>,
    flakes: Vec<Ash>,
    tex: Vec<u32>,
    heat: Vec<f32>,
    next: Vec<f32>,
    grid: (i32, i32),
    sparks: Vec<Spark>,
    rng: Rng,
    seed: u32,
}

impl Burn {
    fn new(hint: Hint) -> Self {
        let mut rng = Rng::new();
        let seed = (rng.f() * 1e6) as u32;
        let s = hint.scale;
        let (cw, ch, ox, oy) = hint.stage();
        let body = Body::find(&hint);
        // 细条在底板里的位置与提示的排版一致
        let (bar0, bar1, mid) = (body.x0 + 47.0 * s, body.x0 + 167.0 * s, (body.y0 + body.y1) / 2.0);
        let base = split(hint.px[((body.y0 + 6.0 * s) as i32 * hint.w + (body.x0 + 40.0 * s) as i32) as usize % hint.px.len()]).0;
        let (mut when, mut lit, mut ash) = (Vec::new(), Vec::new(), Vec::new());
        for (i, &p) in hint.px.iter().enumerate() {
            let (x, y) = ((i as i32 % hint.w) as f32 + 0.5, (i as i32 / hint.w) as f32 + 0.5);
            if p >> 24 <= SOLID {
                when.push(f32::INFINITY);
                lit.push(f32::INFINITY);
                ash.push((Rgb(0.0, 0.0, 0.0), 0.0));
                continue;
            }
            let near = x.clamp(bar0, bar1);
            let along = (near - bar0) / (bar1 - bar0);
            let from_bar = 0.40 + 0.34 * along + ((x - near) * 0.5).hypot(y - mid) / (54.0 * s);
            let from_edge = 0.92 - body.distance(x, y) / (46.0 * s);
            let rough = fbm(x / (17.0 * s), y / (17.0 * s), seed) - 0.5;
            when.push((from_bar.min(from_edge) + rough * 0.72).clamp(0.32, 1.42));
            let on_bar = (y - mid).abs() <= 2.5 * s && (bar0..bar1).contains(&x);
            lit.push(if on_bar { 0.03 + 0.24 * along + 0.05 * noise(x / (6.0 * s), 0.0, seed + 9) } else { f32::INFINITY });
            // 灰：底子是深浅不匀的灰，图标、数字和细条留下焦黑的印子
            let c = split(p).0;
            let mark = (((c.0 - base.0).abs() + (c.1 - base.1).abs() + (c.2 - base.2).abs()) / 330.0).min(1.0);
            let g = 96.0 + 92.0 * fbm(x / (7.0 * s), y / (7.0 * s), seed + 20) + 26.0 * (hash(x as i32, y as i32, seed) - 0.5);
            let grey = Rgb(g * 1.01, g * 0.985, g * 0.96).lerp(Rgb(34.0, 30.0, 29.0), mark * 0.85);
            ash.push((grey, noise(x / (3.5 * s), y / (3.5 * s), seed + 30).powi(3)));
        }
        let (ids, pieces) = cut(hint.w, hint.h, 7.0 * s, 0.42, seed + 40, |i| when[i].is_finite());
        let mut burnt = vec![0.0f32; pieces.len()];
        for (i, id) in ids.iter().enumerate().filter(|(_, id)| **id != NONE) {
            burnt[*id as usize] = burnt[*id as usize].max(when[i]);
        }
        let flakes = pieces
            .into_iter()
            .zip(burnt)
            .map(|(piece, burnt)| {
                let side = (piece.c.0 - hint.w as f32 / 2.0) / (hint.w as f32 / 2.0);
                Ash {
                    at: (piece.c.0 + ox as f32, piece.c.1 + oy as f32),
                    v: ((side * 34.0 + rng.range(-16.0, 30.0)) * s, rng.range(-118.0, 6.0) * s),
                    spin: rng.range(-3.6, 3.6),
                    angle: 0.0,
                    phase: rng.range(0.0, TAU),
                    burnt,
                    hold: rng.range(0.0, 0.34),
                    life: rng.range(0.7, 1.35),
                    piece,
                }
            })
            .collect();
        let grid = ((cw as f32 / (HEAT_CELL * s)) as i32 + 2, (ch as f32 / (HEAT_CELL * s)) as i32 + 2);
        let cells = (grid.0 * grid.1) as usize;
        Self {
            off: (ox as f32, oy as f32),
            tex: hint.px.clone(),
            heat: vec![0.0; cells],
            next: vec![0.0; cells],
            hint, when, ash, lit, ids, flakes, grid, rng, seed,
            sparks: Vec::new(),
        }
    }

    /// 这个像素此刻的颜色：原样 → 焦黑 → 发亮的燃烧边 → 灰里带余烬。
    fn shade(&self, i: usize, t: f32) -> u32 {
        let p = self.hint.px[i];
        let b = t - self.when[i];
        let on = t - self.lit[i];
        if b < -0.30 && on < 0.0 {
            return p;
        }
        let (mut c, a) = split(p);
        if on > 0.0 {
            // 细条先烧到发亮
            let hot = Rgb(255.0, 226.0, 150.0).lerp(Rgb(255.0, 120.0, 24.0), smooth(0.1, 0.5, on));
            c = c.lerp(hot, smooth(0.0, 0.12, on));
        }
        c = c.lerp(Rgb(112.0, 62.0, 30.0), 0.75 * smooth(-0.30, -0.14, b)).lerp(Rgb(20.0, 14.0, 12.0), smooth(-0.19, -0.05, b));
        let (grey, ember) = self.ash[i];
        c = c.lerp(grey, smooth(0.05, 0.34, b));
        let edge = smooth(-0.075, 0.0, b) * (1.0 - smooth(0.0, 0.085, b));
        c = c.lerp(Rgb(255.0, 122.0, 22.0), edge * 0.95).lerp(Rgb(255.0, 236.0, 168.0), (edge * 1.5 - 0.75).max(0.0));
        let glow = ember * 1.5 * smooth(0.0, 0.1, b) * (1.0 - smooth(0.25, 0.75, b));
        join(c.lerp(Rgb(255.0, 104.0, 26.0), glow.min(0.9)), a)
    }

    /// 火焰：热量被上升的乱流带走并冷却，燃烧边和细条不断补热。
    fn flow(&mut self, t: f32, dt: f32) {
        let s = self.hint.scale;
        let (gw, gh) = self.grid;
        let cell = HEAT_CELL * s;
        let seed = self.seed + 60;
        for y in 0..gh {
            for x in 0..gw {
                let i = (y * gw + x) as usize;
                let (fx, fy) = (x as f32 * HEAT_CELL, y as f32 * HEAT_CELL);
                // 离火源远、上一帧四周也没有热量的格子不用算
                let around = |dx: i32, dy: i32| self.heat[((y + dy).clamp(0, gh - 1) * gw + (x + dx).clamp(0, gw - 1)) as usize];
                let mut h = 0.0;
                if around(0, 0) + around(0, 2) + around(-2, 3) + around(2, 3) > 0.004 {
                    let swirl = noise(fx / 15.0, fy / 19.0 + t * 5.6, seed) - 0.5 + 0.6 * (noise(fx / 6.0, fy / 8.0 + t * 8.0, seed + 1) - 0.5);
                    let rise = 118.0 + 96.0 * noise(fx / 21.0, t * 2.6, seed + 2);
                    let (px, py) = (x as f32 - swirl * 150.0 * dt / HEAT_CELL, y as f32 + rise * dt / HEAT_CELL);
                    let (ix, iy) = (px.floor(), py.floor());
                    let (ux, uy) = (px - ix, py - iy);
                    let at = |dx: i32, dy: i32| {
                        let (qx, qy) = (ix as i32 + dx, iy as i32 + dy);
                        if qx < 0 || qx >= gw || qy < 0 || qy >= gh { 0.0 } else { self.heat[(qy * gw + qx) as usize] }
                    };
                    let v = (at(0, 0) * (1.0 - ux) + at(1, 0) * ux) * (1.0 - uy) + (at(0, 1) * (1.0 - ux) + at(1, 1) * ux) * uy;
                    let cool = 1.2 + 3.4 * noise(fx / 7.0, fy / 11.0 + t * 4.4, seed + 3).powi(2);
                    h = (v - cool * dt).max(0.0);
                }
                let (hx, hy) = ((x as f32 * cell - self.off.0) as i32, (y as f32 * cell - self.off.1) as i32);
                if (0..self.hint.w).contains(&hx) && (0..self.hint.h).contains(&hy) {
                    let j = (hy * self.hint.w + hx) as usize;
                    let (b, on) = (t - self.when[j], t - self.lit[j]);
                    let front = smooth(-0.06, 0.0, b) * (1.0 - smooth(0.02, 0.16, b));
                    let bar = if on > 0.0 { smooth(0.0, 0.15, on) * (1.0 - smooth(0.05, 0.3, b)) } else { 0.0 };
                    let feed = front.max(bar);
                    if feed > 0.0 {
                        let flicker = noise(fx / 5.5, t * 7.5, seed + 4) * 0.75 + noise(fx / 14.0, t * 3.2, seed + 5) * 0.65;
                        h = h.max(feed * (flicker * 2.0 - 0.62).clamp(0.0, 1.0));
                    }
                }
                self.next[i] = h;
            }
        }
        std::mem::swap(&mut self.heat, &mut self.next);
    }

    fn flames(&mut self, c: &mut Canvas, t: f32, dt: f32) {
        // 一帧分两步走：一步跨过好几格会断成横条
        self.flow(t - dt / 2.0, dt / 2.0);
        self.flow(t, dt / 2.0);
        let gw = self.grid.0;
        let gh = self.grid.1;
        let cell = HEAT_CELL * self.hint.scale;
        let k = 1.0 / cell;
        for y in 0..c.h {
            let v = y as f32 * k;
            let (j, fy) = (v as i32, v.fract());
            let row = &self.heat[(j * gw) as usize..][..gw as usize];
            let below = &self.heat[((j + 1).min(gh - 1) * gw) as usize..][..gw as usize];
            if row.iter().chain(below).all(|h| *h < 0.05) {
                continue;
            }
            for x in 0..c.w {
                let u = x as f32 * k;
                let (i, fx) = (u as usize, u.fract());
                let n = (i + 1).min(gw as usize - 1);
                let h = (row[i] * (1.0 - fx) + row[n] * fx) * (1.0 - fy) + (below[i] * (1.0 - fx) + below[n] * fx) * fy;
                if h < 0.07 {
                    continue;
                }
                let col = if h < 0.32 {
                    Rgb(196.0, 34.0, 8.0).lerp(Rgb(247.0, 92.0, 12.0), (h - 0.07) / 0.25)
                } else if h < 0.58 {
                    Rgb(247.0, 92.0, 12.0).lerp(Rgb(255.0, 178.0, 38.0), (h - 0.32) / 0.26)
                } else {
                    Rgb(255.0, 178.0, 38.0).lerp(Rgb(255.0, 246.0, 200.0), ((h - 0.58) / 0.3).min(1.0))
                };
                c.over((y * c.w + x) as usize, col, smooth(0.07, 0.36, h) * 0.86);
            }
        }
    }
}

impl Effect for Burn {
    fn frame(&mut self, c: &mut Canvas, t: f32, dt: f32) -> bool {
        c.clear(0);
        if t >= BURN_END {
            return false;
        }
        let s = self.hint.scale;
        let (w, h) = (self.hint.w, self.hint.h);
        let (ox, oy) = (self.off.0 as i32, self.off.1 as i32);
        // 阴影随底板烧掉一起消失；还没松动的像素原位画
        let shadow = 1.0 - smooth(0.45, 1.05, t);
        for i in 0..self.tex.len() {
            let id = self.ids[i];
            let p = if id == NONE {
                let q = self.hint.px[i];
                if shadow == 1.0 { q } else { join(split(q).0, split(q).1 * shadow) }
            } else {
                self.tex[i] = self.shade(i, t);
                if t > self.flakes[id as usize].burnt + 0.06 {
                    continue;
                }
                self.tex[i]
            };
            let (x, y) = (i as i32 % w + ox, i as i32 / w + oy);
            if x < c.w && y < c.h {
                c.px[(y * c.w + x) as usize] = p;
            }
        }
        // 灰片：先卷缩，再被热气托起，转着飘落、淡出
        let ending = 1.0 - smooth(BURN_END - 0.5, BURN_END - 0.04, t);
        for (id, f) in self.flakes.iter_mut().enumerate() {
            let age = t - f.burnt - 0.06;
            if age <= 0.0 {
                continue;
            }
            let loose = age - f.hold;
            let curl = smooth(0.0, 0.4, age);
            let mut tumble = 1.0;
            if loose > 0.0 {
                f.v.1 += (112.0 * s - f.v.1 * 0.8) * dt;
                let gust = noise(f.at.0 / (46.0 * s), f.at.1 / (46.0 * s) + t * 0.9, self.seed + 70) - 0.5;
                f.v.0 += (gust * 420.0 * s + (t * 3.1 + f.phase).sin() * 60.0 * s - f.v.0 * 0.9) * dt;
                f.at = (f.at.0 + f.v.0 * dt, f.at.1 + f.v.1 * dt);
                f.angle += f.spin * dt;
                tumble = 1.0 - 0.6 * smooth(0.0, 0.35, loose) * (loose * 5.0 + f.phase).sin().abs();
            }
            let size = 1.0 - 0.16 * curl - 0.34 * smooth(0.0, f.life, loose);
            let pose = Pose {
                at: (f.at.0, f.at.1 - 1.6 * s * curl),
                angle: f.angle + 0.16 * curl * f.phase.sin(),
                scale: (size, size * tumble),
                alpha: (1.0 - smooth(f.life * 0.35, f.life, loose)) * ending,
                shade: [0.72 + 0.34 * tumble; 3],
                glint: 0.0,
            };
            draw(c, &self.tex, (w, h), Some((&self.ids, id as u16)), &f.piece, &pose);
        }
        // 火星和细灰从燃烧边上迸出来
        if t < 1.6 {
            for _ in 0..(dt * 7000.0) as i32 {
                let i = (self.rng.f() * self.when.len() as f32) as usize % self.when.len();
                let b = t - self.when[i];
                let hot = self.rng.f() < 0.42;
                let burning = (0.0..0.09).contains(&b) || hot && self.lit[i] < t && b < 0.0;
                if !burning {
                    continue;
                }
                let at = ((i as i32 % w + ox) as f32, (i as i32 / w + oy) as f32);
                let big = self.rng.f().powi(3);
                let (v, size, life) = if hot {
                    ((self.rng.range(-46.0, 46.0), self.rng.range(-210.0, -70.0)), 0.55 + 1.25 * big, self.rng.range(0.3, 0.95))
                } else {
                    ((self.rng.range(-40.0, 40.0), self.rng.range(-95.0, -15.0)), 0.6 + 1.5 * big, self.rng.range(0.5, 1.1))
                };
                self.sparks.push(Spark { at, v: (v.0 * s, v.1 * s), size: size * s, age: 0.0, life, hot });
            }
        }
        self.flames(c, t, dt);
        for (n, p) in self.sparks.iter_mut().enumerate() {
            p.age += dt;
            let k = p.age / p.life;
            if k >= 1.0 {
                continue;
            }
            let wind = noise(p.at.0 / (26.0 * s), p.at.1 / (26.0 * s) + t * 2.0, self.seed + 80) - 0.5;
            p.v.0 += wind * 620.0 * s * dt;
            p.v.1 += if p.hot { -24.0 } else { 120.0 } * s * dt;
            p.at = (p.at.0 + p.v.0 * dt, p.at.1 + p.v.1 * dt);
            let a = (1.0 - k) * ending;
            if p.hot {
                let flick = 0.65 + 0.35 * (t * 37.0 + n as f32 * 1.7).sin();
                let col = Rgb(255.0, 232.0, 160.0).lerp(Rgb(255.0, 84.0, 16.0), k);
                c.glow(p.at.0, p.at.1, p.size * 4.2, Rgb(255.0, 112.0, 24.0), 0.42 * a * flick);
                c.disc(p.at.0, p.at.1, p.size, col, (a * 1.5).min(1.0) * flick, false);
            } else {
                let g = 82.0 + (n % 7) as f32 * 14.0;
                c.rect(p.at.0, p.at.1, (p.size, p.size * 0.6), p.age * 5.0 + n as f32, Rgb(g, g * 0.98, g * 0.96), a * 0.85);
            }
        }
        true
    }
}

// ---------------------------------------------------------------- -100：冻住、摔碎

const FREEZE_END: f32 = 2.4;
/// 冻透、开始松动、弹起的时刻。
const FROZEN: f32 = 0.66;
const LOOSE: f32 = 0.80;
const JUMP: f32 = 0.90;
/// 弹起的高度和重力（逻辑像素）。
const JUMP_HEIGHT: f32 = 30.0;
const GRAVITY: f32 = 2300.0;

struct Shard {
    piece: Piece,
    at: (f32, f32),
    v: (f32, f32),
    angle: f32,
    spin: f32,
    /// 翻滚：绕自身一条轴转，看起来一会儿宽一会儿窄。
    flip: f32,
    flip_v: f32,
    life: f32,
}

struct Chip {
    at: (f32, f32),
    v: (f32, f32),
    size: f32,
    angle: f32,
    spin: f32,
    life: f32,
    tone: f32,
}

struct Freeze {
    hint: Hint,
    off: (f32, f32),
    /// 冻好的样子，以及霜爬到每个像素的时刻（没有冰的地方为无穷大）。
    ice: Vec<u32>,
    when: Vec<f32>,
    ids: Vec<u16>,
    shards: Vec<Shard>,
    chips: Vec<Chip>,
    /// 落地时的倾角，哪一头先着地由正负决定。
    tilt: f32,
    /// 落地的时刻、冰块重心从原位到落地下移多少。
    impact: f32,
    drop: f32,
    broken: bool,
    rng: Rng,
    seed: u32,
}

impl Freeze {
    fn new(hint: Hint) -> Self {
        let mut rng = Rng::new();
        let seed = (rng.f() * 1e6) as u32;
        let s = hint.scale;
        let (w, h) = (hint.w, hint.h);
        let (_, ch, ox, oy) = hint.stage();
        let body = Body::find(&hint);
        let (cx, cy) = ((body.x0 + body.x1) / 2.0, (body.y0 + body.y1) / 2.0);
        // 底边挂几根长短不一的小冰凌
        let icicles: Vec<(f32, f32, f32)> = (0..15)
            .map(|i| (body.x0 + (12.0 + i as f32 * 14.0 + rng.range(-5.0, 5.0)) * s, rng.range(1.8, 3.6) * s, (1.5 + 9.5 * rng.f().powi(2)) * s))
            .collect();
        let (facets, faces) = cut(w, h, 15.0 * s, 0.3, seed + 3, |_| true);
        let tones: Vec<f32> = faces.iter().map(|_| rng.range(-1.0, 1.0)).collect();
        let (mut ice, mut when) = (Vec::with_capacity(hint.px.len()), Vec::with_capacity(hint.px.len()));
        for (i, &p) in hint.px.iter().enumerate() {
            let (x, y) = ((i as i32 % w) as f32 + 0.5, (i as i32 / w) as f32 + 0.5);
            let outline = |x: f32, y: f32| {
                let mut d = body.distance(x, y) - (1.0 + 2.2 * noise(x / (9.0 * s), y / (9.0 * s), seed + 5)) * s;
                for (ix, half, len) in &icicles {
                    let down = (y - body.y1) / len;
                    if (-0.5..1.0).contains(&down) {
                        d = d.min((x - ix).abs() - half * (1.0 - down.max(0.0)).powf(0.8));
                    }
                }
                d
            };
            let d = outline(x, y);
            let cover = (0.5 - d).clamp(0.0, 1.0);
            if cover <= 0.0 {
                ice.push(0);
                when.push(f32::INFINITY);
                continue;
            }
            let solid = p >> 24 > SOLID;
            let facet = tones[facets[i] as usize];
            let grain = fbm(x / (5.0 * s), y / (3.4 * s), seed + 11);
            let depth = ((y - body.y0) / (body.y1 - body.y0)).clamp(0.0, 1.2);
            let tint = Rgb(226.0, 243.0, 255.0).lerp(Rgb(126.0, 188.0, 232.0), (0.16 + 0.55 * depth + 0.17 * facet).clamp(0.0, 1.0));
            // 底板还透得出来：图标、数字和底色都看得见
            let mut c = if solid { split(p).0.lerp(tint, 0.50 + 0.10 * facet) } else { tint };
            c = c.lerp(Rgb(250.0, 253.0, 255.0), (grain - 0.52).max(0.0) * 1.1);
            // 边缘的厚度：左上受光发白，右下背光偏蓝
            let rim = 1.0 - smooth(0.0, 4.2 * s, -d);
            if rim > 0.0 {
                let (nx, ny) = (outline(x + s, y) - outline(x - s, y), outline(x, y + s) - outline(x, y - s));
                let lit = -(nx * 0.55 + ny * 0.83) / (nx.hypot(ny).max(0.01));
                c = if lit > 0.0 { c.lerp(Rgb(255.0, 255.0, 255.0), rim * lit * 0.9) } else { c.lerp(Rgb(58.0, 124.0, 186.0), rim * -lit * 0.72) };
            }
            // 斜着的两道反光
            let slant = (x + y * 0.9 - body.x0) / s;
            let gloss = [(34.0, 9.0, 0.30), (52.0, 3.0, 0.24), (176.0, 12.0, 0.22)].iter().map(|(at, half, k)| k * (1.0 - smooth(half * 0.7, *half, (slant - at).abs()))).sum::<f32>();
            c = c.lerp(Rgb(255.0, 255.0, 255.0), gloss * (1.0 - 0.6 * depth));
            ice.push(join(c, cover * if solid { 0.90 } else { 0.80 }));
            // 霜从四角往中间爬，前沿参差成羽状
            let (qx, qy) = ((body.x1 - cx) - (x - cx).abs(), (body.y1 - cy) - (y - cy).abs());
            let far = (qx.max(0.0) / (body.x1 - cx)).hypot(qy.max(0.0) / (body.y1 - cy) * 0.52);
            let ray = noise(qy.atan2(qx.max(0.01)) * 9.0 + if x < cx { 40.0 } else { 0.0 }, far * 5.0 + if y < cy { 40.0 } else { 0.0 }, seed + 17);
            let fine = noise((x + y) / (3.0 * s), (x - y) / (8.0 * s), seed + 19);
            when.push((0.03 + 0.42 * far + 0.13 * (ray - 0.3) + 0.09 * fine).clamp(0.02, FROZEN - 0.08) + if solid { 0.0 } else { 0.05 });
        }
        // 冰里的裂纹：几条带分叉的细线
        let mut inner = Canvas { px: &mut ice, w, h };
        for _ in 0..7 {
            let mut p = (rng.range(body.x0 + 8.0 * s, body.x1 - 8.0 * s), if rng.f() < 0.5 { body.y0 } else { body.y1 });
            let mut dir = if p.1 < cy { rng.range(0.5, 2.6) } else { -rng.range(0.5, 2.6) };
            for _ in 0..rng.range(3.0, 7.0) as i32 {
                dir += rng.range(-0.55, 0.55);
                let len = rng.range(4.0, 11.0) * s;
                let q = (p.0 + dir.cos() * len, p.1 + dir.sin() * len);
                if body.distance(q.0, q.1) > -1.5 * s {
                    break;
                }
                inner.thin(p, q, Rgb(255.0, 255.0, 255.0), 0.62, false);
                inner.thin((p.0 + s, p.1 + s), (q.0 + s, q.1 + s), Rgb(70.0, 134.0, 190.0), 0.34, false);
                p = q;
            }
        }
        let (ids, pieces) = cut(w, h, 11.5 * s, 0.46, seed + 23, |i| when[i].is_finite());
        let tilt = rng.range(0.055, 0.085) * if rng.f() < 0.5 { -1.0 } else { 1.0 };
        // 倾斜后最低的一角碰到画布底边就算落地
        let half = ((body.x1 - body.x0) / 2.0 * tilt.abs().sin()) + (body.y1 - body.y0) / 2.0 * tilt.cos() + 2.0 * s;
        let drop = (ch as f32 - (cy + oy as f32) - half).max(0.0);
        let fall = JUMP_HEIGHT + drop / s;
        let impact = JUMP + (2.0 * JUMP_HEIGHT / GRAVITY).sqrt() + (2.0 * fall / GRAVITY).sqrt();
        let shards = pieces
            .into_iter()
            .map(|piece| Shard { at: (0.0, 0.0), v: (0.0, 0.0), angle: 0.0, spin: 0.0, flip: 0.0, flip_v: 0.0, life: 0.0, piece })
            .collect();
        Self { off: (ox as f32, oy as f32), hint, ice, when, ids, shards, chips: Vec::new(), tilt, impact, drop, broken: false, rng, seed }
    }

    /// 冰块整体的位移和倾角。
    fn block(&self, t: f32) -> (f32, f32, f32) {
        let s = self.hint.scale;
        if t < JUMP {
            let shake = smooth(LOOSE, JUMP, t);
            return ((t * 95.0).sin() * 0.9 * s * shake, 0.0, (t * 80.0).sin() * 0.006 * shake);
        }
        let k = t.min(self.impact) - JUMP;
        let up = (2.0 * JUMP_HEIGHT * GRAVITY).sqrt();
        let y = (-up * k + GRAVITY * k * k / 2.0) * s;
        (0.0, y.min(self.drop), self.tilt * smooth(0.0, self.impact - JUMP, k))
    }

    /// 落地：每片从冰块上的位置飞出去，离着地点越近弹得越猛。
    fn shatter(&mut self, floor: f32) {
        let s = self.hint.scale;
        let (dx, dy, angle) = self.block(self.impact);
        let (w, h) = (self.hint.w as f32, self.hint.h as f32);
        let (cx, cy) = (self.off.0 + w / 2.0 + dx, self.off.1 + h / 2.0 + dy);
        let hit = cx + self.tilt.signum() * (w / 2.0 - 18.0 * s);
        let (sin, cos) = angle.sin_cos();
        // 断口有厚度：朝左上的一侧发白，朝右下的一侧偏深蓝
        let (tw, step) = (self.hint.w, (1.2 * s).round().max(1.0) as i32);
        for i in (0..self.ids.len()).filter(|i| self.ids[*i] != NONE) {
            let (x, y) = (i as i32 % tw, i as i32 / tw);
            let other = |dx: i32, dy: i32| {
                let (x, y) = (x + dx, y + dy);
                x < 0 || y < 0 || x >= tw || y >= self.hint.h || self.ids[(y * tw + x) as usize] != self.ids[i]
            };
            let edge = if other(step, 0) || other(0, step) {
                Some((Rgb(64.0, 132.0, 194.0), 0.55))
            } else if other(-step, 0) || other(0, -step) {
                Some((Rgb(255.0, 255.0, 255.0), 0.6))
            } else {
                None
            };
            if let Some((c, k)) = edge {
                let (old, a) = split(self.ice[i]);
                self.ice[i] = join(old.lerp(c, k), a);
            }
        }
        for p in &mut self.shards {
            let (lx, ly) = (p.piece.c.0 - w / 2.0, p.piece.c.1 - h / 2.0);
            p.at = (cx + lx * cos - ly * sin, cy + lx * sin + ly * cos);
            let near = 1.0 - ((p.at.0 - hit).abs() / w).min(1.0);
            let light = (90.0 * s * s / p.piece.area).sqrt().clamp(0.45, 1.6);
            let kick = (0.45 + 0.75 * near) * light.sqrt();
            p.v = (((lx / w) * 330.0 + self.rng.range(-70.0, 70.0)) * s * light.sqrt(), -self.rng.range(90.0, 470.0) * s * kick);
            p.angle = angle;
            p.spin = self.rng.range(-9.0, 9.0) * light;
            p.flip_v = self.rng.range(4.0, 15.0) * light;
            p.life = self.rng.range(0.62, 1.12);
        }
        for i in 0..110 {
            let at = if i < 60 { hit + self.rng.range(-26.0, 26.0) * s } else { cx + self.rng.range(-0.45, 0.45) * w };
            let speed = self.rng.f().powi(2);
            self.chips.push(Chip {
                at: (at, floor - self.rng.range(1.0, 26.0) * s),
                v: (self.rng.range(-260.0, 260.0) * s * (0.3 + speed), -(60.0 + 460.0 * speed) * s),
                size: (0.5 + 1.9 * self.rng.f().powi(3)) * s,
                angle: self.rng.range(0.0, TAU),
                spin: self.rng.range(-14.0, 14.0),
                life: self.rng.range(0.35, 1.0),
                tone: self.rng.f(),
            });
        }
        self.broken = true;
    }
}

impl Effect for Freeze {
    fn frame(&mut self, c: &mut Canvas, t: f32, dt: f32) -> bool {
        c.clear(0);
        if t >= FREEZE_END {
            return false;
        }
        let s = self.hint.scale;
        let (w, h) = (self.hint.w, self.hint.h);
        let (ox, oy) = (self.off.0 as i32, self.off.1 as i32);
        let floor = c.h as f32;
        let shadow = 1.0 - smooth(JUMP, JUMP + 0.12, t);
        let still = t < LOOSE;
        // 冻透以后从左到右扫过一道光
        let sweep = (t - FROZEN + 0.06) / 0.24 * (w + h) as f32;
        if shadow > 0.0 {
            for i in 0..self.hint.px.len() {
                let (x, y) = (i as i32 % w, i as i32 / w);
                let p = self.hint.px[i];
                let solid = p >> 24 > SOLID;
                let k = smooth(0.0, 0.10, t - self.when[i]);
                let mut out = if solid || shadow == 1.0 { p } else { join(split(p).0, split(p).1 * shadow) };
                if still && k > 0.0 {
                    let (a, b) = (out, self.ice[i]);
                    if solid {
                        let mix = |sh: u32| ((a >> sh & 255) as f32 * (1.0 - k) + (b >> sh & 255) as f32 * k) as u32;
                        out = mix(24) << 24 | mix(16) << 16 | mix(8) << 8 | mix(0);
                    } else {
                        put(&mut out, [24, 16, 8, 0].map(|sh| (b >> sh & 255) as f32), k);
                    }
                    let a = (out >> 24) as f32 / 255.0;
                    // 霜的前沿闪着细碎的白
                    let front = (1.0 - ((t - self.when[i]) / 0.13 - 0.35).abs() * 1.6).max(0.0) * (0.45 + 0.55 * hash(x, y, self.seed));
                    let gleam = (1.0 - ((x + h - y) as f32 - sweep).abs() / (11.0 * s)).max(0.0) * 0.55;
                    let white = front.max(gleam);
                    if white > 0.0 {
                        out = join(split(out).0.lerp(Rgb(255.0, 255.0, 255.0), white), a);
                    }
                } else if !still && solid {
                    // 冰块已经离开原位，只剩阴影
                    continue;
                }
                let (x, y) = (x + ox, y + oy);
                if x < c.w && y < c.h {
                    c.px[(y * c.w + x) as usize] = out;
                }
            }
        }
        if !still && t < self.impact {
            let (dx, dy, angle) = self.block(t);
            let at = (self.off.0 + w as f32 / 2.0 + dx, self.off.1 + h as f32 / 2.0 + dy);
            let pose = Pose { at, angle, scale: (1.0, 1.0), alpha: 1.0, shade: [1.0; 3], glint: 0.0 };
            draw(c, &self.ice, (w, h), None, &Piece::whole(w, h), &pose);
        }
        if t < self.impact {
            return true;
        }
        if !self.broken {
            self.shatter(floor);
        }
        let age = t - self.impact;
        let ending = 1.0 - smooth(FREEZE_END - 0.4, FREEZE_END - 0.04, t);
        // 溅起的冰雾
        let hit = self.off.0 + w as f32 / 2.0 + self.tilt.signum() * (w as f32 / 2.0 - 18.0 * s);
        for i in 0..18 {
            let r = |n: i32| hash(i, n, self.seed + 90);
            let grow = 1.0 - (1.0 - (age / 0.7).min(1.0)).powi(2);
            let x = hit + (r(0) - 0.5) * (50.0 + 210.0 * grow) * s;
            let y = floor - (2.0 + 30.0 * r(1) * grow) * s;
            c.soft(x, y, (16.0 + 34.0 * r(2) * grow) * s, Rgb(206.0, 230.0, 248.0), 0.15 * (1.0 - smooth(0.05, 0.75, age)) * ending);
        }
        for (id, p) in self.shards.iter_mut().enumerate() {
            p.v.1 += 1500.0 * s * dt;
            p.at = (p.at.0 + p.v.0 * dt, p.at.1 + p.v.1 * dt);
            p.angle += p.spin * dt;
            p.flip += p.flip_v * dt;
            let r = p.piece.area.sqrt() * 0.42;
            if p.at.1 > floor - r {
                p.at.1 = floor - r;
                if p.v.1 > 0.0 {
                    p.v = (p.v.0 * 0.72, -p.v.1 * 0.36);
                    p.spin *= -0.6;
                    p.flip_v *= 0.62;
                }
            }
            let turn = p.flip.cos();
            let pose = Pose {
                at: p.at,
                angle: p.angle,
                scale: (1.0, 0.30 + 0.70 * turn.abs()),
                alpha: (1.0 - smooth(p.life * 0.5, p.life, age)) * ending,
                // 背光的一面偏蓝，不发灰
                shade: [0.70, 0.84, 0.97].map(|v| v + (1.04 - v) * turn.abs()),
                // 翻到某个角度时闪一下
                glint: (p.flip * 1.0 + id as f32).sin().max(0.0).powi(14) * 0.38,
            };
            draw(c, &self.ice, (w, h), Some((&self.ids, id as u16)), &p.piece, &pose);
        }
        for p in &mut self.chips {
            p.v.1 += 1300.0 * s * dt;
            p.at = (p.at.0 + p.v.0 * dt, p.at.1 + p.v.1 * dt);
            p.angle += p.spin * dt;
            if p.at.1 > floor - p.size && p.v.1 > 0.0 {
                p.at.1 = floor - p.size;
                p.v = (p.v.0 * 0.6, -p.v.1 * 0.3);
            }
            let a = (1.0 - smooth(p.life * 0.4, p.life, age)) * ending;
            let col = Rgb(116.0, 180.0, 226.0).lerp(Rgb(250.0, 254.0, 255.0), p.tone);
            c.rect(p.at.0, p.at.1, (p.size, p.size * 0.55), p.angle, col, a * 0.92);
        }
        true
    }
}
