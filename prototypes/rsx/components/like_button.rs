//! PROTOTYPE, throwaway: "How RSX reads in practice" (asvirts/next-rs#9).
//!
//! An island: signals, an Action, event handlers, conditional classes and
//! conditional markup. This file uses the *recommended* reactive-read rule, R2 in
//! variants/reactive_reads.rs: every `{…}` and attribute expression is reactive.

use next::prelude::*;
use crate::app::blog::slug::actions::like_post;

#[client]
pub fn LikeButton(post_id: u64, initial: u32) -> impl View {
    let likes = signal(initial);
    let liked = signal(false);
    let like = Action::new(move |()| like_post(post_id));

    // When the server answers, take its count as the truth.
    effect(move || {
        if let Some(Ok(n)) = like.value() {
            likes.set(n);
        }
    });

    rsx! {
        button {
            class: "rounded-full border px-3 py-1",
            // Several `class:` attributes merge, and `if` without `else` adds a class
            // conditionally. Each is reactive because it reads a signal.
            class: if liked() { "bg-pink-100 border-pink-400" },
            class: if like.pending() { "opacity-50" },
            disabled: liked() || like.pending(),
            onclick: move |_| {
                likes += 1;          // optimistic. `+=` on a signal is a write.
                liked.set(true);
                like.dispatch(());
            },
            // `likes()` reads the signal. On stable Rust this works through a
            // Deref-to-`Fn` trick (Dioxus does the same), so it needs no nightly.
            // Inside a format string a bare `{likes}` reads it as well, through Display.
            "♥ {likes}"
        }

        if let Some(Err(e)) = like.value() {
            p { class: "mt-1 text-sm text-red-600", "Couldn't save your like: {e}" }
        }
    }
}
