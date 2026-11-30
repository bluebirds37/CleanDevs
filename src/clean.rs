//! 安全删除：回收站 / 永久删除，并带基础防护校验。

use std::path::{Component, Path, PathBuf};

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
