# Islands use fine-grained signals, not hooks and a virtual DOM

Islands (`#[client]` components) get their reactivity from fine-grained signals. A component function runs once. Its state lives in `Copy` signal handles held in an arena owned by the component's scope. A signal write re-runs only the closures that read the signal, and those patch the exact DOM node or attribute they're bound to. There is no virtual DOM and no diff engine. Async calls to server actions go through a built-in Action primitive, which tracks pending state and the latest result and drops stale responses.

We chose this over React-style hooks plus a VDOM, even though Next devs know hooks best. In Rust, hooks turn every state handle into an `Rc` that each callback must clone, and they bring back React's stale closures and hand-written dependency lists. In the prototype the hooks version had 21 `.clone()` calls across four islands, against 1 for signals. Signals also give the smallest client runtime: a 39.9 kB brotli floor against 69.5 kB for Yew's VDOM. They are the least core to build from scratch, and they match the markerless, cursor-walk hydration that the prior-art research found frameworks converging on. Evidence: [the reactivity prototype](https://github.com/asvirts/next-rs/tree/prototype/reactivity/prototypes/reactivity) and [Reactivity API: hooks + VDOM vs fine-grained signals](https://github.com/asvirts/next-rs/issues/8).

## Considered Options

- **Hooks + VDOM** (Yew-style, `Rc` handles): rejected for the clone dance, stale closures and hand-rolled async state described above. It does have the smallest per-island code growth (+7 kB for three more islands, against +33 kB for signals).
- **Hybrid: VDOM components + `Copy` signals** (Dioxus-style): the components re-run and get diffed, but the state handles are signals. It had the best authoring feel in the prototype (4 friction points, 0 clones) and is the most React-like. It was rejected because a from-scratch core would need both a reactive graph *and* a VDOM diff engine.

## Consequences

- Signals carry a footgun: only reads inside a reactive closure update. In Leptos, `{count}` updates but `{count.get()}` renders once. Whether the RSX macro can hide this is for "How RSX reads in practice" to settle.
- Island code compiles to machine code instead of VDOM data, so the bundle grows faster per island. With few islands and one app bundle in v0.1 that's acceptable; `#[client(lazy)]` splitting is the later lever.
- SSR output must be byte-exact with what hydration walks, including text-node separators.
- Islands run single-threaded in the browser, so the client-side Action needn't demand `Send` futures, unlike Leptos's `Action::new`. That matches the `!Send` JS-backed futures already accepted for Workers.
- Server components don't use signals: they run once on the server and render to HTML.
