//! PROTOTYPE, throwaway: "How RSX reads in practice" (asvirts/next-rs#9).
//!
//! The open question ADR-0001 handed to this ticket: islands use fine-grained signals,
//! and a signal only updates the DOM where it is read *inside a reactive closure*.
//! What does `rsx!` do about that?
//!
//! The same counter, three ways.

// ───────────────────────────────────────────────────────────────────────────────
// R1. Explicit reads (Leptos today).
//     A bare signal is reactive. Anything else needs a closure you write yourself.
// ───────────────────────────────────────────────────────────────────────────────
#[client]
fn CounterR1(initial: i32) -> impl View {
    let count = signal(initial);
    rsx! {
        button { onclick: move |_| count += 1, "+" }
        span { {count} }                          // ✅ reactive: Signal: IntoView
        span { {count.get()} }                    // ❌ renders once, silently stale
        span { {move || count.get() * 2} }        // ✅ reactive, but you had to know
        span { class: move || if count.get() > 9 { "big" } else { "" } }
        // A format string can't be reactive here, because the macro doesn't wrap it:
        span { "{count}" }                        // ❌ renders once
    }
}
// + What you write is what runs. No hidden closures.
// − It's the #1 beginner bug in this model, and nothing flags it.
// − `move ||` noise in every dynamic spot. Format strings are a trap.

// ───────────────────────────────────────────────────────────────────────────────
// R2. Every expression is reactive (Solid's compiler; RECOMMENDED).
//     The macro wraps every non-literal `{expr}`, every attribute expression and every
//     format-string text node in `move || …`. A wrapper that never reads a signal
//     runs once and is dropped (the server always runs it once).
//     Event handlers (`on*:`) are closures already, so they're left alone.
// ───────────────────────────────────────────────────────────────────────────────
#[client]
fn CounterR2(initial: i32) -> impl View {
    let count = signal(initial);
    rsx! {
        button { onclick: move |_| count += 1, "+" }
        span { {count} }                          // ✅
        span { {count()} }                        // ✅ count() works on stable via Deref-to-Fn
        span { {count.get()} }                    // ✅ same thing
        span { "{count} × 2 = {count() * 2}" }    // ✅ format strings too
        span { class: if count() > 9 { "big" } }  // ✅
        span { {untrack(|| count())} }            // escape hatch: read once, on purpose
    }
}
// + One rule: "anything in rsx! that reads a signal updates". No footgun.
// + Server components read the same, since a closure that runs once costs nothing.
// − The macro inserts closures you can't see, and an expression that *moves* an owned
//   value makes a closure that can only run once (`FnOnce`):
//
//       let name: String = …;
//       rsx! { span { {name} } }            // `move || name` is FnOnce
//
//   Resolution sketched in this prototype: the bound depends on the target. The native
//   (server) build only needs `FnOnce`, because it renders once. So server components,
//   which never compile to wasm, can move data freely. The wasm (island) build needs
//   `Fn`, and the macro attaches a hint: "this value moves into a reactive closure;
//   borrow it (`"{name}"`), clone it, or read it with `untrack`". In practice format
//   strings borrow, so `"{name}"` is always fine and the error only shows up with
//   `{name}` blocks of owned non-Copy values inside islands.

// ───────────────────────────────────────────────────────────────────────────────
// R3. Reactive only inside `#[client]` bodies.
//     `#[client]` rewrites the `rsx!` calls in its own body into R2 mode. Elsewhere `rsx!`
//     is plain R1. That covers server components and plain components like Card, even
//     when an island renders them.
// ───────────────────────────────────────────────────────────────────────────────
#[component]
fn Shown(value: Signal<i32>) -> impl View {
    // Not #[client], so this is plain mode even when an island renders it:
    rsx! { span { {value.get()} } }               // ❌ stale again inside a shared component
}
// + Server code never meets a hidden closure.
// − The same `rsx!` means two things depending on the attribute three screens up.
//   Shared components (Card, Shown) bring the footgun right back.
