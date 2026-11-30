//! 扫描引擎：一次遍历收集项目与产物，随后并行计算体积。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Instant, SystemTime};

use rayon::prelude::*;
use walkdir::WalkDir;

use crate::model::{Artifact, Project};
use crate::rules::{self, EntryInfo};

#[derive(Clone, Debug)]
pub struct ScanOptions {
    pub roots: Vec<PathBuf>,
    pub whitelist: Vec<PathBuf>,
    pub max_depth: usize,
    pub skip_hidden: bool,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            roots: Vec::new(),
            whitelist: Vec::new(),
            max_depth: 7,
            skip_hidden: true,
        }
    }
}

#[derive(Debug, Default)]
pub struct ScanProgress {
    pub running: AtomicBool,
    pub cancel: AtomicBool,
    pub dirs: AtomicU64,
    pub files: AtomicU64,
    pub artifacts: AtomicU64,
    pub sized: AtomicU64,
    pub total_artifacts: AtomicU64,
    pub phase: Mutex<String>,
    pub current: Mutex<String>,
}

impl ScanProgress {
    pub fn new() -> Arc<Self> {
        let p = Arc::new(Self::default());
        p.phase
            .lock()
            .map(|mut g| *g = "扫描目录结构".to_owned())
            .ok();
        p
    }

    pub fn phase(&self) -> String {
        self.phase
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|e| e.into_inner().clone())
    }

    pub fn current(&self) -> String {
        self.current
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|e| e.into_inner().clone())
    }

    pub fn set_phase(&self, value: &str) {
        if let Ok(mut g) = self.phase.lock() {
            *g = value.to_owned();
        }
    }

    pub fn set_current(&self, value: String) {
        if let Ok(mut g) = self.current.lock() {
            *g = value;
        }
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub fn reset(&self) {
        self.running.store(false, Ordering::SeqCst);
        self.cancel.store(false, Ordering::SeqCst);
        self.dirs.store(0, Ordering::SeqCst);
        self.files.store(0, Ordering::SeqCst);
        self.artifacts.store(0, Ordering::SeqCst);
        self.sized.store(0, Ordering::SeqCst);
        self.total_artifacts.store(0, Ordering::SeqCst);
    }
}

#[derive(Debug)]
pub struct ScanResult {
    pub artifacts: Vec<Artifact>,
    pub projects: Vec<Project>,
    pub elapsed: f32,
    pub cancelled: bool,
}

pub struct ScanHandle {
    pub progress: Arc<ScanProgress>,
    pub rx: Receiver<ScanResult>,
}

impl ScanHandle {
    pub fn poll(&self) -> Option<ScanResult> {
        self.rx.try_recv().ok()
    }

    pub fn cancel(&self) {
        self.progress.cancel.store(true, Ordering::SeqCst);
    }
}

pub fn start(opts: ScanOptions, ctx: egui::Context) -> ScanHandle {
    let progress = ScanProgress::new();
    let (tx, rx) = channel();
    let prog = progress.clone();

    thread::spawn(move || {
        let started = Instant::now();
        prog.running.store(true, Ordering::SeqCst);
        prog.reset();
        prog.running.store(true, Ordering::SeqCst);

        let mut collector = Collector::new(&opts, &prog, ctx.clone());
        for root in &opts.roots {
            if prog.cancelled() {
                break;
            }
            let protected = is_whitelisted(root, &opts.whitelist);
            collector.walk(root, 0, protected);
        }

        let mut artifacts = std::mem::take(&mut collector.artifacts);
        let mut projects = std::mem::take(&mut collector.projects);
        let cancelled = prog.cancelled();

        if !cancelled {
            prog.set_phase("计算体积");
            prog.total_artifacts
                .store(artifacts.len() as u64, Ordering::SeqCst);
            let counter = Arc::new(AtomicU64::new(0));
            let total = artifacts.len().max(1) as u64;
            artifacts.par_iter_mut().for_each(|a| {
                if prog.cancelled() {
                    return;
                }
                let (size, files, newest) = dir_stats(&a.path);
                a.size = size;
                a.files = files;
                a.sized = true;
                if newest.is_some() {
                    a.modified = newest;
                }
                prog.sized.fetch_add(1, Ordering::Relaxed);
                let done = counter.fetch_add(1, Ordering::Relaxed) + 1;
                if done % 8 == 0 || done == total {
                    ctx.request_repaint();
                }
            });

            // 汇总到项目
            for a in &artifacts {
                if let Some(proj) = projects.iter_mut().find(|p| p.path == a.project_path) {
                    proj.artifact_size += a.size;
                }
            }
            projects.sort_by_key(|x| std::cmp::Reverse(x.artifact_size));
        }

        prog.running.store(false, Ordering::SeqCst);
        let _ = tx.send(ScanResult {
            artifacts,
            projects,
            elapsed: started.elapsed().as_secs_f32(),
            cancelled: prog.cancelled(),
        });
        ctx.request_repaint();
    });

    ScanHandle { progress, rx }
}

