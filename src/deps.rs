//! 依赖库管理：发现并扫描各语言生态的本地依赖仓库。

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::SystemTime;

use egui::Color32;
use walkdir::WalkDir;

use crate::model::human_size;
use crate::scan::dir_stats;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eco {
    Maven,
    Gradle,
    Pip,
    Uv,
    Go,
    Node,
    Cargo,
    Nuget,
    Gem,
    Composer,
}

impl Eco {
    pub fn label(self) -> &'static str {
        match self {
            Eco::Maven => "Maven",
            Eco::Gradle => "Gradle",
            Eco::Pip => "pip / Python",
            Eco::Uv => "uv / Python",
            Eco::Go => "Go Modules",
            Eco::Node => "npm / Node",
            Eco::Cargo => "Cargo / Rust",
            Eco::Nuget => "NuGet",
            Eco::Gem => "RubyGems",
            Eco::Composer => "Composer",
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            Eco::Maven => "Mv",
            Eco::Gradle => "Gd",
            Eco::Pip => "Py",
            Eco::Uv => "Uv",
            Eco::Go => "Go",
            Eco::Node => "JS",
            Eco::Cargo => "Rs",
            Eco::Nuget => "Nu",
            Eco::Gem => "Rb",
            Eco::Composer => "Ph",
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            Eco::Maven => Color32::from_rgb(0xD9, 0x6B, 0x1E),
            Eco::Gradle => Color32::from_rgb(0x0B, 0x8A, 0xC4),
            Eco::Pip => Color32::from_rgb(0x2F, 0x76, 0xB5),
            Eco::Uv => Color32::from_rgb(0x8B, 0x5C, 0xF6),
            Eco::Go => Color32::from_rgb(0x0E, 0x9E, 0xBE),
            Eco::Node => Color32::from_rgb(0x4E, 0x9A, 0x52),
            Eco::Cargo => Color32::from_rgb(0xB5, 0x5B, 0x2E),
            Eco::Nuget => Color32::from_rgb(0x6A, 0x45, 0xC8),
            Eco::Gem => Color32::from_rgb(0xC0, 0x3A, 0x35),
            Eco::Composer => Color32::from_rgb(0x6C, 0x6F, 0xB5),
        }
    }

    pub fn ecosystem_hint(self) -> &'static str {
        match self {
            Eco::Maven => "~/.m2/repository · groupId:artifactId:version",
            Eco::Gradle => "~/.gradle/caches/modules-2 · 模块缓存",
            Eco::Pip => "site-packages / pip 下载缓存",
            Eco::Uv => "~/.cache/uv · 全局缓存桶（wheel / sdist / git）",
            Eco::Go => "~/go/pkg/mod · module@version",
            Eco::Node => "node_modules / ~/.npm/_cacache",
            Eco::Cargo => "~/.cargo/registry · crate 归档",
            Eco::Nuget => "~/.nuget/packages · id/version",
            Eco::Gem => "~/.gem · gem 缓存",
            Eco::Composer => "~/.composer/cache",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// 版本目录结构：group/artifact/version（Maven、Gradle、NuGet）
    Versioned,
    /// ~/.cargo/registry/cache/index/crate-version.crate
    CrateFiles,
    /// module@version 形式的目录树
    GoMod,
    /// site-packages 下的包目录
    SitePackages,
    /// node_modules 下的包目录
    NodeModules,
    /// 顶层桶目录结构：每个一级子目录算一个条目
    Buckets,
    /// uv 全局缓存：wheels/sdists 为 桶/索引/包/版本，archive 为 桶/哈希/dist-info
    UvCache,
    /// 只有总大小，没有包级结构
    Opaque,
}

