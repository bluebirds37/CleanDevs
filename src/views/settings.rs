//! 设置页：外观、清理方式、扫描策略、根目录与关于。

use egui::{Align, Layout, RichText};

use crate::app::App;
use crate::config::DeleteMode;
use crate::i18n::{fmt, t, Lang as UiLang};
use crate::theme::{self, Palette};

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal;
    theme::page_intro(
        ui,
        &p,
        t(p.lang, "设置"),
        t(p.lang, "外观、清理策略与扫描参数，修改后自动保存"),
    );
    ui.add_space(12.0);

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            appearance(app, ui, &p);
            ui.add_space(10.0);
            safety(app, ui, &p);
            ui.add_space(10.0);
            scanning(app, ui, &p);
            ui.add_space(10.0);
            roots(app, ui, &p);
            ui.add_space(10.0);
            about(app, ui, &p);
            ui.add_space(10.0);
        });
}

fn row_label(ui: &mut egui::Ui, p: &Palette, title: &str, desc: &str) {
    ui.vertical(|ui| {
        ui.label(RichText::new(title).size(12.5).color(p.text));
        ui.label(RichText::new(desc).size(10.5).color(p.faint));
    });
}

fn appearance(app: &mut App, ui: &mut egui::Ui, p: &Palette) {
    theme::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        theme::section_title(ui, p, t(p.lang, "外观"), "");
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            row_label(
                ui,
                p,
                t(p.lang, "界面语言"),
                t(p.lang, "切换后立即生效，偏好会保存到配置"),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for lang in UiLang::ALL {
                    let label = lang.native();
                    if theme::chip(ui, p, label, app.cfg.lang == lang, p.accent).clicked() {
                        app.cfg.lang = lang;
                        app.pal.lang = lang;
                        app.cfg.save();
                    }
                }
            });
        });
        ui.add_space(6.0);
        theme::hline(ui, p);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            row_label(
                ui,
                p,
                t(p.lang, "主题"),
                t(p.lang, "深色适合长时间使用，浅色更接近系统原生"),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for (label, dark) in [(t(p.lang, "浅色"), false), (t(p.lang, "深色"), true)] {
                    if theme::chip(ui, p, label, app.cfg.theme_dark == dark, p.accent).clicked() {
                        app.cfg.theme_dark = dark;
                        app.cfg.save();
                    }
                }
            });
        });
        ui.add_space(6.0);
        theme::hline(ui, p);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            row_label(
                ui,
                p,
                t(p.lang, "启动行为"),
                t(p.lang, "打开应用不会自动扫描，添加目录后手动点「开始扫描」"),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(t(p.lang, "手动扫描"))
                        .size(11.5)
                        .color(p.muted),
                );
            });
        });
    });
}

fn safety(app: &mut App, ui: &mut egui::Ui, p: &Palette) {
    theme::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        theme::section_title(
            ui,
            p,
            t(p.lang, "清理与安全"),
            t(p.lang, "推荐保持回收站模式"),
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            row_label(
                ui,
                p,
                t(p.lang, "删除方式"),
                t(p.lang, "回收站可恢复；永久删除会立即释放磁盘空间"),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for (label, mode) in [
                    (t(p.lang, "永久删除"), DeleteMode::Permanent),
                    (t(p.lang, "移到回收站"), DeleteMode::Trash),
                ] {
                    if theme::chip(ui, p, label, app.cfg.delete_mode == mode, p.accent).clicked() {
                        app.cfg.delete_mode = mode;
                        app.cfg.save();
                    }
                }
            });
        });
        ui.add_space(6.0);
        if app.cfg.delete_mode == DeleteMode::Permanent {
            egui::Frame::new()
                .fill(p.warn_soft)
                .corner_radius(egui::CornerRadius::same(8))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(t(
                            p.lang,
                            "当前为永久删除模式，清理前请确认勾选内容，操作不可撤销。",
                        ))
                        .size(11.0)
                        .color(p.warn),
                    );
                });
        } else {
            ui.label(
                RichText::new(t(
                    p.lang,
                    "清理后可在系统回收站中恢复，占用会在清空回收站后释放。",
                ))
                .size(10.5)
                .color(p.faint),
            );
        }
    });
}

