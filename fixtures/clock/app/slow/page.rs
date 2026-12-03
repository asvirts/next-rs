use std::time::Duration;

use next::{View, rsx};

/// How long the page takes, on the Platform's Clock.
const DELAY: Duration = Duration::from_millis(1500);

/// A page that takes [`DELAY`] to render, so a request can still be in flight
/// when the server is asked to stop. It says on stdout when it has started.
pub async fn page() -> next::Result<impl View> {
    println!("slow page: started");
    next::platform()?.clock().sleep(DELAY).await;
    Ok(rsx! {
        main {
            h1 { "Finished" }
        }
    })
}
