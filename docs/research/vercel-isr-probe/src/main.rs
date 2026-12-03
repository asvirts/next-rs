//! Throwaway probe for asvirts/next-rs#15: does Vercel ISR work with a Rust
//! (`runtime: "executable"`) prerender function, do `Vercel-Cache-Tag` headers
//! tag the ISR entry, and does streamed HTML pass through unbuffered?
//!
//! One binary serves every route; the Build Output API decides which paths are
//! prerenders (see build.sh).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use futures_util::stream;
use http_body_util::StreamBody;
use hyper::body::Frame;
use vercel_runtime::{run, service_fn, AppState, Error, Request, Response, ResponseBody};

static START: OnceLock<(Instant, u128, String)> = OnceLock::new();
static SERVED: AtomicU64 = AtomicU64::new(0);
static IN_FLIGHT: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis()
}

fn instance() -> &'static (Instant, u128, String) {
    START.get_or_init(|| {
        let started = now_ms();
        // Cheap unique-enough instance id: start time + pid.
        (Instant::now(), started, format!("{:x}-{}", started, std::process::id()))
    })
}

/// A one-line fingerprint of the render: when, which instance, which render.
fn stamp(req: &Request, n: u64, in_flight: u64) -> String {
    let (since, started, id) = instance();
    let h = |k: &str| {
        req.headers()
            .get(k)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("-")
            .to_owned()
    };
    format!(
        "rendered_at_ms={} instance={} instance_started_ms={} uptime_ms={} render_no={} in_flight={} path={} matched={} revalidate_hdr={}",
        now_ms(),
        id,
        started,
        since.elapsed().as_millis(),
        n,
        in_flight,
        req.uri(),
        h("x-matched-path"),
        if req.headers().contains_key("x-prerender-revalidate") { "present" } else { "absent" },
    )
}

fn html(body: String, extra: &[(&str, &str)]) -> Response<ResponseBody> {
    let mut b = Response::builder().header("content-type", "text/html; charset=utf-8");
    for (k, v) in extra {
        b = b.header(*k, *v);
    }
    b.body(ResponseBody::from(body)).unwrap()
}

/// Streams `chunks` pieces of HTML, `gap_ms` apart, each carrying its own
/// server-side timestamp so the client can compare send time to receive time.
fn streamed(head: String, chunks: u64, gap_ms: u64, extra: &[(&str, &str)]) -> Response<ResponseBody> {
    let first = Bytes::from(format!(
        "<!doctype html><html><body><pre>\n{head}\nchunk 0 sent_at_ms={}\n{}\n",
        now_ms(),
        // Pad past any small-write coalescing threshold.
        " ".repeat(2048)
    ));
    let rest = stream::unfold(1u64, move |i| async move {
        if i > chunks {
            return None;
        }
        tokio::time::sleep(Duration::from_millis(gap_ms)).await;
        let tail = if i == chunks { "</pre></body></html>\n" } else { "" };
        let s = format!("chunk {i} sent_at_ms={}\n{tail}", now_ms());
        Some((Ok::<_, Error>(Frame::data(Bytes::from(s))), i + 1))
    });
    let body = stream::once(async move { Ok::<_, Error>(Frame::data(first)) });
    let all = futures_util::StreamExt::chain(body, rest);
    let mut b = Response::builder().header("content-type", "text/html; charset=utf-8");
    for (k, v) in extra {
        b = b.header(*k, *v);
    }
    b.body(ResponseBody::from(StreamBody::new(all))).unwrap()
}

