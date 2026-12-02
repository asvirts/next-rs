//! PROTOTYPE, throwaway: "How RSX reads in practice" (asvirts/next-rs#9).
//!
//! Streaming: a slow async server component behind an explicit Suspense, next to an
//! island seeded with server data.

use next::prelude::*;
use crate::components::{card::Card, todo_list::TodoList};

pub async fn page() -> Result<impl View> {
    let user = auth::current_user().await?.ok_or(NotFound)?;
    let todos = db::todos_for(user.id).await?;

    Ok(rsx! {
        h1 { class: "text-2xl font-bold", "Overview" }

        // The shell streams at once. RevenueChart streams in when its future resolves.
        Suspense { fallback: rsx! { p { "Loading revenue…" } },
            RevenueChart { user_id: user.id }
        }

        Card { title: "Todos",
            TodoList { initial: todos }
        }
    })
}

// An async server component. It's a plain `#[component]`, and `async` alone makes it
// server-only: an island can't render it.
#[component]
async fn RevenueChart(user_id: u64) -> Result<impl View> {
    let months = db::revenue_by_month(user_id).await?;
    let max = months.iter().map(|m| m.cents).max().unwrap_or(1);

    Ok(rsx! {
        div { class: "flex h-40 items-end gap-1",
            for m in months {
                div {
                    key: m.month,
                    class: "flex-1 bg-indigo-500",
                    // Scoped dynamic style: a format string in an attribute.
                    style: "height: {m.cents * 100 / max}%",
                    title: "{m.label}: {m.cents / 100} USD",
                }
            }
        }
    })
}
