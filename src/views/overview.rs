//! 概览页：总览数据、语言分布、清理机会、项目排行。

use egui::{Align, Color32, Layout, RichText};
use egui_extras::{Column, TableBuilder};

use crate::app::{App, Page};
use crate::clean;
use crate::i18n::{fmt, t};
use crate::model::{ago_text, date_text, human_count, human_size, Lang};
use crate::theme::{self, Palette};

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    theme::page_intro(
                        ui,
                        &p,
                        t(p.lang, "概览"),
                        t(p.lang, "本机开发目录的产物画像与清理机会"),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let latest = app.latest_activity();
                    ui.label(
                        RichText::new(fmt(p.lang, "最近活动 {0}", &[&ago_text(p.lang, latest)]))
                            .size(11.5)
                            .color(p.faint),
                    );
                });
            });
            ui.add_space(14.0);

            // 首次使用：不自动扫描，先引导添加目录
            if !app.is_scanning()
                && app.artifacts.is_empty()
                && app.projects.is_empty()
                && app.cfg.roots.is_empty()
            {
                welcome(app, ui, &p);
                return;
            }

            if app.is_scanning() {
                scan_banner(app, ui, &p);
                ui.add_space(12.0);
            } else if app.artifacts.is_empty() {
                start_hint(app, ui, &p);
                ui.add_space(12.0);
            }

            stats_row(app, ui, &p);
            ui.add_space(12.0);

            ui.columns(2, |cols| {
                lang_panel(app, &mut cols[0], &p);
                opportunities_panel(app, &mut cols[1], &p);
            });
            ui.add_space(12.0);
            project_panel(app, ui, &p);
            ui.add_space(10.0);
        });
}

fn scan_banner(app: &mut App, ui: &mut egui::Ui, p: &Palette) {
    let prog = app.progress();
    theme::card(p).show(ui, |ui| {
        ui.horizontal(|ui| {
            theme::spinner_ui(ui, 14.0, p.accent);
            ui.add_space(2.0);
            ui.label(
                RichText::new(t(p.lang, "正在扫描"))
                    .size(13.0)
                    .strong()
                    .color(p.text),
            );
            if let Some(pr) = &prog {
                ui.label(
                    RichText::new(t(p.lang, &pr.phase()))
                        .size(11.5)
                        .color(p.accent),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::ghost_button(ui, p, t(p.lang, "取消扫描")).clicked() {
                    app.cancel_scan();
                }
            });
        });
        ui.add_space(8.0);
        if let Some(pr) = &prog {
            let phase = pr.phase();
            let sized = pr.sized.load(std::sync::atomic::Ordering::Relaxed) as f32;
            let total = pr
                .total_artifacts
                .load(std::sync::atomic::Ordering::Relaxed)
                .max(1) as f32;
            let frac = if phase.contains("体积") {
                sized / total
            } else {
                ((pr.dirs.load(std::sync::atomic::Ordering::Relaxed) as f32) / 900.0).min(0.95)
            };
            theme::progress_bar_anim(ui, p, frac, p.accent, 6.0, true);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(fmt(
                        p.lang,
                        "已遍历 {0} 个目录 · {1} 个文件 · 发现 {2} 个产物",
                        &[
                            &pr.dirs.load(std::sync::atomic::Ordering::Relaxed),
                            &pr.files.load(std::sync::atomic::Ordering::Relaxed),
                            &pr.artifacts.load(std::sync::atomic::Ordering::Relaxed),
                        ],
                    ))
                    .size(11.0)
                    .color(p.muted),
                );
                if phase.contains("体积") {
                    ui.label(
                        RichText::new(fmt(
                            p.lang,
                            "· 已计算 {0}/{1}",
                            &[&format!("{:.0}", sized), &format!("{:.0}", total)],
                        ))
                        .size(11.0)
                        .color(p.faint),
                    );
                }
            });
            let current = pr.current();
            if !current.is_empty() {
                ui.label(
                    RichText::new(theme::ellipsis(&current, 90))
                        .font(egui::FontId::monospace(10.5))
                        .color(p.faint),
                );
            }
        }
    });
}

