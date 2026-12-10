//! 依赖库页：左侧仓库列表，右侧包清单。

use egui::{Align, Color32, CornerRadius, Layout, RichText, Stroke, Vec2};
use egui_extras::{Column, TableBuilder};

use crate::app::App;
use crate::clean;
use crate::deps::{DepStore, StoreState};
use crate::i18n::{fmt, t};
use crate::model::{ago_text, date_text, human_size};
use crate::theme::{self, Palette};

pub fn show(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
    let p = app.pal;
    theme::page_intro(
        ui,
        &p,
        t(p.lang, "依赖库"),
        t(
            p.lang,
            "只统计全局依赖缓存：Maven / pip / Go / npm / Cargo / NuGet；项目内依赖请在扫描清理中处理",
        ),
    );
    ui.add_space(10.0);

    if app.stores.is_empty() {
        theme::empty_state(
            ui,
            &p,
            "◫",
            t(p.lang, "未发现本地依赖仓库"),
            t(
                p.lang,
                "未检测到全局依赖缓存；项目内部的依赖目录请在扫描清理页处理",
            ),
        );
        return;
    }

    if app.active_store >= app.stores.len() {
        app.active_store = 0;
    }
    if app.stores[app.active_store].state == StoreState::Unscanned {
        let idx = app.active_store;
        app.start_dep_scan(ctx, idx);
    }

    let total_h = ui.available_height();
    let list_w = 306.0;
    let detail_w = (ui.available_width() - list_w - 14.0).max(420.0);

    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(list_w, total_h),
            Layout::top_down(Align::Min),
            |ui| store_list(app, ui, &p),
        );
        ui.add_space(14.0);
        ui.allocate_ui_with_layout(
            Vec2::new(detail_w, total_h),
            Layout::top_down(Align::Min),
            |ui| detail(app, ui, &p, ctx),
        );
    });
}

fn store_list(app: &mut App, ui: &mut egui::Ui, p: &Palette) {
    ui.label(
        RichText::new(t(p.lang, "依赖仓库"))
            .size(11.0)
            .color(p.faint),
    );
    ui.add_space(4.0);
    let mut clicked = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (i, s) in app.stores.iter().enumerate() {
                if store_card(ui, p, s, app.active_store == i) {
                    clicked = Some(i);
                }
                ui.add_space(6.0);
            }
        });
    if let Some(i) = clicked {
        app.active_store = i;
        app.q_dep.clear();
    }
}

