<p align="center">
  <img src="assets/png/logo-256.png" width="104" alt="CleanDevs logo">
</p>

# CleanDevs · Build artifact scanner & dependency manager

[简体中文](README.md) ｜ **English**

A cross-platform desktop tool built with Rust + egui/eframe. **In one line: clean up compile intermediates and packaging output, and visually manage local dependency stores across languages.**

Works with everything you build — Node, Java, Python, Rust, Go, .NET, C/C++, Swift, Dart, PHP, Ruby.

![release](https://img.shields.io/badge/release-v0.0.2-4F46E5) ![platform](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-059669) ![rust](https://img.shields.io/badge/rust-1.85%2B-orange) ![ui](https://img.shields.io/badge/ui-egui%200.37-4F46E5) ![i18n](https://img.shields.io/badge/i18n-zh%20%7C%20en%20%7C%20ko%20%7C%20ja-0EA5E9) ![license](https://img.shields.io/badge/license-MIT-blue)

---

## Download (v0.0.2)

Grab the archive for your platform from [Releases · v0.0.2](https://github.com/bluebirds37/CleanDevs/releases/tag/v0.0.2). Unpack and run — no runtime to install:

| Platform | File | How to run |
| --- | --- | --- |
| macOS (Apple Silicon) | `cleandevs-v0.0.2-macos-aarch64.tar.gz` | Unpack, then `./cleandevs`. If Gatekeeper blocks it: right-click → Open, or `xattr -dr com.apple.quarantine ./cleandevs` |
| macOS (Intel) | `cleandevs-v0.0.2-macos-x86_64.tar.gz` | Same as above |
| Windows 10/11 x64 | `cleandevs-v0.0.2-windows-x64.zip` | Unpack and double-click `cleandevs.exe` |
| Linux x64 | `cleandevs-v0.0.2-linux-x64.tar.gz` | Unpack, then `./cleandevs` — needs an X11 or Wayland desktop with OpenGL (glibc ≥ 2.35, i.e. Ubuntu 22.04+ / Debian 12+) |

Every release ships `SHA256SUMS.txt` so you can verify integrity. Or build from source:

```bash
git clone https://github.com/bluebirds37/CleanDevs.git
cd CleanDevs
cargo build --release        # binary: target/release/cleandevs (~9 MB)
```

> The binaries are not code-signed: on macOS allow it once via right-click → Open, on Windows pick "More info → Run anyway" in SmartScreen.

---

## Screenshots

| Overview: where your disk went | Scan & clean: tick, then reclaim |
| --- | --- |
| ![overview](docs/screenshots/overview-en.png) | ![scan](docs/screenshots/scan-clean-en.png) |

| Dependencies: global caches down to packages | Settings: language / theme / policy |
| --- | --- |
| ![deps](docs/screenshots/dependencies-en.png) | ![settings](docs/screenshots/settings-en.png) |

| Whitelist: protect what matters | Dark theme |
| --- | --- |
| ![whitelist](docs/screenshots/whitelist-en.png) | ![dark](docs/screenshots/overview-en-dark.png) |

Cleaning has its own progress overlay: live percentage, folders handled, space freed so far, a shimmering progress bar and the folder currently being deleted — and you can cancel any time.

| Clean progress (English) | Clean progress (中文) |
| --- | --- |
| ![clean-progress-en](docs/screenshots/clean-progress-en.png) | ![clean-progress-zh](docs/screenshots/clean-progress-zh.png) |

The confirmation dialog can flip between Trash and permanent delete on the spot — no trip to Settings:

| Confirm cleanup (English) | Confirm cleanup (中文) |
| --- | --- |
| ![confirm-en](docs/screenshots/confirm-clean-en.png) | ![confirm-zh](docs/screenshots/confirm-clean-zh.png) |

Nothing is scanned on first launch — you get an onboarding card instead:

| First run (English) | First run (中文) |
| --- | --- |
| ![welcome-en](docs/screenshots/welcome-en.png) | ![welcome-zh](docs/screenshots/welcome-zh.png) |

> Every image above is a real render of the app (egui offscreen wgpu rendering; regenerate with `cargo test render_doc_screenshots` / `render_dark_screenshot` / `render_confirm_dialog_screenshot` / `render_welcome_screenshot`, see "Development & testing").

**One UI, four languages out of the box:**

| 简体中文 | 한국어 | 日本語 |
| --- | --- | --- |
| ![zh](docs/screenshots/overview-zh.png) | ![ko](docs/screenshots/overview-ko.png) | ![ja](docs/screenshots/overview-ja.png) |

---

## Features

### 1. Scan & clean (the core flow: add a folder → scan → tick → clean)

- **Nothing scans by itself.** Launching the app shows an onboarding card; the walk only starts after you pick a folder. After that you can add or remove roots, rescan on demand, and cancel a running scan at any time.
- **50+ rules across languages:** Node/front-end, Java, Python (including uv / poetry / pipenv virtualenvs), Rust, Go, .NET, C/C++, Swift, Dart, PHP, Ruby.
- **Two-condition matching to avoid accidents:** distinctive names like `node_modules`, `.venv`, `__pycache__` are conclusive on their own, while generic names (`build`, `dist`, `target`, `bin`, `out`, `vendor`) only count when a project manifest sits next to them (`package.json`, `pom.xml`, `Cargo.toml`, `go.mod`, `*.csproj`, `CMakeLists.txt`, `Package.swift`, `uv.lock`, …).
- **Two-phase scanning:** a cheap structural walk (metadata only) collects projects and candidate directories, then rayon computes size / file count / last-modified for each candidate in parallel. Progress is reported through atomics and the UI refreshes every 120 ms.
- **Table and filters:** directory, kind (deps / build / cache / env / package / test), project, full path, size (with a magnitude bar), file count, last modified — plus keyword search, filters by kind / language / size threshold, sorting by size or time (from the toolbar or by clicking a column header), and a "selected only" view. Narrow windows drop the path and file columns first so the main column always stays wide.
- **A fluid list:** the list is a custom virtualised view that only renders visible rows, and the filtered/sorted indices are cached in `App::view` keyed by (query / kind / language / size / sort) — scrolling, hovering and animating never re-scan the whole artifact set. Hover and selection fade over 100–160 ms (selected rows also get a left accent bar), and changing a filter triggers a short staggered fade-in.
- **Selection:** click anywhere on a row to tick it (no need to hit the little box); the checkbox fill and check mark are animated. Select all, invert and clear are available, and the selected count plus reclaimable size show both at the top and in the status bar.
- **Per-row cleanup:** each row ends with `Open | Clean`, so you can delete a single folder without ticking anything first — it still goes through the same confirmation dialog; whitelisted rows show a "Whitelist" badge instead.
- **Confirmation with an inline delete-mode switch:** the dialog lists count and size, and lets you flip between **Trash (recoverable)** and **Permanent (frees space now)** right there — the warning box and danger styling follow the choice. It applies to that run only and never rewrites the global default in Settings (Trash by default).
- **Background cleanup with live progress:** deletion runs on a worker thread, item by item, while a progress overlay reports the live percentage, `3 / 12 done`, cumulative space freed, elapsed time and the folder currently being removed. Cancel at any time — deleted folders are not restored, remaining ones are simply skipped. When it finishes you get a check-mark animation plus a summary, and the table/status refresh automatically.

### 2. Dependency explorer (global stores only)

| Ecosystem | Default location | Granularity |
| --- | --- | --- |
| Maven | `~/.m2/repository` | `groupId:artifactId` + version + size |
| Gradle | `~/.gradle/caches/modules-2` | module + version (hash directories resolved) |
| **uv / Python** | `~/.cache/uv` (or `$UV_CACHE_DIR`) | **package level**: wheels / sdists / archive buckets resolved to "package + version" |
| uv toolchain | `~/.local/share/uv/{python,tools}` | managed interpreters and `uv tool` CLIs |
| pip | `~/Library/Caches/pip` and friends | total wheel / sdist download cache |
| Go | `~/go/pkg/mod` | `module@version` + source cache size |
| npm | `~/.npm/_cacache` | total hash cache size |
| Cargo | `~/.cargo/registry/cache` | crate + version + archive size |
| NuGet | `~/.nuget/packages` | id + version |
| RubyGems / Composer | `~/.gem`, `~/.composer/cache` | total cache size |

- Per-project `node_modules` / `.venv` are artifacts, not global deps: they stay in "Scan & clean" and are not duplicated here.
- Store cards on the left, package table on the right: search, sort by size or name, reveal in file manager, delete a single package, wipe a whole store (both need confirmation).
- Lazy loading: entering the page scans only the current store, so even a huge cache never blocks the UI.

### 3. Whitelist and built-in guards

- Prefix matching; enter a path manually or pick a folder. New entries show a "takes effect after the next scan" hint.
- Whitelisted artifacts are still listed, but tagged "Whitelist", their checkbox is disabled, and they are excluded from select-all and cleanup.
- Built-in guards: system directories, the home directory itself and too-shallow paths are always refused; symlinks are never followed.

### 4. Overview and statistics

Total reclaimable space, artifact directory count, projects detected, latest activity, a language distribution bar chart, the top 6 cleaning opportunities by size, project ranking (artifact size / recently updated), plus the duration and scale of the last scan.

### 5. Settings

UI language, light/dark theme, delete mode (Trash / permanent), max scan depth (2–14), skip hidden directories, worker thread count, scan root management, config path and version info. Everything is persisted the moment you change it.

### 6. Motion and progress feedback

Every animation is a hand-drawn eased tween (no extra UI dependency), and repaints are requested only while something is actually moving, so an idle window costs no CPU:

| Where | What happens |
| --- | --- |
| Page switch | Content fades in and lifts slightly (240 ms) instead of snapping |
| Side navigation | Hover/active background cross-fades; the active bar grows from its middle |
| Buttons / links / filter chips | 110–130 ms hover easing; link underline expands left to right; chip selection cross-fades |
| Scanning | Flowing highlight under the header, spinner in the header, breathing dot in the status bar, shimmer inside the progress bar |
| Cleaning | Full-screen dim + centered progress card: percentage, item count, freed bytes, elapsed time, current target; a check mark pops in on completion |
| Numbers | Overview stats and the sidebar total roll from 0 to their value after a scan; language bars grow from zero |
| Dependencies | Spinner plus breathing ellipsis while reading; store cards cross-fade on hover/selection |
| Lists | Row hover/selection fade with an accent bar on selected rows, staggered fade-in after filter changes, and a stroke-drawn checkbox |
| Toasts & dialogs | Toasts slide in from the bottom-right and fade out (click to dismiss); dialog backdrop fades and the card lifts |

All progress bars go through `theme::progress_bar_anim`: track, rounded fill, top highlight, and — when `live` — a looping shimmer plus a leading dot once the fraction is known.

---

## Internationalization (i18n)

**简体中文 / English / 한국어 / 日本語** — switching applies instantly and is remembered.

- **How it works:** the Chinese source string is the key, looked up at runtime (`src/i18n.rs`). Placeholders are written as `{0}` `{1}` so translations can reorder words freely, e.g.
  `"显示 {0} / {1} 个包 · 删除单个包只影响本地缓存…"` → `"Showing {0} / {1} packages · deleting only affects local cache…"`.
- **Scale:** 340+ entries covering navigation, page copy, buttons, empty states, confirm dialogs, toasts, settings, status bar, **rule labels** (e.g. "Maven 构建产物" → "Maven build output") and **time/count formatting** ("3 分钟前" → "3 min ago" → "3분 전" → "3 分前").
- **Missing-key fallback:** an unregistered key returns the Chinese text as-is — never a blank or a panic. The `dictionary_covers_all_languages` test keeps all four languages complete.
- **Font coverage:** at startup the app mounts PingFang / STHeiti (zh), Apple SD Gothic Neo (ko), Hiragino / Meiryo (ja) and Arial Unicode as fallback; on Windows Microsoft YaHei / Malgun Gothic / Meiryo, on Linux Noto CJK / WenQuanYi. Fonts fall back per glyph, so no tofu boxes. The Korean and Japanese screenshots above are actual renders.
- **Adding a language:** add a variant to the `Lang` enum → add one column to every `ROWS` entry → the compiler (and the tests) will point at everything that still needs filling in.

---

## Install and run

```bash
# Development
cargo run

# Release build (binary at target/release/cleandevs, ~9 MB)
cargo build --release

# Unit tests (scan engine / dependency parsing / i18n / headless rendering of every page)
cargo test

# Regenerate documentation screenshots (offscreen wgpu rendering → docs/screenshots/)
cargo test render_doc_screenshots

# Headless scan report (verify scan results in a terminal or CI)
cargo run --release -- --scan-report

# Dependency report: scan every global store and list packages
cargo run --release -- --deps-report
```

Platform notes:

- **macOS:** run the binary straight after `cargo build --release`; `cargo-bundle` can wrap it into a `.app`.
- **Windows / Linux:** the same code compiles as-is. The renderer is `glow` (OpenGL), so there is no wgpu runtime dependency — fast builds, small binary.
- The first launch writes no config; nothing is persisted until you change a setting or add a folder.

### First run (about a minute)

1. Open the app → on the Overview page click "Add scan folder" and pick a code root (e.g. `~/CodeSpaces`).
2. Scanning starts automatically; the header and status bar show directories / files / artifacts live, and you can cancel at any time.
3. Go to "Scan & clean", filter by kind or size, and tick the directories you want gone.
4. Click "Clean selected", check count and size in the dialog (switch Trash / permanent there if you want), press Enter — they go to Trash by default;
5. Add production output directories to the whitelist so they are never selected again.

---

## Supported artifact directories

| Language / ecosystem | Detected directories |
| --- | --- |
| Node / front-end | `node_modules`, `.next`, `.nuxt`, `.output`, `.svelte-kit`, `.astro`, `.angular`, `.turbo`, `.parcel-cache`, `.vite`, `.expo`, `bower_components`, `dist`, `build` |
| Java / JVM | `target`, `build`, `out`, `.gradle` |
| Python | `__pycache__`, `.venv`, `venv`, `.pytest_cache`, `.mypy_cache`, `.ruff_cache`, `.pytype`, `.tox`, `.nox`, `*.egg-info`, `dist`, `build` |
| Python / uv | projects with `uv.lock` / `uv.toml` get their `.venv` labelled "uv virtualenv (restorable with uv sync)"; poetry / pipenv are handled the same way |
| Rust | `target` |
| Go | `vendor`, `build` |
| .NET | `bin`, `obj`, `build` |
| C / C++ | `CMakeFiles`, `cmake-build-*`, `build` |
| Swift / iOS | `Pods`, `.build`, `DerivedData`, `build` |
| Dart / Flutter | `.dart_tool`, `build`, `target` |
| PHP / Ruby | `vendor` |
| Generic | `coverage`, `htmlcov`, `.terraform`, `.stack-work` |

---

## Safety by design

- **Two-layer interception:** whitelist plus built-in protection for system paths (`/`, `/System`, `/usr`, `/bin`, `/etc`, `/Library`, `C:\Windows`, …).
- **Trash by default:** accidental deletions are recoverable from the system trash; permanent deletion has to be chosen explicitly (Settings default or the switch inside the confirm dialog) and confirmed twice.
- **No symlink traversal:** neither scanning nor deletion follows links elsewhere.
- **Path validation:** too-shallow paths (e.g. `/Users`) and the home directory itself are refused.
- **No network calls:** no version or vulnerability lookups, no telemetry.

---

## Architecture

```
src/
├── main.rs        window/icon setup, CLI: --scan-report / --deps-report
├── app.rs         app state (incl. cached list filtering/sorting), side navigation, header, status bar, clean & dep flows, confirm dialog, clean progress overlay
├── anim.rs        motion primitives: easing curves, exponential tween, pulse/spin phase, hand-drawn spinner and check mark
├── i18n.rs        translation tables (Lang + 350 ROWS + {0} placeholder filling)
├── theme.rs       palette (light/dark), CJK font fallback, hand-drawn card/button/chip/progress-bar/icon widgets
├── model.rs       artifact/project/language/kind models, size, count and relative-time formatting
├── rules.rs       artifact detection rules (strong signals + project evidence + home-dir noise filter)
├── scan.rs        scan engine: one walk to collect structure, rayon to size in parallel, atomics for progress
├── deps.rs        dependency store discovery and parsing (Versioned / UvCache / GoMod / SitePackages / NodeModules / CrateFiles / Buckets / Opaque)
├── config.rs      config persistence (language, whitelist, roots, theme, delete mode, scan options)
├── clean.rs       deletion (trash/permanent) + path guards + background clean job with progress + reveal in file manager
├── logo.rs        brand mark rendered procedurally (4×4 supersampling) for window icon / UI / icon assets
└── views/         the five pages: overview, scan & clean (custom virtualised list), dependencies, whitelist, settings
assets/            brand assets: logo.svg, multi-size PNGs, icon.icns / icon.ico
docs/screenshots/  documentation screenshots (generated by tests)
```

Data flow: `App` owns config and scan results → background threads scan (`ScanHandle` + `Progress` atomics) and clean (`CleanHandle` + `CleanProgress` atomics) → the main thread polls and drives the tweens → views render read-only and emit events that mutate state.

## Brand & icons

What the mark means: **a C-shaped ring, with the amber block in its opening being swept out** — the ring is what you keep, the block is the build artifact you reclaim. The indigo→violet gradient matches the UI accent, and the "C" still reads at 16 px.

| File | Purpose |
| --- | --- |
| `assets/logo.svg` | vector master, infinitely scalable — use it for print and promotional material |
| `assets/png/logo-{16,32,48,64,128,256,512,1024}.png` | raster sizes for README, stores and docs |
| `assets/icon.icns` | macOS app icon (packed from `assets/icon.iconset/` with `iconutil -c icns`) |
| `assets/icon.ico` | Windows icon (16–256 px, PNG payloads) |

Nothing here is read at runtime: the window icon comes from `logo::icon(256)`, and the in-app mark from `theme::logo()`, which renders the same geometry once and caches it as a texture — so there is no scaling blur and no image-decoding dependency. After changing the geometry, run `cargo test writes_logo_assets` to regenerate every PNG / ICO / iconset, then `iconutil` once for the `.icns`.

## Development & testing

```bash
cargo test                                  # all unit tests
cargo test render_doc_screenshots           # regenerate docs/screenshots/*.png (incl. dark theme)
cargo test render_clean_progress_screenshot # regenerate the clean-progress overlay shots
cargo test render_confirm_dialog_screenshot # regenerate the confirm dialog shots
cargo test render_welcome_screenshot        # regenerate the onboarding shots
cargo test writes_logo_assets               # regenerate logo bitmaps + icon.ico/iconset under assets/
```

Tests cover: multi-language artifact detection, whitelist protection, generic names, hidden `.venv`; Maven / Gradle hash dirs / Go modules / npm scopes / **uv package-level parsing**; i18n table completeness, uniqueness, all four languages and placeholder filling; headless rendering of every page and dialog in four languages; the background clean job (only the given targets are deleted, already-gone targets don't fail, progress atomics and summary are correct) plus the overlay screenshot; easing bounds, tween convergence and colour lerp endpoints; logo rendering (corners transparent, ring/chunk colour zones, opaque body); no scan on startup, selection semantics and the single-row clean guard.

### Packaging & releases

`.github/workflows/release.yml`: pushing a `v*` tag compiles **Linux x64 / Windows x64**, packs them into `tar.gz` / `zip` and creates a GitHub Release (with `SHA256SUMS.txt`).

```bash
git tag v0.0.2 && git push origin v0.0.2
```

macOS archives are built on a local machine and attached to the same release (hosted macOS runners are unavailable on some accounts, where the job is cancelled immediately; if your account supports them, set the repository variable `MACOS_RUNNERS=true` in Settings → Variables and CI produces them too):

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

`.github/workflows/ci.yml` runs `cargo fmt --check`, `cargo clippy -D warnings` and the unit tests on Linux and Windows (the screenshot tests are skipped in CI since they need a GPU).

Test coverage:

- artifact detection across mixed Node / Java / Python / Go / Rust trees, whitelist protection, generic directories not being misdetected, `.venv` inside hidden directories still detected;
- Maven / Gradle hash directories / Go modules / npm scopes / **uv cache package-level parsing**;
- i18n completeness, uniqueness, values in all four languages, placeholder filling;
- headless rendering of all five pages plus dialogs in four languages (no panics);
- no scan on startup, selection semantics (protected items never join select-all), per-row cleanup touching exactly one folder and refusing whitelisted ones, the dialog's delete-mode switch (scoped to that run, global config untouched), legacy config compatibility (a missing `lang` field keeps the whitelist).

## Configuration

`~/.config/cleandevs/config.json` (`~/Library/Application Support/cleandevs/config.json` on macOS):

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

Missing fields in an older config fall back to defaults — existing whitelists and roots are never lost.

## Known limitations

- Only deletes local files; there is no undo — recovery relies on the system trash.
- Purely hash-based caches (`~/.npm/_cacache`, `~/.gem`) are reported as a total, not per package; `~/.cache/uv` is package-level.
- CLI reports (`--scan-report` / `--deps-report`) print in Chinese; the GUI is multilingual.
- Headless environments cannot screenshot directly; the images here are produced with egui offscreen wgpu rendering and are reproducible on any machine.

## Roadmap

- [ ] Cleanup history and a "reclaimed this time" trend chart
- [ ] Dependency update checks (opt-in network)
- [ ] Custom rules (user-defined directory names / exclusions)
- [ ] More languages (Traditional Chinese, German, French)

## License

MIT — see [LICENSE](LICENSE).