fn stats_row(app: &mut App, ui: &mut egui::Ui, p: &Palette) {
    let ctx = ui.ctx().clone();
    let total = app.total_artifact_size();
    let (sel_count, sel_size) = app.selected();
    let count = app.artifacts.len();
    let projects = app.projects.len();
    let latest = app.latest_activity();
    let files: u64 = app.artifacts.iter().map(|a| a.files).sum();

    // 数值从 0 滚动到目标，扫描刚结束时有一小段「数字往上跑」的效果
    let total_shown = app.counter("overview_total", total as f32, &ctx) as u64;
    let count_shown = app.counter("overview_count", count as f32, &ctx);
    let projects_shown = app.counter("overview_projects", projects as f32, &ctx);

    ui.columns(4, |cols| {
        theme::stat_card(
            &mut cols[0],
            p,
            t(p.lang, "可回收空间"),
            &human_size(total_shown),
            &fmt(
                p.lang,
                "已勾选 {0} 项 · {1}",
                &[&sel_count, &human_size(sel_size)],
            ),
            p.accent,
        );
        theme::stat_card(
            &mut cols[1],
            p,
            t(p.lang, "产物目录"),
            &format!("{:.0}", count_shown),
            &fmt(p.lang, "共 {0} 个文件", &[&human_count(p.lang, files)]),
            Color32::from_rgb(0xF5, 0x9E, 0x0B),
        );
        theme::stat_card(
            &mut cols[2],
            p,
            t(p.lang, "识别项目"),
            &format!("{:.0}", projects_shown),
            t(p.lang, "按构建描述文件识别"),
            Color32::from_rgb(0x10, 0xB9, 0x81),
        );
        theme::stat_card(
            &mut cols[3],
            p,
            t(p.lang, "最近活动"),
            &ago_text(p.lang, latest),
            &date_text(latest),
            Color32::from_rgb(0x8B, 0x5C, 0xF6),
        );
    });
}

fn lang_panel(app: &mut App, ui: &mut egui::Ui, p: &Palette) {
    let ctx = ui.ctx().clone();
    // 进入页面时条形图从 0 长出来
    let appear = app.counter("overview_bars", 1.0, &ctx);
    theme::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        theme::section_title(ui, p, t(p.lang, "语言分布"), t(p.lang, "按可回收体积"));
        ui.add_space(6.0);

        let mut totals: Vec<(Lang, u64)> = Vec::new();
        for lang in Lang::ALL {
            let size: u64 = app
                .artifacts
                .iter()
                .filter(|a| a.lang == lang)
                .map(|a| a.size)
                .sum();
            if size > 0 {
                totals.push((lang, size));
            }
        }
        totals.sort_by_key(|x| std::cmp::Reverse(x.1));
        let max = totals.first().map(|t| t.1).unwrap_or(1).max(1);
        if totals.is_empty() {
            ui.add_space(10.0);
            ui.label(
                RichText::new(t(p.lang, "暂无数据，先执行一次扫描"))
                    .size(12.0)
                    .color(p.muted),
            );
            ui.add_space(10.0);
            return;
        }
        for (lang, size) in totals.iter().take(7) {
            theme::distribution_row(
                ui,
                p,
                t(p.lang, lang.label()),
                &human_size(*size),
                (*size as f32 / max as f32) * appear,
                lang.color(),
            );
        }
        if totals.len() > 7 {
            let rest: u64 = totals.iter().skip(7).map(|t| t.1).sum();
            ui.label(
                RichText::new(fmt(
                    p.lang,
                    "其他 {0} 种语言 · {1}",
                    &[&(totals.len() - 7), &human_size(rest)],
                ))
                .size(11.0)
                .color(p.faint),
            );
        }
    });
}

fn opportunities_panel(app: &mut App, ui: &mut egui::Ui, p: &Palette) {
    theme::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            theme::section_title(ui, p, t(p.lang, "清理机会"), t(p.lang, "体积最大的产物"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::link_button(ui, p, t(p.lang, "全部产物 →")).clicked() {
                    app.set_page(Page::Artifacts);
                }
            });
        });
        ui.add_space(4.0);

        let mut top: Vec<usize> = (0..app.artifacts.len()).collect();
        top.sort_by_key(|x| std::cmp::Reverse(app.artifacts[*x].size));
        if top.is_empty() {
            ui.add_space(10.0);
            ui.label(
                RichText::new(t(p.lang, "暂无产物"))
                    .size(12.0)
                    .color(p.muted),
            );
            ui.add_space(10.0);
            return;
        }
        for idx in top.iter().take(6) {
            let a = &app.artifacts[*idx];
            ui.horizontal(|ui| {
                theme::dot(ui, a.kind.color(), 3.5);
                ui.label(
                    RichText::new(theme::ellipsis(&a.name, 16))
                        .size(12.0)
                        .color(p.text),
                );
                ui.label(
                    RichText::new(theme::ellipsis(&a.project, 14))
                        .size(10.5)
                        .color(p.faint),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme::link_button(ui, p, t(p.lang, "打开")).clicked() {
                        clean::reveal(&a.path);
                    }
                    ui.label(RichText::new(human_size(a.size)).size(11.5).color(p.accent));
                });
            });
            ui.add_space(3.0);
        }
    });
}

