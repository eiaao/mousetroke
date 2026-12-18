//! Hand-illustrated typing poses. The shoulder, knit cuff and fingertip are
//! one drawing. Choose the matching foreshortening, then pivot at the tip.
use super::{assets, cutout, manifest, sk, Layout, Part, Pet, Pixmap, Transform};
use crate::pet::Mood;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Poses {
    // The first pair has a separate sheet for animated busts. New sheets
    // share the four busts between preview and motion, with arms alongside.
    reach: Option<String>,
    arms: Option<[[u32; 4]; 2]>,
    center_x: f32,
    active_x: [f32; 4],
    // Shoulder and fingertip in each sleeve's local pixel coordinates.
    sleeves: [[f32; 4]; 2],
    tap: [u32; 4],
    focus: [u32; 4],
    combo: [u32; 4],
    bonus: [u32; 4],
    sleep: [u32; 4],
    cover: String,
}

struct Sleeve {
    art: Pixmap,
    shoulder: [f32; 2],
    finger: [f32; 2],
}
impl Sleeve {
    // A straight fingertip is more legible than a hand rotated to match a
    // remote key. Return the elbow so the upper sleeve can cover the gap.
    fn place(
        &self,
        start: [f32; 2],
        tip: [f32; 2],
        scale: f32,
        wrist: bool,
    ) -> (Transform, [f32; 2]) {
        let [px, py] = self.finger;
        let (dx, dy) = (tip[0] - start[0], tip[1] - start[1]);
        let flip = if dx < 0. { -1. } else { 1. };
        let (ux, uy) = (px - self.shoulder[0], py - self.shoulder[1]);
        let mut angle = dy.atan2(dx.abs()) - uy.atan2(ux);
        let distance = dx.hypot(dy);
        let length = ux.hypot(uy);
        let max_size = if wrist {
            angle = angle.clamp(-0.26, 0.26);
            1.12
        } else {
            1.0
        };
        let size = (distance / length).clamp(0.8, max_size) * scale;
        let (sin, cos) = angle.sin_cos();
        let (a, b, c, d) = (
            flip * cos * size,
            sin * size,
            -flip * sin * size,
            cos * size,
        );
        let elbow = [
            tip[0] - (a * ux + c * uy) / scale,
            tip[1] - (b * ux + d * uy) / scale,
        ];
        (
            Transform::from_row(
                a,
                b,
                c,
                d,
                tip[0] * scale - a * px - c * py,
                tip[1] * scale - b * px - d * py,
            ),
            elbow,
        )
    }
}

// Only the expression layer is blended. Never cache the keyboard, bubbles,
// or the previous screen frame. A new expression can interrupt an old fade.
#[derive(Default)]
pub(super) struct Expression {
    target: Mood,
    from: [f32; 7],
    since: u64,
    duration: u64,
}

impl Expression {
    fn weights(&mut self, now: u64) -> [f32; 7] {
        let elapsed = now.saturating_sub(self.since);
        if elapsed >= self.duration {
            self.duration = 0;
            let mut w = [0.; 7];
            w[self.target as usize] = 1.;
            return w;
        }
        let t = elapsed as f32 / self.duration as f32;
        // Ease both ends, but pass quickly through the overlapping eye lines.
        let incoming = t * t;
        let outgoing = (1. - t) * (1. - t);
        let amount = incoming / (incoming + 0.60 * outgoing);
        let mut w = self.from.map(|value| value * (1. - amount));
        w[self.target as usize] += amount;
        w
    }

    pub(super) fn needs_frame(&self, target: Mood) -> bool {
        self.duration != 0 || self.target != target
    }

    pub(super) fn update(&mut self, next: Mood, now: u64, reduced: bool) -> [f32; 7] {
        if reduced {
            *self = Self {
                target: next,
                ..Self::default()
            };
        } else if next != self.target {
            self.from = self.weights(now);
            self.since = now;
            self.duration = match next {
                Mood::Idle => 230,
                Mood::Sleep => 320,
                Mood::Cover => 220,
                Mood::Tap => 160,
                _ => 185,
            };
            self.target = next;
        }
        self.weights(now)
    }
}

