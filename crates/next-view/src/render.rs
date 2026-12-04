//! Async views, Suspense boundaries and the render that streams them.
//!
//! An async part of a page (an async page, layout or component) renders as a
//! hole in the [`Html`]: a place in the markup that its future fills once it
//! completes. A Suspense boundary renders as a slot with two parts: its
//! fallback, which is part of the page around it, and its content, a hole of
//! its own.
//!
//! A [`Render`] polls every hole of a page together inside the one request
//! future, with no spawning. The Shell is ready once everything outside
//! Suspense content has finished. Then [`Render::finish`] stitches it
//! together in document order: a boundary whose content has finished too is
//! written in place, and any other is written as its fallback between
//! markers and left [`Pending`]. Each pending boundary's content is stitched
//! the same way once it finishes, as a chunk of its own.
//!
//! The page and its layouts each start as their own part, so that every
//! layout and the page run at once; a layout's `Children` is a hole that the
//! part below it fills.

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll};

use crate::{AnyView, Children, Html, View, ViewFn, stream};

type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// A place in the markup that a future fills. Clones share it, so a layout's
/// `Children` and the [`Render`] that drives the page below it see one hole.
#[derive(Clone)]
pub(crate) struct Hole(Arc<Shared>);

struct Shared {
    state: Mutex<State>,
    /// Whether some markup has placed this hole. A layout that leaves out its
    /// `children` never places the part below it.
    placed: AtomicBool,
}

enum State {
    /// Still running.
    Pending(BoxFuture<Html>),
    /// Rendered, though the markup may have holes of its own.
    Ready(Html),
    /// Stitched into the document.
    Taken,
}

/// What sits at a place in an [`Html`]'s markup until it's stitched.
pub(crate) enum Slot {
    /// An async part.
    Hole(Hole),
    /// A Suspense boundary.
    Boundary(Boundary),
}

/// A Suspense boundary: a fallback that is part of the markup around it, and
/// content that may finish later.
pub(crate) struct Boundary {
    fallback: Html,
    content: Hole,
}

impl Hole {
    fn new(state: State) -> Self {
        Self(Arc::new(Shared {
            state: Mutex::new(state),
            placed: AtomicBool::new(false),
        }))
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // Polling a part's future can panic, but never with the state half
        // written: it's replaced only once the future has returned.
        self.0.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn is_placed(&self) -> bool {
        self.0.placed.load(Ordering::Relaxed)
    }

    /// Polls the hole and every hole inside it, Suspense content included.
    /// `true` once the hole and every hole inside it outside Suspense
    /// content are filled: Suspense content is driven but not waited for.
    fn poll(&self, cx: &mut Context<'_>) -> bool {
        let mut state = self.lock();
        if let State::Pending(fut) = &mut *state {
            match fut.as_mut().poll(cx) {
                Poll::Ready(html) => *state = State::Ready(html),
                Poll::Pending => return false,
            }
        }
        match &mut *state {
            State::Ready(html) => html.poll_holes(cx),
            State::Taken => true,
            State::Pending(_) => unreachable!("polled to completion above"),
        }
    }

    /// Whether [`poll`](Hole::poll) last found the hole and every hole
    /// inside it, outside Suspense content, filled.
    fn is_done(&self) -> bool {
        match &*self.lock() {
            State::Ready(html) => html.holes_done(),
            State::Taken => true,
            State::Pending(_) => false,
        }
    }

    /// The hole's markup, once it and every hole inside it outside Suspense
    /// content are filled.
    fn take(&self) -> Html {
        match std::mem::replace(&mut *self.lock(), State::Taken) {
            State::Ready(html) => html,
            State::Pending(_) => unreachable!("a hole is taken only once it has finished"),
            State::Taken => unreachable!("a hole is placed in the document once"),
        }
    }
}

impl Html {
    /// Leaves a hole here that `hole`'s markup fills once it's ready.
    pub(crate) fn place(&mut self, hole: Hole) {
        hole.0.placed.store(true, Ordering::Relaxed);
        self.holes.push((self.buf.len(), Slot::Hole(hole)));
    }

    /// Leaves a Suspense boundary here.
    pub(crate) fn place_boundary(&mut self, fallback: Html, content: Html) {
        let content = Hole::new(State::Ready(content));
        self.holes.push((
            self.buf.len(),
            Slot::Boundary(Boundary { fallback, content }),
        ));
    }

