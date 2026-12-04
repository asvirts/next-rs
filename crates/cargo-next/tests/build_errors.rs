//! Routing mistakes fail `cargo next build` with an error that names the
//! files involved (ADR-0004), through the real binary against a generated
//! app that each test breaks in one way.

mod common;

use std::path::{Path, PathBuf};

use common::{cargo_next, new_app};

const PAGE: &str =
    "use next::{View, rsx};\n\npub fn page() -> impl View {\n    rsx! { h1 { \"Page\" } }\n}\n";

/// A new app called `name` in `parent`, with a page at each of `pages`
/// (paths under the app's folder, such as `app/about/page.rs`).
fn app_with_pages(parent: &Path, name: &str, pages: &[&str]) -> PathBuf {
    let app = new_app(parent, name);
    for page in pages {
        write(&app, page, PAGE);
    }
    app
}

fn write(app: &Path, file: &str, contents: &str) {
    let path = app.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, contents).unwrap();
}

/// Runs `cargo next build` in `app`, checks that it fails, and returns what
/// it wrote to stderr.
fn build_fails(app: &Path) -> String {
    let out = cargo_next(app, &["build"]).output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(!out.status.success(), "the build succeeded:\n{stderr}");
    stderr
}

/// The first line of `stderr` that contains `needle`.
fn error_line<'a>(stderr: &'a str, needle: &str) -> &'a str {
    stderr
        .lines()
        .find(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no line with `{needle}` in:\n{stderr}"))
}

/// `file` (written with `/`) as the platform writes paths.
fn native(file: &str) -> String {
    file.split('/')
        .collect::<PathBuf>()
        .to_string_lossy()
        .into_owned()
}

/// Asserts that `line` names each of `files`.
fn names_files(line: &str, files: &[&str]) {
    for file in files {
        assert!(
            line.contains(&native(file)),
            "`{file}` not named in: {line}"
        );
    }
}

#[test]
fn two_pages_whose_route_variants_collide_fail_the_build() {
    let tmp = tempfile::tempdir().unwrap();
    let pages = ["app/blog-post/page.rs", "app/blog/post/page.rs"];
    let app = app_with_pages(tmp.path(), "variants", &pages);

    let stderr = build_fails(&app);
    names_files(error_line(&stderr, "both become `Route::BlogPost`"), &pages);
}

#[test]
fn folder_names_that_clean_up_to_one_module_fail_the_build() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app_with_pages(
        tmp.path(),
        "modules",
        &["app/about-us/page.rs", "app/about_us/page.rs"],
    );

    let stderr = build_fails(&app);
    names_files(
        error_line(&stderr, "both become the module `about_us`"),
        &["app/about-us", "app/about_us"],
    );
}

#[test]
fn sibling_dynamic_folders_with_different_names_fail_the_build() {
    let tmp = tempfile::tempdir().unwrap();
    let pages = ["app/blog/[id]/page.rs", "app/blog/[slug]/page.rs"];
    let app = app_with_pages(tmp.path(), "siblings", &pages);

    let stderr = build_fails(&app);
    let line = error_line(&stderr, "different param names");
    names_files(line, &pages);
    assert!(line.contains("`[id]` and `[slug]`"), "{line}");
}

#[test]
fn a_repeated_param_name_fails_the_build() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app_with_pages(tmp.path(), "repeated", &["app/[id]/edit/[id]/page.rs"]);

    let stderr = build_fails(&app);
    names_files(
        error_line(&stderr, "repeats the param `id`"),
        &["app/[id]/edit/[id]"],
    );
}

#[test]
fn two_route_groups_serving_one_url_fail_the_build() {
    let tmp = tempfile::tempdir().unwrap();
    let pages = ["app/(shop)/about/page.rs", "app/(team)/about/page.rs"];
    let app = app_with_pages(tmp.path(), "groups", &pages);

    let stderr = build_fails(&app);
    names_files(error_line(&stderr, "both serve `/about`"), &pages);
}

