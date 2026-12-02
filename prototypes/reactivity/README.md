# PROTOTYPE: Reactivity API (throwaway, never merge)

This prototype answers **"Reactivity API: hooks + VDOM vs fine-grained signals"** (asvirts/next-rs#8).
It lives only on the `prototype/reactivity` branch.

It builds the same four islands (a counter, a todo list with derived state, an async form that calls a
server action, and a keyed list that gets reordered) in three reactivity models. Each model uses a real
framework as its stand-in:

| crate | model | stand-in |
|---|---|---|
| `yew-hooks-vdom` | A. React-style hooks + VDOM, with `Rc` state handles | Yew 0.23 |
| `leptos-signals` | B. Fine-grained signals, no VDOM; components run once | Leptos 0.8 |
| `dioxus-hybrid` | C. VDOM components + `Copy` arena signals (RSX syntax) | Dioxus 0.7 |

Each island's ergonomic costs are marked inline with `// FRICTION:`.

## Run it

```sh
cargo run --example ssr_yew      # SSR output of each island
cargo run --example ssr_leptos
cargo run --example ssr_dioxus
./measure.sh                     # hydrate-bundle sizes (needs wasm32 target, wasm-bindgen-cli 0.2.130, binaryen, brotli)
```

## Results (stable Rust 1.100, 2026-12-02)

### Authoring (the four islands)

| | A. hooks + VDOM | B. signals | C. hybrid |
|---|---|---|---|
| `// FRICTION:` marks | 10 | 6 | 4 |
| `.clone()` calls | 21 | 1 | 0 |
| non-blank, non-comment lines | 248 | 157 | 164 |
| state handle | `Rc` handle, cloned into each closure | `Copy` | `Copy` |
| stale closures | yes (`*count` is the value from that render) | no | no |
| derived state | recompute per render, or `use_memo(deps)` with a hand-written deps list | auto-tracked `Memo` / closure | auto-tracked `use_memo` |
| update a Vec | clone, mutate, set | `update(\|v\| ...)` in place | `write()` in place |
| two-way input | downcast the event target by hand | `bind:value` | `value` + `oninput: e.value()` |
| async server action | hand-rolled status enum, no cancel or race guard | built-in `Action`: pending, value, stale responses dropped | async handler, task cancelled on unmount; status hand-rolled |
| main footgun | clone dance, stale closures | `{count}` is reactive and `{count.get()}` isn't; `<For>` rows don't react to struct fields | hooks are call-order addressed (no `use_*` inside `if`) |

### SSR and hydration

- **A (Yew)** wraps every component in `<!--<[path::Comp]>-->` comment markers, and hydration claims nodes per component.
- **B (Leptos)** emits clean HTML plus `<!>` text-node separators, and empty dynamic text renders as a space.
  Hydration is a structural DOM-cursor walk where each component runs once and attaches effects to existing nodes.
  That's the markerless direction the "Prior art: SSR streaming, hydration, islands, server functions" research found, and it needs byte-exact SSR.
- **C (Dioxus)** emits clean HTML in plain render mode. Hydration rebuilds the VDOM on the client and claims nodes by template.
- All three render the islands to strings natively with no browser, so the SSR half of each model is plain Rust.

### Hydrate bundle size: `wasm-opt -Oz`, brotli -q 11, stable Rust

| model | Counter only (runtime floor) | all four islands | marginal cost of three more islands |
|---|---|---|---|
| A. Yew | 69.5 kB | 76.6 kB | **+7.1 kB** |
| B. Leptos | **39.9 kB** | 72.9 kB | +33.0 kB |
| B. Leptos, `--cfg erase_components` | 51.3 kB | 90.7 kB | +39.4 kB |
| C. Dioxus | 160.1 kB | 171.3 kB | +11.2 kB |

Each bundle also carries 5–10 kB of brotli JS glue.

What the sizes show:

- **Signals have the lowest floor but the steepest per-island growth.** Each reactive binding compiles into its own
  closure, and the view types are monomorphized, so island code becomes machine code. A VDOM turns island code into
  *data* (a tree) that one generic diff engine walks. Solid and React show the same tradeoff in JS. Type erasure doesn't
  help: it trades size for compile speed.
- **Dioxus's 160 kB floor belongs to the implementation, not the model.** dioxus-web ships its interpreter, an event layer
  and serde. A from-scratch hybrid needs a reactive graph *and* a diff engine, so it is the most code to build.
- With few islands per page and one app-wide bundle in v0.1 (the "Client WASM delivery" decision), the floor dominates.
  Per-island growth matters later, and `#[client(lazy)]` splitting is the planned lever for it.

### Runtime cost

This prototype didn't benchmark runtime cost in a browser. The model-level difference is that a VDOM update re-runs the
component, allocates a tree and diffs it, while a signal update touches only the bound node. A hybrid re-runs only the
components that read the signal. At island scale, all three fit easily inside a frame, so runtime speed isn't what
decides this.

### Incremental rebuild time

At this size every model rebuilds in under a second, so rebuild time doesn't separate them here. Leptos's typed views
are known to slow compiles on large apps, and `erase_components` exists for that reason.
