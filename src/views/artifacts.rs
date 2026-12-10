//! 扫描清理页：扫描结果列表 + 勾选 + 清理。
//!
//! 列表是自绘的虚拟化视图：只渲染可视区内的行，行背景 / 左侧标记 / 入场淡入
//! 都走补间，滚动时不做任何全量遍历（筛选与排序结果由 `App::view` 缓存）。

use egui::{
    Align, Color32, CornerRadius, FontId, Label, Layout, Pos2, Rect, RichText, Sense, UiBuilder,
    Vec2,
};

use crate::app::{App, ArtifactView};
use crate::clean;
use crate::config::DeleteMode;
use crate::i18n::{fmt, t};
use crate::model::{ago_text, date_text, human_count, human_size, ArtifactKind, Lang};
use crate::theme::{self, Palette};

/// 行距（行高 + 行间空隙）
const ROW_H: f32 = 46.0;
/// 行与行之间的空隙，让列表有呼吸感
const ROW_GAP: f32 = 4.0;
/// 行内容左右内边距
const PAD_X: f32 = 10.0;
/// 表头高度
const HEAD_H: f32 = 30.0;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal;
    page_head(app, ui, &p);

    if app.artifacts.is_empty() {
        if app.is_scanning() {
            theme::card(&p).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                theme::loading_block(
                    ui,
                    &p,
                    t(p.lang, "正在扫描"),
                    t(p.lang, "扫描完成后这里会列出所有可清理的产物目录"),
                );
            });
        } else if app.cfg.roots.is_empty() {
            root_onboarding(app, ui, &p);
        } else {
            scan_onboarding(app, ui, &p);
        }
        return;
    }

    let view = app.view();
    toolbar(app, ui, &p, &view);
    ui.add_space(10.0);
    list(app, ui, &p, &view);
}

fn page_head(app: &mut App, ui: &mut egui::Ui, p: &Palette) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            theme::page_intro(
                ui,
                p,
                t(p.lang, "扫描清理"),
                t(
                    p.lang,
                    "手动添加目录后扫描，勾选要清理的编译中间产物与打包输出",
                ),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if app.is_scanning() {
                theme::spinner_ui(ui, 14.0, p.accent);
                ui.label(
                    RichText::new(t(p.lang, "正在扫描…"))
                        .size(11.0)
                        .color(p.accent),
                );
                return;
            }
            let latest = app.latest_activity();
            ui.label(
                RichText::new(fmt(
                    p.lang,
                    "最近产物更新 {0}",
                    &[&ago_text(p.lang, latest)],
                ))
                .size(11.5)
                .color(p.faint),
            );
        });
    });
    ui.add_space(10.0);
}

// ---------------------------------------------------------------- 工具条

