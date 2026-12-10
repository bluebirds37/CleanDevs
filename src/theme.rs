//! 视觉主题：调色板、字体、控件样式与自定义绘制小部件。

use std::sync::Arc;

use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Margin, Pos2, Rect,
    Response, RichText, Sense, Stroke, StrokeKind, TextStyle, Ui, Vec2,
};

#[derive(Clone, Copy)]
pub struct Palette {
    pub lang: crate::i18n::Lang,
    pub dark: bool,
    pub bg: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub card_soft: Color32,
    pub border: Color32,
    pub border_soft: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub danger: Color32,
    pub danger_soft: Color32,
    pub warn: Color32,
    pub warn_soft: Color32,
    pub success: Color32,
    pub success_soft: Color32,
    pub shadow: Color32,
}

pub fn palette(lang: crate::i18n::Lang, dark: bool) -> Palette {
    if dark {
        Palette {
            lang,
            dark,
            bg: Color32::from_rgb(0x0E, 0x11, 0x16),
            panel: Color32::from_rgb(0x13, 0x17, 0x1E),
            card: Color32::from_rgb(0x17, 0x1C, 0x24),
            card_soft: Color32::from_rgb(0x1C, 0x22, 0x2B),
            border: Color32::from_rgb(0x26, 0x2C, 0x36),
            border_soft: Color32::from_rgb(0x1F, 0x25, 0x2E),
            text: Color32::from_rgb(0xE8, 0xEB, 0xF0),
            muted: Color32::from_rgb(0x98, 0xA2, 0xB3),
            faint: Color32::from_rgb(0x6B, 0x76, 0x88),
            accent: Color32::from_rgb(0x7C, 0x86, 0xFB),
            accent_hover: Color32::from_rgb(0x94, 0x9C, 0xFC),
            accent_soft: Color32::from_rgb(0x22, 0x27, 0x40),
            danger: Color32::from_rgb(0xF8, 0x71, 0x71),
            danger_soft: Color32::from_rgb(0x38, 0x1C, 0x1F),
            warn: Color32::from_rgb(0xFB, 0xBF, 0x24),
            warn_soft: Color32::from_rgb(0x35, 0x2A, 0x14),
            success: Color32::from_rgb(0x34, 0xD3, 0x99),
            success_soft: Color32::from_rgb(0x14, 0x2F, 0x27),
            shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 90),
        }
    } else {
        Palette {
            lang,
            dark,
            bg: Color32::from_rgb(0xF4, 0xF6, 0xF9),
            panel: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            card_soft: Color32::from_rgb(0xF7, 0xF8, 0xFA),
            border: Color32::from_rgb(0xE3, 0xE7, 0xEE),
            border_soft: Color32::from_rgb(0xEE, 0xF1, 0xF5),
            text: Color32::from_rgb(0x14, 0x18, 0x21),
            muted: Color32::from_rgb(0x6A, 0x72, 0x80),
            faint: Color32::from_rgb(0x98, 0xA1, 0xB0),
            accent: Color32::from_rgb(0x4F, 0x46, 0xE5),
            accent_hover: Color32::from_rgb(0x43, 0x38, 0xCA),
            accent_soft: Color32::from_rgb(0xEE, 0xF0, 0xFE),
            danger: Color32::from_rgb(0xDC, 0x26, 0x26),
            danger_soft: Color32::from_rgb(0xFE, 0xF1, 0xF2),
            warn: Color32::from_rgb(0xB4, 0x53, 0x09),
            warn_soft: Color32::from_rgb(0xFF, 0xF7, 0xED),
            success: Color32::from_rgb(0x05, 0x96, 0x69),
            success_soft: Color32::from_rgb(0xEC, 0xFD, 0xF5),
            shadow: Color32::from_rgba_unmultiplied(15, 23, 42, 18),
        }
    }
}

/// 半透明色（非预乘）。
pub fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

