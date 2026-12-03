# v0.1 ships one app stylesheet, built by `cargo next` from the same transform the macros use

All of an app's CSS goes into **one hashed stylesheet**, linked once in the root layout's head: the files the root layout names with `global_css!`, Tailwind's output, every `css_module!` and every `style!{}` block. `cargo next` builds it in a CSS step that runs alongside the islands build. That step finds the three macros by scanning the crate's `.rs` files with `syn`, so it doesn't wait for a compile. Both the macros and that step call one function in `next-build`, which runs lightningcss (pinned to `=1.0.0-alpha.72`) over a module and returns its CSS and its class map. The macro uses the class map for the typed names, and the CSS step writes the CSS, so the two can't disagree. Class names are `{local}_{h}`, where `h` is a stable hash (not Rust's `DefaultHasher`) of the module's crate-relative path with `/` separators, plus the block's index for `style!{}`. They are identical in the server build and the islands build, and on every machine and toolchain.

Tailwind runs when a global stylesheet imports `tailwindcss`. `cargo next` downloads Tailwind's pinned standalone CLI on first use, checks it against a sha256 embedded in cargo-next, and caches it per version. It feeds Tailwind the stylesheet on stdin with `@source not "target"` prepended. It runs Tailwind unminified, once per build (never in watch mode), then does its own lightningcss pass with next.rs's browser targets. Windows arm64 uses the x64 binary under emulation until Tailwind ships an arm64 one.

The hashed stylesheet URL goes into the manifest compiled into the server (ADR-0010), and **the Build ID now hashes the stylesheet as well as the islands bundle**, because the browser links to it.

We chose one stylesheet because Rust has no module import graph that a bundler can follow: `cargo next` can't tell which components, and therefore which CSS Modules, a route uses without analysing the whole crate. Tailwind already emits one file per app. One render-blocking stylesheet, cached immutably, also removes every CSS problem from soft navigation and kept pages (ADR-0005, ADR-0013): nothing ever has to be loaded or unloaded before a swap. Evidence: [Styling build pipeline](https://github.com/asvirts/next-rs/issues/37) and [Tailwind v4 and lightningcss from a Rust build tool](https://github.com/asvirts/next-rs/issues/36).

## Considered Options

- **Per-segment chunks** (Next's default `cssChunking`): smaller first loads for large apps, but they need a component→route usage graph and CSS loading before each soft-navigation swap. Deferred: it can be added behind `[css] chunking` without changing app code.
- **Collect CSS from the compiled server binary** (macros emit link sections, as Dioxus's manganis does): sees macro-generated invocations too, but the CSS step would have to wait for the server build, and reading link sections differs per target.
- **Use lightningcss's `[hash]`:** it hashes the absolute path with `DefaultHasher`, which can change between Rust releases and between machines, so the server's HTML and a deployed island could disagree.
- **Embed Tailwind:** its compiler is TypeScript. There's no Rust compiler to embed.

## Consequences

- `global_css!` is allowed only in the root `app/layout.rs` (anywhere else is a build error), because a global stylesheet applies to every page.
- `style!{}` and `css_module!` must appear literally in source. Ones produced by another macro are missed, and the macro reports that it couldn't find its own block in the scan.
- CSS changes reach the browser with no page reload in dev. Editing a `.module.css` still recompiles the crate, because its class map is compiled in.
- A CSS-only deploy changes the Build ID, so open tabs reload on their next navigation, but that is correct, because they link a stylesheet that no longer exists.
- Every page downloads all of the app's CSS. Apps whose CSS grows large have to wait for chunking.
