use std::time::UNIX_EPOCH;

use next::{View, rsx};

pub fn page() -> impl View {
    let now = next::platform()
        .expect("pages render inside a request")
        .clock()
        .now();
    let secs = now
        .duration_since(UNIX_EPOCH)
        .expect("the clock is after 1970")
        .as_secs();
    rsx! {
        main {
            p { id: "now", {secs} }
        }
    }
}
