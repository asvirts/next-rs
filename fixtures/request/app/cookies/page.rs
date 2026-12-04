use next::{View, rsx};

/// Lists the request's cookies: the first and every `theme`, whether there
/// is a `session`, and every cookie in order.
pub async fn page() -> next::Result<impl View> {
    let cookies = next::cookies().await?;
    let first = cookies
        .get("theme")
        .map_or("none".to_owned(), |c| c.value().to_owned());
    let all: Vec<String> = cookies.get_all("theme").map(|c| c.value().to_owned()).collect();
    let every: Vec<String> = cookies
        .iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect();
    let session = if cookies.has("session") { "yes" } else { "no" };
    Ok(rsx! {
        main {
            p { id: "first", {first} }
            p { id: "all", {all.join(",")} }
            p { id: "session", {session} }
            p { id: "every", {every.join(" ")} }
        }
    })
}
