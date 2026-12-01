//! 安全删除：回收站 / 永久删除，并带基础防护校验。
//!
//! 清理在线程里逐条执行，主线程只读 [`CleanProgress`] 里的原子量来画进度，
//! 这样大批量删除时界面依然可以逐条刷新，不会卡住。

use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use eframe::egui;

use crate::config::DeleteMode;
use crate::i18n::{fmt, t, Lang};

/// 拒绝明显危险的路径，避免误删系统目录。
pub fn guard(path: &Path, lang: Lang) -> Result<(), String> {
    if !path.exists() {
        return Err(t(lang, "路径不存在，可能已被清理").to_owned());
    }
    let normalized = path.components().count();
    if normalized < 3 {
        return Err(t(lang, "拒绝删除层级过浅的路径").to_owned());
    }
    let mut prefix = PathBuf::new();
    for comp in path.components() {
        if let Component::Normal(part) = comp {
            prefix.push(part);
        }
    }
    let protected = [
        "/System",
        "/Library",
        "/usr",
        "/bin",
        "/sbin",
        "/etc",
        "/var",
        "/private",
        "/Applications",
        "C:\\Windows",
        "C:\\Program Files",
        "C:\\Program Files (x86)",
    ];
    let as_str = path.to_string_lossy();
    for p in protected {
        if as_str == p
            || as_str.starts_with(&format!("{}/", p))
            || as_str.starts_with(&format!("{}\\", p))
        {
            return Err(fmt(lang, "受系统保护，拒绝删除：{0}", &[&p]));
        }
    }
    if let Some(home) = dirs::home_dir() {
        if path == home {
            return Err(t(lang, "拒绝删除用户主目录").to_owned());
        }
    }
    let _ = prefix;
    Ok(())
}

pub fn remove(path: &Path, mode: DeleteMode, lang: Lang) -> Result<(), String> {
    guard(path, lang)?;
    match mode {
        DeleteMode::Trash => {
            trash::delete(path).map_err(|e| fmt(lang, "移入回收站失败：{0}", &[&e]))
        }
        DeleteMode::Permanent => {
            let meta =
                std::fs::symlink_metadata(path).map_err(|e| fmt(lang, "读取失败：{0}", &[&e]))?;
            if meta.is_dir() {
                std::fs::remove_dir_all(path).map_err(|e| fmt(lang, "删除目录失败：{0}", &[&e]))
            } else {
                std::fs::remove_file(path).map_err(|e| fmt(lang, "删除文件失败：{0}", &[&e]))
            }
        }
    }
}

// ---------------------------------------------------------------- 后台清理任务

/// 一条待清理目标。
#[derive(Clone, Debug)]
pub struct CleanItem {
    pub path: PathBuf,
    /// 展示用的短路径（`~/…` 形式）
    pub label: String,
    /// 扫描时统计到的体积，用于「预计释放」与结果汇总
    pub size: u64,
}

/// 清理任务的实时进度，全部是原子量，可在渲染线程任意读取。
#[derive(Debug, Default)]
pub struct CleanProgress {
    total: AtomicUsize,
    done: AtomicUsize,
    freed: AtomicU64,
    failed: AtomicUsize,
    skipped: AtomicUsize,
    cancel: AtomicBool,
    running: AtomicBool,
    current: Mutex<String>,
}

impl CleanProgress {
    pub fn total(&self) -> usize {
        self.total.load(Ordering::Relaxed)
    }

    pub fn done(&self) -> usize {
        self.done.load(Ordering::Relaxed)
    }

    pub fn freed(&self) -> u64 {
        self.freed.load(Ordering::Relaxed)
    }

    pub fn failed(&self) -> usize {
        self.failed.load(Ordering::Relaxed)
    }

    pub fn skipped(&self) -> usize {
        self.skipped.load(Ordering::Relaxed)
    }

