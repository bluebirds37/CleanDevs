//! 扫描清理页：扫描结果表 + 勾选 + 清理。

use egui::{Align, Color32, Layout, RichText, Vec2};
use egui_extras::{Column, TableBuilder};

use crate::app::App;
use crate::clean;
use crate::config::DeleteMode;
use crate::i18n::{fmt, t};
use crate::model::{ago_text, date_text, human_count, human_size, ArtifactKind, Lang};
use crate::theme::{self, Palette};

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            theme::page_intro(
                ui,
                &p,
                t(p.lang, "扫描清理"),
                t(
                    p.lang,
                    "手动添加目录后扫描，勾选要清理的编译中间产物与打包输出",
                ),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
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

    summary_bar(app, ui, &p);
    ui.add_space(8.0);
    filter_bar(app, ui, &p);
    ui.add_space(8.0);

    let list = filtered(app);
    if list.is_empty() {
        theme::empty_state(
            ui,
            &p,
            "○",
            t(p.lang, "当前筛选条件下没有结果"),
            t(p.lang, "换个关键词或清空筛选条件试试"),
        );
        return;
    }

    table(app, ui, &p, &list);
}

fn filtered(app: &App) -> Vec<usize> {
    let query = app.q_artifact.to_lowercase();
    let mut list: Vec<usize> = app
        .artifacts
        .iter()
        .enumerate()
        .filter(|(_, a)| {
            if let Some(k) = app.kind_filter {
                if a.kind != k {
                    return false;
                }
            }
            if let Some(l) = app.lang_filter {
                if a.lang != l {
                    return false;
                }
            }
            if app.only_checked && !a.checked {
                return false;
            }
            if a.size < app.min_size {
                return false;
            }
            if !query.is_empty() {
                let path = a.path.to_string_lossy().to_lowercase();
                if !a.name.to_lowercase().contains(&query)
                    && !path.contains(&query)
                    && !a.project.to_lowercase().contains(&query)
                {
                    return false;
                }
            }
            true
        })
        .map(|(i, _)| i)
        .collect();

    if app.sort_recent {
        list.sort_by(|a, b| {
            let ta = app.artifacts[*a].modified;
            let tb = app.artifacts[*b].modified;
            tb.cmp(&ta)
        });
    } else {
        list.sort_by_key(|x| std::cmp::Reverse(app.artifacts[*x].size));
    }
    list
}

