use next::{View, rsx};

pub fn page() -> impl View {
    let hostile = r#"<b>"Tom" & 'Jerry'</b>"#;
    let trusted = "<em>trusted</em>";
    rsx! {
        main {
            section { id: "escaping",
                p { id: "text", title: hostile, {hostile} }
                p { id: "format", "Hi {hostile}!" }
                div { id: "raw", dangerous_inner_html: trusted }
            }
        }
    }
}