/// 中 / 日 / 韩字体候选，按顺序挂到字体族尾部，逐字形回退。
const FONT_CANDIDATES: &[(&str, &str)] = &[
    // 中文
    ("cjk_zh_pingfang", "/System/Library/Fonts/PingFang.ttc"),
    ("cjk_zh_heiti", "/System/Library/Fonts/STHeiti Light.ttc"),
    ("cjk_zh_win", "C:/Windows/Fonts/msyh.ttc"),
    (
        "cjk_zh_linux",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    ),
    (
        "cjk_zh_wqy",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    ),
    // 韩文
    ("cjk_ko_apple", "/System/Library/Fonts/AppleSDGothicNeo.ttc"),
    ("cjk_ko_win", "C:/Windows/Fonts/malgun.ttf"),
    (
        "cjk_ko_linux",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    ),
    // 日文
    (
        "cjk_ja_hiragino",
        "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc",
    ),
    ("cjk_ja_gb", "/System/Library/Fonts/Hiragino Sans GB.ttc"),
    ("cjk_ja_win", "C:/Windows/Fonts/meiryo.ttc"),
    ("cjk_ja_win2", "C:/Windows/Fonts/YuGothM.ttc"),
    // 兜底：Arial Unicode 覆盖中日韩与西里尔等
    (
        "cjk_unicode",
        "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
    ),
    ("cjk_unicode2", "/Library/Fonts/Arial Unicode.ttf"),
];

fn install_cjk_font(ctx: &egui::Context) {
    // eframe 的 system_fonts 特性已自带系统回退；这里再显式挂一批字体，
    // 保证在无回退提供者（或系统字体族名不匹配）时中文、韩文、日文都不出现方块。
    let mut fonts = egui::FontDefinitions::default();
    let mut loaded: Vec<String> = Vec::new();
    for (name, path) in FONT_CANDIDATES {
        if loaded.contains(&name.to_string()) {
            continue;
        }
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        if bytes.len() < 4096 {
            continue;
        }
        fonts.font_data.insert(
            (*name).to_owned(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        loaded.push((*name).to_owned());
    }
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        let list = fonts.families.entry(family).or_default();
        for name in &loaded {
            list.push(name.clone());
        }
    }
    ctx.set_fonts(fonts);
}

pub fn install(ctx: &egui::Context, lang: crate::i18n::Lang, dark: bool) -> Palette {
    let p = palette(lang, dark);
    let flag = egui::Id::unique("cf_fonts_installed");
    let already = ctx.data(|d| d.get_temp::<bool>(flag)).unwrap_or(false);
    if !already {
        install_cjk_font(ctx);
        ctx.data_mut(|d| d.insert_temp(flag, true));
    }

    ctx.all_styles_mut(|style| {
        style.visuals = if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        let v = &mut style.visuals;
        v.dark_mode = dark;
        v.panel_fill = p.panel;
        v.window_fill = p.card;
        v.extreme_bg_color = p.card_soft;
        v.faint_bg_color = p.card_soft;
        v.code_bg_color = p.card_soft;
        v.text_edit_bg_color = Some(p.card_soft);
        v.window_stroke = Stroke::new(1.0, p.border);
        v.window_corner_radius = CornerRadius::same(14);
        v.menu_corner_radius = CornerRadius::same(10);
        v.window_shadow = egui::epaint::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: p.shadow,
        };
        v.popup_shadow = egui::epaint::Shadow {
            offset: [0, 4],
            blur: 16,
            spread: 0,
            color: p.shadow,
        };
        v.override_text_color = Some(p.text);
        v.weak_text_color = Some(p.muted);
        v.hyperlink_color = p.accent;
        v.warn_fg_color = p.warn;
        v.error_fg_color = p.danger;
        v.selection.bg_fill = alpha(p.accent, 0.28);
        v.selection.stroke = Stroke::new(1.0, p.accent);

        v.widgets.noninteractive.bg_fill = p.card;
        v.widgets.noninteractive.weak_bg_fill = p.card_soft;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
        v.widgets.noninteractive.corner_radius = CornerRadius::same(10);

        v.widgets.inactive.bg_fill = p.card_soft;
        v.widgets.inactive.weak_bg_fill = p.card_soft;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
        v.widgets.inactive.corner_radius = CornerRadius::same(9);

        v.widgets.hovered.bg_fill = p.accent_soft;
        v.widgets.hovered.weak_bg_fill = p.accent_soft;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, alpha(p.accent, 0.55));
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
        v.widgets.hovered.corner_radius = CornerRadius::same(9);
        v.widgets.hovered.expansion = 0.0;

        v.widgets.active.bg_fill = p.accent_soft;
        v.widgets.active.weak_bg_fill = p.accent_soft;
        v.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
        v.widgets.active.fg_stroke = Stroke::new(1.0, p.text);
        v.widgets.active.corner_radius = CornerRadius::same(9);

        v.widgets.open.bg_fill = p.card_soft;
        v.widgets.open.weak_bg_fill = p.card_soft;
        v.widgets.open.bg_stroke = Stroke::new(1.0, p.border);
        v.widgets.open.fg_stroke = Stroke::new(1.0, p.text);
        v.widgets.open.corner_radius = CornerRadius::same(9);

        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(12.0, 6.0);
        style.spacing.interact_size = Vec2::new(24.0, 26.0);
        style.spacing.indent = 18.0;
        style.spacing.slider_width = 160.0;
        style.spacing.scroll.bar_width = 8.0;
        style.spacing.scroll.floating = true;

        style
            .text_styles
            .insert(TextStyle::Heading, FontId::proportional(19.0));
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(13.5));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(13.0));
        style
            .text_styles
            .insert(TextStyle::Small, FontId::proportional(11.5));
        style
            .text_styles
            .insert(TextStyle::Monospace, FontId::monospace(12.0));
    });

    p
}

