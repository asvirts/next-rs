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
//!
//! A part can be started behind a gate: a future of its own, such as a page's
//! `metadata`, that the Shell waits for wherever the part is, even inside
//! Suspense content. If the gate fails, its failure takes the part's place,
//! as though the part had returned it, and the part is dropped.
//!
//! An Error boundary, and a not-found boundary, renders as a catch slot
//! around its content. Once the content has finished, outside Suspense
//! content, the first failure in it in document order is handed to the
//! boundary's handler, and what the handler renders replaces the content.
//! That happens before the markup around it is stitched: in the Shell for a
//! boundary outside Suspense content, and in a pending boundary's content
//! before it's sent. A handler that doesn't handle the failure gives it back,
//! and it goes on to the next boundary up.
//!
//! A catch boundary whose content still has pending Suspense boundaries when
//! it's stitched is written as a region between markers, and its handler
//! goes to [`Pending`] with it. A pending boundary whose content fails once
//! it finishes is never sent: its failure is a Late outcome, which goes to
//! the regions around the boundary, from the innermost out. The first whose
//! handler handles it is replaced, and everything still pending inside it is
//! dropped. One no region handles reaches the root, and everything still
//! pending is dropped.

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll};

use crate::{AnyView, Children, Error, Html, View, ViewFn, stream};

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
    /// An Error boundary or a not-found boundary.
    Catch(Catch),
    /// A part behind a gate.
    Gated(Gated),
}

/// A future that a gated part waits on. Clones share it, so the [`Render`]
/// that waits for it and the part behind it see one gate.
#[derive(Clone)]
pub(crate) struct Gate(Arc<Mutex<GateState>>);

enum GateState {
    /// Still running.
    Pending(BoxFuture<Result<(), Error>>),
    /// Finished: the part behind it renders as usual.
    Open,
    /// Failed, with its failure until the markup takes it.
    Failed(Option<Error>),
}

impl Gate {
    fn lock(&self) -> MutexGuard<'_, GateState> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Polls the gate's future. `Some(true)` once it has finished,
    /// `Some(false)` once it has failed, and `None` while it's running.
    fn poll(&self, cx: &mut Context<'_>) -> Option<bool> {
        let mut state = self.lock();
        if let GateState::Pending(fut) = &mut *state {
            match fut.as_mut().poll(cx) {
                Poll::Ready(Ok(())) => *state = GateState::Open,
                Poll::Ready(Err(error)) => *state = GateState::Failed(Some(error)),
                Poll::Pending => return None,
            }
        }
        Some(matches!(*state, GateState::Open))
    }

    /// What [`poll`](Gate::poll) last found.
    fn status(&self) -> Option<bool> {
        match &*self.lock() {
            GateState::Pending(_) => None,
            GateState::Open => Some(true),
            GateState::Failed(_) => Some(false),
        }
    }

    fn take_failure(&self) -> Option<Error> {
        match &mut *self.lock() {
            GateState::Failed(error) => error.take(),
            GateState::Pending(_) | GateState::Open => None,
        }
    }
}

/// A part behind a [`Gate`]: its markup, until the gate fails and drops it.
pub(crate) struct Gated {
    gate: Gate,
    content: Option<Html>,
}

impl Gated {
    /// Polls the gate and the part. `true` once the gate has finished and
    /// the part with it, or the gate has failed.
    fn poll(&mut self, cx: &mut Context<'_>) -> bool {
        let status = self.gate.poll(cx);
        if status == Some(false) {
            self.content = None;
            return true;
        }
        // The part runs while the gate does.
        let content_done = self.content.as_mut().is_none_or(|html| html.poll_holes(cx));
        status.is_some() && content_done
    }

    fn is_done(&self) -> bool {
        match self.gate.status() {
            None => false,
            Some(false) => true,
            Some(true) => self.content.as_ref().is_none_or(Html::holes_done),
        }
    }

    fn catch(&mut self) -> bool {
        match (self.gate.status(), &mut self.content) {
            (Some(true), Some(html)) => html.catch(),
            _ => false,
        }
    }

    fn take_first_failure(&mut self) -> Option<Error> {
        match self.gate.status() {
            Some(false) => {
                self.content = None;
                self.gate.take_failure()
            }
            Some(true) => self.content.as_mut()?.take_first_failure(),
            None => None,
        }
    }

