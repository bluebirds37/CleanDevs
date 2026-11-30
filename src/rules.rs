//! 产物识别规则库：根据目录名 + 项目特征判断「这是哪种语言的可清理产物」。

use crate::model::{ArtifactKind, Lang};

#[derive(Clone, Debug)]
pub struct EntryInfo {
    pub name: String,
    pub is_dir: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Signals {
    pub langs: Vec<Lang>,
    pub managers: Vec<&'static str>,
}

impl Signals {
    pub fn is_empty(&self) -> bool {
        self.langs.is_empty() && self.managers.is_empty()
    }

    pub fn has(&self, lang: Lang) -> bool {
        self.langs.contains(&lang)
    }

    fn push_lang(&mut self, lang: Lang) {
        if !self.langs.contains(&lang) {
            self.langs.push(lang);
        }
    }

    fn push_manager(&mut self, manager: &'static str) {
        if !self.managers.contains(&manager) {
            self.managers.push(manager);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Rule {
    pub lang: Lang,
    pub kind: ArtifactKind,
    pub label: &'static str,
}

fn rule(lang: Lang, kind: ArtifactKind, label: &'static str) -> Rule {
    Rule { lang, kind, label }
}

/// 虚拟环境规则：按项目使用的包管理器给出「怎么恢复」的提示。
fn venv_rule(sig: &Signals) -> Rule {
    let label = if sig.managers.contains(&"uv") {
        "uv 虚拟环境（uv sync 可恢复）"
    } else if sig.managers.contains(&"poetry") {
        "Poetry 虚拟环境（poetry install 可恢复）"
    } else if sig.managers.contains(&"pipenv") {
        "Pipenv 虚拟环境（pipenv sync 可恢复）"
    } else {
        "Python 虚拟环境"
    };
    rule(Lang::Python, ArtifactKind::Env, label)
}

/// 无论项目类型都绝不进入的目录（体积大且无产物价值）。
pub const HARD_SKIP: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    ".idea",
    ".vscode",
    ".Trash",
    ".Spotlight-V100",
    ".fseventsd",
    ".DocumentRevisions-V100",
    ".TemporaryItems",
];

/// 位于用户主目录一级、体积巨大且与开发无关的目录。
pub const HOME_NOISE: &[&str] = &[
    "Library",
    "Applications",
    "Music",
    "Movies",
    "Pictures",
    "Public",
    ".Trash",
    ".cargo",
    ".rustup",
    ".npm",
    ".gradle",
    ".m2",
    ".cache",
    ".local",
    "go",
    ".nvm",
    ".pyenv",
    ".conda",
];

/// 从某一目录的直接子项判断项目技术栈。
pub fn detect(entries: &[EntryInfo]) -> Signals {
    let mut s = Signals::default();
    for e in entries {
        if e.is_dir {
            let n = e.name.as_str();
            match n {
                "node_modules" => {
                    s.push_lang(Lang::Node);
                    s.push_manager("npm");
                }
                ".mvn" => {
                    s.push_lang(Lang::Java);
                    s.push_manager("Maven");
                }
                ".gradle" => {
                    s.push_lang(Lang::Java);
                    s.push_manager("Gradle");
                }
                "src" | "app" => {}
                _ => {
                    if n.ends_with(".xcodeproj") || n.ends_with(".xcworkspace") {
                        s.push_lang(Lang::Swift);
                        s.push_manager("Xcode");
                    }
                }
            }
            continue;
        }
        let name = e.name.as_str();
        let lower = name.to_ascii_lowercase();
        match lower.as_str() {
            "package.json" => {
                s.push_lang(Lang::Node);
                s.push_manager("npm");
            }
            "pnpm-lock.yaml" | "pnpm-workspace.yaml" => s.push_manager("pnpm"),
            "yarn.lock" => s.push_manager("yarn"),
            "bun.lockb" | "bun.lock" => s.push_manager("bun"),
            "tsconfig.json" => s.push_lang(Lang::Node),
            "pom.xml" => {
                s.push_lang(Lang::Java);
                s.push_manager("Maven");
            }
            "build.gradle" | "build.gradle.kts" | "settings.gradle" | "settings.gradle.kts" => {
                s.push_lang(Lang::Java);
                s.push_manager("Gradle");
            }
            "cargo.toml" => {
                s.push_lang(Lang::Rust);
                s.push_manager("Cargo");
            }
            "go.mod" => {
                s.push_lang(Lang::Go);
                s.push_manager("go mod");
            }
            "pyproject.toml" => {
                s.push_lang(Lang::Python);
                s.push_manager("pyproject");
            }
            "setup.py" | "setup.cfg" => {
                s.push_lang(Lang::Python);
                s.push_manager("setuptools");
            }
            "requirements.txt" => {
                s.push_lang(Lang::Python);
                s.push_manager("pip");
            }
            "pipfile" | "pipfile.lock" => {
                s.push_lang(Lang::Python);
                s.push_manager("pipenv");
            }
            "poetry.lock" => {
                s.push_lang(Lang::Python);
                s.push_manager("poetry");
            }
            "uv.lock" | "uv.toml" => {
                s.push_lang(Lang::Python);
                s.push_manager("uv");
            }
            "environment.yml" => {
                s.push_lang(Lang::Python);
                s.push_manager("conda");
            }
            "cmakelists.txt" => {
                s.push_lang(Lang::Cpp);
                s.push_manager("CMake");
            }
            "makefile" => {
                s.push_lang(Lang::Cpp);
                s.push_manager("Make");
            }
            "package.swift" => {
                s.push_lang(Lang::Swift);
                s.push_manager("SwiftPM");
            }
            "podfile" => {
                s.push_lang(Lang::Swift);
                s.push_manager("CocoaPods");
            }
            "pubspec.yaml" => {
                s.push_lang(Lang::Dart);
                s.push_manager("pub");
            }
            "composer.json" => {
                s.push_lang(Lang::Php);
                s.push_manager("Composer");
            }
            "gemfile" => {
                s.push_lang(Lang::Ruby);
                s.push_manager("Bundler");
            }
            "mix.exs" => {
                s.push_lang(Lang::Other);
                s.push_manager("Mix");
            }
            _ => {
                if lower.ends_with(".csproj")
                    || lower.ends_with(".sln")
                    || lower.ends_with(".fsproj")
                    || lower.ends_with(".vbproj")
                {
                    s.push_lang(Lang::DotNet);
                    s.push_manager("NuGet");
                } else if lower.ends_with(".xcodeproj") {
                    s.push_lang(Lang::Swift);
                    s.push_manager("Xcode");
                }
            }
        }
    }
    s
}

/// 判断子目录是否是可清理产物。
pub fn classify(name: &str, sig: &Signals) -> Option<Rule> {
    let lower = name.to_ascii_lowercase();

    // 1) 强特征：目录名本身足够独特，无需项目证据
    let strong = match lower.as_str() {
        "node_modules" => Some(rule(Lang::Node, ArtifactKind::Deps, "npm 依赖目录")),
        "__pycache__" => Some(rule(Lang::Python, ArtifactKind::Cache, "Python 字节码缓存")),
        ".pytest_cache" => Some(rule(Lang::Python, ArtifactKind::Test, "pytest 缓存")),
        ".mypy_cache" => Some(rule(Lang::Python, ArtifactKind::Cache, "mypy 缓存")),
        ".ruff_cache" => Some(rule(Lang::Python, ArtifactKind::Cache, "ruff 缓存")),
        ".pytype" => Some(rule(Lang::Python, ArtifactKind::Cache, "pytype 缓存")),
        ".venv" => Some(venv_rule(sig)),
        ".tox" => Some(rule(Lang::Python, ArtifactKind::Env, "tox 测试环境")),
        ".nox" => Some(rule(Lang::Python, ArtifactKind::Env, "nox 测试环境")),
        ".next" => Some(rule(Lang::Node, ArtifactKind::Build, "Next.js 构建产物")),
        ".nuxt" => Some(rule(Lang::Node, ArtifactKind::Build, "Nuxt 构建产物")),
        ".output" => Some(rule(Lang::Node, ArtifactKind::Build, "Nitro 输出目录")),
        ".svelte-kit" => Some(rule(Lang::Node, ArtifactKind::Build, "SvelteKit 产物")),
        ".astro" => Some(rule(Lang::Node, ArtifactKind::Build, "Astro 产物")),
        ".angular" => Some(rule(Lang::Node, ArtifactKind::Cache, "Angular 缓存")),
        ".turbo" => Some(rule(Lang::Node, ArtifactKind::Cache, "Turborepo 缓存")),
        ".parcel-cache" => Some(rule(Lang::Node, ArtifactKind::Cache, "Parcel 缓存")),
        ".vite" => Some(rule(Lang::Node, ArtifactKind::Cache, "Vite 缓存")),
        ".webpack" => Some(rule(Lang::Node, ArtifactKind::Cache, "Webpack 缓存")),
        ".eslintcache" => Some(rule(Lang::Node, ArtifactKind::Cache, "ESLint 缓存")),
        ".expo" => Some(rule(Lang::Node, ArtifactKind::Build, "Expo 产物")),
        "bower_components" => Some(rule(Lang::Node, ArtifactKind::Deps, "Bower 依赖")),
        ".gradle" => Some(rule(Lang::Java, ArtifactKind::Cache, "Gradle 项目缓存")),
        ".dart_tool" => Some(rule(Lang::Dart, ArtifactKind::Cache, "Dart 工具缓存")),
        "pods" => Some(rule(Lang::Swift, ArtifactKind::Deps, "CocoaPods 依赖")),
        "deriveddata" => Some(rule(Lang::Swift, ArtifactKind::Build, "Xcode 派生数据")),
        ".stack-work" => Some(rule(Lang::Other, ArtifactKind::Build, "Haskell 构建产物")),
        ".terraform" => Some(rule(Lang::Other, ArtifactKind::Cache, "Terraform 插件缓存")),
        "cmakefiles" => Some(rule(Lang::Cpp, ArtifactKind::Build, "CMake 中间产物")),
        _ => None,
    };
    if strong.is_some() {
        return strong;
    }

    // 2) 后缀特征
    if lower.ends_with(".egg-info") {
        return Some(rule(
            Lang::Python,
            ArtifactKind::Publish,
            "Python 打包元数据",
        ));
    }
    if lower.starts_with("cmake-build-") {
        return Some(rule(Lang::Cpp, ArtifactKind::Build, "CLion 构建目录"));
    }

    // 3) 需要项目证据的通用名称
    match lower.as_str() {
        "target" => {
            if sig.has(Lang::Rust) {
                Some(rule(Lang::Rust, ArtifactKind::Build, "Cargo 构建产物"))
            } else if sig.has(Lang::Java) {
                Some(rule(Lang::Java, ArtifactKind::Build, "Maven 构建产物"))
            } else if sig.has(Lang::Dart) {
                Some(rule(Lang::Dart, ArtifactKind::Build, "Dart 构建产物"))
            } else {
                None
            }
        }
        "build" => {
            if sig.has(Lang::Dart) {
                Some(rule(Lang::Dart, ArtifactKind::Build, "Flutter 构建产物"))
            } else if sig.has(Lang::Java) {
                Some(rule(Lang::Java, ArtifactKind::Build, "Gradle 构建产物"))
            } else if sig.has(Lang::Cpp) {
                Some(rule(Lang::Cpp, ArtifactKind::Build, "编译输出目录"))
            } else if sig.has(Lang::Swift) {
                Some(rule(Lang::Swift, ArtifactKind::Build, "Xcode 构建目录"))
            } else if sig.has(Lang::Node) {
                Some(rule(Lang::Node, ArtifactKind::Build, "前端构建产物"))
            } else if sig.has(Lang::Python) {
                Some(rule(Lang::Python, ArtifactKind::Publish, "Python 构建产物"))
            } else if sig.has(Lang::DotNet) {
                Some(rule(Lang::DotNet, ArtifactKind::Build, "MSBuild 输出"))
            } else {
                None
            }
        }
        "dist" => {
            if sig.has(Lang::Node) {
                Some(rule(Lang::Node, ArtifactKind::Publish, "打包输出目录"))
            } else if sig.has(Lang::Python) {
                Some(rule(Lang::Python, ArtifactKind::Publish, "Python 分发包"))
            } else if sig.has(Lang::Rust) {
                Some(rule(Lang::Rust, ArtifactKind::Publish, "打包输出目录"))
            } else {
                None
            }
        }
        "out" => {
            if sig.has(Lang::Java) {
                Some(rule(Lang::Java, ArtifactKind::Build, "IntelliJ 编译输出"))
            } else if sig.has(Lang::Python) {
                Some(rule(Lang::Python, ArtifactKind::Publish, "打包输出目录"))
            } else {
                None
            }
        }
        "bin" | "obj" => {
            if sig.has(Lang::DotNet) {
                Some(rule(Lang::DotNet, ArtifactKind::Build, "MSBuild 中间产物"))
            } else {
                None
            }
        }
        "vendor" => {
            if sig.has(Lang::Go) {
                Some(rule(Lang::Go, ArtifactKind::Deps, "Go vendor 依赖"))
            } else if sig.has(Lang::Php) {
                Some(rule(Lang::Php, ArtifactKind::Deps, "Composer 依赖"))
            } else if sig.has(Lang::Ruby) {
                Some(rule(Lang::Ruby, ArtifactKind::Deps, "Bundler 依赖"))
            } else {
                None
            }
        }
        "venv" => {
            if sig.has(Lang::Python) {
                Some(venv_rule(sig))
            } else {
                None
            }
        }
        "coverage" | "htmlcov" => Some(rule(
            sig.langs.first().copied().unwrap_or(Lang::Other),
            ArtifactKind::Test,
            "覆盖率报告",
        )),
        ".build" => {
            if sig.has(Lang::Swift) {
                Some(rule(Lang::Swift, ArtifactKind::Build, "SwiftPM 构建目录"))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// 主目录一级噪声目录过滤。
pub fn is_home_noise(path: &std::path::Path, depth: usize) -> bool {
    if depth > 1 {
        return false;
    }
    let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
        return false;
    };
    HOME_NOISE.contains(&name)
}