// ---------------------------------------------------------------- 容器

pub fn card(p: &Palette) -> Frame {
    Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(16))
}

pub fn soft_card(p: &Palette) -> Frame {
    Frame::new()
        .fill(p.card_soft)
        .stroke(Stroke::new(1.0, p.border_soft))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(12))
}

pub fn section_title(ui: &mut Ui, p: &Palette, title: &str, hint: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(14.0).strong().color(p.text));
        if !hint.is_empty() {
            ui.label(RichText::new(hint).size(11.5).color(p.faint));
        }
    });
    ui.add_space(2.0);
}

// ---------------------------------------------------------------- 文本

pub fn ellipsis(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_owned();
    }
    let keep = max_chars.saturating_sub(1);
    let mut out: String = s.chars().take(keep).collect();
    out.push('…');
    out
}

// ---------------------------------------------------------------- 徽标

pub fn badge(ui: &mut Ui, p: &Palette, text: &str, color: Color32) -> Response {
    let font = FontId::proportional(11.0);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let pad = Vec2::new(14.0, 8.0);
    let size = galley.size() + pad;
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    let bg = alpha(color, if p.dark { 0.18 } else { 0.10 });
    ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
    ui.painter()
        .galley(rect.center() - galley.size() * 0.5, galley, color);
    resp
}

pub fn dot(ui: &mut Ui, color: Color32, radius: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(radius * 2.0 + 2.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), radius, color);
    resp
}

/// 自绘勾选框：填充与对勾都带补间，勾选时是「渐显 + 描出」而不是硬切。
pub fn check_box(ui: &mut Ui, p: &Palette, checked: bool, enabled: bool) -> Response {
    let side = 15.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(side + 6.0), Sense::click());
    let box_rect = Rect::from_center_size(rect.center(), Vec2::splat(side));
    let radius = CornerRadius::same(4);
    let ctx = ui.ctx().clone();
    let on = ctx.animate_bool_with_time(resp.id.with("on"), checked, 0.13);
    let hover = ctx.animate_bool_with_time(resp.id.with("hover"), resp.hovered() && enabled, 0.12);
    let tint = if enabled { p.accent } else { p.muted };

    let base = crate::anim::lerp_color(
        Color32::TRANSPARENT,
        alpha(tint, if p.dark { 0.16 } else { 0.10 }),
        hover,
    );
    let fill = crate::anim::lerp_color(base, tint, on);
    let border = if enabled {
        let idle = crate::anim::lerp_color(p.border, alpha(tint, 0.62), hover);
        crate::anim::lerp_color(idle, tint, on)
    } else {
        alpha(p.border, 0.75)
    };

    ui.painter().rect_filled(box_rect, radius, fill);
    ui.painter().rect_stroke(
        box_rect,
        radius,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    if on > 0.02 {
        let color = if enabled {
            Color32::WHITE
        } else {
            alpha(Color32::WHITE, 0.8)
        };
        crate::anim::check_mark(
            ui.painter(),
            box_rect.center(),
            side * 0.34,
            color,
            crate::anim::ease_out_cubic(on),
            1.9,
        );
    }
    if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// 实心小三角，标明当前排序列与方向。
pub fn sort_arrow(painter: &egui::Painter, center: Pos2, desc: bool, color: Color32) {
    let r = 3.1;
    let (y0, y1) = if desc {
        (-r * 0.62, r * 0.72)
    } else {
        (r * 0.62, -r * 0.72)
    };
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x - r, center.y + y0),
            Pos2::new(center.x + r, center.y + y0),
            Pos2::new(center.x, center.y + y1),
        ],
        color,
        Stroke::NONE,
    ));
}

