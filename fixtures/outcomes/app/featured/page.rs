use next::{View, rsx};

use crate::posts::PostCard;

/// Features a post that doesn't exist, so a component inside it returns
/// NotFound.
pub fn page() -> impl View {
    rsx! {
        main {
            h1 { "Featured" }
            section { PostCard { slug: "hello" } PostCard { slug: "gone" } }
        }
    }
}
