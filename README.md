<p align="center">
  <img src="assets/png/logo-256.png" width="104" alt="CleanDevs logo">
</p>

# CleanDevs · 开发产物扫描清理与依赖管家

**简体中文** ｜ [English](README.en.md)

跨平台桌面工具（Rust + egui/eframe）。**一句话：清理编译中间过程与打包产物，并可视化管理各语言本地依赖库。**

Build-artifact cleaner and dependency explorer for every language you use — Node, Java, Python, Rust, Go, .NET, C/C++, Swift, Dart, PHP, Ruby.

![release](https://img.shields.io/badge/release-v0.0.2-4F46E5) ![platform](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-059669) ![rust](https://img.shields.io/badge/rust-1.85%2B-orange) ![ui](https://img.shields.io/badge/ui-egui%200.37-4F46E5) ![i18n](https://img.shields.io/badge/i18n-zh%20%7C%20en%20%7C%20ko%20%7C%20ja-0EA5E9) ![license](https://img.shields.io/badge/license-MIT-blue)

---

## 下载安装（v0.0.2）

前往 [Releases · v0.0.2](https://github.com/bluebirds37/CleanDevs/releases/tag/v0.0.2) 下载对应平台的压缩包，解压即用，无需安装运行时：

| 平台 | 文件 | 运行方式 |
| --- | --- | --- |
| macOS（Apple Silicon） | `cleandevs-v0.0.2-macos-aarch64.tar.gz` | 解压后运行 `./cleandevs`；若被 Gatekeeper 拦下，右键 →「打开」，或 `xattr -dr com.apple.quarantine ./cleandevs` |
| macOS（Intel） | `cleandevs-v0.0.2-macos-x86_64.tar.gz` | 同上 |
| Windows 10/11 x64 | `cleandevs-v0.0.2-windows-x64.zip` | 解压后双击 `cleandevs.exe` |
| Linux x64 | `cleandevs-v0.0.2-linux-x64.tar.gz` | 解压后 `./cleandevs`，需要 X11 或 Wayland 桌面环境 + OpenGL（glibc ≥ 2.35，即 Ubuntu 22.04+ / Debian 12+） |

每个 Release 附 `SHA256SUMS.txt` 便于校验完整性。也可从源码构建：

```bash
git clone https://github.com/bluebirds37/CleanDevs.git
cd CleanDevs
cargo build --release        # 产物：target/release/cleandevs（约 9 MB）
```

> 二进制未做代码签名：macOS 需右键「打开」放行一次，Windows SmartScreen 点「更多信息 → 仍要运行」。

---

## 界面截图

| 概览：本机产物的空间画像 | 扫描清理：勾选后一键回收 |
| --- | --- |
| ![overview](docs/screenshots/overview-zh.png) | ![scan](docs/screenshots/scan-clean-zh.png) |

| 依赖库：全局缓存到包级 | 设置：语言 / 主题 / 策略 |
| --- | --- |
| ![deps](docs/screenshots/dependencies-zh.png) | ![settings](docs/screenshots/settings-zh.png) |

| 白名单：保护重要目录 | 深色主题 |
| --- | --- |
| ![whitelist](docs/screenshots/whitelist-zh.png) | ![dark](docs/screenshots/overview-zh-dark.png) |

清理过程有独立的进度浮层：实时百分比、已处理条数、累计释放、流光的进度条与当前目标，可随时取消。

| 清理进度（中文） | 清理进度（English） |
| --- | --- |
| ![clean-progress-zh](docs/screenshots/clean-progress-zh.png) | ![clean-progress-en](docs/screenshots/clean-progress-en.png) |

清理前的确认弹窗可以就地切换「回收站 / 永久删除」，不必先去设置页：

| 确认清理（中文） | 确认清理（English） |
| --- | --- |
| ![confirm-zh](docs/screenshots/confirm-clean-zh.png) | ![confirm-en](docs/screenshots/confirm-clean-en.png) |

首次启动不扫描任何目录，先引导你添加目录：

| 首次使用（中文） | 首次使用（English） |
| --- | --- |
| ![welcome-zh](docs/screenshots/welcome-zh.png) | ![welcome-en](docs/screenshots/welcome-en.png) |

> 以上均为应用真实渲染结果（egui 离屏 wgpu 渲染，`cargo test render_doc_screenshots` / `render_dark_screenshot` / `render_confirm_dialog_screenshot` / `render_welcome_screenshot` 可重新生成，见「开发与测试」）。

**同一套界面，四种语言开箱可用：**

| English | 한국어 | 日本語 |
| --- | --- | --- |
| ![en](docs/screenshots/overview-en.png) | ![ko](docs/screenshots/overview-ko.png) | ![ja](docs/screenshots/overview-ja.png) |

---

## 功能一览

### 1. 扫描清理（核心流程：手动添加目录 → 扫描 → 勾选 → 清理）

- **不自动扫描**：打开应用只显示引导卡片，点「选择目录并扫描」后才开始遍历；之后可随时增删根目录、手动开始/重新扫描，扫描中可随时取消。
- **多语言产物识别**：50+ 条规则覆盖 Node/前端、Java、Python（含 uv / poetry / pipenv 虚拟环境）、Rust、Go、.NET、C/C++、Swift、Dart、PHP、Ruby。
- **双条件判定，避免误删**：`node_modules`、`.venv`、`__pycache__` 这类独特目录名可直接判定；`build` / `dist` / `target` / `bin` / `out` / `vendor` 等通用名称必须同时存在项目描述文件（`package.json`、`pom.xml`、`Cargo.toml`、`go.mod`、`*.csproj`、`CMakeLists.txt`、`Package.swift`、`uv.lock`…）才判定为产物。
- **两阶段扫描**：先做一次廉价的结构遍历（只读元数据）收集项目与候选目录，再用 rayon 并行统计每个目录的体积 / 文件数 / 最新修改时间；进度通过原子量上报，界面每 120ms 刷新。
- **表格与筛选**：目录名 + 类型（依赖/编译/缓存/环境/打包/测试）+ 所属项目 + 完整路径 + 体积（带量级条）+ 文件数 + 最后修改；支持关键词搜索、按类型/语言/体积阈值过滤、按体积或时间排序（工具条或直接点列头）、只看已选。窄窗口会依次收起「路径」「文件」列，主列始终够宽。
- **流畅的列表**：列表是自绘的虚拟化视图，只渲染可视区内的行；筛选与排序结果按（关键词 / 类型 / 语言 / 体积 / 排序）缓存在 `App::view` 里，滚动、悬停、动画期间都不会重复遍历全部产物。行悬停与选中是 100–160ms 的渐变（选中行还有左侧强调条），筛选变化时列表会做一次很短的错峰淡入。
- **勾选交互**：点行内任意空白处即可勾选/取消（不用精确点到小方框），方框的填充与对勾都是描边动画；支持全选、反选、清空，顶部与底部同时显示「已选 N 项 · 可释放 X」。
- **单条清理**：表格每行右侧是「打开 | 清理」，点「清理」直接对这一条发起删除（同样走二次确认弹窗），不必先勾选；白名单条目该位置仍显示「白名单」标记。
- **二次确认 + 弹窗内切换删除方式**：清理前弹窗列出数量、体积，并在弹窗里直接切换「回收站（可恢复）」或「永久删除（立即释放空间）」，切换后警告提示与危险配色同步变化；该选择只作用于本次操作，不改动设置页的全局默认值（默认回收站）。
- **后台清理 + 实时进度**：删除在后台线程逐条执行，界面弹出进度浮层（实时百分比、`已完成 3 / 12`、累计释放体积、用时、当前目标路径），进度条带流光；可随时取消，已删除的不回滚、剩余目标不再处理。完成后打勾动画 + 结果提示，列表与依赖库状态自动同步。

### 2. 依赖库可视化（只统计全局仓库）

| 生态 | 默认位置 | 展示粒度 |
| --- | --- | --- |
| Maven | `~/.m2/repository` | `groupId:artifactId` + version + 体积 |
| Gradle | `~/.gradle/caches/modules-2` | 模块 + version（自动识别哈希目录） |
| **uv / Python** | `~/.cache/uv`（或 `$UV_CACHE_DIR`） | **包级**：wheels / sdists / archive 桶还原成「包名 + 版本」 |
| uv 工具链 | `~/.local/share/uv/{python,tools}` | 托管解释器、`uv tool` 安装的 CLI |
| pip | `~/Library/Caches/pip` 等 | wheel / sdist 下载缓存总占用 |
| Go | `~/go/pkg/mod` | `module@version` + 源码缓存体积 |
| npm | `~/.npm/_cacache` | 哈希缓存总占用 |
| Cargo | `~/.cargo/registry/cache` | crate + 版本 + 归档体积 |
| NuGet | `~/.nuget/packages` | id + version |
| RubyGems / Composer | `~/.gem`、`~/.composer/cache` | 缓存总占用 |

- 项目内部的 `node_modules` / `.venv` 属于产物，统一在「扫描清理」里处理，两处不重复展示。
- 左侧仓库卡片、右侧包清单：搜索、按体积/名称排序、打开目录、删除单个包、清空整个仓库（均需确认）。
- 懒加载：进入页面只扫描当前仓库，仓库再大也不卡界面。

### 3. 白名单与内置保护

- 路径前缀匹配；支持手动输入与文件夹选择，新增后会提示「重新扫描后生效」。
- 命中白名单的产物仍然列出，但标记「白名单」、复选框禁用、不参与全选与清理。
- 内置保护：系统目录、用户主目录、层级过浅的路径一律拒绝删除；不跟随符号链接。

### 4. 概览与统计

可回收总空间、产物目录数、识别项目数、最近活动时间、语言分布条形图、体积 Top 6 清理机会、项目排行（产物体积 / 最近更新），以及最近一次扫描的耗时与规模。

### 5. 设置

界面语言、浅色/深色主题、删除方式（回收站/永久）、最大扫描深度（2–14 层）、跳过隐藏目录、并发线程数展示、扫描根目录管理、配置路径与版本信息。所有修改即时落盘。

### 6. 动画与进度反馈

全部动画都用自绘的缓动补间实现（不依赖额外 UI 库），并且只在需要时才请求重绘，空闲时不占 CPU：

| 场景 | 效果 |
| --- | --- |
| 切页 | 内容淡入 + 轻微上移（240ms），不再整页瞬切 |
| 侧边导航 | 悬停/选中底色渐变，左侧指示条从中间向两端拉伸 |
| 按钮 / 链接 / 筛选芯片 | 悬停 110–130ms 缓动；链接下划线从左到右展开，芯片选中态渐变 |
| 扫描 | 顶栏下沿流动高光条 + 顶栏旋转指示 + 状态栏呼吸光点 + 进度条流光 |
| 清理 | 全屏遮罩 + 居中进度卡片：百分比、条数、释放体积、用时、当前目标；完成后圆底打勾弹出动画 |
| 数值 | 概览统计、侧边栏总量在扫描结束时从 0 滚动到目标值，语言分布条形图从 0 长出 |
| 依赖库 | 读取中显示旋转圈 + 呼吸省略号；仓库卡片选中/悬停渐变 |
| 列表 | 行悬停/选中渐变 + 选中强调条，筛选变化后错峰淡入；勾选框填充与对勾描出 |
| 提示与弹窗 | Toast 从右下角滑入淡出（可点击关闭），确认弹窗遮罩渐显、整体上浮 |

进度条统一走 `theme::progress_bar_anim`：轨道 + 圆角填充 + 顶部高光，`live` 时叠加循环流光并在进度已知时点亮前端光点。

---

## 多语言（i18n）

支持 **简体中文 / English / 한국어 / 日本語**，切换后立即生效并保存偏好。

- **实现方式**：以中文原文作为键，运行时查表（`src/i18n.rs`）。占位符统一写成 `{0}` `{1}`，允许译文自由调整语序，例如
  `"显示 {0} / {1} 个包 · 删除单个包只影响本地缓存…"` → `"Showing {0} / {1} packages · deleting only affects local cache…"`。
- **词条规模**：340+ 条，覆盖导航、页面文案、按钮、空状态、确认弹窗、Toast、设置、状态栏，以及**识别规则标签**（如「Maven 构建产物」）和**时间/数量格式化**（「3 分钟前」→ "3 min ago" → "3분 전" → "3 分前"）。
- **缺词兜底**：未登记的词条原样返回中文，不会出现空白或 panic；`dictionary_covers_all_languages` 测试保证四种语言都不缺词。
- **字体覆盖**：启动时按顺序挂载 PingFang / STHeiti（中）、Apple SD Gothic Neo（韩）、Hiragino / Meiryo（日）、Arial Unicode 兜底，Windows 用微软雅黑 / Malgun Gothic / Meiryo，Linux 用 Noto CJK / 文泉驿；逐字形回退，不会出现方块。上图的韩文与日文即为实际渲染结果。
- **新增一种语言**：在 `Lang` 枚举加一项 → `ROWS` 每行补一列 → 编译器会指出所有需要补齐的位置（测试同时会红）。

---

## 安装与运行

```bash
# 开发运行
cargo run

# 发布构建（产物在 target/release/cleandevs，约 9 MB）
cargo build --release

# 单元测试（扫描引擎 / 依赖解析 / i18n / 全页面无头渲染）
cargo test

# 生成文档截图（离屏 wgpu 渲染，输出到 docs/screenshots/）
cargo test render_doc_screenshots

# 无界面扫描报告（终端 / CI 验证扫描结果）
cargo run --release -- --scan-report

# 依赖库报告：逐个扫描全局仓库并列出包
cargo run --release -- --deps-report
```

平台说明：

- **macOS**：`cargo build --release` 后直接运行；也可用 `cargo-bundle` 打成 `.app`。
- **Windows / Linux**：同一份代码直接编译；渲染后端为 `glow`（OpenGL），无 wgpu 运行时依赖，构建快、体积小。
- 首次运行不写任何配置；只有修改设置或添加目录时才落盘。

### 首次使用（约 1 分钟）

1. 打开应用 → 概览页点「添加扫描目录」，选择代码根目录（例如 `~/CodeSpaces`）；
2. 自动开始扫描，顶部与状态栏实时显示目录数 / 文件数 / 产物数，可随时取消；
3. 进入「扫描清理」，按类型或体积筛选，勾选要清理的目录；
4. 点「清理已选」，在确认弹窗里核对数量与体积、按需切换「回收站 / 永久删除」，回车即可（默认进回收站）；
5. 顺手在「白名单」里加入线上产物目录，避免下次误勾选。

---

## 支持的产物目录

| 语言/生态 | 识别目录 |
| --- | --- |
| Node / 前端 | `node_modules`、`.next`、`.nuxt`、`.output`、`.svelte-kit`、`.astro`、`.angular`、`.turbo`、`.parcel-cache`、`.vite`、`.expo`、`bower_components`、`dist`、`build` |
| Java / JVM | `target`、`build`、`out`、`.gradle` |
| Python | `__pycache__`、`.venv`、`venv`、`.pytest_cache`、`.mypy_cache`、`.ruff_cache`、`.pytype`、`.tox`、`.nox`、`*.egg-info`、`dist`、`build` |
| Python / uv | 含 `uv.lock` / `uv.toml` 的项目，`.venv` 标注为「uv 虚拟环境（uv sync 可恢复）」；poetry / pipenv 同理 |
| Rust | `target` |
| Go | `vendor`、`build` |
| .NET | `bin`、`obj`、`build` |
| C / C++ | `CMakeFiles`、`cmake-build-*`、`build` |
| Swift / iOS | `Pods`、`.build`、`DerivedData`、`build` |
| Dart / Flutter | `.dart_tool`、`build`、`target` |
| PHP / Ruby | `vendor` |
| 通用 | `coverage`、`htmlcov`、`.terraform`、`.stack-work` |

---

## 安全设计

- **双重拦截**：白名单 + 内置系统路径保护（`/`、`/System`、`/usr`、`/bin`、`/etc`、`/Library`、`C:\Windows` 等）。
- **默认回收站**：误删可在系统回收站恢复；永久删除必须显式选择（设置页默认值或确认弹窗内切换）并二次确认。
- **不跟随符号链接**：扫描与删除都不会顺着链接跑到别处。
- **路径校验**：拒绝层级过浅（如 `/Users`）与用户主目录本身。
- **无网络请求**：不联网查询版本或漏洞，不发送任何数据。

---

## 架构与代码结构

```
src/
├── main.rs        窗口/图标初始化，CLI：--scan-report / --deps-report
├── app.rs         应用状态（含列表筛选/排序缓存）、侧边导航、顶栏、状态栏、清理与依赖扫描流程、确认弹窗、清理进度浮层
├── anim.rs        动画基础：缓动曲线、指数补间、脉冲/旋转相位、自绘 spinner 与打勾
├── i18n.rs        多语言词表（Lang + 350 条 ROWS + {0} 占位符填充）
├── theme.rs       调色板（浅/深）、CJK 字体回退、卡片/按钮/芯片/进度条/图标等自绘控件
├── model.rs       产物/项目/语言/类型模型，体积、数量、相对时间格式化
├── rules.rs       产物识别规则库（强特征 + 项目证据 + 主目录噪声过滤）
├── scan.rs        扫描引擎：单次遍历收集结构，rayon 并行统计体积，原子量上报进度
├── deps.rs        依赖库发现与解析（Versioned / UvCache / GoMod / SitePackages / NodeModules / CrateFiles / Buckets / Opaque）
├── config.rs      配置持久化（语言、白名单、根目录、主题、删除方式、扫描参数）
├── clean.rs       删除执行（回收站/永久）+ 路径防护 + 后台清理任务与进度 + 文件管理器定位
├── logo.rs        品牌标志：程序化渲染（4×4 超采样），供窗口图标 / 界面 / 图标素材使用
└── views/         概览、扫描清理（自绘虚拟化列表）、依赖库、白名单、设置五个页面
assets/            品牌素材：logo.svg、多尺寸 PNG、icon.icns / icon.ico
docs/screenshots/  文档截图（由测试自动生成）
```

数据流：`App` 持有配置与扫描结果 → 后台线程扫描（`ScanHandle` + `Progress` 原子量）/ 后台线程清理（`CleanHandle` + `CleanProgress` 原子量）→ 主线程轮询并驱动补间 → 视图只读渲染 + 发事件改状态。

## 品牌与图标

标志的语义：**一个 C 形环，缺口里那块琥珀色方块就是被扫出去的产物**——环代表保留下来的项目，方块代表可以回收的构建中间产物。靛蓝到紫罗兰的渐变与界面强调色一致，缩到 16 px 仍能认出"C"。

| 文件 | 用途 |
| --- | --- |
| `assets/logo.svg` | 矢量母版，可无限放大，用于宣传物料 / 印刷 |
| `assets/png/logo-{16,32,48,64,128,256,512,1024}.png` | 位图多尺寸，README、商店与文档用 |
| `assets/icon.icns` | macOS 应用图标（由 `assets/icon.iconset/` 经 `iconutil -c icns` 打包） |
| `assets/icon.ico` | Windows 图标（16–256 px 多尺寸 PNG 负载） |

应用**不在运行时读取这些文件**：窗口图标由 `logo::icon(256)` 生成，界面里的标志由 `theme::logo()` 用同一套几何渲染并缓存成纹理，所以不存在缩放模糊，也不额外依赖图片解码库。改完几何后跑一次 `cargo test writes_logo_assets` 即可重新生成全部 PNG / ICO / iconset，再执行一次 iconutil 更新 `.icns`。

## 开发与测试

```bash
cargo test                                    # 全部单元测试
cargo test render_doc_screenshots             # 重新生成 docs/screenshots/*.png（含深色）
cargo test render_clean_progress_screenshot   # 清理进度浮层截图
cargo test render_confirm_dialog_screenshot   # 确认弹窗（删除方式切换）截图
cargo test render_welcome_screenshot          # 首次使用引导截图
cargo test writes_logo_assets                 # 重新生成 assets/ 下的 logo 位图与 icon.ico/iconset
```

### 打包与发布

`.github/workflows/release.yml`：推一个 `v*` 标签即自动编译 **Linux x64 / Windows x64**，打包成 `tar.gz` / `zip` 并创建 GitHub Release（附 `SHA256SUMS.txt`）。

```bash
git tag v0.0.2 && git push origin v0.0.2
```

macOS 包由本地机器构建后附加到同一个 Release（部分账号没有托管 macOS runner，job 会直接 `cancelled`；若账号支持，在仓库 Settings → Variables 加 `MACOS_RUNNERS=true` 即可让 CI 一并产出）：

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
for t in aarch64-apple-darwin x86_64-apple-darwin; do
  cargo build --release --locked --target $t
  arch=${t%%-*}
  mkdir -p "dist/cleandevs-v0.0.2-macos-$arch"
  cp "target/$t/release/cleandevs" README.md README.en.md LICENSE "dist/cleandevs-v0.0.2-macos-$arch/"
  tar -czf "dist/cleandevs-v0.0.2-macos-$arch.tar.gz" -C dist "cleandevs-v0.0.2-macos-$arch"
done
gh release upload v0.0.2 dist/*.tar.gz --clobber
```

`.github/workflows/ci.yml` 在 Linux 与 Windows 上跑 `cargo fmt --check`、`cargo clippy -D warnings` 与单元测试（截图测试因依赖 GPU 而在 CI 中跳过）。

测试覆盖：

- 多语言产物识别（Node / Java / Python / Go / Rust 混合目录）、白名单保护、通用目录不误判、隐藏目录中的 `.venv` 仍可识别；
- Maven / Gradle 哈希目录 / Go module / npm scope / **uv 缓存包级解析**；
- i18n 词表完整性、唯一性、四语言取值、占位符填充；
- 五个页面 + 弹窗在四种语言下的无头渲染（不 panic）；
- 后台清理任务：只删给定目标、已消失的目标不报错、进度原子量与汇总结果正确；清理浮层截图渲染；
- 缓动曲线取值、补间收敛不越界、颜色插值端点；
- 标志渲染：圆角外透明、环与方块的颜色分区、整块不透明；
- 启动不自动扫描、勾选语义（受保护项不参与全选）、单条清理只作用于当前行且白名单条目被拒、确认弹窗内切换删除方式（只影响本次操作、不改全局配置）、旧版配置兼容（缺 `lang` 字段不丢白名单）。

## 配置文件

`~/.config/cleandevs/config.json`（macOS 为 `~/Library/Application Support/cleandevs/config.json`），字段：

```json
{
  "lang": "Zh",
  "whitelist": [],
  "roots": ["/Users/you/CodeSpaces"],
  "theme_dark": false,
  "delete_mode": "Trash",
  "max_depth": 7,
  "skip_hidden": true,
  "min_size_mb": 0
}
```

旧版本配置缺字段时按默认值补齐，不会丢失既有白名单与根目录。

## 已知限制

- 只清理本地文件，不提供「还原/回滚」；恢复依赖系统回收站。
- 纯哈希结构的缓存（`~/.npm/_cacache`、`~/.gem`）只展示总占用，不拆分到包级；`~/.cache/uv` 已支持包级。
- 命令行报告（`--scan-report` / `--deps-report`）输出为中文，图形界面为多语言。
- 无显示环境无法直接截图；本文档截图由 egui 离屏 wgpu 渲染生成，可在任意机器复现。

## 路线图

- [ ] 清理历史与「本次回收」统计曲线
- [ ] 依赖版本更新检查（可选联网）
- [ ] 规则自定义（用户添加目录名 / 排除名）
- [ ] 更多语言（繁体中文、德语、法语）

## 许可证

MIT，见 [LICENSE](LICENSE)。英文文档：[README.en.md](README.en.md)。
