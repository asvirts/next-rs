//! NotFound, which isn't a failure.

use next::View;

pub fn page() -> next::Result<impl View> {
    Err::<(), _>(next::not_found())
}