const INDEX: &str = r#"<!doctype html><meta charset=utf-8><title>next.rs ISR probe</title>
<style>body{font:15px/1.5 system-ui;max-width:46rem;margin:2rem auto;padding:0 1rem}code{background:#eee;padding:0 .2em}</style>
<h1>next.rs ISR probe</h1>
<p>Throwaway probe for <a href="https://github.com/asvirts/next-rs/issues/15">Verify ISR and cache tags with a Rust function on Vercel</a>.
One Rust binary (<code>vercel_runtime</code> 2.4) serves every route; each page prints when and by which instance it was rendered,
so reload and watch <code>rendered_at_ms</code> and the <code>x-vercel-cache</code> response header.</p>
<ul>
<li><a href="/isr-time">/isr-time</a>: ISR prerender, <code>expiration: 30</code>. Stale after 30s, regenerated in the background.</li>
<li><a href="/isr-demand">/isr-demand</a>: ISR prerender, <code>expiration: false</code>. Changes only on <code>x-prerender-revalidate</code>.</li>
<li><a href="/isr-tag">/isr-tag</a>: ISR prerender, <code>expiration: false</code>, sends <code>Vercel-Cache-Tag: probe-tag</code>. Changes only on a tag purge.</li>
<li><a href="/isr-stream">/isr-stream</a>: ISR prerender whose function streams its HTML.</li>
<li><a href="/cdn-tag">/cdn-tag</a>: control, no ISR: <code>Vercel-CDN-Cache-Control: max-age=3600</code> + <code>Vercel-Cache-Tag: probe-cdn</code>.</li>
<li><a href="/stream">/stream</a>: dynamic, 5 chunks 1s apart. Should paint progressively.</li>
<li><a href="/slow">/slow</a>: dynamic, holds 2s. Open several at once to see whether one instance takes them concurrently.</li>
</ul>"#;

async fn handler(req: Request, _state: AppState) -> Result<Response<ResponseBody>, Error> {
    let n = SERVED.fetch_add(1, Ordering::SeqCst) + 1;
    let in_flight = IN_FLIGHT.fetch_add(1, Ordering::SeqCst) + 1;
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            IN_FLIGHT.fetch_sub(1, Ordering::SeqCst);
        }
    }
    let _g = Guard;

    let s = stamp(&req, n, in_flight);
    eprintln!("probe {s}");
    let path = req.uri().path().to_owned();
    let tag = |t: &'static str| [("vercel-cache-tag", t)];

    Ok(match path.as_str() {
        // ISR, time-based: expiration 30s (prerender-config).
        "/isr-time" => html(format!("<pre>isr-time\n{s}</pre>"), &tag("probe-time")),
        // ISR, on-demand only: expiration false, bypassToken.
        "/isr-demand" => html(format!("<pre>isr-demand\n{s}</pre>"), &tag("probe-demand")),
        // ISR, expiration false, purged by tag through the REST API.
        "/isr-tag" => html(format!("<pre>isr-tag\n{s}</pre>"), &tag("probe-tag")),
        // ISR whose function streams: is the entry cached whole?
        "/isr-stream" => streamed(format!("isr-stream\n{s}"), 3, 500, &tag("probe-isr-stream")),
        // Control: plain CDN cache via headers, tagged, no ISR.
        "/cdn-tag" => html(
            format!("<pre>cdn-tag\n{s}</pre>"),
            &[
                ("vercel-cache-tag", "probe-cdn"),
                ("vercel-cdn-cache-control", "max-age=3600"),
                ("cache-control", "public, max-age=0, must-revalidate"),
            ],
        ),
        // Dynamic streaming: 5 chunks, 1s apart.
        "/stream" => streamed(format!("stream\n{s}"), 5, 1000, &[("cache-control", "no-store")]),
        // Concurrency/cold start: hold the request open.
        "/slow" => {
            tokio::time::sleep(Duration::from_millis(2000)).await;
            let peak = IN_FLIGHT.load(Ordering::SeqCst);
            html(format!("<pre>slow\n{s}\nin_flight_at_end={peak}</pre>"), &[("cache-control", "no-store")])
        }
        "/" => html(format!("{INDEX}<hr><pre>{s}</pre>"), &[("cache-control", "no-store")]),
        _ => html(format!("<pre>info\n{s}</pre>"), &[("cache-control", "no-store")]),
    })
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    instance();
    run(service_fn(handler)).await
}