pub(super) struct TypingArt {
    expression: Expression,
    blend: Pixmap,
    shift_limits: [f32; 2],
    center_x: f32,
    active_x: [f32; 4],
    scale: f32,
    faces: [Pixmap; 7],
    active: Option<[Pixmap; 4]>,
    arms: [Sleeve; 2],
    upper: Sleeve,
}
impl TypingArt {
    pub fn new(item: &Part, poses: &Poses, scale: f32) -> Self {
        let sheet = Pixmap::decode_png(assets::layer(&item.layers[0])).expect("mood sheet");
        let reach = poses
            .reach
            .as_ref()
            .map(|file| Pixmap::decode_png(assets::layer(file)).expect("reach sheet"));
        let parts = reach.as_ref().unwrap_or(&sheet);
        let [_, height] = manifest().anchors.portrait_base;
        let cache = |sheet: &Pixmap, rect: [u32; 4]| {
            let face = cutout(sheet, rect);
            let ratio = height * scale / face.height() as f32;
            let mut scaled = Pixmap::new(
                (face.width() as f32 * ratio).ceil() as u32,
                (height * scale).ceil() as u32,
            )
            .unwrap();
            scaled.draw_pixmap(
                0,
                0,
                face.as_ref(),
                &smooth(),
                Transform::from_scale(ratio, ratio),
                None,
            );
            scaled
        };
        let cover = Pixmap::decode_png(assets::layer(&poses.cover)).expect("covered eyes");
        let faces = [
            cache(&sheet, item.tile.unwrap()),
            cache(&sheet, poses.tap),
            cache(&sheet, poses.focus),
            cache(&sheet, poses.combo),
            cache(&sheet, poses.bonus),
            cache(&sheet, poses.sleep),
            cache(&cover, [0, 0, cover.width(), cover.height()]),
        ];
        let active = reach.as_ref().map(|busts| {
            [[0, 0], [160, 0], [320, 0], [320, 160]].map(|[x, y]| cache(busts, [x, y, 160, 152]))
        });
        let rects = poses
            .arms
            .unwrap_or([[48, 188, 59, 95], [154, 179, 97, 103]]);
        let arms = std::array::from_fn(|i| {
            let [sx, sy, fx, fy] = poses.sleeves[i];
            Sleeve {
                art: cutout(parts, rects[i]),
                shoulder: [sx, sy],
                finger: [fx, fy],
            }
        });
        let sx = arms[0].shoulder[0];
        // Curly hair, horns and ears need different margins. Keep the same
        // limits throughout a crossfade, including a transition from sleep.
        let mut shift_limits = [-920_f32, 920_f32];
        for (i, face) in faces.iter().enumerate() {
            let (center, width) = if (1..=4).contains(&i) {
                (
                    poses.active_x[i - 1],
                    active.as_ref().map_or(face, |a| &a[i - 1]).width(),
                )
            } else {
                (poses.center_x, face.width())
            };
            let half = (width as f32 * 0.5 + 1.) / scale;
            shift_limits[0] = shift_limits[0].max(half - center);
            shift_limits[1] = shift_limits[1].min(920. - center - half);
        }
        Self {
            expression: Expression::default(),
            shift_limits,
            blend: Pixmap::new((448. * scale).ceil() as u32, faces[0].height()).unwrap(),
            center_x: poses.center_x,
            active_x: poses.active_x,
            scale,
            faces,
            active,
            arms,
            // Only the knitted shoulder from the short sleeve, without the cuff.
            upper: Sleeve {
                art: cutout(parts, [rects[0][0], rects[0][1], rects[0][2], 50]),
                shoulder: [sx, 21.],
                finger: [sx, 46.],
            },
        }
    }