// ---------------------------------------------------------------- 按钮

fn paint_label_button(
    ui: &mut Ui,
    label: &str,
    bg: Color32,
    bg_hover: Color32,
    fg: Color32,
    border: Option<Color32>,
    min_width: f32,
) -> Response {
    let font = FontId::proportional(12.5);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, fg);
    let w = (galley.size().x + 26.0).max(min_width);
    let h = 30.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    // 悬停底色做 130ms 缓动，鼠标划过时不会突兀地闪一下
    let hover = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.13);
    let fill = if hover > 0.002 {
        crate::anim::lerp_color(bg, bg_hover, hover)
    } else {
        bg
    };
    ui.painter().rect_filled(rect, CornerRadius::same(9), fill);
    if let Some(b) = border {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(9),
            Stroke::new(1.0, b),
            StrokeKind::Inside,
        );
    }
    let color = if resp.enabled() { fg } else { alpha(fg, 0.5) };
    if !resp.enabled() {
        // 用半透明底表示禁用
        ui.painter()
            .rect_filled(rect, CornerRadius::same(9), alpha(bg, 0.45));
    }
    ui.painter()
        .galley(rect.center() - galley.size() * 0.5, galley, color);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn primary_button(ui: &mut Ui, p: &Palette, label: &str) -> Response {
    paint_label_button(
        ui,
        label,
        p.accent,
        p.accent_hover,
        Color32::WHITE,
        None,
        0.0,
    )
}

pub fn danger_button(ui: &mut Ui, p: &Palette, label: &str, enabled: bool) -> Response {
    if enabled {
        paint_label_button(
            ui,
            label,
            p.danger,
            alpha(p.danger, 0.86),
            Color32::WHITE,
            None,
            0.0,
        )
    } else {
        paint_label_button(
            ui,
            label,
            p.card_soft,
            p.card_soft,
            p.faint,
            Some(p.border),
            0.0,
        )
    }
}

pub fn ghost_button(ui: &mut Ui, p: &Palette, label: &str) -> Response {
    paint_label_button(ui, label, p.card, p.card_soft, p.text, Some(p.border), 0.0)
}

pub fn link_button(ui: &mut Ui, p: &Palette, label: &str) -> Response {
    link_button_colored(ui, p, label, p.accent)
}

/// 与 `link_button` 相同，但可指定颜色（例如危险操作用 `p.danger`）。
pub fn link_button_colored(ui: &mut Ui, p: &Palette, label: &str, tint: Color32) -> Response {
    let font = FontId::proportional(12.0);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, tint);
    let size = galley.size() + Vec2::new(4.0, 6.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    // hover 时颜色提亮、下划线从左到右展开
    let hover = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.11);
    let target = if tint == p.accent {
        p.accent_hover
    } else {
        lighten(tint, 26)
    };
    let color = crate::anim::lerp_color(tint, target, hover);
    ui.painter().galley(rect.min, galley, color);
    if hover > 0.01 {
        let w = rect.width() * crate::anim::ease_out_cubic(hover);
        ui.painter().line_segment(
            [
                Pos2::new(rect.min.x, rect.max.y - 1.0),
                Pos2::new(rect.min.x + w, rect.max.y - 1.0),
            ],
            Stroke::new(1.0, color),
        );
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// 逐通道提亮，用于 hover 态。
pub fn lighten(c: Color32, by: u8) -> Color32 {
    Color32::from_rgb(
        c.r().saturating_add(by),
        c.g().saturating_add(by),
        c.b().saturating_add(by),
    )
}

/// 胶囊筛选按钮（分段控件风格）。
pub fn chip(ui: &mut Ui, p: &Palette, label: &str, active: bool, accent: Color32) -> Response {
    let font = FontId::proportional(12.0);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, p.text);
    let size = Vec2::new(galley.size().x + 22.0, 27.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let ctx = ui.ctx().clone();
    let hover = ctx.animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.12);
    // 选中态与悬停态分层叠加，切换筛选时底色是渐变过去的
    let on = ctx.animate_bool_with_time(resp.id.with("on"), active, 0.16);
    let base = crate::anim::lerp_color(Color32::TRANSPARENT, p.card_soft, hover);
    let bg = crate::anim::lerp_color(base, alpha(accent, if p.dark { 0.22 } else { 0.12 }), on);
    ui.painter().rect_filled(rect, CornerRadius::same(13), bg);
    if on > 0.01 {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(13),
            Stroke::new(1.0, alpha(accent, 0.55 * on)),
            StrokeKind::Inside,
        );
    }
    let color = crate::anim::lerp_color(p.muted, accent, on);
    ui.painter()
        .galley(rect.center() - galley.size() * 0.5, galley, color);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

