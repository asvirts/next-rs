//! Each request runs in a `request` span, target `next`, that stays open
//! until its body's last chunk is sent, with a `middleware`, `render` or
//! `route_handler` span inside it for the work it does.
//!
//! On its own in this binary, and in one test: `tracing` caches whether a
//! span has a subscriber across threads, so a test on another thread with
//! none could hide this one's spans.

mod common;

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::Frames;
use http::Request;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Subscriber, subscriber};
use tracing_subscriber::Registry;
use tracing_subscriber::layer::{Context, Layer, SubscriberExt as _};
use tracing_subscriber::registry::LookupSpan;

#[test]
fn requests_run_in_spans() {
    let spans = Spans::default();
    let _subscriber = subscriber::set_default(Registry::default().with(spans.clone()));
    let app = next_test::app!();

    // A page: `request` > `middleware`, then `request` > `render`.
    assert_eq!(common::get(&app, "/posts/3").status(), 500);
    let [request, middleware, render] = spans.take();
    assert_eq!(request.name, "request");
    assert_eq!(request.parent, None);
    assert_eq!(request.field("http.request.method"), "GET");
    assert_eq!(request.field("url.path"), "/posts/3");
    assert_eq!(request.field("http.route"), "/posts/[id]");
    assert_eq!(request.field("http.response.status_code"), "500");
    assert_eq!(middleware.name, "middleware");
    assert_eq!(middleware.parent, Some(0));
    assert_eq!(middleware.field("next.route"), "/posts/[id]");
    assert_eq!(render.name, "render");
    assert_eq!(render.parent, Some(0));
    assert_eq!(render.field("next.route"), "/posts/[id]");
    assert!(request.closed && middleware.closed && render.closed);

    // A route handler: `request` > `route_handler`.
    assert_eq!(common::get(&app, "/api/5").status(), 500);
    let [request, _middleware, handler] = spans.take();
    assert_eq!(request.field("http.route"), "/api/[id]");
    assert_eq!(request.field("http.response.status_code"), "500");
    assert_eq!(handler.name, "route_handler");
    assert_eq!(handler.parent, Some(0));
    assert_eq!(handler.field("next.route"), "/api/[id]");

    // The `request` span stays open until the last chunk is sent.
    let mut res = Frames::open(&app, Request::get("/late").body(()).unwrap());
    assert!(res.next().is_some_and(|frame| frame.is_some()), "the Shell");
    assert_eq!(res.next(), None, "the Suspense content waits on the Clock");
    let open = spans.snapshot();
    assert_eq!(open[0].name, "request");
    assert_eq!(open[0].field("http.response.status_code"), "200");
    assert!(!open[0].closed, "{open:#?}");
    app.clock().advance(Duration::from_millis(50));
    res.read_to_end();
    let done = spans.snapshot();
    assert!(done[0].closed, "{done:#?}");
    drop(res);
    spans.take::<3>();
}

/// A span the test's subscriber saw.
#[derive(Debug, Clone)]
struct Span {
    name: &'static str,
    /// The index of the nearest `next` span it's inside.
    parent: Option<usize>,
    fields: BTreeMap<String, String>,
    closed: bool,
}

impl Span {
    fn field(&self, name: &str) -> &str {
        self.fields
            .get(name)
            .unwrap_or_else(|| panic!("{} has no {name}: {self:#?}", self.name))
    }
}

/// A `tracing` layer that records the spans with target `next`, in the
/// order they're opened.
#[derive(Clone, Default)]
struct Spans(Arc<Mutex<Vec<Span>>>);

impl Spans {
    fn snapshot(&self) -> Vec<Span> {
        self.0.lock().unwrap().clone()
    }

    /// The `N` spans recorded since the last call, all of them closed.
    fn take<const N: usize>(&self) -> [Span; N] {
        let spans = std::mem::take(&mut *self.0.lock().unwrap());
        assert!(spans.iter().all(|span| span.closed), "{spans:#?}");
        spans
            .try_into()
            .unwrap_or_else(|spans: Vec<Span>| panic!("expected {N} spans: {spans:#?}"))
    }
}

/// Where a span is in [`Spans`]: the index it was opened at, counted from
/// the last [`Spans::take`].
struct Index(usize);

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for Spans {
    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        if attrs.metadata().target() != "next" {
            return;
        }
        let span = ctx.span(id).expect("a new span");
        let parent = span
            .scope()
            .skip(1)
            .find_map(|parent| parent.extensions().get::<Index>().map(|index| index.0));
        let mut fields = BTreeMap::new();
        attrs.record(&mut Fields(&mut fields));
        let mut spans = self.0.lock().unwrap();
        span.extensions_mut().insert(Index(spans.len()));
        spans.push(Span {
            name: attrs.metadata().name(),
            parent,
            fields,
            closed: false,
        });
    }

    fn on_record(&self, id: &Id, values: &Record<'_>, ctx: Context<'_, S>) {
        let span = ctx.span(id).expect("a recorded span");
        if let Some(Index(index)) = span.extensions().get::<Index>() {
            values.record(&mut Fields(&mut self.0.lock().unwrap()[*index].fields));
        }
    }

    fn on_close(&self, id: Id, ctx: Context<'_, S>) {
        let span = ctx.span(&id).expect("a closed span");
        if let Some(Index(index)) = span.extensions().get::<Index>()
            && let Some(span) = self.0.lock().unwrap().get_mut(*index)
        {
            span.closed = true;
        }
    }
}

/// Writes a span's fields as text.
struct Fields<'a>(&'a mut BTreeMap<String, String>);

impl Visit for Fields<'_> {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.0.insert(field.name().to_owned(), value.to_owned());
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.0.insert(field.name().to_owned(), format!("{value:?}"));
    }
}