fn summary_bar(app: &mut App, ui: &mut egui::Ui, p: &Palette) {
    let ctx = ui.ctx().clone();
    let (count, size) = app.selected();
    let total_all = app.total_artifact_size();
    // 已选占比的进度条做缓动，勾选时是「长上去」而不是跳变
    let target = if total_all > 0 {
        size as f32 / total_all as f32
    } else {
        0.0
    };
    let shown = app.counter("artifacts_sel_frac", target, &ctx);
    let cleaning = app.is_cleaning();
    theme::card(p).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(fmt(p.lang, "已选 {0} 项", &[&count]))
                    .size(13.0)
                    .strong()
                    .color(if count > 0 { p.accent } else { p.muted }),
            );
            ui.label(RichText::new("·").size(12.0).color(p.faint));
            ui.label(
                RichText::new(human_size(size))
                    .size(13.0)
                    .strong()
                    .color(if count > 0 { p.accent } else { p.muted }),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(fmt(
                    p.lang,
                    "可回收总计 {0} · 共 {1} 个产物 · {2} 个受白名单保护",
                    &[
                        &human_size(app.total_artifact_size()),
                        &app.artifacts.len(),
                        &app.artifacts.iter().filter(|a| a.protected).count(),
                    ],
                ))
                .size(11.0)
                .color(p.faint),
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::danger_button(ui, p, t(p.lang, "清理已选"), count > 0).clicked() {
                    app.request_clean();
                }
                ui.add_space(4.0);

                let mut mode = app.cfg.delete_mode;
                egui::ComboBox::from_id_salt("delete_mode")
                    .selected_text(
                        RichText::new(match mode {
                            DeleteMode::Trash => t(p.lang, "回收站"),
                            DeleteMode::Permanent => t(p.lang, "永久删除"),
                        })
                        .size(11.5),
                    )
                    .width(104.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut mode, DeleteMode::Trash, t(p.lang, "移到回收站"));
                        ui.selectable_value(
                            &mut mode,
                            DeleteMode::Permanent,
                            t(p.lang, "永久删除"),
                        );
                    });
                if mode != app.cfg.delete_mode {
                    app.cfg.delete_mode = mode;
                    app.cfg.save();
                }
                ui.add_space(4.0);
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
        // 已选体积占比：勾选即时反馈，清理时显示流光
        theme::progress_bar_anim(ui, p, shown, p.accent, 4.0, cleaning);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let label = if cleaning {
                t(p.lang, "正在清理…").to_owned()
            } else {
                fmt(
                    p.lang,
                    "已选 {0} / {1}",
                    &[&human_size(size), &human_size(total_all)],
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

fn filter_bar(app: &mut App, ui: &mut egui::Ui, p: &Palette) {
    theme::card(p).show(ui, |ui| {
        ui.horizontal(|ui| {
            let mut search = app.q_artifact.clone();
            let resp = ui.add(
                egui::TextEdit::singleline(&mut search)
                    .hint_text(t(p.lang, "搜索目录名 / 项目 / 路径"))
                    .desired_width(210.0),
            );
            if resp.changed() {
                app.q_artifact = search;
            }
            ui.add_space(4.0);
            if theme::chip(
                ui,
                p,
                t(p.lang, "全部类型"),
                app.kind_filter.is_none(),
                p.accent,
            )
            .clicked()
            {
                app.kind_filter = None;
            }
            for kind in ArtifactKind::ALL {
                let count = app.artifacts.iter().filter(|a| a.kind == kind).count();
                if count == 0 && app.kind_filter != Some(kind) {
                    continue;
                }
                let active = app.kind_filter == Some(kind);
                let label = format!("{} {}", t(p.lang, kind.short()), count);
                if theme::chip(ui, p, &label, active, kind.color()).clicked() {
                    app.kind_filter = if active { None } else { Some(kind) };
                }
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let mut lang = app.lang_filter;
            let text = match lang {
                Some(l) => t(p.lang, l.label()).to_owned(),
                None => t(p.lang, "全部语言").to_owned(),
            };
            egui::ComboBox::from_id_salt("lang_filter")
                .selected_text(RichText::new(text).size(11.5))
                .width(130.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut lang, None, t(p.lang, "全部语言"));
                    for l in Lang::ALL {
                        let count = app.artifacts.iter().filter(|a| a.lang == l).count();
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

            ui.add_space(6.0);
            for (label, value) in [
                (t(p.lang, "全部大小"), 0u64),
                ("> 10 MB", 10 * 1024 * 1024),
                ("> 100 MB", 100 * 1024 * 1024),
                ("> 1 GB", 1024 * 1024 * 1024),
            ] {
                if theme::chip(ui, p, label, app.min_size == value, p.warn).clicked() {
                    app.min_size = value;
                }
            }

            ui.add_space(6.0);
            let mut only = app.only_checked;
            if ui
                .checkbox(&mut only, RichText::new(t(p.lang, "只看已选")).size(11.5))
                .changed()
            {
                app.only_checked = only;
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for (label, recent) in [(t(p.lang, "按体积"), false), (t(p.lang, "按时间"), true)]
                {
                    if theme::chip(ui, p, label, app.sort_recent == recent, p.accent).clicked() {
                        app.sort_recent = recent;
                    }
                }
                ui.label(RichText::new(t(p.lang, "排序")).size(11.0).color(p.faint));
            });
        });
    });
}

fn table(app: &mut App, ui: &mut egui::Ui, p: &Palette, list: &[usize]) {
    let p = *p;
    theme::card(&p)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            TableBuilder::new(ui)
                .striped(true)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::exact(28.0))
                .column(Column::initial(196.0).at_least(130.0).clip(true))
                .column(Column::initial(130.0).at_least(80.0).clip(true))
                .column(Column::remainder().at_least(160.0).clip(true))
                .column(Column::initial(86.0))
                .column(Column::initial(66.0))
                .column(Column::initial(112.0))
                .column(Column::exact(104.0))
                .header(28.0, |mut row| {
                    row.col(|ui| {
                        let mut all = !app
                            .artifacts
                            .iter()
                            .filter(|a| !a.protected)
                            .all(|a| a.checked);
                        let resp = ui.add(egui::Checkbox::without_text(&mut all));
                        if resp.changed() {
                            app.select_all(all);
                        }
                        resp.on_hover_text(t(p.lang, "全选 / 取消全选"));
                    });
                    for title in [
                        t(p.lang, "产物目录"),
                        t(p.lang, "所属项目"),
                        t(p.lang, "路径"),
                        t(p.lang, "体积"),
                        t(p.lang, "文件"),
                        t(p.lang, "最后修改"),
                        "",
                    ] {
                        row.col(|ui| {
                            ui.label(RichText::new(title).size(10.5).color(p.faint));
                        });
                    }
                })
                .body(|body| {
                    body.rows(40.0, list.len(), |mut row| {
                        let idx = list[row.index()];
                        let checked = app.artifacts[idx].checked;
                        let protected = app.artifacts[idx].protected;

                        row.col(|ui| {
                            let mut value = checked;
                            if protected {
                                ui.add_enabled(false, egui::Checkbox::without_text(&mut value))
                                    .on_hover_text(t(p.lang, "受白名单保护，不可清理"));
                            } else {
                                let resp = ui.add(egui::Checkbox::without_text(&mut value));
                                if resp.changed() {
                                    app.artifacts[idx].checked = value;
                                }
                            }
                        });
                        row.col(|ui| {
                            let a = &app.artifacts[idx];
                            theme::dot(ui, a.kind.color(), 3.0);
                            let name_color = if a.protected { p.muted } else { p.text };
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(
                                    RichText::new(theme::ellipsis(&a.name, 22))
                                        .size(12.5)
                                        .color(name_color),
                                )
                                .on_hover_text(a.path.display().to_string());
                                ui.label(
                                    RichText::new(t(p.lang, a.label)).size(10.0).color(p.faint),
                                );
                            });
                        });
                        row.col(|ui| {
                            let a = &app.artifacts[idx];
                            ui.label(
                                RichText::new(theme::ellipsis(&a.project, 16))
                                    .size(11.5)
                                    .color(p.muted),
                            )
                            .on_hover_text(a.project_path.display().to_string());
                        });
                        row.col(|ui| {
                            let a = &app.artifacts[idx];
                            let path = crate::scan::display_path(&a.path);
                            ui.label(
                                RichText::new(theme::ellipsis(&path, 46))
                                    .font(egui::FontId::monospace(10.5))
                                    .color(p.faint),
                            )
                            .on_hover_text(a.path.display().to_string());
                        });
                        row.col(|ui| {
                            let a = &app.artifacts[idx];
                            let text = if a.sized {
                                human_size(a.size)
                            } else {
                                t(p.lang, "计算中…").to_owned()
                            };
                            ui.label(RichText::new(text).size(12.0).color(
                                if a.size > 500 * 1024 * 1024 {
                                    p.danger
                                } else {
                                    p.text
                                },
                            ));
                        });
                        row.col(|ui| {
                            let a = &app.artifacts[idx];
                            ui.label(
                                RichText::new(human_count(p.lang, a.files))
                                    .size(11.0)
                                    .color(p.muted),
                            );
                        });
                        row.col(|ui| {
                            let a = &app.artifacts[idx];
                            ui.label(
                                RichText::new(date_text(a.modified))
                                    .size(11.0)
                                    .color(p.muted),
                            )
                            .on_hover_text(ago_text(p.lang, a.modified));
                        });
                        row.col(|ui| {
                            let protected = app.artifacts[idx].protected;
                            let path = app.artifacts[idx].path.clone();
                            if protected {
                                theme::badge(ui, &p, t(p.lang, "白名单"), p.warn);
                            } else {
                                if theme::link_button(ui, &p, t(p.lang, "打开")).clicked() {
                                    clean::reveal(&path);
                                }
                                ui.add_space(3.0);
                                theme::dot(ui, theme::alpha(p.faint, 0.5), 1.5);
                                ui.add_space(3.0);
                                if theme::link_button_colored(ui, &p, t(p.lang, "清理"), p.danger)
                                    .on_hover_text(t(p.lang, "只清理这一条"))
                                    .clicked()
                                {
                                    app.request_clean_one(idx);
                                }
                            }
                        });
                    });
                });
        });

    // 底部提示
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        theme::dot(ui, p.accent, 2.5);
        ui.label(
            RichText::new(fmt(
                p.lang,
                "显示 {0} / {1} 条 · 勾选后点击「清理已选」，回收站模式可恢复",
                &[&list.len(), &app.artifacts.len()],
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
    let _ = Vec2::ZERO;
    let _ = Color32::WHITE;
}

/// 尚未配置扫描目录时的引导。
fn root_onboarding(app: &mut App, ui: &mut egui::Ui, p: &Palette) {
    theme::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.add_space(30.0);
            ui.label(RichText::new("□").size(30.0).color(theme::alpha(p.accent, 0.45)));
            ui.add_space(8.0);
            ui.label(RichText::new(t(p.lang, "还没有添加扫描目录")).size(14.0).strong().color(p.text));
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
