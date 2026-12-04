//! `next::RequestHead`, as `next_test::request` builds one for calling
//! `middleware` directly.

use fixture_request::Route;
use next::{RequestHead, RequestKind};
use next_test::request;

#[test]
fn a_built_head_reports_what_it_was_given() {
    let head: RequestHead = request::post("/search?q=a+b&tag=x")
        .header("accept-language", "fr")
        .cookie("session", "abc")
        .kind(RequestKind::Prefetch)
        .build();

    assert_eq!(head.method(), "POST");
    assert_eq!(head.uri(), "/search?q=a+b&tag=x");
    assert_eq!(head.path(), "/search");
    assert_eq!(head.search_params().get("q"), Some("a b"));
    assert_eq!(head.search_params().get("tag"), Some("x"));
    assert_eq!(head.headers().get("accept-language").unwrap(), "fr");
    assert_eq!(head.cookies().get("session").unwrap().value(), "abc");
    assert!(!head.cookies().has("theme"));
    assert_eq!(head.kind(), RequestKind::Prefetch);
    assert!(head.extensions().is_empty());
}

#[test]
fn a_head_is_a_document_unless_told_otherwise() {
    let head: RequestHead = request::get(Route::Search).build();

    assert_eq!(head.method(), "GET");
    assert_eq!(head.path(), "/search");
    assert!(head.search_params().is_empty());
    assert_eq!(head.kind(), RequestKind::Document);
    assert_eq!(head.cookies().iter().count(), 0);
}

#[test]
fn every_method_has_a_builder() {
    let methods = [
        request::get("/"),
        request::post("/"),
        request::put("/"),
        request::patch("/"),
        request::delete("/"),
        request::head("/"),
        request::options("/"),
    ]
    .map(|builder| builder.build::<RequestHead>().method().to_string());

    assert_eq!(
        methods,
        ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"]
    );
}

#[test]
fn a_built_request_carries_its_body() {
    #[derive(serde::Serialize)]
    struct Login<'a> {
        email: &'a str,
        remember: bool,
    }
    let login = Login {
        email: "ada@example.com",
        remember: true,
    };

    let req: http::Request<bytes::Bytes> = request::post("/login").json(&login).build();
    assert_eq!(req.headers()["content-type"], "application/json");
    assert_eq!(
        req.body().as_ref(),
        br#"{"email":"ada@example.com","remember":true}"#
    );

    let req: http::Request<bytes::Bytes> = request::post("/login").form(&login).build();
    assert_eq!(
        req.headers()["content-type"],
        "application/x-www-form-urlencoded"
    );
    assert_eq!(
        req.body().as_ref(),
        b"email=ada%40example.com&remember=true"
    );

    let req: http::Request<bytes::Bytes> = request::put("/raw").body("hello").build();
    assert_eq!(req.method(), "PUT");
    assert_eq!(req.body().as_ref(), b"hello");
}