// ---------------------------------------------------------------- 卡片与图表

pub fn stat_card(ui: &mut Ui, p: &Palette, label: &str, value: &str, hint: &str, accent: Color32) {
    card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(4.0, 15.0), Sense::hover());
            ui.painter()
                .rect_filled(rect, CornerRadius::same(2), accent);
            ui.add_space(2.0);
            ui.label(RichText::new(label).size(11.5).color(p.muted));
        });
        ui.add_space(4.0);
        ui.label(RichText::new(value).size(24.0).strong().color(p.text));
        if !hint.is_empty() {
            ui.add_space(1.0);
            ui.label(RichText::new(hint).size(11.0).color(p.faint));
        }
    });
}

pub fn progress_bar(ui: &mut Ui, p: &Palette, frac: f32, color: Color32, height: f32) {
    progress_bar_anim(ui, p, frac, color, height, false);
}

/// 进度条：轨道 + 圆角填充 + 顶部高光；`live` 时再加一层流光并持续重绘，
/// 用来表达「任务还在跑」。`frac` 为 0 且 live 时按不确定态处理（整条轨道扫光）。
pub fn progress_bar_anim(
    ui: &mut Ui,
    p: &Palette,
    frac: f32,
    color: Color32,
    height: f32,
    live: bool,
) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let radius = CornerRadius::same(((height / 2.0) as u8).max(1));
    let frac = frac.clamp(0.0, 1.0);
    ui.painter().rect_filled(rect, radius, p.card_soft);

    let w = rect.width() * frac;
    if w > 0.5 {
        let bar = Rect::from_min_size(rect.min, Vec2::new(w, height));
        ui.painter().rect_filled(bar, radius, color);
        // 上半部分提亮，实心条才有厚度感
        ui.painter().rect_filled(
            Rect::from_min_size(bar.min, Vec2::new(w, height * 0.5)),
            CornerRadius {
                nw: radius.nw,
                ne: radius.ne,
                sw: 0,
                se: 0,
            },
            alpha(Color32::WHITE, if p.dark { 0.05 } else { 0.16 }),
        );
    }

    if live {
        let phase = crate::anim::time(ui.ctx());
        let band = (rect.width() * 0.24).max(46.0);
        let track = if w > band {
            // 已知进度：流光在已完成段内循环
            Rect::from_min_size(rect.min, Vec2::new(w, height))
        } else {
            // 不确定：整条轨道扫光
            rect
        };
        let span = track.width() + band;
        let x = (phase * 260.0).rem_euclid(span.max(1.0)) - band;
        let hl = Rect::from_min_size(
            Pos2::new(track.min.x + x, track.min.y),
            Vec2::new(band, height),
        );
        let clipped = ui.painter().with_clip_rect(hl.intersect(track));
        clipped.rect_filled(hl, CornerRadius::same(1), alpha(Color32::WHITE, 0.20));
        // 进度前端的小光点，让推进方向更明确
        if w > 6.0 {
            ui.painter().circle_filled(
                Pos2::new(rect.min.x + w - height * 0.5, rect.center().y),
                height * 0.55,
                alpha(Color32::WHITE, 0.28),
            );
        }
        ui.ctx().request_repaint();
    }
}

