//! An app-level error with a source, and the component that fails with it.

use next::{View, component, rsx};

/// Loading the dashboard failed. Its source is what went wrong underneath,
/// so the full error is a chain of two messages.
#[derive(Debug)]
pub struct LoadError(pub std::io::Error);

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("couldn't load the dashboard")
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

/// Reads the dashboard, which is always down.
pub fn load_dashboard() -> Result<String, LoadError> {
    Err(LoadError(std::io::Error::new(
        std::io::ErrorKind::ConnectionRefused,
        "the database refused the connection",
    )))
}

/// A gauge whose sensor reading never parses.
#[component]
pub fn Gauge(reading: &'static str) -> next::Result<impl View> {
    let value: u32 = reading.parse()?;
    Ok(rsx! { meter { value: value } })
}