pub fn is_whitelisted(path: &Path, whitelist: &[PathBuf]) -> bool {
    whitelist.iter().any(|w| path == w || path.starts_with(w))
}

struct Collector<'a> {
    opts: &'a ScanOptions,
    prog: &'a Arc<ScanProgress>,
    ctx: egui::Context,
    artifacts: Vec<Artifact>,
    projects: Vec<Project>,
    stack: Vec<usize>,
    tick: u64,
}

impl<'a> Collector<'a> {
    fn new(opts: &'a ScanOptions, prog: &'a Arc<ScanProgress>, ctx: egui::Context) -> Self {
        Self {
            opts,
            prog,
            ctx,
            artifacts: Vec::new(),
            projects: Vec::new(),
            stack: Vec::new(),
            tick: 0,
        }
    }

    fn walk(&mut self, dir: &Path, depth: usize, protected: bool) {
        if self.prog.cancelled() || depth > self.opts.max_depth {
            return;
        }
        self.prog.dirs.fetch_add(1, Ordering::Relaxed);
        self.tick += 1;
        if self.tick % 120 == 0 {
            self.prog.set_current(display_path(dir));
            self.ctx.request_repaint();
        }

        let read = match fs::read_dir(dir) {
            Ok(rd) => rd,
            Err(_) => return,
        };

        struct Local {
            name: String,
            is_dir: bool,
            size: u64,
            mtime: Option<SystemTime>,
        }

        let mut entries: Vec<Local> = Vec::new();
        for item in read.flatten() {
            let Ok(ft) = item.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            let meta = item.metadata().ok();
            entries.push(Local {
                name: item.file_name().to_string_lossy().to_string(),
                is_dir: ft.is_dir(),
                size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
                mtime: meta.and_then(|m| m.modified().ok()),
            });
        }

        let infos: Vec<EntryInfo> = entries
            .iter()
            .map(|e| EntryInfo {
                name: e.name.clone(),
                is_dir: e.is_dir,
            })
            .collect();
        let sig = rules::detect(&infos);

        // 当前目录本身是不是一个项目？
        let mut pushed = false;
        if !sig.is_empty() {
            let name = dir
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| dir.display().to_string());
            let modified = entries.iter().filter_map(|e| e.mtime).max();
            self.projects.push(Project {
                name,
                path: dir.to_path_buf(),
                langs: sig.langs.clone(),
                managers: sig.managers.clone(),
                artifact_count: 0,
                artifact_size: 0,
                files: 0,
                modified,
            });
            self.stack.push(self.projects.len() - 1);
            pushed = true;
        }