    fn stitch_into(self, out: &mut Html, pending: &mut Pending) {
        // A gate always finishes before the markup around it is stitched:
        // the Shell waits for every gate.
        if self.gate.status() == Some(false) {
            if let Some(error) = self.gate.take_failure() {
                out.fail(error);
            }
        } else if let Some(html) = self.content {
            html.stitch_into(out, pending);
        }
    }
}

/// A Suspense boundary: a fallback that is part of the markup around it, and
/// content that may finish later.
pub(crate) struct Boundary {
    fallback: Html,
    content: Hole,
}

/// What a catch boundary's handler does with the failure it's given: the
/// view that replaces the boundary's content, or the failure back if the
/// boundary doesn't handle it, so that it goes on to the next boundary up.
///
/// A boundary whose region is still pending when the Shell is sent may be
/// given several Late outcomes, one after another, until it handles one. It
/// isn't called again once it has.
pub type Handler = Box<dyn FnMut(Error) -> Result<AnyView, Error> + Send>;

/// An Error boundary or a not-found boundary: content that its handler's
/// view replaces if anything in it fails with what the handler handles.
pub(crate) struct Catch {
    /// The status a Shell showing the handler's view answers.
    status: u16,
    state: CatchState,
}

enum CatchState {
    /// The content, until it has finished and is found to have failed or not.
    Content(Html, Handler),
    /// The handler's view, which replaced content that failed. If it fails
    /// too, its failure goes on to the next boundary up.
    Caught(Html),
    /// A failure the handler gave back, which goes on to the next boundary
    /// up.
    Passed(Error),
    /// Between states.
    Empty,
}

impl Catch {
    fn poll(&mut self, cx: &mut Context<'_>) -> bool {
        match &mut self.state {
            CatchState::Content(html, _) | CatchState::Caught(html) => html.poll_holes(cx),
            CatchState::Passed(_) | CatchState::Empty => true,
        }
    }

    fn is_done(&self) -> bool {
        match &self.state {
            CatchState::Content(html, _) | CatchState::Caught(html) => html.holes_done(),
            CatchState::Passed(_) | CatchState::Empty => true,
        }
    }

    /// Hands the content's first failure to the handler, once the content
    /// has finished, after the boundaries inside it have caught theirs.
    /// `true` if anything changed, here or inside.
    fn catch(&mut self) -> bool {
        match &mut self.state {
            CatchState::Content(html, _) => {
                let changed = html.catch();
                if !html.holes_done() {
                    return changed;
                }
                let Some(error) = html.take_first_failure() else {
                    return changed;
                };
                let CatchState::Content(_, mut handler) =
                    std::mem::replace(&mut self.state, CatchState::Empty)
                else {
                    unreachable!("matched above");
                };
                self.state = match handler(error) {
                    Ok(view) => {
                        let mut html = Html::new();
                        view.render(&mut html);
                        CatchState::Caught(html)
                    }
                    Err(error) => CatchState::Passed(error),
                };
                true
            }
            CatchState::Caught(html) => html.catch(),
            CatchState::Passed(_) | CatchState::Empty => false,
        }
    }

    fn take_first_failure(&mut self) -> Option<Error> {
        match &mut self.state {
            CatchState::Content(html, _) | CatchState::Caught(html) => html.take_first_failure(),
            CatchState::Passed(_) => match std::mem::replace(&mut self.state, CatchState::Empty) {
                CatchState::Passed(error) => Some(error),
                _ => unreachable!("matched above"),
            },
            CatchState::Empty => None,
        }
    }

    fn stitch_into(self, out: &mut Html, pending: &mut Pending) {
        match self.state {
            // Its content may fail later, in the Suspense boundaries still
            // pending in it, so it's marked as a region that its handler can
            // replace. A region with nothing pending in it can't, and isn't.
            CatchState::Content(html, handler) => {
                let start = out.buf.len();
                let boundaries = pending.next_id;
                let region = pending.open_region(self.status, handler);
                html.stitch_into(out, pending);
                pending.close_region(region);
                if pending.next_id == boundaries {
                    pending.discard_region(region);
                } else {
                    out.insert_raw(start, &stream::region_start(region));
                    out.raw(&stream::region_end(region));
                }
            }
            CatchState::Caught(html) => {
                out.caught.get_or_insert(self.status);
                html.stitch_into(out, pending);
            }
            CatchState::Passed(error) => out.fail(error),
            CatchState::Empty => {}
        }
    }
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

