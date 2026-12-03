# App config is a declarative `next.toml`, fixed at build time

An app's config lives in `next.toml` beside its `Cargo.toml`. It is plain TOML, not code. One shared parser (a `next-config` crate) reads it in two places: `cargo next`, which needs the adapter, the dev port and the URL rules before or outside compiling the app, and the app's `build.rs`, which validates it against the scanned `app/` tree and compiles the values into the server build. Nothing reads the file at runtime, so a Workers isolate never needs a file read. Unknown keys are build errors (`deny_unknown_fields`, with a did-you-mean). Path patterns in `redirects`, `rewrites` and `headers` use `MATCHER`'s syntax (ADR-0016), and an internal destination that matches no route is a build error. `#[cache(life = blog)]` expands to a reference to a generated item, so a misspelled profile fails to compile.

```toml
adapter = "vercel"          # vercel | cloudflare | hyper | static; `--adapter` overrides; default hyper
base_path = "/docs"
trailing_slash = false
agent_feedback = true       # ADR-0011

[stale_times]               # seconds, client router
dynamic = 0
static = 300

[cache_life.blog]           # custom profile beside Next's built-in names
revalidate = 3600
expire = 86400

[[redirects]]
source = "/old/:slug"
destination = "/blog/:slug" # internal path or absolute URL
permanent = true

[[rewrites]]
source = "/docs/:path*"
destination = "/guide/:path*" # internal only

[[headers]]
source = "/:path*"
headers = { "x-frame-options" = "DENY" }

[dev]
host = "localhost"
port = 3000

[adapter.vercel]
regions = ["iad1"]
max_duration = 60

[adapter.hyper]
compress = true
```

We chose a declarative file because the build tool needs the config before it can compile anything. The adapter picks the server's target triple, and Vercel's `config.json` routes come from the URL rules. A Rust `config.rs` would have to be compiled and run first, and a code config invites values that differ per machine or per request, which can't be turned into edge routes. TOML is the Rust ecosystem's convention (Cargo, rustfmt, Trunk, Dioxus), and a separate file keeps long redirect lists out of `Cargo.toml`. Anything that has to be computed or loaded at request time belongs in middleware. Evidence: [App config: form, adapter choice and options](https://github.com/asvirts/next-rs/issues/33).

## Considered Options

- **A Rust `config.rs`** (like Next's `next.config.ts`): typed and programmable, but `cargo next` would have to build and run it before choosing a target, and computed rules can't become platform routes.
- **`[package.metadata.next]` in `Cargo.toml`:** no new file, but arrays of tables sit awkwardly in a manifest cargo owns, and a Next dev looks for a config file of its own.
- **Read at runtime:** config could change without a rebuild, but it needs a file read through the Files capability on every adapter, and it can't be validated against the route tree.

## Consequences

- Changing `next.toml` means rebuilding. `build.rs` sets `rerun-if-changed`, and `cargo next dev` watches it.
- There is no per-environment config in v0.1. Values that differ between preview and production come from environment variables through the Env capability.
- Islands get no build-time inlined environment variables (Next's `NEXT_PUBLIC_*`). Pass such values as island props from a server component, so one islands bundle and one Build ID serve every environment.
- Config rules can't depend on headers or cookies (Next's `has`/`missing`). Middleware does that.
