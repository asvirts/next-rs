//! A whole `http::Response`, with its own status and headers.

use next::http::{Response, StatusCode};

pub fn get() -> Response<&'static str> {
    Response::builder()
        .status(StatusCode::CREATED)
        .header("x-made-by", "handler")
        .body("made")
        .unwrap()
}
