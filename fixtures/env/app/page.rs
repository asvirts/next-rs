use next::{View, rsx};

/// The variable `name`, or `unset`.
fn var(name: &str) -> String {
    next::env(name)
        .expect("pages render inside a request")
        .unwrap_or_else(|| "unset".to_owned())
}

pub fn page() -> impl View {
    let greeting = var("GREETING");
    let local = var("ONLY_IN_LOCAL");
    let package = var("CARGO_PKG_NAME");
    let database = var("DATABASE_URL");
    rsx! {
        main {
            p { id: "greeting", {greeting} }
            p { id: "local", {local} }
            p { id: "package", {package} }
            p { id: "database", {database} }
        }
    }
}
