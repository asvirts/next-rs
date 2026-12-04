//! route.rs: every signature and return type a route handler has, the
//! request bodies it reads, the response bodies it streams, and how it
//! answers each method and outcome.

use next_test::{StreamingResponse, TestResponse, request};

/// The `content-type` of `res`.
fn content_type(res: &TestResponse) -> &str {
    res.headers()["content-type"].to_str().unwrap()
}

#[next_test::test]
async fn a_sync_handler_without_the_request_answers_text() {
    let res = next_test::app!().get("/api/hello").await;

    assert_eq!(res.status(), 200);
    assert_eq!(content_type(&res), "text/plain; charset=utf-8");
    assert_eq!(res.text(), "hello");
}

#[next_test::test]
async fn a_status_code_answers_with_an_empty_body_and_a_pair_with_its_body() {
    let app = next_test::app!();

    let res = app.get("/api/status").await;
    assert_eq!(res.status(), 204);
    assert!(res.bytes().is_empty());
    assert!(res.headers().get("content-type").is_none());

    let res = app.request(request::delete("/api/status").build()).await;
    assert_eq!(res.status(), 202);
    assert_eq!(res.text(), "deleting");
}

#[next_test::test]
async fn a_handler_reads_the_request_it_answers() {
    let res = next_test::app!().get("/api/whoami").await;

    assert_eq!(res.text(), "GET /api/whoami RouteHandler");
}

#[next_test::test]
async fn an_async_fallible_handler_with_params_answers_json() {
    let app = next_test::app!();

    let res = app.get("/api/items/7").await;
    assert_eq!(res.status(), 200);
    assert_eq!(content_type(&res), "application/json");
    assert_eq!(res.text(), r#"{"id":"7","count":1}"#);

    let res = app.get("/api/items/missing").await;
    assert_eq!(res.status(), 404);
    assert!(res.bytes().is_empty());
}

#[next_test::test]
async fn an_async_infallible_and_a_sync_fallible_handler_answer_with_params() {
    let app = next_test::app!();
    let item = fixture_handlers::Item {
        id: "ignored".into(),
        count: 5,
    };

    let res = app
        .request(request::put("/api/items/7").json(&item).build())
        .await;
    assert_eq!(res.status(), 201);
    assert_eq!(res.text(), r#"{"id":"7","count":5}"#);

    let res = app.request(request::patch("/api/items/7").build()).await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.text(), "patched 7");
}

#[next_test::test]
async fn an_http_response_keeps_its_status_and_headers() {
    let res = next_test::app!().get("/api/response").await;

    assert_eq!(res.status(), 201);
    assert_eq!(res.headers()["x-made-by"], "handler");
    assert_eq!(res.text(), "made");
}

#[next_test::test]
async fn a_handler_reads_a_posted_body_as_text_bytes_json_or_a_form() {
    let app = next_test::app!();
    let item = fixture_handlers::Item {
        id: "pen".into(),
        count: 2,
    };

    let res = app
        .request(request::post("/api/echo/text").body("héllo").build())
        .await;
    assert_eq!(res.text(), "text: héllo");

    let res = app
        .request(
            request::post("/api/echo/bytes")
                .body(&[0, 159, 146, 150][..])
                .build(),
        )
        .await;
    assert_eq!(res.headers()["content-type"], "application/octet-stream");
    assert_eq!(res.headers()["x-length"], "4");
    assert_eq!(res.bytes(), [0, 159, 146, 150]);

    let res = app
        .request(request::post("/api/echo/json").json(&item).build())
        .await;
    assert_eq!(res.text(), r#"{"id":"pen","count":3}"#);

    let res = app
        .request(request::post("/api/echo/form").form(&item).build())
        .await;
    assert_eq!(res.text(), "pen x2");
}

#[next_test::test]
async fn a_body_that_isnt_what_the_handler_reads_is_a_failure() {
    let app = next_test::app!();

    let res = app
        .request(request::post("/api/echo/json").body("{nope").build())
        .await;
    assert_eq!(res.status(), 500);
    assert!(
        res.text()
            .contains("the request body isn't the JSON expected"),
        "{}",
        res.text()
    );

    let res = app
        .request(
            request::post("/api/echo/text")
                .body(&[0xff, 0xfe][..])
                .build(),
        )
        .await;
    assert_eq!(res.status(), 500);
    assert!(
        res.text().contains("the request body isn't UTF-8"),
        "{}",
        res.text()
    );
}

#[next_test::test]
async fn a_streamed_body_arrives_in_chunks_polled_with_the_request() {
    let app = next_test::app!();
    let req = request::get("/api/stream").header("x-name", "ada").build();

    let mut res = app.open(req).await;

    assert_eq!(res.status(), 200);
    assert_eq!(frame(&mut res).await.as_deref(), Some("one\n"));
    assert_eq!(frame(&mut res).await.as_deref(), Some("ada\n"));
    assert_eq!(frame(&mut res).await.as_deref(), Some("three\n"));
    assert_eq!(frame(&mut res).await, None);
}

/// The next frame of `res`'s body, as text, or `None` once it ends.
async fn frame(res: &mut StreamingResponse) -> Option<String> {
    let frame = res.frame().await?;
    Some(String::from_utf8(frame.to_vec()).expect("a UTF-8 frame"))
}

#[next_test::test]
async fn a_method_route_rs_doesnt_export_answers_405_with_allow() {
    let app = next_test::app!();

    for req in [
        request::put("/api/methods").build(),
        request::delete("/api/methods").build(),
        request::patch("/api/methods").build(),
    ] {
        let res = app.request(req).await;
        assert_eq!(res.status(), 405);
        assert_eq!(res.headers()["allow"], "GET, HEAD, OPTIONS, POST");
        assert!(res.bytes().is_empty());
    }

    let res = app.request(request::post("/api/methods").build()).await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.text(), "posted");
}

#[next_test::test]
async fn head_falls_back_to_get_without_its_body() {
    let res = next_test::app!()
        .request(request::head("/api/methods").build())
        .await;

    assert_eq!(res.status(), 200);
    assert_eq!(content_type(&res), "text/plain; charset=utf-8");
    assert!(res.bytes().is_empty());
}

#[next_test::test]
async fn options_answers_204_with_allow_unless_route_rs_exports_it() {
    let app = next_test::app!();

    let res = app.request(request::options("/api/methods").build()).await;
    assert_eq!(res.status(), 204);
    assert_eq!(res.headers()["allow"], "GET, HEAD, OPTIONS, POST");

    let res = app.request(request::options("/api/options").build()).await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.headers()["access-control-allow-origin"], "*");
    assert!(res.headers().get("allow").is_none());
}

