# `for` rows follow their items; no stores in v0.1

In an island, a `for` loop in `rsx!` keeps one list row per item, matched by `key:` or by position when there is no key. On each write to the list it compares every item with its previous value and updates only the rows whose item changed. Inside a row, the loop's bindings (`todo`, and `i` from `.enumerate()`) always mean the row's current item and index. That holds in markup and in event handlers, where they're read untracked when the event fires. The author keeps a plain `Vec<Todo>` behind one signal and writes with ordinary Rust:

```rust
for (i, todo) in todos().iter().enumerate() {
    li { key: todo.id,
        class: if todo.done { "done" },
        "{todo.title}"
        input { r#type: "checkbox", checked: todo.done,
            onclick: move |_| todos.write()[i].done ^= true }
    }
}
```

Toggling `done` patches that row's class and checkbox. The row keeps its DOM nodes, focus and local signals.

We chose this because it keeps ADR-0002's single rule, that anything in the markup updates when its data changes, without introducing a second reactive primitive. Fine-grained signals (ADR-0001) gave us a gap: a `Vec<Todo>` behind one signal renders each keyed row once, so a changed field didn't show. In the [reactivity prototype](https://github.com/asvirts/next-rs/tree/prototype/reactivity/prototypes/reactivity), the Leptos-style workaround put the field in the key, which rebuilds the row. Live rows close that gap in the `for` lowering, where the RSX macro already owns the loop. Evidence and discussion: [Reactive collections: how list items react to field changes](https://github.com/asvirts/next-rs/issues/17).

## Considered Options

- **Keyed re-creation** (put the changed field in the key): cheapest to build, but a toggle destroys and rebuilds the row, losing focus, row-local state and CSS transitions.
- **Nested signals by hand** (`Vec<Signal<Todo>>`): fine-grained with no framework work, but every list needs wrapping and unwrapping, island props stop being plain serializable values, and Next devs won't expect the ceremony.
- **`#[derive(Store)]`** (Leptos `reactive_stores`, Solid `createStore`): per-field and O(1) on write, but it's a second primitive and a large derive macro for the from-scratch core, and authors must learn path syntax. **Deferred, not rejected**: a Store's field handles can plug into the same `for` lowering later without breaking live-row code. It's the tool for 10k-row grids and tree editors.

## Consequences

- In the islands build, list items must be `Clone + PartialEq`. A missing derive is a compile error with a hint, not a silent fallback that re-checks every row. The server build renders once and needs neither bound, following ADR-0002's per-target precedent (`Fn` on wasm, `FnOnce` on native).
- Each write costs an O(n) comparison. Granularity is per row: a changed row re-runs its expressions, and only DOM nodes whose values changed are patched.
- Unkeyed lists update fields correctly by position. Only inserts, removes and reorders misplace row-local state. Dev builds warn once per list when an unkeyed island list grows or shrinks anywhere except at the end. This replaces "warn when an unkeyed list re-renders" from [How RSX reads in practice](https://github.com/asvirts/next-rs/issues/9). Same-length reorders can't be detected without keys and aren't warned about.
- Nested `for` loops (a row's `tags`) are live rows too.
- The loop binding is a value, not a handle. There is no `todo.update(..)`, and writes always go through the list signal.
