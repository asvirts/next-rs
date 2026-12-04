//! The markup a streamed document is made of, in one place: the markers
//! around a pending Suspense boundary's fallback in the Shell, the chunk that
//! later carries its content, and the inline script that swaps one for the
//! other.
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
//! The swap function is defined once, at the end of the Shell, and only when
//! something is pending. It batches reveals, at most one batch every 300 ms,
//! so content that finishes close together appears together, as React 19's
//! inline script does. The server sends each chunk as soon as it's ready;
//! only the browser waits.
//!
//! [`final_document`] applies the same swaps to the markup itself, which is
//! how tests see the document a browser ends up with.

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
    format!("<template id=\"next-c-{id}\">{content}{}", chunk_end(id))
}

fn chunk_end(id: usize) -> String {
    format!("</template><script>__next_s({id})</script>")
}

/// The script that defines the swap function, written at the end of the
/// Shell when a boundary is pending.
///
/// `__next_s(n)` queues boundary `n`. The queue is revealed in one batch, no
/// sooner than 300 ms after the last batch (or the Shell): at once if that
/// has passed already, and otherwise together with whatever else arrives in
/// the meantime. For each queued boundary, in the order they arrived, the
/// batch removes everything from its start marker to its end marker and puts
/// the content template's content in its place, so a nested boundary queued
/// in the same batch as the one around it finds its markers in place.
pub const SWAP_SCRIPT: &str = "<script>(()=>{let q=[],t=0,l=Date.now();\
const r=()=>{t=0;l=Date.now();for(const n of q.splice(0)){\
const s=document.getElementById(\"next-b-\"+n),c=document.getElementById(\"next-c-\"+n);\
if(!s||!c)continue;const e=\"/next-b-\"+n;let x=s.nextSibling;\
while(x&&!(x.nodeType===8&&x.data===e)){const y=x.nextSibling;x.remove();x=y}\
if(x)x.remove();s.replaceWith(c.content);c.remove()}};\
self.__next_s=n=>{q.push(n);t||(t=setTimeout(r,Math.max(0,l+300-Date.now())))}})()</script>";

/// The document a browser ends up with once every chunk in `sent`, a
/// streamed document's markup, has been swapped in: each boundary's content
/// in place of its fallback, and no swap script or chunks left.
///
/// Markup that streamed nothing comes back unchanged.
pub fn final_document(sent: &str) -> String {
    let mut doc = sent.replacen(SWAP_SCRIPT, "", 1);
    // Chunks arrive in the order their boundaries finish. A boundary nested
    // in another's content has its markers in that content, which is swapped
    // in before its own chunk arrives.
    while let Some(start) = doc.find("<template id=\"next-c-") {
        let id_from = start + "<template id=\"next-c-".len();
        let Some(id_len) = doc[id_from..].find('"') else {
            break;
        };
        let Ok(id) = doc[id_from..id_from + id_len].parse::<usize>() else {
            break;
        };
        let content_from = id_from + id_len + "\">".len();
        let end = chunk_end(id);
        let Some(content_len) = doc[content_from..].find(&end) else {
            break;
        };
        let content = doc[content_from..content_from + content_len].to_owned();
        doc.replace_range(start..content_from + content_len + end.len(), "");

        let (open, close) = (boundary_start(id), boundary_end(id));
        let Some(from) = doc.find(&open) else {
            continue;
        };
        let Some(to) = doc[from..].find(&close).map(|i| from + i + close.len()) else {
            continue;
        };
        doc.replace_range(from..to, &content);
    }
    doc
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
    fn leaves_a_document_that_streamed_nothing_alone() {
        let doc = "<html><body><p>hi</p></body></html>";
        assert_eq!(final_document(doc), doc);
    }
}
