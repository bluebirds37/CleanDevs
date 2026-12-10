//! 轻量 i18n：以中文原文作为键，运行时按当前语言查表。
//!
//! 之所以用中文原文当键：源码里始终能直接读懂界面文案，翻译集中在
//! `ROWS` 一张表里，新增语言只需加一列。占位符统一写成 `{0}` / `{1}`，
//! 这样不同语言可以自由调整语序。

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    /// 简体中文
    #[default]
    Zh,
    /// English
    En,
    /// 한국어
    Ko,
    /// 日本語
    Ja,
}

impl Lang {
    pub const ALL: [Lang; 4] = [Lang::Zh, Lang::En, Lang::Ko, Lang::Ja];

    /// 菜单里显示的自称。
    pub fn native(self) -> &'static str {
        match self {
            Lang::Zh => "简体中文",
            Lang::En => "English",
            Lang::Ko => "한국어",
            Lang::Ja => "日本語",
        }
    }

    /// 紧凑徽标，用在按钮和语言切换上。
    pub fn badge(self) -> &'static str {
        match self {
            Lang::Zh => "中",
            Lang::En => "EN",
            Lang::Ko => "한",
            Lang::Ja => "日",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::Zh => "zh-CN",
            Lang::En => "en-US",
            Lang::Ko => "ko-KR",
            Lang::Ja => "ja-JP",
        }
    }

    /// 从 `LANG` / `LC_ALL` 环境变量猜测系统语言，猜不到就中文。
    pub fn detect() -> Self {
        let raw = std::env::var("LC_ALL")
            .or_else(|_| std::env::var("LANG"))
            .unwrap_or_default()
            .to_ascii_lowercase();
        if raw.starts_with("ko") {
            Lang::Ko
        } else if raw.starts_with("ja") {
            Lang::Ja
        } else if raw.starts_with("en") {
            Lang::En
        } else {
            Lang::Zh
        }
    }
}

/// (中文, English, 한국어, 日本語)
type Row = (&'static str, &'static str, &'static str, &'static str);

fn index() -> &'static HashMap<&'static str, &'static Row> {
    static INDEX: OnceLock<HashMap<&'static str, &'static Row>> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut map = HashMap::with_capacity(ROWS.len());
        for row in ROWS {
            map.insert(row.0, row);
        }
        map
    })
}

/// 取翻译。找不到条目时原样返回中文，保证不会出现空白界面。
pub fn t(lang: Lang, zh: &str) -> &str {
    let Some(row) = index().get(zh) else {
        return zh;
    };
    match lang {
        Lang::Zh => row.0,
        Lang::En => row.1,
        Lang::Ko => row.2,
        Lang::Ja => row.3,
    }
}