    /// Polls every hole in this markup, Suspense content included. `true`
    /// once all outside Suspense content are filled.
    fn poll_holes(&mut self, cx: &mut Context<'_>) -> bool {
        // Every hole is polled on every wake, whichever woke: simple, and the
        // parts of one page are few.
        let mut done = true;
        for (_, slot) in &mut self.holes {
            match slot {
                Slot::Hole(hole) => done &= hole.poll(cx),
                Slot::Boundary(boundary) => {
                    done &= boundary.fallback.poll_holes(cx);
                    boundary.content.poll(cx);
                }
            }
        }
        done
    }

    /// Whether every hole in this markup outside Suspense content is filled.
    fn holes_done(&self) -> bool {
        self.holes.iter().all(|(_, slot)| match slot {
            Slot::Hole(hole) => hole.is_done(),
            Slot::Boundary(boundary) => boundary.fallback.holes_done(),
        })
    }

    /// Appends this markup to `out` with every hole filled in, keeping the
    /// framework's insertion points at the last `</head>` and `</body>`
    /// written as markup, and the first failure in document order. A
    /// Suspense boundary whose content has finished is written in place;
    /// any other is written as its fallback between markers, and its content
    /// is added to `pending`.
    fn stitch_into(mut self, out: &mut Html, pending: &mut Pending) {
        let holes = std::mem::take(&mut self.holes);
        let mut failure = self.failure.take();
        let mut from = 0;
        for (i, (at, slot)) in holes.into_iter().enumerate() {
            self.copy_into(from..at, out);
            if failure.as_ref().is_some_and(|(before, _)| *before <= i) {
                out.fail(failure.take().unwrap().1);
            }
            match slot {
                Slot::Hole(hole) => hole.take().stitch_into(out, pending),
                Slot::Boundary(Boundary { fallback, content }) => {
                    if content.is_done() {
                        content.take().stitch_into(out, pending);
                    } else {
                        let id = pending.add(content);
                        out.raw(&stream::boundary_start(id));
                        fallback.stitch_into(out, pending);
                        out.raw(&stream::boundary_end(id));
                    }
                }
            }
            from = at;
        }
        self.copy_into(from..self.buf.len(), out);
        if let Some((_, error)) = failure {
            out.fail(error);
        }
    }

    fn copy_into(&self, range: std::ops::Range<usize>, out: &mut Html) {
        let base = out.buf.len() as isize - range.start as isize;
        let moved = |point: Option<usize>| {
            point
                .filter(|p| range.contains(p))
                .map(|p| (p as isize + base) as usize)
        };
        // Later markup is later in the document, so its points win.
        if let Some(p) = moved(self.head_end) {
            out.head_end = Some(p);
        }
        if let Some(p) = moved(self.body_end) {
            out.body_end = Some(p);
        }
        out.buf.push_str(&self.buf[range]);
    }
}

/// A view that renders once its future completes. Async pages, layouts and
/// `#[component] async fn`s (Server components) become one.
///
/// Its future runs alongside every other part of the page, inside the one
/// request future, and must be `Send + 'static`.
pub struct AsyncView<F>(F);

impl<F> AsyncView<F> {
    /// The view `fut` produces.
    pub fn new(fut: F) -> Self {
        Self(fut)
    }
}

impl<F> View for AsyncView<F>
where
    F: Future + Send + 'static,
    F::Output: View,
{
    fn render(self, out: &mut Html) {
        let fut = self.0;
        out.place(Hole::new(State::Pending(Box::pin(async move {
            let view = fut.await;
            let mut html = Html::new();
            view.render(&mut html);
            html
        }))));
    }
}

/// A Suspense boundary around `children`, showing `fallback` until they have
/// finished: what `next::Suspense` renders.
///
/// If the children finish before the Shell is sent, they're written in place
/// and the fallback is never sent. Otherwise the Shell carries the fallback,
/// and the children follow later in the same response.
pub fn suspense(fallback: AnyView, children: Children) -> impl View {
    ViewFn(move |out: &mut Html| {
        let mut fallback_html = Html::new();
        fallback.render(&mut fallback_html);
        let mut content = Html::new();
        children.render(&mut content);
        out.place_boundary(fallback_html, content);
    })
}

/// What a page, a layout or an async component returns: a [`View`], or a
/// future of one. `Marker` keeps the two impls apart.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a View or a future of one",
    note = "pages, layouts and components return `impl View`, or are `async fn`s that do"
)]
pub trait IntoView<Marker> {
    /// The view.
    type View: View;

