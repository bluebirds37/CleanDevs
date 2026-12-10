//! 轻量动画基础：缓动曲线、补间、脉冲相位与自绘加载动效。
//!
//! egui 是即时模式 UI，没有隐式的补间机制，所有动画都是「每帧按时间算出当前值」。
//! 这里只放与配色无关的数学和绘制工具，颜色一律由调用方（theme / 视图）传入。

use std::f32::consts::TAU;

use egui::{Color32, Painter, Pos2, Shape, Stroke, Vec2};

pub fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// 起步快、收尾慢，界面上大部分「出现」动画都用它。
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = clamp01(t);
    1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t)
}

pub fn ease_in_cubic(t: f32) -> f32 {
    let t = clamp01(t);
    t * t * t
}

pub fn ease_in_out_cubic(t: f32) -> f32 {
    let t = clamp01(t);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// 带一点点回弹的收尾，用于「完成」打勾的弹出。
pub fn ease_out_back(t: f32) -> f32 {
    const C1: f32 = 1.70158;
    let t = clamp01(t);
    let c3 = C1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + C1 * (t - 1.0).powi(2)
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = clamp01(t);
    let mix = |x: u8, y: u8| lerp(x as f32, y as f32, t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

/// 帧间隔（秒）。掉帧时限制上限，避免动画瞬移。
pub fn dt(ctx: &egui::Context) -> f32 {
    ctx.input(|i| i.stable_dt).clamp(1.0 / 240.0, 0.1)
}

/// 单调时钟（秒），用于脉冲与旋转相位。
pub fn time(ctx: &egui::Context) -> f32 {
    ctx.input(|i| i.time) as f32
}

/// 0..1 的呼吸相位。
pub fn pulse(ctx: &egui::Context, period: f32) -> f32 {
    let period = period.max(0.05);
    (time(ctx) * TAU / period).sin() * 0.5 + 0.5
}

/// 0..TAU 的旋转相位。
pub fn spin(ctx: &egui::Context, turns_per_second: f32) -> f32 {
    (time(ctx) * turns_per_second * TAU).rem_euclid(TAU)
}

/// 指数趋近的补间值：每帧按比例收敛，天然带减速手感，也不会越过目标。
#[derive(Clone, Copy, Debug, Default)]
pub struct Tween {
    value: f32,
}

impl Tween {
    pub fn new(value: f32) -> Self {
        Self { value }
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    pub fn set(&mut self, value: f32) {
        self.value = value;
    }

    /// `speed` 越大越快（约等于每秒收敛速度），`dt` 取 [`dt`]。
    pub fn approach(&mut self, target: f32, dt: f32, speed: f32) -> f32 {
        if !target.is_finite() {
            return self.value;
        }
        let k = 1.0 - (-speed * dt.max(0.0)).exp();
        self.value += (target - self.value) * k;
        if (target - self.value).abs() < 0.0005 {
            self.value = target;
        }
        self.value
    }
}

/// 顺时针圆弧加载指示（egui 没有内置 spinner，这里自绘，尾部渐隐）。
pub fn spinner(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    color: Color32,
    phase: f32,
    width: f32,
) {
    const SEGS: usize = 32;
    const SPAN: f32 = TAU * 0.78;
    for i in 0..SEGS {
        let t0 = i as f32 / SEGS as f32;
        let t1 = (i + 1) as f32 / SEGS as f32;
        let a0 = phase + SPAN * t0;
        let a1 = phase + SPAN * t1;
        let p0 = center + Vec2::new(a0.cos(), a0.sin()) * radius;
        let p1 = center + Vec2::new(a1.cos(), a1.sin()) * radius;
        let a = 0.10 + 0.90 * t0.powf(1.6);
        painter.line_segment([p0, p1], Stroke::new(width, color.gamma_multiply(a)));
    }
}

/// 完成标记：圆底按 `progress` 淡入，对勾随后描出，收尾带一点回弹。
pub fn check_badge(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    fg: Color32,
    bg: Color32,
    progress: f32,
) {
    let progress = clamp01(progress);
    if progress <= 0.0 {
        return;
    }
    let scale = 0.55 + 0.45 * ease_out_back(progress);
    let r = radius * scale;
    painter.circle_filled(center, r, bg.gamma_multiply(ease_out_cubic(progress)));

    let draw = clamp01((progress - 0.22) / 0.55);
    if draw <= 0.0 {
        return;
    }
    let a = center + Vec2::new(-0.42, 0.03) * r;
    let b = center + Vec2::new(-0.10, 0.34) * r;
    let c = center + Vec2::new(0.44, -0.30) * r;
    let l1 = (b - a).length().max(0.001);
    let l2 = (c - b).length().max(0.001);
    let d = (l1 + l2) * draw;
    let stroke = Stroke::new((radius * 0.17).max(1.8), fg);
    if d <= l1 {
        let end = a + (b - a) * (d / l1);
        painter.add(Shape::line(vec![a, end], stroke));
    } else {
        let end = b + (c - b) * ((d - l1) / l2);
        painter.add(Shape::line(vec![a, b, end], stroke));
    }
}

/// 描出一条对勾（不带圆底），`progress` 控制描边长度，用于自绘勾选框。
pub fn check_mark(
    painter: &Painter,
    center: Pos2,
    scale: f32,
    color: Color32,
    progress: f32,
    width: f32,
) {
    let progress = clamp01(progress);
    if progress <= 0.0 {
        return;
    }
    let a = center + Vec2::new(-0.78, 0.02) * scale;
    let b = center + Vec2::new(-0.22, 0.56) * scale;
    let c = center + Vec2::new(0.80, -0.52) * scale;
    let l1 = (b - a).length().max(0.001);
    let l2 = (c - b).length().max(0.001);
    let d = (l1 + l2) * progress;
    let stroke = Stroke::new(width, color);
    if d <= l1 {
        painter.add(Shape::line(vec![a, a + (b - a) * (d / l1)], stroke));
    } else {
        painter.add(Shape::line(
            vec![a, b, b + (c - b) * ((d - l1) / l2)],
            stroke,
        ));
    }
}

/// 呼吸光晕：在已有圆点外画一圈随时间扩散的淡色环，用于「正在工作」的状态点。
pub fn halo(painter: &Painter, center: Pos2, radius: f32, color: Color32, phase: f32) {
    let spread = 1.0 + 2.6 * phase;
    painter.circle_stroke(
        center,
        radius * spread,
        Stroke::new(1.4, color.gamma_multiply(1.0 - phase)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_curves_are_bounded() {
        for step in 0..=20 {
            let t = step as f32 / 20.0;
            for v in [
                ease_out_cubic(t),
                ease_in_cubic(t),
                ease_in_out_cubic(t),
                ease_out_back(t),
            ] {
                assert!(v.is_finite(), "t={t} 产生非法值");
            }
            assert!((ease_out_cubic(t) - 1.0).abs() < 0.0001 || t < 1.0);
        }
        assert!((ease_out_cubic(0.0)).abs() < 1e-6);
        assert!((ease_out_cubic(1.0) - 1.0).abs() < 1e-6);
        assert!((ease_in_out_cubic(0.5) - 0.5).abs() < 0.01);
    }

    #[test]
    fn tween_converges_and_does_not_overshoot() {
        let mut tween = Tween::new(0.0);
        for _ in 0..120 {
            let v = tween.approach(1.0, 1.0 / 60.0, 9.0);
            assert!((-0.0001..=1.0001).contains(&v), "补间越过目标：{v}");
        }
        assert!((tween.value() - 1.0).abs() < 0.01, "补间未收敛");

        // 目标变小时同样收敛，不振荡
        for _ in 0..120 {
            tween.approach(0.3, 1.0 / 60.0, 9.0);
        }
        assert!((tween.value() - 0.3).abs() < 0.01);
    }

    #[test]
    fn color_lerp_hits_both_ends() {
        let a = Color32::from_rgb(0, 0, 0);
        let b = Color32::from_rgb(255, 128, 64);
        assert_eq!(lerp_color(a, b, 0.0), a);
        assert_eq!(lerp_color(a, b, 1.0), b);
        assert_eq!(lerp_color(a, b, 2.0), b);
    }
}
