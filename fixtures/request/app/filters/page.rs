use next::{View, rsx};
use serde::Deserialize;

/// A filter page's query: `?tag=a&tag=b&page=2&sort=new`.
#[derive(Deserialize)]
struct Filters {
    #[serde(default)]
    tag: Vec<String>,
    page: Option<u32>,
    sort: Option<Sort>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Sort {
    New,
    Top,
}

/// Shows the filters `?tag=..&page=..&sort=..` parsed into a struct. A bad
/// value fails the page.
pub async fn page() -> next::Result<impl View> {
    let filters: Filters = next::search_params().await?.parse()?;
    let page = filters.page.map_or("none".to_owned(), |page| page.to_string());
    let sort = match filters.sort {
        Some(Sort::New) => "new",
        Some(Sort::Top) => "top",
        None => "none",
    };
    Ok(rsx! {
        main {
            ul {
                for tag in filters.tag {
                    li { class: "tag", {tag} }
                }
            }
            p { id: "page", {page} }
            p { id: "sort", {sort} }
        }
    })
}
