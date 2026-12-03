# The build ID is the islands bundle's hash, and every build includes a host-native server

> Amended by ADR-0018: the Build ID also hashes the app stylesheet.

`cargo next build` runs in a fixed order:

1. **Islands build:** cargo for wasm32 with `--cfg next_islands` (ADR-0009), then wasm-bindgen and wasm-opt, then the content hash. The result is a manifest holding the bundle's hashed URL and the build ID.
2. **Host-native hyper server**, in release, with the manifest compiled into its generated entrypoint crate.
3. **Prerendering**, run with that native binary and a build-time Platform. How prerendering works belongs to the caching design; this ADR fixes only where it runs.
4. **The adapter's own server build**, if its target differs from the host: wasm32 for Workers, or x86_64 Linux for Vercel when building on another OS. This build also embeds the manifest.
5. **Adapter output**: `.vercel/output/`, `target/next/cloudflare/`, `target/next/hyper/` or `out/`.

The **build ID** is the content hash of the islands bundle. `Route`, `Params` and every shared component compile into that bundle, so the build ID changes whenever anything the client can see or call changes. A deploy that touches only server code (a page body, a query) keeps the ID, and open tabs aren't hard-reloaded.

`cargo next dev` doesn't follow this order. There the two builds run in parallel, in debug, without wasm-opt. The bundle is served at a fixed unhashed URL with no-cache, so neither build waits on the other.

We chose to compile the manifest in, rather than read it at runtime, because the server can then never boot with a missing or stale manifest. Nor does it need an async file read on a Workers isolate's first request. We chose to always include a host-native build because Workers servers are wasm32, and Vercel servers built off Linux can't run on the build machine. A native build gives one prerender path for every adapter, and `cargo next start` always has something to run. Evidence: [CLI and two-target builds](https://github.com/asvirts/next-rs/issues/24) and [Crate and workspace layout](https://github.com/asvirts/next-rs/issues/10).

## Considered Options

- **Both builds in parallel, with the manifest read at runtime:** faster production builds, but the server would depend on a file read through the Files capability at startup, and could boot against the wrong bundle.
- **A random or git-SHA build ID:** simple, but every deploy would hard-reload every open tab on its next navigation, even when nothing on the client changed.
- **Prerendering inside each target runtime** (wrangler dev, a Linux container): the most faithful, but it needs those tools at build time and means three prerender paths.
- **A host-native build only when the app has static routes:** saves a build for fully dynamic apps, but that can't be known before building, and `start` would need its own build anyway.

## Consequences

- Production builds are serial up to the manifest, and builds for Workers, or for Vercel off Linux, compile the server twice. On Linux x86_64 CI, the Vercel and hyper builds share compiled dependencies.
- The build ID ignores server-only changes. Version skew in server-only code (for example a server action's signature) is handled by the action-call fallback in ADR-0007, not by the build ID.
- Building for Vercel on macOS or Windows needs cargo-zigbuild. Without it, `cargo next` says to build in CI or on Vercel.
- The generated entrypoint crates live outside the app's workspace and get a copy of its `Cargo.lock`, so their dependency versions match the app's. `cargo next` reads artifact paths from cargo's JSON messages, because builds that share a target dir overwrite the fixed output paths.
