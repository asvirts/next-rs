# The islands build is the app crate under `--cfg next_islands`; route files are server-only

`cargo next` compiles the one app library crate twice. The **server build** is the plain crate. The **islands build** targets `wasm32-unknown-unknown` with `--cfg next_islands`, which `cargo next` appends through `--config target.wasm32-unknown-unknown.rustflags` so that the user's own config rustflags survive. Plain `cargo check`, `cargo test` and rust-analyzer set no cfg, so they all see the server build with no setup.

- **Server-only dependencies** go in one table, `[target.'cfg(not(next_islands))'.dependencies]`. Cargo evaluates `--cfg` flags from rustflags in target tables, which is what tokio relies on for `cfg(tokio_unstable)`.
- **Route files are server-only.** The `#[path]` modules that build.rs generates for `page.rs`, `layout.rs`, `loading.rs`, `error.rs`, `not_found.rs`, `route.rs` and `instrumentation.rs` carry `#[cfg(not(next_islands))]`. Every other file, under `app/` or elsewhere, compiles in both builds. `Route` and `Params` exist in both, because `Link` needs them in islands.
- **Server-only items in shared files** go inside `next::server_only! { .. }`, which expands to the cfg, so app code never spells the cfg itself. `#[server]` fn bodies are already compiled out of the islands build (ADR-0007), so a `use` inside a body needs no gate.
- **The `next` crate keys off the same cfg.** It has no `server` or `client` features. This replaces the facade features listed in [Crate and workspace layout](https://github.com/asvirts/next-rs/issues/10).
- **Islands are found by export, not by a registry.** In the islands build, `#[client]` emits a `#[wasm_bindgen]` export whose name is a hash of the island's module path and fn name. The `<next-island>` element's `data-c` carries the same ID, and the JS loader calls that export. Islands can therefore live in any file of the crate. Server actions stay limited to `app/` (ADR-0007), because the server's dispatch table needs build.rs to collect them.
- The app's build.rs, which `next_build::routes()` already runs (ADR-0004), emits `cargo::rustc-check-cfg=cfg(next_islands)`, so the `unexpected_cfgs` lint stays quiet. A dependency's build script can't declare a cfg for the app.

We chose a cfg over cargo features because each server-only dependency is then declared in one place, and plain cargo tooling sees the server view by default. With features, every such dependency has to be marked `optional` and also listed in a `server` feature. Forgetting either one gives cryptic `mio` errors in the wasm build, which is the main documented pain point in both Leptos and Dioxus. Making route files server-only means the files where server code lives most of the time need no gates at all. Evidence: [CLI and two-target builds](https://github.com/asvirts/next-rs/issues/24). Its fact-finding experiments ran on cargo 1.100 and wasm-bindgen 0.2.130.

## Considered Options

- **Cargo features (`server`/`islands`), as Leptos and Dioxus do:** idiomatic and fully documented, but each server dependency needs two edits, and the gate in app code (`cfg(feature = "server")`) depends on the app naming its feature correctly.
- **A positive `--cfg next_server`:** reads more naturally, but plain `cargo check`, `cargo test` and rust-analyzer would then see no server code and no server dependencies unless configured.
- **Compiling every file into both builds:** islands could sit in route files, but every page that imports a server crate would need gates.
- **A build.rs registry of islands:** symmetric with server actions, but islands would have to live under `app/`, which rules out a shared `components/` folder.

## Consequences

- An island, or a server action that an island calls, can't live in a route file. A form in a server component can still post to an action defined in a route file.
- Cargo docs don't spell out that cfgs from rustflags reach target tables. We rely on behaviour that tokio also relies on, and a cargo change would force a move to features.
- If a user sets `RUSTFLAGS` in the environment, cargo ignores config rustflags, including ours. `cargo next` must then append `--cfg next_islands` to `RUSTFLAGS` itself.
- rust-analyzer shows code under `cfg(next_islands)` as inactive unless `rust-analyzer.cargo.cfgs` includes it. Island-only code is rare, because islands also render on the server.
- The islands entrypoint crate must reference the app crate (`use app as _;`). Otherwise rustc drops the rlib, and with it every island export.
- Every `#[client]` in the crate ships in the bundle, used or not, as the single v0.1 bundle does anyway ([Client WASM delivery](https://github.com/asvirts/next-rs/issues/7)). The per-island exports are also the later split points for `#[client(lazy)]`.
