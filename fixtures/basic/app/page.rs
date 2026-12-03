use next::{View, rsx};

pub fn page() -> impl View {
    let visitor = "<script>alert(1)</script>";
    let count = 3;
    rsx! {
        main {
            h1 { "Hello from next.rs" }
            p { id: "greeting", title: visitor, "Hello, {visitor}" }
            p { id: "count", {count} " items" }
            input { r#type: "checkbox", checked: true, disabled: false }
        }
    }
}