fn store_card(ui: &mut egui::Ui, p: &Palette, store: &DepStore, active: bool) -> bool {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 66.0), egui::Sense::click());
    let ctx = ui.ctx().clone();
    // 悬停/选中都是渐变的，切换仓库时卡片不会硬切
    let hover = ctx.animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.14);
    let on = ctx.animate_bool_with_time(resp.id.with("act"), active, 0.20);
    let base = crate::anim::lerp_color(p.card, p.card_soft, hover);
    let bg = crate::anim::lerp_color(base, p.accent_soft, on);
    ui.painter().rect_filled(rect, CornerRadius::same(12), bg);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(12),
        Stroke::new(
            1.0,
            crate::anim::lerp_color(p.border, theme::alpha(p.accent, 0.6), on),
        ),
        egui::StrokeKind::Inside,
    );

    let color = store.eco.color();
    let icon_rect = egui::Rect::from_min_size(rect.min + Vec2::new(12.0, 16.0), Vec2::splat(34.0));
    ui.painter().rect_filled(
        icon_rect,
        CornerRadius::same(9),
        theme::alpha(color, if p.dark { 0.22 } else { 0.12 }),
    );
    ui.painter().text(
        icon_rect.center(),
        egui::Align2::CENTER_CENTER,
        store.eco.glyph(),
        egui::FontId::proportional(12.0),
        color,
    );

    let text_x = rect.min.x + 56.0;
    ui.painter().text(
        egui::Pos2::new(text_x, rect.min.y + 18.0),
        egui::Align2::LEFT_CENTER,
        theme::ellipsis(t(p.lang, &store.label), 20),
        egui::FontId::proportional(12.5),
        crate::anim::lerp_color(p.text, p.accent, on),
    );

    let sub = t(p.lang, store.eco.label()).to_owned();
    ui.painter().text(
        egui::Pos2::new(text_x, rect.min.y + 36.0),
        egui::Align2::LEFT_CENTER,
        sub,
        egui::FontId::proportional(10.0),
        p.faint,
    );

    let right_text = match &store.state {
        StoreState::Unscanned => t(p.lang, "未扫描").to_owned(),
        StoreState::Scanning => t(p.lang, "扫描中…").to_owned(),
        StoreState::Failed(_) => t(p.lang, "读取失败").to_owned(),
        StoreState::Ready => store.summary(p.lang),
    };
    ui.painter().text(
        egui::Pos2::new(rect.max.x - 12.0, rect.min.y + 36.0),
        egui::Align2::RIGHT_CENTER,
        right_text,
        egui::FontId::proportional(10.0),
        match store.state {
            StoreState::Failed(_) => p.danger,
            StoreState::Ready => p.muted,
            _ => p.faint,
        },
    );

    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn detail(app: &mut App, ui: &mut egui::Ui, p: &Palette, ctx: &egui::Context) {
    let idx = app.active_store;
    let (eco, color, label, path) = {
        let store = &app.stores[idx];
        (
            store.eco,
            store.eco.color(),
            store.label.clone(),
            store.path.clone(),
        )
    };
    let scope_text = t(p.lang, "全局依赖仓库").to_owned();

    theme::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::hover());
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(10),
                theme::alpha(color, if p.dark { 0.22 } else { 0.12 }),
            );
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                eco.glyph(),
                egui::FontId::proportional(14.0),
                color,
            );
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(t(p.lang, &label))
                        .size(14.0)
                        .strong()
                        .color(p.text),
                );
                ui.label(
                    RichText::new(theme::ellipsis(&path.display().to_string(), 44))
                        .font(egui::FontId::monospace(10.5))
                        .color(p.faint),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::ghost_button(ui, p, t(p.lang, "清理仓库")).clicked() {
                    app.request_clear_store(idx);
                }
                if theme::ghost_button(ui, p, t(p.lang, "重新扫描")).clicked() {
                    app.start_dep_scan(ctx, idx);
                }
                if theme::ghost_button(ui, p, t(p.lang, "打开目录")).clicked() {
                    clean::reveal(&path);
                }
            });
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(t(p.lang, eco.ecosystem_hint()))
                    .size(10.5)
                    .color(p.faint),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(scope_text).size(10.5).color(p.faint));
            });
        });
    });

    ui.add_space(8.0);

    // 统计 + 搜索
    let (pkg_text, store_size, latest, pkg_count) = {
        let store = &app.stores[idx];
        (
            if store.packages.is_empty() {
                "—".to_owned()
            } else {
                store.packages.len().to_string()
            },
            store.size,
            store.packages.iter().filter_map(|p| p.modified).max(),
            store.packages.len(),
        )
    };

    theme::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            stat(ui, p, t(p.lang, "包数量"), &pkg_text, color);
            ui.add_space(12.0);
            stat(ui, p, t(p.lang, "占用空间"), &human_size(store_size), color);
            ui.add_space(12.0);
            stat(
                ui,
                p,
                t(p.lang, "最近使用"),
                &ago_text(p.lang, latest),
                color,
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut search = app.q_dep.clone();
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut search)
                        .hint_text(t(p.lang, "搜索包名"))
                        .desired_width(180.0),
                );
                if resp.changed() {
                    app.q_dep = search;
                }
                ui.add_space(6.0);
                for (text, by_size) in [(t(p.lang, "体积"), true), (t(p.lang, "名称"), false)] {
                    if theme::chip(ui, p, text, app.dep_sort_size == by_size, p.accent).clicked() {
                        app.dep_sort_size = by_size;
                    }
                }
            });
        });
    });

    ui.add_space(8.0);

    let state = app.stores[idx].state.clone();
    match state {
        StoreState::Failed(err) => {
            theme::card(p).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new(t(p.lang, "读取失败"))
                        .size(13.0)
                        .strong()
                        .color(p.danger),
                );
                ui.label(RichText::new(err).size(11.5).color(p.muted));
                ui.add_space(8.0);
                if theme::primary_button(ui, p, t(p.lang, "重试")).clicked() {
                    app.start_dep_scan(ctx, idx);
                }
            });
        }
        StoreState::Scanning | StoreState::Unscanned => {
            theme::card(p).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                // 旋转圈 + 呼吸省略号，表示正在读取
                theme::loading_block(
                    ui,
                    p,
                    t(p.lang, "正在读取依赖库"),
                    t(p.lang, "仓库较大时需要几秒钟，完成后会列出每个包及其体积"),
                );
            });
        }
        StoreState::Ready => {
            if pkg_count == 0 {
                theme::card(p).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    theme::empty_state(
                        ui,
                        p,
                        "○",
                        t(p.lang, "这里是空的"),
                        t(
                            p.lang,
                            "仓库可能已被清空，或该目录采用哈希结构存储（无包级信息）",
                        ),
                    );
                });
                return;
            }
            package_table(app, ui, p, idx);
        }
    }
}

