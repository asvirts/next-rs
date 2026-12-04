use next::{Error, View, rsx};

use crate::failures::{Unrenderable, yield_now};

/// The last-resort error page. It replaces the root layout, so it writes its
/// own `html` and `body`. It's async and holds the borrowed error across an
/// `.await`, and it fails itself on an `Unrenderable`.
pub async fn global_error(error: &Error) -> next::Result<impl View> {
    yield_now().await;
    if error.is::<Unrenderable>() {
        return Err(Error::msg("global_error.rs couldn't render the error"));
    }
    Ok(rsx! {
        html { lang: "en",
            head { title { "Something went wrong" } }
            body { class: "global-error",
                h1 { "Something went wrong" }
                p { id: "error", "{error}" }
            }
        }
    })
}
