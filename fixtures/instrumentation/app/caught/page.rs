//! A page that fails, caught by the error.rs beside it.

use next::View;

pub fn page() -> next::Result<impl View> {
    Err::<(), _>(next::Error::msg("the caught page failed"))
}