fn scanning(app: &mut App, ui: &mut egui::Ui, p: &Palette) {
    theme::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        theme::section_title(ui, p, t(p.lang, "扫描策略"), t(p.lang, "平衡速度与覆盖率"));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            row_label(
                ui,
                p,
                t(p.lang, "最大扫描深度"),
                t(p.lang, "层级越深越容易发现嵌套项目，但耗时更长"),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut depth = app.cfg.max_depth as u32;
                let resp = ui.add(
                    egui::Slider::new(&mut depth, 2..=14)
                        .suffix(t(p.lang, " 层"))
                        .clamping(egui::SliderClamping::Always),
                );
                if resp.changed() {
                    app.cfg.max_depth = depth as usize;
                    app.cfg.save();
                }
            });
        });
        ui.add_space(6.0);
        theme::hline(ui, p);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            row_label(
                ui,
                p,
                t(p.lang, "跳过隐藏目录"),
                t(p.lang, "忽略 .git / .idea / .cache 等点目录，扫描更快"),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut v = app.cfg.skip_hidden;
                if ui.checkbox(&mut v, "").changed() {
                    app.cfg.skip_hidden = v;
                    app.cfg.save();
                }
            });
        });
        ui.add_space(6.0);
        theme::hline(ui, p);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            row_label(
                ui,
                p,
                t(p.lang, "并发计算体积"),
                t(p.lang, "使用 rayon 并行统计目录大小与文件数"),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(fmt(p.lang, "{0} 线程", &[&rayon::current_num_threads()]))
                        .size(11.0)
                        .color(p.muted),
                );
            });
        });
    });
}

fn roots(app: &mut App, ui: &mut egui::Ui, p: &Palette) {
    theme::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            theme::section_title(
                ui,
                p,
                t(p.lang, "扫描根目录"),
                t(p.lang, "添加目录后可手动扫描，支持任意多个根目录"),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::ghost_button(ui, p, t(p.lang, "添加目录")).clicked() {
                    app.add_root_dialog(&ui.ctx().clone());
                }
            });
        });
        ui.add_space(8.0);
        if app.cfg.roots.is_empty() {
            ui.label(
                RichText::new(t(p.lang, "尚未设置根目录"))
                    .size(11.5)
                    .color(p.muted),
            );
            return;
        }
        let mut remove: Option<usize> = None;
        for (i, root) in app.cfg.roots.iter().enumerate() {
            ui.horizontal(|ui| {
                theme::dot(ui, if root.is_dir() { p.success } else { p.warn }, 3.0);
                ui.label(
                    RichText::new(theme::ellipsis(&root.display().to_string(), 76))
                        .font(egui::FontId::monospace(11.5))
                        .color(p.text),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme::link_button(ui, p, t(p.lang, "移除")).clicked() {
                        remove = Some(i);
                    }
                });
            });
            ui.add_space(4.0);
        }
        if let Some(i) = remove {
            app.cfg.roots.remove(i);
            app.cfg.save();
            app.toast(t(p.lang, "已移除扫描目录"), false);
        }
    });
}

fn about(app: &mut App, ui: &mut egui::Ui, p: &Palette) {
    theme::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        theme::section_title(ui, p, t(p.lang, "关于 CleanDevs"), "");
        ui.add_space(8.0);
        theme::kv(ui, p, t(p.lang, "版本"), env!("CARGO_PKG_VERSION"));
        theme::kv(
            ui,
            p,
            t(p.lang, "UI 框架"),
            t(p.lang, "egui / eframe 0.37（glow 渲染）"),
        );
        theme::kv(
            ui,
            p,
            t(p.lang, "支持生态"),
            t(
                p.lang,
                "Node、Java、Python、Go、Rust、.NET、C/C++、Swift、Dart、PHP、Ruby",
            ),
        );
        theme::kv(
            ui,
            p,
            t(p.lang, "配置文件"),
            &crate::config::AppConfig::path().display().to_string(),
        );
        ui.add_space(8.0);
        ui.label(
            RichText::new(t(
                p.lang,
                "清理规则以「目录名 + 项目特征」双条件判定，尽量避免误删普通目录。",
            ))
            .size(10.5)
            .color(p.faint),
        );
        let _ = app;
    });
}
