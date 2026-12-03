//! The build manifest compiled into a production entry crate.

/// What `cargo next build` produced besides the server, compiled into the
/// generated entry crate so a server can never boot against a missing or
/// stale one (ADR-0010).
///
/// It carries nothing yet. The islands bundle's URL, the app stylesheet and
/// the Build ID join it when islands and CSS exist.
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct Manifest {}

impl Manifest {
    /// An empty manifest: no islands bundle, no stylesheet, no Build ID.
    pub const fn new() -> Self {
        Self {}
    }
}
