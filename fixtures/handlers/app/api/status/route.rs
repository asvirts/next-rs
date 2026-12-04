//! Bare status codes, and a status with a body.

use next::http::StatusCode;

pub fn get() -> StatusCode {
    StatusCode::NO_CONTENT
}

pub fn delete() -> (StatusCode, String) {
    (StatusCode::ACCEPTED, "deleting".to_owned())
}
