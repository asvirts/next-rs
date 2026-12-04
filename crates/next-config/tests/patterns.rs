//! Path patterns as a library: the syntax `MATCHER` and the URL rules share,
//! what a pattern matches and captures, and whether it can match a route.

use next_config::{Capture, PathPattern, RouteSegment, closest};

/// The pattern `source` parses to; panics with its diagnostic otherwise.
fn pattern(source: &str) -> PathPattern {
    PathPattern::parse(source).unwrap_or_else(|e| panic!("`{source}`: {e}"))
}

/// The diagnostic `source` gives.
fn error(source: &str) -> String {
    match PathPattern::parse(source) {
        Ok(pattern) => panic!("parsed: {pattern:?}"),
        Err(e) => e.to_string(),
    }
}

/// Whether `source` matches the encoded request `path`.
fn matches(source: &str, path: &str) -> bool {
    pattern(source).matches(path).is_some()
}

/// What `source` captured from `path`, as `name=value` pairs, with a
/// catch-all's values joined by `/`.
fn captured(source: &str, path: &str) -> Vec<String> {
    let captures = pattern(source)
        .matches(path)
        .unwrap_or_else(|| panic!("`{source}` doesn't match `{path}`"));
    captures
        .iter()
        .map(|(name, capture)| match capture {
            Capture::One(value) => format!("{name}={value}"),
            Capture::Many(values) => format!("{name}={}", values.join("/")),
        })
        .collect()
}

fn s(name: &str) -> RouteSegment {
    RouteSegment::Static(name.to_owned())
}

#[test]
fn literal_patterns_match_exactly_and_case_sensitively() {
    assert!(matches("/", "/"));
    assert!(!matches("/", "/about"));
    assert!(matches("/about", "/about"));
    assert!(matches("/blog/feed.xml", "/blog/feed.xml"));
    assert!(!matches("/about", "/About"));
    assert!(!matches("/about", "/about/team"));
    assert!(!matches("/about/team", "/about"));
    assert!(!matches("/about", "/aboutx"));
}

#[test]
fn a_trailing_slash_on_the_path_is_ignored_and_an_empty_segment_matches_nothing() {
    assert!(matches("/about", "/about/"));
    assert!(matches("/:path*", "/a/b/"));
    assert!(!matches("/about", "/about//"));
    assert!(!matches("/a/:b", "/a//"));
    assert!(!matches("/:path*", "//"));
}

#[test]
fn segments_are_percent_decoded_before_matching() {
    assert!(matches("/café", "/caf%C3%A9"));
    assert_eq!(captured("/tag/:tag", "/tag/a%20b"), ["tag=a b"]);
    assert_eq!(captured("/tag/:tag", "/tag/a%2Fb"), ["tag=a/b"]);
    assert!(!matches("/tag/:tag", "/tag/%zz"));
}

#[test]
fn a_param_matches_one_segment() {
    assert_eq!(captured("/blog/:slug", "/blog/hello"), ["slug=hello"]);
    assert!(!matches("/blog/:slug", "/blog"));
    assert!(!matches("/blog/:slug", "/blog/a/b"));
    assert_eq!(
        captured("/:user/posts/:id", "/ann/posts/7"),
        ["user=ann", "id=7"]
    );
}

#[test]
fn an_optional_param_matches_zero_or_one_segment() {
    assert!(captured("/docs/:page?", "/docs").is_empty());
    assert_eq!(captured("/docs/:page?", "/docs/intro"), ["page=intro"]);
    assert!(!matches("/docs/:page?", "/docs/a/b"));
}

#[test]
fn a_star_param_matches_zero_or_more_segments_and_a_plus_param_one_or_more() {
    assert!(captured("/dashboard/:path*", "/dashboard").is_empty());
    assert_eq!(
        captured("/dashboard/:path*", "/dashboard/a/b"),
        ["path=a/b"]
    );
    assert!(!matches("/dashboard/:path*", "/dashboardx"));
    assert!(!matches("/dashboard/:path*", "/"));

    assert!(!matches("/api/:rest+", "/api"));
    assert_eq!(captured("/api/:rest+", "/api/v1/users"), ["rest=v1/users"]);

    // Literals after a repeated param still have to match.
    assert_eq!(
        captured("/files/:path*/raw", "/files/a/b/raw"),
        ["path=a/b"]
    );
    assert!(captured("/files/:path*/raw", "/files/raw").is_empty());
    assert!(!matches("/files/:path*/raw", "/files/a/b"));
    assert!(matches("/:path*", "/"));
}