#[next_test::test]
async fn a_redirect_answers_307_or_308() {
    let app = next_test::app!();

    let res = app.get("/api/outcome/redirect").await;
    assert_eq!(res.status(), 307);
    assert_eq!(res.headers()["location"], "/docs/latest");

    let res = app.get("/api/outcome/permanent").await;
    assert_eq!(res.status(), 308);
    assert_eq!(res.headers()["location"], "/docs/latest");
}

#[next_test::test]
async fn not_found_forbidden_and_unauthorized_answer_an_empty_status() {
    let app = next_test::app!();

    for (kind, status) in [
        ("not_found", 404),
        ("forbidden", 403),
        ("unauthorized", 401),
    ] {
        let res = app.get(format!("/api/outcome/{kind}").as_str()).await;
        assert_eq!(res.status(), status, "{kind}");
        assert!(res.bytes().is_empty(), "{kind}: {}", res.text());
    }

    assert_eq!(app.get("/api/outcome/other").await.text(), "fine");
}

#[next_test::test]
async fn a_failure_answers_500_with_the_whole_error_outside_production() {
    let res = next_test::app!().get("/api/outcome/failure").await;

    assert_eq!(res.status(), 500);
    assert_eq!(content_type(&res), "text/plain; charset=utf-8");
    assert!(res.text().contains("the feed is down"), "{}", res.text());
    assert!(!res.text().contains("Digest"), "{}", res.text());
}

#[next_test::test]
async fn a_static_handler_beats_a_dynamic_page_and_a_static_page_a_dynamic_handler() {
    let app = next_test::app!();

    let res = app.get("/blog/feed").await;
    assert_eq!(res.text(), "the feed");
    let res = app.get("/blog/hello").await;
    assert_eq!(res.html().select("h1").text(), "Post hello");

    let res = app.get("/docs/latest").await;
    assert_eq!(res.html().select("h1").text(), "Latest docs");
    let res = app.get("/docs/intro").await;
    assert_eq!(res.text(), "doc intro");
}