fn project_panel(app: &mut App, ui: &mut egui::Ui, p: &Palette) {
    theme::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            theme::section_title(ui, p, t(p.lang, "项目排行"), t(p.lang, "按可回收空间排序"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(fmt(p.lang, "{0} 个项目", &[&app.projects.len()]))
                        .size(11.0)
                        .color(p.faint),
                );
            });
        });
        ui.add_space(4.0);

        if app.projects.is_empty() {
            theme::empty_state(
                ui,
                p,
                "□",
                t(p.lang, "还没有识别到项目"),
                t(
                    p.lang,
                    "添加包含 package.json / pom.xml / Cargo.toml 等文件的目录后重新扫描",
                ),
            );
            return;
        }

        let height = (app.projects.len().min(10) as f32) * 34.0 + 40.0;
        TableBuilder::new(ui)
            .striped(false)
            .cell_layout(Layout::left_to_right(Align::Center))
            .min_scrolled_height(height)
            .max_scroll_height(height)
            .column(Column::initial(190.0).at_least(120.0).clip(true))
            .column(Column::initial(180.0).at_least(100.0).clip(true))
            .column(Column::initial(90.0))
            .column(Column::remainder().at_least(100.0))
            .column(Column::initial(120.0))
            .column(Column::exact(76.0))
            .header(26.0, |mut row| {
                for title in [
                    t(p.lang, "项目"),
                    t(p.lang, "技术栈"),
                    t(p.lang, "产物"),
                    t(p.lang, "可回收"),
                    t(p.lang, "最近更新"),
                    "",
                ] {
                    row.col(|ui| {
                        ui.label(RichText::new(title).size(10.5).color(p.faint));
                    });
                }
            })
            .body(|mut body| {
                for (i, proj) in app.projects.iter().enumerate() {
                    body.row(34.0, |mut row| {
                        row.col(|ui| {
                            let color = proj.langs.first().map(|l| l.color()).unwrap_or(p.accent);
                            theme::dot(ui, color, 3.0);
                            ui.label(
                                RichText::new(theme::ellipsis(&proj.name, 22))
                                    .size(12.0)
                                    .color(p.text),
                            )
                            .on_hover_text(proj.path.display().to_string());
                        });
                        row.col(|ui| {
                            ui.label(
                                RichText::new(theme::ellipsis(&proj.stack_text(), 26))
                                    .size(11.0)
                                    .color(p.muted),
                            );
                        });
                        row.col(|ui| {
                            ui.label(
                                RichText::new(proj.artifact_count.to_string())
                                    .size(11.5)
                                    .color(p.muted),
                            );
                        });
                        row.col(|ui| {
                            ui.label(
                                RichText::new(human_size(proj.artifact_size))
                                    .size(12.0)
                                    .color(p.accent),
                            );
                        });
                        row.col(|ui| {
                            ui.label(
                                RichText::new(date_text(proj.modified))
                                    .size(11.0)
                                    .color(p.muted),
                            );
                        });
                        row.col(|ui| {
                            if theme::link_button(ui, p, t(p.lang, "打开")).clicked() {
                                clean::reveal(&proj.path);
                            }
                        });
                    });
                    let _ = i;
                }
            });
    });
}

/// 首次进入的引导卡片：说明流程并直接开始。
fn welcome(app: &mut App, ui: &mut egui::Ui, p: &Palette) {
    theme::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.add_space(34.0);
            ui.label(RichText::new("CD").size(26.0).strong().color(theme::alpha(p.accent, 0.55)));
            ui.add_space(10.0);
            ui.label(RichText::new(t(p.lang, "先选一个代码目录")).size(15.0).strong().color(p.text));
            ui.add_space(4.0);
            ui.label(
                RichText::new(t(
                    p.lang,
                    "CleanDevs 不会自动扫描。添加目录后手动开始，扫描只读取元数据，清理默认进回收站。",
                ))
                    .size(11.5)
                    .color(p.muted),
            );
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                let total_w = ui.available_width();
                let btn_w = 160.0;
                ui.add_space(((total_w - btn_w * 2.0 - 10.0) / 2.0).max(0.0));
                if theme::primary_button(ui, p, t(p.lang, "添加扫描目录")).clicked() {
                    app.add_root_dialog(&ui.ctx().clone());
                }
                if theme::ghost_button(ui, p, t(p.lang, "先去配置白名单")).clicked() {
                    app.page = Page::Whitelist;
                }
            });
            ui.add_space(34.0);
        });
    });
    ui.add_space(12.0);
}

/// 已配置目录但还没扫描过：一条轻量提示，不打断页面。
fn start_hint(app: &mut App, ui: &mut egui::Ui, p: &Palette) {
    theme::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            theme::dot(ui, p.accent, 3.5);
            ui.label(
                RichText::new(fmt(
                    p.lang,
                    "已配置 {0} 个扫描目录，还没有扫描结果",
                    &[&app.cfg.roots.len()],
                ))
                .size(12.0)
                .color(p.text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::primary_button(ui, p, t(p.lang, "开始扫描")).clicked() {
                    app.start_scan(&ui.ctx().clone());
                }
            });
        });
    });
}