fn toolbar(app: &mut App, ui: &mut egui::Ui, p: &Palette, view: &ArtifactView) {
    theme::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());

        // 第一行：搜索 + 语言 + 体积 + 排序。用 wrapped 布局，窄窗口下自动换行而不是溢出
        ui.horizontal_wrapped(|ui| {
            let search_w = 200.0_f32.min(ui.available_width() * 0.5).max(140.0);
            let mut search = app.q_artifact.clone();
            let resp = ui.add(
                egui::TextEdit::singleline(&mut search)
                    .hint_text(t(p.lang, "搜索目录名 / 项目 / 路径"))
                    .desired_width(search_w)
                    .margin(Vec2::new(8.0, 5.0)),
            );
            if resp.changed() {
                app.q_artifact = search;
            }
            ui.add_space(4.0);
            theme::vline(ui, p);
            ui.add_space(4.0);

            let mut lang = app.lang_filter;
            let text = match lang {
                Some(l) => t(p.lang, l.label()).to_owned(),
                None => t(p.lang, "全部语言").to_owned(),
            };
            egui::ComboBox::from_id_salt("lang_filter")
                .selected_text(RichText::new(text).size(11.5))
                .width(108.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut lang, None, t(p.lang, "全部语言"));
                    for l in Lang::ALL {
                        let count = view.lang_count(l);
                        if count > 0 {
                            ui.selectable_value(
                                &mut lang,
                                Some(l),
                                format!("{} ({})", t(p.lang, l.label()), count),
                            );
                        }
                    }
                });
            app.lang_filter = lang;

            ui.add_space(2.0);
            // 体积筛选做成下拉，避免一排胶囊把窄窗口挤到换行
            let mut min_size = app.min_size;
            let size_text = if min_size == 0 {
                t(p.lang, "全部大小").to_owned()
            } else {
                format!("> {}", human_size(min_size))
            };
            egui::ComboBox::from_id_salt("size_filter")
                .selected_text(RichText::new(size_text).size(11.5))
                .width(104.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut min_size, 0u64, t(p.lang, "全部大小"));
                    for (label, value) in [
                        ("> 10 MB", 10 * 1024 * 1024u64),
                        ("> 100 MB", 100 * 1024 * 1024),
                        ("> 1 GB", 1024 * 1024 * 1024),
                    ] {
                        ui.selectable_value(&mut min_size, value, label);
                    }
                });
            app.min_size = min_size;

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // 右对齐时先加的在最右边，倒序添加才是「排序 · 按体积 · 按时间」
                for (label, recent) in [(t(p.lang, "按时间"), true), (t(p.lang, "按体积"), false)]
                {
                    if theme::chip(ui, p, label, app.sort_recent == recent, p.accent).clicked() {
                        app.sort_recent = recent;
                    }
                }
                ui.add_space(6.0);
                ui.label(RichText::new(t(p.lang, "排序")).size(11.0).color(p.faint));
                ui.add_space(4.0);
                theme::vline(ui, p);
                ui.add_space(4.0);
            });
        });

        ui.add_space(8.0);
        theme::hline_soft(ui, p);
        ui.add_space(8.0);

        // 第二行：已选摘要 + 批量操作
        ui.horizontal(|ui| {
            let (count, size) = app.selected();
            let tint = if count > 0 { p.accent } else { p.muted };
            ui.label(
                RichText::new(fmt(p.lang, "已选 {0} 项", &[&count]))
                    .size(13.0)
                    .strong()
                    .color(tint),
            );
            ui.label(RichText::new("·").size(12.0).color(p.faint));
            ui.label(
                RichText::new(human_size(size))
                    .size(13.0)
                    .strong()
                    .color(tint),
            );
            ui.add_space(6.0);
            let summary = if view.protected > 0 {
                fmt(
                    p.lang,
                    "共 {0} 个产物 · {1} 个受白名单保护",
                    &[&view.len(), &view.protected],
                )
            } else {
                fmt(p.lang, "共 {0} 个产物", &[&view.len()])
            };
            ui.label(RichText::new(summary).size(10.5).color(p.faint));

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::danger_button(ui, p, t(p.lang, "清理已选"), count > 0).clicked() {
                    app.request_clean();
                }
                ui.add_space(2.0);
                for (mode, label, tint) in [
                    (DeleteMode::Permanent, t(p.lang, "永久删除"), p.danger),
                    (DeleteMode::Trash, t(p.lang, "回收站"), p.accent),
                ] {
                    let active = app.cfg.delete_mode == mode;
                    if theme::chip(ui, p, label, active, tint)
                        .on_hover_text(t(p.lang, "删除方式：仅对后续清理生效"))
                        .clicked()
                        && !active
                    {
                        app.cfg.delete_mode = mode;
                        app.cfg.save();
                    }
                }
                ui.add_space(2.0);
                theme::vline(ui, p);
                if theme::ghost_button(ui, p, t(p.lang, "清空")).clicked() {
                    app.select_all(false);
                }
                if theme::ghost_button(ui, p, t(p.lang, "反选")).clicked() {
                    app.invert_selection();
                }
                if theme::ghost_button(ui, p, t(p.lang, "全选")).clicked() {
                    app.select_all(true);
                }
            });
        });

        ui.add_space(8.0);
        let total = view.total_size;
        let (count, size) = app.selected();
        let target = if total > 0 {
            size as f32 / total as f32
        } else {
            0.0
        };
        let ctx = ui.ctx().clone();
        let shown = app.counter("artifacts_sel_frac", target, &ctx);
        let cleaning = app.is_cleaning();
        theme::progress_bar_anim(ui, p, shown, p.accent, 4.0, cleaning);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let label = if cleaning {
                t(p.lang, "正在清理…").to_owned()
            } else {
                fmt(
                    p.lang,
                    "已选 {0} / {1}",
                    &[&human_size(size), &human_size(total)],
                )
            };
            ui.label(RichText::new(label).size(10.0).color(p.faint));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{:.0}%", shown * 100.0))
                        .size(10.0)
                        .color(if count > 0 { p.accent } else { p.faint }),
                );
            });
        });
    });
}

