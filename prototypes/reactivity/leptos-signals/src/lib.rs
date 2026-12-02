//! PROTOTYPE, throwaway (asvirts/next-rs#8).
//!
//! Model B: **fine-grained signals** with no VDOM. Leptos 0.8 stands in for it.
//! A component function runs **once**. Signals are `Copy` handles into an arena
//! owned by the component's reactive Owner. A change re-runs only the closures
//! that read the signal, and those patch exactly one DOM node or attribute.
//!
//! The four islands here are the same four as in `yew-hooks-vdom` and `dioxus-hybrid`.
//! `// FRICTION:` marks each place where the model costs the author something.

use leptos::prelude::*;

/// Stand-in for a next.rs server action. In the real thing this is an HTTP POST.
pub async fn subscribe(email: String) -> Result<String, String> {
    if email.contains('@') {
        Ok(format!("Subscribed {email}"))
    } else {
        Err("That doesn't look like an email".into())
    }
}

// ---------------------------------------------------------------------------
// 1. Counter
// ---------------------------------------------------------------------------

#[component]
pub fn Counter(initial: i32) -> impl IntoView {
    let (count, set_count) = signal(initial);
    // Derived signal: just a closure. No deps list; it tracks whatever it reads.
    let doubled = move || count.get() * 2;

    // No clones: signals are Copy, so every `move` closure gets its own copy for free.
    view! {
        <div class="counter">
            <button on:click=move |_| set_count.update(|n| *n -= 1)>"-"</button>
            // FRICTION: `{count}` is reactive but `{count.get()}` is not. It renders once and
            // never updates. That's the #1 beginner bug in this model, and nothing flags it.
            <span>{count}</span>
            <button on:click=move |_| set_count.update(|n| *n += 1)>"+"</button>
            <p>"doubled: " {doubled}</p>
        </div>
    }
}

// ---------------------------------------------------------------------------
// 2. Todo list with derived state
// ---------------------------------------------------------------------------

#[derive(Clone, PartialEq)]
pub struct Todo {
    pub id: u32,
    pub text: String,
    pub done: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Filter {
    All,
    Active,
    Done,
}

impl Filter {
    fn matches(self, t: &Todo) -> bool {
        match self {
            Filter::All => true,
            Filter::Active => !t.done,
            Filter::Done => t.done,
        }
    }
}

#[component]
pub fn TodoList() -> impl IntoView {
    let todos = RwSignal::new(Vec::<Todo>::new());
    let next_id = StoredValue::new(0u32); // non-reactive slot that's still Copy
    let filter = RwSignal::new(Filter::All);
    let draft = RwSignal::new(String::new());

    // Memo: cached, and it notifies dependents only when the result changes.
    let remaining = Memo::new(move |_| todos.with(|t| t.iter().filter(|t| !t.done).count()));
    let visible = Memo::new(move |_| {
        let f = filter.get();
        todos.with(|t| t.iter().filter(|t| f.matches(t)).cloned().collect::<Vec<_>>())
    });

    // Mutate in place, with no clone-the-Vec dance.
    let toggle = move |id: u32| {
        todos.update(|t| {
            if let Some(t) = t.iter_mut().find(|t| t.id == id) {
                t.done = !t.done;
            }
        })
    };
    let add = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let text = draft.get();
        if text.is_empty() {
            return;
        }
        let id = next_id.get_value();
        next_id.set_value(id + 1);
        todos.update(|t| t.push(Todo { id, text, done: false }));
        draft.set(String::new());
    };

