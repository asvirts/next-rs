//! The markup a streamed document is made of, in one place: the markers
//! around a pending Suspense boundary's fallback and around a boundary
//! region in the Shell, the chunks that later carry a boundary's content or
//! a Late outcome, and the inline script that applies them.
//!
//! A pending boundary is written in the Shell as
//!
//! ```html
//! <template id="next-b-0"></template>…fallback…<!--/next-b-0-->
//! ```
//!
//! and its content follows, once it finishes, as an inert template and a
//! call to the swap function:
//!
//! ```html
//! <template id="next-c-0">…content…</template><script>__next_s(0)</script>
//! ```
//!
//! A boundary nested in another's content has its markers in that content,
//! so its chunk always comes after the chunk that carries them. If it has
//! finished by then, it's in that content already and has no chunk.
//!
//! An Error boundary or a not-found, forbidden or unauthorized boundary
//! whose region still holds pending content when it's sent is marked the
//! same way, as a region:
//!
//! ```html
//! <template id="next-r-0"></template>…region…<!--/next-r-0-->
//! ```
//!
//! A Late outcome that boundary catches replaces the whole region, markers
//! included, with what its Route file renders. One that reaches the root
//! replaces the contents of `body`, and the head stays. NotFound, Forbidden
//! and Unauthorized bring a `noindex` tag, which goes into the head:
//!
//! ```html
//! <meta name="robots" content="noindex"><template id="next-o-0">…</template><script>__next_r(0)</script>
//! <template id="next-o-body">…</template><script>__next_body()</script>
//! ```
//!
//! A late Redirect is a meta refresh and a script, so it works with or
//! without JS. It isn't applied to the document; the browser leaves it.
//!
//! The swap function is defined once, at the end of the Shell, and only when
//! something is pending. It batches reveals, at most one batch every 300 ms,
//! so content that finishes close together appears together, as React 19's
//! inline script does. A region's replacement waits in the same queue, so
//! it always finds the region's markers, even when they arrived in a chunk
//! still waiting there. A replacement of the body applies whatever is queued
//! and then replaces everything that has arrived, at once. The server sends
//! each chunk as soon as it's ready; only the browser waits.
//!
//! [`final_document`] applies the same chunks to the markup itself, in the
//! order they arrived, which is how tests see the document a browser ends up
//! with.

/// Keeps search engines from indexing a page that has it.
pub const NOINDEX: &str = r#"<meta name="robots" content="noindex">"#;

/// What the Shell writes before a pending boundary's fallback.
pub fn boundary_start(id: usize) -> String {
    format!("<template id=\"next-b-{id}\"></template>")
}

/// What the Shell writes after a pending boundary's fallback.
pub fn boundary_end(id: usize) -> String {
    format!("<!--/next-b-{id}-->")
}

/// The chunk that carries boundary `id`'s content.
pub fn content_chunk(id: usize, content: &str) -> String {
    format!("<template id=\"next-c-{id}\">{content}{}", content_end(id))
}

fn content_end(id: usize) -> String {
    format!("</template><script>__next_s({id})</script>")
}

/// What the markup writes before a region that may get a Late outcome.
pub fn region_start(id: usize) -> String {
    format!("<template id=\"next-r-{id}\"></template>")
}

/// What the markup writes after a region that may get a Late outcome.
pub fn region_end(id: usize) -> String {
    format!("<!--/next-r-{id}-->")
}

/// The chunk that replaces region `id` with `content`, what the boundary
/// that caught a Late outcome renders, marked `noindex` if it's for
/// NotFound, Forbidden or Unauthorized.
pub fn region_chunk(id: usize, noindex: bool, content: &str) -> String {
    let noindex = if noindex { NOINDEX } else { "" };
    format!(
        "{noindex}<template id=\"next-o-{id}\">{content}{}",
        region_end_chunk(id)
    )
}

fn region_end_chunk(id: usize) -> String {
    format!("</template><script>__next_r({id})</script>")
}

const BODY_CHUNK_START: &str = "<template id=\"next-o-body\">";
const BODY_CHUNK_END: &str = "</template><script>__next_body()</script>";

/// The chunk that replaces the contents of `body` with `content`, for a Late
/// outcome no boundary caught, marked `noindex` if it's for NotFound,
/// Forbidden or Unauthorized.
pub fn body_chunk(noindex: bool, content: &str) -> String {
    let noindex = if noindex { NOINDEX } else { "" };
    format!("{noindex}{BODY_CHUNK_START}{content}{BODY_CHUNK_END}")
}

/// The chunk that sends the browser to `url`, an encoded URL on this site,
/// for a late Redirect: a meta refresh, which works without JS, and a script
/// that replaces the location at once.
pub fn redirect_chunk(url: &str) -> String {
    let mut attr = String::new();
    crate::escape_into(&mut attr, url, true);
    let mut js = String::new();
    for c in url.chars() {
        match c {
            '\\' => js.push_str("\\\\"),
            '"' => js.push_str("\\\""),
            '<' => js.push_str("\\u003c"),
            '\n' => js.push_str("\\n"),
            '\r' => js.push_str("\\r"),
            '\u{2028}' => js.push_str("\\u2028"),
            '\u{2029}' => js.push_str("\\u2029"),
            c => js.push(c),
        }
    }
    format!(
        "<meta http-equiv=\"refresh\" content=\"0;url={attr}\">\
         <script>location.replace(\"{js}\")</script>"
    )
}