#[derive(Clone, Debug)]
pub struct DepPackage {
    pub name: String,
    pub version: String,
    pub size: u64,
    pub path: PathBuf,
    pub modified: Option<SystemTime>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreState {
    Unscanned,
    Scanning,
    Ready,
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct DepStore {
    pub eco: Eco,
    pub label: String,
    pub path: PathBuf,
    pub layout: Layout,
    pub packages: Vec<DepPackage>,
    pub size: u64,
    pub state: StoreState,
    pub note: String,
}

impl DepStore {
    pub fn is_ready(&self) -> bool {
        self.state == StoreState::Ready
    }

    pub fn summary(&self, lang: crate::i18n::Lang) -> String {
        if self.packages.is_empty() {
            human_size(self.size)
        } else {
            crate::i18n::fmt(
                lang,
                "{0} 个 · {1}",
                &[&self.packages.len(), &human_size(self.size)],
            )
        }
    }
}

fn store(eco: Eco, label: &str, path: PathBuf, layout: Layout, note: &str) -> DepStore {
    DepStore {
        eco,
        label: label.to_owned(),
        path,
        layout,
        packages: Vec::new(),
        size: 0,
        state: StoreState::Unscanned,
        note: note.to_owned(),
    }
}

/// 发现本机所有可管理的**全局**依赖仓库。
///
/// 项目内部依赖（node_modules、虚拟环境等）属于编译/打包产物，
/// 统一由扫描清理页负责扫描与删除，这里不再重复列出。
pub fn discover() -> Vec<DepStore> {
    let mut out: Vec<DepStore> = Vec::new();
    let home = dirs::home_dir().unwrap_or_default();

    let global: Vec<DepStore> = vec![
        store(
            Eco::Maven,
            "Maven 本地仓库",
            home.join(".m2/repository"),
            Layout::Versioned,
            "jar / pom 归档",
        ),
        store(
            Eco::Gradle,
            "Gradle 模块缓存",
            home.join(".gradle/caches/modules-2"),
            Layout::Versioned,
            "跨项目共享的模块缓存",
        ),
        store(
            Eco::Cargo,
            "Cargo 包缓存",
            home.join(".cargo/registry/cache"),
            Layout::CrateFiles,
            "crate 归档文件",
        ),
        store(
            Eco::Go,
            "Go 模块缓存",
            home.join("go/pkg/mod"),
            Layout::GoMod,
            "module@version 源码缓存",
        ),
        store(
            Eco::Node,
            "npm 内容缓存",
            home.join(".npm/_cacache"),
            Layout::Opaque,
            "按哈希存储的 tarball 缓存",
        ),
        store(
            Eco::Nuget,
            "NuGet 全局包",
            home.join(".nuget/packages"),
            Layout::Versioned,
            "id/version 包目录",
        ),
        store(
            Eco::Gem,
            "RubyGems 缓存",
            home.join(".gem"),
            Layout::Opaque,
            "gem 安装与缓存",
        ),
        store(
            Eco::Composer,
            "Composer 缓存",
            home.join(".composer/cache"),
            Layout::Opaque,
            "PHP 依赖压缩包缓存",
        ),
    ];
    for s in global {
        if s.path.is_dir() {
            out.push(s);
        }
    }

    // pip 下载缓存（平台差异）
    let pip_candidates = [
        home.join("Library/Caches/pip"),
        home.join(".cache/pip"),
        home.join("AppData/Local/pip/Cache"),
    ];
    if let Some(p) = pip_candidates.iter().find(|p| p.is_dir()) {
        out.push(store(
            Eco::Pip,
            "pip 下载缓存",
            p.clone(),
            Layout::Opaque,
            "wheel / sdist 下载缓存",
        ));
    }

    // uv 全局缓存（项目级 .venv 属于产物，归扫描清理页）
    let uv_cache = std::env::var_os("UV_CACHE_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            [
                home.join("Library/Caches/uv"),
                home.join(".cache/uv"),
                home.join("AppData/Local/uv/cache"),
            ]
            .into_iter()
            .find(|p| p.is_dir())
        });
    if let Some(dir) = uv_cache {
        out.push(store(
            Eco::Uv,
            "uv 包缓存",
            dir,
            Layout::UvCache,
            "wheels / archive / sdists 等缓存桶，可用 uv cache clean 重建",
        ));
    }
    // uv 安装的工具与托管 Python 运行时
    for (label, sub, note) in [
        ("uv 托管 Python", "python", "uv python install 的独立解释器"),
        ("uv 全局工具", "tools", "uv tool install 安装的命令行工具"),
    ] {
        let dir = home.join(".local/share/uv").join(sub);
        if dir.is_dir() {
            out.push(store(Eco::Uv, label, dir, Layout::Opaque, note));
        }
    }