        for e in &entries {
            if self.prog.cancelled() {
                break;
            }
            if e.is_dir {
                let child = dir.join(&e.name);
                if rules::HARD_SKIP.contains(&e.name.as_str()) {
                    continue;
                }
                if depth < 2 && rules::is_home_noise(&child, depth) {
                    continue;
                }

                if let Some(rule) = rules::classify(&e.name, &sig) {
                    let (project_name, project_path) = match self.stack.last() {
                        Some(&idx) => (
                            self.projects[idx].name.clone(),
                            self.projects[idx].path.clone(),
                        ),
                        None => (e.name.clone(), dir.to_path_buf()),
                    };
                    self.artifacts.push(Artifact {
                        path: child,
                        name: e.name.clone(),
                        label: rule.label,
                        lang: rule.lang,
                        kind: rule.kind,
                        project: project_name,
                        project_path,
                        size: 0,
                        files: 0,
                        modified: e.mtime,
                        checked: false,
                        protected,
                        sized: false,
                    });
                    if let Some(&idx) = self.stack.last() {
                        self.projects[idx].artifact_count += 1;
                    }
                    self.prog.artifacts.fetch_add(1, Ordering::Relaxed);
                    continue;
                }

                if self.opts.skip_hidden && e.name.starts_with('.') {
                    continue;
                }
                if depth + 1 > self.opts.max_depth {
                    continue;
                }
                let child_protected = protected || is_whitelisted(&child, &self.opts.whitelist);
                self.walk(&child, depth + 1, child_protected);
            } else {
                self.prog.files.fetch_add(1, Ordering::Relaxed);
                if let Some(&idx) = self.stack.last() {
                    let proj = &mut self.projects[idx];
                    proj.files += 1;
                    if let Some(t) = e.mtime {
                        if proj.modified.is_none_or(|cur| t > cur) {
                            proj.modified = Some(t);
                        }
                    }
                    let _ = e.size;
                }
            }
        }

        if pushed {
            self.stack.pop();
        }
    }
}

/// 目录体积 / 文件数 / 最新修改时间。
pub fn dir_stats(path: &Path) -> (u64, u64, Option<SystemTime>) {
    let mut size = 0u64;
    let mut files = 0u64;
    let mut newest: Option<SystemTime> = None;
    for entry in WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
    {
        if !entry.file_type().is_file() {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            size += meta.len();
            files += 1;
            if let Ok(t) = meta.modified() {
                if newest.is_none_or(|cur| t > cur) {
                    newest = Some(t);
                }
            }
        }
    }
    (size, files, newest)
}

pub fn display_path(path: &Path) -> String {
    if let Some(home) = dirs::home_dir() {
        if let Ok(rest) = path.strip_prefix(&home) {
            return format!("~/{}", rest.display());
        }
    }
    path.display().to_string()
}