/// The script that defines the swap functions, written at the end of the
/// Shell when a boundary is pending.
///
/// `__next_s(n)` queues boundary `n`'s content and `__next_r(n)` region
/// `n`'s replacement. The queue is applied in one batch, no sooner than
/// 300 ms after the last batch (or the Shell): at once if that has passed
/// already, and otherwise together with whatever else arrives in the
/// meantime. For each queued item, in the order they arrived, the batch
/// removes everything from its start marker to its end marker and puts the
/// template's content in its place, so an item queued in the same batch as
/// the one around it finds its markers in place. A region's `noindex` tag,
/// sent just before its template, moves into the head. The template goes
/// either way.
///
/// `__next_body()` applies the queue at once, moves its `noindex` tag into
/// the head, and replaces everything in `body` with its template's content.
pub const SWAP_SCRIPT: &str = "<script>(()=>{let q=[],t=0,l=Date.now();\
const d=document,g=i=>d.getElementById(i),\
h=c=>{const m=c.previousElementSibling;if(m&&m.localName===\"meta\"&&m.name===\"robots\")d.head.append(m)},\
a=([k,n])=>{const s=g(\"next-\"+k+\"-\"+n),c=g((k===\"b\"?\"next-c-\":\"next-o-\")+n);if(!c)return;\
if(s){const e=\"/next-\"+k+\"-\"+n;let x=s.nextSibling;\
while(x&&!(x.nodeType===8&&x.data===e)){const y=x.nextSibling;x.remove();x=y}\
if(x)x.remove();if(k===\"r\")h(c);s.replaceWith(c.content)}c.remove()},\
r=()=>{clearTimeout(t);t=0;l=Date.now();for(const o of q.splice(0))a(o)},\
p=o=>{q.push(o);t||(t=setTimeout(r,Math.max(0,l+300-Date.now())))};\
self.__next_s=n=>p([\"b\",n]);self.__next_r=n=>p([\"r\",n]);\
self.__next_body=()=>{r();const c=g(\"next-o-body\");h(c);d.body.replaceChildren(c.content)}})()</script>";

/// The kinds of chunk [`final_document`] applies.
enum Kind {
    Content(usize),
    Region(usize),
    Body,
}

/// The document a browser ends up with once every chunk in `sent`, a
/// streamed document's markup, has been applied: each boundary's content in
/// place of its fallback, each region a Late outcome replaced in its place
/// and the body a Late outcome replaced in its place, with no swap script or
/// chunks left. A late Redirect's meta refresh and script stay, as they do
/// in the browser until it leaves the page.
///
/// Markup that streamed nothing comes back unchanged.
pub fn final_document(sent: &str) -> String {
    let mut doc = sent.replacen(SWAP_SCRIPT, "", 1);
    // Chunks arrive in the order they're applied in. A boundary or a region
    // nested in another's content has its markers in that content, which is
    // applied before its own chunk arrives.
    while let Some((start, kind)) = next_chunk(&doc) {
        let (open_len, end) = match kind {
            Kind::Content(id) => (format!("next-c-{id}").len(), content_end(id)),
            Kind::Region(id) => (format!("next-o-{id}").len(), region_end_chunk(id)),
            Kind::Body => ("next-o-body".len(), BODY_CHUNK_END.to_owned()),
        };
        let content_from = start + "<template id=\"".len() + open_len + "\">".len();
        let Some(content_len) = doc[content_from..].find(&end) else {
            break;
        };
        let content = doc[content_from..content_from + content_len].to_owned();
        doc.replace_range(start..content_from + content_len + end.len(), "");
        // Only a Late outcome's chunk brings a `noindex` tag.
        let noindex = !matches!(kind, Kind::Content(_)) && doc[..start].ends_with(NOINDEX);
        let start = if noindex {
            doc.replace_range(start - NOINDEX.len()..start, "");
            start - NOINDEX.len()
        } else {
            start
        };

        let (from, to) = match kind {
            Kind::Content(id) => match markers(&doc, &boundary_start(id), &boundary_end(id)) {
                Some(range) => range,
                None => continue,
            },
            Kind::Region(id) => match markers(&doc, &region_start(id), &region_end(id)) {
                Some(range) => range,
                None => {
                    // Nothing to replace: its tag stays where it arrived.
                    if noindex {
                        doc.insert_str(start, NOINDEX);
                    }
                    continue;
                }
            },
            // Everything in `body` that arrived before it.
            Kind::Body => match body_contents_start(&doc) {
                Some(from) if from <= start => (from, start),
                _ => continue,
            },
        };
        doc.replace_range(from..to, &content);
        if noindex {
            let at = doc.find("</head>").unwrap_or(0);
            doc.insert_str(at, NOINDEX);
        }
    }
    doc
}

