//! PROTOTYPE, throwaway: "How RSX reads in practice" (asvirts/next-rs#9).
//!
//! An island with a form, two-way input binding, a keyed loop, derived state and
//! scoped `style!{}`. How each row reacts to `done` changing belongs to the
//! "Reactive collections" ticket. Here a toggle rewrites the Vec, and the keyed
//! loop re-renders only the row whose value changed.

use next::prelude::*;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Todo {
    pub id: u32,
    pub text: String,
    pub done: bool,
}

#[client]
pub fn TodoList(initial: Vec<Todo>) -> impl View {
    let todos = signal(initial);
    let draft = signal(String::new());
    let filter = signal(Filter::All);
    let remaining = memo(move || todos.read().iter().filter(|t| !t.done).count());

    // Scoped styles: returns a struct of hashed class names, like css_module!, but inline.
    let css = style! {
        .done { text-decoration: line-through; opacity: .6; }
        .row:hover { background: #f8fafc; }
    };

    let add = move |e: SubmitEvent| {
        e.prevent_default();
        let text = draft.take();
        if !text.trim().is_empty() {
            todos.write().push(Todo { id: next_id(), text, done: false });
        }
    };
    let toggle = move |id: u32| {
        if let Some(t) = todos.write().iter_mut().find(|t| t.id == id) {
            t.done = !t.done;
        }
    };

    rsx! {
        form { class: "flex gap-2", onsubmit: add,
            // Two-way binding: one attribute instead of `value` + `oninput`.
            input { class: "flex-1 rounded border px-2", bind_value: draft, placeholder: "What needs doing?" }
            button { r#type: "submit", disabled: draft.read().trim().is_empty(), "Add" }
        }

        div { class: "my-2 flex gap-2 text-sm",
            for f in [Filter::All, Filter::Active, Filter::Done] {
                button {
                    key: f,
                    class: if filter() == f { "font-bold underline" },
                    onclick: move |_| filter.set(f),
                    "{f}"
                }
            }
        }

        ul {
            // A keyed loop over a signal. The macro lowers it to a keyed list, and `key:`
            // is required here because this is island code.
            for todo in todos().into_iter().filter(|t| filter().matches(t)) {
                li { key: todo.id, class: css.row, class: if todo.done { css.done },
                    label {
                        input { r#type: "checkbox", checked: todo.done, onchange: move |_| toggle(todo.id) }
                        " {todo.text}"
                    }
                }
            }
        }

        // `match` in markup.
        p { class: "text-sm text-gray-500",
            match remaining() {
                0 => rsx! { "All done 🎉" },
                1 => rsx! { "1 item left" },
                n => rsx! { "{n} items left" },
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Display)]
enum Filter { All, Active, Done }

impl Filter {
    fn matches(self, t: &Todo) -> bool {
        match self { Filter::All => true, Filter::Active => !t.done, Filter::Done => t.done }
    }
}

fn next_id() -> u32 { /* js_sys::Math::random-ish; elided */ 0 }
