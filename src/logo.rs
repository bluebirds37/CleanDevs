//! 品牌标志：C 形环 + 被扫出去的产物方块。
//!
//! 同一套几何同时用于三处：窗口图标、界面里的标志、`assets/` 下的位图素材，
//! 因此不依赖任何图片解码库，纯程序化渲染 + 4×4 超采样抗锯齿。

/// 渲染 size×size 的 RGBA8 位图（直通 alpha，非预乘）。
pub fn render(size: u32) -> Vec<u8> {
    const SS: u32 = 4;
    let samples = (SS * SS) as f32;
    let size = size.max(1);
    let n = size * SS;
    let mut out = vec![0u8; (size * size * 4) as usize];
    let mut acc = vec![0f32; (size * size * 4) as usize];
    let inv = 1.0 / n as f32;

    for y in 0..n {
        for x in 0..n {
            let c = sample((x as f32 + 0.5) * inv, (y as f32 + 0.5) * inv);
            let i = (((y / SS) * size + (x / SS)) * 4) as usize;
            acc[i] += c[0] * c[3];
            acc[i + 1] += c[1] * c[3];
            acc[i + 2] += c[2] * c[3];
            acc[i + 3] += c[3];
        }
    }

    for i in (0..acc.len()).step_by(4) {
        let sum_a = acc[i + 3];
        let a = sum_a / samples;
        if a <= 0.002 {
            continue;
        }
        // 预乘还原成直通 alpha：颜色 = Σ(c·α) / Σα
        out[i] = (acc[i] / sum_a * 255.0).round().clamp(0.0, 255.0) as u8;
        out[i + 1] = (acc[i + 1] / sum_a * 255.0).round().clamp(0.0, 255.0) as u8;
        out[i + 2] = (acc[i + 2] / sum_a * 255.0).round().clamp(0.0, 255.0) as u8;
        out[i + 3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    out
}

/// 归一化坐标（0..1）处的一次采样，返回直通 alpha 的 (r,g,b,a)。
fn sample(x: f32, y: f32) -> [f32; 4] {
    // 圆角方形容器
    if BADGE.sdf(x, y) > 0.0 {
        return [0.0, 0.0, 0.0, 0.0];
    }

    let mut c = gradient_bg(x, y);
    c = over(c, (1.0, 1.0, 1.0), glow(x, y));
    c = over(c, (1.0, 1.0, 1.0), ring(x, y));

    // 被扫出去的产物：一块圆角方块，略微倾斜
    if CHUNK.sdf(x, y) <= 0.0 {
        let (lx, ly) = CHUNK.local(x, y);
        let t = ((lx / CHUNK.hw + 1.0) * 0.5 + (ly / CHUNK.hh + 1.0) * 0.5) * 0.5;
        c = over(
            c,
            lerp3((0.992, 0.902, 0.541), (0.961, 0.620, 0.043), t),
            1.0,
        );
        // 顶部高光
        if ly < -CHUNK.hh + 0.0620 {
            c = over(c, (1.0, 1.0, 1.0), 0.22);
        }
    }

    c
}

/// 圆角矩形（可带旋转），用有向距离判断内外。
#[derive(Clone, Copy)]
struct RoundRect {
    cx: f32,
    cy: f32,
    hw: f32,
    hh: f32,
    r: f32,
    /// 弧度，正值为屏幕坐标下的顺时针
    angle: f32,
}

impl RoundRect {
    /// 转到矩形自身的坐标系。
    fn local(&self, x: f32, y: f32) -> (f32, f32) {
        let (s, co) = self.angle.sin_cos();
        let dx = x - self.cx;
        let dy = y - self.cy;
        (dx * co + dy * s, -dx * s + dy * co)
    }

    /// <=0 表示在内部。
    fn sdf(&self, x: f32, y: f32) -> f32 {
        let (lx, ly) = self.local(x, y);
        let qx = lx.abs() - (self.hw - self.r);
        let qy = ly.abs() - (self.hh - self.r);
        let ox = qx.max(0.0);
        let oy = qy.max(0.0);
        (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - self.r
    }
}

/// 图标外框：512 画布上圆角 116。
const BADGE: RoundRect = RoundRect {
    cx: 0.5,
    cy: 0.5,
    hw: 0.5,
    hh: 0.5,
    r: 0.2266,
    angle: 0.0,
};

/// 缺口里那块产物：74×74，中心 412.6，倾斜 -15°。
const CHUNK: RoundRect = RoundRect {
    cx: 0.806,
    cy: 0.5,
    hw: 0.0723,
    hh: 0.0723,
    r: 0.0430,
    angle: -0.261_799_4,
};

/// 背景渐变：靛蓝 → 紫罗兰，沿对角方向。
fn gradient_bg(x: f32, y: f32) -> [f32; 4] {
    let (x0, y0) = (0.156, 0.047);
    let (dx, dy) = (0.688, 0.906);
    let t = (((x - x0) * dx + (y - y0) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    let c = if t < 0.48 {
        lerp3((0.388, 0.400, 0.945), (0.310, 0.275, 0.898), t / 0.48)
    } else {
        lerp3(
            (0.310, 0.275, 0.898),
            (0.486, 0.227, 0.929),
            (t - 0.48) / 0.52,
        )
    };
    [c.0, c.1, c.2, 1.0]
}

/// 左上角柔光，让纯色块有一点体积感。
fn glow(x: f32, y: f32) -> f32 {
    let d = ((x - 0.293).powi(2) + (y - 0.188).powi(2)).sqrt() / 0.703;
    (1.0 - d).clamp(0.0, 1.0) * 0.26
}

/// C 形环：开口朝右，缺口 ±34°。
fn ring(x: f32, y: f32) -> f32 {
    let dx = x - 0.5;
    let dy = y - 0.5;
    let d = (dx * dx + dy * dy).sqrt();
    let half_width = 0.0547;
    if (d - 0.2617).abs() > half_width {
        return 0.0;
    }
    let angle = dy.atan2(dx).to_degrees();
    if angle.abs() < 34.0 {
        return 0.0;
    }
    1.0
}

fn over(base: [f32; 4], color: (f32, f32, f32), alpha: f32) -> [f32; 4] {
    // 底色始终不透明，直接按 alpha 混色即可
    let a = alpha.clamp(0.0, 1.0);
    [
        base[0] * (1.0 - a) + color.0 * a,
        base[1] * (1.0 - a) + color.1 * a,
        base[2] * (1.0 - a) + color.2 * a,
        1.0,
    ]
}

fn lerp3(a: (f32, f32, f32), b: (f32, f32, f32), t: f32) -> (f32, f32, f32) {
    let t = t.clamp(0.0, 1.0);
    (
        a.0 + (b.0 - a.0) * t,
        a.1 + (b.1 - a.1) * t,
        a.2 + (b.2 - a.2) * t,
    )
}

/// 给 egui 用的纹理源。
pub fn color_image(size: u32) -> egui::ColorImage {
    let pixels = render(size);
    egui::ColorImage::from_rgba_unmultiplied([size as usize, size as usize], &pixels)
}

/// 给窗口图标用的数据。
pub fn icon(size: u32) -> egui::IconData {
    egui::IconData {
        rgba: render(size),
        width: size,
        height: size,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 生成 assets/ 下的位图素材（PNG 多尺寸 + Windows ICO）。
    #[test]
    fn writes_logo_assets() {
        let dir = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/assets"));
        std::fs::create_dir_all(dir.join("png")).unwrap();

        let sizes = [16u32, 32, 48, 64, 128, 256, 512, 1024];
        let mut pngs: Vec<(u32, Vec<u8>)> = Vec::new();
        for size in sizes {
            let rgba = render(size);
            let img = image::RgbaImage::from_raw(size, size, rgba.clone()).expect("rgba buffer");
            let path = dir.join("png").join(format!("logo-{size}.png"));
            img.save(&path).expect("save png");
            let mut bytes = Vec::new();
            img.write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .expect("encode png");
            pngs.push((size, bytes));
        }

        // Windows 图标：多尺寸 PNG 负载的 ICO
        let ico_sizes: [u32; 6] = [16, 32, 48, 64, 128, 256];
        let mut ico = Vec::new();
        ico.extend_from_slice(&0u16.to_le_bytes()); // reserved
        ico.extend_from_slice(&1u16.to_le_bytes()); // type: icon
        ico.extend_from_slice(&(ico_sizes.len() as u16).to_le_bytes());
        let mut offset = 6 + 16 * ico_sizes.len() as u32;
        for size in ico_sizes {
            let bytes = &pngs.iter().find(|(s, _)| *s == size).unwrap().1;
            ico.push(if size >= 256 { 0 } else { size as u8 });
            ico.push(if size >= 256 { 0 } else { size as u8 });
            ico.push(0); // 调色板
            ico.push(0); // 保留
            ico.extend_from_slice(&1u16.to_le_bytes()); // 色彩平面
            ico.extend_from_slice(&32u16.to_le_bytes()); // 位深
            ico.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            ico.extend_from_slice(&offset.to_le_bytes());
            offset += bytes.len() as u32;
        }
        for size in ico_sizes {
            ico.extend_from_slice(&pngs.iter().find(|(s, _)| *s == size).unwrap().1);
        }
        std::fs::write(dir.join("icon.ico"), &ico).expect("write ico");

        // macOS 图标集，交给 iconutil 打包（见 README「图标」一节）
        let iconset = dir.join("icon.iconset");
        std::fs::create_dir_all(&iconset).unwrap();
        for (name, size) in [
            ("icon_16x16.png", 16u32),
            ("icon_16x16@2x.png", 32),
            ("icon_32x32.png", 32),
            ("icon_32x32@2x.png", 64),
            ("icon_128x128.png", 128),
            ("icon_128x128@2x.png", 256),
            ("icon_256x256.png", 256),
            ("icon_256x256@2x.png", 512),
            ("icon_512x512.png", 512),
            ("icon_512x512@2x.png", 1024),
        ] {
            std::fs::copy(
                dir.join("png").join(format!("logo-{size}.png")),
                iconset.join(name),
            )
            .expect("copy iconset entry");
        }
    }

    #[test]
    fn renders_opaque_center_and_transparent_corner() {
        let px = render(64);
        let at = |x: usize, y: usize| -> [u8; 4] {
            let i = (y * 64 + x) * 4;
            [px[i], px[i + 1], px[i + 2], px[i + 3]]
        };
        assert_eq!(at(0, 0)[3], 0, "圆角外的角落应完全透明");
        assert_eq!(at(32, 32)[3], 255, "中心必须不透明");

        // 环上一点（正上方）：应为白色
        let ring = at(32, 15);
        assert!(
            ring[0] > 230 && ring[1] > 230 && ring[2] > 230,
            "环形笔画应该是白色，实际 {ring:?}"
        );
        // 左上角：品牌靛蓝/紫罗兰，蓝色通道明显高于红色
        let corner = at(10, 10);
        assert!(
            corner[2] > corner[0] + 20,
            "背景应为偏蓝紫的品牌色，实际 {corner:?}"
        );
        // 缺口里的方块：应带暖色（红 > 蓝）
        let chunk = at(51, 32);
        assert!(
            chunk[0] > chunk[2],
            "被扫出去的方块应为琥珀色，实际 {chunk:?}"
        );
    }
}