    // 去重
    let mut seen = HashSet::new();
    out.retain(|s| seen.insert(s.path.clone()));
    out
}

/// 在后台线程中扫描某个依赖库。
pub fn scan(
    path: &Path,
    layout: Layout,
    cancel: &Arc<AtomicBool>,
) -> Result<(Vec<DepPackage>, u64), String> {
    if !path.exists() {
        return Err("路径不存在".to_owned());
    }
    match layout {
        Layout::Versioned => scan_versioned(path, cancel),
        Layout::CrateFiles => scan_crates(path, cancel),
        Layout::GoMod => scan_go(path, cancel),
        Layout::SitePackages => scan_site_packages(path, cancel),
        Layout::NodeModules => scan_node_modules(path, cancel),
        Layout::Buckets => scan_buckets(path, cancel),
        Layout::UvCache => scan_uv_cache(path, cancel),
        Layout::Opaque => {
            let (size, _, _) = dir_stats(path);
            Ok((Vec::new(), size))
        }
    }
}

/// 顶层桶结构：把每个一级子目录当成一个条目统计体积（uv 缓存即此结构）。
fn scan_buckets(root: &Path, cancel: &Arc<AtomicBool>) -> Result<(Vec<DepPackage>, u64), String> {
    let mut items: Vec<_> = fs::read_dir(root)
        .map_err(|e| format!("无法读取目录：{e}"))?
        .flatten()
        .collect();
    items.sort_by_key(|e| e.file_name());

    let mut packages = Vec::new();
    let mut total = 0u64;
    for e in items {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if !e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        let path = e.path();
        let (size, _, modified) = dir_stats(&path);
        if size == 0 {
            continue;
        }
        total += size;
        packages.push(DepPackage {
            name: e.file_name().to_string_lossy().to_string(),
            version: String::new(),
            size,
            path,
            modified,
        });
    }
    packages.sort_by_key(|x| std::cmp::Reverse(x.size));
    Ok((packages, total))
}

fn sub_dirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(read) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = read
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .map(|e| e.path())
        .collect();
    out.sort();
    out
}

fn base_name(path: &Path) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// 从 `xxx-1.2.3.dist-info` 里拆出包名与版本。
fn split_name_version(raw: &str) -> (String, String) {
    let stem = raw.trim_end_matches(".dist-info");
    let bytes = stem.as_bytes();
    for i in (0..bytes.len()).rev() {
        if bytes[i] == b'-' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit() {
            return (stem[..i].to_owned(), stem[i + 1..].to_owned());
        }
    }
    (stem.to_owned(), String::new())
}

/// 在解包目录里找 first-level 的 `.dist-info`，拿到包名与版本。
fn dist_info_of(dir: &Path) -> Option<(String, String)> {
    sub_dirs(dir)
        .into_iter()
        .find(|p| base_name(p).ends_with(".dist-info"))
        .map(|p| split_name_version(&base_name(&p)))
}

