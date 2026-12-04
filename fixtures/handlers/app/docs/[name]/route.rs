//! A dynamic route handler beside a static page: `/docs/latest` is more
//! specific than `/docs/[name]`.

use super::Params;

pub fn get(_req: next::Request, params: Params) -> String {
    format!("doc {}", params.name)
}