#[test]
fn a_page_beside_an_optional_catch_all_fails_the_build() {
    let tmp = tempfile::tempdir().unwrap();
    let pages = ["app/docs/page.rs", "app/docs/[[...rest]]/page.rs"];
    let app = app_with_pages(tmp.path(), "optional", &pages);

    let stderr = build_fails(&app);
    names_files(
        error_line(&stderr, "the same specificity as an optional catch-all"),
        &pages,
    );
}

#[test]
fn a_page_with_no_root_layout_fails_the_build() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "nolayout");
    std::fs::remove_file(app.join("app/layout.rs")).unwrap();

    let stderr = build_fails(&app);
    names_files(error_line(&stderr, "missing root layout"), &["app/page.rs"]);
}

#[test]
fn a_loading_state_with_no_root_layout_above_it_fails_the_build() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "loadinglayout");
    // The root layout moves into a Route group, so `app/loading.rs` has
    // none at or above it.
    for file in ["layout.rs", "page.rs"] {
        let to = app.join("app/(site)").join(file);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::rename(app.join("app").join(file), to).unwrap();
    }
    write(
        &app,
        "app/loading.rs",
        "use next::{View, rsx};\n\npub fn loading() -> impl View {\n    rsx! { p { \"Loading…\" } }\n}\n",
    );

    let stderr = build_fails(&app);
    names_files(
        error_line(&stderr, "missing root layout"),
        &["app/loading.rs"],
    );
}

#[test]
fn a_global_error_rs_anywhere_but_the_root_of_app_fails_the_build() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app_with_pages(tmp.path(), "misplaced", &["app/blog/page.rs"]);
    write(
        &app,
        "app/blog/global_error.rs",
        "use next::{Error, View, rsx};\n\npub fn global_error(error: &Error) -> impl View {\n    rsx! { html { body { p { \"{error}\" } } } }\n}\n",
    );

    let stderr = build_fails(&app);
    let line = error_line(&stderr, "isn't at the root of `app/`");
    names_files(line, &["app/blog/global_error.rs"]);
    assert!(
        line.contains("belongs only at `app/global_error.rs`"),
        "{line}"
    );
}

#[test]
fn a_page_and_a_public_file_at_the_same_url_fail_the_build() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app_with_pages(tmp.path(), "clash", &["app/about/page.rs"]);
    write(&app, "public/about", "a file, not a page");

    let stderr = build_fails(&app);
    names_files(
        error_line(&stderr, "both serve `/about`"),
        &["app/about/page.rs", "public/about"],
    );
}

#[test]
fn a_route_handler_and_a_public_file_at_the_same_url_fail_the_build() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "feed");
    write(
        &app,
        "app/feed.xml/route.rs",
        "pub fn get() -> &'static str {\n    \"<rss/>\"\n}\n",
    );
    write(&app, "public/feed.xml", "<rss/>");

    let stderr = build_fails(&app);
    let line = error_line(&stderr, "both serve `/feed.xml`");
    names_files(line, &["app/feed.xml/route.rs", "public/feed.xml"]);
    assert!(
        line.contains("a route handler and a `public/` file"),
        "{line}"
    );
}

#[test]
fn a_page_and_a_route_handler_in_one_folder_fail_the_build() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app_with_pages(tmp.path(), "both", &["app/api/page.rs"]);
    write(
        &app,
        "app/api/route.rs",
        "pub fn get() -> &'static str {\n    \"api\"\n}\n",
    );

    let stderr = build_fails(&app);
    names_files(
        error_line(&stderr, "are in one folder"),
        &["app/api/page.rs", "app/api/route.rs"],
    );
}

#[test]
fn a_route_handler_and_a_page_serving_one_url_fail_the_build() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app_with_pages(tmp.path(), "groups", &["app/(site)/about/page.rs"]);
    write(
        &app,
        "app/(api)/about/route.rs",
        "pub fn get() -> &'static str {\n    \"about\"\n}\n",
    );

    let stderr = build_fails(&app);
    names_files(
        error_line(&stderr, "both serve `/about`"),
        &["app/(site)/about/page.rs", "app/(api)/about/route.rs"],
    );
}

