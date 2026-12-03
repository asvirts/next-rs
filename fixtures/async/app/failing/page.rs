use next::{View, rsx};

use crate::components::Failing;

/// An async page that succeeds, around two async components that fail: the
/// second one first.
pub async fn page() -> next::Result<impl View> {
    crate::sleep_ms(1).await;
    Ok(rsx! {
        main {
            Failing { ms: 20, message: "the first component failed" }
            Failing { ms: 5, message: "the second component failed" }
        }
    })
}