#[test]
fn a_pattern_displays_as_written() {
    assert_eq!(
        pattern("/dashboard/:path*").to_string(),
        "/dashboard/:path*"
    );
    assert_eq!(pattern("/").as_str(), "/");
}

#[test]
fn bad_patterns_are_reported_in_the_patterns_words() {
    assert_eq!(
        error(""),
        "`` doesn't start with `/`; a path pattern is a path such as `/dashboard/:path*`"
    );
    assert_eq!(
        error("dashboard"),
        "`dashboard` doesn't start with `/`; a path pattern is a path such as \
         `/dashboard/:path*`"
    );
    assert_eq!(
        error("/about/"),
        "`/about/` ends in `/`; write it without, as `/about`, which matches both"
    );
    assert_eq!(
        error("/a//b"),
        "`/a//b` has an empty segment; separate segments with one `/`"
    );
    assert_eq!(
        error("/post/:id(\\d+)"),
        "`/post/:id(\\d+)` uses a regex group, which next.rs doesn't support yet; use \
         `:id`, `:id?`, `:id*` or `:id+`"
    );
    assert_eq!(
        error("/post/:"),
        "`/post/:` has a `:` with no param name after it; name it, as in `:id`"
    );
    assert_eq!(
        error("/post/:id-:slug"),
        "`/post/:id-:slug` has `-:slug` after the param `:id`; a param takes a whole \
         segment, as in `/post/:id`"
    );
    assert_eq!(
        error("/post-:id"),
        "`/post-:id` has a segment, `post-:id`, that mixes text with `:`; a param takes a \
         whole segment, as in `/post/:id`"
    );
    assert_eq!(
        error("/:id/x/:id"),
        "`/:id/x/:id` uses the param `:id` twice; give each param its own name"
    );
    assert_eq!(
        error("/(.*)"),
        "`/(.*)` uses a regex group, which next.rs doesn't support yet; use a param such \
         as `:path*`"
    );
}

#[test]
fn a_pattern_can_match_a_route_when_some_url_matches_both() {
    let home: &[RouteSegment] = &[];
    let about = [s("about")];
    let post = [s("blog"), RouteSegment::Dynamic];
    let docs = [s("docs"), RouteSegment::CatchAll];
    let shop = [s("shop"), RouteSegment::OptionalCatchAll];

    assert!(pattern("/").can_match(home));
    assert!(!pattern("/").can_match(&about));
    assert!(pattern("/:path*").can_match(home));
    assert!(!pattern("/:path+").can_match(home));
    assert!(pattern("/about").can_match(&about));
    assert!(!pattern("/About").can_match(&about));
    assert!(pattern("/:page").can_match(&about));
    assert!(pattern("/:page?").can_match(home));

    assert!(pattern("/blog/:slug").can_match(&post));
    assert!(pattern("/blog/hello").can_match(&post));
    assert!(pattern("/blog/:path*").can_match(&post));
    assert!(!pattern("/blog").can_match(&post));
    assert!(!pattern("/blog/a/b").can_match(&post));

    assert!(pattern("/docs/a/b/c").can_match(&docs));
    assert!(!pattern("/docs").can_match(&docs));
    assert!(pattern("/docs/:rest+").can_match(&docs));
    assert!(pattern("/docs/:a/edit").can_match(&docs));

    assert!(pattern("/shop").can_match(&shop));
    assert!(pattern("/shop/:path*").can_match(&shop));
    assert!(pattern("/shop/a/b").can_match(&shop));
    assert!(!pattern("/shopping").can_match(&shop));

    assert!(pattern("/dashboard/:path*").can_match(&[s("dashboard")]));
    assert!(pattern("/dashboard/:path*").can_match(&[s("dashboard"), s("settings")]));
    assert!(!pattern("/dashbord/:path*").can_match(&[s("dashboard")]));
}

#[test]
fn closest_names_the_nearest_candidate() {
    assert_eq!(
        closest("/dashbord/:path*", ["/", "/dashboard", "/login"]),
        Some("/dashboard")
    );
    assert_eq!(closest("/x", Vec::<&str>::new()), None);
}
