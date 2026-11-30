//! 白名单页：保护指定目录不被扫描与清理。

use egui::{Align, Layout, RichText};

use crate::app::{App, Confirm, ConfirmAction};
use crate::i18n::{fmt, t};
use crate::theme::{self, Palette};

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal;
    theme::page_intro(
        ui,
        &p,
        t(p.lang, "白名单"),
        t(
            p.lang,
            "白名单内的目录会被标记为受保护，既不参与勾选也无法被清理",
        ),
    );
    ui.add_space(12.0);

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            add_card(app, ui, &p);
            ui.add_space(10.0);
            list_card(app, ui, &p);
            ui.add_space(10.0);
            info_card(ui, &p);
            ui.add_space(10.0);
        });
}

fn add_card(app: &mut App, ui: &mut egui::Ui, p: &Palette) {
    theme::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        theme::section_title(
            ui,
            p,
            t(p.lang, "添加受保护目录"),
            t(p.lang, "支持绝对路径，也支持手动输入"),
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 180.0).max(240.0);
            let resp = ui.add(
                egui::TextEdit::singleline(&mut app.wl_input)
                    .hint_text(t(p.lang, "例如 /Users/you/work/important-project"))
                    .desired_width(width),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if theme::ghost_button(ui, p, t(p.lang, "浏览…")).clicked() {
                if let Some(dir) = rfd::FileDialog::new()
                    .set_title(t(p.lang, "选择要保护的目录"))
                    .pick_folder()
                {
                    app.add_whitelist_path(dir);
                }
            }
            let can_add = !app.wl_input.trim().is_empty();
            if theme::primary_button(ui, p, t(p.lang, "添加")).clicked() || (enter && can_add) {
                let path = std::path::PathBuf::from(app.wl_input.trim());
                if path.is_absolute() {
                    app.add_whitelist_path(path);
                    app.wl_input.clear();
                } else {
                    app.toast(t(p.lang, "请输入绝对路径"), true);
                }
            }
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new(t(
                p.lang,
                "提示：白名单按路径前缀匹配，添加项目根目录可保护其下所有构建产物。",
            ))
            .size(10.5)
            .color(p.faint),
        );
    });
}

fn list_card(app: &mut App, ui: &mut egui::Ui, p: &Palette) {
    theme::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            theme::section_title(ui, p, t(p.lang, "白名单目录"), "");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(fmt(p.lang, "{0} 条", &[&app.cfg.whitelist.len()]))
                        .size(11.0)
                        .color(p.faint),
                );
            });
        });
        ui.add_space(8.0);

        if app.cfg.whitelist.is_empty() {
            theme::empty_state(
                ui,
                p,
                "○",
                t(p.lang, "白名单是空的"),
                t(p.lang, "把重要项目或线上产物目录加进来，避免误清理"),
            );
            return;
        }

        let mut remove: Option<usize> = None;
        for (i, path) in app.cfg.whitelist.iter().enumerate() {
            let exists = path.exists();
            ui.horizontal(|ui| {
                theme::dot(ui, if exists { p.success } else { p.faint }, 3.0);
                ui.label(
                    RichText::new(theme::ellipsis(&path.display().to_string(), 78))
                        .font(egui::FontId::monospace(11.5))
                        .color(if exists { p.text } else { p.muted }),
                );
                if !exists {
                    theme::badge(ui, p, t(p.lang, "不存在"), p.warn);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme::link_button(ui, p, t(p.lang, "移除")).clicked() {
                        remove = Some(i);
                    }
                    if theme::link_button(ui, p, t(p.lang, "打开")).clicked() {
                        crate::clean::reveal(path);
                    }
                });
            });
            if i + 1 < app.cfg.whitelist.len() {
                ui.add_space(4.0);
                theme::hline(ui, p);
                ui.add_space(4.0);
            }
        }
        if let Some(i) = remove {
            if let Some(path) = app.cfg.whitelist.get(i).cloned() {
                app.confirm = Some(Confirm {
                    title: t(p.lang, "移出白名单").to_owned(),
                    lines: vec![
                        fmt(p.lang, "路径：{0}", &[&path.display()]),
                        t(p.lang, "移出后该目录下的产物将重新参与扫描与勾选。").to_owned(),
                    ],
                    warning: String::new(),
                    accept_label: t(p.lang, "确认移除").to_owned(),
                    action: ConfirmAction::RemoveWhitelist(i),
                });
            }
        }
    });
}

fn info_card(ui: &mut egui::Ui, p: &Palette) {
    theme::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        theme::section_title(
            ui,
            p,
            t(p.lang, "内置保护"),
            t(p.lang, "以下路径在任何情况下都不会被清理"),
        );
        ui.add_space(8.0);
        for item in [
            t(p.lang, "/、/System、/usr、/bin、/etc、/Library 等系统目录"),
            t(p.lang, "用户主目录本身（不允许整目录删除）"),
            t(
                p.lang,
                "白名单目录下的所有内容（标记为「白名单」并禁用勾选）",
            ),
            t(p.lang, "符号链接不会被跟随，避免误删链接目标"),
        ] {
            ui.horizontal(|ui| {
                theme::dot(ui, p.success, 2.5);
                ui.label(RichText::new(item).size(11.5).color(p.muted));
            });
            ui.add_space(2.0);
        }
        ui.add_space(6.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(t(p.lang, "清理默认使用回收站，永久删除需在设置中显式开启"))
                    .size(10.5)
                    .color(p.faint),
            );
        });
    });
}
