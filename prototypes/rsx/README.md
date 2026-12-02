# PROTOTYPE: How RSX reads in practice (throwaway, never merge)

This prototype answers **"How RSX reads in practice"** (asvirts/next-rs#9). It lives only on the
`prototype/rsx` branch.

It is a small but realistic next.rs app (a blog plus a dashboard), written in the proposed `rsx!`
syntax so the syntax choices have something concrete to react to. **Nothing here compiles:** there is
no `next` crate yet. Every file sticks to one dialect, the recommended one. `variants/` shows the
alternatives for the open choices.

Fixed inputs: Dioxus-style RSX (founding decision), fine-grained signals with `Copy` handles and a
built-in Action (ADR-0001), and Next `app/` file conventions.

| file | shows |
|---|---|
| `app/layout.rs` | root layout, `global_css!`, Tailwind, `children`, `Link` |
| `app/page.rs` | async server component, `?`, inline `if` / `if let` / `for` |
| `app/blog/[slug]/page.rs` | typed params, `?` and `NotFound`, `css_module!`, an island with props |
| `app/blog/[slug]/{error,loading}.rs` | boundaries |
| `app/blog/[slug]/actions.rs` | placeholder server action (shape owned by "Server actions") |
| `app/dashboard/layout.rs` | async nested layout, `Redirect` |
| `app/dashboard/page.rs` | `Suspense`, async `#[component]`, dynamic `style:` |
| `components/card.rs` | plain component: props, `#[prop(into)]`, optional prop, children |
| `components/like_button.rs` | island: signals, Action, conditional classes, events |
| `components/todo_list.rs` | island: form, `bind_value`, keyed `for`, `match`, `memo`, `style!{}` |
| `variants/reactive_reads.rs` | R1 explicit / **R2 everything reactive** / R3 reactive only in islands |

## Verdict (2026-12-02)

The example files above use the dialect that was chosen. The full resolution is the comment on #9, and
the main decision is recorded as ADR-0002 on `main`.

1. **R2: everything in `rsx!` is reactive.** Non-literal `{expr}`, attribute values and format-string text
   are wrapped in closures. The native build needs `FnOnce`, the wasm build `Fn`.
2. Inline `if` / `if let` / `match` / `for`. `key:` is optional and positional when missing; dev builds warn.
3. `.await` and `?` go above `rsx!`, followed by `Ok(rsx!{..})`. Any component may return `Result`.
4. `#[component]` with props as fn args. Route files are plain fns. Islands use `#[client]`.
5. **Shared component**, inferred: sync components render anywhere, and async ones are server-only.
6. `on*` events plus `bind_value` / `bind_checked`.
7. `style!{}` is an inline CSS Module. Repeated `class:` attributes merge.
8. `Link` `href` takes only `Route`.
9. Reactive props: a `Signal<T>` prop stays live, a plain `T` prop is read once.
