//! An `options` export, which answers in place of the automatic one.

use next::http::{Response, StatusCode};

pub fn get() -> &'static str {
    "got"
}

pub fn options() -> Response<()> {
    Response::builder()
        .status(StatusCode::OK)
        .header("access-control-allow-origin", "*")
        .body(())
        .unwrap()
}
