//! 配置持久化（白名单、根目录、清理方式、外观等）。

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeleteMode {
    Trash,
    Permanent,
}

impl DeleteMode {
    pub fn label(self, lang: crate::i18n::Lang) -> &'static str {
        match self {
            DeleteMode::Trash => crate::i18n::t(lang, "移到回收站（可恢复）"),
            DeleteMode::Permanent => crate::i18n::t(lang, "永久删除（不可恢复）"),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppConfig {
    /// 界面语言（旧配置文件缺这个字段时按中文处理）
    #[serde(default)]
    pub lang: crate::i18n::Lang,
    pub whitelist: Vec<PathBuf>,
    pub roots: Vec<PathBuf>,
    pub theme_dark: bool,
    pub delete_mode: DeleteMode,
    pub max_depth: usize,
    pub skip_hidden: bool,
    pub min_size_mb: u64,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            lang: crate::i18n::Lang::Zh,
            whitelist: Vec::new(),
            roots: Vec::new(),
            theme_dark: false,
            delete_mode: DeleteMode::Trash,
            max_depth: 7,
            skip_hidden: true,
            min_size_mb: 0,
        }
    }
}

impl AppConfig {
    pub fn path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("cleandevs").join("config.json")
    }

    /// 旧版（CleanForge）配置路径，仅用于兼容读取；不写入。
    fn legacy_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("cleanforge").join("config.json")
    }

    pub fn load() -> Self {
        let text =
            fs::read_to_string(Self::path()).or_else(|_| fs::read_to_string(Self::legacy_path()));
        let Ok(text) = text else {
            return Self::default();
        };
        serde_json::from_str::<Self>(&text).unwrap_or_default()
    }

    pub fn save(&self) {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_config_without_lang_still_loads() {
        // 旧版本没有 lang 字段，也没有 denies unknown 字段限制
        let legacy = r#"{
            "whitelist": ["/tmp/protected"],
            "roots": ["/tmp/code"],
            "theme_dark": true,
            "delete_mode": "Permanent",
            "max_depth": 5,
            "skip_hidden": false,
            "scan_on_start": true,
            "min_size_mb": 10
        }"#;
        let cfg: AppConfig = serde_json::from_str(legacy).expect("旧配置应能解析");
        assert_eq!(cfg.lang, crate::i18n::Lang::Zh);
        assert_eq!(cfg.roots.len(), 1);
        assert_eq!(cfg.whitelist.len(), 1);
        assert_eq!(cfg.max_depth, 5);
        assert_eq!(cfg.delete_mode, DeleteMode::Permanent);
    }
}