/// 固定方框内的旋转加载圈（自带重绘请求）。
pub fn spinner_ui(ui: &mut Ui, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(size, size), Sense::hover());
    let phase = crate::anim::spin(ui.ctx(), 0.7);
    crate::anim::spinner(
        ui.painter(),
        rect.center(),
        size * 0.40,
        color,
        phase,
        (size * 0.13).max(1.6),
    );
    ui.ctx().request_repaint();
}

/// 带呼吸光晕的状态点：任务进行中用它代替普通圆点。
pub fn pulse_dot(ui: &mut Ui, color: Color32, radius: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(radius * 2.0 + 2.0), Sense::hover());
    let phase = crate::anim::pulse(ui.ctx(), 1.7);
    crate::anim::halo(ui.painter(), rect.center(), radius, color, phase);
    ui.painter().circle_filled(rect.center(), radius, color);
    ui.ctx().request_repaint();
}

/// 完成气泡（圆底 + 打勾），`progress` 0..1 控制弹出与描边。
pub fn check_bubble(ui: &mut Ui, p: &Palette, size: f32, progress: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    crate::anim::check_badge(
        ui.painter(),
        rect.center(),
        size * 0.5,
        p.success,
        p.success_soft,
        progress,
    );
}

/// 读取/扫描中的占位块：旋转圈 + 呼吸省略号。
pub fn loading_block(ui: &mut Ui, p: &Palette, title: &str, desc: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(28.0);
        spinner_ui(ui, 34.0, p.accent);
        ui.add_space(8.0);
        let phase = crate::anim::pulse(ui.ctx(), 1.4);
        let dots = ".".repeat(1 + (phase * 3.0) as usize);
        ui.label(
            RichText::new(format!("{title}{dots}"))
                .size(14.0)
                .strong()
                .color(p.text),
        );
        if !desc.is_empty() {
            ui.add_space(3.0);
            ui.label(RichText::new(desc).size(12.0).color(p.muted));
        }
        ui.add_space(28.0);
    });
}

/// 水平比例条（用于语言分布）。
pub fn distribution_row(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    value_text: &str,
    frac: f32,
    color: Color32,
) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 3.5, color);
        ui.label(RichText::new(label).size(12.0).color(p.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(value_text).size(11.5).color(p.muted));
        });
    });
    progress_bar(ui, p, frac, color, 5.0);
    ui.add_space(7.0);
}

pub fn empty_state(ui: &mut Ui, p: &Palette, glyph: &str, title: &str, desc: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(36.0);
        ui.label(RichText::new(glyph).size(34.0).color(alpha(p.accent, 0.45)));
        ui.add_space(6.0);
        ui.label(RichText::new(title).size(14.0).strong().color(p.text));
        ui.add_space(2.0);
        ui.label(RichText::new(desc).size(12.0).color(p.muted));
        ui.add_space(36.0);
    });
}

pub fn kv(ui: &mut Ui, p: &Palette, k: &str, v: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(k).size(11.5).color(p.faint));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(v).size(11.5).color(p.muted));
        });
    });
}

pub fn heading_text(p: &Palette, text: &str) -> RichText {
    RichText::new(text).size(18.0).strong().color(p.text)
}

pub fn page_intro(ui: &mut Ui, p: &Palette, title: &str, subtitle: &str) {
    ui.label(heading_text(p, title));
    ui.add_space(1.0);
    ui.label(RichText::new(subtitle).size(12.0).color(p.muted));
}

pub fn centered_hint(ui: &mut Ui, p: &Palette, text: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(60.0);
        ui.label(RichText::new(text).size(12.5).color(p.muted));
        ui.add_space(60.0);
    });
}

pub fn align_right(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
}

pub fn vline(ui: &mut Ui, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(1.0, 18.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, p.border);
}

pub fn hline(ui: &mut Ui, p: &Palette) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, p.border);
}

/// 更淡的分隔线，用于卡片内部的分区，不抢边框的层级。
pub fn hline_soft(ui: &mut Ui, p: &Palette) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, p.border_soft);
}

pub fn icon_tile(ui: &mut Ui, p: &Palette, glyph: &str, color: Color32, size: f32) -> Rect {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same((size * 0.28) as u8),
        alpha(color, if p.dark { 0.20 } else { 0.12 }),
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        FontId::proportional(size * 0.42),
        color,
    );
    rect
}

