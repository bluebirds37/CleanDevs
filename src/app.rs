//! 应用状态与主框架（侧边导航 / 顶栏 / 状态栏 / 弹窗）。

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::{Instant, SystemTime};

use eframe::egui;
use egui::{Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke, Vec2};

use crate::clean;
use crate::config::{AppConfig, DeleteMode};
use crate::deps::{self, DepPackage, DepStore, StoreState};
use crate::i18n::t;
use crate::model::{human_size, Artifact, ArtifactKind, Lang, Project};
use crate::scan::{self, ScanHandle, ScanOptions};
use crate::theme::{self, Icon, Palette};
use crate::views;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Overview,
    Artifacts,
    Deps,
    Whitelist,
    Settings,
}

impl Page {
    pub fn title(self, lang: crate::i18n::Lang) -> &'static str {
        match self {
            Page::Overview => t(lang, "概览"),
            Page::Artifacts => t(lang, "扫描清理"),
            Page::Deps => t(lang, "依赖库"),
            Page::Whitelist => t(lang, "白名单"),
            Page::Settings => t(lang, "设置"),
        }
    }

    fn icon(self) -> Icon {
        match self {
            Page::Overview => Icon::Grid,
            Page::Artifacts => Icon::Box,
            Page::Deps => Icon::Layers,
            Page::Whitelist => Icon::Shield,
            Page::Settings => Icon::Gear,
        }
    }

    const ALL: [Page; 5] = [
        Page::Overview,
        Page::Artifacts,
        Page::Deps,
        Page::Whitelist,
        Page::Settings,
    ];
}

pub struct DepScanMsg {
    pub idx: usize,
    pub result: Result<(Vec<DepPackage>, u64), String>,
}

#[derive(Clone)]
pub enum ConfirmAction {
    CleanArtifacts(Vec<PathBuf>),
    ClearStore(usize),
    DeletePackage(usize, usize),
    RemoveWhitelist(usize),
}

pub struct Confirm {
    pub title: String,
    pub lines: Vec<String>,
    pub warning: String,
    pub accept_label: String,
    pub action: ConfirmAction,
}

pub struct Toast {
    pub text: String,
    pub at: Instant,
    pub error: bool,
}

pub struct App {
    pub cfg: AppConfig,
    pub pal: Palette,
    pub page: Page,

    pub scan: Option<ScanHandle>,
    pub artifacts: Vec<Artifact>,
    pub projects: Vec<Project>,
    pub scan_elapsed: f32,
    pub last_scan: Option<SystemTime>,
    pub scan_note: String,

    pub q_artifact: String,
    pub kind_filter: Option<ArtifactKind>,
    pub lang_filter: Option<Lang>,
    pub only_checked: bool,
    pub min_size: u64,
    pub sort_recent: bool,

    pub stores: Vec<DepStore>,
    pub active_store: usize,
    pub dep_scans: Vec<Receiver<DepScanMsg>>,
    pub q_dep: String,
    pub dep_sort_size: bool,

    pub confirm: Option<Confirm>,
    pub toast: Option<Toast>,
    pub wl_input: String,
    pub root_input: String,