    view! {
        <div class="todos">
            <form on:submit=add>
                // Two-way binding is built in.
                <input bind:value=draft />
                <button type="submit">"Add"</button>
            </form>
            <p>{remaining} " left"</p>
            <ul>
                // FRICTION: <For> renders a row once per *key*. If the key is just `id`,
                // toggling `done` changes nothing on screen, because the row isn't reactive
                // to fields of a plain struct. Here the changed field goes into the key
                // (which re-creates the row). The "right" fix is nested signals or
                // `reactive_stores::Store`, which is more concepts to learn.
                <For each=move || visible.get() key=|t| (t.id, t.done) let:todo>
                    <li>
                        <label>
                            <input type="checkbox" prop:checked=todo.done on:change=move |_| toggle(todo.id) />
                            {todo.text}
                        </label>
                    </li>
                </For>
            </ul>
            <button on:click=move |_| filter.set(Filter::All)>"All"</button>
            <button on:click=move |_| filter.set(Filter::Active)>"Active"</button>
            <button on:click=move |_| filter.set(Filter::Done)>"Done"</button>
        </div>
    }
}

// ---------------------------------------------------------------------------
// 3. Form that calls a server action asynchronously
// ---------------------------------------------------------------------------

#[component]
pub fn SubscribeForm() -> impl IntoView {
    let email = RwSignal::new(String::new());

    // A built-in Action primitive gives pending, value and version tracking.
    // It also ignores stale responses when you dispatch twice.
    // FRICTION: the closure gets `&Input`, so it must clone into an owned future.
    // FRICTION: `Action::new` requires a `Send` future. JS-backed futures (fetch on
    // the client, Workers on the server) need `Action::new_local`. That's the same
    // Send split that "Rust on Cloudflare Workers" flagged.
    let action = Action::new(|email: &String| {
        let email = email.clone();
        async move { subscribe(email).await }
    });
    let pending = action.pending();
    let result = action.value();

    view! {
        <form on:submit=move |ev| {
            ev.prevent_default();
            action.dispatch(email.get());
        }>
            <input type="email" bind:value=email />
            <button disabled=pending>
                {move || if pending.get() { "Subscribing…" } else { "Subscribe" }}
            </button>
            // FRICTION: branches with different view types need `.into_any()` (or Either).
            {move || match result.get() {
                None => ().into_any(),
                Some(Ok(m)) => view! { <p class="ok">{m}</p> }.into_any(),
                Some(Err(e)) => view! { <p class="err">{e}</p> }.into_any(),
            }}
        </form>
    }
}

// ---------------------------------------------------------------------------
// 4. Keyed list that gets reordered. Row-local state must follow the key.
// ---------------------------------------------------------------------------

#[derive(Clone, PartialEq)]
struct Item {
    id: u32,
    label: &'static str,
}

#[component]
pub fn ReorderList() -> impl IntoView {
    let items = RwSignal::new(
        ["alpha", "bravo", "charlie", "delta"]
            .into_iter()
            .enumerate()
            .map(|(i, label)| Item { id: i as u32, label })
            .collect::<Vec<_>>(),
    );

    view! {
        <div>
            <button on:click=move |_| items.update(|v| v.reverse())>"Reverse"</button>
            <button on:click=move |_| items.update(|v| v.rotate_left(1))>"Rotate"</button>
            <ul>
                // <For> diffs by key and moves the existing DOM nodes. Rows keep their signals.
                <For each=move || items.get() key=|it| it.id let:it>
                    <Row label=it.label />
                </For>
            </ul>
        </div>
    }
}

#[component]
fn Row(label: &'static str) -> impl IntoView {
    let checked = RwSignal::new(false);
    view! {
        <li>
            <input type="checkbox" bind:checked=checked />
            {label}
            {move || if checked.get() { " ✓" } else { "" }}
        </li>
    }
}

// ---------------------------------------------------------------------------
// Root that composes the islands, plus the WASM hydrate entry (used for size measurement).
// ---------------------------------------------------------------------------

#[component]
pub fn App() -> impl IntoView {
    #[cfg(feature = "minimal")]
    return view! { <main><Counter initial=3 /></main> };
    #[cfg(not(feature = "minimal"))]
    view! { <main><Counter initial=3 /><TodoList /><SubscribeForm /><ReorderList /></main> }
}

#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    leptos::mount::hydrate_body(App);
}
