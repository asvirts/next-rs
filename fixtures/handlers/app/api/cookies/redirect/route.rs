//! Sets a cookie, then redirects.

use crate::Route;

pub async fn get() -> next::Result<&'static str> {
    next::cookies().await?.set(("visited", "yes"))?;
    Err(next::redirect(Route::DocsLatest))
}
