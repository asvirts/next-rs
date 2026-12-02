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

## Verdict

_Recorded when the ticket resolves. See the resolution comment on #9._