    /// Polls the hole until it and every hole inside it outside Suspense
    /// content are filled, and every Error boundary among them has handled
    /// its content's failure. `true` once that's so.
    fn poll_caught(&self, cx: &mut Context<'_>) -> bool {
        loop {
            if !self.poll(cx) {
                return false;
            }
            // A handler's view may have async parts of its own to poll.
            if !self.catch() {
                return true;
            }
        }
    }

    /// [`Html::catch`] for the hole's markup, once it's ready.
    fn catch(&self) -> bool {
        match &mut *self.lock() {
            State::Ready(html) => html.catch(),
            State::Pending(_) | State::Taken => false,
        }
    }

    /// [`Html::take_first_failure`] for the hole's markup, once it's ready.
    fn take_first_failure(&self) -> Option<Error> {
        match &mut *self.lock() {
            State::Ready(html) => html.take_first_failure(),
            State::Pending(_) | State::Taken => None,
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

    /// Leaves a catch boundary here, around `content`.
    pub(crate) fn place_catch(&mut self, status: u16, content: Html, handler: Handler) {
        self.holes.push((
            self.buf.len(),
            Slot::Catch(Catch {
                status,
                state: CatchState::Content(content, handler),
            }),
        ));
    }

    /// Appends `other`'s markup, with its holes, insertion points and
    /// failure, as though it had been written here.
    pub(crate) fn append(&mut self, mut other: Html) {
        let base = self.buf.len();
        let holes = self.holes.len();
        if let Some(p) = other.head_end {
            self.head_end = Some(base + p);
        }
        if let Some(p) = other.body_end {
            self.body_end = Some(base + p);
        }
        self.buf.push_str(&other.buf);
        if let Some((before, error)) = other.failure.take()
            && self.failure.is_none()
        {
            self.failure = Some((holes + before, error));
        }
        self.caught = self.caught.or(other.caught);
        self.holes
            .extend(other.holes.into_iter().map(|(at, slot)| (base + at, slot)));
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
                Slot::Catch(catch) => done &= catch.poll(cx),
                Slot::Gated(gated) => done &= gated.poll(cx),
            }
        }
        done
    }

    /// Has each Error boundary in this markup, outside Suspense content that
    /// hasn't finished, handle its content's first failure, once that
    /// content has finished. Boundaries inside others go first, so a failure
    /// they catch never reaches the ones around them. `true` if any
    /// boundary changed, which may leave new holes to poll.
    fn catch(&mut self) -> bool {
        let mut changed = false;
        for (_, slot) in &mut self.holes {
            changed |= match slot {
                Slot::Hole(hole) => hole.catch(),
                // As `stitch_into` decides: content that has finished is
                // written in place, and its failures are part of this markup.
                Slot::Boundary(boundary) if boundary.content.is_done() => boundary.content.catch(),
                Slot::Boundary(boundary) => boundary.fallback.catch(),
                Slot::Catch(catch) => catch.catch(),
                Slot::Gated(gated) => gated.catch(),
            };
        }
        changed
    }

    /// Takes out the first failure in this markup in document order, as
    /// `stitch_into` would place it, for an Error boundary around it.
    fn take_first_failure(&mut self) -> Option<Error> {
        let before = self.failure.as_ref().map(|(before, _)| *before);
        for (i, (_, slot)) in self.holes.iter_mut().enumerate() {
            if before.is_some_and(|before| before <= i) {
                break;
            }
            let failure = match slot {
                Slot::Hole(hole) => hole.take_first_failure(),
                Slot::Boundary(boundary) if boundary.content.is_done() => {
                    boundary.content.take_first_failure()
                }
                Slot::Boundary(boundary) => boundary.fallback.take_first_failure(),
                Slot::Catch(catch) => catch.take_first_failure(),
                Slot::Gated(gated) => gated.take_first_failure(),
            };
            if failure.is_some() {
                return failure;
            }
        }
        self.failure.take().map(|(_, error)| error)
    }

