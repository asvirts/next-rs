# In `rsx!`, every expression is reactive

The `rsx!` macro wraps every non-literal `{expr}`, every attribute value and every format-string text node in a reactive closure. So anything in the markup that reads a signal updates when the signal changes, whether it's written `{count}`, `{count()}`, `{count.get() * 2}` or `"{count} left"`. Event handlers (`on*:`) are already closures and are left alone, and `untrack` reads a signal once on purpose. Props follow the same rule: each prop expression is wrapped, and the child's declared type decides what happens to it. A `Signal<T>` prop stays live; a plain `T` prop is read once.

Fine-grained signals (ADR-0001) only update the DOM where they are read inside a reactive closure. In Leptos, which leaves those closures to the author, `{count}` updates but `{count.get()}` silently renders once. It is the model's most common beginner bug, and nothing flags it. Wrapping everything, as Solid's compiler does, leaves one rule to learn and gives format strings, inline `if`/`for`/`match` and conditional `class:` attributes reactivity for free. Evidence: [the RSX prototype](https://github.com/asvirts/next-rs/tree/prototype/rsx/prototypes/rsx) and [How RSX reads in practice](https://github.com/asvirts/next-rs/issues/9).

## Considered Options

- **Explicit reads** (Leptos-style, `move ||` written by hand): rejected for the silent stale-render footgun and the closure noise.
- **Reactive only inside `#[client]` bodies**: rejected because the same macro would mean two things, and Shared components rendered by an island would bring the footgun back.

## Consequences

- The closures are invisible, so an expression that *moves* an owned value yields an `FnOnce` closure. The bound depends on the target: the native (server) build renders once and only needs `FnOnce`, so server components move data freely. The wasm (island) build needs `Fn` and fails with a hint to borrow (`"{name}"`), clone or `untrack`.
- `.await` and `?` can't appear inside `rsx!`. They go above it, and the body ends in `Ok(rsx! {..})`.
- Prop conversion by declared type relies on marker-generic conversion impls in the props builder. If closure-kind inference makes them ambiguous, props alone fall back to "the caller passes a signal".
