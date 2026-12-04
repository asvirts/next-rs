//! Setting cookies: `Cookies::set` and `Cookies::delete` in a route handler
//! become `Set-Cookie` headers on its response, and later reads in the same
//! request see them; anywhere else they fail.

use next::Cookie;
use next::cookie::SameSite;
use next::cookie::time::{Duration, OffsetDateTime};
use next_test::{TestResponse, request};

/// The cookie `res` sets called `name`.
fn cookie(res: &TestResponse, name: &str) -> Cookie<'static> {
    res.cookies()
        .into_iter()
        .find(|c| c.name() == name)
        .unwrap_or_else(|| panic!("no `{name}` cookie in {:?}", res.cookies()))
}

/// The response's `Set-Cookie` headers, as sent.
fn set_cookie_headers(res: &TestResponse) -> Vec<&str> {
    res.headers()
        .get_all("set-cookie")
        .iter()
        .map(|v| v.to_str().unwrap())
        .collect()
}

#[next_test::test]
async fn a_login_handler_sets_a_session_cookie_with_its_attributes() {
    let res = next_test::app!()
        .request(request::post("/api/login").build())
        .await;

    assert_eq!(res.status(), 200);
    let session = cookie(&res, "session");
    assert_eq!(session.value(), "new token");
    assert_eq!(session.http_only(), Some(true));
    assert_eq!(session.secure(), Some(true));
    assert_eq!(session.same_site(), Some(SameSite::Lax));
    assert_eq!(session.max_age(), Some(Duration::hours(1)));
    // Path defaults to `/`, as in Next, so the session reaches every page.
    assert_eq!(session.path(), Some("/"));
    // The value is percent-encoded on the wire.
    assert!(
        set_cookie_headers(&res)[0].starts_with("session=new%20token;"),
        "{:?}",
        set_cookie_headers(&res)
    );
}

#[next_test::test]
async fn a_read_after_the_set_in_the_same_handler_sees_the_new_value() {
    let app = next_test::app!();

    let res = app.request(request::post("/api/login").build()).await;
    assert_eq!(res.text(), r#"none -> Some("new token") Some("new token")"#);

    let res = app
        .request(request::post("/api/login").cookie("session", "old").build())
        .await;
    assert_eq!(res.text(), r#"old -> Some("new token") Some("new token")"#);
}

#[next_test::test]
async fn delete_sends_an_expired_cookie_and_later_reads_no_longer_see_it() {
    let res = next_test::app!()
        .request(
            request::post("/api/logout")
                .cookie("session", "old")
                .build(),
        )
        .await;

    assert_eq!(res.text(), "false");
    let session = cookie(&res, "session");
    assert_eq!(session.value(), "");
    assert_eq!(session.path(), Some("/"));
    assert_eq!(
        session.expires_datetime(),
        Some(OffsetDateTime::UNIX_EPOCH),
        "{session}"
    );
}

#[next_test::test]
async fn setting_and_deleting_one_name_sends_only_the_delete() {
    let res = next_test::app!().get("/api/cookies/replaced").await;

    let names: Vec<String> = res.cookies().iter().map(|c| c.name().to_owned()).collect();
    assert_eq!(names, ["theme", "lang"], "{:?}", set_cookie_headers(&res));
    let theme = cookie(&res, "theme");
    assert_eq!(theme.value(), "");
    assert_eq!(theme.expires_datetime(), Some(OffsetDateTime::UNIX_EPOCH));
    assert_eq!(cookie(&res, "lang").value(), "en");
}

#[next_test::test]
async fn a_handlers_own_set_cookie_comes_first_and_both_are_kept() {
    let res = next_test::app!().get("/api/cookies/own").await;

    assert_eq!(
        set_cookie_headers(&res),
        ["own=by-handler; Path=/api", "set=by-cookies; Path=/"]
    );
    assert_eq!(res.text(), "both");
}

#[next_test::test]
async fn cookies_set_before_a_redirect_go_with_it() {
    let res = next_test::app!().get("/api/cookies/redirect").await;

    assert_eq!(res.status(), 307);
    assert_eq!(cookie(&res, "visited").value(), "yes");
}

#[next_test::test]
async fn cookies_set_before_a_failure_are_dropped() {
    let res = next_test::app!().get("/api/cookies/failure").await;

    assert_eq!(res.status(), 500);
    assert!(res.cookies().is_empty(), "{:?}", res.cookies());
}

#[next_test::test]
async fn a_handler_that_sets_nothing_sends_no_set_cookie() {
    let res = next_test::app!()
        .request(request::get("/api/whoami").cookie("session", "old").build())
        .await;

    assert!(res.headers().get("set-cookie").is_none());
}

#[next_test::test]
async fn setting_a_cookie_in_a_page_renders_its_error_boundary_with_the_message() {
    let res = next_test::app!().get("/settings").await;

    assert_eq!(res.status(), 500);
    let message = res.html().select("#error").text();
    assert!(
        message.contains("cookies can only be set in a route handler or a server action"),
        "{message}"
    );
    assert!(message.contains(".cookie("), "{message}");
    assert!(res.headers().get("set-cookie").is_none());
}