#[test]
fn a_route_handler_with_the_wrong_signature_names_its_file_and_the_signatures_it_accepts() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "handlers");
    // A page's return type, and a param where the request goes.
    write(
        &app,
        "app/api/items/[id]/route.rs",
        "use next::{View, rsx};\n\nuse super::Params;\n\n\
         pub fn get(params: Params) -> next::Result<String> {\n    Ok(params.id)\n}\n\n\
         pub fn options() -> impl View {\n    rsx! { p { \"no\" } }\n}\n",
    );

    let stderr = build_fails(&app);
    let file = "app/api/items/[id]/route.rs";
    // The generated code quotes each message too, so look at errors only.
    let errors: String = stderr
        .lines()
        .filter(|l| l.starts_with("error"))
        .collect::<Vec<_>>()
        .join("\n");
    names_files(
        error_line(&errors, "has a `get` fn next.rs can't call"),
        &[file],
    );
    names_files(
        error_line(&errors, "has an `options` fn next.rs can't call"),
        &[file],
    );
    for note in [
        "this route handler fn has the wrong signature",
        "pub fn get(req: next::Request, params: Params) -> impl IntoResponse",
        "`head`, `post`, `put`, `patch`, `delete` and `options` take the same",
        "a handler that can fail returns `next::Result<impl IntoResponse>` instead",
    ] {
        assert!(stderr.contains(note), "no `{note}` in:\n{stderr}");
    }
}

/// A middleware.rs whose `middleware` lets everything through, with
/// `matcher` as its `MATCHER` line.
fn middleware_with(matcher: &str) -> String {
    format!(
        "use next::{{Middleware, RequestHead}};\n\n{matcher}\n\n\
         pub fn middleware(_req: RequestHead) -> Middleware {{\n    Middleware::next()\n}}\n"
    )
}

#[test]
fn a_matcher_that_isnt_a_list_of_string_literals_fails_the_build_at_its_line() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "computed");
    write(
        &app,
        "middleware.rs",
        &middleware_with(
            "const DASHBOARD: &str = \"/dashboard\";\npub const MATCHER: &[&str] = &[DASHBOARD];",
        ),
    );

    let stderr = build_fails(&app);
    let line = error_line(&stderr, "`MATCHER` must be a list of string literals");
    // The `DASHBOARD` in `&[DASHBOARD]`, on the file's fourth line.
    assert!(line.contains("middleware.rs:4:32"), "{line}");
}

#[test]
fn a_matcher_pattern_that_matches_no_route_fails_the_build_with_a_did_you_mean() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app_with_pages(tmp.path(), "typo", &["app/dashboard/page.rs"]);
    write(
        &app,
        "middleware.rs",
        &middleware_with("pub const MATCHER: &[&str] = &[\"/dashbord/:path*\"];"),
    );

    let stderr = build_fails(&app);
    let line = error_line(&stderr, "matches no page or route handler");
    assert!(line.contains("middleware.rs:3:32"), "{line}");
    assert!(line.contains("`/dashbord/:path*`"), "{line}");
    assert!(line.contains("did you mean `/dashboard`"), "{line}");
    names_files(line, &["app/dashboard/page.rs"]);
}

#[test]
fn a_middleware_fn_with_the_wrong_signature_lists_the_signatures_it_accepts() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "wrong_middleware");
    // A page's return type where a Middleware goes.
    write(
        &app,
        "middleware.rs",
        "pub fn middleware(_req: next::RequestHead) -> &'static str {\n    \"next\"\n}\n",
    );

    let stderr = build_fails(&app);
    let errors: String = stderr
        .lines()
        .filter(|l| l.starts_with("error"))
        .collect::<Vec<_>>()
        .join("\n");
    error_line(
        &errors,
        "`middleware.rs` has a `middleware` fn next.rs can't call",
    );
    for note in [
        "this `middleware` fn has the wrong signature",
        "pub fn middleware(req: next::RequestHead) -> Middleware",
        "middleware that can fail returns `next::Result<Middleware>` instead",
    ] {
        assert!(stderr.contains(note), "no `{note}` in:\n{stderr}");
    }
}