// ---------------------------------------------------------------- 列表

fn list(app: &mut App, ui: &mut egui::Ui, p: &Palette, view: &ArtifactView) {
    let cols = Cols::new(ui.available_width() - 24.0);
    theme::card(p)
        .inner_margin(egui::Margin {
            left: 12,
            right: 12,
            top: 10,
            bottom: 8,
        })
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            tabs(app, ui, p, view);
            ui.add_space(6.0);
            theme::hline_soft(ui, p);
            header(app, ui, p, &cols);

            let footer_h = 26.0;
            let rows_h = (ui.available_height() - footer_h).max(140.0);
            rows(app, ui, p, view, &cols, rows_h);
            footer(app, ui, p, view);
        });
}

/// 类型筛选：像 tab 一样贴着列表，比塞进工具条更接近「列表的一部分」。
fn tabs(app: &mut App, ui: &mut egui::Ui, p: &Palette, view: &ArtifactView) {
    ui.horizontal(|ui| {
        let all = fmt(p.lang, "全部 {0}", &[&view.len()]);
        if theme::chip(ui, p, &all, app.kind_filter.is_none(), p.accent).clicked() {
            app.kind_filter = None;
        }
        for kind in ArtifactKind::ALL {
            let count = view.kind_count(kind);
            if count == 0 && app.kind_filter != Some(kind) {
                continue;
            }
            let active = app.kind_filter == Some(kind);
            let label = format!("{} {}", t(p.lang, kind.short()), count);
            if theme::chip(ui, p, &label, active, kind.color()).clicked() {
                app.kind_filter = if active { None } else { Some(kind) };
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if theme::chip(ui, p, t(p.lang, "只看已选"), app.only_checked, p.accent).clicked() {
                app.only_checked = !app.only_checked;
            }
        });
    });
}