    /// Converts into the view.
    fn into_view(self) -> Self::View;
}

/// The [`IntoView`] marker for a [`View`].
pub struct Ready;

/// The [`IntoView`] marker for a future of a [`View`].
pub struct Awaited;

impl<V: View> IntoView<Ready> for V {
    type View = V;

    fn into_view(self) -> V {
        self
    }
}

impl<F> IntoView<Awaited> for F
where
    F: Future + Send + 'static,
    F::Output: View,
{
    type View = AsyncView<F>;

    fn into_view(self) -> AsyncView<F> {
        AsyncView(self)
    }
}

/// Renders a page and its layouts concurrently.
///
/// [`start`](Render::start) each part from the page up, passing each the
/// [`Children`] the one before returned, then [`finish`](Render::finish) with
/// the root layout's. Every part's async work runs from the moment it starts.
#[derive(Default)]
pub struct Render {
    parts: Vec<Hole>,
}

impl Render {
    /// A render with nothing started.
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts rendering `view` now, and returns the [`Children`] that place
    /// its markup.
    pub fn start(&mut self, view: impl View) -> Children {
        let mut html = Html::new();
        view.render(&mut html);
        let hole = Hole::new(State::Ready(html));
        self.parts.push(hole.clone());
        AnyView::new(ViewFn(move |out: &mut Html| out.place(hole)))
    }

    /// Waits until the Shell is ready (every part outside Suspense content
    /// has rendered) and returns it: `root`'s markup in document order, with
    /// the Suspense boundaries that haven't finished left [`Pending`].
    pub fn finish(self, root: impl View) -> impl Future<Output = Shell> + Send {
        let mut html = Html::new();
        root.render(&mut html);
        Finish {
            html: Some(html),
            parts: self.parts,
        }
    }
}

impl std::fmt::Debug for Render {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Render").finish_non_exhaustive()
    }
}

struct Finish {
    html: Option<Html>,
    /// Polled even if no markup places them, as a layout that leaves out its
    /// `children` still has the page below it run.
    parts: Vec<Hole>,
}

impl Future for Finish {
    type Output = Shell;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Shell> {
        let this = &mut *self;
        let html = this.html.as_mut().expect("polled after it finished");
        let mut done = html.poll_holes(cx);
        for part in &this.parts {
            let part_done = part.poll(cx);
            // A placed part is waited for where it's placed, which may be
            // inside Suspense content. One that's never placed is still
            // waited for, as the page below a layout always runs.
            if !part.is_placed() {
                done &= part_done;
            }
        }
        if !done {
            return Poll::Pending;
        }
        let mut shell = Html::new();
        let mut pending = Pending::default();
        this.html
            .take()
            .unwrap()
            .stitch_into(&mut shell, &mut pending);
        Poll::Ready(Shell {
            html: shell,
            pending,
        })
    }
}

/// A page's Shell: everything outside its Suspense boundaries, with the
/// fallbacks of those that hadn't finished in their place, and those
/// boundaries' content still to come.
pub struct Shell {
    html: Html,
    pending: Pending,
}

impl Shell {
    /// The Shell's markup.
    pub fn html_mut(&mut self) -> &mut Html {
        &mut self.html
    }

    /// The Shell's markup and the boundaries still to come.
    pub fn into_parts(self) -> (Html, Pending) {
        (self.html, self.pending)
    }
}

impl std::fmt::Debug for Shell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shell")
            .field("html", &self.html)
            .field("pending", &self.pending)
            .finish()
    }
}

/// The Suspense boundaries whose content hadn't finished when the markup
/// around them was written. Polling it drives their content on, and gives
/// back each boundary's content once it finishes.
#[derive(Default)]
pub struct Pending {
    /// Each boundary's ID, as its markers in the markup carry it, with its
    /// content, in the order they were written.
    boundaries: Vec<(usize, Hole)>,
    next_id: usize,
}

impl Pending {
    /// Whether nothing is left to come.
    pub fn is_empty(&self) -> bool {
        self.boundaries.is_empty()
    }

