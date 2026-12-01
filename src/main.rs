// CleanDevs —— 跨平台开发产物清理与依赖库管理工具
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]

mod anim;
mod app;
mod clean;
mod config;
mod deps;
mod i18n;
mod logo;
mod model;
mod rules;
mod scan;
mod theme;
mod views;

use eframe::egui;

fn main() -> eframe::Result<()> {
    if std::env::args().skip(1).any(|a| a == "--scan-report") {
        return scan_report();
    }
    if std::env::args().skip(1).any(|a| a == "--deps-report") {
        return deps_report();
    }

    let cfg = config::AppConfig::load();
    let title = i18n::t(cfg.lang, "CleanDevs · 开发产物扫描清理与依赖管家");

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1380.0, 880.0])
            .with_min_inner_size([1120.0, 700.0])
            .with_title(title)
            .with_icon(app_icon()),
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "CleanDevs",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}

/// 窗口图标：与 assets/logo.svg 同一套几何（见 logo.rs）。
fn app_icon() -> egui::IconData {
    logo::icon(256)
}

/// 无界面扫描报告：`cleandevs --scan-report`
/// 便于在终端 / CI 中验证扫描结果，也用于无显示环境下的端到端自检。
fn scan_report() -> eframe::Result<()> {
    use std::sync::atomic::Ordering;
    use std::time::Duration;

    use crate::model::{human_size, Lang};

    let mut cfg = config::AppConfig::load();
    if cfg.roots.is_empty() {
        cfg.roots = scan::default_roots();
    }
    println!("CleanDevs 扫描报告");
    println!("扫描根目录：");
    for root in &cfg.roots {
        println!("  · {}", root.display());
    }
    println!(
        "参数：最大深度 {} · 跳过隐藏目录 {} · 白名单 {} 条",
        cfg.max_depth,
        if cfg.skip_hidden { "是" } else { "否" },
        cfg.whitelist.len()
    );

    let opts = scan::ScanOptions {
        roots: cfg.roots.clone(),
        whitelist: cfg.whitelist.clone(),
        max_depth: cfg.max_depth,
        skip_hidden: cfg.skip_hidden,
    };
    let handle = scan::start(opts, egui::Context::default());

    let mut tick = 0;
    let result = loop {
        if let Some(result) = handle.poll() {
            break result;
        }
        tick += 1;
        if tick % 20 == 0 {
            println!(
                "  … {} 个目录 / {} 个产物（{}）",
                handle.progress.dirs.load(Ordering::Relaxed),
                handle.progress.artifacts.load(Ordering::Relaxed),
                handle.progress.phase()
            );
        }
        std::thread::sleep(Duration::from_millis(150));
    };

    let total: u64 = result.artifacts.iter().map(|a| a.size).sum();
    let files: u64 = result.artifacts.iter().map(|a| a.files).sum();
    println!();
    println!(
        "扫描完成：{} 个项目 · {} 个产物目录 · {} 个产物文件 · 可回收 {} · 用时 {:.1}s",
        result.projects.len(),
        result.artifacts.len(),
        files,
        human_size(total),
        result.elapsed
    );

    if !result.artifacts.is_empty() {
        println!("\n按语言分布：");
        let mut by_lang: Vec<(Lang, u64, usize)> = Vec::new();
        for lang in Lang::ALL {
            let items: Vec<_> = result.artifacts.iter().filter(|a| a.lang == lang).collect();
            if !items.is_empty() {
                by_lang.push((lang, items.iter().map(|a| a.size).sum(), items.len()));
            }
        }
        by_lang.sort_by_key(|x| std::cmp::Reverse(x.1));
        for (lang, size, count) in by_lang {
            println!(
                "  {:<12} {:>10}  {} 个目录",
                lang.label(),
                human_size(size),
                count
            );
        }

        println!("\n体积 Top 10：");
        let mut top = result.artifacts.clone();
        top.sort_by_key(|x| std::cmp::Reverse(x.size));
        for a in top.iter().take(10) {
            println!(
                "  {:>10}  {:<16} {:<8} {}",
                human_size(a.size),
                a.name,
                a.lang.tag(),
                a.path.display()
            );
        }
    }

    let stores = crate::deps::discover();
    println!("\n发现依赖仓库 {} 个：", stores.len());
    for s in stores.iter().take(12) {
        println!("  · {:<14} {}", s.eco.label(), s.path.display());
    }
    if stores.len() > 12 {
        println!("  … 其余 {} 个", stores.len() - 12);
    }

    Ok(())
}

/// 依赖库报告：`cleandevs --deps-report`
/// 逐个扫描全局依赖仓库并列出包，便于在终端验证解析结果（也用于 CI）。
fn deps_report() -> eframe::Result<()> {
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;

    use crate::model::human_size;

    let stores = crate::deps::discover();
    println!("CleanDevs 依赖库报告（仅全局仓库）");
    println!("共 {} 个仓库\n", stores.len());
    let mut grand = 0u64;
    for store in &stores {
        let cancel = Arc::new(AtomicBool::new(false));
        match crate::deps::scan(&store.path, store.layout, &cancel) {
            Ok((packages, total)) => {
                grand += total;
                println!(
                    "{} · {} · {} 个包 · {}",
                    store.eco.label(),
                    store.path.display(),
                    packages.len(),
                    human_size(total)
                );
                for p in packages.iter().take(6) {
                    let ver = if p.version.is_empty() {
                        "-".to_owned()
                    } else {
                        p.version.clone()
                    };
                    println!("    {:>10}  {:<28} {}", human_size(p.size), p.name, ver);
                }
                if packages.len() > 6 {
                    println!("    … 其余 {} 个", packages.len() - 6);
                }
            }
            Err(err) => println!("{} · {} · {}", store.eco.label(), store.path.display(), err),
        }
        println!();
    }
    println!("合计占用：{}", human_size(grand));
    Ok(())
}