#[test]
fn instrumentation_fns_with_the_wrong_signature_list_the_signatures_they_accept() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "wrong_instrumentation");
    // `init` takes nothing, and `on_request_error` borrows what it's given.
    write(
        &app,
        "instrumentation.rs",
        "pub fn init(_port: u16) {}\n\n\
         pub fn on_request_error(_error: next::Error) {}\n",
    );

    let stderr = build_fails(&app);
    let errors: String = stderr
        .lines()
        .filter(|l| l.starts_with("error"))
        .collect::<Vec<_>>()
        .join("\n");
    error_line(
        &errors,
        "`instrumentation.rs` has an `init` fn next.rs can't call",
    );
    error_line(
        &errors,
        "`instrumentation.rs` has an `on_request_error` fn next.rs can't call",
    );
    for note in [
        "this `init` fn has the wrong signature",
        "an instrumentation.rs may export `pub fn init()`, which may be an `async fn`",
        "an `init` that can fail returns `next::Result<()>` instead",
        "this `on_request_error` fn has the wrong signature",
        "pub fn on_request_error(error: &next::Error, req: &next::RequestHead, ctx: &next::ErrorContext)",
    ] {
        assert!(stderr.contains(note), "no `{note}` in:\n{stderr}");
    }
}

#[test]
fn parallel_and_intercepting_route_folders_are_not_supported_in_v0_1() {
    let tmp = tempfile::tempdir().unwrap();
    let folders = [
        "app/@modal",
        "app/(.)photo",
        "app/feed/(..)photo",
        "app/feed/(..)(..)login",
        "app/(...)share",
    ];
    let pages: Vec<String> = folders.iter().map(|f| format!("{f}/page.rs")).collect();
    let pages: Vec<&str> = pages.iter().map(String::as_str).collect();
    let app = app_with_pages(tmp.path(), "slots", &pages);
    // A private folder isn't routed, so anything goes inside it.
    write(&app, "app/_lib/@x/helper.rs", "");

    let stderr = build_fails(&app);
    for folder in folders {
        let line = error_line(&stderr, &native(folder));
        assert!(line.contains("not supported in v0.1"), "{line}");
    }
    assert!(!stderr.contains(&native("app/_lib/@x")), "{stderr}");
}

#[test]
fn route_files_of_later_milestones_are_not_supported_yet() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "later");
    let files = ["app/template.rs", "app/blog/default.rs"];
    for file in files {
        write(&app, file, "");
    }
    // A private folder isn't routed, so its files are plain modules.
    write(&app, "app/_lib/template.rs", "");

    let stderr = build_fails(&app);
    for file in files {
        let line = error_line(&stderr, &native(file));
        assert!(line.contains("not supported yet"), "{line}");
    }
    assert!(
        !stderr.contains(&native("app/_lib/template.rs")),
        "{stderr}"
    );
}