    fn add(&mut self, content: Hole) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        self.boundaries.push((id, content));
        id
    }

    /// Polls every pending boundary's content, and returns a boundary's ID
    /// and its content's markup once it has finished, outside its own nested
    /// boundaries. Nested boundaries that haven't finished are written as
    /// their fallbacks between markers and become pending in turn, after it.
    /// `None` once nothing is left.
    pub fn poll_next(&mut self, cx: &mut Context<'_>) -> Poll<Option<(usize, Html)>> {
        if self.boundaries.is_empty() {
            return Poll::Ready(None);
        }
        // Poll them all, so that each makes progress, then hand back the
        // first that has finished. The others are found on the next call.
        let mut finished = None;
        for (i, (_, content)) in self.boundaries.iter().enumerate() {
            if content.poll(cx) && finished.is_none() {
                finished = Some(i);
            }
        }
        let Some(i) = finished else {
            return Poll::Pending;
        };
        let (id, content) = self.boundaries.remove(i);
        let mut out = Html::new();
        content.take().stitch_into(&mut out, self);
        Poll::Ready(Some((id, out)))
    }
}

impl std::fmt::Debug for Pending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pending")
            .field("boundaries", &self.boundaries.len())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block_on<F: Future>(fut: F) -> F::Output {
        let mut fut = std::pin::pin!(fut);
        let mut cx = Context::from_waker(std::task::Waker::noop());
        loop {
            if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
                return out;
            }
        }
    }

    /// A future that's pending until its gate opens.
    fn gated(gate: &Arc<AtomicBool>, markup: &'static str) -> AnyView {
        let gate = gate.clone();
        AnyView::new(AsyncView::new(std::future::poll_fn(move |_| {
            if gate.load(Ordering::Relaxed) {
                Poll::Ready(ViewFn(move |out: &mut Html| out.raw(markup)))
            } else {
                Poll::Pending
            }
        })))
    }

    fn boundary(gate: &Arc<AtomicBool>, fallback: &'static str, markup: &'static str) -> AnyView {
        AnyView::new(suspense(
            AnyView::new(ViewFn(move |out: &mut Html| out.raw(fallback))),
            gated(gate, markup),
        ))
    }

    #[test]
    fn a_pending_boundary_leaves_its_fallback_in_the_shell_and_streams_its_content() {
        let (a, b) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(true)),
        );
        let page = ViewFn({
            let (a, b) = (a.clone(), b.clone());
            move |out: &mut Html| {
                out.raw("<main>");
                boundary(&a, "a…", "A").render(out);
                boundary(&b, "b…", "B").render(out);
                out.raw("</main>");
            }
        });
        let (html, mut pending) = block_on(Render::new().finish(page)).into_parts();
        assert_eq!(
            html.as_str(),
            format!(
                "<main>{}a…{}B</main>",
                stream::boundary_start(0),
                stream::boundary_end(0)
            )
        );
        let mut cx = Context::from_waker(std::task::Waker::noop());
        assert!(pending.poll_next(&mut cx).is_pending());
        a.store(true, Ordering::Relaxed);
        let Poll::Ready(Some((0, content))) = pending.poll_next(&mut cx) else {
            panic!("boundary 0 should have finished");
        };
        assert_eq!(content.as_str(), "A");
        assert!(matches!(pending.poll_next(&mut cx), Poll::Ready(None)));
    }

    #[test]
    fn insertion_points_follow_an_async_root_layout_into_the_document() {
        let mut parts = Render::new();
        let page = parts.start(ViewFn(|out: &mut Html| out.raw("<main></main>")));
        let layout = parts.start(AsyncView::new(async move {
            ViewFn(move |out: &mut Html| {
                out.raw("<html><head></head><body>");
                page.render(out);
                out.raw("</body></html>");
            })
        }));
        let (mut html, pending) = block_on(parts.finish(ViewFn(move |out: &mut Html| {
            out.raw("<!DOCTYPE html>");
            layout.render(out);
        })))
        .into_parts();
        assert!(pending.is_empty());
        html.insert_at_head_end("<link>");
        html.insert_at_body_end("<script></script>");
        assert_eq!(
            html.as_str(),
            "<!DOCTYPE html><html><head><link></head><body><main></main>\
             <script></script></body></html>"
        );
    }
}
