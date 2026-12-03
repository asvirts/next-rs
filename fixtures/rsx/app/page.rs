use next::{View, rsx};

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
            section { id: "void",
                br {}
                img { src: "/a.png", alt: "" }
            }
        }
    }
}