/// uv 全局缓存：把 wheel / sdist / 解包归档都还原成「包 + 版本」。
fn scan_uv_cache(root: &Path, cancel: &Arc<AtomicBool>) -> Result<(Vec<DepPackage>, u64), String> {
    let mut packages: Vec<DepPackage> = Vec::new();
    let mut total = 0u64;

    for bucket in sub_dirs(root) {
        if cancel.load(Ordering::Relaxed) || packages.len() > 3000 {
            break;
        }
        let bucket_name = base_name(&bucket);
        if bucket_name.starts_with("wheels-") || bucket_name.starts_with("sdists-") {
            // 桶 / 索引（pypi 等） / 包名 / 版本
            for index in sub_dirs(&bucket) {
                for pkg in sub_dirs(&index) {
                    let name = base_name(&pkg);
                    for ver in sub_dirs(&pkg) {
                        let raw = base_name(&ver);
                        let version = raw
                            .split('-')
                            .next()
                            .filter(|v| !v.is_empty())
                            .unwrap_or("")
                            .to_owned();
                        let (size, _, modified) = dir_stats(&ver);
                        if size == 0 {
                            continue;
                        }
                        total += size;
                        packages.push(DepPackage {
                            name: name.clone(),
                            version,
                            size,
                            path: ver,
                            modified,
                        });
                    }
                }
            }
        } else if bucket_name.starts_with("archive-") {
            // 桶 / 哈希目录，目录内是解包后的包（含 dist-info）
            for hash_dir in sub_dirs(&bucket) {
                let (size, _, modified) = dir_stats(&hash_dir);
                if size == 0 {
                    continue;
                }
                let (name, version) = dist_info_of(&hash_dir).unwrap_or_else(|| {
                    let raw = base_name(&hash_dir);
                    let short: String = raw.chars().take(8).collect();
                    if hash_dir.join("pyvenv.cfg").exists() {
                        (format!("构建环境 · {short}"), String::new())
                    } else {
                        (format!("{bucket_name}/{short}"), String::new())
                    }
                });
                total += size;
                packages.push(DepPackage {
                    name,
                    version,
                    size,
                    path: hash_dir,
                    modified,
                });
            }
        } else {
            // 其余桶（environments / interpreter / builds …）整体展示
            let (size, _, modified) = dir_stats(&bucket);
            if size == 0 {
                continue;
            }
            total += size;
            packages.push(DepPackage {
                name: bucket_name,
                version: String::new(),
                size,
                path: bucket,
                modified,
            });
        }
    }

    packages.sort_by_key(|x| std::cmp::Reverse(x.size));
    Ok((packages, total))
}

fn is_hashish(name: &str) -> bool {
    name.len() >= 24 && name.chars().all(|c| c.is_ascii_hexdigit())
}

fn scan_versioned(root: &Path, cancel: &Arc<AtomicBool>) -> Result<(Vec<DepPackage>, u64), String> {
    let mut hits: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    for entry in WalkDir::new(root)
        .min_depth(2)
        .max_depth(8)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
    {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if !entry.file_type().is_file() {
            continue;
        }
        let ext = entry
            .path()
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "jar" | "pom" | "nupkg" | "aar") {
            continue;
        }
        if let Some(parent) = entry.path().parent() {
            let parent = if is_hashish(
                parent
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default(),
            ) {
                parent.parent().unwrap_or(parent).to_path_buf()
            } else {
                parent.to_path_buf()
            };
            if seen.insert(parent.clone()) {
                hits.push(parent);
            }
            if hits.len() > 8000 {
                break;
            }
        }
    }

    let mut packages = Vec::with_capacity(hits.len());
    let mut total = 0u64;
    for dir in hits {
        let Ok(rel) = dir.strip_prefix(root) else {
            continue;
        };
        let mut comps: Vec<String> = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().to_string())
            .collect();
        if comps.len() < 2 {
            continue;
        }
        let version = comps.pop().unwrap_or_default();
        let artifact = comps.pop().unwrap_or_else(|| "unknown".to_owned());
        let group = comps.join(".");
        let name = if group.is_empty() {
            artifact
        } else if group.chars().count() > 28 {
            let tail: String = group.chars().skip(group.chars().count() - 22).collect();
            format!("…{tail}:{artifact}")
        } else {
            format!("{group}:{artifact}")
        };
        let (size, _, modified) = dir_stats(&dir);
        total += size;
        packages.push(DepPackage {
            name,
            version,
            size,
            path: dir,
            modified,
        });
    }
    packages.sort_by_key(|x| std::cmp::Reverse(x.size));
    Ok((packages, total))
}

