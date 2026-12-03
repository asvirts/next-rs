//! Every page has a typed `Route`, and paths and Routes convert both ways.

use fixture_routing::Route;

/// Every page in the fixture, with the path it's served at.
const PAGES: [(Route, &str); 5] = [
    (Route::Home, "/"),
    (Route::About, "/about"),
    (Route::Docs, "/docs"),
    (Route::DocsGettingStarted, "/docs/getting-started"),
    (Route::Cart, "/cart"),
];

#[test]
fn display_gives_each_route_its_path() {
    for (route, path) in PAGES {
        assert_eq!(route.to_string(), path);
    }
}

#[test]
fn parse_reverses_display_for_every_route() {
    for (route, _) in PAGES {
        assert_eq!(Route::parse(&route.to_string()), Some(route));
    }
}

#[test]
fn parse_finds_no_route_for_paths_no_page_serves() {
    for path in [
        "/nope",
        "/about/",
        "/_components",
        "/shop/cart",
        "",
        "about",
    ] {
        assert_eq!(Route::parse(path), None, "{path}");
    }
}

#[test]
fn parse_decodes_the_path() {
    assert_eq!(
        Route::parse("/docs/getting%2Dstarted"),
        Some(Route::DocsGettingStarted)
    );
}

#[next_test::test]
async fn getting_a_route_matches_getting_its_path() {
    let app = next_test::app!();
    for (route, path) in PAGES {
        let by_route = app.get(route).await;
        let by_path = app.get(path).await;
        assert_eq!(by_route.status(), 200, "{path}");
        assert_eq!(by_route.status(), by_path.status(), "{path}");
        assert_eq!(by_route.text(), by_path.text(), "{path}");
    }
}
