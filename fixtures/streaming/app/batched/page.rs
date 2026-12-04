use next::{Suspense, View, rsx};

use crate::components::{Delayed, Loading};

/// Records, on `<html data-reveals>`, which boundaries' content is in the
/// document each time some appears: one entry per reveal, with the labels
/// shown by then, as in `first second|first second third`.
const RECORD_REVEALS: &str = "(()=>{let seen='',log=[];\
new MutationObserver(()=>{const now=[...document.querySelectorAll('p.done')]\
.map(p=>p.textContent).join(' ');if(now!==seen){seen=now;log.push(now);\
document.documentElement.dataset.reveals=log.join('|')}})\
.observe(document.body,{childList:true,subtree:true})})()";

/// Three boundaries: the first two finish 80ms apart, soon after the Shell,
/// and the third more than a second later.
pub fn page() -> impl View {
    rsx! {
        main {
            h1 { "Batched" }
            script { dangerous_inner_html: RECORD_REVEALS }
            Suspense { fallback: rsx! { Loading { label: "first" } },
                Delayed { ms: 20, label: "first" }
            }
            Suspense { fallback: rsx! { Loading { label: "second" } },
                Delayed { ms: 100, label: "second" }
            }
            Suspense { fallback: rsx! { Loading { label: "third" } },
                Delayed { ms: 1500, label: "third" }
            }
        }
    }
}
