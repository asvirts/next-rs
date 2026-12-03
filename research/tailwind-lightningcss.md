# Tailwind v4 and lightningcss from a Rust build tool

Research for [asvirts/next-rs#36](https://github.com/asvirts/next-rs/issues/36). Gathered 2026-12-03 from primary sources: GitHub release assets, source code at the commits linked below, crates.io API data, and the projects' own docs. "Inferred" marks a conclusion drawn from the sources rather than stated in them. "Not verified" marks something I could not confirm.

## Answers

- **Tailwind v4 without Node:** the official standalone CLI is still published with every release. The latest is v4.3.5 (2026-11-06), with binaries for macOS x64/arm64, Linux x64/arm64 (glibc and musl) and **Windows x64 only**. There is **no Windows arm64 binary in v4**: v3 had one, and a PR to bring it back is still open. Each binary is 80–106 MB because it is Bun-compiled JavaScript. Every non-JS framework checked downloads this same binary from GitHub releases at a pinned version and runs it as a subprocess: Phoenix, Rails (through the `tailwindcss-ruby` gem), cargo-leptos, Dioxus `dx` and Trunk. None of them embed Tailwind.
- **Is Tailwind's compiler a Rust crate?** No. The compiler (`packages/tailwindcss`) is TypeScript. Only the scanner, `crates/oxide` (the Rust package `tailwindcss-oxide`), is Rust, and it is **not published on crates.io**. Node and Bun reach it through a napi `cdylib`. Its API is the scanner only (find files, extract candidate class names). It does not generate CSS. Some new third-party Rust reimplementations exist (`tailwind`, `snapfire_tailwind`, all from Oct–Nov 2026, with a few hundred downloads). They are too young to build on.
- **Source detection in `.rs` files:** Tailwind scans every file as plain text, not as code, except gitignored files, `node_modules`, binary files, CSS files and lock files. `.rs` is in its template-extension list and has its own Rust pre-processor. That pre-processor rewrites Leptos `class:` to `class `, and applies Maud handling only if the file contains `html!`. Class names inside `rsx!` string literals are found with no configuration, as long as each class appears as a whole literal token. `@source "<path>"`, `@source not`, `source(none)`/`source("../src")` and `@source inline("...")` (a safelist) cover the cases auto-detection misses. `target/` is skipped **only because `.gitignore` lists it**: it is not in Tailwind's built-in ignore list.
- **CLI interface:** `tailwindcss -i <in.css|-> -o <out.css|-> [--watch[=always]] [--poll[=ms]] [--minify] [--optimize] [--map[=file]] [--cwd dir] [--silent]`. Output defaults to stdout. In `--watch` mode the CLI **exits when its stdin closes** unless `--watch=always`. Dioxus works around this by holding the child's stdin open.
- **Does its output go through lightningcss already?** Only with `--minify` or `--optimize`. Then Tailwind runs lightningcss 1.33.0 (twice) with **fixed targets** (Safari 16.4, Chrome 111, Firefox 128). It always lowers nesting and media-query ranges. It never lowers logical properties, `:dir()` or `light-dark()`. The CLI has no flag to change these targets. Without either flag, the raw compiler output is written with no lightningcss pass.
- **lightningcss as a library:** the crate is `lightningcss = "1.0.0-alpha.72"` (2026-07-20, the same code as npm 1.33.0), licensed MPL-2.0. It has never had a stable release, and the Rust API **broke between alpha.70 and alpha.71**: `SourceProvider::resolve` changed its return type. Pin it exactly (`=1.0.0-alpha.72`), as Trunk does. It covers everything on the ticket's list:
  - CSS Modules (`ParserOptions.css_modules = Some(css_modules::Config { pattern, dashed_idents, animation, grid, custom_idents, container, pure })`)
  - patterns with `[name]`, `[local]`, `[hash]`, `[content-hash]`
  - an exports map (`ToCssResult.exports: HashMap<String, CssModuleExport { name, composes, is_referenced }>`)
  - `composes` (local, `from "./file"`, `from global`)
  - `:global(...)` (function syntax only)
  - scoped dashed idents and `var(--x from "./file")`
  - `@import` bundling (`bundler::Bundler` + `FileProvider`, or your own `SourceProvider`)
  - minify (`StyleSheet::minify` + `PrinterOptions.minify`)
  - targets (`Targets { browsers, include, exclude }`, plus `Browsers::from_browserslist` behind the `browserslist` feature)
  - source maps (`PrinterOptions.source_map`, `sourcemap` feature)
- **Hashing detail that matters:** lightningcss's `[hash]` is a 32-bit `std::hash::DefaultHasher` hash of the file path. The path is made relative to `PrinterOptions.project_root` when the file path is absolute. It is not a content hash: use `[content-hash]` for that. Rust's documentation says `DefaultHasher` output may change between Rust releases. Dioxus's `create_module_hash` uses `DefaultHasher` over the path too.
- **Prior art for typed CSS Modules:** every crate that gives typed class names does it with a **proc macro that reads the file at compile time**, not build.rs codegen.
  - Dioxus `#[css_module("/assets/x.css")] struct Styles;` generates `Styles::snake_case_name` constants. It uses its own winnow parser, not lightningcss, and hashes the path. Reading a constant registers the stylesheet lazily through `Deref`.
  - turf's `style_sheet!("x.scss")` compiles SCSS with grass, renames classes with a lightningcss visitor, and generates `ClassName::SCREAMING_CASE` constants plus a `STYLE_SHEET` string. It emits `include_bytes!` so cargo rebuilds when the file changes. Its **default class ids are random on every compile**.
  - stylist is a runtime CSS-in-Rust library: random or counter class names, with a runtime registry that removes duplicates.
  - stylers (last released 2023) pairs a proc macro with a build.rs that re-parses `src/**/*.rs` with `syn` to collect styles into one CSS file. Its class names are seeded from the style content.

## 1. Tailwind CSS v4 without Node

### 1.1 Standalone CLI availability

- Latest release **v4.3.5**, published 2026-11-06 ([release][tw-rel]). Assets: `tailwindcss-linux-arm64` (101 MB), `-linux-arm64-musl` (94 MB), `-linux-x64` (103 MB), `-linux-x64-musl` (97 MB), `-macos-arm64` (80 MB), `-macos-x64` (88 MB), `-windows-x64.exe` (106 MB), plus `sha256sums.txt` ([release][tw-rel]; sizes from the GitHub release API).
- The binaries come from `bun build --compile` of the JS CLI. The build script lists exactly those seven targets and uses Bun "baseline" builds for x64 "to ensure compatibility with older hardware" ([build.ts][tw-standalone-build]).
- **No Windows arm64 in v4.** v3.4.17 shipped `tailwindcss-windows-arm64.exe`, but v4.0.0 through v4.3.5 do not ([v3.4.17][tw-v3417], [v4.0.0][tw-v400]). PR [#20552 "Add Windows ARM64 standalone binary"][tw-pr-winarm] has been open since 2026-10-08. Linux armv7 was also dropped in v4 (same release lists).
- The standalone binary bundles the first-party plugins `@tailwindcss/forms`, `@tailwindcss/typography` and `@tailwindcss/aspect-ratio` as dependencies ([standalone package.json][tw-standalone-pkg]). **Not verified:** whether third-party JS plugins loaded with `@plugin "./x.js"` work in the standalone binary.
- The compiler is TypeScript. The repo is about 4.1 MB TypeScript and 0.9 MB Rust (GitHub languages API), and `packages/tailwindcss/src` (`compile.ts`, `candidate.ts`, `apply.ts`, …) is all `.ts` ([tree][tw-pkg-src]). The Rust lives in `crates/`: `oxide` (scanner), `node` (napi binding, `crate-type = ["cdylib"]`), and vendored `ignore` and `classification-macros` ([oxide Cargo.toml][tw-oxide-cargo], [node Cargo.toml][tw-node-cargo]).
- `tailwindcss-oxide` (version `0.1.0` in its Cargo.toml) **is not on crates.io**: the crates.io API answers "crate `tailwindcss-oxide` does not exist" ([crates.io][crates-oxide]). Using it from Rust means a git dependency on an internal crate with no stability promise, and it only scans. It does not produce CSS (inferred from its module list: `scanner`, `extractor`, `glob`, `paths` ([src][tw-oxide-src])).
- Third-party Rust ports exist, all very new: `tailwind` 0.6.1 (created 2026-11-13, 122 downloads; ships as an "Actually Portable Executable" and claims file-by-file parity with 4.3.5 ([README][tailwind-com])), `snapfire_tailwind` 0.3.2 (created 2026-10-15, 214 downloads), and `encre-css` 0.21.1 (Tailwind-*compatible*, not v4 itself) (crates.io API). `tailwind-embed` just runs the official CLI from a proc macro ([README][tailwind-embed]). **Not verified:** how accurate any of these ports is.

### 1.2 How non-JS frameworks ship it

All five download the official binary from `github.com/tailwindlabs/tailwindcss/releases/download/v<ver>/tailwindcss-<target>` and run it as a child process. None of them link Tailwind in.

| Tool | Pinned default | How it is invoked | Source |
| --- | --- | --- | --- |
| Phoenix `tailwind` (Hex) | `4.3.0` | Mix task. Profiles with `args`/`cd`. Binary downloaded into `_build`. `:path` override, `:target` override (e.g. `linux-x64-musl`). Dev watcher runs it with `--watch`. | [lib/tailwind.ex][phx] |
| Rails `tailwindcss-rails` → `tailwindcss-ruby` | `v4.3.4` | One platform-specific gem per OS/arch with the binary vendored inside. The gem version mirrors the upstream version. `TAILWINDCSS_INSTALL_DIR` override. | [gemspec][rails-gemspec], [upstream.rb][tw-ruby-up], [README][tw-ruby-readme] |
| cargo-leptos | `v4.2.1` (env `LEPTOS_TAILWIND_VERSION`) | Downloads on first use; a `no_downloads` feature requires it on `PATH`. Runs once per rebuild with `--input`, `--output <tmp>`, and `--minify` in release (**no `--watch`**). Then runs its **own lightningcss pass** (browserslist targets, minify in release). | [exe.rs][leptos-exe], [version.rs][leptos-ver], [tailwind.rs][leptos-tw], [style.rs][leptos-style] |
| Dioxus `dx` | `v4.1.5` (`v3.4.15` for v3 projects) | Auto-detects `tailwind.css` in the manifest dir. Writes `assets/tailwind.css`. `dx serve` keeps `tailwindcss --watch` running and **holds stdin open by hand** because "the tw watcher blocks on stdin". | [packages/dx/src/tailwind.rs][dx-tw] |
| Trunk | `4.3.3` | `<link data-trunk rel="tailwind-css" href=…>`. Runs `--input … --output …`, adding `--minify` unless `data-no-minify`. Adds SRI integrity. Also supports `tailwindcss-extra` (a DaisyUI-bundled fork). | [tools.rs][trunk-tools], [tailwind_css.rs][trunk-tw] |

Notes:
- The `tailwindcss-ruby` README still lists `arm-linux (linux-armv7)` as supported, but its `upstream.rb` platform map for v4 has no armv7 entry ([README][tw-ruby-readme] vs [upstream.rb][tw-ruby-up]). The code is current; the README is stale.
- **Not verified:** whether any of these tools check downloads against `sha256sums.txt`. I did not find checksum code in the Phoenix module ([tailwind.ex][phx]), but I did not audit the others for it.

### 1.3 Source detection and `.rs` / `rsx!`

- Detection treats files as plain text: "Tailwind treats all of your source files as plain text, and doesn't attempt to actually parse your files as code in any way". It keeps any token that could be a class name, and dynamically built names (`bg-${color}-600`) are never found ([docs][tw-detect]).
- Scanned by default: everything except files in `.gitignore`, `node_modules`, binary files, CSS files and lock files ([docs][tw-detect]). The built-in ignore lists in the scanner are dirs `.git .hg .jj .next .parcel-cache .pnpm-store .svelte-kit .svn .turbo .venv .vercel .yarn __pycache__ node_modules venv`, extensions `less lock sass scss styl log`, and files `package-lock.json pnpm-lock.yaml bun.lockb .gitignore .env .env.*` ([ignored-content-dirs.txt][tw-ign-dirs], [ignored-extensions.txt][tw-ign-ext], [ignored-files.txt][tw-ign-files], [auto_source_detection.rs][tw-asd]). **`target/` is not in the list**, so a Cargo project depends on its `.gitignore` to keep Tailwind out of `target/` (inferred).
- `rs` is in `template-extensions.txt` ([fixture][tw-tpl-ext]). `pre_process_input` sends `"rs"` to `Rust.process` ([scanner/mod.rs][tw-scanner]). The Rust pre-processor ([rust.rs][tw-rust-pp]):
  - replaces `" class:"`, `"\tclass:"` and `"\nclass:"` with `" class "` (Leptos support, PR #18093)
  - if the file contains `html!`, also runs a Maud pass that blanks string quotes and turns `.` (outside brackets and not between digits) into spaces, so `.flex.items-center` splits into classes.
  - So `rsx! { div { class: "flex p-4", … } }` needs no special handling: `flex` and `p-4` are ordinary tokens. **Inferred:** a next.rs macro must not be named `html!`, or its files would get Maud handling.
- Directives for what auto-detection misses ([docs][tw-detect]):
  - `@source "../path"`: add a path, e.g. a gitignored dependency
  - `@import "tailwindcss" source("../src")`: set the base path (default: the CWD)
  - `@source not "../path"`: exclude a path
  - `@import "tailwindcss" source(none)`: disable auto-detection and list sources explicitly
  - `@source inline("{hover:,focus:,}underline")`: safelist with brace expansion
- Tailwind's docs **advise against using CSS Modules together with Tailwind**. Bundlers process each module separately, so "if you have 50 CSS modules in a project, Tailwind needs to run 50 separate times". `@apply` inside a module needs `@reference "../app.css"`, or plain `var(--color-blue-500)` instead ([compatibility][tw-compat]).

### 1.4 CLI interface and its lightningcss pass

- Options ([build/index.ts][tw-cli]):
  - `-i/--input` (`-` = stdin)
  - `-o/--output` (default `-` = stdout)
  - `-w/--watch` (`always` keeps watching after stdin closes)
  - `--poll[=ms]`
  - `-m/--minify` ("Optimize and minify")
  - `--optimize` ("Optimize the output without minifying")
  - `--cwd` (default `.`)
  - `--map` (inline with no value, or a file path)
  - `--silent`
- Watch mode: "Abort the watcher if `stdin` is closed to avoid zombie processes. You can disable this behavior with `--watch=always`" ([build/index.ts][tw-cli]). A parent process that spawns `tailwindcss --watch` must keep the child's stdin pipe open or pass `--watch=always`, as Dioxus does ([dx tailwind.rs][dx-tw]). The CLI prints `Done in …` to stderr after each build, and cargo-leptos checks for that line to detect success ([cargo-leptos tailwind.rs][leptos-tw]).
- lightningcss runs **only when `--minify` or `--optimize` is passed** (`if (args['--minify'] || args['--optimize'])` → `optimize(...)`) ([build/index.ts][tw-cli]). `optimize()` in `@tailwindcss/node` calls lightningcss `transform` with ([optimize.ts][tw-optimize]):
  - `targets: { safari: 16.4, ios_saf: 16.4, firefox: 128, chrome: 111 }`
  - `include: Features.Nesting | Features.MediaQueries`
  - `exclude: Features.LogicalProperties | Features.DirSelector | Features.LightDark`
  - `drafts.customMedia`, `nonStandard.deepSelectorCombinator`, `errorRecovery: true`
  - and it runs the transform **twice** "to ensure that adjacent rules are merged after nesting is applied".
- Those targets match Tailwind v4's stated browser floor: Chrome 111, Safari 16.4, Firefox 128 ([compatibility][tw-compat]). The workspace pins `lightningcss: 1.33.0` and patches it ([pnpm-workspace.yaml][tw-pnpm-ws]).
- **Inferred:** because `include: Features.Nesting` is set, the compiler's raw output (no `--minify`/`--optimize`) still contains CSS nesting. A tool that runs its own lightningcss pass afterwards, as cargo-leptos does, can choose its own targets instead of Tailwind's fixed ones.

## 2. lightningcss as a Rust library

### 2.1 Version and stability

- crates.io: `lightningcss` max version **`1.0.0-alpha.72`**, published 2026-07-20; `max_stable_version: null`. Features: `default = ["bundler", "nodejs", "sourcemap"]`, plus `browserslist`, `serde`, `visitor`, `into_owned`, `substitute_variables`, `jsonschema`, `cli`. License **MPL-2.0** (crates.io API; [Cargo.toml @ v1.33.0][lcss-cargo]).
- Crate alphas follow npm releases on the same day (alpha.72 ↔ npm v1.33.0 on 2026-07-20; alpha.71 ↔ v1.32.0 on 2026-03-09) ([releases][lcss-releases]; crates.io version dates).
- **The Rust API breaks between alphas.** `SourceProvider::resolve` returned `Result<PathBuf, _>` at v1.31.0 ([bundler.rs @ v1.31.0][lcss-bundler-131]) and `Result<ResolveResult, _>` (`External(String) | File(PathBuf)`) from v1.32.0 on ([bundler.rs @ v1.32.0][lcss-bundler-132], [v1.33.0 notes: "Add `external` to return type of `resolve`"][lcss-rel-133]). Trunk pins it exactly: `lightningcss = "=1.0.0-alpha.72"` with the comment "pin lightningcss, used by trunk, also pulled in by minify-html" ([Trunk Cargo.toml][trunk-cargo]).
- Releases come every few months, mostly adding CSS features and fixes ([v1.33.0][lcss-rel-133], v1.32.0, v1.31.0, v1.30.0 notes on the [releases page][lcss-releases]).

### 2.2 API surface a build step calls

From `src/stylesheet.rs`, `src/parser.rs`, `src/printer.rs`, `src/bundler.rs` and `src/targets.rs` at v1.33.0 ([stylesheet.rs][lcss-ss], [parser.rs][lcss-parser], [printer.rs][lcss-printer], [bundler.rs][lcss-bundler], [targets.rs][lcss-targets]):

```rust
// parse one file
let mut sheet = StyleSheet::parse(&code, ParserOptions {
    filename: "app/button.module.css".into(),
    css_modules: Some(css_modules::Config { pattern, dashed_idents, animation, grid,
                                            custom_idents, container, pure }),
    source_index: 0, error_recovery: false, warnings: None, flags: ParserFlags::empty(),
})?;
// or bundle @imports
let fs = FileProvider::new();
let mut bundler = Bundler::new(&fs, /*source_map*/ None, parser_options);
let mut sheet = bundler.bundle(Path::new("app/global.css"))?;

sheet.minify(MinifyOptions { targets, unused_symbols })?;          // structural minify + lowering
let out: ToCssResult = sheet.to_css(PrinterOptions {
    minify: true, source_map: Some(&mut sm), project_root: Some(root),
    targets, analyze_dependencies: None, pseudo_classes: None,
})?;
// out.code: String, out.exports: Option<CssModuleExports>,
// out.references: Option<CssModuleReferences>, out.dependencies: Option<Vec<Dependency>>
```

- `Targets { browsers: Option<Browsers>, include: Features, exclude: Features }`. `Browsers::from_browserslist(["defaults"])` and `Browsers::load_browserslist()` need the `browserslist` feature ([targets.rs][lcss-targets]). cargo-leptos uses `Browsers::from_browserslist` ([style.rs][leptos-style]).
- The bundler "combine[s] a CSS file and all of its dependencies into a single merged style sheet … following `@import` order, and wrapped in the necessary `@media`, `@supports`, and `@layer` rules" ([bundler.rs][lcss-bundler]).
- `PrinterOptions.analyze_dependencies` replaces `@import`/`url()` with placeholders and returns them in `dependencies`, for asset-URL rewriting ([printer.rs][lcss-printer]).

### 2.3 CSS Modules behaviour

From the docs ([css-modules.md][lcss-cssm-doc]) and code ([css_modules.rs][lcss-cssm]):

- **Scope:** class names, ids, `@keyframes`, `@counter-style`, grid lines and areas, and container names are local by default. Custom properties and other `<dashed-ident>`s become local only with `dashed_idents: true`. `animation`, `grid`, `custom_idents` and `container` toggles all default to `true`.
- **Pattern:** the default is `[hash]_[local]`. Placeholders are `[name]` (file stem, with dots turned into `-`), `[local]`, `[hash]` ("A hash of the full file path") and `[content-hash]`. For CSS grid, `[local]` must come last so the browser's `-start`/`-end` line names still work.
- **Hash:** `hash()` writes the path string into `std::collections::hash_map::DefaultHasher`, truncates `finish()` to `u32`, and encodes it with a 64-character alphabet. If `[hash]` comes first and the result starts with a digit, it gets a `_` prefix. When the file path is absolute and `project_root` is set, the path is made relative first (`diff_paths`) ([css_modules.rs][lcss-cssm]). Rust's docs say `DefaultHasher`'s "internal algorithm is not specified, and so it and its hashes should not be relied upon over releases" ([std docs][std-defaulthasher]). **Inferred:**
  - class names can change on a Rust toolchain upgrade
  - the same relative path with `\` on Windows gives a different hash
  - proc macros run on the host, so a server build and a wasm32 build on the same toolchain compute the same names.
- **Exports:** `CssModuleExports = HashMap<String, CssModuleExport>`, where `CssModuleExport { name: String, composes: Vec<CssModuleReference>, is_referenced: bool }` and `CssModuleReference` is `Local { name } | Global { name } | Dependency { name, specifier }`.
- **`composes`:**
  - `composes: a b;` is local
  - `composes: x from './colors.module.css';` produces a `Dependency` reference. "It is the caller's responsibility to resolve this dependency … When using the `bundle` API, this is handled automatically."
  - `composes: x from global;` is global.
  - `handle_composes` only accepts selectors that are a single class.
- **`:global(.x)`** opts one selector out of scoping. Not supported: the non-function `:local`/`:global` forms, `@value`, and the ICSS `:import`/`:export` rules ([docs][lcss-cssm-doc]).
- **`pure: true`:** every rule must contain a class or id selector, as in css-loader's `pure` mode.

## 3. Prior art: typed CSS Modules in Rust

| Crate | Mechanism | Rust identifiers | Naming / hashing | Dedup / injection | Source |
| --- | --- | --- | --- | --- | --- |
| **Dioxus `#[css_module]`** (manganis 0.8.0-alpha.4) | Attribute proc macro on a unit struct. `std::fs::read_to_string` of the file at expansion time. | `impl Styles { pub const my_class: __CssIdent = … }`. Names converted to snake_case (`.fooBar` → `foo_bar`, `.my-class` → `my_class`). Only class selectors are exposed. | Own winnow parser (`get_class_mappings`), not lightningcss. Hash = first 8 hex chars of `DefaultHasher(path)`. `.my-class` → `my-class-<hash>`. `:global(.x)` is kept as-is. | `Deref`/`Display` on the constant calls `document::insert_stylesheet(ASSET)`, so a stylesheet is loaded only once one of its classes is used. `dx` separately rewrites the file with the same hash function, then minifies with lightningcss. | [css_module.rs (macro)][mg-macro], [css_module.rs (core)][mg-core], [css_module_parser.rs][mg-parser], [dx opt/css.rs][dx-css], [example][dx-example] |
| **turf** 0.10.1 | Function-like proc macro `style_sheet!("x.scss")` / `inline_style_sheet!{}`. grass compiles SCSS, then a lightningcss **visitor** renames classes. Emits `include_bytes!` of the files so cargo tracks them. | `struct ClassName; impl ClassName { pub const TOP_LEVEL_CLASS: &str = …; }` plus `static STYLE_SHEET: &str`. | Template configured in `[package.metadata.turf.class_names]` (default `class-<id>`), with `<id>`, `<original_name>`, `<name_hash>` (xxh3 of the class name), `<style_sheet_hash>`. **`<id>` is random, seeded from `getrandom` on each compile.** | The CSS string is embedded in the binary. Optional `file_output` writes one global or per-file CSS. | [README][turf-readme], [transformer.rs][turf-tx], [turf_macros lib.rs][turf-macros] |
| **stylist** 0.15.1 | Runtime CSS-in-Rust (`style!`, `css!` macros, `Style::new`). Styles are parsed into an AST and mounted at runtime. | No per-class identifiers: one generated class per style block (e.g. `stylist-uSu9NZZu`). | `fastrand` 8-char alphanumeric (`random` feature) or a counter `style-N`. | A runtime registry keyed by `StyleKey` returns the cached style for identical CSS. | [README][stylist-readme], [utils.rs][stylist-utils], [style.rs][stylist-style] |
| **stylers** 1.0.0-alpha (2023) | Proc macro `style!{}` / `style_sheet!("x.css")` **plus a build.rs** (`stylers::build`) that globs `src/**/*.rs`, parses it with `syn`, finds `let x = style!{…}` in fn bodies, and writes one CSS file. | No per-class identifiers: one scoped class per component. | `Class::rand_class_from_seed(<token stream or file content>)`, deterministic from content. | Same content gives the same class. A single output file. | [README][stylers-readme], [stylers lib.rs][stylers-lib] |
| **css-modules** 0.5.2 / **css_mod** 0.1.5 | Old (last release 2019 / 2022). | — | — | — | crates.io API |

**Inferred observations for a framework that builds twice (server + wasm32 islands):**
- Class-name generation must be deterministic across the two `cargo` invocations. turf's default random `<id>` and stylist's runtime-random names would give the server-rendered HTML and the hydrated island different class names. Path-hash schemes (lightningcss `[hash]`, Dioxus) and content-seeded schemes (stylers) do not have this problem.
- Dioxus keeps two copies of the transform, one in the macro and one in `dx`, and they must agree. If a `css_module!` macro and `cargo next` both call the same lightningcss transform with the same `Config` and `project_root`, there is a single source of truth: the macro reads `exports` for identifiers and the CLI writes `code` for the stylesheet.
- A proc macro that reads a file needs to tell cargo about the dependency. turf does this by emitting `include_bytes!` ([turf_macros][turf-macros]). **Not verified:** whether Dioxus's macro tracks the file the same way (through the asset linker section).

## Unverified / open

- Whether third-party JS `@plugin` files load in the Bun-compiled standalone binary.
- Whether any of Phoenix, tailwindcss-ruby, cargo-leptos, Dioxus or Trunk verify `sha256sums.txt`.
- Whether the new Rust Tailwind ports (`tailwind`, `snapfire_tailwind`) really match the official output.
- When, or whether, PR #20552 (Windows arm64) will merge.
- How the Dioxus `css_module` macro triggers a rebuild when the CSS file changes.

<!-- sources -->
[tw-rel]: https://github.com/tailwindlabs/tailwindcss/releases/tag/v4.3.5
[tw-v3417]: https://github.com/tailwindlabs/tailwindcss/releases/tag/v3.4.17
[tw-v400]: https://github.com/tailwindlabs/tailwindcss/releases/tag/v4.0.0
[tw-pr-winarm]: https://github.com/tailwindlabs/tailwindcss/pull/20552
[tw-standalone-build]: https://github.com/tailwindlabs/tailwindcss/blob/f95406ebb8d9c53d377e0ebb5467c318704c93cf/packages/@tailwindcss-standalone/scripts/build.ts
[tw-standalone-pkg]: https://github.com/tailwindlabs/tailwindcss/blob/f95406ebb8d9c53d377e0ebb5467c318704c93cf/packages/@tailwindcss-standalone/package.json
[tw-pkg-src]: https://github.com/tailwindlabs/tailwindcss/tree/f95406ebb8d9c53d377e0ebb5467c318704c93cf/packages/tailwindcss/src
[tw-oxide-cargo]: https://github.com/tailwindlabs/tailwindcss/blob/f95406ebb8d9c53d377e0ebb5467c318704c93cf/crates/oxide/Cargo.toml
[tw-node-cargo]: https://github.com/tailwindlabs/tailwindcss/blob/f95406ebb8d9c53d377e0ebb5467c318704c93cf/crates/node/Cargo.toml
[tw-oxide-src]: https://github.com/tailwindlabs/tailwindcss/tree/f95406ebb8d9c53d377e0ebb5467c318704c93cf/crates/oxide/src
[crates-oxide]: https://crates.io/crates/tailwindcss-oxide
[tw-rust-pp]: https://github.com/tailwindlabs/tailwindcss/blob/f95406ebb8d9c53d377e0ebb5467c318704c93cf/crates/oxide/src/extractor/pre_processors/rust.rs
[tw-scanner]: https://github.com/tailwindlabs/tailwindcss/blob/f95406ebb8d9c53d377e0ebb5467c318704c93cf/crates/oxide/src/scanner/mod.rs
[tw-asd]: https://github.com/tailwindlabs/tailwindcss/blob/f95406ebb8d9c53d377e0ebb5467c318704c93cf/crates/oxide/src/scanner/auto_source_detection.rs
[tw-ign-dirs]: https://github.com/tailwindlabs/tailwindcss/blob/f95406ebb8d9c53d377e0ebb5467c318704c93cf/crates/oxide/src/scanner/fixtures/ignored-content-dirs.txt
[tw-ign-ext]: https://github.com/tailwindlabs/tailwindcss/blob/f95406ebb8d9c53d377e0ebb5467c318704c93cf/crates/oxide/src/scanner/fixtures/ignored-extensions.txt
[tw-ign-files]: https://github.com/tailwindlabs/tailwindcss/blob/f95406ebb8d9c53d377e0ebb5467c318704c93cf/crates/oxide/src/scanner/fixtures/ignored-files.txt
[tw-tpl-ext]: https://github.com/tailwindlabs/tailwindcss/blob/f95406ebb8d9c53d377e0ebb5467c318704c93cf/crates/oxide/src/scanner/fixtures/template-extensions.txt
[tw-cli]: https://github.com/tailwindlabs/tailwindcss/blob/f95406ebb8d9c53d377e0ebb5467c318704c93cf/packages/@tailwindcss-cli/src/commands/build/index.ts
[tw-optimize]: https://github.com/tailwindlabs/tailwindcss/blob/f95406ebb8d9c53d377e0ebb5467c318704c93cf/packages/@tailwindcss-node/src/optimize.ts
[tw-pnpm-ws]: https://github.com/tailwindlabs/tailwindcss/blob/f95406ebb8d9c53d377e0ebb5467c318704c93cf/pnpm-workspace.yaml
[tw-detect]: https://tailwindcss.com/docs/detecting-classes-in-source-files
[tw-compat]: https://tailwindcss.com/docs/compatibility
[tailwind-com]: https://github.com/sntran/tailwind.com
[tailwind-embed]: https://github.com/kenjiwho/tailwind-embed
[phx]: https://github.com/phoenixframework/tailwind/blob/f0cca341e78f49d62e31f97ff4119c2350df118c/lib/tailwind.ex
[rails-gemspec]: https://github.com/rails/tailwindcss-rails/blob/main/tailwindcss-rails.gemspec
[tw-ruby-up]: https://github.com/flavorjones/tailwindcss-ruby/blob/19fba0bea44c9b7d2f65a2c778c6010ac56f8e73/lib/tailwindcss/ruby/upstream.rb
[tw-ruby-readme]: https://github.com/flavorjones/tailwindcss-ruby/blob/19fba0bea44c9b7d2f65a2c778c6010ac56f8e73/README.md
[leptos-exe]: https://github.com/leptos-rs/cargo-leptos/blob/27c8737772211d83ec0b24dde8f854834c18e0b8/src/ext/exe.rs
[leptos-ver]: https://github.com/leptos-rs/cargo-leptos/blob/27c8737772211d83ec0b24dde8f854834c18e0b8/src/config/version.rs
[leptos-tw]: https://github.com/leptos-rs/cargo-leptos/blob/27c8737772211d83ec0b24dde8f854834c18e0b8/src/compile/tailwind.rs
[leptos-style]: https://github.com/leptos-rs/cargo-leptos/blob/27c8737772211d83ec0b24dde8f854834c18e0b8/src/compile/style.rs
[dx-tw]: https://github.com/DioxusLabs/dioxus/blob/53c8f4555bcbc1c0869b3d8e5ead760d2ea37743/packages/dx/src/tailwind.rs
[dx-css]: https://github.com/DioxusLabs/dioxus/blob/53c8f4555bcbc1c0869b3d8e5ead760d2ea37743/packages/dx/src/opt/css.rs
[dx-example]: https://github.com/DioxusLabs/dioxus/blob/53c8f4555bcbc1c0869b3d8e5ead760d2ea37743/examples/03-assets-styling/css_modules.rs
[mg-macro]: https://github.com/DioxusLabs/dioxus/blob/53c8f4555bcbc1c0869b3d8e5ead760d2ea37743/packages/manganis/manganis-macro/src/css_module.rs
[mg-core]: https://github.com/DioxusLabs/dioxus/blob/53c8f4555bcbc1c0869b3d8e5ead760d2ea37743/packages/manganis/manganis-core/src/css_module.rs
[mg-parser]: https://github.com/DioxusLabs/dioxus/blob/53c8f4555bcbc1c0869b3d8e5ead760d2ea37743/packages/manganis/manganis-core/src/css_module_parser.rs
[trunk-tools]: https://github.com/trunk-rs/trunk/blob/ffe2548b3b6d2cabdf1b2f72e087295fb7cfd87e/src/tools.rs
[trunk-tw]: https://github.com/trunk-rs/trunk/blob/ffe2548b3b6d2cabdf1b2f72e087295fb7cfd87e/src/pipelines/tailwind_css.rs
[trunk-cargo]: https://github.com/trunk-rs/trunk/blob/ffe2548b3b6d2cabdf1b2f72e087295fb7cfd87e/Cargo.toml
[lcss-releases]: https://github.com/parcel-bundler/lightningcss/releases
[lcss-rel-133]: https://github.com/parcel-bundler/lightningcss/releases/tag/v1.33.0
[lcss-cargo]: https://github.com/parcel-bundler/lightningcss/blob/v1.33.0/Cargo.toml
[lcss-ss]: https://github.com/parcel-bundler/lightningcss/blob/v1.33.0/src/stylesheet.rs
[lcss-parser]: https://github.com/parcel-bundler/lightningcss/blob/v1.33.0/src/parser.rs
[lcss-printer]: https://github.com/parcel-bundler/lightningcss/blob/v1.33.0/src/printer.rs
[lcss-bundler]: https://github.com/parcel-bundler/lightningcss/blob/v1.33.0/src/bundler.rs
[lcss-bundler-131]: https://github.com/parcel-bundler/lightningcss/blob/v1.31.0/src/bundler.rs
[lcss-bundler-132]: https://github.com/parcel-bundler/lightningcss/blob/v1.32.0/src/bundler.rs
[lcss-targets]: https://github.com/parcel-bundler/lightningcss/blob/v1.33.0/src/targets.rs
[lcss-cssm]: https://github.com/parcel-bundler/lightningcss/blob/v1.33.0/src/css_modules.rs
[lcss-cssm-doc]: https://github.com/parcel-bundler/lightningcss/blob/v1.33.0/website/pages/css-modules.md
[std-defaulthasher]: https://doc.rust-lang.org/std/hash/struct.DefaultHasher.html
[turf-readme]: https://github.com/myFavShrimp/turf/blob/18036dcc3555d7de93eb8262f7be1693e0701662/README.md
[turf-tx]: https://github.com/myFavShrimp/turf/blob/18036dcc3555d7de93eb8262f7be1693e0701662/turf_internals/src/transformer.rs
[turf-macros]: https://github.com/myFavShrimp/turf/blob/18036dcc3555d7de93eb8262f7be1693e0701662/turf_macros/src/lib.rs
[stylist-readme]: https://github.com/futursolo/stylist-rs/blob/6686a648b4ac954b9e1900746ea0eac7657cfa96/README.md
[stylist-utils]: https://github.com/futursolo/stylist-rs/blob/6686a648b4ac954b9e1900746ea0eac7657cfa96/packages/stylist/src/utils.rs
[stylist-style]: https://github.com/futursolo/stylist-rs/blob/6686a648b4ac954b9e1900746ea0eac7657cfa96/packages/stylist/src/style.rs
[stylers-readme]: https://github.com/abishekatp/stylers/blob/2bbb87cb656cfcc6977328274be3a80a24883b4c/README.md
[stylers-lib]: https://github.com/abishekatp/stylers/blob/2bbb87cb656cfcc6977328274be3a80a24883b4c/stylers/src/lib.rs
