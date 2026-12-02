//! PROTOTYPE, throwaway (asvirts/next-rs#8).
//!
//! Model A: React-style **hooks + virtual DOM**. Yew 0.23 stands in for it.
//! A state change re-runs the whole component function, which builds a new VDOM
//! tree that gets diffed against the old one. State lives in hook slots, which are
//! addressed by call order.
//!
//! The four islands here are the same four as in `leptos-signals` and `dioxus-hybrid`.
//! `// FRICTION:` marks each place where the model costs the author something.

use std::rc::Rc;
use web_sys::HtmlInputElement;
use yew::prelude::*;

/// Stand-in for a next.rs server action. In the real thing this is an HTTP POST.
pub async fn subscribe(email: String) -> Result<String, String> {
    if email.contains('@') {
        Ok(format!("Subscribed {email}"))
    } else {
        Err("That doesn't look like an email".into())
    }
}

// ---------------------------------------------------------------------------
// 1. Counter (props come from the server, so they must be serializable)
// ---------------------------------------------------------------------------

#[derive(Properties, PartialEq)]
pub struct CounterProps {
    pub initial: i32,
}

#[function_component]
pub fn Counter(props: &CounterProps) -> Html {
    let count = use_state(|| props.initial);

    // FRICTION: every callback needs its own clone of the state handle,
    // so you get the `{ let x = x.clone(); move || ... }` block over and over.
    // FRICTION: `*count` is the value from *this render* (a stale closure, as in React).
    // Two clicks in one frame both read the same `*count`. A functional update
    // would need `use_reducer`, because `use_state` has no `set(|old| ...)`.
    let inc = {
        let count = count.clone();
        Callback::from(move |_| count.set(*count + 1))
    };
    let dec = {
        let count = count.clone();
        Callback::from(move |_| count.set(*count - 1))
    };

    // Derived state is just a local: it is recomputed on every render of the component.
    let doubled = *count * 2;

    html! {
        <div class="counter">
            <button onclick={dec}>{"-"}</button>
            <span>{*count}</span>
            <button onclick={inc}>{"+"}</button>
            <p>{format!("doubled: {doubled}")}</p>
        </div>
    }
}

// ---------------------------------------------------------------------------
// 2. Todo list with derived state (remaining count, filtered view)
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

#[derive(Clone, Default, PartialEq)]
struct Todos {
    items: Vec<Todo>,
    next_id: u32,
}

enum TodoAction {
    Add(String),
    Toggle(u32),
}

impl Reducible for Todos {
    type Action = TodoAction;

    // FRICTION: the reducer gets an `Rc<Self>` and has to return a new one,
    // so every update clones the whole Vec (or you reach for Rc::make_mut).
    fn reduce(self: Rc<Self>, action: TodoAction) -> Rc<Self> {
        let mut next = (*self).clone();
        match action {
            TodoAction::Add(text) => {
                next.items.push(Todo { id: next.next_id, text, done: false });
                next.next_id += 1;
            }
            TodoAction::Toggle(id) => {
                if let Some(t) = next.items.iter_mut().find(|t| t.id == id) {
                    t.done = !t.done;
                }
            }
        }
        next.into()
    }
}

