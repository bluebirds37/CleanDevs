//! 应用状态与主框架（侧边导航 / 顶栏 / 状态栏 / 弹窗）。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui;
use egui::{Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke, Vec2};

use crate::anim::{self, Tween};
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
    /// 为 Some 时弹窗内提供「回收站 / 永久删除」切换，仅作用于本次操作
    pub mode: Option<DeleteMode>,
    /// 弹窗出现的时刻，用于淡入动画
    pub at: Instant,
}

impl Confirm {
    pub fn new(
        title: String,
        lines: Vec<String>,
        warning: String,
        accept_label: String,
        action: ConfirmAction,
    ) -> Self {
        Self {
            title,
            lines,
            warning,
            accept_label,
            action,
            mode: None,
            at: Instant::now(),
        }
    }

    /// 允许在弹窗里临时切换删除方式。
    pub fn with_mode(mut self, mode: DeleteMode) -> Self {
        self.mode = Some(mode);
        self
    }

    /// 本次操作最终采用的删除方式：弹窗里选过就用选的，否则回退到全局设置。
    pub fn effective_mode(&self, fallback: DeleteMode) -> DeleteMode {
        self.mode.unwrap_or(fallback)
    }
}

pub struct Toast {
    pub text: String,
    pub at: Instant,
    pub error: bool,
}

/// 扫描清理列表的缓存视图：筛选 / 排序 / 分类计数只算一次，
/// 滚动、悬停、补间动画期间都不再重复遍历全部产物。
#[derive(Clone, Default)]
pub struct ArtifactView {
    pub indices: Arc<Vec<usize>>,
    pub kind_counts: Vec<(ArtifactKind, usize)>,
    pub lang_counts: Vec<(Lang, usize)>,
    /// 当前结果里的最大体积，用于体积列的比例条
    pub max_size: u64,
    pub total_size: u64,
    pub protected: usize,
}

impl ArtifactView {
    pub fn len(&self) -> usize {
        self.indices.len()
    }

    pub fn kind_count(&self, kind: ArtifactKind) -> usize {
        self.kind_counts
            .iter()
            .find(|(k, _)| *k == kind)
            .map_or(0, |(_, n)| *n)
    }

    pub fn lang_count(&self, lang: Lang) -> usize {
        self.lang_counts
            .iter()
            .find(|(l, _)| *l == lang)
            .map_or(0, |(_, n)| *n)
    }
}

/// 列表缓存的键：只包含会影响结果的筛选条件，输入框每敲一个字才会重算。
#[derive(Clone, PartialEq)]
struct ViewKey {
    query: String,
    kind: Option<ArtifactKind>,
    lang: Option<Lang>,
    only_checked: bool,
    min_size: u64,
    sort_recent: bool,
}

/// 依赖库包列表缓存：(仓库下标, 关键词, 是否按体积, 数据版本, 索引)
type DepViewCache = (usize, String, bool, u64, Arc<Vec<usize>>);

