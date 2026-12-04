//! The fixture's own error type, a component that fails, futures that
//! make a page or an error.rs wait, and who the visitor is: never staff,
//! never signed in.

use std::future::Future;
use std::task::Poll;
use std::time::Duration;

use next::{View, component, rsx};

/// Why a blog post can't be shown: the fixture's own error type, which the
/// blog's error.rs downcasts to.
#[derive(Debug)]
pub enum PostError {
    /// The post exists but hasn't been published.
    Unpublished(&'static str),
}

impl std::fmt::Display for PostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unpublished(slug) => write!(f, "post `{slug}` is unpublished"),
        }
    }
}

impl std::error::Error for PostError {}

/// Finds a published post's title. Every post is still a draft.
pub fn find_post(slug: &'static str) -> Result<&'static str, PostError> {
    Err(PostError::Unpublished(slug))
}

/// A gauge whose sensor reading must parse as a number.
#[component]
pub fn Gauge(reading: &'static str) -> next::Result<impl View> {
    let value: u32 = reading.parse()?;
    Ok(rsx! { meter { value: value } })
}

/// A slow widget: it waits 30ms before it renders.
#[component]
pub async fn Visitors() -> impl View {
    sleep_ms(30).await;
    rsx! { p { class: "visitors", "42 visitors" } }
}

/// Sleeps for `ms` milliseconds on the Platform Clock.
pub async fn sleep_ms(ms: u64) {
    next::platform()
        .expect("components render inside a request")
        .clock()
        .sleep(Duration::from_millis(ms))
        .await;
}

/// Waits for one poll: pending once, then ready.
pub fn yield_now() -> impl Future<Output = ()> + Send {
    let mut yielded = false;
    std::future::poll_fn(move |cx| {
        if yielded {
            Poll::Ready(())
        } else {
            yielded = true;
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    })
}

/// Whether the visitor is staff. No one is.
pub fn is_staff() -> bool {
    false
}

/// The signed-in visitor's name. No one is ever signed in.
pub fn session() -> Option<&'static str> {
    None
}
