//! `fn(req)`, sync, answering a `String`: what the request is.

pub fn get(req: next::Request) -> String {
    format!("{} {} {:?}", req.method(), req.path(), req.kind())
}