    scan_requested: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let cfg = AppConfig::load();
        let pal = theme::install(&cc.egui_ctx, cfg.lang, cfg.theme_dark);
        Self::with_config(cfg, pal)
    }

    fn with_config(cfg: AppConfig, pal: Palette) -> Self {
        Self {
            cfg,
            pal,
            page: Page::Overview,
            scan: None,
            artifacts: Vec::new(),
            projects: Vec::new(),
            scan_elapsed: 0.0,
            last_scan: None,
            scan_note: String::new(),
            q_artifact: String::new(),
            kind_filter: None,
            lang_filter: None,
            only_checked: false,
            min_size: 0,
            sort_recent: false,
            stores: deps::discover(),
            active_store: 0,
            dep_scans: Vec::new(),
            q_dep: String::new(),
            dep_sort_size: true,
            confirm: None,
            toast: None,
            wl_input: String::new(),
            root_input: String::new(),
            scan_requested: false,
        }
    }

    // ---------------------------------------------------------- 扫描

    pub fn start_scan(&mut self, ctx: &egui::Context) {
        if self.scan.is_some() {
            return;
        }
        if self.cfg.roots.is_empty() {
            self.toast(self.t("先添加一个扫描目录"), true);
            return;
        }
        let opts = ScanOptions {
            roots: self.cfg.roots.clone(),
            whitelist: self.cfg.whitelist.clone(),
            max_depth: self.cfg.max_depth,
            skip_hidden: self.cfg.skip_hidden,
        };
        self.scan = Some(scan::start(opts, ctx.clone()));
        self.scan_requested = true;
    }

    /// 取当前语言文案（中文原文作为 key）。
    pub fn t<'a>(&self, zh: &'a str) -> &'a str {
        t(self.cfg.lang, zh)
    }

    pub fn is_scanning(&self) -> bool {
        self.scan.is_some()
    }

    pub fn cancel_scan(&mut self) {
        if let Some(handle) = &self.scan {
            handle.cancel();
        }
    }

    fn poll_scan(&mut self) {
        let result = match &self.scan {
            Some(handle) => handle.poll(),
            None => return,
        };
        let Some(result) = result else { return };
        self.artifacts = result.artifacts;
        self.projects = result.projects;
        self.scan_elapsed = result.elapsed;
        self.scan = None;
        self.scan_requested = false;
        if result.cancelled {
            self.toast(self.t("扫描已取消"), true);
        } else {
            self.last_scan = Some(SystemTime::now());
            let total: u64 = self.artifacts.iter().map(|a| a.size).sum();
            let secs = format!("{:.1}", result.elapsed);
            let msg = crate::i18n::fmt(
                self.cfg.lang,
                "扫描完成：{0} 个项目 · {1} 个产物 · 可回收 {2}（{3}s）",
                &[
                    &self.projects.len(),
                    &self.artifacts.len(),
                    &human_size(total),
                    &secs,
                ],
            );
            self.toast(&msg, false);
        }
    }

    pub fn progress(&self) -> Option<Arc<scan::ScanProgress>> {
        self.scan.as_ref().map(|h| h.progress.clone())
    }

    // ---------------------------------------------------------- 选中

    pub fn selected(&self) -> (usize, u64) {
        let mut count = 0;
        let mut size = 0;
        for a in &self.artifacts {
            if a.checked && !a.protected {
                count += 1;
                size += a.size;
            }
        }
        (count, size)
    }

    pub fn select_all(&mut self, value: bool) {
        for a in &mut self.artifacts {
            // 全选只作用于可清理项；取消全选则清空所有勾选，避免残留受保护项
            a.checked = value && a.selectable();
        }
    }

    pub fn invert_selection(&mut self) {
        for a in &mut self.artifacts {
            if a.selectable() {
                a.checked = !a.checked;
            }
        }
    }

    pub fn total_artifact_size(&self) -> u64 {
        self.artifacts.iter().map(|a| a.size).sum()
    }

    pub fn latest_activity(&self) -> Option<SystemTime> {
        self.artifacts
            .iter()
            .filter_map(|a| a.modified)
            .max()
            .or_else(|| self.projects.iter().filter_map(|p| p.modified).max())
    }

    // ---------------------------------------------------------- 清理

    pub fn request_clean(&mut self) {
        let selected: Vec<PathBuf> = self
            .artifacts
            .iter()
            .filter(|a| a.checked && !a.protected)
            .map(|a| a.path.clone())
            .collect();
        if selected.is_empty() {
            self.toast(self.t("还没有勾选任何产物目录"), true);
            return;
        }
        let (count, size) = self.selected();
        self.confirm = Some(Confirm {
            title: self.t("确认清理产物").to_owned(),
            lines: vec![
                crate::i18n::fmt(
                    self.cfg.lang,
                    "将删除 {0} 个目录，预计释放 {1}",
                    &[&count, &human_size(size)],
                ),
                crate::i18n::fmt(
                    self.cfg.lang,
                    "删除方式：{0}",
                    &[&self.cfg.delete_mode.label(self.cfg.lang)],
                ),
                self.t("白名单内的目录不会出现在勾选范围内。").to_owned(),
            ],
            warning: if self.cfg.delete_mode == DeleteMode::Permanent {
                self.t("永久删除不可恢复，请确认后继续。").to_owned()
            } else {
                String::new()
            },
            accept_label: self.t("开始清理").to_owned(),
            action: ConfirmAction::CleanArtifacts(selected),
        });
    }

    /// 只清理表格中的某一条产物（行内「清理」按钮）。
    pub fn request_clean_one(&mut self, idx: usize) {
        let Some(artifact) = self.artifacts.get(idx) else {
            return;
        };
        if artifact.protected {
            self.toast(self.t("受白名单保护，不可清理"), true);
            return;
        }
        let path = artifact.path.clone();
        let shown = crate::scan::display_path(&path);
        let size = artifact.size;
        self.confirm = Some(Confirm {
            title: self.t("确认清理产物").to_owned(),
            lines: vec![
                crate::i18n::fmt(self.cfg.lang, "目录：{0}", &[&shown]),
                crate::i18n::fmt(
                    self.cfg.lang,
                    "将删除 {0} 个目录，预计释放 {1}",
                    &[&1usize, &human_size(size)],
                ),
                crate::i18n::fmt(
                    self.cfg.lang,
                    "删除方式：{0}",
                    &[&self.cfg.delete_mode.label(self.cfg.lang)],
                ),
            ],
            warning: if self.cfg.delete_mode == DeleteMode::Permanent {
                self.t("永久删除不可恢复，请确认后继续。").to_owned()
            } else {
                String::new()
            },
            accept_label: self.t("开始清理").to_owned(),
            action: ConfirmAction::CleanArtifacts(vec![path]),
        });
    }

    fn perform_clean(&mut self, paths: Vec<PathBuf>) {
        let mode = self.cfg.delete_mode;
        let mut ok = 0usize;
        let mut freed = 0u64;
        let mut failures: Vec<String> = Vec::new();
        for path in paths {
            let size = self
                .artifacts
                .iter()
                .find(|a| a.path == path)
                .map(|a| a.size)
                .unwrap_or(0);
            match clean::remove(&path, mode, self.cfg.lang) {
                Ok(()) => {
                    ok += 1;
                    freed += size;
                }
                Err(e) => failures.push(e),
            }
        }
        self.artifacts.retain(|a| a.path.exists());
        for proj in &mut self.projects {
            proj.artifact_count = 0;
            proj.artifact_size = 0;
        }
        for a in &self.artifacts {
            if let Some(proj) = self.projects.iter_mut().find(|p| p.path == a.project_path) {
                proj.artifact_count += 1;
                proj.artifact_size += a.size;
            }
        }
        if failures.is_empty() {
            let msg = crate::i18n::fmt(
                self.cfg.lang,
                "清理完成：{0} 个目录，释放 {1}",
                &[&ok, &human_size(freed)],
            );
            self.toast(&msg, false);
        } else {
            let first = failures.first().cloned().unwrap_or_default();
            let msg = crate::i18n::fmt(
                self.cfg.lang,
                "清理了 {0} 个，{1} 个失败：{2}",
                &[&ok, &failures.len(), &first],
            );
            self.toast(&msg, true);
        }
        self.stores = deps::discover();
        let ready: Vec<bool> = self.stores.iter().map(|s| s.is_ready()).collect();
        for (s, was) in self.stores.iter_mut().zip(ready) {
            if was {
                s.state = StoreState::Unscanned;
            }
        }
    }

    // ---------------------------------------------------------- 依赖库

    pub fn start_dep_scan(&mut self, ctx: &egui::Context, idx: usize) {
        let Some(store) = self.stores.get_mut(idx) else {
            return;
        };
        if store.state == StoreState::Scanning {
            return;
        }
        store.state = StoreState::Scanning;
        let path = store.path.clone();
        let layout = store.layout;
        let (tx, rx) = channel();
        self.dep_scans.push(rx);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let cancel = Arc::new(AtomicBool::new(false));
            let result = deps::scan(&path, layout, &cancel);
            let _ = tx.send(DepScanMsg { idx, result });
            ctx.request_repaint();
        });
    }

    fn poll_dep_scans(&mut self) {
        let mut finished: Vec<(usize, DepScanMsg)> = Vec::new();
        for (i, rx) in self.dep_scans.iter().enumerate() {
            if let Ok(msg) = rx.try_recv() {
                finished.push((i, msg));
            }
        }
        for (pos, msg) in finished.into_iter().rev() {
            self.dep_scans.remove(pos);
            if let Some(store) = self.stores.get_mut(msg.idx) {
                match msg.result {
                    Ok((packages, size)) => {
                        store.packages = packages;
                        store.size = size;
                        store.state = StoreState::Ready;
                    }
                    Err(e) => store.state = StoreState::Failed(e),
                }
            }
        }
    }

    pub fn request_clear_store(&mut self, idx: usize) {
        let Some(store) = self.stores.get(idx) else {
            return;
        };
        self.confirm = Some(Confirm {
            title: self.t("确认清空依赖库").to_owned(),
            lines: vec![
                crate::i18n::fmt(
                    self.cfg.lang,
                    "目标：{0}",
                    &[&t(self.cfg.lang, &store.label)],
                ),
                crate::i18n::fmt(self.cfg.lang, "路径：{0}", &[&store.path.display()]),
                crate::i18n::fmt(
                    self.cfg.lang,
                    "当前占用：{0} · {1} 个包",
                    &[&human_size(store.size), &store.packages.len()],
                ),
                crate::i18n::fmt(
                    self.cfg.lang,
                    "删除方式：{0}",
                    &[&self.cfg.delete_mode.label(self.cfg.lang)],
                ),
            ],
            warning: self
                .t("清空后依赖需要重新下载（npm install / mvn 构建 / go mod download）。")
                .to_owned(),
            accept_label: self.t("清空依赖库").to_owned(),
            action: ConfirmAction::ClearStore(idx),
        });
    }

    pub fn request_delete_package(&mut self, store_idx: usize, pkg_idx: usize) {
        let Some(store) = self.stores.get(store_idx) else {
            return;
        };
        let Some(pkg) = store.packages.get(pkg_idx) else {
            return;
        };
        self.confirm = Some(Confirm {
            title: self.t("删除依赖包").to_owned(),
            lines: vec![
                crate::i18n::fmt(self.cfg.lang, "包名：{0} {1}", &[&pkg.name, &pkg.version]),
                crate::i18n::fmt(self.cfg.lang, "体积：{0}", &[&human_size(pkg.size)]),
                crate::i18n::fmt(self.cfg.lang, "路径：{0}", &[&pkg.path.display()]),
            ],
            warning: String::new(),
            accept_label: self.t("删除").to_owned(),
            action: ConfirmAction::DeletePackage(store_idx, pkg_idx),
        });
    }

    fn perform_clear_store(&mut self, idx: usize) {
        let Some(store) = self.stores.get_mut(idx) else {
            return;
        };
        let path = store.path.clone();
        let mode = self.cfg.delete_mode;
        match clean::remove(&path, mode, self.cfg.lang) {
            Ok(()) => {
                store.packages.clear();
                store.size = 0;
                store.state = StoreState::Ready;
                self.toast(self.t("依赖库已清空"), false);
            }
            Err(e) => self.toast(&e, true),
        }
    }

    fn perform_delete_package(&mut self, store_idx: usize, pkg_idx: usize) {
        let Some(store) = self.stores.get_mut(store_idx) else {
            return;
        };
        let Some(pkg) = store.packages.get(pkg_idx).cloned() else {
            return;
        };
        let mode = self.cfg.delete_mode;
        match clean::remove(&pkg.path, mode, self.cfg.lang) {
            Ok(()) => {
                store.packages.remove(pkg_idx);
                store.size = store.size.saturating_sub(pkg.size);
                let msg = crate::i18n::fmt(self.cfg.lang, "已删除 {0}", &[&pkg.name]);
                self.toast(&msg, false);
            }
            Err(e) => self.toast(&e, true),
        }
    }

    // ---------------------------------------------------------- 杂项

    pub fn toast(&mut self, text: &str, error: bool) {
        self.toast = Some(Toast {
            text: text.to_owned(),
            at: Instant::now(),
            error,
        });
    }

    pub fn set_page(&mut self, page: Page) {
        self.page = page;
    }

    pub fn add_root_dialog(&mut self, ctx: &egui::Context) {
        let Some(dir) = rfd::FileDialog::new()
            .set_title(self.t("选择要扫描的项目目录"))
            .pick_folder()
        else {
            return;
        };
        if self.cfg.roots.contains(&dir) {
            self.toast(self.t("该目录已在扫描列表中"), true);
            return;
        }
        self.cfg.roots.push(dir);
        self.cfg.save();
        if self.scan.is_some() {
            self.toast(
                self.t("已添加目录，当前扫描结束后请再点「重新扫描」"),
                false,
            );
        } else {
            self.start_scan(ctx);
        }
    }

    /// 顶部「开始扫描」：没有目录时先让用户选目录。
    fn scan_or_add_root(&mut self, ctx: &egui::Context) {
        if self.cfg.roots.is_empty() {
            self.add_root_dialog(ctx);
        } else {
            self.start_scan(ctx);
        }
    }

    pub fn add_whitelist_path(&mut self, path: PathBuf) {
        if path.as_os_str().is_empty() {
            return;
        }
        if self.cfg.whitelist.contains(&path) {
            self.toast(self.t("该路径已在白名单中"), true);
            return;
        }
        self.cfg.whitelist.push(path);
        self.cfg.save();
        self.toast(self.t("已加入白名单，重新扫描后生效"), false);
    }

    // ---------------------------------------------------------- 界面

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        let ctx = ui.ctx().clone();
        egui::Panel::top("cf_topbar")
            .exact_size(62.0)
            .frame(
                Frame::new()
                    .fill(p.panel)
                    .inner_margin(Margin::symmetric(22, 0)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new(self.page.title(p.lang))
                            .size(16.0)
                            .strong()
                            .color(p.text),
                    );
                    ui.add_space(6.0);
                    let scanning = self.is_scanning();
                    let roots = self.cfg.roots.len();
                    let label = if scanning {
                        t(p.lang, "扫描进行中…").to_owned()
                    } else if roots == 0 {
                        t(p.lang, "尚未设置扫描目录").to_owned()
                    } else {
                        crate::i18n::fmt(
                            p.lang,
                            "{0} 个扫描目录 · {1} 个项目",
                            &[&roots, &self.projects.len()],
                        )
                    };
                    ui.label(RichText::new(label).size(11.5).color(p.faint));

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // 主操作放在最右侧
                        match self.page {
                            Page::Artifacts => {
                                let (count, size) = self.selected();
                                let label = if count == 0 {
                                    t(p.lang, "清理产物").to_owned()
                                } else {
                                    crate::i18n::fmt(
                                        p.lang,
                                        "清理 {0} 项 · {1}",
                                        &[&count, &human_size(size)],
                                    )
                                };
                                if theme::danger_button(ui, &p, &label, count > 0).clicked() {
                                    self.request_clean();
                                }
                                ui.add_space(4.0);
                                if theme::ghost_button(ui, &p, t(p.lang, "全选")).clicked() {
                                    self.select_all(true);
                                }
                                if theme::ghost_button(ui, &p, t(p.lang, "清空勾选")).clicked()
                                {
                                    self.select_all(false);
                                }
                                ui.add_space(4.0);
                                theme::vline(ui, &p);
                            }
                            Page::Whitelist
                                if theme::primary_button(ui, &p, t(p.lang, "＋ 添加文件夹"))
                                    .clicked() =>
                            {
                                if let Some(dir) = rfd::FileDialog::new()
                                    .set_title(t(p.lang, "选择要保护的目录"))
                                    .pick_folder()
                                {
                                    self.add_whitelist_path(dir);
                                }
                            }
                            _ => {}
                        }

                        if self.page == Page::Artifacts || self.page == Page::Whitelist {
                            ui.add_space(6.0);
                        }

                        if theme::ghost_button(ui, &p, t(p.lang, "＋ 目录")).clicked() {
                            self.add_root_dialog(&ctx);
                        }
                        ui.add_space(2.0);
                        if scanning {
                            if theme::ghost_button(ui, &p, t(p.lang, "取消")).clicked() {
                                self.cancel_scan();
                            }
                            let prog = self.progress();
                            let text = match &prog {
                                Some(pr) => {
                                    let dirs = pr.dirs.load(std::sync::atomic::Ordering::Relaxed);
                                    let arts =
                                        pr.artifacts.load(std::sync::atomic::Ordering::Relaxed);
                                    crate::i18n::fmt(
                                        p.lang,
                                        "{0} · {1} 目录 · {2} 产物",
                                        &[&t(p.lang, &pr.phase()), &dirs, &arts],
                                    )
                                }
                                None => String::new(),
                            };
                            ui.label(RichText::new(text).size(11.5).color(p.accent));
                        } else {
                            let label = if self.artifacts.is_empty() {
                                t(p.lang, "开始扫描")
                            } else {
                                t(p.lang, "重新扫描")
                            };
                            if theme::ghost_button(ui, &p, label).clicked() {
                                self.scan_or_add_root(&ctx);
                            }
                        }
                    });
                });
            });
    }

    fn side_panel(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        egui::Panel::left("cf_nav")
            .exact_size(238.0)
            .resizable(false)
            .frame(Frame::new().fill(p.panel).inner_margin(Margin {
                left: 14,
                right: 14,
                top: 18,
                bottom: 14,
            }))
            .show(ui, |ui| {
                // 品牌
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::hover());
                    let g = ui.painter();
                    g.rect_filled(rect, CornerRadius::same(10), p.accent);
                    g.rect_filled(
                        egui::Rect::from_min_size(
                            rect.min + Vec2::new(0.0, rect.height() * 0.55),
                            Vec2::new(rect.width(), rect.height() * 0.45),
                        ),
                        CornerRadius {
                            nw: 0,
                            ne: 0,
                            sw: 10,
                            se: 10,
                        },
                        theme::alpha(Color32::WHITE, 0.16),
                    );
                    g.text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "CD",
                        egui::FontId::proportional(15.0),
                        Color32::WHITE,
                    );
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("CleanDevs").size(15.0).strong().color(p.text));
                        ui.label(
                            RichText::new(t(p.lang, "扫描清理 · 依赖管家"))
                                .size(10.0)
                                .color(p.faint),
                        );
                    });
                });
                ui.add_space(18.0);
                ui.label(RichText::new(t(p.lang, "工作区")).size(10.5).color(p.faint));
                ui.add_space(4.0);

                for page in Page::ALL {
                    if self.nav_item(ui, page) {
                        self.page = page;
                    }
                }

                ui.add_space(10.0);
                theme::hline(ui, &p);
                ui.add_space(10.0);

                // 汇总
                let total = self.total_artifact_size();
                ui.label(
                    RichText::new(t(p.lang, "本次扫描"))
                        .size(10.5)
                        .color(p.faint),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(human_size(total))
                        .size(20.0)
                        .strong()
                        .color(p.text),
                );
                ui.label(
                    RichText::new(crate::i18n::fmt(
                        p.lang,
                        "{0} 个产物目录 · {1} 个项目",
                        &[&self.artifacts.len(), &self.projects.len()],
                    ))
                    .size(11.0)
                    .color(p.muted),
                );
                ui.add_space(6.0);
                let (_, sel) = self.selected();
                theme::progress_bar(
                    ui,
                    &p,
                    if total > 0 {
                        sel as f32 / total as f32
                    } else {
                        0.0
                    },
                    p.accent,
                    5.0,
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(crate::i18n::fmt(p.lang, "已勾选 {0}", &[&human_size(sel)]))
                        .size(10.5)
                        .color(p.faint),
                );

                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.label(
                        RichText::new(concat!("v", env!("CARGO_PKG_VERSION"), " · egui 0.37"))
                            .size(10.0)
                            .color(p.faint),
                    );
                    if !self.cfg.whitelist.is_empty() {
                        ui.label(
                            RichText::new(crate::i18n::fmt(
                                p.lang,
                                "白名单 {0} 个目录",
                                &[&self.cfg.whitelist.len()],
                            ))
                            .size(10.0)
                            .color(p.faint),
                        );
                    }
                    ui.add_space(2.0);
                });
            });
    }

    fn nav_item(&mut self, ui: &mut egui::Ui, page: Page) -> bool {
        let p = self.pal;
        let active = self.page == page;
        let height = 38.0;
        let width = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::click());
        let hovered = resp.hovered();
        let bg = if active {
            p.accent_soft
        } else if hovered {
            p.card_soft
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, CornerRadius::same(10), bg);
        if active {
            let bar = egui::Rect::from_min_size(
                rect.min + Vec2::new(0.0, 9.0),
                Vec2::new(3.0, height - 18.0),
            );
            ui.painter()
                .rect_filled(bar, CornerRadius::same(2), p.accent);
        }
        let icon_rect = egui::Rect::from_min_size(
            rect.min + Vec2::new(14.0, (height - 16.0) / 2.0),
            Vec2::splat(16.0),
        );
        let color = if active { p.accent } else { p.muted };
        theme::paint_icon(ui.painter(), icon_rect, page.icon(), color);
        ui.painter().text(
            rect.min + Vec2::new(42.0, height / 2.0),
            egui::Align2::LEFT_CENTER,
            page.title(p.lang),
            egui::FontId::proportional(13.0),
            if active { p.accent } else { p.text },
        );

        let badge = match page {
            Page::Artifacts => Some(self.artifacts.len()),
            Page::Deps => Some(self.stores.len()),
            Page::Whitelist => Some(self.cfg.whitelist.len()),
            _ => None,
        };
        if let Some(n) = badge {
            if n > 0 {
                let text = n.to_string();
                let galley =
                    ui.painter()
                        .layout_no_wrap(text, egui::FontId::proportional(10.5), p.faint);
                let pos = egui::Pos2::new(
                    rect.max.x - 14.0 - galley.size().x,
                    rect.center().y - galley.size().y * 0.5,
                );
                ui.painter().galley(pos, galley, p.faint);
            }
        }

        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        egui::Panel::bottom("cf_status")
            .exact_size(30.0)
            .frame(
                Frame::new()
                    .fill(p.panel)
                    .inner_margin(Margin::symmetric(20, 0)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let (text, color) = if let Some(pr) = self.progress() {
                        (
                            {
                                let dirs = pr.dirs.load(std::sync::atomic::Ordering::Relaxed);
                                let files = pr.files.load(std::sync::atomic::Ordering::Relaxed);
                                let arts = pr.artifacts.load(std::sync::atomic::Ordering::Relaxed);
                                crate::i18n::fmt(
                                    p.lang,
                                    "{0} · {1} 个目录 · {2} 个文件 · {3} 个产物",
                                    &[&t(p.lang, &pr.phase()), &dirs, &files, &arts],
                                )
                            },
                            p.accent,
                        )
                    } else if !self.scan_note.is_empty() {
                        (self.scan_note.clone(), p.muted)
                    } else if let Some(t) = self.last_scan {
                        (
                            {
                                let secs = format!("{:.1}", self.scan_elapsed);
                                crate::i18n::fmt(
                                    p.lang,
                                    "上次扫描 {0} · 用时 {1}s · {2} 个产物目录",
                                    &[
                                        &crate::model::ago_text(p.lang, Some(t)),
                                        &secs,
                                        &self.artifacts.len(),
                                    ],
                                )
                            },
                            p.muted,
                        )
                    } else if self.cfg.roots.is_empty() {
                        (t(p.lang, "就绪 · 先添加扫描目录").to_owned(), p.muted)
                    } else {
                        (t(p.lang, "就绪 · 点击「开始扫描」").to_owned(), p.muted)
                    };
                    theme::dot(ui, color, 3.0);
                    ui.label(RichText::new(text).size(11.0).color(p.muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(t(p.lang, "回收站模式可恢复 · 永久删除请谨慎"))
                                .size(10.5)
                                .color(p.faint),
                        );
                    });
                });
            });
    }

    fn confirm_dialog(&mut self, ctx: &egui::Context) {
        let Some(confirm) = &self.confirm else { return };
        let p = self.pal;
        let mut accept = false;
        let mut cancel = false;
        let title = confirm.title.clone();
        let lines = confirm.lines.clone();
        let warning = confirm.warning.clone();
        let accept_label = confirm.accept_label.clone();

        egui::Window::new("cf_confirm")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                Frame::new()
                    .fill(p.card)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(Margin::same(22))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 12],
                        blur: 36,
                        spread: 0,
                        color: theme::alpha(Color32::BLACK, 0.28),
                    }),
            )
            .show(ctx, |ui| {
                ui.set_width(420.0);
                ui.horizontal(|ui| {
                    theme::icon_tile(ui, &p, "!", p.danger, 30.0);
                    ui.add_space(2.0);
                    ui.label(RichText::new(title).size(15.0).strong().color(p.text));
                });
                ui.add_space(10.0);
                for line in &lines {
                    ui.label(RichText::new(line).size(12.0).color(p.muted));
                    ui.add_space(2.0);
                }
                if !warning.is_empty() {
                    ui.add_space(6.0);
                    Frame::new()
                        .fill(p.warn_soft)
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.label(RichText::new(warning).size(11.5).color(p.warn));
                        });
                }
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::danger_button(ui, &p, &accept_label, true).clicked() {
                            accept = true;
                        }
                        ui.add_space(6.0);
                        if theme::ghost_button(ui, &p, t(p.lang, "取消")).clicked() {
                            cancel = true;
                        }
                    });
                });
            });

        if accept {
            let action = self.confirm.take().map(|c| c.action);
            if let Some(action) = action {
                match action {
                    ConfirmAction::CleanArtifacts(paths) => self.perform_clean(paths),
                    ConfirmAction::ClearStore(i) => self.perform_clear_store(i),
                    ConfirmAction::DeletePackage(s, pk) => self.perform_delete_package(s, pk),
                    ConfirmAction::RemoveWhitelist(i) => {
                        if i < self.cfg.whitelist.len() {
                            self.cfg.whitelist.remove(i);
                            self.cfg.save();
                            self.toast(self.t("已移出白名单"), false);
                        }
                    }
                }
            }
        } else if cancel {
            self.confirm = None;
        }
    }

    fn toast_layer(&mut self, ctx: &egui::Context) {
        let Some(t) = &self.toast else { return };
        if t.at.elapsed().as_secs_f32() > 5.0 {
            self.toast = None;
            return;
        }
        let p = self.pal;
        let color = if t.error { p.danger } else { p.success };
        let text = t.text.clone();
        egui::Area::new(egui::Id::unique("cf_toast"))
            .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-24.0, -46.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(p.card)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(16, 12))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 0,
                        color: theme::alpha(Color32::BLACK, 0.18),
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            theme::dot(ui, color, 3.5);
                            ui.label(RichText::new(text).size(12.0).color(p.text));
                        });
                    });
            });
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 语言切换（文案即时生效，字体已覆盖中日韩）
        if self.pal.lang != self.cfg.lang {
            self.pal.lang = self.cfg.lang;
        }

        // 主题切换
        if self.pal.dark != self.cfg.theme_dark {
            self.pal = theme::install(ctx, self.cfg.lang, self.cfg.theme_dark);
        }

        self.poll_scan();
        self.poll_dep_scans();

        // 进入依赖页时自动扫描当前仓库
        if self.page == Page::Deps && !self.stores.is_empty() {
            let idx = self.active_store;
            if self
                .stores
                .get(idx)
                .map(|s| s.state == StoreState::Unscanned)
                .unwrap_or(false)
            {
                self.start_dep_scan(ctx, idx);
            }
        }

        if self.scan_requested && self.scan.is_none() {
            self.scan_requested = false;
        }

        // Esc 关闭弹窗
        if self.confirm.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.confirm = None;
        }

        // 扫描中持续刷新进度
        if self.is_scanning() {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

impl App {
    /// 真正的绘制入口，便于在无显示环境下做渲染冒烟测试。
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let p = self.pal;

        self.side_panel(ui);
        self.top_bar(ui);
        self.status_bar(ui);

        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.bg).inner_margin(Margin {
                left: 22,
                right: 22,
                top: 16,
                bottom: 14,
            }))
            .show(ui, |ui| match self.page {
                Page::Overview => views::overview::show(self, ui),
                Page::Artifacts => views::artifacts::show(self, ui),
                Page::Deps => views::deps_view::show(self, ui, &ctx),
                Page::Whitelist => views::whitelist::show(self, ui),
                Page::Settings => views::settings::show(self, ui),
            });

        self.confirm_dialog(&ctx);
        self.toast_layer(&ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deps::{DepPackage, Eco, Layout};
    use crate::model::{Artifact, ArtifactKind, Project};

    fn sample_artifact(name: &str, kind: ArtifactKind, lang: Lang, size: u64) -> Artifact {
        Artifact {
            path: std::path::PathBuf::from(format!("/tmp/cleandevs-demo/proj/{name}")),
            name: name.to_owned(),
            label: kind.label(),
            lang,
            kind,
            project: "demo-project".to_owned(),
            project_path: std::path::PathBuf::from("/tmp/cleandevs-demo/proj"),
            size,
            files: 120,
            modified: Some(std::time::SystemTime::now()),
            checked: name == "target",
            protected: false,
            sized: true,
        }
    }

    fn test_app() -> App {
        let mut app = App::with_config(
            AppConfig::default(),
            theme::palette(crate::i18n::Lang::Zh, true),
        );
        app.artifacts = vec![
            sample_artifact(
                "node_modules",
                ArtifactKind::Deps,
                Lang::Node,
                320 * 1024 * 1024,
            ),
            sample_artifact("target", ArtifactKind::Build, Lang::Java, 96 * 1024 * 1024),
            sample_artifact(
                "__pycache__",
                ArtifactKind::Cache,
                Lang::Python,
                2 * 1024 * 1024,
            ),
            sample_artifact(".venv", ArtifactKind::Env, Lang::Python, 640 * 1024 * 1024),
        ];
        app.projects = vec![Project {
            name: "demo-project".to_owned(),
            path: std::path::PathBuf::from("/tmp/cleandevs-demo/proj"),
            langs: vec![Lang::Node, Lang::Java],
            managers: vec!["npm", "Maven"],
            artifact_count: 4,
            artifact_size: app.artifacts.iter().map(|a| a.size).sum(),
            files: 2400,
            modified: Some(std::time::SystemTime::now()),
        }];
        app.stores = vec![DepStore {
            eco: Eco::Maven,
            label: "Maven 本地仓库".to_owned(),
            path: std::path::PathBuf::from("/tmp/cleandevs-demo/m2"),
            layout: Layout::Versioned,
            packages: vec![DepPackage {
                name: "org.springframework:spring-core".to_owned(),
                version: "6.1.4".to_owned(),
                size: 1_800_000,
                path: std::path::PathBuf::from("/tmp/cleandevs-demo/m2/spring-core"),
                modified: Some(std::time::SystemTime::now()),
            }],
            size: 1_800_000,
            state: StoreState::Ready,
            note: String::new(),
        }];
        app.cfg.whitelist = vec![std::path::PathBuf::from("/tmp/cleandevs-demo/protected")];
        app
    }

    #[test]
    fn renders_every_page_without_panic() {
        let ctx = egui::Context::default();
        let mut app = test_app();
        let pages = [
            Page::Overview,
            Page::Artifacts,
            Page::Deps,
            Page::Whitelist,
            Page::Settings,
        ];
        for _ in 0..2 {
            for page in pages {
                app.page = page;
                let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                    ui.set_min_size(egui::Vec2::new(1280.0, 800.0));
                    app.draw(ui);
                });
                out.textures_delta.clear();
            }
        }
    }

    /// 造一份接近真实使用的数据，用于截图与渲染回归。
    fn demo_app(lang: crate::i18n::Lang) -> App {
        let cfg = AppConfig {
            lang,
            whitelist: vec![std::path::PathBuf::from("/Users/you/work/legacy-monorepo")],
            roots: vec![std::path::PathBuf::from("/Users/you/CodeSpaces")],
            ..AppConfig::default()
        };
        let mut app = App::with_config(cfg, theme::palette(lang, false));

        let rows = [
            (
                "node_modules",
                ArtifactKind::Deps,
                Lang::Node,
                "admin_frontend",
                "npm 依赖目录",
                1_024_000_000u64,
            ),
            (
                "target",
                ArtifactKind::Build,
                Lang::Java,
                "order-service",
                "Maven 构建产物",
                862_000_000,
            ),
            (
                "target",
                ArtifactKind::Build,
                Lang::Rust,
                "edge-agent",
                "Cargo 构建产物",
                401_000_000,
            ),
            (
                ".venv",
                ArtifactKind::Env,
                Lang::Python,
                "vision-lab",
                "uv 虚拟环境（uv sync 可恢复）",
                268_000_000,
            ),
            (
                "dist",
                ArtifactKind::Publish,
                Lang::Node,
                "docs-site",
                "打包输出目录",
                74_000_000,
            ),
            (
                "__pycache__",
                ArtifactKind::Cache,
                Lang::Python,
                "vision-lab",
                "Python 字节码缓存",
                9_400_000,
            ),
            (
                "build",
                ArtifactKind::Build,
                Lang::Go,
                "gateway",
                "Go 构建产物",
                5_200_000,
            ),
        ];
        for (i, (name, kind, lang_, project, label, size)) in rows.iter().enumerate() {
            app.artifacts.push(Artifact {
                path: std::path::PathBuf::from(format!("/Users/you/CodeSpaces/{project}/{name}")),
                name: (*name).to_owned(),
                label,
                lang: *lang_,
                kind: *kind,
                project: (*project).to_owned(),
                project_path: std::path::PathBuf::from(format!("/Users/you/CodeSpaces/{project}")),
                size: *size,
                files: 1200 + i as u64 * 780,
                modified: Some(
                    std::time::SystemTime::now()
                        - std::time::Duration::from_secs(3600 * (i as u64 + 2)),
                ),
                checked: i < 3,
                protected: false,
                sized: true,
            });
        }
        for (name, langs, managers, count, size) in [
            (
                "admin_frontend",
                vec![Lang::Node, Lang::Java],
                vec!["npm", "Maven"],
                2usize,
                1_098_000_000u64,
            ),
            (
                "order-service",
                vec![Lang::Java],
                vec!["Maven"],
                1,
                862_000_000,
            ),
            (
                "edge-agent",
                vec![Lang::Rust],
                vec!["Cargo"],
                1,
                401_000_000,
            ),
            ("vision-lab", vec![Lang::Python], vec!["uv"], 2, 277_400_000),
            ("gateway", vec![Lang::Go], vec!["go mod"], 1, 5_200_000),
        ] {
            app.projects.push(Project {
                name: name.to_owned(),
                path: std::path::PathBuf::from(format!("/Users/you/CodeSpaces/{name}")),
                langs,
                managers,
                artifact_count: count,
                artifact_size: size,
                files: 4200,
                modified: Some(std::time::SystemTime::now() - std::time::Duration::from_secs(7200)),
            });
        }

        app.artifacts.sort_by_key(|x| std::cmp::Reverse(x.size));
        let mut maven = DepStore {
            eco: Eco::Maven,
            label: "Maven 本地仓库".to_owned(),
            path: std::path::PathBuf::from("/Users/you/.m2/repository"),
            layout: Layout::Versioned,
            packages: vec![
                DepPackage {
                    name: "org.springframework:spring-core".to_owned(),
                    version: "6.1.4".to_owned(),
                    size: 18_400_000,
                    path: std::path::PathBuf::from(
                        "/Users/you/.m2/repository/org/springframework/spring-core/6.1.4",
                    ),
                    modified: Some(std::time::SystemTime::now()),
                },
                DepPackage {
                    name: "com.fasterxml.jackson.core:jackson-databind".to_owned(),
                    version: "2.17.0".to_owned(),
                    size: 16_100_000,
                    path: std::path::PathBuf::from(
                        "/Users/you/.m2/repository/com/fasterxml/jackson",
                    ),
                    modified: Some(std::time::SystemTime::now()),
                },
                DepPackage {
                    name: "org.apache.commons:commons-lang3".to_owned(),
                    version: "3.14.0".to_owned(),
                    size: 5_800_000,
                    path: std::path::PathBuf::from("/Users/you/.m2/repository/org/apache/commons"),
                    modified: Some(std::time::SystemTime::now()),
                },
            ],
            size: 40_300_000,
            state: StoreState::Ready,
            note: "jar / pom 归档".to_owned(),
        };
        maven.packages.sort_by_key(|x| std::cmp::Reverse(x.size));
        let uv = DepStore {
            eco: Eco::Uv,
            label: "uv 包缓存".to_owned(),
            path: std::path::PathBuf::from("/Users/you/.cache/uv"),
            layout: Layout::UvCache,
            packages: vec![
                DepPackage {
                    name: "torch".to_owned(),
                    version: "2.9.1".to_owned(),
                    size: 329_000_000,
                    path: std::path::PathBuf::from("/Users/you/.cache/uv/wheels-v6/pypi/torch"),
                    modified: Some(std::time::SystemTime::now()),
                },
                DepPackage {
                    name: "numpy".to_owned(),
                    version: "2.1.0".to_owned(),
                    size: 18_700_000,
                    path: std::path::PathBuf::from("/Users/you/.cache/uv/wheels-v6/pypi/numpy"),
                    modified: Some(std::time::SystemTime::now()),
                },
                DepPackage {
                    name: "fastapi".to_owned(),
                    version: "0.115.0".to_owned(),
                    size: 780_000,
                    path: std::path::PathBuf::from("/Users/you/.cache/uv/wheels-v6/pypi/fastapi"),
                    modified: Some(std::time::SystemTime::now()),
                },
            ],
            size: 348_480_000,
            state: StoreState::Ready,
            note: "wheels / archive / sdists 等缓存桶".to_owned(),
        };
        app.stores = vec![maven, uv];
        app.last_scan = Some(std::time::SystemTime::now());
        app.scan_elapsed = 7.3;
        app
    }

    /// 用 egui 的离屏 wgpu 渲染真实界面，产出文档用 PNG。
    #[test]
    fn render_doc_screenshots() {
        use egui_kittest::Harness;

        let out = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/screenshots"));
        std::fs::create_dir_all(out).unwrap();

        let shots = [
            (Page::Overview, "overview"),
            (Page::Artifacts, "scan-clean"),
            (Page::Deps, "dependencies"),
            (Page::Whitelist, "whitelist"),
            (Page::Settings, "settings"),
        ];

        for lang in crate::i18n::Lang::ALL {
            // 中文/英文出全套页面，韩文/日文各出一页验证字形覆盖
            let pages: Vec<(Page, &str)> =
                if matches!(lang, crate::i18n::Lang::Zh | crate::i18n::Lang::En) {
                    shots.to_vec()
                } else {
                    vec![(Page::Overview, "overview")]
                };
            for (page, name) in pages {
                let mut app = demo_app(lang);
                app.page = page;
                let mut harness = Harness::builder()
                    .with_size(egui::Vec2::new(1440.0, 920.0))
                    .wgpu()
                    .with_accessibility_check(false)
                    .with_context_setup(move |ctx| {
                        theme::install(ctx, lang, false);
                    })
                    .build_ui(|ui| app.draw(ui));
                harness.run();
                harness.run();
                let image = harness
                    .render()
                    .unwrap_or_else(|e| panic!("render {name}: {e}"));
                let suffix = match lang {
                    crate::i18n::Lang::Zh => "zh",
                    crate::i18n::Lang::En => "en",
                    crate::i18n::Lang::Ko => "ko",
                    crate::i18n::Lang::Ja => "ja",
                };
                let file = out.join(format!("{name}-{suffix}.png"));
                image.save(&file).expect("save png");
            }
        }
    }

    /// 深色主题单独出一张，方便文档展示主题切换。
    #[test]
    fn render_dark_screenshot() {
        use egui_kittest::Harness;
        let out = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/screenshots"));
        std::fs::create_dir_all(out).unwrap();

        for lang in [crate::i18n::Lang::Zh, crate::i18n::Lang::En] {
            let mut app = demo_app(lang);
            app.cfg.theme_dark = true;
            app.pal = theme::palette(lang, true);
            let mut harness = Harness::builder()
                .with_size(egui::Vec2::new(1440.0, 920.0))
                .wgpu()
                .with_accessibility_check(false)
                .with_context_setup(move |ctx| {
                    theme::install(ctx, lang, true);
                })
                .build_ui(|ui| app.draw(ui));
            harness.run();
            harness.run();
            let image = harness.render().expect("render dark");
            let suffix = match lang {
                crate::i18n::Lang::Zh => "zh",
                crate::i18n::Lang::En => "en",
                crate::i18n::Lang::Ko => "ko",
                crate::i18n::Lang::Ja => "ja",
            };
            image
                .save(out.join(format!("overview-{suffix}-dark.png")))
                .expect("save png");
        }
    }

    #[test]
    fn does_not_scan_on_startup() {
        let ctx = egui::Context::default();
        let mut app = App::with_config(
            AppConfig::default(),
            theme::palette(crate::i18n::Lang::Zh, false),
        );
        assert!(app.cfg.roots.is_empty(), "默认不应预置扫描目录");
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_min_size(egui::Vec2::new(1280.0, 800.0));
            app.draw(ui);
        });
        out.textures_delta.clear();
        assert!(!app.is_scanning(), "打开应用不应自动扫描");
        assert!(app.artifacts.is_empty());
    }

    #[test]
    fn confirm_dialog_and_toast_render() {
        let ctx = egui::Context::default();
        let mut app = test_app();
        app.request_clean();
        app.toast("测试提示", false);
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_min_size(egui::Vec2::new(1280.0, 800.0));
            app.draw(ui);
        });
        out.textures_delta.clear();
        assert!(app.confirm.is_some());
    }

    #[test]
    fn single_row_clean_targets_one_artifact() {
        let mut app = test_app();
        app.request_clean_one(1);
        let confirm = app.confirm.take().expect("should open a confirm dialog");
        match confirm.action {
            ConfirmAction::CleanArtifacts(paths) => {
                assert_eq!(paths.len(), 1, "只有选中的那一条");
                assert_eq!(paths[0], app.artifacts[1].path);
            }
            _ => panic!("unexpected confirm action"),
        }

        app.artifacts[0].protected = true;
        app.request_clean_one(0);
        assert!(app.confirm.is_none(), "白名单条目不应弹出确认框");
        assert!(app.toast.as_ref().is_some_and(|t| t.error));

        // 越界索引不应 panic
        app.request_clean_one(99);
        assert!(app.confirm.is_none());
    }

    #[test]
    fn selection_helpers_respect_whitelist() {
        let mut app = test_app();
        app.artifacts[0].protected = true;
        app.artifacts[0].checked = true;
        app.select_all(true);
        assert!(
            !app.artifacts[0].checked,
            "protected items must not be selected"
        );
        let (count, _) = app.selected();
        assert_eq!(count, 3);
        app.invert_selection();
        assert!(!app.artifacts[0].checked && !app.artifacts[1].checked);
        app.select_all(false);
        assert_eq!(app.selected().0, 0);
    }
}