    fn bust(&self, pm: &mut Pixmap, face: &Pixmap, center: f32, down: f32) {
        let x = (center * self.scale - face.width() as f32 / 2.).round() as i32;
        pm.draw_pixmap(
            x,
            (down * self.scale).round() as i32,
            face.as_ref(),
            &sk::PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }

    fn target(pet: &Pet, now: u64, reduced: bool) -> Mood {
        match pet.mood(now) {
            Mood::Idle if !reduced && pet.click_until > now => Mood::Tap,
            mood => mood,
        }
    }

    pub(super) fn needs_frame(&self, pet: &Pet, now: u64, reduced: bool) -> bool {
        self.expression.needs_frame(Self::target(pet, now, reduced))
    }

    fn draw_face(&mut self, pm: &mut Pixmap, weights: [f32; 7], shift: f32, down: f32) {
        let left =
            ((self.center_x + shift) * self.scale - self.blend.width() as f32 / 2.).round() as i32;
        if self.expression.duration != 0 {
            self.blend.fill(sk::Color::TRANSPARENT);
        }
        for (i, opacity) in weights.into_iter().enumerate() {
            if opacity <= 0. {
                continue;
            }
            let (face, center) = if (1..=self.active_x.len()).contains(&i) {
                let face = self.active.as_ref().map_or(&self.faces[i], |a| &a[i - 1]);
                (face, self.active_x[i - 1])
            } else {
                (&self.faces[i], self.center_x)
            };
            if opacity >= 1. {
                self.bust(pm, face, center + shift, down);
                return;
            }
            // Add weighted premultiplied pixels on transparent backing. Two
            // source-over fades would let the desktop show through the face.
            let x = ((center + shift) * self.scale - face.width() as f32 / 2.).round() as i32;
            let paint = sk::PixmapPaint {
                opacity,
                blend_mode: sk::BlendMode::Plus,
                ..Default::default()
            };
            self.blend.draw_pixmap(
                x - left,
                0,
                face.as_ref(),
                &paint,
                Transform::identity(),
                None,
            );
        }
        // A slight nod carries the change of expression. Its height depends
        // on the visible mix so interrupting a fade cannot reset the motion.
        let dip = 12. * (1. - weights.iter().map(|w| w * w).sum::<f32>());
        self.bust(pm, &self.blend, self.center_x + shift, down + dip);
    }

    pub fn draw(&mut self, pm: &mut Pixmap, pet: &Pet, layout: &Layout, now: u64, reduced: bool) {
        let target = Self::target(pet, now, reduced);
        let weights = self.expression.update(target, now, reduced);
        let active = weights[1..=self.active_x.len()].iter().sum::<f32>().min(1.);
        let typing = matches!(target, Mood::Tap | Mood::Focus | Mood::Combo | Mood::Bonus);
        if reduced || (active == 0. && !typing) {
            if reduced && typing && self.active.is_none() {
                self.draw_face(pm, weights, 0., 0.);
                self.draw_arms(pm, [[411., 314.], [502., 314.]], [0.; 2], 0., 1.);
            } else if reduced {
                self.bust(pm, &self.faces[target as usize], self.center_x, 0.);
            } else {
                self.draw_face(pm, weights, 0., 0.);
            }
            if pet.click_until > now {
                super::contact(
                    pm,
                    [126., 329.],
                    Transform::from_scale(self.scale, self.scale),
                );
            }
            return;
        }
        let rest = [[411., 289.], [502., 289.]];
        let mut tips = [[0.; 2]; 2];
        let mut engaged = [0.; 2];
        for side in 0..2 {
            let (point, weight) = pet.reach(layout, side, now, rest[side], false);
            engaged[side] = weight;
            tips[side] = [point[0], point[1] + 25.];
        }
        let newest = pet
            .held
            .iter()
            .rev()
            .find_map(|p| p.center(layout).map(|c| (p.start, crate::pet::hand(c[0]))));
        let primary = match newest {
            Some((start, side))
                if pet.click_until <= now || start > pet.click_until.saturating_sub(290) =>
            {
                side
            }
            _ => 0,
        };
        let [shift, down] = pose(&mut tips, engaged, primary);
        let opacity = if typing {
            active.max(engaged[0]).max(engaged[1])
        } else {
            active
        };
        let adjust = [shift * (opacity - 1.), down * (opacity - 1.)];
        let (shift, down) = (shift * opacity, down * opacity);
        let lean = shift.clamp(self.shift_limits[0], self.shift_limits[1]);
        self.draw_face(pm, weights, lean, down);
        // The resting hand follows the torso. Keep each engaged shoulder
        // and finger together so reaching a corner never stretches a sleeve.
        let shoulders = std::array::from_fn(|i| {
            let follow = (lean - shift) * (1. - engaged[i]);
            tips[i][0] += adjust[0] + follow;
            tips[i][1] += adjust[1];
            shift + follow
        });
        self.draw_arms(pm, tips, shoulders, down, opacity);
    }

    fn draw_arms(
        &self,
        pm: &mut Pixmap,
        tips: [[f32; 2]; 2],
        shoulders: [f32; 2],
        down: f32,
        opacity: f32,
    ) {
        let paint = sk::PixmapPaint {
            opacity,
            ..smooth()
        };
        for (side, tip) in tips.into_iter().enumerate() {
            let shoulder = [SHOULDERS[side] + shoulders[side], SHOULDER_Y + down];
            let dx = (tip[0] - shoulder[0]).abs();
            let dy = tip[1] - shoulder[1];
            let arm = &self.arms[usize::from(dx > dy * 0.41)];
            let (pose, elbow) = arm.place(shoulder, tip, self.scale, true);
            if (elbow[0] - shoulder[0]).hypot(elbow[1] - shoulder[1]) > 24. {
                let (upper, _) = self.upper.place(shoulder, elbow, self.scale, false);
                pm.draw_pixmap(0, 0, self.upper.art.as_ref(), &paint, upper, None);
            }
            pm.draw_pixmap(0, 0, arm.art.as_ref(), &paint, pose, None);
        }
    }
}

fn smooth() -> sk::PixmapPaint {
    sk::PixmapPaint {
        quality: sk::FilterQuality::Bilinear,
        ..Default::default()
    }
}

// Measured from the A and H poses. The same short reach applies to
// outer columns, the space bar and the numeric keypad.
const SHOULDERS: [f32; 2] = [399., 513.];
const SHOULDER_Y: f32 = 273.;
const SIDE_REACH: f32 = 41.;
const DOWN_REACH: f32 = 103.;

// Use the final reach, not the animated lean. The bubble outlives the press.
pub(super) fn bubble_on_left(layout: &Layout, key: &str) -> bool {
    layout
        .center(key)
        .is_some_and(|[x, _]| x > SHOULDERS[1] + SIDE_REACH + 35.)
}

fn pose(tips: &mut [[f32; 2]; 2], weights: [f32; 2], primary: usize) -> [f32; 2] {
    let offsets = [tips[0][0] - SHOULDERS[0], tips[1][0] - SHOULDERS[1]];
    let solo = |i: usize| {
        let dx = offsets[i] - [12., -11.][i] * (1. - weights[i]);
        let share = if i == 1 && dx < 0. { 0.70 } else { 0.36 };
        (dx * share).clamp(dx - SIDE_REACH, dx + SIDE_REACH)
    };
    let [l, r] = weights;
    // Intersect the two reachable ranges when both keys fit. Otherwise
    // travel towards the latest key while the other cap stays lit.
    let both = if (offsets[0] - offsets[1]).abs() <= 2. * SIDE_REACH {
        (offsets[0] + offsets[1]) * 0.5
    } else {
        solo(primary)
    };
    let shift = if l == 0. {
        solo(1)
    } else if r == 0. {
        solo(0)
    } else {
        solo(0) * l * (1. - r) + solo(1) * r * (1. - l) + both * l * r
    };
    let down = (tips[0][1].max(tips[1][1]) - SHOULDER_Y - DOWN_REACH).max(0.);
    for side in 0..2 {
        let dx = offsets[side] - shift;
        let available = (1. - (dx.abs() - SIDE_REACH).max(0.) / 35.).max(0.);
        let amount = weights[side] * available;
        let rest_x = [12., -11.][side];
        let goal = dx.clamp(-SIDE_REACH, SIDE_REACH);
        tips[side] = [
            SHOULDERS[side] + shift + rest_x * (1. - amount) + goal * amount,
            314. + down + (tips[side][1] - 314. - down) * amount,
        ];
    }
    [shift, down]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::{hand, layouts};

    #[test]
    fn interrupted_expression_fades_start_at_the_visible_mix_and_stop() {
        let mut expr = Expression::default();
        let rest = expr.weights(0);
        assert_eq!(expr.update(Mood::Tap, 30, false), rest);
        let middle = expr.update(Mood::Tap, 110, false);
        assert!(middle[0] > 0. && middle[1] > middle[0]);
        assert!((middle[0] + middle[1] - 1.).abs() < 0.0001);
        assert_eq!(expr.update(Mood::Focus, 110, false), middle);
        let part = expr.update(Mood::Focus, 180, false);
        assert!(part[0] > 0. && part[1] > 0. && part[2] > 0.);
        assert!((part.iter().sum::<f32>() - 1.).abs() < 0.0001);
        assert_eq!(expr.update(Mood::Focus, 300, false)[2], 1.);
        assert_eq!(expr.duration, 0);
        expr.update(Mood::Combo, 310, false);
        assert_eq!(expr.update(Mood::Idle, 311, true), rest);
        assert_eq!(expr.duration, 0);
    }

    #[test]
    fn short_reach_covers_every_key_and_keeps_both_arms_bounded() {
        for layout in layouts().layouts.values() {
            for key in &layout.keys {
                let target = layout.center(&key.0).unwrap();
                let primary = hand(target[0]);
                for other in [None, Some([280., 415.]), Some([864., 415.])] {
                    let mut tips = [[411., 314.], [502., 314.]];
                    let mut weights = [0., 0.];
                    if let Some(point) = other {
                        let side = hand(point[0]);
                        tips[side] = point;
                        weights[side] = 1.;
                    }
                    tips[primary] = target;
                    weights[primary] = 1.;
                    let [shift, down] = pose(&mut tips, weights, primary);
                    assert!(
                        (tips[primary][0] - target[0]).abs() < 0.01
                            && (tips[primary][1] - target[1]).abs() < 0.01
                    );
                    for side in 0..2 {
                        let dx = tips[side][0] - SHOULDERS[side] - shift;
                        let dy = tips[side][1] - SHOULDER_Y - down;
                        assert!(dx.hypot(dy) < 111., "unexpected reach for {}", key.0);
                    }
                }
            }
        }
    }
}