fn stat(ui: &mut egui::Ui, p: &Palette, label: &str, value: &str, color: Color32) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).size(10.0).color(p.faint));
        ui.label(RichText::new(value).size(15.0).strong().color(color));
    });
}

fn package_table(app: &mut App, ui: &mut egui::Ui, p: &Palette, store_idx: usize) {
    let p = *p;
    let items = app.dep_indices();
    let total = app.stores[store_idx].packages.len();

    theme::card(&p)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            // 条纹与悬停都压到很淡：行内容才是视觉主体
            ui.scope(|ui| {
                let v = ui.visuals_mut();
                v.faint_bg_color = theme::alpha(p.text, if p.dark { 0.034 } else { 0.026 });
                v.widgets.hovered.bg_fill = theme::alpha(p.accent, 0.07);
                v.selection.bg_fill = theme::alpha(p.accent, 0.12);
                TableBuilder::new(ui)
                    .striped(true)
                    .sense(egui::Sense::click())
                    .cell_layout(Layout::left_to_right(Align::Center))
                    .column(Column::remainder().at_least(180.0).clip(true))
                    .column(Column::initial(110.0).clip(true))
                    .column(Column::initial(88.0))
                    .column(Column::initial(108.0))
                    .column(Column::exact(96.0))
                    .header(30.0, |mut row| {
                        for (title, right) in [
                            (t(p.lang, "包名"), false),
                            (t(p.lang, "版本"), false),
                            (t(p.lang, "体积"), true),
                            (t(p.lang, "最近使用"), false),
                            ("", false),
                        ] {
                            row.col(|ui| {
                                if right {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(RichText::new(title).size(10.5).color(p.faint));
                                    });
                                } else {
                                    ui.label(RichText::new(title).size(10.5).color(p.faint));
                                }
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(38.0, items.len(), |mut row| {
                            let pi = items[row.index()];
                            row.col(|ui| {
                                let pkg = &app.stores[store_idx].packages[pi];
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&pkg.name).size(11.5).color(p.text),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(pkg.path.display().to_string());
                            });
                            row.col(|ui| {
                                let pkg = &app.stores[store_idx].packages[pi];
                                let v = if pkg.version.is_empty() {
                                    "—"
                                } else {
                                    pkg.version.as_str()
                                };
                                ui.label(
                                    RichText::new(theme::ellipsis(v, 18))
                                        .font(egui::FontId::monospace(10.5))
                                        .color(p.muted),
                                );
                            });
                            row.col(|ui| {
                                let pkg = &app.stores[store_idx].packages[pi];
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new(human_size(pkg.size)).size(11.5).color(
                                        if pkg.size > 300 * 1024 * 1024 {
                                            p.danger
                                        } else {
                                            p.text
                                        },
                                    ));
                                });
                            });
                            row.col(|ui| {
                                let pkg = &app.stores[store_idx].packages[pi];
                                ui.label(
                                    RichText::new(date_text(pkg.modified))
                                        .size(10.5)
                                        .color(p.muted),
                                )
                                .on_hover_text(ago_text(p.lang, pkg.modified));
                            });
                            row.col(|ui| {
                                let path = app.stores[store_idx].packages[pi].path.clone();
                                if theme::link_button(ui, &p, t(p.lang, "打开")).clicked() {
                                    clean::reveal(&path);
                                }
                                if theme::link_button_colored(ui, &p, t(p.lang, "删除"), p.danger)
                                    .clicked()
                                {
                                    app.request_delete_package(store_idx, pi);
                                }
                            });
                        });
                    });
            });
        });

    ui.add_space(6.0);
    ui.label(
        RichText::new(fmt(
            p.lang,
            "显示 {0} / {1} 个包 · 删除单个包只影响本地缓存，重新构建会自动下载",
            &[&items.len(), &total],
        ))
        .size(10.5)
        .color(p.faint),
    );
}