/// 默认扫描根目录：优先常见的代码目录。
pub fn default_roots() -> Vec<PathBuf> {
    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    let candidates = [
        "CodeSpaces",
        "Projects",
        "projects",
        "dev",
        "code",
        "Code",
        "workspace",
        "IdeaProjects",
        "repos",
        "src",
        "Documents/GitHub",
        "Documents/Projects",
    ];
    let mut roots: Vec<PathBuf> = candidates
        .iter()
        .map(|c| home.join(c))
        .filter(|p| p.is_dir())
        .collect();
    if roots.is_empty() {
        roots.push(home);
    }
    roots
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cf_test_{}_{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn run_scan(opts: ScanOptions) -> ScanResult {
        let handle = start(opts, egui::Context::default());
        for _ in 0..300 {
            if let Some(result) = handle.poll() {
                return result;
            }
            thread::sleep(std::time::Duration::from_millis(30));
        }
        panic!("scan did not finish in time");
    }

    #[test]
    fn detects_multi_language_artifacts() {
        let dir = tmp_root("multi");

        let node = dir.join("webapp");
        fs::create_dir_all(node.join("node_modules/react")).unwrap();
        fs::create_dir_all(node.join("dist")).unwrap();
        fs::write(node.join("package.json"), "{\"name\":\"webapp\"}").unwrap();
        fs::write(node.join("node_modules/react/index.js"), "x".repeat(2048)).unwrap();
        fs::write(node.join("dist/bundle.js"), "y".repeat(512)).unwrap();

        let java = dir.join("service");
        fs::create_dir_all(java.join("target/classes")).unwrap();
        fs::write(java.join("pom.xml"), "<project/>").unwrap();
        fs::write(java.join("target/classes/A.class"), vec![0u8; 4096]).unwrap();

        let py = dir.join("ml");
        fs::create_dir_all(py.join("__pycache__")).unwrap();
        fs::create_dir_all(py.join("venv/lib")).unwrap();
        fs::write(py.join("pyproject.toml"), "[project]").unwrap();
        fs::write(py.join("model.pyc"), vec![0u8; 128]).unwrap();

        let golang = dir.join("svc");
        fs::create_dir_all(golang.join("vendor/github.com/x")).unwrap();
        fs::write(golang.join("go.mod"), "module svc").unwrap();

        let rust = dir.join("core");
        fs::create_dir_all(rust.join("target/debug")).unwrap();
        fs::write(rust.join("Cargo.toml"), "[package]").unwrap();
        fs::write(rust.join("target/debug/core"), vec![0u8; 8192]).unwrap();

        let opts = ScanOptions {
            roots: vec![dir.clone()],
            whitelist: vec![],
            max_depth: 6,
            skip_hidden: false,
        };
        let result = run_scan(opts);
        let names: Vec<&str> = result.artifacts.iter().map(|a| a.name.as_str()).collect();
        for expected in [
            "node_modules",
            "dist",
            "target",
            "__pycache__",
            "venv",
            "vendor",
        ] {
            assert!(
                names.contains(&expected),
                "missing artifact {expected} in {names:?}"
            );
        }
        let nm = result
            .artifacts
            .iter()
            .find(|a| a.name == "node_modules")
            .unwrap();
        assert_eq!(nm.project, "webapp");
        assert!(nm.size >= 2048, "size was {}", nm.size);
        assert!(nm.files >= 1);
        assert!(nm.sized);
        assert!(
            result.projects.len() >= 5,
            "projects: {}",
            result.projects.len()
        );
        assert!(result.artifacts.iter().all(|a| !a.protected));

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn labels_uv_managed_venv() {
        let dir = tmp_root("uv");
        let proj = dir.join("analytics");
        fs::create_dir_all(proj.join(".venv/lib/python3.12/site-packages")).unwrap();
        fs::write(proj.join("pyproject.toml"), "[project]").unwrap();
        fs::write(proj.join("uv.lock"), "version = 1").unwrap();
        fs::write(
            proj.join(".venv/lib/python3.12/site-packages/x.py"),
            "print(1)",
        )
        .unwrap();

        let opts = ScanOptions {
            roots: vec![dir.clone()],
            whitelist: vec![],
            max_depth: 5,
            skip_hidden: true,
        };
        let result = run_scan(opts);
        let venv = result
            .artifacts
            .iter()
            .find(|a| a.name == ".venv")
            .expect(".venv must be detected even when hidden dirs are skipped");
        assert!(venv.label.contains("uv"), "label was {}", venv.label);
        assert!(result.projects.iter().any(|p| p.managers.contains(&"uv")));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn whitelist_marks_artifacts_protected() {
        let dir = tmp_root("wl");
        let proj = dir.join("important");
        fs::create_dir_all(proj.join("node_modules")).unwrap();
        fs::write(proj.join("package.json"), "{}").unwrap();
        let other = dir.join("scratch");
        fs::create_dir_all(other.join("node_modules")).unwrap();
        fs::write(other.join("package.json"), "{}").unwrap();

        let opts = ScanOptions {
            roots: vec![dir.clone()],
            whitelist: vec![proj.clone()],
            max_depth: 5,
            skip_hidden: false,
        };
        let result = run_scan(opts);
        assert_eq!(result.artifacts.len(), 2);
        let protected = result.artifacts.iter().filter(|a| a.protected).count();
        assert_eq!(protected, 1);
        let locked = result.artifacts.iter().find(|a| a.protected).unwrap();
        assert!(locked.path.starts_with(&proj));
        assert!(!locked.checked);

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn ignores_generic_build_without_project_marker() {
        let dir = tmp_root("nodesc");
        let plain = dir.join("photos");
        fs::create_dir_all(plain.join("build")).unwrap();
        fs::write(plain.join("build/a.txt"), "x").unwrap();
        let opts = ScanOptions {
            roots: vec![dir.clone()],
            whitelist: vec![],
            max_depth: 4,
            skip_hidden: false,
        };
        let result = run_scan(opts);
        assert!(result.artifacts.is_empty(), "{:?}", result.artifacts.len());
        fs::remove_dir_all(&dir).ok();
    }
}