/// 带占位符的翻译 + 填充，占位符写作 `{0}` `{1}`，允许译文调整语序。
pub fn fmt(lang: Lang, zh: &str, args: &[&dyn std::fmt::Display]) -> String {
    let tmpl = t(lang, zh);
    let mut out = String::with_capacity(tmpl.len() + 16);
    let mut rest = tmpl;
    loop {
        let Some(open) = rest.find('{') else {
            out.push_str(rest);
            break;
        };
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            out.push_str(&rest[open..]);
            break;
        };
        match after[..close].parse::<usize>() {
            Ok(n) if args.get(n).is_some() => {
                out.push_str(&args[n].to_string());
                rest = &after[close + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out
}

/// 词条是否已登记（用于语言完整度自检）。
pub fn known(zh: &str) -> bool {
    index().contains_key(zh)
}

pub fn entry_count() -> usize {
    index().len()
}

/// 供测试与文档使用：所有已登记的键。
pub fn keys() -> impl Iterator<Item = &'static str> {
    ROWS.iter().map(|r| r.0)
}

pub const ROWS: &[Row] = &[
    (" 层", " levels", " 단계", " 階層"),
    ("/、/System、/usr、/bin、/etc、/Library 等系统目录", "System dirs: /, /System, /usr, /bin, /etc, /Library", "시스템 폴더: /, /System, /usr, /bin, /etc, /Library", "システム領域：/、/System、/usr、/bin、/etc、/Library"),
    ("Angular 缓存", "Angular cache", "Angular 캐시", "Angular キャッシュ"),
    ("Astro 产物", "Astro output", "Astro 산출물", "Astro 生成物"),
    ("Bower 依赖", "Bower dependencies", "Bower 의존성", "Bower 依存"),
    ("Bundler 依赖", "Bundler dependencies", "Bundler 의존성", "Bundler 依存"),
    ("CLion 构建目录", "CLion build folder", "CLion 빌드 폴더", "CLion ビルドフォルダ"),
    ("CMake 中间产物", "CMake intermediates", "CMake 중간 산출물", "CMake 中間生成物"),
    ("Cargo 包缓存", "Cargo registry cache", "Cargo 레지스트리 캐시", "Cargo レジストリキャッシュ"),
    ("Cargo 构建产物", "Cargo build output", "Cargo 빌드 산출물", "Cargo ビルド生成物"),
    ("CleanDevs · 开发产物扫描清理与依赖管家", "CleanDevs · Build artifact cleaner & dependency manager", "CleanDevs · 빌드 산출물 정리 & 의존성 관리", "CleanDevs · 生成物クリーナー＆依存管理"),
    ("CleanDevs 不会自动扫描。添加目录后手动开始，扫描只读取元数据，清理默认进回收站。", "CleanDevs never scans on its own. Add a folder, start manually; scanning only reads metadata and cleanup goes to Trash by default.", "CleanDevs는 자동으로 스캔하지 않습니다. 폴더를 추가하고 직접 시작하세요. 스캔은 메타데이터만 읽고 정리는 기본적으로 휴지통으로 갑니다.", "CleanDevs は自動スキャンしません。フォルダを追加して手動で開始します。スキャンはメタデータのみを読み、整理は既定でゴミ箱へ移動します。"),
    ("CocoaPods 依赖", "CocoaPods dependencies", "CocoaPods 의존성", "CocoaPods 依存"),
    ("Composer 依赖", "Composer dependencies", "Composer 의존성", "Composer 依存"),
    ("Composer 缓存", "Composer cache", "Composer 캐시", "Composer キャッシュ"),
    ("Dart 工具缓存", "Dart tool cache", "Dart 도구 캐시", "Dart ツールキャッシュ"),
    ("Dart 构建产物", "Dart build output", "Dart 빌드 산출물", "Dart ビルド生成物"),
    ("ESLint 缓存", "ESLint cache", "ESLint 캐시", "ESLint キャッシュ"),
    ("Expo 产物", "Expo output", "Expo 산출물", "Expo 生成物"),
    ("Flutter 构建产物", "Flutter build output", "Flutter 빌드 산출물", "Flutter ビルド生成物"),
    ("Go vendor 依赖", "Go vendor dependencies", "Go vendor 의존성", "Go vendor 依存"),
    ("Go 构建产物", "Go build output", "Go 빌드 산출물", "Go ビルド生成物"),
    ("Go 模块缓存", "Go module cache", "Go 모듈 캐시", "Go モジュールキャッシュ"),
    ("Gradle 构建产物", "Gradle build output", "Gradle 빌드 산출물", "Gradle ビルド生成物"),
    ("Gradle 模块缓存", "Gradle module cache", "Gradle 모듈 캐시", "Gradle モジュールキャッシュ"),
    ("Gradle 项目缓存", "Gradle project cache", "Gradle 프로젝트 캐시", "Gradle プロジェクトキャッシュ"),
    ("Haskell 构建产物", "Haskell build output", "Haskell 빌드 산출물", "Haskell ビルド生成物"),
    ("IntelliJ 编译输出", "IntelliJ compiler output", "IntelliJ 컴파일 출력", "IntelliJ コンパイル出力"),
    ("MSBuild 中间产物", "MSBuild intermediates", "MSBuild 중간 산출물", "MSBuild 中間生成物"),
    ("MSBuild 输出", "MSBuild output", "MSBuild 출력", "MSBuild 出力"),
    ("Maven 本地仓库", "Maven local repository", "Maven 로컬 저장소", "Maven ローカルリポジトリ"),
    ("Maven 构建产物", "Maven build output", "Maven 빌드 산출물", "Maven ビルド生成物"),
    ("Next.js 构建产物", "Next.js build output", "Next.js 빌드 산출물", "Next.js ビルド生成物"),
    ("Nitro 输出目录", "Nitro output", "Nitro 출력", "Nitro 出力"),
    ("Node / 前端", "Node / Web", "Node / 웹", "Node / Web"),
    ("Node、Java、Python、Go、Rust、.NET、C/C++、Swift、Dart、PHP、Ruby", "Node, Java, Python, Go, Rust, .NET, C/C++, Swift, Dart, PHP, Ruby", "Node, Java, Python, Go, Rust, .NET, C/C++, Swift, Dart, PHP, Ruby", "Node、Java、Python、Go、Rust、.NET、C/C++、Swift、Dart、PHP、Ruby"),
    ("NuGet 全局包", "NuGet global packages", "NuGet 전역 패키지", "NuGet グローバルパッケージ"),
    ("Nuxt 构建产物", "Nuxt build output", "Nuxt 빌드 산출물", "Nuxt ビルド生成物"),
    ("PHP 依赖压缩包缓存", "PHP dependency archive cache", "PHP 의존성 압축 캐시", "PHP 依存アーカイブキャッシュ"),
    ("Parcel 缓存", "Parcel cache", "Parcel 캐시", "Parcel キャッシュ"),
    ("Pipenv 虚拟环境（pipenv sync 可恢复）", "Pipenv virtualenv (restore with pipenv sync)", "Pipenv 가상 환경 (pipenv sync로 복구)", "Pipenv 仮想環境（pipenv sync で復元）"),
    ("Poetry 虚拟环境（poetry install 可恢复）", "Poetry virtualenv (restore with poetry install)", "Poetry 가상 환경 (poetry install로 복구)", "Poetry 仮想環境（poetry install で復元）"),
    ("Python 分发包", "Python distributions", "Python 배포 패키지", "Python 配布物"),
    ("Python 字节码缓存", "Python bytecode cache", "Python 바이트코드 캐시", "Python バイトコードキャッシュ"),
    ("Python 打包元数据", "Python packaging metadata", "Python 패키징 메타데이터", "Python パッケージメタデータ"),
    ("Python 构建产物", "Python build output", "Python 빌드 산출물", "Python ビルド生成物"),
    ("Python 虚拟环境", "Python virtualenv", "Python 가상 환경", "Python 仮想環境"),
    ("RubyGems 缓存", "RubyGems cache", "RubyGems 캐시", "RubyGems キャッシュ"),
    ("SvelteKit 产物", "SvelteKit output", "SvelteKit 산출물", "SvelteKit 生成物"),
    ("SwiftPM 构建目录", "SwiftPM build folder", "SwiftPM 빌드 폴더", "SwiftPM ビルドフォルダ"),
    ("Terraform 插件缓存", "Terraform plugin cache", "Terraform 플러그인 캐시", "Terraform プラグインキャッシュ"),
    ("Turborepo 缓存", "Turborepo cache", "Turborepo 캐시", "Turborepo キャッシュ"),
    ("UI 框架", "UI framework", "UI 프레임워크", "UI フレームワーク"),
    ("Vite 缓存", "Vite cache", "Vite 캐시", "Vite キャッシュ"),
    ("Webpack 缓存", "Webpack cache", "Webpack 캐시", "Webpack キャッシュ"),
    ("Xcode 构建目录", "Xcode build folder", "Xcode 빌드 폴더", "Xcode ビルドフォルダ"),
    ("Xcode 派生数据", "Xcode DerivedData", "Xcode DerivedData", "Xcode DerivedData"),
    ("crate 归档文件", "crate archive files", "crate 아카이브 파일", "crate アーカイブ"),
    ("egui / eframe 0.37（glow 渲染）", "egui / eframe 0.37 (glow)", "egui / eframe 0.37 (glow)", "egui / eframe 0.37（glow）"),
    ("gem 安装与缓存", "gem installs and cache", "gem 설치 및 캐시", "gem インストールとキャッシュ"),
    ("id/version 包目录", "id/version package folders", "id/version 패키지 폴더", "id/version パッケージフォルダ"),
    ("jar / pom 归档", "jar / pom archives", "jar / pom 아카이브", "jar / pom アーカイブ"),
    ("module@version 源码缓存", "module@version source cache", "module@version 소스 캐시", "module@version ソースキャッシュ"),
    ("mypy 缓存", "mypy cache", "mypy 캐시", "mypy キャッシュ"),
    ("node_modules / ~/.npm/_cacache", "node_modules / ~/.npm/_cacache", "node_modules / ~/.npm/_cacache", "node_modules / ~/.npm/_cacache"),
    ("nox 测试环境", "nox environments", "nox 테스트 환경", "nox テスト環境"),
    ("npm 依赖目录", "npm dependencies", "npm 의존성", "npm 依存"),
    ("npm 内容缓存", "npm content cache", "npm 콘텐츠 캐시", "npm コンテンツキャッシュ"),
    ("pip 下载缓存", "pip download cache", "pip 다운로드 캐시", "pip ダウンロードキャッシュ"),
    ("pytest 缓存", "pytest cache", "pytest 캐시", "pytest キャッシュ"),
    ("pytype 缓存", "pytype cache", "pytype 캐시", "pytype キャッシュ"),
    ("ruff 缓存", "ruff cache", "ruff 캐시", "ruff キャッシュ"),
    ("site-packages / pip 下载缓存", "site-packages / pip download cache", "site-packages / pip 다운로드 캐시", "site-packages / pip ダウンロードキャッシュ"),
    ("tox 测试环境", "tox environments", "tox 테스트 환경", "tox テスト環境"),
    ("uv python install 的独立解释器", "Interpreters from uv python install", "uv python install 인터프리터", "uv python install のインタプリタ"),
    ("uv tool install 安装的命令行工具", "CLI tools from uv tool install", "uv tool install 도구", "uv tool install の CLI ツール"),
    ("uv 全局工具", "uv global tools", "uv 전역 도구", "uv グローバルツール"),
    ("uv 包缓存", "uv package cache", "uv 패키지 캐시", "uv パッケージキャッシュ"),
    ("uv 托管 Python", "uv managed Python", "uv 관리 Python", "uv 管理 Python"),
    ("uv 虚拟环境（uv sync 可恢复）", "uv virtualenv (restore with uv sync)", "uv 가상 환경 (uv sync로 복구)", "uv 仮想環境（uv sync で復元）"),
    ("wheel / sdist 下载缓存", "wheel / sdist download cache", "wheel / sdist 다운로드 캐시", "wheel / sdist ダウンロードキャッシュ"),
    ("wheels / archive / sdists 等缓存桶", "wheels / archive / sdists buckets", "wheels / archive / sdists 버킷", "wheels / archive / sdists バケット"),
    ("wheels / archive / sdists 等缓存桶，可用 uv cache clean 重建", "wheels / archive / sdists buckets; rebuild with uv cache clean", "wheels / archive / sdists 버킷, uv cache clean으로 재생성", "wheels / archive / sdists バケット。uv cache clean で再生成"),
    ("{0} · {1} 个目录 · {2} 个文件 · {3} 个产物", "{0} · {1} dirs · {2} files · {3} artifacts", "{0} · 폴더 {1} · 파일 {2} · 산출물 {3}", "{0} · {1} フォルダ · {2} ファイル · {3} 生成物"),
    ("{0} · {1} 目录 · {2} 产物", "{0} · {1} dirs · {2} artifacts", "{0} · 폴더 {1}개 · 산출물 {2}개", "{0} · {1} フォルダ · {2} 生成物"),
    ("{0} 个 · {1}", "{0} pkgs · {1}", "{0}개 · {1}", "{0} 件 · {1}"),
    ("{0} 个产物目录 · {1} 个项目", "{0} artifact folders · {1} projects", "산출물 폴더 {0}개 · 프로젝트 {1}개", "生成物フォルダ {0}件 · プロジェクト {1}件"),
    ("{0} 个扫描目录 · {1} 个项目", "{0} folders · {1} projects", "폴더 {0}개 · 프로젝트 {1}개", "フォルダ {0}件 · プロジェクト {1}件"),
    ("{0} 个月前", "{0} mo ago", "{0}개월 전", "{0} か月前"),
    ("{0} 个项目", "{0} projects", "프로젝트 {0}개", "{0} プロジェクト"),
    ("{0} 分钟前", "{0} min ago", "{0}분 전", "{0} 分前"),
    ("{0} 天前", "{0} d ago", "{0}일 전", "{0} 日前"),
    ("{0} 小时前", "{0} h ago", "{0}시간 전", "{0} 時間前"),
    ("{0} 年前", "{0} y ago", "{0}년 전", "{0} 年前"),
    ("{0} 条", "{0} entries", "{0}개", "{0} 件"),
    ("{0} 线程", "{0} threads", "스레드 {0}개", "{0} スレッド"),
    ("{0} 项 · {1}", "{0} items · {1}", "{0}개 · {1}", "{0} 件 · {1}"),
    ("~/.cache/uv · 全局缓存桶（wheel / sdist / git）", "~/.cache/uv · cache buckets (wheel / sdist / git)", "~/.cache/uv · 캐시 버킷 (wheel / sdist / git)", "~/.cache/uv · キャッシュバケット（wheel / sdist / git）"),
    ("~/.cargo/registry · crate 归档", "~/.cargo/registry · crate archives", "~/.cargo/registry · crate 아카이브", "~/.cargo/registry · crate アーカイブ"),
    ("~/.composer/cache", "~/.composer/cache", "~/.composer/cache", "~/.composer/cache"),
    ("~/.gem · gem 缓存", "~/.gem · gem cache", "~/.gem · gem 캐시", "~/.gem · gem キャッシュ"),
    ("~/.gradle/caches/modules-2 · 模块缓存", "~/.gradle/caches/modules-2 · module cache", "~/.gradle/caches/modules-2 · 모듈 캐시", "~/.gradle/caches/modules-2 · モジュールキャッシュ"),
    ("~/.nuget/packages · id/version", "~/.nuget/packages · id/version", "~/.nuget/packages · id/version", "~/.nuget/packages · id/version"),
    ("~/go/pkg/mod · module@version", "~/go/pkg/mod · module@version", "~/go/pkg/mod · module@version", "~/go/pkg/mod · module@version"),
    ("· 已计算 {0}/{1}", "· measured {0}/{1}", "· 계산됨 {0}/{1}", "· 計算済み {0}/{1}"),
    ("上次扫描 {0} · 用时 {1}s · {2} 个产物目录", "Last scan {0} · {1}s · {2} artifact folders", "마지막 스캔 {0} · {1}s · 산출물 폴더 {2}개", "前回スキャン {0} · {1}s · 生成物フォルダ {2}件"),
    ("不存在", "Missing", "없음", "存在しません"),
    ("主题", "Theme", "테마", "テーマ"),
    ("产物", "Artifacts", "산출물", "生成物"),
    ("产物目录", "Artifact folders", "산출물 폴더", "生成物フォルダ"),
    ("仓库可能已被清空，或该目录采用哈希结构存储（无包级信息）", "Store may be empty, or uses hashed layout without package info", "저장소가 비었거나 패키지 정보가 없는 해시 구조일 수 있습니다", "空か、パッケージ情報のないハッシュ構造の可能性があります"),
    ("仓库较大时需要几秒钟，完成后会列出每个包及其体积", "Large stores take a few seconds; packages and sizes will be listed", "저장소가 크면 몇 초 걸립니다. 완료되면 패키지와 용량이 표시됩니다", "大きなストアは数秒かかります。完了するとパッケージとサイズが表示されます"),
    ("以下路径在任何情况下都不会被清理", "These paths are never cleaned", "다음 경로는 절대 정리되지 않습니다", "以下のパスは決して削除されません"),
    ("体积", "Size", "용량", "サイズ"),
    ("体积最大的产物", "Largest artifacts", "가장 큰 산출물", "最大の生成物"),
    ("体积：{0}", "Size: {0}", "용량: {0}", "サイズ：{0}"),
    ("使用 rayon 并行统计目录大小与文件数", "Uses rayon to sum sizes and file counts in parallel", "rayon으로 폴더 크기와 파일 수를 병렬 계산", "rayon でフォルダサイズとファイル数を並列計算"),
    ("例如 /Users/you/work/important-project", "e.g. /Users/you/work/important-project", "예: /Users/you/work/important-project", "例：/Users/you/work/important-project"),
    ("依赖", "Deps", "의존", "依存"),
    ("依赖仓库", "Repositories", "저장소", "リポジトリ"),
    ("依赖库", "Dependencies", "의존성", "依存関係"),
    ("依赖库已清空", "Dependency store cleared", "의존성 저장소를 비웠습니다", "依存ストアを消去しました"),
    ("依赖目录", "Dependencies", "의존성", "依存関係"),
    ("先去配置白名单", "Set up whitelist", "화이트리스트 설정", "ホワイトリストを設定"),
    ("先添加一个扫描目录", "Add a scan folder first", "먼저 스캔 폴더를 추가하세요", "先にスキャンフォルダを追加してください"),
    ("先选一个代码目录", "Pick a code folder first", "먼저 코드 폴더를 선택하세요", "まずコードフォルダを選びます"),
    ("全局依赖仓库", "Global dependency store", "전역 저장소", "グローバルストア"),
    ("全选", "Select all", "전체 선택", "すべて選択"),
    ("全选 / 取消全选", "Select / deselect all", "전체 선택/해제", "全選択 / 全解除"),
    ("全部 {0}", "All {0}", "전체 {0}", "すべて {0}"),
    ("全部产物 →", "All artifacts →", "모든 산출물 →", "すべての生成物 →"),
    ("全部大小", "Any size", "모든 크기", "すべてのサイズ"),
    ("全部类型", "All types", "모든 유형", "すべての種類"),
    ("全部语言", "All languages", "모든 언어", "すべての言語"),
    ("共 {0} 个产物", "{0} artifacts", "산출물 {0}개", "生成物 {0} 件"),
    ("共 {0} 个产物 · {1} 个受白名单保护", "{0} artifacts · {1} whitelisted", "산출물 {0}개 · 보호 {1}개", "生成物 {0} 件 · 保護 {1} 件"),
    ("共 {0} 个文件", "{0} files", "파일 {0}개", "ファイル {0} 件"),
    ("关于 CleanDevs", "About CleanDevs", "CleanDevs 정보", "CleanDevs について"),
    ("其他", "Other", "기타", "その他"),
    ("其他 {0} 种语言 · {1}", "{0} more languages · {1}", "그 외 {0}개 언어 · {1}", "他 {0} 言語 · {1}"),
    ("内置保护", "Built-in protection", "내장 보호", "組み込み保護"),
    ("切换后立即生效，偏好会保存到配置", "Applies immediately and is saved", "즉시 적용되고 설정에 저장됩니다", "すぐに反映され、設定に保存されます"),
    ("刚刚", "just now", "방금", "たった今"),
    ("删除", "Delete", "삭제", "削除"),
    ("删除依赖包", "Delete package", "패키지 삭제", "パッケージを削除"),
    ("删除文件失败：{0}", "Failed to delete file: {0}", "파일 삭제 실패: {0}", "ファイル削除に失敗：{0}"),
    ("删除方式", "Delete method", "삭제 방식", "削除方法"),
    ("删除方式：{0}", "Delete method: {0}", "삭제 방식: {0}", "削除方法：{0}"),
    ("删除方式：仅对后续清理生效", "Delete method — applies to later cleanups", "삭제 방식 — 이후 정리에 적용", "削除方法 — 以降の整理に適用"),
    (
        "可在回收站恢复",
        "Recoverable from Trash",
        "휴지통에서 복구 가능",
        "ゴミ箱から復元可能",
    ),
    (
        "立即释放磁盘空间",
        "Frees disk space immediately",
        "즉시 디스크 공간 확보",
        "即座に容量を解放",
    ),
    (
        "仅对本次操作生效，不改动全局设置",
        "Applies to this run only, global setting stays unchanged",
        "이번 작업에만 적용되며 전역 설정은 변경되지 않습니다",
        "今回の操作のみに適用され、全体設定は変更されません",
    ),
    ("删除目录失败：{0}", "Failed to delete folder: {0}", "폴더 삭제 실패: {0}", "フォルダ削除に失敗：{0}"),
    ("前端构建产物", "Frontend build output", "프론트엔드 빌드 산출물", "フロントエンド生成物"),
    ("包名", "Package", "패키지", "パッケージ"),
    ("包名：{0} {1}", "Package: {0} {1}", "패키지: {0} {1}", "パッケージ：{0} {1}"),
    ("包数量", "Packages", "패키지 수", "パッケージ数"),
    ("占用空间", "Size", "용량", "サイズ"),
    ("反选", "Invert", "반전", "反転"),
    ("取消", "Cancel", "취소", "キャンセル"),
    ("取消扫描", "Cancel scan", "스캔 취소", "スキャン中止"),
    ("受白名单保护，不可清理", "Whitelisted — cannot be cleaned", "화이트리스트 보호 — 정리 불가", "ホワイトリスト保護 — 整理できません"),
    ("受系统保护，拒绝删除：{0}", "System-protected path, refusing to delete: {0}", "시스템 보호 경로, 삭제 거부: {0}", "システム保護パスのため削除しません：{0}"),
    ("只看已选", "Selected only", "선택 항목만", "選択済みのみ"),
    ("只统计全局依赖缓存：Maven / pip / Go / npm / Cargo / NuGet；项目内依赖请在扫描清理中处理", "Global caches only: Maven / pip / Go / npm / Cargo / NuGet. Project deps live under Scan & Clean", "전역 캐시만 표시: Maven / pip / Go / npm / Cargo / NuGet. 프로젝트 의존성은 스캔/정리에서 처리하세요", "グローバルキャッシュのみ表示：Maven / pip / Go / npm / Cargo / NuGet。プロジェクト依存はスキャン/クリーンで処理します"),
    ("可回收", "Reclaimable", "정리 가능", "回収可能"),
    ("可回收总计 {0} · 共 {1} 个产物 · {2} 个受白名单保护", "{0} reclaimable · {1} artifacts · {2} whitelisted", "{0} 정리 가능 · 산출물 {1}개 · 보호 {2}개", "回収可能 {0} · 生成物 {1} 件 · 保護 {2} 件"),
    ("可回收空间", "Reclaimable", "정리 가능", "回収可能"),
    ("名称", "Name", "이름", "名前"),
    ("启动行为", "Startup", "시작 동작", "起動時の動作"),
    ("回收站", "Trash", "휴지통", "ゴミ箱"),
    ("回收站可恢复；永久删除会立即释放磁盘空间", "Trash is recoverable; permanent delete frees space immediately", "휴지통은 복구 가능, 영구 삭제는 즉시 공간 확보", "ゴミ箱は復元可能、完全削除は即座に容量を解放"),
    ("回收站模式可恢复 · 永久删除请谨慎", "Trash mode is recoverable · permanent delete is irreversible", "휴지통 모드는 복구 가능 · 영구 삭제는 주의", "ゴミ箱モードは復元可能 · 完全削除は慎重に"),
    ("外观", "Appearance", "모양", "外観"),
    ("外观、清理策略与扫描参数，修改后自动保存", "Appearance, cleanup policy and scan options — saved automatically", "모양, 정리 정책, 스캔 옵션 — 자동 저장됩니다", "外観・クリーン方針・スキャン設定は自動保存されます"),
    ("将删除 {0} 个目录，预计释放 {1}", "{0} folders will be deleted, about {1} freed", "폴더 {0}개 삭제, 약 {1} 확보", "{0} フォルダを削除し、約 {1} を解放"),
    ("尚未设置扫描目录", "No scan folder yet", "스캔 폴더가 없습니다", "スキャンフォルダ未設定"),
    ("尚未设置根目录", "No folder configured", "설정된 폴더가 없습니다", "フォルダ未設定"),
    ("就绪 · 先添加扫描目录", "Ready · add a scan folder first", "준비 완료 · 스캔 폴더를 먼저 추가하세요", "準備完了 · 先にスキャンフォルダを追加"),
    ("就绪 · 点击「开始扫描」", "Ready · click Start scan", "준비 완료 · 스캔 시작을 누르세요", "準備完了 · 「スキャン開始」をクリック"),
    ("层级越深越容易发现嵌套项目，但耗时更长", "Deeper finds nested projects but takes longer", "깊을수록 중첩 프로젝트를 찾지만 느립니다", "深いほどネストしたプロジェクトを検出できますが時間がかかります"),
    ("工作区", "Workspace", "작업 공간", "ワークスペース"),
    ("已删除 {0}", "Deleted {0}", "{0} 삭제됨", "{0} を削除しました"),
    ("已加入白名单，重新扫描后生效", "Added to whitelist — takes effect on next scan", "화이트리스트에 추가됨 — 다음 스캔부터 적용", "ホワイトリストに追加 — 次回スキャンから有効"),
    ("已勾选 {0}", "Selected {0}", "선택됨 {0}", "選択中 {0}"),
    ("已勾选 {0} 项 · {1}", "{0} selected · {1}", "{0}개 선택 · {1}", "{0} 件選択 · {1}"),
    ("已添加目录，当前扫描结束后请再点「重新扫描」", "Folder added — rescan after the current scan finishes", "폴더 추가됨 — 현재 스캔이 끝난 뒤 다시 스캔하세요", "追加しました — 現在のスキャン完了後に再スキャンしてください"),
    ("已移出白名单", "Removed from whitelist", "화이트리스트에서 제거됨", "ホワイトリストから削除しました"),
    ("已移除扫描目录", "Scan folder removed", "스캔 폴더를 제거했습니다", "スキャンフォルダを削除しました"),
    ("已选 {0} 项", "{0} selected", "{0}개 선택", "{0} 件選択"),
    ("已选 {0} / {1}", "Selected {0} / {1}", "선택 {0} / {1}", "選択 {0} / {1}"),
    ("已遍历 {0} 个目录 · {1} 个文件 · 发现 {2} 个产物", "Visited {0} folders · {1} files · {2} artifacts found", "폴더 {0} · 파일 {1} · 산출물 {2} 발견", "走査 {0} フォルダ · {1} ファイル · {2} 生成物"),
    ("已配置 {0} 个扫描目录", "{0} folders configured", "폴더 {0}개 설정됨", "{0} フォルダ設定済み"),
    ("已配置 {0} 个扫描目录，还没有扫描结果", "{0} folders configured, no results yet", "폴더 {0}개 설정됨, 아직 결과 없음", "{0} フォルダ設定済み、結果はまだありません"),
    ("平衡速度与覆盖率", "Balance speed and coverage", "속도와 범위의 균형", "速度と網羅性のバランス"),
    ("并发计算体积", "Parallel sizing", "병렬 용량 계산", "並列サイズ計算"),
    ("开始扫描", "Start scan", "스캔 시작", "スキャン開始"),
    ("开始清理", "Start cleaning", "정리 시작", "整理を開始"),
    ("当前为永久删除模式，清理前请确认勾选内容，操作不可撤销。", "Permanent delete is on. Double-check your selection — this cannot be undone.", "영구 삭제 모드입니다. 선택 항목을 확인하세요. 되돌릴 수 없습니다.", "完全削除モードです。選択内容を確認してください。元に戻せません。"),
    ("当前占用：{0} · {1} 个包", "Size: {0} · {1} packages", "용량: {0} · 패키지 {1}개", "サイズ：{0} · {1} パッケージ"),
    ("当前筛选条件下没有结果", "No results for current filters", "현재 필터에 결과가 없습니다", "現在の絞り込みに一致する結果はありません"),
    ("忽略 .git / .idea / .cache 等点目录，扫描更快", "Ignore .git / .idea / .cache and other dot folders for speed", ".git / .idea / .cache 등 점 폴더를 무시해 더 빠르게", ".git / .idea / .cache などのドットフォルダを無視して高速化"),
    ("所属项目", "Project", "프로젝트", "プロジェクト"),
    ("手动扫描", "Manual", "수동 스캔", "手動スキャン"),
    ("手动添加目录后扫描，勾选要清理的编译中间产物与打包输出", "Add folders manually, then scan and pick the build output to clean", "폴더를 직접 추가해 스캔한 뒤 정리할 산출물을 선택하세요", "フォルダを追加してスキャンし、不要な生成物を選択します"),
    ("打包", "Package", "패키지", "パッケージ"),
    ("打包产物", "Packages", "패키지 산출물", "パッケージ生成物"),
    ("打包输出目录", "Packaging output", "패키징 출력", "パッケージ出力"),
    ("打开", "Open", "열기", "開く"),
    ("打开应用不会自动扫描，添加目录后手动点「开始扫描」", "No auto scan on launch — add a folder and click Start scan", "실행 시 자동 스캔하지 않습니다. 폴더 추가 후 ‘스캔 시작’을 누르세요", "起動時の自動スキャンはありません。フォルダ追加後に「スキャン開始」を押します"),
    ("打开目录", "Open folder", "폴더 열기", "フォルダを開く"),
    ("扫描中…", "Scanning…", "스캔 중…", "スキャン中…"),
    ("扫描完成后这里会列出所有可清理的产物目录", "Results will appear here once the scan finishes", "스캔이 끝나면 정리 가능한 산출물이 표시됩니다", "スキャン完了後に整理可能な生成物が表示されます"),
    ("扫描完成：{0} 个项目 · {1} 个产物 · 可回收 {2}（{3}s）", "Scan complete: {0} projects · {1} artifacts · {2} reclaimable ({3}s)", "스캔 완료: 프로젝트 {0} · 산출물 {1} · 정리 가능 {2} ({3}s)", "スキャン完了：{0} プロジェクト · {1} 生成物 · {2} 回収可能（{3}s）"),
    ("扫描已取消", "Scan cancelled", "스캔이 취소되었습니다", "スキャンを中止しました"),
    ("扫描根目录", "Scan folders", "스캔 폴더", "スキャンフォルダ"),
    ("扫描清理", "Scan & Clean", "스캔/정리", "スキャン/クリーン"),
    ("扫描清理 · 依赖管家", "Scan · Dependency manager", "스캔 · 의존성 관리", "スキャン · 依存管理"),
    ("扫描目录结构", "Scanning folders", "폴더 구조 스캔 중", "フォルダ構造をスキャン中"),
    ("扫描策略", "Scanning", "스캔 전략", "スキャン設定"),
    ("扫描进行中…", "Scanning…", "스캔 중…", "スキャン中…"),
    ("技术栈", "Stack", "스택", "スタック"),
    ("把重要项目或线上产物目录加进来，避免误清理", "Add important projects or release folders to avoid accidental cleanup", "중요 프로젝트나 배포 산출물 폴더를 추가해 실수로 정리되는 것을 막으세요", "重要なプロジェクトや配布物フォルダを追加して誤削除を防ぎます"),
    ("拒绝删除层级过浅的路径", "Refusing to delete a path that shallow", "너무 상위 경로는 삭제할 수 없습니다", "階層が浅すぎるパスは削除できません"),
    ("拒绝删除用户主目录", "Refusing to delete the home directory", "홈 디렉터리는 삭제할 수 없습니다", "ホームディレクトリは削除できません"),
    ("按体积", "By size", "용량순", "サイズ順"),
    ("按体积排序", "Sort by size", "용량순 정렬", "サイズ順に並べ替え"),
    ("按可回收体积", "By reclaimable size", "정리 가능 용량순", "回収可能サイズ順"),
    ("按可回收空间排序", "Sorted by reclaimable size", "정리 가능 용량순", "回収可能サイズ順"),
    ("按哈希存储的 tarball 缓存", "Hashed tarball cache", "해시 기반 tarball 캐시", "ハッシュ管理の tarball キャッシュ"),
    ("按时间", "By time", "시간순", "日時順"),
    ("按时间排序", "Sort by time", "시간순 정렬", "日時順に並べ替え"),
    ("按构建描述文件识别", "Detected by build manifests", "빌드 기술서로 감지", "ビルド定義で検出"),
    ("换个关键词或清空筛选条件试试", "Try another keyword or reset the filters", "다른 키워드를 입력하거나 필터를 초기화해 보세요", "別のキーワードかフィルタ解除をお試しください"),
    ("排序", "Sort", "정렬", "並び替え"),
    ("推荐保持回收站模式", "Trash mode recommended", "휴지통 모드 권장", "ゴミ箱モード推奨"),
    ("提示：白名单按路径前缀匹配，添加项目根目录可保护其下所有构建产物。", "Tip: whitelist matches by path prefix — add a project root to protect all its artifacts.", "팁: 화이트리스트는 경로 접두사로 매칭됩니다. 프로젝트 루트를 추가하면 하위 산출물이 모두 보호됩니다.", "ヒント：ホワイトリストはパス接頭辞で一致します。プロジェクトルートを追加すると配下の生成物がすべて保護されます。"),
    ("搜索包名", "Search packages", "패키지 검색", "パッケージ検索"),
    ("搜索目录名 / 项目 / 路径", "Search name / project / path", "이름 / 프로젝트 / 경로 검색", "名前 / プロジェクト / パスを検索"),
    ("支持生态", "Ecosystems", "지원 생태계", "対応エコシステム"),
    ("支持绝对路径，也支持手动输入", "Absolute paths, typed or picked", "절대 경로 입력 또는 선택", "絶対パスを入力または選択"),
    ("文件", "Files", "파일", "ファイル"),
    ("无法读取目录：{e}", "Cannot read folder: {e}", "폴더를 읽을 수 없습니다: {e}", "フォルダを読み取れません：{e}"),
    ("显示 {0} / {1} 个包 · 删除单个包只影响本地缓存，重新构建会自动下载", "Showing {0} / {1} packages · deleting only affects local cache; builds re-download", "패키지 {0} / {1} 표시 · 삭제해도 로컬 캐시만 영향, 빌드 시 다시 받습니다", "{0} / {1} パッケージ表示 · 削除はローカルキャッシュのみ、ビルド時に再取得されます"),
    ("显示 {0} / {1} 条 · 点击行即可勾选，回收站模式可恢复", "Showing {0} / {1} · click a row to select; Trash mode is recoverable", "{0} / {1} 표시 · 행을 클릭해 선택, 휴지통 모드는 복구 가능", "{0} / {1} 件表示 · 行をクリックで選択、ゴミ箱モードは復元可能"),
    ("暂无产物", "No artifacts", "산출물 없음", "生成物なし"),
    ("暂无数据，先执行一次扫描", "No data yet — run a scan first", "데이터 없음 — 먼저 스캔하세요", "データなし — 先にスキャンしてください"),
    ("最后修改", "Modified", "수정 시각", "更新日時"),
    ("最大扫描深度", "Max depth", "최대 깊이", "最大深さ"),
    ("最近产物更新 {0}", "Last artifact update {0}", "최근 산출물 업데이트 {0}", "最終生成物更新 {0}"),
    ("最近使用", "Last used", "최근 사용", "最終使用"),
    ("最近更新", "Updated", "최근 수정", "更新日時"),
    ("最近活动", "Last activity", "최근 활동", "最終アクティビティ"),
    ("最近活动 {0}", "Last activity {0}", "최근 활동 {0}", "最終アクティビティ {0}"),
    ("未发现本地依赖仓库", "No local dependency store found", "로컬 의존성 저장소가 없습니다", "ローカル依存ストアが見つかりません"),
    ("未扫描", "Not scanned", "미스캔", "未スキャン"),
    ("未检测到全局依赖缓存；项目内部的依赖目录请在扫描清理页处理", "No global cache detected. Project-level deps are handled in Scan & Clean", "전역 캐시가 없습니다. 프로젝트 의존성은 스캔/정리에서 처리하세요", "グローバルキャッシュ未検出。プロジェクト依存はスキャン/クリーンで処理します"),
    ("本机开发目录的产物画像与清理机会", "A profile of build artifacts on this machine", "이 PC의 빌드 산출물 현황", "このPCの生成物プロファイル"),
    ("本次扫描", "This scan", "이번 스캔", "今回のスキャン"),
    ("构建环境 · {short}", "build env · {short}", "빌드 환경 · {short}", "ビルド環境 · {short}"),
    ("概览", "Overview", "개요", "概要"),
    ("正在扫描", "Scanning", "스캔 중", "スキャン中"),
    ("正在读取依赖库", "Reading repository", "저장소 읽는 중", "リポジトリを読み込み中"),
    ("永久删除", "Delete permanently", "영구 삭제", "完全削除"),
    ("永久删除不可恢复，请确认后继续。", "Permanent delete cannot be undone.", "영구 삭제는 되돌릴 수 없습니다.", "完全削除は元に戻せません。"),
    ("永久删除（不可恢复）", "Delete permanently (irreversible)", "영구 삭제 (복구 불가)", "完全削除（復元不可）"),
    ("浅色", "Light", "밝게", "ライト"),
    ("测试", "Test", "테스트", "テスト"),
    ("测试/覆盖率", "Tests / coverage", "테스트/커버리지", "テスト/カバレッジ"),
    ("浏览…", "Browse…", "찾아보기…", "参照…"),
    ("深色", "Dark", "어둡게", "ダーク"),
    ("深色适合长时间使用，浅色更接近系统原生", "Dark for long sessions, light matches the system", "어두운 테마는 장시간 사용에, 밝은 테마는 시스템에 어울립니다", "ダークは長時間向け、ライトはシステムに近い見た目"),
    ("添加", "Add", "추가", "追加"),
    ("添加包含 package.json / pom.xml / Cargo.toml 等文件的目录后重新扫描", "Add folders containing package.json / pom.xml / Cargo.toml, then rescan", "package.json / pom.xml / Cargo.toml 등이 있는 폴더를 추가한 뒤 다시 스캔하세요", "package.json / pom.xml / Cargo.toml などを含むフォルダを追加して再スキャン"),
    ("添加受保护目录", "Add protected folder", "보호 폴더 추가", "保護フォルダを追加"),
    ("添加扫描目录", "Add scan folder", "스캔 폴더 추가", "スキャンフォルダを追加"),
    ("添加目录", "Add folder", "폴더 추가", "フォルダ追加"),
    ("添加目录后可手动扫描，支持任意多个根目录", "Add folders, then scan manually — as many as you like", "폴더를 추가한 뒤 수동으로 스캔하세요. 개수 제한 없음", "フォルダを追加して手動スキャン。いくつでも追加できます"),
    ("清理 {0} 项 · {1}", "Clean {0} · {1}", "{0}개 정리 · {1}", "{0} 件を整理 · {1}"),
    ("清理与安全", "Cleanup & safety", "정리 및 안전", "クリーンと安全性"),
    ("清理了 {0} 个，{1} 个失败：{2}", "Cleaned {0}, {1} failed: {2}", "{0}개 정리, {1}개 실패: {2}", "{0} 件整理、{1} 件失敗：{2}"),
    ("清理", "Clean", "정리", "整理"),
    ("清理产物", "Clean artifacts", "산출물 정리", "生成物を整理"),
    ("清理仓库", "Clear repository", "저장소 비우기", "リポジトリを消去"),
    ("清理后可在系统回收站中恢复，占用会在清空回收站后释放。", "Deleted items go to the system Trash; space is freed after emptying it.", "삭제한 항목은 시스템 휴지통에서 복구할 수 있으며, 비우면 공간이 확보됩니다.", "削除した項目はゴミ箱から復元でき、ゴミ箱を空にすると容量が解放されます。"),
    ("清理完成：{0} 个目录，释放 {1}", "Cleaned {0} folders, {1} freed", "폴더 {0}개 정리, {1} 확보", "{0} フォルダを整理し、{1} を解放"),
    ("清理完成", "Cleanup complete", "정리 완료", "整理が完了しました"),
    ("正在清理…", "Cleaning…", "정리 중…", "整理中…"),
    ("取消清理", "Cancel cleanup", "정리 취소", "整理を中止"),
    ("正在取消…", "Cancelling…", "취소 중…", "中止しています…"),
    ("已完成 {0} / {1} · 释放 {2} · 用时 {3}s", "Done {0} / {1} · freed {2} · {3}s", "{0} / {1} 완료 · {2} 확보 · {3}초", "{0} / {1} 完了 · {2} 解放 · {3} 秒"),
    ("共 {0} 个目录 · 释放 {1} · 用时 {2}s", "{0} folders · {1} freed · {2}s", "폴더 {0}개 · {1} 확보 · {2}초", "{0} フォルダ · {1} 解放 · {2} 秒"),
    ("清理中 {0}/{1} · 释放 {2}", "Cleaning {0}/{1} · {2} freed", "정리 중 {0}/{1} · {2} 확보", "整理中 {0}/{1} · {2} 解放"),
    ("其中 {0} 个失败", "{0} failed", "{0}개 실패", "{0} 件失敗"),
    ("全部成功", "All done", "모두 성공", "すべて成功"),
    ("清理已取消：已处理 {0} 个，释放 {1}", "Cancelled after {0} folders, {1} freed", "취소됨: {0}개 처리, {1} 확보", "中止：{0} 件処理、{1} 解放"),
    ("取消后剩余目标不再处理，已删除的不会恢复", "Remaining targets are skipped; deleted items stay deleted", "남은 대상은 처리하지 않으며 삭제된 항목은 복구되지 않습니다", "残りの対象は処理されず、削除済みは戻りません"),
    ("删除中", "Deleting", "삭제 중", "削除中"),
    ("列表已刷新", "List refreshed", "목록을 새로 고쳤습니다", "一覧を更新しました"),
    ("清理已选", "Clean selected", "선택 항목 정리", "選択を整理"),
    ("只清理这一条", "Clean only this one", "이 항목만 정리", "この 1 件だけ整理"),
    ("目录：{0}", "Folder: {0}", "폴더: {0}", "フォルダ: {0}"),
    ("清理机会", "Cleanup opportunities", "정리 기회", "整理の候補"),
    ("清理规则以「目录名 + 项目特征」双条件判定，尽量避免误删普通目录。", "Rules require both a known folder name and project evidence, to avoid deleting ordinary folders.", "폴더 이름과 프로젝트 근거를 모두 확인해 일반 폴더 삭제를 방지합니다.", "フォルダ名とプロジェクトの証拠の両方で判定し、通常フォルダの誤削除を防ぎます。"),
    ("清理默认使用回收站，永久删除需在设置中显式开启", "Cleanup uses Trash by default; permanent delete must be enabled in Settings", "정리는 기본적으로 휴지통을 사용하며, 영구 삭제는 설정에서 켜야 합니다", "整理は既定でゴミ箱を使用し、完全削除は設定で有効化が必要です"),
    ("清空", "Clear", "비우기", "クリア"),
    ("清空依赖库", "Clear store", "저장소 비우기", "ストアを消去"),
    ("清空勾选", "Clear selection", "선택 해제", "選択解除"),
    ("清空后依赖需要重新下载（npm install / mvn 构建 / go mod download）。", "Dependencies will be re-downloaded on next build (npm install / mvn / go mod download).", "다음 빌드에서 의존성을 다시 내려받습니다 (npm install / mvn / go mod download).", "次回ビルド時に再ダウンロードされます（npm install / mvn / go mod download）。"),
    ("版本", "Version", "버전", "バージョン"),
    ("环境", "Env", "환경", "環境"),
    ("用户主目录本身（不允许整目录删除）", "The home directory itself (never deleted wholesale)", "홈 디렉터리 자체(통째 삭제 금지)", "ホームディレクトリ自体（丸ごと削除不可）"),
    ("界面语言", "Language", "언어", "表示言語"),
    ("白名单", "Whitelist", "화이트리스트", "ホワイトリスト"),
    ("白名单 {0} 个目录", "Whitelist: {0} folders", "화이트리스트 {0}개", "ホワイトリスト {0}件"),
    ("白名单内的目录不会出现在勾选范围内。", "Whitelisted folders are never selectable.", "화이트리스트 폴더는 선택 대상에서 제외됩니다.", "ホワイトリストのフォルダは選択対象外です。"),
    ("白名单内的目录会被标记为受保护，既不参与勾选也无法被清理", "Whitelisted folders are protected: cannot be selected or cleaned", "화이트리스트 폴더는 보호되어 선택·정리할 수 없습니다", "ホワイトリストのフォルダは保護され、選択も削除もできません"),
    ("白名单是空的", "Whitelist is empty", "화이트리스트가 비었습니다", "ホワイトリストは空です"),
    ("白名单目录", "Whitelisted folders", "화이트리스트 폴더", "ホワイトリスト"),
    ("白名单目录下的所有内容（标记为「白名单」并禁用勾选）", "Everything under whitelisted folders (marked and disabled)", "화이트리스트 하위 전체(표시 후 선택 비활성)", "ホワイトリスト配下のすべて（表示して選択不可）"),
    ("目标：{0}", "Target: {0}", "대상: {0}", "対象：{0}"),
    ("确认清理产物", "Confirm cleanup", "정리 확인", "整理の確認"),
    ("确认清空依赖库", "Clear dependency store?", "의존성 저장소 비우기", "依存ストアを消去"),
    ("确认移除", "Remove", "제거", "削除する"),
    ("移入回收站失败：{0}", "Failed to move to Trash: {0}", "휴지통 이동 실패: {0}", "ゴミ箱への移動に失敗：{0}"),
    ("移出后该目录下的产物将重新参与扫描与勾选。", "Artifacts under it will be scanned and selectable again.", "제거하면 해당 폴더의 산출물이 다시 스캔·선택 대상이 됩니다.", "削除すると配下の生成物が再びスキャン・選択対象になります。"),
    ("移出白名单", "Remove from whitelist", "화이트리스트에서 제거", "ホワイトリストから削除"),
    ("移到回收站", "Move to trash", "휴지통으로", "ゴミ箱へ"),
    ("移到回收站（可恢复）", "Move to trash (recoverable)", "휴지통으로 이동 (복구 가능)", "ゴミ箱へ移動（復元可能）"),
    ("移除", "Remove", "제거", "外す"),
    ("符号链接不会被跟随，避免误删链接目标", "Symlinks are not followed, so link targets stay safe", "심볼릭 링크는 따라가지 않아 대상이 안전합니다", "シンボリックリンクは追跡せず、リンク先を保護します"),
    ("缓存", "Cache", "캐시", "キャッシュ"),
    ("缓存文件", "Caches", "캐시", "キャッシュ"),
    ("编译", "Build", "빌드", "ビルド"),
    ("编译产物", "Build output", "빌드 산출물", "ビルド生成物"),
    ("编译输出目录", "Compiler output", "컴파일 출력", "コンパイル出力"),
    ("虚拟环境", "Virtual env", "가상 환경", "仮想環境"),
    ("覆盖率报告", "Coverage reports", "커버리지 리포트", "カバレッジレポート"),
    ("计算中…", "Measuring…", "계산 중…", "計算中…"),
    ("计算体积", "Measuring size", "용량 계산 중", "サイズを計算中"),
    ("设置", "Settings", "설정", "設定"),
    ("识别项目", "Projects", "프로젝트", "プロジェクト"),
    ("该目录已在扫描列表中", "Already in the scan list", "이미 스캔 목록에 있습니다", "すでにスキャン対象です"),
    ("该路径已在白名单中", "Already whitelisted", "이미 화이트리스트에 있습니다", "すでにホワイトリストにあります"),
    ("语言分布", "By language", "언어 분포", "言語別"),
    ("请输入绝对路径", "Please enter an absolute path", "절대 경로를 입력하세요", "絶対パスを入力してください"),
    ("读取失败", "Failed to read", "읽기 실패", "読み取り失敗"),
    ("读取失败：{0}", "Failed to read: {0}", "읽기 실패: {0}", "読み取り失敗：{0}"),
    ("跨项目共享的模块缓存", "Module cache shared across projects", "프로젝트 간 공유 모듈 캐시", "プロジェクト間で共有されるモジュールキャッシュ"),
    ("路径", "Path", "경로", "パス"),
    ("路径不存在", "Path does not exist", "경로가 없습니다", "パスが存在しません"),
    ("路径不存在，可能已被清理", "Path no longer exists — maybe already cleaned", "경로가 없습니다. 이미 정리되었을 수 있습니다", "パスが存在しません。既に整理された可能性があります"),
    ("路径：{0}", "Path: {0}", "경로: {0}", "パス：{0}"),
    ("跳过隐藏目录", "Skip hidden folders", "숨김 폴더 건너뛰기", "隠しフォルダをスキップ"),
    ("还没有勾选任何产物目录", "Nothing selected yet", "선택된 항목이 없습니다", "まだ何も選択されていません"),
    ("还没有扫描过，点下面的按钮开始；扫描过程随时可以取消", "Not scanned yet — start below; you can cancel anytime", "아직 스캔 전입니다. 아래에서 시작하고 언제든 취소할 수 있습니다", "未スキャンです。下のボタンで開始、いつでも中止できます"),
    ("还没有添加扫描目录", "No scan folder yet", "스캔 폴더가 없습니다", "スキャンフォルダがありません"),
    ("还没有识别到项目", "No projects detected", "프로젝트를 찾지 못했습니다", "プロジェクト未検出"),
    ("这里是空的", "Nothing here", "비어 있습니다", "ここは空です"),
    ("选择一个代码目录（例如 ~/CodeSpaces），扫描其中的 node_modules、target、.venv 等产物", "Pick a code folder (e.g. ~/CodeSpaces) and scan for node_modules, target, .venv and friends", "코드 폴더(예: ~/CodeSpaces)를 선택해 node_modules, target, .venv 등을 스캔합니다", "コードフォルダ（例：~/CodeSpaces）を選び、node_modules・target・.venv などをスキャンします"),
    ("选择目录并扫描", "Choose folder & scan", "폴더 선택 후 스캔", "フォルダを選んでスキャン"),
    ("选择要保护的目录", "Choose a folder to protect", "보호할 폴더 선택", "保護するフォルダを選択"),
    ("选择要扫描的项目目录", "Choose a folder to scan", "스캔할 폴더 선택", "スキャンするフォルダを選択"),
    ("配置文件", "Config file", "설정 파일", "設定ファイル"),
    ("重新扫描", "Rescan", "다시 스캔", "再スキャン"),
    ("重试", "Retry", "재시도", "再試行"),
    ("项目", "Project", "프로젝트", "プロジェクト"),
    ("项目排行", "Project ranking", "프로젝트 순위", "プロジェクトランキング"),
    ("＋ 添加文件夹", "+ Folder", "+ 폴더", "＋ フォルダ"),
    ("＋ 目录", "+ Folder", "+ 폴더", "＋ フォルダ"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionary_covers_all_languages() {
        assert!(ROWS.len() > 250, "词条数量异常：{}", ROWS.len());
        for row in ROWS {
            assert!(!row.0.is_empty(), "中文键为空");
            assert!(!row.1.is_empty(), "缺少英文：{}", row.0);
            assert!(!row.2.is_empty(), "缺少韩文：{}", row.0);
            assert!(!row.3.is_empty(), "缺少日文：{}", row.0);
        }
    }

    #[test]
    fn keys_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for row in ROWS {
            assert!(seen.insert(row.0), "重复词条：{}", row.0);
        }
    }

    #[test]
    fn resolves_each_language() {
        assert_eq!(t(Lang::Zh, "扫描清理"), "扫描清理");
        assert_eq!(t(Lang::En, "扫描清理"), "Scan & Clean");
        assert_eq!(t(Lang::Ko, "扫描清理"), "스캔/정리");
        assert_eq!(t(Lang::Ja, "扫描清理"), "スキャン/クリーン");
        // 未登记的词条原样返回中文，不会出现空白
        assert_eq!(t(Lang::En, "未登记的文案"), "未登记的文案");
    }

    #[test]
    fn fills_positional_placeholders() {
        let en = fmt(
            Lang::En,
            "显示 {0} / {1} 个包 · 删除单个包只影响本地缓存，重新构建会自动下载",
            &[&3, &9],
        );
        assert!(en.starts_with("Showing 3 / 9"), "{en}");
        let zh = fmt(
            Lang::Zh,
            "显示 {0} / {1} 个包 · 删除单个包只影响本地缓存，重新构建会自动下载",
            &[&3, &9],
        );
        assert!(zh.starts_with("显示 3 / 9"), "{zh}");
    }
}