    pub fn running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn cancelling(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// 正在处理的目录（短路径），空串表示还没有开始。
    pub fn current(&self) -> String {
        self.current.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// 0..1 的完成比例（按条数）。界面再套一层缓动，避免大跳。
    pub fn frac(&self) -> f32 {
        let total = self.total();
        if total == 0 {
            1.0
        } else {
            (self.done() as f32 / total as f32).clamp(0.0, 1.0)
        }
    }
}

#[derive(Debug, Clone)]
pub struct CleanSummary {
    pub ok: usize,
    pub freed: u64,
    pub failed: Vec<String>,
    pub skipped: usize,
    pub cancelled: bool,
    pub elapsed: f32,
}

pub struct CleanHandle {
    pub progress: Arc<CleanProgress>,
    pub started: Instant,
    rx: Receiver<CleanSummary>,
}

impl CleanHandle {
    /// 任务结束后返回一次汇总。
    pub fn poll(&self) -> Option<CleanSummary> {
        self.rx.try_recv().ok()
    }

    /// 取消：当前这条会删完，剩余目标不再处理。
    pub fn cancel(&self) {
        self.progress.cancel.store(true, Ordering::SeqCst);
    }

    pub fn elapsed(&self) -> f32 {
        self.started.elapsed().as_secs_f32()
    }
}

/// 启动后台清理：逐条删除，并在每条前后请求重绘，让进度浮层能跟上。
pub fn start(
    items: Vec<CleanItem>,
    mode: DeleteMode,
    lang: Lang,
    ctx: egui::Context,
) -> CleanHandle {
    let progress = Arc::new(CleanProgress::default());
    progress.total.store(items.len(), Ordering::SeqCst);
    progress.running.store(true, Ordering::SeqCst);

    let worker = progress.clone();
    let (tx, rx) = channel();
    thread::spawn(move || {
        let started = Instant::now();
        let mut ok = 0usize;
        let mut freed = 0u64;
        let mut failed: Vec<String> = Vec::new();
        let mut skipped = 0usize;

        for (i, item) in items.iter().enumerate() {
            if worker.cancel.load(Ordering::SeqCst) {
                skipped = items.len() - i;
                break;
            }
            if let Ok(mut g) = worker.current.lock() {
                *g = item.label.clone();
            }
            ctx.request_repaint();

            if item.path.exists() {
                match remove(&item.path, mode, lang) {
                    Ok(()) => {
                        ok += 1;
                        freed += item.size;
                    }
                    Err(e) => failed.push(e),
                }
            } else {
                // 扫描之后已被别处删掉，按已处理计，不算失败
                ok += 1;
            }

            worker.done.store(i + 1, Ordering::SeqCst);
            worker.freed.store(freed, Ordering::SeqCst);
            worker.failed.store(failed.len(), Ordering::SeqCst);
            ctx.request_repaint();
        }

        worker.skipped.store(skipped, Ordering::SeqCst);
        worker.running.store(false, Ordering::SeqCst);
        if let Ok(mut g) = worker.current.lock() {
            g.clear();
        }
        let summary = CleanSummary {
            ok,
            freed,
            failed,
            skipped,
            cancelled: worker.cancel.load(Ordering::SeqCst),
            elapsed: started.elapsed().as_secs_f32(),
        };
        let _ = tx.send(summary);
        ctx.request_repaint();
    });

    CleanHandle {
        progress,
        started: Instant::now(),
        rx,
    }
}

/// 仅用于文档截图与渲染测试：构造一个「进行中」的假句柄，不触碰任何文件。
#[cfg(test)]
pub fn demo_handle(total: usize, done: usize, freed: u64, current: &str) -> CleanHandle {
    let progress = Arc::new(CleanProgress::default());
    progress.total.store(total, Ordering::SeqCst);
    progress.done.store(done, Ordering::SeqCst);
    progress.freed.store(freed, Ordering::SeqCst);
    progress.running.store(true, Ordering::SeqCst);
    if let Ok(mut g) = progress.current.lock() {
        *g = current.to_owned();
    }
    let (_tx, rx) = channel();
    CleanHandle {
        progress,
        started: Instant::now(),
        rx,
    }
}

/// 用系统文件管理器打开目录。
pub fn reveal(path: &Path) {
    if !path.exists() {
        return;
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(path).spawn();
    }
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::Duration;

    fn temp_root(tag: &str) -> PathBuf {
        // 放在 crate 的 target 目录下：既在仓库内（不受系统目录保护限制），
        // 也不会被 `cargo clean` 之外的东西留下垃圾
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("cleandevs-test")
            .join(format!(
                "{tag}-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn background_job_deletes_targets_and_reports_progress() {
        let root = temp_root("job");
        let go = root.join("target");
        let keep = root.join("keep");
        fs::create_dir_all(go.join("classes")).unwrap();
        fs::create_dir_all(&keep).unwrap();
        fs::write(go.join("classes/A.class"), b"binary").unwrap();

        let items = vec![
            CleanItem {
                path: go.clone(),
                label: "~/target".to_owned(),
                size: 4096,
            },
            CleanItem {
                path: go.join("missing").clone(),
                label: "~/target/missing".to_owned(),
                size: 0,
            },
        ];
        let handle = start(
            items,
            DeleteMode::Permanent,
            Lang::Zh,
            egui::Context::default(),
        );
        let mut ticks = 0;
        let summary = loop {
            if let Some(s) = handle.poll() {
                break s;
            }
            ticks += 1;
            assert!(ticks < 1200, "清理任务超时未结束");
            std::thread::sleep(Duration::from_millis(5));
        };

        assert_eq!(summary.ok, 2, "已存在的目标算成功，已消失的也按已处理计");
        assert!(summary.failed.is_empty());
        assert_eq!(summary.freed, 4096);
        assert!(!go.exists(), "目标目录应被删除");
        assert!(keep.exists(), "未指定的目录必须保留");
        assert_eq!(handle.progress.frac(), 1.0);
        assert!(!handle.progress.running());
        assert!(handle.progress.current().is_empty());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn progress_frac_is_safe_before_start() {
        let p = CleanProgress::default();
        assert_eq!(p.frac(), 1.0, "空任务直接视为完成，避免除零");
        assert_eq!(p.total(), 0);
        assert!(!p.running());
        assert!(!p.cancelling());
    }
}
