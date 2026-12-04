//! Only `get` and `post`: `HEAD` falls back to `get`, `OPTIONS` answers on
//! its own, and anything else is a 405.

pub fn get() -> &'static str {
    "got"
}

pub fn post() -> &'static str {
    "posted"
}
