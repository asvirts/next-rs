//! Dynamic pages are struct variants of `Route`. `Display` encodes their
//! params, `Route::parse` decodes them, and `.query(..)`/`.hash(..)` give an
//! `Href`.

use fixture_dynamic::Route;

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|v| v.to_string()).collect()
}

/// A Route for every page in the fixture, with the path it's served at.
fn pages() -> Vec<(Route, &'static str)> {
    vec![
        (Route::Home, "/"),
        (Route::BlogNew, "/blog/new"),
        (
            Route::BlogSlug {
                slug: "hello".into(),
            },
            "/blog/hello",
        ),
        (
            Route::BlogSlugComments {
                slug: "café au lait/2".into(),
            },
            "/blog/caf%C3%A9%20au%20lait%2F2/comments",
        ),
        (
            Route::BlogRest {
                rest: strings(&["2024", "hello"]),
            },
            "/blog/2024/hello",
        ),
        (
            Route::DocsRest {
                rest: strings(&["guide", "a?b#c"]),
            },
            "/docs/guide/a%3Fb%23c",
        ),
        (
            Route::ShopItem {
                item: "shoes".into(),
            },
            "/shop/shoes",
        ),
        (Route::ShopRest { rest: vec![] }, "/shop"),
        (
            Route::ShopRest {
                rest: strings(&["shoes", "red"]),
            },
            "/shop/shoes/red",
        ),
    ]
}

#[test]
fn display_gives_each_route_its_encoded_path() {
    for (route, path) in pages() {
        assert_eq!(route.to_string(), path, "{route:?}");
    }
}

#[test]
fn parse_reverses_display_for_every_route() {
    for (route, _) in pages() {
        assert_eq!(
            Route::parse(&route.to_string()),
            Some(route.clone()),
            "{route:?}"
        );
    }
}

#[test]
fn parse_decodes_params() {
    assert_eq!(
        Route::parse("/blog/caf%c3%a9"),
        Some(Route::BlogSlug {
            slug: "café".into()
        })
    );
}

#[test]
fn parse_finds_no_route_for_paths_no_page_serves() {
    for path in ["/docs", "/blog", "/blog/", "/shop/", "/nope/x"] {
        assert_eq!(Route::parse(path), None, "{path}");
    }
}

#[next_test::test]
async fn getting_a_route_renders_its_page() {
    let app = next_test::app!();
    for (route, path) in pages() {
        let by_route = app.get(&route).await;
        assert_eq!(by_route.status(), 200, "{path}");
        assert_eq!(by_route.text(), app.get(path).await.text(), "{path}");
    }
}

#[test]
fn query_gives_an_href_with_an_encoded_query_string() {
    let href = Route::BlogSlug {
        slug: "hello".into(),
    }
    .query([("q", "rust & wasm"), ("page", "2")]);
    assert_eq!(href.to_string(), "/blog/hello?q=rust+%26+wasm&page=2");
}

#[test]
fn hash_gives_an_href_with_an_encoded_fragment() {
    assert_eq!(Route::Home.hash("top").to_string(), "/#top");
    assert_eq!(Route::Home.hash("#top").to_string(), "/#top");
    assert_eq!(Route::Home.hash("a b").to_string(), "/#a%20b");
    assert_eq!(Route::Home.hash("").to_string(), "/");
}

#[test]
fn query_and_hash_combine_in_either_order() {
    let route = Route::DocsRest {
        rest: strings(&["guide"]),
    };
    let expected = "/docs/guide?tab=api&v=1#install";
    assert_eq!(
        route
            .query([("tab", "api")])
            .query([("v", 1)])
            .hash("install")
            .to_string(),
        expected
    );
    assert_eq!(
        route
            .hash("install")
            .query([("tab", "api"), ("v", "1")])
            .to_string(),
        expected
    );
}

#[next_test::test]
async fn getting_an_href_routes_by_its_path() {
    let res = next_test::app!()
        .get(
            Route::ShopItem {
                item: "shoes".into(),
            }
            .query([("size", 42)])
            .hash("reviews"),
        )
        .await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.html().select("main > p").text(), "shoes");
}