#[test]
fn a_route_file_with_the_wrong_signature_names_its_file_and_the_signatures_it_accepts() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "signatures");
    write(
        &app,
        "app/blog/[slug]/page.rs",
        "use next::{Metadata, View, rsx};\n\npub fn page(slug: u32) -> impl View {\n    rsx! { h1 { {slug} } }\n}\n\n\
         pub fn metadata(slug: u32) -> Metadata {\n    Metadata { title: Some(slug.to_string().into()), ..Default::default() }\n}\n",
    );
    // A title where the whole Metadata goes.
    write(
        &app,
        "app/blog/layout.rs",
        "use next::{View, rsx};\n\npub fn layout() -> impl View {\n    rsx! { main {} }\n}\n\n\
         pub fn metadata() -> String {\n    \"Blog\".into()\n}\n",
    );
    write(
        &app,
        "app/blog/loading.rs",
        "use next::{View, rsx};\n\npub fn loading(label: &str) -> impl View {\n    rsx! { p { {label} } }\n}\n",
    );
    // The error by value, not borrowed.
    write(
        &app,
        "app/blog/error.rs",
        "use next::{Error, View, rsx};\n\npub fn error(error: Error) -> impl View {\n    rsx! { p { \"{error}\" } }\n}\n",
    );
    // Not-found pages take no params.
    write(
        &app,
        "app/blog/not_found.rs",
        "use next::{View, rsx};\n\npub fn not_found(slug: String) -> impl View {\n    rsx! { p { {slug} } }\n}\n",
    );
    // Neither do forbidden pages.
    write(
        &app,
        "app/blog/forbidden.rs",
        "use next::{View, rsx};\n\npub fn forbidden(slug: String) -> impl View {\n    rsx! { p { {slug} } }\n}\n",
    );
    // Copied from an error.rs: it isn't given an error.
    write(
        &app,
        "app/blog/unauthorized.rs",
        "use next::{Error, View, rsx};\n\npub fn unauthorized(error: &Error) -> impl View {\n    rsx! { p { \"{error}\" } }\n}\n",
    );
    // No error at all.
    write(
        &app,
        "app/global_error.rs",
        "use next::{View, rsx};\n\npub fn global_error() -> impl View {\n    rsx! { html { body { \"Oops\" } } }\n}\n",
    );

    let stderr = build_fails(&app);
    names_files(
        error_line(&stderr, "has a `page` fn next.rs can't call"),
        &["app/blog/[slug]/page.rs"],
    );
    names_files(
        error_line(&stderr, "has a `layout` fn next.rs can't call"),
        &["app/blog/layout.rs"],
    );
    names_files(
        error_line(&stderr, "has a `loading` fn next.rs can't call"),
        &["app/blog/loading.rs"],
    );
    names_files(
        error_line(&stderr, "has an `error` fn next.rs can't call"),
        &["app/blog/error.rs"],
    );
    names_files(
        error_line(&stderr, "has a `global_error` fn next.rs can't call"),
        &["app/global_error.rs"],
    );
    names_files(
        error_line(&stderr, "has a `not_found` fn next.rs can't call"),
        &["app/blog/not_found.rs"],
    );
    names_files(
        error_line(&stderr, "has a `forbidden` fn next.rs can't call"),
        &["app/blog/forbidden.rs"],
    );
    names_files(
        error_line(&stderr, "has an `unauthorized` fn next.rs can't call"),
        &["app/blog/unauthorized.rs"],
    );
    for file in ["app/blog/[slug]/page.rs", "app/blog/layout.rs"] {
        let needle = format!("`{}` has a `metadata` fn next.rs can't call", native(file));
        error_line(&stderr, &needle);
    }
    for signature in [
        "pub fn page() -> impl View",
        "pub fn page(params: Params) -> impl View",
        "pub fn layout(children: Children) -> impl View",
        "pub fn layout(params: Params, children: Children) -> impl View",
        "a page that can fail returns `next::Result<impl View>` instead",
        "a layout that can fail returns `next::Result<impl View>` instead",
        "pub fn loading() -> impl View",
        "a loading state that can fail returns `next::Result<impl View>` instead",
        "pub fn error(error: &next::Error) -> impl View",
        "an error page that can fail returns `next::Result<impl View>` instead",
        "pub fn global_error(error: &next::Error) -> impl View",
        "its view renders `html` and `body` itself",
        "pub fn not_found() -> impl View",
        "a not-found page that can fail returns `next::Result<impl View>` instead",
        "pub fn forbidden() -> impl View",
        "a forbidden page that can fail returns `next::Result<impl View>` instead",
        "pub fn unauthorized() -> impl View",
        "an unauthorized page that can fail returns `next::Result<impl View>` instead",
        "pub fn metadata() -> Metadata",
        "pub fn metadata(params: Params) -> Metadata",
        "metadata that can fail returns `next::Result<Metadata>` instead",
    ] {
        assert!(
            stderr.contains(signature),
            "`{signature}` not in:\n{stderr}"
        );
    }
}
