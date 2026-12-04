//! [`Parts`]: what the generated code starts a page and its Segments'
//! regions on, which collects their metadata as it goes.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use next_view::{AnyView, Children, Error, Render};

use crate::Metadata;
use crate::metadata::Level;
use crate::outcome::BoundaryOutcome;
use crate::route_files::{self, MetadataFuture};

/// A page's parts as they're started: the page, then each Segment's
/// boundaries and layout from the innermost out, each given the
/// [`Children`] the one before returned. Every part runs concurrently from
/// the moment it starts, and so does every `metadata` export, which the
/// Shell waits for.
///
/// It keeps the page's and layouts' metadata, and which of them a boundary
/// that caught something replaced, so the head the Shell is sent with has
/// the metadata of what it shows.
#[derive(Default)]
pub struct Parts {
    render: Render,
    /// From the innermost out, as they're started.
    levels: Vec<Level>,
    /// How many of `levels`, from the innermost, a boundary that caught
    /// something replaced.
    replaced: Arc<AtomicUsize>,
    /// What middleware returned for the URL, which renders in place of the
    /// page.
    instead: Option<BoundaryOutcome>,
}

/// What a boundary replaced, which it records once it catches something:
/// the levels started inside it.
#[derive(Clone)]
pub(crate) struct Cut {
    at: usize,
    replaced: Arc<AtomicUsize>,
}

impl Cut {
    /// Records that the boundary caught something, so its region's metadata
    /// gives way to that of the layouts around it.
    pub(crate) fn record(&self) {
        self.replaced.fetch_max(self.at, Ordering::Relaxed);
    }
}

impl Parts {
    /// Parts on which `outcome` renders in place of the page, which never
    /// runs: middleware returned it for the page's URL.
    pub(crate) fn instead(outcome: Option<BoundaryOutcome>) -> Self {
        Self {
            instead: outcome,
            ..Self::default()
        }
    }

    /// Starts what middleware returned for the URL in place of the page, for
    /// the page's boundaries to catch, or `None` when the page renders. The
    /// generated code calls this before it starts the page.
    pub fn instead_of_page(&mut self) -> Option<Children> {
        let outcome = self.instead?;
        Some(self.start(AnyView::new(Err::<(), Error>(outcome.error()))))
    }

    /// Starts `view`, which has no metadata.
    pub fn start(&mut self, view: AnyView) -> Children {
        self.render.start(view)
    }

    /// Starts a page, and its `metadata` if it exports one.
    pub fn page(&mut self, metadata: Option<MetadataFuture>, page: AnyView) -> Children {
        self.level(metadata, false, page)
    }

    /// Starts a layout, and its `metadata` if it exports one. With `own`, the
    /// layout is in the page's own Segment, so, as in Next, its title
    /// template doesn't apply to the page's title.
    pub fn layout(
        &mut self,
        metadata: Option<MetadataFuture>,
        own: bool,
        layout: AnyView,
    ) -> Children {
        self.level(metadata, !own, layout)
    }

    fn level(
        &mut self,
        metadata: Option<MetadataFuture>,
        template_applies: bool,
        view: AnyView,
    ) -> Children {
        let slot = Arc::new(Mutex::new(None));
        self.levels.push(Level {
            metadata: slot.clone(),
            template_applies,
        });
        let Some(metadata) = metadata else {
            return self.render.start(view);
        };
        // The part waits behind its metadata, whose failure is the part's.
        self.render.start_gated(
            async move {
                let metadata = metadata.await?;
                *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(metadata);
                Ok(())
            },
            view,
        )
    }

    /// Starts a Segment's Error boundary around `children` (see
    /// [`route_files::error_boundary`]).
    pub fn error_boundary(
        &mut self,
        error: impl FnOnce(Error) -> AnyView + Send + 'static,
        children: Children,
    ) -> Children {
        let cut = self.cut();
        self.start(route_files::error_boundary(error, children, cut))
    }

    /// Starts a Segment's not-found boundary around `children` (see
    /// [`route_files::not_found_boundary`]).
    pub fn not_found_boundary(
        &mut self,
        not_found: impl FnOnce() -> AnyView + Send + 'static,
        children: Children,
    ) -> Children {
        let cut = self.cut();
        self.start(route_files::not_found_boundary(not_found, children, cut))
    }

    /// Starts a Segment's forbidden boundary around `children` (see
    /// [`route_files::forbidden_boundary`]).
    pub fn forbidden_boundary(
        &mut self,
        forbidden: impl FnOnce() -> AnyView + Send + 'static,
        children: Children,
    ) -> Children {
        let cut = self.cut();
        self.start(route_files::forbidden_boundary(forbidden, children, cut))
    }

    /// Starts a Segment's unauthorized boundary around `children` (see
    /// [`route_files::unauthorized_boundary`]).
    pub fn unauthorized_boundary(
        &mut self,
        unauthorized: impl FnOnce() -> AnyView + Send + 'static,
        children: Children,
    ) -> Children {
        let cut = self.cut();
        self.start(route_files::unauthorized_boundary(
            unauthorized,
            children,
            cut,
        ))
    }

    /// Starts a Segment's loading Suspense boundary around `children` (see
    /// [`route_files::loading_boundary`]).
    pub fn loading_boundary(&mut self, loading: AnyView, children: Children) -> Children {
        self.start(route_files::loading_boundary(loading, children))
    }

    /// Starts what an unmatched URL renders in place of a page (see
    /// [`route_files::unmatched`]).
    pub fn unmatched(&mut self) -> Children {
        match self.instead_of_page() {
            Some(children) => children,
            None => self.start(route_files::unmatched()),
        }
    }

    /// What a boundary started now replaces: everything started so far.
    fn cut(&self) -> Cut {
        Cut {
            at: self.levels.len(),
            replaced: self.replaced.clone(),
        }
    }

    /// The render the parts were started on, and a way to read their
    /// metadata once its Shell is ready.
    pub(crate) fn into_parts(self) -> (Render, Collected) {
        (
            self.render,
            Collected {
                levels: self.levels,
                replaced: self.replaced,
            },
        )
    }
}

impl std::fmt::Debug for Parts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Parts").finish_non_exhaustive()
    }
}

/// The metadata [`Parts`] collected.
pub(crate) struct Collected {
    levels: Vec<Level>,
    replaced: Arc<AtomicUsize>,
}

impl Collected {
    /// The metadata of what the Shell shows, from the root layout down, each
    /// with whether its title template applies to the page's title. Read
    /// once the Shell is ready, when every `metadata` has returned and the
    /// boundaries in the Shell have caught what they will.
    pub(crate) fn in_shell(self) -> impl Iterator<Item = (Metadata, bool)> {
        let replaced = self.replaced.load(Ordering::Relaxed);
        self.levels.into_iter().skip(replaced).rev().map(|level| {
            let metadata = level
                .metadata
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take();
            (metadata.unwrap_or_default(), level.template_applies)
        })
    }
}