/// Where the first chunk in `doc` starts, and what kind it is.
fn next_chunk(doc: &str) -> Option<(usize, Kind)> {
    const CONTENT: &str = "<template id=\"next-c-";
    const OUTCOME: &str = "<template id=\"next-o-";
    let content = doc.find(CONTENT);
    let outcome = doc.find(OUTCOME);
    let (start, prefix) = match (content, outcome) {
        (Some(c), Some(o)) if o < c => (o, OUTCOME),
        (Some(c), _) => (c, CONTENT),
        (None, Some(o)) => (o, OUTCOME),
        (None, None) => return None,
    };
    let id_from = start + prefix.len();
    let id = &doc[id_from..id_from + doc[id_from..].find('"')?];
    let kind = match (prefix, id) {
        (OUTCOME, "body") => Kind::Body,
        (OUTCOME, id) => Kind::Region(id.parse().ok()?),
        (_, id) => Kind::Content(id.parse().ok()?),
    };
    Some((start, kind))
}

/// The range from `open` to the end of `close` after it, in `doc`.
fn markers(doc: &str, open: &str, close: &str) -> Option<(usize, usize)> {
    let from = doc.find(open)?;
    let to = from + doc[from..].find(close)? + close.len();
    Some((from, to))
}

/// Where the contents of the first `body` element start in `doc`: just after
/// its start tag.
fn body_contents_start(doc: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(i) = doc[from..].find("<body") {
        let at = from + i + "<body".len();
        match doc[at..].chars().next() {
            Some('>') => return Some(at + 1),
            Some(c) if c.is_ascii_whitespace() || c == '/' => {
                return doc[at..].find('>').map(|end| at + end + 1);
            }
            _ => from = at,
        }
    }
    None
}

/// The contents of the first `body` element in `document`, a whole
/// document's markup, as a Late outcome that reaches the root puts in place
/// of the page's: everything between its start tag and the last `</body>`,
/// or to the end if nothing closes it. `None` if it has no `body`.
pub fn body_contents(document: &str) -> Option<&str> {
    let from = body_contents_start(document)?;
    let to = document[from..]
        .rfind("</body>")
        .map_or(document.len(), |i| from + i);
    Some(&document[from..to])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swaps_each_chunk_in_for_its_fallback_in_arrival_order() {
        let sent = format!(
            "<body><main>{}<p>a…</p>{}{}<p>b…</p>{}</main>{SWAP_SCRIPT}{}{}</body>",
            boundary_start(0),
            boundary_end(0),
            boundary_start(1),
            boundary_end(1),
            content_chunk(1, "<p>b</p>"),
            content_chunk(
                0,
                &format!("<p>a</p>{}x{}", boundary_start(2), boundary_end(2))
            ),
        ) + &content_chunk(2, "<p>c</p>");
        assert_eq!(
            final_document(&sent),
            "<body><main><p>a</p><p>c</p><p>b</p></main></body>"
        );
    }

    #[test]
    fn replaces_a_region_once_the_chunk_that_carries_it_is_in_and_moves_noindex_to_the_head() {
        // Region 0 arrives in boundary 0's content, around boundary 1.
        let sent = format!(
            "<html><head></head><body><main>{}…{}</main>{SWAP_SCRIPT}{}{}</body></html>",
            boundary_start(0),
            boundary_end(0),
            content_chunk(
                0,
                &format!(
                    "<nav>n</nav>{}{}…{}{}",
                    region_start(0),
                    boundary_start(1),
                    boundary_end(1),
                    region_end(0)
                )
            ),
            region_chunk(0, true, "<p>not found</p>"),
        );
        assert_eq!(
            final_document(&sent),
            format!(
                "<html><head>{NOINDEX}</head><body><main><nav>n</nav><p>not found</p></main>\
                 </body></html>"
            )
        );
    }

    #[test]
    fn replaces_what_the_body_holds_when_its_chunk_arrives_and_keeps_what_comes_after() {
        let sent = format!(
            "<html><head><title>t</title></head><body class=\"x\"><main>{}…{}</main>{SWAP_SCRIPT}{}{}<script>dev</script></body></html>",
            boundary_start(0),
            boundary_end(0),
            content_chunk(0, "<p>a</p>"),
            body_chunk(false, "<h1>500</h1>"),
        );
        assert_eq!(
            final_document(&sent),
            "<html><head><title>t</title></head><body class=\"x\"><h1>500</h1>\
             <script>dev</script></body></html>"
        );
    }

    #[test]
    fn a_redirect_escapes_its_url_for_the_attribute_and_the_script() {
        assert_eq!(
            redirect_chunk("/a?b=1&c=\"</script>"),
            "<meta http-equiv=\"refresh\" content=\"0;url=/a?b=1&amp;c=&quot;&lt;/script&gt;\">\
             <script>location.replace(\"/a?b=1&c=\\\"\\u003c/script>\")</script>"
        );
    }

    #[test]
    fn leaves_a_document_that_streamed_nothing_alone() {
        let doc = "<html><body><p>hi</p></body></html>";
        assert_eq!(final_document(doc), doc);
    }
}
