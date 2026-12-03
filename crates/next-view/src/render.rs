//! Async views and the render that runs them concurrently.
//!
//! An async part of a page (an async page, layout or component) renders as a
//! hole in the [`Html`]: a place in the markup that its future fills once it
//! completes. A [`Render`] polls every hole of a page together inside the one
//! request future, with no spawning, then stitches the markup together in
//! document order however the holes finished.
//!
//! The page and its layouts each start as their own part, so that every
//! layout and the page run at once; a layout's `Children` is a hole that the
//! part below it fills.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll};

use crate::{AnyView, Children, Html, View, ViewFn};

type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// A place in the markup that a future fills. Clones share it, so a layout's
/// `Children` and the [`Render`] that drives the page below it see one hole.
#[derive(Clone)]
pub(crate) struct Hole(Arc<Mutex<State>>);

enum State {
    /// Still running.
    Pending(BoxFuture<Html>),
    /// Rendered, though the markup may have holes of its own.
    Ready(Html),
    /// Stitched into the document.
    Taken,
}

impl Hole {
    fn new(state: State) -> Self {
        Self(Arc::new(Mutex::new(state)))
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // Polling a part's future can panic, but never with the state half
        // written: it's replaced only once the future has returned.
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Polls the hole and every hole inside it. `true` once all are filled.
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

    /// The hole's markup, once it and every hole inside it are filled.
    fn take(&self) -> Html {
        match std::mem::replace(&mut *self.lock(), State::Taken) {
            State::Ready(html) => html,
            State::Pending(_) => unreachable!("a hole is taken only once the render has finished"),
            State::Taken => unreachable!("a hole is placed in the document once"),
        }
    }
}

impl Html {
    /// Leaves a hole here that `hole`'s markup fills once it's ready.
    pub(crate) fn place(&mut self, hole: Hole) {
        self.holes.push((self.buf.len(), hole));
    }

    /// Polls every hole in this markup. `true` once all are filled.
    fn poll_holes(&mut self, cx: &mut Context<'_>) -> bool {
        // Every hole is polled on every wake, whichever woke: simple, and the
        // parts of one page are few. Streaming can poll only the woken ones.
        let mut done = true;
        for (_, hole) in &self.holes {
            done &= hole.poll(cx);
        }
        done
    }

    /// Appends this markup to `out` with every hole filled in, keeping the
    /// framework's insertion points at the last `</head>` and `</body>`
    /// written as markup, and the first failure in document order.
    fn stitch_into(mut self, out: &mut Html) {
        let holes = std::mem::take(&mut self.holes);
        let mut failure = self.failure.take();
        let mut from = 0;
        for (i, (at, hole)) in holes.into_iter().enumerate() {
            self.copy_into(from..at, out);
            if failure.as_ref().is_some_and(|(before, _)| *before <= i) {
                out.fail(failure.take().unwrap().1);
            }
            hole.take().stitch_into(out);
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

    /// Waits until every part has rendered and returns `root`'s markup, which
    /// holds them, in document order.
    pub fn finish(self, root: impl View) -> impl Future<Output = Html> + Send {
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
    type Output = Html;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Html> {
        let this = &mut *self;
        let html = this.html.as_mut().expect("polled after it finished");
        let mut done = html.poll_holes(cx);
        for part in &this.parts {
            done &= part.poll(cx);
        }
        if !done {
            return Poll::Pending;
        }
        let mut out = Html::new();
        this.html.take().unwrap().stitch_into(&mut out);
        Poll::Ready(out)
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
        let mut html = block_on(parts.finish(ViewFn(move |out: &mut Html| {
            out.raw("<!DOCTYPE html>");
            layout.render(out);
        })));
        html.insert_at_head_end("<link>");
        html.insert_at_body_end("<script></script>");
        assert_eq!(
            html.as_str(),
            "<!DOCTYPE html><html><head><link></head><body><main></main>\
             <script></script></body></html>"
        );
    }
}
