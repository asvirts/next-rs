//! A page that catches its own error and shows it with `{error}`, as an
//! Error boundary will: the full message in dev and tests, and only its
//! digest in production, so printing an error never leaks server details.

use next::{View, rsx};

use crate::failures::load_dashboard;

pub fn page() -> impl View {
    let error = next::Error::from(load_dashboard().unwrap_err());
    rsx! { p { id: "caught", "{error}" } }
}
