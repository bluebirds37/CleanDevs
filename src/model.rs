//! 领域模型与格式化辅助。

use std::path::PathBuf;
use std::time::SystemTime;

use chrono::{DateTime, Local};
use egui::Color32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Lang {
    Node,
    Java,
    Python,
    Go,
    Rust,
    DotNet,
    Cpp,
    Swift,
    Dart,
    Php,
    Ruby,
    Other,
}

impl Lang {
    pub const ALL: [Lang; 12] = [
        Lang::Node,
        Lang::Java,
        Lang::Python,
        Lang::Go,
        Lang::Rust,
        Lang::DotNet,
        Lang::Cpp,
        Lang::Swift,
        Lang::Dart,
        Lang::Php,
        Lang::Ruby,
        Lang::Other,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Lang::Node => "Node / 前端",
            Lang::Java => "Java / JVM",
            Lang::Python => "Python",
            Lang::Go => "Go",
            Lang::Rust => "Rust",
            Lang::DotNet => ".NET",
            Lang::Cpp => "C / C++",
            Lang::Swift => "Swift / iOS",
            Lang::Dart => "Dart / Flutter",
            Lang::Php => "PHP",
            Lang::Ruby => "Ruby",
            Lang::Other => "其他",
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Lang::Node => "JS",
            Lang::Java => "JVM",
            Lang::Python => "PY",
            Lang::Go => "GO",
            Lang::Rust => "RS",
            Lang::DotNet => ".NET",
            Lang::Cpp => "C++",
            Lang::Swift => "iOS",
            Lang::Dart => "DART",
            Lang::Php => "PHP",
            Lang::Ruby => "RB",
            Lang::Other => "—",
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            Lang::Node => Color32::from_rgb(0x4E, 0x9A, 0x52),
            Lang::Java => Color32::from_rgb(0xD9, 0x6B, 0x1E),
            Lang::Python => Color32::from_rgb(0x2F, 0x76, 0xB5),
            Lang::Go => Color32::from_rgb(0x0E, 0x9E, 0xBE),
            Lang::Rust => Color32::from_rgb(0xB5, 0x5B, 0x2E),
            Lang::DotNet => Color32::from_rgb(0x6A, 0x45, 0xC8),
            Lang::Cpp => Color32::from_rgb(0x2C, 0x5E, 0xA8),
            Lang::Swift => Color32::from_rgb(0xE0, 0x5A, 0x2B),
            Lang::Dart => Color32::from_rgb(0x14, 0x8F, 0xC9),
            Lang::Php => Color32::from_rgb(0x6C, 0x6F, 0xB5),
            Lang::Ruby => Color32::from_rgb(0xC0, 0x3A, 0x35),
            Lang::Other => Color32::from_rgb(0x7A, 0x83, 0x93),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ArtifactKind {
    Deps,
    Build,
    Cache,
    Env,
    Publish,
    Test,
}

impl ArtifactKind {
    pub const ALL: [ArtifactKind; 6] = [
        ArtifactKind::Deps,
        ArtifactKind::Build,
        ArtifactKind::Cache,
        ArtifactKind::Env,
        ArtifactKind::Publish,
        ArtifactKind::Test,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ArtifactKind::Deps => "依赖目录",
            ArtifactKind::Build => "编译产物",
            ArtifactKind::Cache => "缓存文件",
            ArtifactKind::Env => "虚拟环境",
            ArtifactKind::Publish => "打包产物",
            ArtifactKind::Test => "测试/覆盖率",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            ArtifactKind::Deps => "依赖",
            ArtifactKind::Build => "编译",
            ArtifactKind::Cache => "缓存",
            ArtifactKind::Env => "环境",
            ArtifactKind::Publish => "打包",
            ArtifactKind::Test => "测试",
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            ArtifactKind::Deps => Color32::from_rgb(0x3B, 0x82, 0xF6),
            ArtifactKind::Build => Color32::from_rgb(0xF5, 0x9E, 0x0B),
            ArtifactKind::Cache => Color32::from_rgb(0x8B, 0x5C, 0xF6),
            ArtifactKind::Env => Color32::from_rgb(0x10, 0xB9, 0x81),
            ArtifactKind::Publish => Color32::from_rgb(0xEC, 0x48, 0x99),
            ArtifactKind::Test => Color32::from_rgb(0x0E, 0xA5, 0xE9),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Artifact {
    pub path: PathBuf,
    pub name: String,
    pub label: &'static str,
    pub lang: Lang,
    pub kind: ArtifactKind,
    pub project: String,
    pub project_path: PathBuf,
    pub size: u64,
    pub files: u64,
    pub modified: Option<SystemTime>,
    pub checked: bool,
    pub protected: bool,
    pub sized: bool,
}

impl Artifact {
    pub fn selectable(&self) -> bool {
        !self.protected
    }
}

#[derive(Clone, Debug)]
pub struct Project {
    pub name: String,
    pub path: PathBuf,
    pub langs: Vec<Lang>,
    pub managers: Vec<&'static str>,
    pub artifact_count: usize,
    pub artifact_size: u64,
    pub files: u64,
    pub modified: Option<SystemTime>,
}

impl Project {
    pub fn stack_text(&self) -> String {
        if self.managers.is_empty() {
            self.langs
                .iter()
                .map(|l| l.tag())
                .collect::<Vec<_>>()
                .join(" · ")
        } else {
            self.managers.join(" · ")
        }
    }
}

// ------------------------------------------------------------ 格式化

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut idx = 0;
    while value >= 1024.0 && idx < UNITS.len() - 1 {
        value /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{} B", bytes)
    } else if value >= 100.0 {
        format!("{:.0} {}", value, UNITS[idx])
    } else if value >= 10.0 {
        format!("{:.1} {}", value, UNITS[idx])
    } else {
        format!("{:.2} {}", value, UNITS[idx])
    }
}

pub fn human_count(lang: crate::i18n::Lang, n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 10_000 && lang == crate::i18n::Lang::Zh {
        format!("{:.1}万", n as f64 / 10_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

pub fn date_text(t: Option<SystemTime>) -> String {
    match t {
        Some(t) => {
            let dt: DateTime<Local> = t.into();
            dt.format("%Y-%m-%d %H:%M").to_string()
        }
        None => "—".to_owned(),
    }
}

pub fn day_text(t: Option<SystemTime>) -> String {
    match t {
        Some(t) => {
            let dt: DateTime<Local> = t.into();
            dt.format("%Y-%m-%d").to_string()
        }
        None => "—".to_owned(),
    }
}

pub fn ago_text(lang: crate::i18n::Lang, t: Option<SystemTime>) -> String {
    use crate::i18n::{fmt, t as tr};
    let Some(t) = t else {
        return "—".to_owned();
    };
    let now = SystemTime::now();
    let secs = match now.duration_since(t) {
        Ok(d) => d.as_secs(),
        Err(_) => return tr(lang, "刚刚").to_owned(),
    };
    let mins = secs / 60;
    if mins < 1 {
        tr(lang, "刚刚").to_owned()
    } else if mins < 60 {
        fmt(lang, "{0} 分钟前", &[&mins])
    } else if mins < 60 * 24 {
        fmt(lang, "{0} 小时前", &[&(mins / 60)])
    } else if mins < 60 * 24 * 30 {
        fmt(lang, "{0} 天前", &[&(mins / (60 * 24))])
    } else if mins < 60 * 24 * 365 {
        fmt(lang, "{0} 个月前", &[&(mins / (60 * 24 * 30))])
    } else {
        fmt(lang, "{0} 年前", &[&(mins / (60 * 24 * 365))])
    }
}