fn header(app: &mut App, ui: &mut egui::Ui, p: &Palette, cols: &Cols) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), HEAD_H), Sense::hover());
    let cells = cells(rect, cols);
    let painter = ui.painter().clone();

    let selectable = app.artifacts.iter().filter(|a| !a.protected).count();
    let all_checked = selectable > 0
        && app
            .artifacts
            .iter()
            .filter(|a| !a.protected)
            .all(|a| a.checked);
    let cb = ui
        .scope_builder(
            UiBuilder::new()
                .max_rect(cells.cb)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| theme::check_box(ui, p, all_checked, true),
        )
        .inner;
    if cb.clicked() {
        app.select_all(!all_checked);
    }
    let _ = cb.on_hover_text(t(p.lang, "全选 / 取消全选"));

    let sort_by_size = !app.sort_recent;
    head_label(
        &painter,
        cells.name,
        t(p.lang, "产物目录"),
        p.faint,
        false,
        None,
    );
    if let Some(r) = cells.project {
        head_label(&painter, r, t(p.lang, "所属项目"), p.faint, false, None);
    }
    if let Some(r) = cells.path {
        head_label(&painter, r, t(p.lang, "路径"), p.faint, false, None);
    }
    head_label(
        &painter,
        cells.size,
        t(p.lang, "体积"),
        if sort_by_size { p.accent } else { p.faint },
        true,
        sort_by_size.then_some(true),
    );
    if let Some(r) = cells.files {
        head_label(&painter, r, t(p.lang, "文件"), p.faint, true, None);
    }
    head_label(
        &painter,
        cells.date,
        t(p.lang, "最后修改"),
        if app.sort_recent { p.accent } else { p.faint },
        false,
        app.sort_recent.then_some(true),
    );

    // 体积 / 时间列头可点，和工具条里的排序胶囊等价
    if ui
        .interact(cells.size, ui.scope_id().with("sort_size"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(t(p.lang, "按体积排序"))
        .clicked()
    {
        app.sort_recent = false;
    }
    if ui
        .interact(cells.date, ui.scope_id().with("sort_date"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(t(p.lang, "按时间排序"))
        .clicked()
    {
        app.sort_recent = true;
    }
}

fn head_label(
    painter: &egui::Painter,
    cell: Rect,
    text: &str,
    color: Color32,
    right: bool,
    arrow: Option<bool>,
) {
    let font = FontId::proportional(10.5);
    let galley = painter.layout_no_wrap(text.to_owned(), font, color);
    let y = cell.center().y;
    if right {
        let x = cell.right() - galley.size().x;
        painter.galley(
            Pos2::new(x, y - galley.size().y * 0.5),
            galley.clone(),
            color,
        );
        if let Some(desc) = arrow {
            theme::sort_arrow(painter, Pos2::new(x - 9.0, y), desc, color);
        }
    } else {
        painter.galley(
            Pos2::new(cell.left(), y - galley.size().y * 0.5),
            galley.clone(),
            color,
        );
        if let Some(desc) = arrow {
            theme::sort_arrow(
                painter,
                Pos2::new(cell.left() + galley.size().x + 9.0, y),
                desc,
                color,
            );
        }
    }
}

fn rows(
    app: &mut App,
    ui: &mut egui::Ui,
    p: &Palette,
    view: &ArtifactView,
    cols: &Cols,
    max_h: f32,
) {
    ui.spacing_mut().item_spacing.y = ROW_GAP;
    egui::ScrollArea::vertical()
        .id_salt("artifact_rows")
        .auto_shrink([false, false])
        .max_height(max_h)
        .show_rows(ui, ROW_H - ROW_GAP, view.len(), |ui, range| {
            let first = range.start;
            for i in range {
                row(app, ui, p, view, cols, i, first);
            }
        });
}

fn row(
    app: &mut App,
    ui: &mut egui::Ui,
    p: &Palette,
    view: &ArtifactView,
    cols: &Cols,
    i: usize,
    first: usize,
) {
    // 筛选变化后做一个很短的错峰淡入，列表不会「啪」地换一屏
    let appear = app.list_appear(i.saturating_sub(first));
    if appear < 0.999 {
        ui.ctx().request_repaint();
    }
    ui.scope(|ui| {
        if appear < 0.999 {
            ui.set_opacity(0.2 + 0.8 * appear);
        }
        row_body(app, ui, p, view, cols, i);
    });
}

fn row_body(
    app: &mut App,
    ui: &mut egui::Ui,
    p: &Palette,
    view: &ArtifactView,
    cols: &Cols,
    i: usize,
) {
    let idx = view.indices[i];
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), ROW_H - ROW_GAP),
        Sense::click(),
    );
    let ctx = ui.ctx().clone();
    let checked = app.artifacts[idx].checked;
    let protected = app.artifacts[idx].protected;

    // 悬停 / 选中都是渐变过渡：鼠标划过列表是「亮起来」而不是「闪一下」
    let hover = ctx.animate_bool_with_time(
        resp.id.with("hover"),
        ui.rect_contains_pointer(rect) && !protected,
        0.10,
    );
    let sel = ctx.animate_bool_with_time(resp.id.with("sel"), checked, 0.16);
    let bg = theme::alpha(p.accent, 0.05 * hover + 0.10 * sel);
    if bg.a() > 0 {
        ui.painter().rect_filled(rect, CornerRadius::same(9), bg);
    }
    if sel > 0.01 {
        let h = 16.0 * crate::anim::ease_out_cubic(sel);
        ui.painter().rect_filled(
            Rect::from_min_size(
                Pos2::new(rect.left() + 2.0, rect.center().y - h * 0.5),
                Vec2::new(2.5, h),
            ),
            CornerRadius::same(2),
            theme::alpha(p.accent, 0.8 * sel),
        );
    }

    let cells = cells(rect, cols);
    let mut open = false;
    let mut clear = false;
    let cb_clicked;

    {
        let a = &app.artifacts[idx];

        cb_clicked = ui
            .scope_builder(
                UiBuilder::new()
                    .max_rect(cells.cb)
                    .layout(Layout::left_to_right(Align::Center)),
                |ui| theme::check_box(ui, p, checked, !protected).clicked(),
            )
            .inner;

        // 目录名 + 类别，双行排布，比单行塞下更多信息
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(cells.name)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                ui.painter()
                    .circle_filled(dot.center(), 3.0, theme::alpha(a.kind.color(), 0.9));
                ui.add_space(1.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let color = if a.protected { p.muted } else { p.text };
                    ui.add(Label::new(RichText::new(&a.name).size(12.5).color(color)).truncate())
                        .on_hover_text(a.path.display().to_string());
                    ui.add(
                        Label::new(RichText::new(t(p.lang, a.label)).size(10.0).color(p.faint))
                            .truncate(),
                    );
                });
            },
        );

        if let Some(r) = cells.project {
            ui.scope_builder(
                UiBuilder::new()
                    .max_rect(r)
                    .layout(Layout::left_to_right(Align::Center)),
                |ui| {
                    ui.add(
                        Label::new(RichText::new(&a.project).size(11.5).color(p.muted)).truncate(),
                    )
                    .on_hover_text(a.project_path.display().to_string());
                },
            );
        }

        if let Some(r) = cells.path {
            let shown = crate::scan::display_path(&a.path);
            ui.scope_builder(
                UiBuilder::new()
                    .max_rect(r)
                    .layout(Layout::left_to_right(Align::Center)),
                |ui| {
                    ui.add(
                        Label::new(
                            RichText::new(&shown)
                                .font(FontId::monospace(10.5))
                                .color(p.faint),
                        )
                        .truncate(),
                    )
                    .on_hover_text(a.path.display().to_string());
                },
            );
        }

        // 体积：右对齐 + 一条按「当前结果最大体积」归一的比例条
        let text = if a.sized {
            human_size(a.size)
        } else {
            t(p.lang, "计算中…").to_owned()
        };
        let color = if a.size > 500 * 1024 * 1024 {
            p.danger
        } else {
            p.text
        };
        let galley = ui
            .painter()
            .layout_no_wrap(text, FontId::proportional(12.5), color);
        let pos = Pos2::new(
            cells.size.right() - galley.size().x,
            cells.size.center().y - galley.size().y * 0.5 - 2.0,
        );
        ui.painter().galley(pos, galley, color);
        if view.max_size > 0 {
            let frac = (a.size as f32 / view.max_size as f32).clamp(0.0, 1.0);
            let w = (cells.size.width() - 6.0) * frac;
            if w > 1.0 {
                ui.painter().rect_filled(
                    Rect::from_min_size(
                        Pos2::new(cells.size.right() - w, cells.size.bottom() - 9.0),
                        Vec2::new(w, 3.0),
                    ),
                    CornerRadius::same(2),
                    // 中性色，读起来是「量级条」而不是数字下划线
                    theme::alpha(p.muted, 0.42),
                );
            }
        }

        if let Some(r) = cells.files {
            let count = human_count(p.lang, a.files);
            let g = ui
                .painter()
                .layout_no_wrap(count, FontId::proportional(11.0), p.muted);
            let pos = Pos2::new(r.right() - g.size().x, r.center().y - g.size().y * 0.5);
            ui.painter().galley(pos, g, p.muted);
        }

        ui.scope_builder(
            UiBuilder::new()
                .max_rect(cells.date)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.add(
                    Label::new(
                        RichText::new(date_text(a.modified))
                            .size(11.0)
                            .color(p.muted),
                    )
                    .truncate(),
                )
                .on_hover_text(ago_text(p.lang, a.modified));
            },
        );

        ui.scope_builder(
            UiBuilder::new()
                .max_rect(cells.act)
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                if a.protected {
                    theme::badge(ui, p, t(p.lang, "白名单"), p.warn);
                } else {
                    if theme::link_button_colored(ui, p, t(p.lang, "清理"), p.danger)
                        .on_hover_text(t(p.lang, "只清理这一条"))
                        .clicked()
                    {
                        clear = true;
                    }
                    ui.add_space(2.0);
                    theme::dot(ui, theme::alpha(p.faint, 0.5), 1.5);
                    ui.add_space(2.0);
                    if theme::link_button(ui, p, t(p.lang, "打开")).clicked() {
                        open = true;
                    }
                }
            },
        );
    }

    // 行内点击即勾选：不用特意去点那个小方框
    if !protected && !open && !clear && (resp.clicked() || cb_clicked) {
        app.artifacts[idx].checked = !checked;
        // 只有「只看已选」的筛选结果依赖勾选状态，其余情况不必让列表缓存失效
        if app.only_checked {
            app.bump_artifacts();
        }
    }
    if open {
        clean::reveal(&app.artifacts[idx].path);
    }
    if clear {
        app.request_clean_one(idx);
    }
}