fn build_view(artifacts: &[Artifact], key: &ViewKey) -> ArtifactView {
    let mut kind_counts: Vec<(ArtifactKind, usize)> =
        ArtifactKind::ALL.iter().map(|k| (*k, 0)).collect();
    let mut lang_counts: Vec<(Lang, usize)> = Lang::ALL.iter().map(|l| (*l, 0)).collect();
    let mut total_size = 0u64;
    let mut protected = 0usize;
    for a in artifacts {
        if let Some(slot) = kind_counts.iter_mut().find(|(k, _)| *k == a.kind) {
            slot.1 += 1;
        }
        if let Some(slot) = lang_counts.iter_mut().find(|(l, _)| *l == a.lang) {
            slot.1 += 1;
        }
        total_size += a.size;
        protected += usize::from(a.protected);
    }

    let mut indices: Vec<usize> = Vec::with_capacity(artifacts.len());
    let mut max_size = 0u64;
    for (i, a) in artifacts.iter().enumerate() {
        if let Some(kind) = key.kind {
            if a.kind != kind {
                continue;
            }
        }
        if let Some(lang) = key.lang {
            if a.lang != lang {
                continue;
            }
        }
        if key.only_checked && !a.checked {
            continue;
        }
        if a.size < key.min_size {
            continue;
        }
        if !key.query.is_empty() {
            let hit = a.name.to_lowercase().contains(&key.query)
                || a.project.to_lowercase().contains(&key.query)
                || a.path.to_string_lossy().to_lowercase().contains(&key.query);
            if !hit {
                continue;
            }
        }
        indices.push(i);
        max_size = max_size.max(a.size);
    }

    if key.sort_recent {
        indices.sort_by(|a, b| artifacts[*b].modified.cmp(&artifacts[*a].modified));
    } else {
        indices.sort_by_key(|i| std::cmp::Reverse(artifacts[*i].size));
    }

    ArtifactView {
        indices: Arc::new(indices),
        kind_counts,
        lang_counts,
        max_size,
        total_size,
        protected,
    }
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

    /// 正在执行的清理任务（完成后清空）
    pub clean_job: Option<clean::CleanHandle>,
    /// 清理结果，用于浮层的「完成」状态
    pub clean_done: Option<clean::CleanSummary>,
    clean_started: Option<Instant>,
    clean_done_at: Option<Instant>,
    /// 进度条的显示值（缓动逼近真实进度）
    clean_frac: Tween,

    /// 页面切换进度 0..1，驱动淡入上移
    page_t: f32,
    /// 数字滚动等动画的补间值，键名在各视图里固定
    counters: HashMap<&'static str, Tween>,
    top_rect: Option<egui::Rect>,

    scan_requested: bool,

    /// 产物数据版本号：扫描 / 清理 / 勾选后自增，让列表缓存失效
    artifacts_rev: u64,
    view_key: Option<ViewKey>,
    view_rev: u64,
    view: ArtifactView,
    /// 列表因筛选变化而重排的时刻，用于入场淡入
    list_anim: Instant,

    /// 依赖库包列表的缓存：键是 (仓库, 关键词, 排序) + 数据版本
    dep_view: Option<DepViewCache>,
    dep_rev: u64,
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
            clean_job: None,
            clean_done: None,
            clean_started: None,
            clean_done_at: None,
            clean_frac: Tween::new(0.0),
            page_t: 1.0,
            counters: HashMap::new(),
            top_rect: None,
            scan_requested: false,
            artifacts_rev: 1,
            view_key: None,
            view_rev: 0,
            view: ArtifactView::default(),
            list_anim: Instant::now() - Duration::from_secs(10),
            dep_view: None,
            dep_rev: 1,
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
        self.bump_artifacts();
        self.scan_elapsed = result.elapsed;
        self.scan = None;
        self.scan_requested = false;
        // 新结果让统计数字从 0 滚动到目标值
        self.counters.clear();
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
        self.bump_artifacts();
    }

    pub fn invert_selection(&mut self) {
        for a in &mut self.artifacts {
            if a.selectable() {
                a.checked = !a.checked;
            }
        }
        self.bump_artifacts();
    }

    pub fn total_artifact_size(&self) -> u64 {
        self.artifacts.iter().map(|a| a.size).sum()
    }

    /// 产物数据变了（扫描、清理、勾选）。列表缓存据此失效。
    pub fn bump_artifacts(&mut self) {
        self.artifacts_rev = self.artifacts_rev.wrapping_add(1);
    }

    /// 当前筛选 / 排序下的可见行（带缓存）。返回 `Arc`，视图里可以继续可变借用 `App`。
    pub fn view(&mut self) -> ArtifactView {
        let key = ViewKey {
            query: self.q_artifact.trim().to_lowercase(),
            kind: self.kind_filter,
            lang: self.lang_filter,
            only_checked: self.only_checked,
            min_size: self.min_size,
            sort_recent: self.sort_recent,
        };
        let stale = match &self.view_key {
            Some(cached) => *cached != key || self.view_rev != self.artifacts_rev,
            None => true,
        };
        if !stale {
            return self.view.clone();
        }
        // 只有筛选条件变了才重新播放入场动画；勾选、清理只换内容不重放
        let filter_changed = self.view_key.as_ref().is_some_and(|cached| *cached != key);
        self.view = build_view(&self.artifacts, &key);
        self.view_key = Some(key);
        self.view_rev = self.artifacts_rev;
        if filter_changed {
            self.list_anim = Instant::now();
        }
        self.view.clone()
    }

    /// 列表入场动画的进度（0..1），`stagger` 是行在可视区内的序号。
    pub fn list_appear(&self, stagger: usize) -> f32 {
        let elapsed = self.list_anim.elapsed().as_secs_f32();
        let delay = (stagger.min(14) as f32) * 0.012;
        anim::ease_out_cubic((elapsed - delay) / 0.22)
    }

    /// 依赖库包列表（筛选 + 排序）带缓存，避免每帧对上千个包重排。
    pub fn dep_indices(&mut self) -> Arc<Vec<usize>> {
        let store_idx = self.active_store.min(self.stores.len().saturating_sub(1));
        let query = self.q_dep.trim().to_lowercase();
        let by_size = self.dep_sort_size;
        let fresh = match &self.dep_view {
            Some((i, q, s, rev, _)) => {
                *i == store_idx && *q == query && *s == by_size && *rev == self.dep_rev
            }
            None => false,
        };
        if fresh {
            return self.dep_view.as_ref().expect("checked above").4.clone();
        }

        let mut list: Vec<usize> = Vec::new();
        if let Some(store) = self.stores.get(store_idx) {
            for (i, pkg) in store.packages.iter().enumerate() {
                if !query.is_empty()
                    && !pkg.name.to_lowercase().contains(&query)
                    && !pkg.version.to_lowercase().contains(&query)
                {
                    continue;
                }
                list.push(i);
            }
            let pkgs = &store.packages;
            if by_size {
                list.sort_by_key(|i| std::cmp::Reverse(pkgs[*i].size));
            } else {
                list.sort_by(|a, b| pkgs[*a].name.cmp(&pkgs[*b].name));
            }
        }

        let out = Arc::new(list);
        self.dep_view = Some((store_idx, query, by_size, self.dep_rev, out.clone()));
        out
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
        let confirm = Confirm::new(
            self.t("确认清理产物").to_owned(),
            vec![
                crate::i18n::fmt(
                    self.cfg.lang,
                    "将删除 {0} 个目录，预计释放 {1}",
                    &[&count, &human_size(size)],
                ),
                self.t("白名单内的目录不会出现在勾选范围内。").to_owned(),
            ],
            String::new(),
            self.t("开始清理").to_owned(),
            ConfirmAction::CleanArtifacts(selected),
        )
        .with_mode(self.cfg.delete_mode);
        self.confirm = Some(confirm);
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
        let confirm = Confirm::new(
            self.t("确认清理产物").to_owned(),
            vec![
                crate::i18n::fmt(self.cfg.lang, "目录：{0}", &[&shown]),
                crate::i18n::fmt(
                    self.cfg.lang,
                    "将删除 {0} 个目录，预计释放 {1}",
                    &[&1usize, &human_size(size)],
                ),
            ],
            String::new(),
            self.t("开始清理").to_owned(),
            ConfirmAction::CleanArtifacts(vec![path]),
        )
        .with_mode(self.cfg.delete_mode);
        self.confirm = Some(confirm);
    }

    /// 把待清理目标交给后台线程逐条删除，界面用进度浮层展示。
    fn perform_clean(&mut self, paths: Vec<PathBuf>, mode: DeleteMode, ctx: &egui::Context) {
        let lang = self.cfg.lang;
        let items: Vec<clean::CleanItem> = paths
            .into_iter()
            .map(|path| {
                let size = self
                    .artifacts
                    .iter()
                    .find(|a| a.path == path)
                    .map(|a| a.size)
                    .unwrap_or(0);
                clean::CleanItem {
                    label: scan::display_path(&path),
                    path,
                    size,
                }
            })
            .collect();
        if items.is_empty() {
            return;
        }
        self.clean_frac.set(0.0);
        self.clean_done = None;
        self.clean_done_at = None;
        self.clean_started = Some(Instant::now());
        self.clean_job = Some(clean::start(items, mode, lang, ctx.clone()));
        ctx.request_repaint();
    }

    pub fn is_cleaning(&self) -> bool {
        self.clean_job.is_some()
    }

    fn poll_clean(&mut self) {
        let Some(handle) = &self.clean_job else {
            return;
        };
        let Some(summary) = handle.poll() else { return };
        self.clean_job = None;
        self.refresh_after_clean();
        self.clean_done_at = Some(Instant::now());
        self.clean_done = Some(summary);
    }

    /// 清理结束后同步内存数据：移除已消失的产物、重算项目统计、依赖库回到未扫描。
    fn refresh_after_clean(&mut self) {
        self.artifacts.retain(|a| a.path.exists());
        self.bump_artifacts();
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
        self.stores = deps::discover();
        let ready: Vec<bool> = self.stores.iter().map(|s| s.is_ready()).collect();
        for (s, was) in self.stores.iter_mut().zip(ready) {
            if was {
                s.state = StoreState::Unscanned;
            }
        }
    }

    /// 收起进度浮层并给出结果提示。
    fn dismiss_clean_overlay(&mut self) {
        let Some(summary) = self.clean_done.take() else {
            return;
        };
        self.clean_done_at = None;
        self.clean_started = None;
        let lang = self.cfg.lang;
        let msg = if summary.cancelled {
            crate::i18n::fmt(
                lang,
                "清理已取消：已处理 {0} 个，释放 {1}",
                &[&(summary.ok), &human_size(summary.freed)],
            )
        } else if summary.failed.is_empty() {
            crate::i18n::fmt(
                lang,
                "清理完成：{0} 个目录，释放 {1}",
                &[&summary.ok, &human_size(summary.freed)],
            )
        } else {
            let first = summary.failed.first().cloned().unwrap_or_default();
            crate::i18n::fmt(
                lang,
                "清理了 {0} 个，{1} 个失败：{2}",
                &[&summary.ok, &summary.failed.len(), &first],
            )
        };
        self.toast(&msg, summary.cancelled || !summary.failed.is_empty());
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
                        self.dep_rev = self.dep_rev.wrapping_add(1);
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
        let confirm = Confirm::new(
            self.t("确认清空依赖库").to_owned(),
            vec![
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
            ],
            self.t("清空后依赖需要重新下载（npm install / mvn 构建 / go mod download）。")
                .to_owned(),
            self.t("清空依赖库").to_owned(),
            ConfirmAction::ClearStore(idx),
        )
        .with_mode(self.cfg.delete_mode);
        self.confirm = Some(confirm);
    }

    pub fn request_delete_package(&mut self, store_idx: usize, pkg_idx: usize) {
        let Some(store) = self.stores.get(store_idx) else {
            return;
        };
        let Some(pkg) = store.packages.get(pkg_idx) else {
            return;
        };
        let confirm = Confirm::new(
            self.t("删除依赖包").to_owned(),
            vec![
                crate::i18n::fmt(self.cfg.lang, "包名：{0} {1}", &[&pkg.name, &pkg.version]),
                crate::i18n::fmt(self.cfg.lang, "体积：{0}", &[&human_size(pkg.size)]),
                crate::i18n::fmt(self.cfg.lang, "路径：{0}", &[&pkg.path.display()]),
            ],
            String::new(),
            self.t("删除").to_owned(),
            ConfirmAction::DeletePackage(store_idx, pkg_idx),
        );
        self.confirm = Some(confirm);
    }

    fn perform_clear_store(&mut self, idx: usize, mode: DeleteMode) {
        let Some(store) = self.stores.get_mut(idx) else {
            return;
        };
        let path = store.path.clone();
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
        if self.page != page {
            self.page = page;
            // 重置页面淡入进度，切页时内容有个轻微的浮现过程
            self.page_t = 0.0;
        }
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
        let panel = egui::Panel::top("cf_topbar")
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
                    let cleaning = self.is_cleaning();
                    let roots = self.cfg.roots.len();
                    if scanning || cleaning {
                        theme::spinner_ui(ui, 12.0, p.accent);
                        ui.add_space(2.0);
                    }
                    let label = if let Some(job) = &self.clean_job {
                        crate::i18n::fmt(
                            p.lang,
                            "清理中 {0}/{1} · 释放 {2}",
                            &[
                                &job.progress.done(),
                                &job.progress.total(),
                                &human_size(job.progress.freed()),
                            ],
                        )
                    } else if scanning {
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
                    ui.label(
                        RichText::new(label)
                            .size(11.5)
                            .color(if scanning || cleaning {
                                p.accent
                            } else {
                                p.faint
                            }),
                    );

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
        self.top_rect = Some(panel.response.rect);
    }

    /// 顶栏下沿的活动指示条：扫描 / 清理进行时显示流动高光与真实进度。
    fn activity_strip(&mut self, ui: &mut egui::Ui) {
        let busy = self.is_scanning() || self.is_cleaning();
        if !busy {
            return;
        }
        let Some(top) = self.top_rect else { return };
        let ctx = ui.ctx().clone();
        let p = self.pal;
        let y = top.max.y - 1.0;
        let line = egui::Rect::from_min_max(
            egui::Pos2::new(top.min.x, y),
            egui::Pos2::new(top.max.x, y + 2.0),
        );
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Middle,
            egui::Id::unique("cf_activity_strip"),
        ));
        let frac = match &self.clean_job {
            Some(job) => job.progress.frac(),
            None => self
                .progress()
                .map(|pr| {
                    (pr.dirs.load(std::sync::atomic::Ordering::Relaxed) as f32 / 900.0).min(0.95)
                })
                .unwrap_or(0.04),
        }
        .clamp(0.01, 1.0);
        painter.rect_filled(line, 0, theme::alpha(p.accent, 0.16));
        painter.rect_filled(
            egui::Rect::from_min_size(line.min, Vec2::new(line.width() * frac, line.height())),
            0,
            p.accent,
        );
        // 流动高光
        let phase = anim::time(&ctx);
        let band = 110.0;
        let x = (phase * 460.0).rem_euclid(line.width() + band) - band;
        let seg = egui::Rect::from_min_size(
            egui::Pos2::new(line.min.x + x, line.min.y),
            Vec2::new(band, line.height()),
        );
        painter.rect_filled(seg.intersect(line), 0, theme::alpha(Color32::WHITE, 0.5));
        ctx.request_repaint();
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
                    theme::paint_logo(ui, rect);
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
                        self.set_page(page);
                    }
                }

                ui.add_space(10.0);
                theme::hline(ui, &p);
                ui.add_space(10.0);

                // 汇总
                let total = self.total_artifact_size();
                let (_, sel_size) = self.selected();
                let ctx = ui.ctx().clone();
                let total_shown = self.counter("sidebar_total", total as f32, &ctx) as u64;
                let sel_frac = if total > 0 {
                    self.counter("sidebar_sel", sel_size as f32 / total as f32, &ctx)
                } else {
                    0.0
                };
                ui.label(
                    RichText::new(t(p.lang, "本次扫描"))
                        .size(10.5)
                        .color(p.faint),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(human_size(total_shown))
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
                theme::progress_bar(ui, &p, sel_frac, p.accent, 5.0);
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
        let ctx = ui.ctx().clone();
        // 悬停与选中都做缓动：底色渐变、左侧指示条拉伸
        let hover = ctx.animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.14);
        let on = ctx.animate_bool_with_time(resp.id.with("act"), active, 0.20);
        let base = anim::lerp_color(Color32::TRANSPARENT, p.card_soft, hover);
        let bg = anim::lerp_color(base, p.accent_soft, on);
        ui.painter().rect_filled(rect, CornerRadius::same(10), bg);
        if on > 0.01 {
            let full = height - 18.0;
            let bar_h = full * anim::ease_out_cubic(on);
            let bar = egui::Rect::from_min_size(
                rect.min + Vec2::new(0.0, (height - bar_h) / 2.0),
                Vec2::new(3.0, bar_h),
            );
            ui.painter()
                .rect_filled(bar, CornerRadius::same(2), p.accent);
        }
        let icon_rect = egui::Rect::from_min_size(
            rect.min + Vec2::new(14.0, (height - 16.0) / 2.0),
            Vec2::splat(16.0),
        );
        let color = anim::lerp_color(p.muted, p.accent, on);
        theme::paint_icon(ui.painter(), icon_rect, page.icon(), color);
        ui.painter().text(
            rect.min + Vec2::new(42.0, height / 2.0),
            egui::Align2::LEFT_CENTER,
            page.title(p.lang),
            egui::FontId::proportional(13.0),
            anim::lerp_color(p.text, p.accent, on),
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
                    let mut busy = false;
                    let (text, color) = if let Some(job) = &self.clean_job {
                        busy = true;
                        (
                            crate::i18n::fmt(
                                p.lang,
                                "清理中 {0}/{1} · 释放 {2}",
                                &[
                                    &job.progress.done(),
                                    &job.progress.total(),
                                    &human_size(job.progress.freed()),
                                ],
                            ),
                            p.accent,
                        )
                    } else if let Some(pr) = self.progress() {
                        busy = true;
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
                    // 有任务在跑时用呼吸光点，静止时用普通圆点
                    if busy {
                        theme::pulse_dot(ui, color, 3.0);
                    } else {
                        theme::dot(ui, color, 3.0);
                    }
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
        // 弹窗内可临时切换删除方式；关闭后把选择写回，重开时保持
        let mode0 = confirm.mode;
        let mut mode = mode0;
        let appear = anim::ease_out_cubic(confirm.at.elapsed().as_secs_f32() / 0.16);
        if appear < 1.0 {
            ctx.request_repaint();
        }

        // 背景压暗，让弹窗从页面里浮出来
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Middle,
            egui::Id::unique("cf_confirm_dim"),
        ))
        .rect_filled(
            ctx.content_rect(),
            0,
            theme::alpha(Color32::BLACK, if p.dark { 0.34 } else { 0.20 } * appear),
        );

        egui::Window::new("cf_confirm")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .fade_in(true)
            .anchor(
                egui::Align2::CENTER_CENTER,
                Vec2::new(0.0, (1.0 - appear) * 12.0),
            )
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
                ui.set_width(440.0);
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
                // 删除方式：本次操作可直接切换，不必先跑去设置页
                if let Some(chosen) = mode.as_mut() {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(t(p.lang, "删除方式"))
                                .size(11.5)
                                .color(p.faint),
                        );
                        ui.add_space(4.0);
                        if theme::chip(
                            ui,
                            &p,
                            t(p.lang, "回收站"),
                            *chosen == DeleteMode::Trash,
                            p.accent,
                        )
                        .clicked()
                        {
                            *chosen = DeleteMode::Trash;
                        }
                        if theme::chip(
                            ui,
                            &p,
                            t(p.lang, "永久删除"),
                            *chosen == DeleteMode::Permanent,
                            p.danger,
                        )
                        .clicked()
                        {
                            *chosen = DeleteMode::Permanent;
                        }
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(if *chosen == DeleteMode::Trash {
                                t(p.lang, "可在回收站恢复")
                            } else {
                                t(p.lang, "立即释放磁盘空间")
                            })
                            .size(10.5)
                            .color(p.faint),
                        );
                    });
                    ui.label(
                        RichText::new(t(p.lang, "仅对本次操作生效，不改动全局设置"))
                            .size(10.5)
                            .color(p.faint),
                    );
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
                if mode == Some(DeleteMode::Permanent) {
                    ui.add_space(6.0);
                    Frame::new()
                        .fill(theme::alpha(p.danger, if p.dark { 0.16 } else { 0.10 }))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(t(p.lang, "永久删除不可恢复，请确认后继续。"))
                                    .size(11.5)
                                    .color(p.danger),
                            );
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

        // 把弹窗里选的删除方式写回去，下次打开沿用
        if mode != mode0 {
            if let Some(c) = &mut self.confirm {
                c.mode = mode;
            }
        }

        if accept {
            let mode = self
                .confirm
                .as_ref()
                .map(|c| c.effective_mode(self.cfg.delete_mode))
                .unwrap_or(self.cfg.delete_mode);
            let action = self.confirm.take().map(|c| c.action);
            if let Some(action) = action {
                match action {
                    ConfirmAction::CleanArtifacts(paths) => self.perform_clean(paths, mode, ctx),
                    ConfirmAction::ClearStore(i) => self.perform_clear_store(i, mode),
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

    /// 数字滚动：把目标值缓动逼近后返回当前显示值，用于「统计数字跳变」的场景。
    pub fn counter(&mut self, key: &'static str, target: f32, ctx: &egui::Context) -> f32 {
        let dt = anim::dt(ctx);
        let tween = self.counters.entry(key).or_insert_with(|| Tween::new(0.0));
        let value = tween.approach(target, dt, 7.5);
        // 用相对误差判断是否收敛，避免大数值永远「差一点点」导致持续重绘
        let settled = (value - target).abs() <= target.abs().max(1.0) * 1e-4;
        if !settled {
            ctx.request_repaint();
        }
        value
    }

    /// 仅测试用：把所有动画补间直接落到目标值，截图才是稳定的一帧。
    #[cfg(test)]
    pub fn settle_animations(&mut self) {
        self.page_t = 1.0;
        self.list_anim = Instant::now() - Duration::from_secs(10);
        self.bump_artifacts();
        let total = self.total_artifact_size();
        let (_, sel) = self.selected();
        let frac = if total > 0 {
            sel as f32 / total as f32
        } else {
            0.0
        };
        for (key, value) in [
            ("overview_total", total as f32),
            ("overview_count", self.artifacts.len() as f32),
            ("overview_projects", self.projects.len() as f32),
            ("overview_bars", 1.0),
            ("artifacts_sel_frac", frac),
            ("sidebar_total", total as f32),
            ("sidebar_sel", frac),
        ] {
            self.counters.insert(key, Tween::new(value));
        }
    }

    /// 清理进度浮层：遮罩 + 居中卡片；逐条推进时进度条、百分比与用时都在走。
    fn clean_overlay(&mut self, ctx: &egui::Context) {
        if self.clean_job.is_none() && self.clean_done.is_none() {
            return;
        }
        let p = self.pal;
        let dt = anim::dt(ctx);

        // 真实进度只按条数跳变，这里用补间把它抹平
        let target = self
            .clean_job
            .as_ref()
            .map(|j| j.progress.frac())
            .unwrap_or(1.0);
        let frac = self.clean_frac.approach(target, dt, 16.0);

        let opened = self.clean_started.unwrap_or_else(Instant::now);
        let enter = anim::ease_out_cubic(opened.elapsed().as_secs_f32() / 0.22);
        let leaving = self
            .clean_done_at
            .map(|at| anim::clamp01((at.elapsed().as_secs_f32() - 1.15) / 0.32))
            .unwrap_or(0.0);
        if leaving >= 1.0 {
            self.dismiss_clean_overlay();
            return;
        }
        let fade = (enter * (1.0 - leaving)).clamp(0.0, 1.0);
        let done_progress = self
            .clean_done_at
            .map(|at| anim::clamp01(at.elapsed().as_secs_f32() / 0.42))
            .unwrap_or(0.0);

        let running = self.clean_job.is_some();
        let (total, done_n, freed, failed_n, current, elapsed) = match &self.clean_job {
            Some(job) => (
                job.progress.total(),
                job.progress.done(),
                job.progress.freed(),
                job.progress.failed(),
                job.progress.current(),
                job.elapsed(),
            ),
            None => match &self.clean_done {
                Some(s) => (
                    s.ok + s.skipped,
                    s.ok,
                    s.freed,
                    s.failed.len(),
                    String::new(),
                    s.elapsed,
                ),
                None => (0, 0, 0, 0, String::new(), 0.0),
            },
        };
        let cancelling = self
            .clean_job
            .as_ref()
            .map(|j| j.progress.cancelling())
            .unwrap_or(false);

        let lang = p.lang;
        let title = if running {
            t(lang, "正在清理…").to_owned()
        } else {
            t(lang, "清理完成").to_owned()
        };
        let detail = if running {
            crate::i18n::fmt(
                lang,
                "已完成 {0} / {1} · 释放 {2} · 用时 {3}s",
                &[
                    &done_n,
                    &total,
                    &human_size(freed),
                    &format!("{:.1}", elapsed),
                ],
            )
        } else {
            crate::i18n::fmt(
                lang,
                "共 {0} 个目录 · 释放 {1} · 用时 {2}s",
                &[&done_n, &human_size(freed), &format!("{:.1}", elapsed)],
            )
        };
        let note = if running {
            theme::ellipsis(&current, 58)
        } else if failed_n > 0 {
            crate::i18n::fmt(lang, "其中 {0} 个失败", &[&failed_n])
        } else {
            t(lang, "全部成功").to_owned()
        };
        let bar_color = if running { p.accent } else { p.success };

        let card_w = 470.0;
        let card_h = 196.0;
        let screen = ctx.content_rect();
        let card = egui::Rect::from_center_size(
            screen.center() + Vec2::new(0.0, (1.0 - enter) * 16.0),
            Vec2::new(card_w, card_h),
        );
        let mut cancel_clicked = false;

        egui::Area::new(egui::Id::unique("cf_clean_overlay"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .fade_in(false)
            .show(ctx, |ui| {
                // 遮罩顺带吃掉点击，清理过程中不会误触页面上的按钮
                let (dim, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                ui.painter()
                    .rect_filled(dim, 0, theme::alpha(Color32::BLACK, 0.46 * fade));
                ui.scope_builder(egui::UiBuilder::new().max_rect(card), |ui| {
                    ui.set_opacity(fade.max(0.02));
                    Frame::new()
                        .fill(p.card)
                        .stroke(Stroke::new(1.0, p.border))
                        .corner_radius(CornerRadius::same(16))
                        .inner_margin(Margin::same(20))
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 18],
                            blur: 48,
                            spread: 0,
                            color: theme::alpha(Color32::BLACK, 0.30),
                        })
                        .show(ui, |ui| {
                            ui.set_width(card_w - 40.0);

                            ui.horizontal(|ui| {
                                let (icon, _) =
                                    ui.allocate_exact_size(Vec2::splat(34.0), egui::Sense::hover());
                                if running {
                                    anim::spinner(
                                        ui.painter(),
                                        icon.center(),
                                        13.0,
                                        p.accent,
                                        anim::spin(ui.ctx(), 0.85),
                                        2.2,
                                    );
                                } else {
                                    anim::check_badge(
                                        ui.painter(),
                                        icon.center(),
                                        16.0,
                                        p.success,
                                        p.success_soft,
                                        done_progress,
                                    );
                                }
                                ui.add_space(4.0);
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(&title).size(15.0).strong().color(p.text),
                                    );
                                    ui.label(RichText::new(&detail).size(11.0).color(p.muted));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(format!("{:.0}%", frac * 100.0))
                                            .size(24.0)
                                            .strong()
                                            .color(bar_color),
                                    );
                                });
                            });

                            ui.add_space(12.0);
                            theme::progress_bar_anim(ui, &p, frac, bar_color, 8.0, running);
                            ui.add_space(10.0);
                            ui.label(RichText::new(&note).size(10.5).color(p.faint));

                            ui.add_space(12.0);
                            ui.horizontal(|ui| {
                                if running {
                                    let label = if cancelling {
                                        t(lang, "正在取消…")
                                    } else {
                                        t(lang, "取消清理")
                                    };
                                    if theme::ghost_button(ui, &p, label).clicked() {
                                        cancel_clicked = true;
                                    }
                                    ui.label(
                                        RichText::new(t(
                                            lang,
                                            "取消后剩余目标不再处理，已删除的不会恢复",
                                        ))
                                        .size(10.0)
                                        .color(p.faint),
                                    );
                                } else {
                                    theme::dot(ui, p.success, 3.0);
                                    ui.label(
                                        RichText::new(t(lang, "列表已刷新"))
                                            .size(10.5)
                                            .color(p.muted),
                                    );
                                }
                            });
                        });
                });
            });

        if cancel_clicked {
            if let Some(job) = &self.clean_job {
                job.cancel();
            }
        }
        ctx.request_repaint();
    }

    fn toast_layer(&mut self, ctx: &egui::Context) {
        let Some(t) = &self.toast else { return };
        const HOLD: f32 = 4.4;
        const FADE: f32 = 0.45;
        let age = t.at.elapsed().as_secs_f32();
        if age > HOLD + FADE {
            self.toast = None;
            return;
        }
        let p = self.pal;
        let color = if t.error { p.danger } else { p.success };
        let text = t.text.clone();
        // 入场：从下方滑入并淡入；停留后整体淡出
        let enter = anim::ease_out_cubic(age / 0.20);
        let exit = 1.0 - anim::ease_in_cubic((age - HOLD) / FADE);
        let opacity = (enter * exit).clamp(0.0, 1.0);
        let lift = (1.0 - enter) * 14.0;
        let mut clicked = false;
        egui::Area::new(egui::Id::unique("cf_toast"))
            .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-24.0, -46.0 + lift))
            .fade_in(false)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.set_opacity(opacity.max(0.02));
                let response = Frame::new()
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
                            ui.label(RichText::new(&text).size(12.0).color(p.text));
                        });
                    })
                    .response;
                clicked = response
                    .interact(egui::Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked();
            });
        if clicked {
            self.toast = None;
            return;
        }
        if !(0.25..=HOLD).contains(&age) {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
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
        self.poll_clean();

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

        // 切页动画推进
        if self.page_t < 1.0 {
            self.page_t = (self.page_t + anim::dt(ctx) / 0.24).min(1.0);
            ctx.request_repaint();
        }

        // Esc 关闭弹窗；清理进行中则取消（已删除的不受影响）
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.confirm.is_some() {
                self.confirm = None;
            } else if let Some(job) = &self.clean_job {
                job.cancel();
            }
        }

        // 扫描/清理中持续刷新进度
        if self.is_scanning() {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
        if self.is_cleaning() {
            ctx.request_repaint_after(Duration::from_millis(50));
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
        self.activity_strip(ui);
        self.status_bar(ui);

        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.bg).inner_margin(Margin {
                left: 22,
                right: 22,
                top: 16,
                bottom: 14,
            }))
            .show(ui, |ui| {
                // 切页动画：内容淡入 + 轻微上移，避免整页瞬间换掉
                let appear = anim::ease_out_cubic(self.page_t);
                ui.set_opacity(0.16 + 0.84 * appear);
                if appear < 1.0 {
                    ui.add_space((1.0 - appear) * 9.0);
                    ui.ctx().request_repaint();
                }
                match self.page {
                    Page::Overview => views::overview::show(self, ui),
                    Page::Artifacts => views::artifacts::show(self, ui),
                    Page::Deps => views::deps_view::show(self, ui, &ctx),
                    Page::Whitelist => views::whitelist::show(self, ui),
                    Page::Settings => views::settings::show(self, ui),
                }
            });

        self.confirm_dialog(&ctx);
        self.clean_overlay(&ctx);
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

    /// 清理进度浮层截图（中/英），文档里展示进度与动画用。
    #[test]
    fn render_clean_progress_screenshot() {
        use egui_kittest::Harness;
        let out = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/screenshots"));
        std::fs::create_dir_all(out).unwrap();

        for (lang, suffix) in [(crate::i18n::Lang::Zh, "zh"), (crate::i18n::Lang::En, "en")] {
            let mut app = demo_app(lang);
            app.page = Page::Artifacts;
            app.clean_job = Some(crate::clean::demo_handle(
                9,
                4,
                1_240_000_000,
                "~/CodeSpaces/acme-web/node_modules",
            ));
            app.clean_started = Some(Instant::now() - Duration::from_millis(600));
            app.clean_frac.set(0.44);
            let mut harness = Harness::builder()
                .with_size(egui::Vec2::new(1440.0, 920.0))
                .wgpu()
                .with_accessibility_check(false)
                .with_context_setup(move |ctx| {
                    theme::install(ctx, lang, false);
                })
                .build_ui(|ui| app.draw(ui));
            // 浮层里有旋转指示，永远不会「安静」下来，按固定帧数推进
            harness.run_steps(12);
            let image = harness.render().expect("render clean progress");
            image
                .save(out.join(format!("clean-progress-{suffix}.png")))
                .expect("save png");
        }
    }

    #[test]
    fn render_confirm_dialog_screenshot() {
        use egui_kittest::Harness;
        let out = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/screenshots"));
        std::fs::create_dir_all(out).unwrap();

        for (lang, suffix) in [(crate::i18n::Lang::Zh, "zh"), (crate::i18n::Lang::En, "en")] {
            let mut app = demo_app(lang);
            app.page = Page::Artifacts;
            app.request_clean();
            let mut harness = Harness::builder()
                .with_size(egui::Vec2::new(1440.0, 920.0))
                .wgpu()
                .with_accessibility_check(false)
                .with_context_setup(move |ctx| {
                    theme::install(ctx, lang, false);
                })
                .build_ui(|ui| app.draw(ui));
            harness.run_steps(12);
            let image = harness.render().expect("render confirm dialog");
            image
                .save(out.join(format!("confirm-clean-{suffix}.png")))
                .expect("save png");
        }
    }

    #[test]
    fn render_welcome_screenshot() {
        use egui_kittest::Harness;
        let out = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/screenshots"));
        std::fs::create_dir_all(out).unwrap();

        for (lang, suffix) in [(crate::i18n::Lang::Zh, "zh"), (crate::i18n::Lang::En, "en")] {
            let mut app = demo_app(lang);
            app.artifacts.clear();
            app.projects.clear();
            app.cfg.roots.clear();
            app.page = Page::Overview;
            app.settle_animations();
            let mut harness = Harness::builder()
                .with_size(egui::Vec2::new(1440.0, 920.0))
                .wgpu()
                .with_accessibility_check(false)
                .with_context_setup(move |ctx| {
                    theme::install(ctx, lang, false);
                })
                .build_ui(|ui| app.draw(ui));
            harness.run_steps(12);
            let image = harness.render().expect("render welcome");
            image
                .save(out.join(format!("welcome-{suffix}.png")))
                .expect("save png");
        }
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
        app.settle_animations();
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
    fn confirm_clean_can_switch_delete_mode() {
        let mut app = test_app();
        app.cfg.delete_mode = DeleteMode::Trash;
        app.request_clean();
        let confirm = app.confirm.as_ref().expect("应弹出确认框");
        assert_eq!(
            confirm.mode,
            Some(DeleteMode::Trash),
            "弹窗默认沿用全局设置，但允许切换"
        );
        assert_eq!(
            confirm.effective_mode(DeleteMode::Permanent),
            DeleteMode::Trash
        );

        // 模拟在弹窗里点「永久删除」
        if let Some(c) = app.confirm.as_mut() {
            c.mode = Some(DeleteMode::Permanent);
        }
        assert_eq!(
            app.confirm
                .as_ref()
                .unwrap()
                .effective_mode(DeleteMode::Trash),
            DeleteMode::Permanent,
            "弹窗内选的方式要优先于全局设置"
        );
        // 全局配置不应被弹窗改动
        assert_eq!(app.cfg.delete_mode, DeleteMode::Trash);

        // 单条清理与清空依赖库同样带切换
        app.confirm = None;
        app.request_clean_one(1);
        assert_eq!(
            app.confirm.as_ref().unwrap().mode,
            Some(DeleteMode::Trash),
            "行内清理也要能切换方式"
        );
        app.confirm = None;
        app.request_clear_store(0);
        assert_eq!(
            app.confirm.as_ref().unwrap().mode,
            Some(DeleteMode::Trash),
            "清空依赖库也要能切换方式"
        );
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
    fn list_view_cache_is_reused_and_invalidated() {
        let mut app = test_app();
        let first = app.view();
        assert_eq!(first.len(), 4);
        assert_eq!(first.kind_count(ArtifactKind::Build), 1);
        assert_eq!(first.protected, 0);

        // 条件没变时复用同一份索引，滚动不会重新排序
        let again = app.view();
        assert!(
            Arc::ptr_eq(&first.indices, &again.indices),
            "列表缓存应被复用"
        );

        // 改筛选条件后重建
        app.kind_filter = Some(ArtifactKind::Deps);
        let deps = app.view();
        assert_eq!(deps.len(), 1);
        assert_eq!(app.artifacts[deps.indices[0]].kind, ArtifactKind::Deps);

        // 「只看已选」在勾选变化后必须失效，否则取消勾选的行会留在列表里
        app.only_checked = true;
        assert_eq!(app.view().len(), 0, "依赖目录默认未勾选");
        app.artifacts[deps.indices[0]].checked = true;
        app.bump_artifacts();
        let checked = app.view();
        assert_eq!(checked.len(), 1);
        assert!(app.artifacts[checked.indices[0]].checked);
        app.artifacts[checked.indices[0]].checked = false;
        app.bump_artifacts();
        assert_eq!(app.view().len(), 0, "取消勾选后应从「只看已选」里消失");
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
