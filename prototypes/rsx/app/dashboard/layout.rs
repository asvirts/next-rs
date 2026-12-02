//! PROTOTYPE, throwaway: "How RSX reads in practice" (asvirts/next-rs#9).
//! A nested layout. It can be async and fallible like a page.

use next::prelude::*;

pub async fn layout(children: Children) -> Result<impl View> {
    let user = auth::current_user().await?.ok_or(Redirect::to(Route::Login))?;

    Ok(rsx! {
        div { class: "grid grid-cols-[12rem_1fr] gap-8",
            nav { class: "space-y-2 text-sm",
                p { class: "font-semibold", "{user.name}" }
                Link { href: Route::Dashboard, "Overview" }
                Link { href: Route::DashboardSettings, "Settings" }
            }
            section { {children} }
        }
    })
}