fn footer(app: &mut App, ui: &mut egui::Ui, p: &Palette, view: &ArtifactView) {
    ui.horizontal(|ui| {
        let cleaning = app.is_cleaning();
        theme::dot(ui, if cleaning { p.warn } else { p.accent }, 2.5);
        ui.label(
            RichText::new(fmt(
                p.lang,
                "显示 {0} / {1} 条 · 点击行即可勾选，回收站模式可恢复",
                &[&view.len(), &app.artifacts.len()],
            ))
            .size(10.5)
            .color(p.faint),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (count, size) = app.selected();
            ui.label(
                RichText::new(fmt(p.lang, "{0} 项 · {1}", &[&count, &human_size(size)]))
                    .size(11.0)
                    .color(if count > 0 { p.accent } else { p.faint }),
            );
        });
    });
}

// ---------------------------------------------------------------- 列宽

/// 列宽随窗口宽度伸缩：窄窗口先隐藏「路径」「文件」，保证主列永远够宽。
#[derive(Clone, Copy)]
struct Cols {
    cb: f32,
    name: f32,
    project: Option<f32>,
    path: Option<f32>,
    size: f32,
    files: Option<f32>,
    date: f32,
    act: f32,
    gap: f32,
}

impl Cols {
    fn new(width: f32) -> Self {
        let gap = 12.0;
        let cb = 24.0;
        let size = 76.0;
        let date = 88.0;
        let act = 92.0;
        let project = (width >= 620.0).then_some(104.0);
        let files = (width >= 700.0).then_some(52.0);
        let show_path = width >= 820.0;

        let mut count = 5; // 勾选 / 目录 / 体积 / 时间 / 操作
        count += usize::from(project.is_some());
        count += usize::from(files.is_some());
        count += usize::from(show_path);

        let gaps = gap * (count.saturating_sub(1)) as f32;
        let fixed = cb + size + date + act + project.unwrap_or(0.0) + files.unwrap_or(0.0);
        let flex = (width - fixed - gaps - PAD_X * 2.0).max(120.0);
        let (name, path) = if show_path {
            let name = (flex * 0.44).clamp(140.0, 300.0).min(flex - 120.0).max(0.0);
            (name, Some(flex - name))
        } else {
            (flex, None)
        };

        Self {
            cb,
            name,
            project,
            path,
            size,
            files,
            date,
            act,
            gap,
        }
    }
}