fn split_crate_version(stem: &str) -> (String, String) {
    let bytes = stem.as_bytes();
    for i in (0..bytes.len()).rev() {
        if bytes[i] == b'-' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit() {
            return (stem[..i].to_owned(), stem[i + 1..].to_owned());
        }
    }
    (stem.to_owned(), String::new())
}

fn scan_crates(root: &Path, cancel: &Arc<AtomicBool>) -> Result<(Vec<DepPackage>, u64), String> {
    let mut packages = Vec::new();
    let mut total = 0u64;
    for entry in WalkDir::new(root)
        .min_depth(1)
        .max_depth(4)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
    {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if !entry.file_type().is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy();
        if !name.ends_with(".crate") {
            continue;
        }
        let stem = name.trim_end_matches(".crate");
        let (crate_name, version) = split_crate_version(stem);
        let meta = entry.metadata().ok();
        let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        total += size;
        packages.push(DepPackage {
            name: crate_name,
            version,
            size,
            path: entry.path().to_path_buf(),
            modified: meta.and_then(|m| m.modified().ok()),
        });
        if packages.len() > 8000 {
            break;
        }
    }
    packages.sort_by_key(|x| std::cmp::Reverse(x.size));
    Ok((packages, total))
}

fn go_unescape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '!' {
            if let Some(next) = chars.next() {
                out.extend(next.to_uppercase());
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn scan_go(root: &Path, cancel: &Arc<AtomicBool>) -> Result<(Vec<DepPackage>, u64), String> {
    let mut packages = Vec::new();
    let mut total = 0u64;
    for entry in WalkDir::new(root)
        .min_depth(1)
        .max_depth(7)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
    {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if !entry.file_type().is_dir() {
            continue;
        }
        let Ok(rel) = entry.path().strip_prefix(root) else {
            continue;
        };
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        if rel_str.starts_with("cache") {
            continue;
        }
        let Some((module, version)) = rel_str.rsplit_once('@') else {
            continue;
        };
        if version.is_empty() || module.is_empty() {
            continue;
        }
        let (size, _, modified) = dir_stats(entry.path());
        total += size;
        packages.push(DepPackage {
            name: go_unescape(module),
            version: version.to_owned(),
            size,
            path: entry.path().to_path_buf(),
            modified,
        });
        if packages.len() > 4000 {
            break;
        }
    }
    packages.sort_by_key(|x| std::cmp::Reverse(x.size));
    Ok((packages, total))
}

fn scan_site_packages(
    root: &Path,
    cancel: &Arc<AtomicBool>,
) -> Result<(Vec<DepPackage>, u64), String> {
    let mut versions: Vec<(String, String)> = Vec::new();
    if let Ok(entries) = fs::read_dir(root) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if let Some(rest) = name.strip_suffix(".dist-info") {
                if let Some((pkg, ver)) = rest.rsplit_once('-') {
                    versions.push((pkg.to_ascii_lowercase(), ver.to_owned()));
                }
            }
        }
    }

    let mut packages = Vec::new();
    let mut total = 0u64;
    if let Ok(entries) = fs::read_dir(root) {
        let mut items: Vec<_> = entries.flatten().collect();
        items.sort_by_key(|e| e.file_name());
        for e in items {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let Ok(ft) = e.file_type() else { continue };
            if !ft.is_dir() {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('_') || name.starts_with('.') || name.ends_with(".dist-info") {
                continue;
            }
            let key = name.to_ascii_lowercase().replace('-', "_");
            let version = versions
                .iter()
                .find(|(pkg, _)| *pkg == key || pkg.replace('-', "_") == key)
                .map(|(_, v)| v.clone())
                .unwrap_or_default();
            let (size, _, modified) = dir_stats(&e.path());
            total += size;
            packages.push(DepPackage {
                name,
                version,
                size,
                path: e.path(),
                modified,
            });
        }
    }
    packages.sort_by_key(|x| std::cmp::Reverse(x.size));
    Ok((packages, total))
}

fn node_package(dir: PathBuf, name: String) -> DepPackage {
    let (size, _, modified) = dir_stats(&dir);
    let version = fs::read_to_string(dir.join("package.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| {
            v.get("version")
                .and_then(|x| x.as_str())
                .map(|s| s.to_owned())
        })
        .unwrap_or_default();
    DepPackage {
        name,
        version,
        size,
        path: dir,
        modified,
    }
}

fn scan_node_modules(
    root: &Path,
    cancel: &Arc<AtomicBool>,
) -> Result<(Vec<DepPackage>, u64), String> {
    let mut packages = Vec::new();
    let mut total = 0u64;

    if let Ok(entries) = fs::read_dir(root) {
        let mut items: Vec<_> = entries.flatten().collect();
        items.sort_by_key(|e| e.file_name());
        for e in items {
            if cancel.load(Ordering::Relaxed) || packages.len() > 1200 {
                break;
            }
            let Ok(ft) = e.file_type() else { continue };
            if !ft.is_dir() {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            if let Some(scope) = name.strip_prefix('@') {
                if let Ok(subs) = fs::read_dir(e.path()) {
                    for s in subs.flatten() {
                        if packages.len() > 1200 {
                            break;
                        }
                        if s.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                            let sub = s.file_name().to_string_lossy().to_string();
                            let pkg = node_package(s.path(), format!("@{scope}/{sub}"));
                            total += pkg.size;
                            packages.push(pkg);
                        }
                    }
                }
                continue;
            }
            let pkg = node_package(e.path(), name);
            total += pkg.size;
            packages.push(pkg);
        }
    }
    packages.sort_by_key(|x| std::cmp::Reverse(x.size));
    Ok((packages, total))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cf_deps_{}_{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn parses_versioned_repository() {
        let root = tmp_root("maven");
        let v1 = root.join("com/example/demo/1.2.3");
        fs::create_dir_all(&v1).unwrap();
        fs::write(v1.join("demo-1.2.3.jar"), vec![0u8; 4096]).unwrap();
        fs::write(v1.join("demo-1.2.3.pom"), "<project/>").unwrap();
        let v2 = root.join("com/example/demo/2.0.0");
        fs::create_dir_all(&v2).unwrap();
        fs::write(v2.join("demo-2.0.0.jar"), vec![0u8; 8192]).unwrap();

        let cancel = Arc::new(AtomicBool::new(false));
        let (packages, total) = scan(&root, Layout::Versioned, &cancel).unwrap();
        assert_eq!(packages.len(), 2);
        assert!(packages
            .iter()
            .any(|p| p.name == "com.example:demo" && p.version == "1.2.3"));
        assert!(packages.iter().any(|p| p.version == "2.0.0"));
        assert!(total >= 4096 + 8192);
        // 体积降序
        assert!(packages[0].size >= packages[1].size);
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn parses_gradle_hash_dirs() {
        let root = tmp_root("gradle");
        let dir = root.join("com/acme/lib/3.1.0/abcdef0123456789abcdef0123456789");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("lib-3.1.0.jar"), vec![0u8; 1024]).unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let (packages, _) = scan(&root, Layout::Versioned, &cancel).unwrap();
        assert_eq!(packages.len(), 1);
        assert_eq!(packages[0].name, "com.acme:lib");
        assert_eq!(packages[0].version, "3.1.0");
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn parses_go_module_cache() {
        let root = tmp_root("gomod");
        let dir = root.join("github.com/gin-gonic/gin@v1.9.1");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("gin.go"), vec![0u8; 256]).unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let (packages, total) = scan(&root, Layout::GoMod, &cancel).unwrap();
        assert_eq!(packages.len(), 1);
        assert_eq!(packages[0].name, "github.com/gin-gonic/gin");
        assert_eq!(packages[0].version, "v1.9.1");
        assert_eq!(total, 256);
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn parses_uv_cache_buckets() {
        let root = tmp_root("uvcache");
        for (bucket, bytes) in [("wheels-v5", 4096usize), ("archive-v0", 1024usize)] {
            let dir = root.join(bucket).join("pypi").join("numpy");
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("numpy.whl"), vec![0u8; bytes]).unwrap();
        }
        // 缓存根目录下的散落文件不算桶
        fs::write(root.join("CACHEDIR.TAG"), "x").unwrap();

        let cancel = Arc::new(AtomicBool::new(false));
        let (packages, total) = scan(&root, Layout::Buckets, &cancel).unwrap();
        assert_eq!(packages.len(), 2, "only directories are listed");
        assert_eq!(packages[0].name, "wheels-v5");
        assert!(packages[0].size >= 4096);
        assert!(total >= 5120);
        assert!(packages.iter().all(|p| p.version.is_empty()));
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn parses_uv_cache_packages() {
        let root = tmp_root("uvpkgs");
        // wheels：桶/索引/包/版本
        let wheel = root.join("wheels-v6/pypi/flask/3.1.2-py3-none-any");
        fs::create_dir_all(&wheel).unwrap();
        fs::write(wheel.join("flask-3.1.2-py3-none-any.whl"), vec![0u8; 2048]).unwrap();
        // sdists：桶/索引/包/版本/哈希
        let sdist = root.join("sdists-v9/pypi/docopt/0.6.2/avy1ZqW");
        fs::create_dir_all(&sdist).unwrap();
        fs::write(sdist.join("setup.py"), vec![0u8; 512]).unwrap();
        // archive：桶/哈希/解包内容（靠 dist-info 还原名称与版本）
        let archive = root.join("archive-v0/XfpzJOWnZXtDnVc5dX4Cw");
        fs::create_dir_all(archive.join("authlib-1.9.7.dist-info")).unwrap();
        fs::create_dir_all(archive.join("authlib")).unwrap();
        fs::write(archive.join("authlib/__init__.py"), vec![0u8; 1024]).unwrap();
        // 其余桶整体展示
        let envs = root.join("environments-v2/5fe32724");
        fs::create_dir_all(envs.join("6a5b6ea0")).unwrap();
        fs::write(envs.join("6a5b6ea0/data"), vec![0u8; 256]).unwrap();

        let cancel = Arc::new(AtomicBool::new(false));
        let (packages, total) = scan(&root, Layout::UvCache, &cancel).unwrap();
        assert!(
            packages
                .iter()
                .any(|p| p.name == "flask" && p.version == "3.1.2"),
            "{packages:?}"
        );
        assert!(packages
            .iter()
            .any(|p| p.name == "docopt" && p.version == "0.6.2"));
        assert!(packages
            .iter()
            .any(|p| p.name == "authlib" && p.version == "1.9.7"));
        assert!(packages.iter().any(|p| p.name == "environments-v2"));
        assert!(total >= 2048 + 512 + 1024 + 256);
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn parses_node_modules_with_scopes() {
        let root = tmp_root("node");
        for (name, version, bytes) in [
            ("react", "18.2.0", 512usize),
            ("@types/node", "20.0.0", 256),
        ] {
            let dir = root.join(name);
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join("package.json"),
                format!("{{\"version\":\"{version}\"}}"),
            )
            .unwrap();
            fs::write(dir.join("index.js"), vec![0u8; bytes]).unwrap();
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let (packages, total) = scan(&root, Layout::NodeModules, &cancel).unwrap();
        assert_eq!(packages.len(), 2);
        assert!(packages
            .iter()
            .any(|p| p.name == "@types/node" && p.version == "20.0.0"));
        assert!(total >= 768);
        fs::remove_dir_all(&root).ok();
    }
}
