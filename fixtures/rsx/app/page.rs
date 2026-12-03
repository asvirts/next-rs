use next::{View, rsx};

use crate::components::{self, Badge, Card};

struct User {
    name: &'static str,
    posts: Vec<&'static str>,
}

pub fn page() -> impl View {
    let user = User {
        name: "Ada",
        posts: vec!["one", "two"],
    };
    let price = 2.5;
    let todos = vec![(1, "Write tests"), (2, "Make them pass")];
    let featured: Option<&str> = Some("rsx");
    let missing: Option<&str> = None;
    let remaining = todos.len();
    let labels = ["new", "hot"];
    let hostile = r#"<b>"Tom" & 'Jerry'</b>"#;
    let trusted = "<em>trusted</em>";
    rsx! {
        main {
            section { id: "escaping",
                p { id: "text", title: hostile, {hostile} }
                p { id: "format", "Hi {hostile}!" }
                div { id: "raw", dangerous_inner_html: trusted }
            }
            section { id: "format-strings",
                p { id: "fields", title: "{user.name}'s posts", "{user.name} has {user.posts.len()} posts" }
                p { id: "specs", "{price:.2} {{braces}} {user.posts:?}" }
            }
            section { id: "control-flow",
                if todos.is_empty() {
                    p { id: "empty", "Nothing to do" }
                } else if todos.len() > 5 {
                    p { id: "busy", "Busy" }
                } else {
                    p { id: "some", "Some to do" }
                }
                if remaining == 0 { p { id: "never", "never" } }
                if let Some(name) = featured {
                    p { id: "featured", "Featured: {name}" }
                }
                if let Some(name) = missing {
                    p { id: "missing", {name} }
                } else {
                    p { id: "missing", "Nothing featured" }
                }
                ul { id: "todos",
                    for (id, text) in todos {
                        li { key: id, id: "todo-{id}", {text} }
                    }
                }
                p { id: "remaining",
                    match remaining {
                        0 => rsx! { "All done" },
                        1 => rsx! { "1 item left" },
                        n => rsx! { "{n} items left" },
                    }
                }
            }
            section { id: "components",
                Card { title: "Todos", count: 2, subtitle: "today",
                    footer: rsx! { a { href: "/all", "All todos" } },
                    for (i, label) in labels.into_iter().enumerate() {
                        Badge { key: i, label: label }
                    }
                }
                components::Divider {}
                Card { title: String::from("Empty"), count: 0, compact: true, level: 3,
                    tags: vec!["a".to_owned(), "b".to_owned()],
                }
            }
            section { id: "void",
                br {}
                img { src: "/a.png", alt: "" }
            }
        }
    }
}