/// 一行 / 表头里各列的矩形，表和表头共用同一套计算，列一定对齐。
struct Cells {
    cb: Rect,
    name: Rect,
    project: Option<Rect>,
    path: Option<Rect>,
    size: Rect,
    files: Option<Rect>,
    date: Rect,
    act: Rect,
}

fn cells(rect: Rect, c: &Cols) -> Cells {
    let top = rect.top();
    let h = rect.height();
    let mut x = rect.left() + PAD_X;

    // 依次向右取一列，顺手把游标推进到下一列
    macro_rules! take {
        ($w:expr) => {{
            let r = Rect::from_min_size(Pos2::new(x, top), Vec2::new($w, h));
            x += $w + c.gap;
            r
        }};
    }

    let cb = take!(c.cb);
    let name = take!(c.name);
    let project = c.project.map(|w| take!(w));
    let path = c.path.map(|w| take!(w));
    let size = take!(c.size);
    let files = c.files.map(|w| take!(w));
    let date = take!(c.date);
    let act = Rect::from_min_max(
        Pos2::new(x, top),
        Pos2::new((rect.right() - PAD_X).max(x), rect.bottom()),
    );
    Cells {
        cb,
        name,
        project,
        path,
        size,
        files,
        date,
        act,
    }
}

// ---------------------------------------------------------------- 引导