    /// Whether every hole in this markup outside Suspense content is filled.
    fn holes_done(&self) -> bool {
        self.holes.iter().all(|(_, slot)| match slot {
            Slot::Hole(hole) => hole.is_done(),
            Slot::Boundary(boundary) => boundary.fallback.holes_done(),
            Slot::Catch(catch) => catch.is_done(),
            Slot::Gated(gated) => gated.is_done(),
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
                Slot::Catch(catch) => catch.stitch_into(out, pending),
                Slot::Gated(gated) => gated.stitch_into(out, pending),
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
        out.caught = out.caught.or(self.caught);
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

/// A catch boundary around `children`, which an Error boundary and a
/// not-found boundary are: if anything in them fails, the first failure in
/// document order goes to `handler`, and the view it returns replaces them.
/// A failure the handler gives back, or one its view fails with, goes on to
/// the boundary around this one.
///
/// It catches a failure once the children have finished, outside the
/// Suspense boundaries in them that are still loading: before the Shell is
/// sent if it's in the Shell, and before its Suspense boundary's content is
/// sent if it's in that content. A failure in content that finishes after
/// that is a Late outcome: if this boundary handles it, what `handler`
/// returns replaces the boundary's whole region in the browser
/// ([`Chunk::Caught`]).
///
/// When it catches one, the markup it's in records `status`
/// ([`Html::caught_status`]): what a Shell showing the handler's view
/// answers.
pub fn catch_boundary(status: u16, handler: Handler, children: Children) -> impl View {
    ViewFn(move |out: &mut Html| {
        let mut content = Html::new();
        children.render(&mut content);
        out.place_catch(status, content, handler);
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
    gates: Vec<Gate>,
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

    /// Starts rendering `view` now behind `gate`, a future that starts now
    /// too, and returns the [`Children`] that place its markup.
    ///
    /// The Shell waits for `gate`, wherever the view is placed, even inside
    /// Suspense content. If `gate` fails, its failure takes the view's place,
    /// as though the view had failed with it, and the view is dropped:
    /// nothing waits for the rest of it.
    pub fn start_gated(
        &mut self,
        gate: impl Future<Output = Result<(), Error>> + Send + 'static,
        view: impl View,
    ) -> Children {
        let gate = Gate(Arc::new(Mutex::new(GateState::Pending(Box::pin(gate)))));
        self.gates.push(gate.clone());
        let mut content = Html::new();
        view.render(&mut content);
        let mut html = Html::new();
        html.holes.push((
            0,
            Slot::Gated(Gated {
                gate,
                content: Some(content),
            }),
        ));
        let hole = Hole::new(State::Ready(html));
        self.parts.push(hole.clone());
        AnyView::new(ViewFn(move |out: &mut Html| out.place(hole)))
    }

    /// Waits until the Shell is ready (every part outside Suspense content
    /// has rendered, and every gate has finished) and returns it: `root`'s
    /// markup in document order, with the Suspense boundaries that haven't
    /// finished left [`Pending`].
    pub fn finish(self, root: impl View) -> impl Future<Output = Shell> + Send {
        let mut html = Html::new();
        root.render(&mut html);
        Finish {
            html: Some(html),
            parts: self.parts,
            gates: self.gates,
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
    /// Waited for wherever their parts are.
    gates: Vec<Gate>,
}

impl Future for Finish {
    type Output = Shell;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Shell> {
        let this = &mut *self;
        let html = this.html.as_mut().expect("polled after it finished");
        loop {
            let mut done = true;
            for gate in &this.gates {
                done &= gate.poll(cx).is_some();
            }
            done &= html.poll_holes(cx);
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
            // Error boundaries in the Shell handle their failures before it's
            // stitched. A handler's view may have async parts of its own.
            if !html.catch() {
                break;
            }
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
/// around them was written, and the regions around them that a Late outcome
/// can replace. Polling it drives their content on, and gives back each
/// boundary's content once it finishes, or what a Late outcome replaces.
#[derive(Default)]
pub struct Pending {
    /// Each boundary's content, in the order they were written.
    boundaries: Vec<Waiting>,
    /// The regions still standing that pending boundaries are in.
    regions: Vec<Region>,
    /// What the regions that caught a Late outcome render in their place,
    /// until it's ready to send.
    replacing: Vec<Replacing>,
    next_id: usize,
    next_region: usize,
    /// The region the markup being stitched is in.
    current: Option<usize>,
}

/// A pending Suspense boundary.
struct Waiting {
    /// Its ID, as its markers in the markup carry it.
    id: usize,
    /// The innermost region it's in.
    region: Option<usize>,
    content: Hole,
}

/// A catch boundary's region, which still holds pending content.
struct Region {
    /// Its ID, as its markers in the markup carry it.
    id: usize,
    /// The innermost region it's in.
    parent: Option<usize>,
    /// The status a Shell showing its handler's view would have answered.
    status: u16,
    // In a mutex only so that `Pending` is `Sync`, as the body is: only
    // `&mut Pending` ever reaches it.
    handler: Mutex<Handler>,
}

/// What a region renders in its place, once its handler has caught a Late
/// outcome.
struct Replacing {
    region: usize,
    status: u16,
    /// The region it goes in.
    parent: Option<usize>,
    view: Hole,
}

/// What [`Pending::poll_next`] found ready.
enum Done {
    /// A boundary's content, with the boundary's ID.
    Content(usize),
    /// A region's replacement, with the region's ID and status.
    Caught(usize, u16),
}

/// What [`Pending::poll_next`] gives back.
#[derive(Debug)]
pub enum Chunk {
    /// Boundary `id`'s content, which has finished, to put in place of its
    /// fallback.
    Content {
        /// The boundary's ID.
        id: usize,
        /// Its markup.
        html: Html,
    },
    /// What the boundary of region `id` rendered for a Late outcome it
    /// caught, to put in place of the region.
    Caught {
        /// The region's ID.
        id: usize,
        /// The status a Shell showing it would have answered: 500 for an
        /// Error boundary, 404 for a not-found boundary.
        status: u16,
        /// Its markup.
        html: Html,
    },
    /// A Late outcome that no region caught. Nothing is left pending.
    Uncaught(Error),
}

impl Pending {
    /// Whether nothing is left to come.
    pub fn is_empty(&self) -> bool {
        self.boundaries.is_empty() && self.replacing.is_empty()
    }

    fn add(&mut self, content: Hole) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        self.boundaries.push(Waiting {
            id,
            region: self.current,
            content,
        });
        id
    }

    /// Starts a region, which the markup stitched until
    /// [`close_region`](Pending::close_region) is in.
    fn open_region(&mut self, status: u16, handler: Handler) -> usize {
        let id = self.next_region;
        self.next_region += 1;
        self.regions.push(Region {
            id,
            parent: self.current,
            status,
            handler: Mutex::new(handler),
        });
        self.current = Some(id);
        id
    }

    /// Ends region `id`: the markup stitched next is in the one around it.
    fn close_region(&mut self, id: usize) {
        self.current = self
            .regions
            .iter()
            .find(|region| region.id == id)
            .and_then(|region| region.parent);
    }

    /// Forgets region `id`, which has nothing pending in it.
    fn discard_region(&mut self, id: usize) {
        self.regions.retain(|region| region.id != id);
    }

    /// Whether markup in `region` is inside region `outer`.
    fn is_within(&self, mut region: Option<usize>, outer: usize) -> bool {
        while let Some(id) = region {
            if id == outer {
                return true;
            }
            region = self
                .regions
                .iter()
                .find(|region| region.id == id)
                .and_then(|region| region.parent);
        }
        false
    }

    /// Polls every pending boundary's content, and every region's
    /// replacement, and returns the first that's ready: a boundary's
    /// content once it has finished, outside its own nested boundaries, or
    /// what replaces a region. Nested boundaries that haven't finished are
    /// written as their fallbacks between markers and become pending in
    /// turn, after it. A boundary whose content fails is never sent: its
    /// failure goes to the regions around it as a Late outcome. `None` once
    /// nothing is left.
    pub fn poll_next(&mut self, cx: &mut Context<'_>) -> Poll<Option<Chunk>> {
        loop {
            if self.is_empty() {
                return Poll::Ready(None);
            }
            // Poll them all, so that each makes progress, then hand back the
            // first that is ready. The others are found on the next call.
            let mut replaced = None;
            for (i, r) in self.replacing.iter().enumerate() {
                if r.view.poll_caught(cx) && replaced.is_none() {
                    replaced = Some(i);
                }
            }
            let mut finished = None;
            for (i, waiting) in self.boundaries.iter().enumerate() {
                if waiting.content.poll_caught(cx) && finished.is_none() {
                    finished = Some(i);
                }
            }
            // What's ready, the region it goes in, and what it's for.
            let (hole, region, done) = if let Some(i) = replaced {
                let r = self.replacing.remove(i);
                (r.view, r.parent, Done::Caught(r.region, r.status))
            } else if let Some(i) = finished {
                let w = self.boundaries.remove(i);
                (w.content, w.region, Done::Content(w.id))
            } else {
                return Poll::Pending;
            };
            // A boundary's content, or a boundary file's view, that failed
            // passes its failure on to the regions around it.
            if let Some(error) = hole.take_first_failure() {
                drop(hole);
                match self.late(error, region) {
                    Some(uncaught) => return Poll::Ready(Some(uncaught)),
                    // A region caught it, and its replacement is to render.
                    None => continue,
                }
            }
            let saved = std::mem::replace(&mut self.current, region);
            let mut out = Html::new();
            hole.take().stitch_into(&mut out, self);
            self.current = saved;
            return Poll::Ready(Some(match done {
                Done::Content(id) => Chunk::Content { id, html: out },
                Done::Caught(id, status) => Chunk::Caught {
                    id,
                    status,
                    html: out,
                },
            }));
        }
    }

    /// Hands a Late outcome, `error`, to the regions around markup in
    /// `region`, from the innermost out. The first whose handler handles it
    /// starts rendering its replacement, and everything pending inside it is
    /// dropped. If none does, everything pending is dropped, and the outcome
    /// comes back for the root.
    fn late(&mut self, mut error: Error, mut region: Option<usize>) -> Option<Chunk> {
        while let Some(id) = region {
            let i = self
                .regions
                .iter()
                .position(|r| r.id == id)
                .expect("a region with pending markup in it is still standing");
            let handler = self.regions[i]
                .handler
                .get_mut()
                .unwrap_or_else(|e| e.into_inner());
            match handler(error) {
                Ok(view) => {
                    self.drop_inside(id);
                    let i = self.regions.iter().position(|r| r.id == id).unwrap();
                    let caught = self.regions.remove(i);
                    let mut html = Html::new();
                    view.render(&mut html);
                    self.replacing.push(Replacing {
                        region: id,
                        status: caught.status,
                        parent: caught.parent,
                        view: Hole::new(State::Ready(html)),
                    });
                    return None;
                }
                Err(passed) => {
                    error = passed;
                    region = self.regions[i].parent;
                }
            }
        }
        *self = Pending {
            next_id: self.next_id,
            next_region: self.next_region,
            ..Pending::default()
        };
        Some(Chunk::Uncaught(error))
    }

    /// Drops everything pending inside region `id`, the regions in it
    /// included, as its replacement makes them moot.
    fn drop_inside(&mut self, id: usize) {
        let inside = |pending: &Self, region: Option<usize>| {
            region != Some(id) && pending.is_within(region, id)
        };
        let boundaries: Vec<bool> = (self.boundaries.iter())
            .map(|w| w.region == Some(id) || inside(self, w.region))
            .collect();
        let replacing: Vec<bool> = (self.replacing.iter())
            .map(|r| r.parent == Some(id) || inside(self, r.parent))
            .collect();
        let regions: Vec<bool> = (self.regions.iter())
            .map(|r| inside(self, Some(r.id)))
            .collect();
        let mut dropped = boundaries.into_iter();
        self.boundaries.retain(|_| !dropped.next().unwrap());
        let mut dropped = replacing.into_iter();
        self.replacing.retain(|_| !dropped.next().unwrap());
        let mut dropped = regions.into_iter();
        self.regions.retain(|_| !dropped.next().unwrap());
    }
}

impl std::fmt::Debug for Pending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pending")
            .field("boundaries", &self.boundaries.len())
            .field("regions", &self.regions.len())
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
        let Poll::Ready(Some(Chunk::Content { id: 0, html })) = pending.poll_next(&mut cx) else {
            panic!("boundary 0 should have finished");
        };
        assert_eq!(html.as_str(), "A");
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