#[function_component]
pub fn TodoList() -> Html {
    let todos = use_reducer(Todos::default);
    let filter = use_state(|| Filter::All);
    let draft = use_state(String::new);

    // Derived: recomputed per render. Fine here; for expensive work you use
    // `use_memo(deps, f)` and must list the deps by hand (React's deps-array footgun).
    let remaining = todos.items.iter().filter(|t| !t.done).count();
    let visible: Vec<Todo> = todos.items.iter().filter(|t| filter.matches(t)).cloned().collect();

    let oninput = {
        let draft = draft.clone();
        // FRICTION: there's no two-way binding. You downcast the event target by hand.
        Callback::from(move |e: InputEvent| {
            let input: HtmlInputElement = e.target_unchecked_into();
            draft.set(input.value());
        })
    };
    let onsubmit = {
        let draft = draft.clone();
        let dispatch = todos.dispatcher();
        Callback::from(move |e: SubmitEvent| {
            e.prevent_default();
            if !draft.is_empty() {
                dispatch.dispatch(TodoAction::Add((*draft).clone()));
                draft.set(String::new());
            }
        })
    };
    // FRICTION: a callback factory, because each row needs its own Callback,
    // which means one more clone of the dispatcher per row.
    let toggle = {
        let dispatch = todos.dispatcher();
        move |id: u32| {
            let dispatch = dispatch.clone();
            Callback::from(move |_| dispatch.dispatch(TodoAction::Toggle(id)))
        }
    };
    let set_filter = |f: Filter| {
        let filter = filter.clone();
        Callback::from(move |_| filter.set(f))
    };

    html! {
        <div class="todos">
            <form {onsubmit}>
                <input value={(*draft).clone()} {oninput} />
                <button type="submit">{"Add"}</button>
            </form>
            <p>{format!("{remaining} left")}</p>
            <ul>
                { for visible.iter().map(|t| html! {
                    <li key={t.id}>
                        <label>
                            <input type="checkbox" checked={t.done} onchange={toggle(t.id)} />
                            {&t.text}
                        </label>
                    </li>
                }) }
            </ul>
            <button onclick={set_filter(Filter::All)}>{"All"}</button>
            <button onclick={set_filter(Filter::Active)}>{"Active"}</button>
            <button onclick={set_filter(Filter::Done)}>{"Done"}</button>
        </div>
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

#[function_component]
pub fn SubscribeForm() -> Html {
    let email = use_state(String::new);
    let status = use_state(|| Status::Idle);

    let oninput = {
        let email = email.clone();
        Callback::from(move |e: InputEvent| {
            let input: HtmlInputElement = e.target_unchecked_into();
            email.set(input.value());
        })
    };
    // FRICTION: there's no built-in action primitive, so pending/result/error
    // is a hand-rolled state machine. Nothing guards a double submit or
    // out-of-order responses. A set after unmount is silently dropped.
    let onsubmit = {
        let email = email.clone();
        let status = status.clone();
        Callback::from(move |e: SubmitEvent| {
            e.prevent_default();
            let email = (*email).clone(); // FRICTION: a clone to move into the future
            let status = status.clone(); // FRICTION: and another one
            status.set(Status::Pending);
            yew::platform::spawn_local(async move {
                match subscribe(email).await {
                    Ok(msg) => status.set(Status::Done(msg)),
                    Err(err) => status.set(Status::Failed(err)),
                }
            });
        })
    };

    let pending = *status == Status::Pending;
    html! {
        <form {onsubmit}>
            <input type="email" value={(*email).clone()} {oninput} />
            <button disabled={pending}>{ if pending { "Subscribing…" } else { "Subscribe" } }</button>
            { match &*status {
                Status::Done(m) => html! { <p class="ok">{m}</p> },
                Status::Failed(e) => html! { <p class="err">{e}</p> },
                _ => html! {},
            } }
        </form>
    }
}

// ---------------------------------------------------------------------------
// 4. Keyed list that gets reordered. Each row has local state, which must follow
//    its key, not its position.
// ---------------------------------------------------------------------------

#[derive(Clone, PartialEq)]
struct Item {
    id: u32,
    label: &'static str,
}

#[function_component]
pub fn ReorderList() -> Html {
    let items = use_state(|| {
        ["alpha", "bravo", "charlie", "delta"]
            .into_iter()
            .enumerate()
            .map(|(i, label)| Item { id: i as u32, label })
            .collect::<Vec<_>>()
    });

    // FRICTION: use_state is immutable, so you clone the Vec, mutate it and set it.
    let reverse = {
        let items = items.clone();
        Callback::from(move |_| {
            let mut v = (*items).clone();
            v.reverse();
            items.set(v);
        })
    };
    let rotate = {
        let items = items.clone();
        Callback::from(move |_| {
            let mut v = (*items).clone();
            v.rotate_left(1);
            items.set(v);
        })
    };

    html! {
        <div>
            <button onclick={reverse}>{"Reverse"}</button>
            <button onclick={rotate}>{"Rotate"}</button>
            <ul>
                // The VDOM keyed diff moves the existing <Row> instances (and their hook state).
                { for items.iter().map(|it| html! { <Row key={it.id} label={it.label} /> }) }
            </ul>
        </div>
    }
}

#[derive(Properties, PartialEq)]
struct RowProps {
    label: &'static str,
}

#[function_component]
fn Row(props: &RowProps) -> Html {
    let checked = use_state(|| false);
    let onchange = {
        let checked = checked.clone();
        Callback::from(move |_| checked.set(!*checked))
    };
    html! {
        <li>
            <input type="checkbox" checked={*checked} {onchange} />
            {props.label}
            { if *checked { " ✓" } else { "" } }
        </li>
    }
}

// ---------------------------------------------------------------------------
// Root that composes the islands, plus the WASM hydrate entry (used for size measurement).
// ---------------------------------------------------------------------------

#[function_component]
pub fn App() -> Html {
    if cfg!(feature = "minimal") {
        return html! { <Counter initial={3} /> };
    }
    html! { <main><Counter initial={3} /><TodoList /><SubscribeForm /><ReorderList /></main> }
}

#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    yew::Renderer::<App>::new().hydrate();
}