/// 尚未配置扫描目录时的引导。
fn root_onboarding(app: &mut App, ui: &mut egui::Ui, p: &Palette) {
    theme::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.add_space(30.0);
            ui.label(
                RichText::new("□")
                    .size(30.0)
                    .color(theme::alpha(p.accent, 0.45)),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(t(p.lang, "还没有添加扫描目录"))
                    .size(14.0)
                    .strong()
                    .color(p.text),
            );
            ui.add_space(3.0);
            ui.label(
                RichText::new(t(
                    p.lang,
                    "选择一个代码目录（例如 ~/CodeSpaces），扫描其中的 node_modules、target、.venv 等产物",
                ))
                .size(11.5)
                .color(p.muted),
            );
            ui.add_space(16.0);
            if theme::primary_button(ui, p, t(p.lang, "选择目录并扫描")).clicked() {
                app.add_root_dialog(&ui.ctx().clone());
            }
            ui.add_space(30.0);
        });
    });
}

/// 已有目录但还没扫描过时的引导。
fn scan_onboarding(app: &mut App, ui: &mut egui::Ui, p: &Palette) {
    theme::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.add_space(30.0);
            ui.label(
                RichText::new("◎")
                    .size(30.0)
                    .color(theme::alpha(p.accent, 0.45)),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(fmt(
                    p.lang,
                    "已配置 {0} 个扫描目录",
                    &[&app.cfg.roots.len()],
                ))
                .size(14.0)
                .strong()
                .color(p.text),
            );
            ui.add_space(3.0);
            ui.label(
                RichText::new(t(
                    p.lang,
                    "还没有扫描过，点下面的按钮开始；扫描过程随时可以取消",
                ))
                .size(11.5)
                .color(p.muted),
            );
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                let total_w = ui.available_width();
                let btn_w = 150.0;
                ui.add_space(((total_w - btn_w * 2.0 - 8.0) / 2.0).max(0.0));
                if theme::primary_button(ui, p, t(p.lang, "开始扫描")).clicked() {
                    app.start_scan(&ui.ctx().clone());
                }
                if theme::ghost_button(ui, p, t(p.lang, "添加目录")).clicked() {
                    app.add_root_dialog(&ui.ctx().clone());
                }
            });
            ui.add_space(30.0);
        });
    });
}