// ---------------------------------------------------------------- 品牌标志

/// 品牌标志纹理：首次使用时生成并缓存到 Context，切换页面不重建。
pub fn logo_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let id = egui::Id::unique("cd_logo_texture");
    if let Some(tex) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return tex;
    }
    let tex = ctx.load_texture(
        "cleandevs-logo",
        crate::logo::color_image(128),
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    tex
}

/// 占用 size×size 的布局位置并画出标志。
pub fn logo(ui: &mut Ui, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_logo(ui, rect);
    resp
}

/// 把标志画进指定矩形（不参与布局）。
pub fn paint_logo(ui: &Ui, rect: Rect) {
    let tex = logo_texture(ui.ctx());
    egui::Image::new(&tex).paint_at(ui, rect);
}

// ---------------------------------------------------------------- 图标（纯绘制，避免字体缺字）

#[derive(Clone, Copy)]
pub enum Icon {
    Grid,
    Box,
    Layers,
    Shield,
    Gear,
}

pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = Stroke::new(1.4, color);
    let r = rect.shrink(rect.width() * 0.16);
    match icon {
        Icon::Grid => {
            let gap = r.width() * 0.18;
            let cell = (r.width() - gap) / 2.0;
            for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                let min = Pos2::new(r.min.x + dx * (cell + gap), r.min.y + dy * (cell + gap));
                painter.rect_stroke(
                    Rect::from_min_size(min, Vec2::splat(cell)),
                    CornerRadius::same(2),
                    s,
                    StrokeKind::Inside,
                );
            }
        }
        Icon::Box => {
            let body = Rect::from_min_max(Pos2::new(r.min.x, r.min.y + r.height() * 0.28), r.max);
            painter.rect_stroke(body, CornerRadius::same(2), s, StrokeKind::Inside);
            painter.line_segment(
                [
                    Pos2::new(r.min.x - 1.0, r.min.y + r.height() * 0.24),
                    Pos2::new(r.max.x + 1.0, r.min.y + r.height() * 0.24),
                ],
                s,
            );
            painter.line_segment(
                [
                    Pos2::new(r.center().x, body.min.y + 2.0),
                    Pos2::new(r.center().x, body.max.y - 2.0),
                ],
                Stroke::new(1.0, alpha(color, 0.6)),
            );
        }
        Icon::Layers => {
            for i in 0..3 {
                let y = r.min.y + r.height() * (0.18 + i as f32 * 0.3);
                painter.line_segment(
                    [Pos2::new(r.min.x, y), Pos2::new(r.max.x, y)],
                    Stroke::new(if i == 0 { 2.0 } else { 1.3 }, color),
                );
            }
        }
        Icon::Shield => {
            painter.circle_stroke(r.center(), r.width() * 0.5, s);
            painter.line_segment(
                [
                    Pos2::new(r.center().x - r.width() * 0.2, r.center().y),
                    Pos2::new(
                        r.center().x - r.width() * 0.03,
                        r.center().y + r.height() * 0.18,
                    ),
                ],
                s,
            );
            painter.line_segment(
                [
                    Pos2::new(
                        r.center().x - r.width() * 0.03,
                        r.center().y + r.height() * 0.18,
                    ),
                    Pos2::new(
                        r.center().x + r.width() * 0.24,
                        r.center().y - r.height() * 0.2,
                    ),
                ],
                s,
            );
        }
        Icon::Gear => {
            painter.circle_stroke(r.center(), r.width() * 0.36, s);
            painter.circle_filled(r.center(), r.width() * 0.12, color);
            for i in 0..8 {
                let a = std::f32::consts::TAU * i as f32 / 8.0;
                let inner = r.width() * 0.42;
                let outer = r.width() * 0.52;
                painter.line_segment(
                    [
                        Pos2::new(
                            r.center().x + a.cos() * inner,
                            r.center().y + a.sin() * inner,
                        ),
                        Pos2::new(
                            r.center().x + a.cos() * outer,
                            r.center().y + a.sin() * outer,
                        ),
                    ],
                    Stroke::new(1.6, color),
                );
            }
        }
    }
}
