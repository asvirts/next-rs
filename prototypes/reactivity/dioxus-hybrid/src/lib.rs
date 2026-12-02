//! PROTOTYPE, throwaway (asvirts/next-rs#8).
//!
//! Model C, the **hybrid**: VDOM components plus `Copy` signals. Dioxus 0.7 stands in
//! for it, and it already uses RSX, which next.rs chose. A signal write marks only the
//! components that *read* it as dirty. Those re-run and are diffed, as in React,
//! but state handles are `Copy` arena signals, as in Leptos.
//! You don't get the clone dance, the deps arrays, or the "read outside a closure" trap.
//!
//! The four islands here are the same four as in `yew-hooks-vdom` and `leptos-signals`.
//! `// FRICTION:` marks each place where the model costs the author something.

use dioxus::prelude::*;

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
pub fn Counter(initial: i32) -> Element {
    // FRICTION: hooks are still call-order-addressed: no `use_*` inside `if`/loops.
    let mut count = use_signal(|| initial);
    let doubled = use_memo(move || count() * 2);

    rsx! {
        div { class: "counter",
            button { onclick: move |_| count -= 1, "-" }
            // Reading anywhere (even outside a closure) is fine: the component re-runs.
            span { "{count}" }
            button { onclick: move |_| count += 1, "+" }
            p { "doubled: {doubled}" }
        }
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
pub fn TodoList() -> Element {
    let mut todos = use_signal(Vec::<Todo>::new);
    let mut next_id = use_signal(|| 0u32);
    let mut filter = use_signal(|| Filter::All);
    let mut draft = use_signal(String::new);

    // Auto-tracked memos: no deps list.
    let remaining = use_memo(move || todos.read().iter().filter(|t| !t.done).count());
    let visible = use_memo(move || {
        let f = filter();
        todos.read().iter().filter(|t| f.matches(t)).cloned().collect::<Vec<_>>()
    });

    rsx! {
        div { class: "todos",
            form {
                onsubmit: move |e| {
                    e.prevent_default();
                    let text = draft();
                    if text.is_empty() {
                        return;
                    }
                    let id = next_id();
                    next_id += 1;
                    todos.write().push(Todo { id, text, done: false });
                    draft.set(String::new());
                },
                // FRICTION: no two-way binding sugar. It's a value plus an oninput,
                // but at least `e.value()` beats downcasting the target.
                input { value: "{draft}", oninput: move |e| draft.set(e.value()) }
                button { r#type: "submit", "Add" }
            }
            p { "{remaining} left" }
            ul {
                for todo in visible() {
                    li { key: "{todo.id}",
                        label {
                            input {
                                r#type: "checkbox",
                                checked: todo.done,
                                // Edition-2021+ disjoint capture: the move closure copies
                                // only `todo.id`, so `todo.text` is still usable below.
                                onchange: move |_| {
                                    if let Some(t) = todos.write().iter_mut().find(|t| t.id == todo.id) {
                                        t.done = !t.done;
                                    }
                                },
                            }
                            "{todo.text}"
                        }
                    }
                }
            }
            button { onclick: move |_| filter.set(Filter::All), "All" }
            button { onclick: move |_| filter.set(Filter::Active), "Active" }
            button { onclick: move |_| filter.set(Filter::Done), "Done" }
        }
    }
}

// ---------------------------------------------------------------------------
// 3. Form that calls a server action asynchronously
// ---------------------------------------------------------------------------

#[derive(Clone, PartialEq)]
enum Status {
    Idle,
    Pending,
    Done(String),
    Failed(String),
}

#[component]
pub fn SubscribeForm() -> Element {
    let mut email = use_signal(String::new);
    let mut status = use_signal(|| Status::Idle);

    // Event handlers may be async. The task is owned by the component's scope and
    // gets cancelled on unmount. Signals are Copy, so the future needs no clones.
    // FRICTION: there's no built-in action primitive here. Pending/result is hand-rolled,
    // as in model A, and nothing guards a double submit.
    let pending = status() == Status::Pending;
    rsx! {
        form {
            onsubmit: move |e| async move {
                e.prevent_default();
                status.set(Status::Pending);
                status.set(match subscribe(email()).await {
                    Ok(msg) => Status::Done(msg),
                    Err(err) => Status::Failed(err),
                });
            },
            input { r#type: "email", value: "{email}", oninput: move |e| email.set(e.value()) }
            button { disabled: pending, if pending { "Subscribing…" } else { "Subscribe" } }
            match status() {
                Status::Done(m) => rsx! { p { class: "ok", "{m}" } },
                Status::Failed(e) => rsx! { p { class: "err", "{e}" } },
                _ => rsx! {},
            }
        }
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
pub fn ReorderList() -> Element {
    let mut items = use_signal(|| {
        ["alpha", "bravo", "charlie", "delta"]
            .into_iter()
            .enumerate()
            .map(|(i, label)| Item { id: i as u32, label })
            .collect::<Vec<_>>()
    });

    rsx! {
        div {
            // Mutate in place through the write guard. No clone-and-set.
            button { onclick: move |_| items.write().reverse(), "Reverse" }
            button { onclick: move |_| items.write().rotate_left(1), "Rotate" }
            ul {
                for it in items.read().iter() {
                    Row { key: "{it.id}", label: it.label }
                }
            }
        }
    }
}

#[component]
fn Row(label: &'static str) -> Element {
    let mut checked = use_signal(|| false);
    rsx! {
        li {
            input { r#type: "checkbox", checked: checked(), onchange: move |e| checked.set(e.checked()) }
            "{label}"
            if checked() { " ✓" }
        }
    }
}

// ---------------------------------------------------------------------------
// Root that composes the islands, plus the WASM hydrate entry (used for size measurement).
// ---------------------------------------------------------------------------

#[component]
pub fn App() -> Element {
    if cfg!(feature = "minimal") {
        return rsx! { main { Counter { initial: 3 } } };
    }
    rsx! { main { Counter { initial: 3 } TodoList {} SubscribeForm {} ReorderList {} } }
}

#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    dioxus_web::launch::launch_cfg(App, dioxus_web::Config::new().hydrate(true));
}
