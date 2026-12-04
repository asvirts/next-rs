//! `next::search_params()`: the request's query, decoded, in a page.

use std::pin::pin;
use std::task::{Context, Poll, Waker};

use fixture_request::Route;
use next::NoRequestContext;

#[next_test::test]
async fn a_page_reads_the_decoded_query() {
    let doc = next_test::app!().get("/search?q=a+b%21").await.html();

    assert_eq!(doc.select("#q").text(), "a b!");
    // `Display` writes it back encoded, as a form would.
    assert_eq!(doc.select("#query").text(), "q=a+b%21");
}

#[next_test::test]
async fn percent_escapes_and_repeated_keys_decode_as_url_search_params_does() {
    let doc = next_test::app!()
        .get("/search?q=caf%C3%A9&q=second")
        .await
        .html();

    // `get` gives the first value.
    assert_eq!(doc.select("#q").text(), "café");
}

#[next_test::test]
async fn a_page_without_a_query_reads_an_empty_one() {
    let doc = next_test::app!().get(Route::Search).await.html();

    assert_eq!(doc.select("#none").text(), "No query");
    assert_eq!(doc.select("#query").text(), "");
}

#[next_test::test]
async fn the_query_parses_into_a_struct_with_repeated_and_optional_keys() {
    let app = next_test::app!();

    let doc = app
        .get("/filters?tag=rust&tag=web+dev&page=2&sort=top&utm_source=x")
        .await
        .html();
    assert_eq!(doc.select(".tag").len(), 2);
    assert_eq!(doc.select(".tag:nth-child(1)").text(), "rust");
    assert_eq!(doc.select(".tag:nth-child(2)").text(), "web dev");
    assert_eq!(doc.select("#page").text(), "2");
    assert_eq!(doc.select("#sort").text(), "top");

    let doc = app.get("/filters?tag=one").await.html();
    assert_eq!(doc.select(".tag").len(), 1);
    assert_eq!(doc.select(".tag").text(), "one");
    assert_eq!(doc.select("#page").text(), "none");
    assert_eq!(doc.select("#sort").text(), "none");
}

#[next_test::test]
async fn a_value_that_doesnt_parse_fails_the_page() {
    let res = next_test::app!().get("/filters?page=two").await;

    assert_eq!(res.status(), 500);
    assert!(res.text().contains("\"two\""), "{}", res.text());
}

#[next_test::test]
async fn with_a_platform_but_no_request_it_returns_no_request_context() {
    assert_eq!(next::search_params().await, Err(NoRequestContext));
}

#[test]
fn outside_a_request_it_returns_no_request_context() {
    let mut read = pin!(next::search_params());
    let poll = read.as_mut().poll(&mut Context::from_waker(Waker::noop()));
    assert_eq!(poll, Poll::Ready(Err(NoRequestContext)));
}
