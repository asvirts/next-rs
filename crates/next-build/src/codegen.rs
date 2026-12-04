//! Turns the scanned `app/` tree into the generated routes file: a module
//! per `.rs` file, the `Route` enum and the app's entry point (ADR-0004).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use next_config::RouteSegment;

use crate::middleware::{self, Middleware};
use crate::names;
use crate::public::PublicFile;
use crate::scan::{Folder, Kind, ParamKind};

mod checks;

/// The Route files this milestone understands. They're server-only, so their
/// modules are left out of the Islands build (ADR-0009).
const ROUTE_FILES: [&str; 9] = [
    "error",
    "forbidden",
    "global_error",
    "layout",
    "loading",
    "not_found",
    "page",
    "route",
    "unauthorized",
];

/// The Route files whose fns may take their Segment's `Params`.
const TAKES_PARAMS: [&str; 3] = ["layout", "page", "route"];

/// The methods a route.rs may export, in the order the generated code looks
/// for them.
const METHODS: [&str; 7] = ["get", "head", "post", "put", "patch", "delete", "options"];

/// One part of a page's URL.
#[derive(Debug, Clone)]
enum Segment {
    /// A plain folder, by its name on disk.
    Static(String),
    /// `[x]`, `[...x]` or `[[...x]]`.
    Param(Param),
}

/// A dynamic Segment's param: a field of its `Params` and of its pages'
/// `Route` variants.
#[derive(Debug, Clone)]
struct Param {
    /// The folder's name on disk, such as `[...rest]`.
    folder: String,
    /// The field's name, such as `rest`.
    field: String,
    kind: ParamKind,
}

impl Param {
    /// The param of `folder`, a dynamic Segment of `kind`.
    fn new(folder: &Folder, kind: ParamKind) -> Result<Self, String> {
        let field = names::module(&folder.name).ok_or_else(|| unnamable(&folder.path))?;
        Ok(Self {
            folder: folder.name.clone(),
            field,
            kind,
        })
    }

    fn is_catch_all(&self) -> bool {
        match self.kind {
            ParamKind::Dynamic => false,
            ParamKind::CatchAll | ParamKind::OptionalCatchAll => true,
        }
    }

    /// The field's type: one segment's value, or a catch-all's list of them.
    fn ty(&self) -> &'static str {
        if self.is_catch_all() {
            "::std::vec::Vec<::std::string::String>"
        } else {
            "::std::string::String"
        }
    }
}

impl Segment {
    /// The segment as written on disk: `blog` or `[slug]`.
    fn name(&self) -> &str {
        match self {
            Self::Static(name) => name,
            Self::Param(param) => &param.folder,
        }
    }

    /// How specific the segment is, copied from Next: static segments match
    /// first, then `[x]`, then `[...x]`, then `[[...x]]`.
    fn rank(&self) -> (u8, &str) {
        match self {
            Self::Static(name) => (0, name),
            Self::Param(param) => match param.kind {
                ParamKind::Dynamic => (1, ""),
                ParamKind::CatchAll => (2, ""),
                ParamKind::OptionalCatchAll => (3, ""),
            },
        }
    }
}

/// A page or a route handler: a Route file that serves a URL, found by
/// walking the routed folders.
struct Routed {
    file: PathBuf,
    /// Its URL segments, from the root down.
    segments: Vec<Segment>,
    /// The module path of its `page` or `route` module.
    module: Vec<String>,
    /// The regions of the Segments it's in, from the root down.
    regions: Vec<Region>,
    serves: Serves,
}

/// What a [`Routed`] file serves.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Serves {
    /// A page, the `Route` variant it becomes.
    Page { variant: String },
    /// A route handler. `Route` lists pages only (#11).
    Handler,
}

impl Routed {
    fn params(&self) -> impl Iterator<Item = &Param> {
        params(&self.segments)
    }

    /// Its `Route` variant, if it's a page.
    fn variant(&self) -> Option<&str> {
        match &self.serves {
            Serves::Page { variant } => Some(variant),
            Serves::Handler => None,
        }
    }

    /// What it is, for messages: `page` or `route handler`.
    fn what(&self) -> &'static str {
        match self.serves {
            Serves::Page { .. } => "page",
            Serves::Handler => "route handler",
        }
    }
}

/// A Segment's region: what the Route files of one folder above a page wrap
/// around everything below it. Only folders with such a file have one.
///
/// The nesting copies Next's. From the outside in: the Segment's layout,
/// then its Error boundary (`error.rs`), then its loading
/// Suspense boundary (`loading.rs`), then its unauthorized, forbidden and
/// not-found boundaries (`unauthorized.rs`, `forbidden.rs`, `not_found.rs`),
/// then the page or the next Segment's region.
#[derive(Clone)]
struct Region {
    /// The module path of the folder.
    folder: Vec<String>,
    /// How many of the page's params its Segment's `Params` holds.
    params: usize,
    /// Whether it has a `layout.rs`.
    layout: bool,
    /// Whether it has an `error.rs`.
    error: bool,
    /// Whether it has a `loading.rs`.
    loading: bool,
    /// Whether it has a `not_found.rs`.
    not_found: bool,
    /// Whether it has a `forbidden.rs`.
    forbidden: bool,
    /// Whether it has an `unauthorized.rs`.
    unauthorized: bool,
}

pub(crate) fn generate(
    root: &Folder,
    public: &[PublicFile],
    config: &next_config::Config,
    middleware: Option<&Middleware>,
    instrumentation: Option<&Path>,
) -> Result<String, String> {
    let mut code = String::from(
        "// Generated by next_build::routes() from `app/` and `next.toml`. Do not edit.\n\n",
    );
    write_config(config, &mut code);
    let base = root.path.parent().unwrap_or(&root.path);
    code.push_str("/// The files under `app/`, one module each.\n");
    write_modules(root, "app", 0, &[], base, &mut code)?;
    if let Some(middleware) = middleware {
        write_middleware(middleware, &mut code);
    }
    if let Some(instrumentation) = instrumentation {
        write_instrumentation(instrumentation, &mut code);
    }

    let mut routed = Vec::new();
    collect_routed(root, &[], &["app".to_owned()], &[], &mut routed)?;
    // In Next's matching order, pages and route handlers together: the
    // matcher tries them in turn, so a static segment beats `[x]`, which
    // beats `[...x]`, which beats `[[...x]]`. It also puts `Home` first, so
    // the code reads like a sitemap.
    routed.sort_by(|a, b| {
        let a = a.segments.iter().map(Segment::rank);
        let b = b.segments.iter().map(Segment::rank);
        a.cmp(b)
    });
    checks::check_siblings(&routed)?;
    checks::check_urls(&routed)?;
    checks::check_public(&routed, public)?;
    if let Some(middleware) = middleware {
        let routes: Vec<middleware::Route> = routed
            .iter()
            .map(|routed| matcher_route(routed, base))
            .collect();
        middleware::check(middleware, &routes)?;
    }

    let pages: Vec<&Routed> = routed.iter().filter(|r| r.variant().is_some()).collect();
    write_route(&pages, base, &mut code);
    // An unmatched URL renders the root not_found.rs inside the root layout,
    // which only `app/layout.rs` is: with the root layouts in Route groups,
    // there's no telling which one, so the built-in 404 stays, as in Next.
    let unmatched = (root.file("layout").is_some() && root.file("not_found").is_some())
        .then(|| root_region(root));
    write_app(
        &routed,
        unmatched.as_ref(),
        root.file("global_error").is_some(),
        middleware,
        instrumentation.is_some(),
        &mut code,
    );
    Ok(code)
}

/// The module of the app's `middleware.rs`, server-only like the Route
/// files (ADR-0009), and the module its `middleware` fn is called through, so
/// a fn with the wrong signature is reported against the file, with the
/// signatures it accepts.
fn write_middleware(middleware: &Middleware, code: &mut String) {
    let message = format!(
        "`{}` has a `middleware` fn next.rs can't call",
        middleware::FILE_NAME
    );
    write!(
        code,
        "/// The app's `middleware.rs`.\n\
         #[cfg(not(next_islands))]\n\
         #[path = {:?}]\n\
         pub mod middleware;\n\
         #[cfg(not(next_islands))]\n\
         ::next::server::__private::middleware_fn!(__next_middleware, {message:?});\n\n",
        path_str(&middleware.path)
    )
    .unwrap();
}

/// The module of the app's `instrumentation.rs`, server-only like the Route
/// files (ADR-0009), and the modules its `init` and `on_request_error` are
/// called through, so a fn with the wrong signature is reported against the
/// file, with the signatures it accepts.
fn write_instrumentation(path: &Path, code: &mut String) {
    let message =
        |hook: &str| format!("`instrumentation.rs` has an `{hook}` fn next.rs can't call");
    write!(
        code,
        "/// The app's `instrumentation.rs`.\n\
         #[cfg(not(next_islands))]\n\
         #[path = {:?}]\n\
         pub mod instrumentation;\n\
         #[cfg(not(next_islands))]\n\
         ::next::server::__private::init_fn!(__next_init, {:?});\n\
         #[cfg(not(next_islands))]\n\
         ::next::server::__private::on_request_error_fn!(__next_on_request_error, {:?});\n\n",
        path_str(path),
        message("init"),
        message("on_request_error"),
    )
    .unwrap();
}

/// A page or route handler as `MATCHER` patterns are checked against it.
fn matcher_route(routed: &Routed, base: &Path) -> middleware::Route {
    let segments = routed
        .segments
        .iter()
        .map(|segment| match segment {
            Segment::Static(name) => RouteSegment::Static(name.clone()),
            Segment::Param(param) => match param.kind {
                ParamKind::Dynamic => RouteSegment::Dynamic,
                ParamKind::CatchAll => RouteSegment::CatchAll,
                ParamKind::OptionalCatchAll => RouteSegment::OptionalCatchAll,
            },
        })
        .collect();
    // Written as a pattern that matches it: `/blog/:slug`, `/docs/:rest+`.
    let pattern = if routed.segments.is_empty() {
        "/".to_owned()
    } else {
        routed
            .segments
            .iter()
            .map(|segment| match segment {
                Segment::Static(name) => format!("/{name}"),
                Segment::Param(param) => match param.kind {
                    ParamKind::Dynamic => format!("/:{}", param.field),
                    ParamKind::CatchAll => format!("/:{}+", param.field),
                    ParamKind::OptionalCatchAll => format!("/:{}*", param.field),
                },
            })
            .collect()
    };
    middleware::Route {
        segments,
        pattern,
        file: routed
            .file
            .strip_prefix(base)
            .unwrap_or(&routed.file)
            .to_owned(),
    }
}

/// The App config values the server and `Route` act on, as one constant
/// that `Route` writes and parses its paths with and `__next_app()` hands
/// the server, so the two always agree. Like `Route`, it isn't gated on the
/// Islands build.
fn write_config(config: &next_config::Config, code: &mut String) {
    write!(
        code,
        "/// The values of `next.toml` the app is served with.\n\
         #[doc(hidden)]\n\
         pub const __NEXT_CONFIG: ::next::server::__private::AppConfig = \
         ::next::server::__private::AppConfig {{\n    \
         trailing_slash: {},\n    \
         base_path: {:?},\n\
         }};\n\n",
        config.trailing_slash,
        config.base_path.as_deref().unwrap_or("")
    )
    .unwrap();
}

/// Declares `folder` as `pub mod name { .. }`, with a `#[path]` module for
/// each of its `.rs` files and a nested module for each sub-folder.
/// Every routed folder also gets its Segment's `Params`, built from
/// `segments`, the Segments above it. Paths in messages are relative to
/// `base`.
fn write_modules(
    folder: &Folder,
    name: &str,
    depth: usize,
    segments: &[Segment],
    base: &Path,
    code: &mut String,
) -> Result<(), String> {
    let indent = "    ".repeat(depth);
    let inner = "    ".repeat(depth + 1);
    if depth > 0 {
        writeln!(
            code,
            "{indent}#[doc = {:?}]",
            format!("The `{}` folder.", folder.name)
        )
        .unwrap();
    }
    writeln!(code, "{indent}pub mod {name} {{").unwrap();

    let mut segments = segments.to_vec();
    match folder.kind {
        Kind::Root | Kind::Group | Kind::Private => {}
        Kind::Static => segments.push(Segment::Static(folder.name.clone())),
        Kind::Param(kind) => segments.push(Segment::Param(Param::new(folder, kind)?)),
    }
    if folder.kind != Kind::Private {
        write_params(&segments, &inner, code);
    }

    // Folder and file names that clean up to the same module would clash.
    let mut taken: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut claim =
        |module: &str, path: &Path| match taken.insert(module.to_owned(), path.to_owned()) {
            Some(other) => Err(format!(
                "{} and {} both become the module `{module}`; rename one of them",
                other.display(),
                path.display()
            )),
            None => Ok(()),
        };

    for (stem, path) in &folder.files {
        let module = names::module(stem).ok_or_else(|| unnamable(path))?;
        claim(&module, path)?;
        let routed = folder.kind != Kind::Private && ROUTE_FILES.contains(&stem.as_str());
        if routed {
            writeln!(code, "{inner}#[cfg(not(next_islands))]").unwrap();
        }
        writeln!(
            code,
            "{inner}#[path = {:?}]\n{inner}pub mod {module};",
            path_str(path)
        )
        .unwrap();
        if routed {
            write_route_file_check(stem, path.strip_prefix(base).unwrap_or(path), &inner, code);
        }
    }
    for child in &folder.folders {
        let module = names::module(&child.name).ok_or_else(|| unnamable(&child.path))?;
        claim(&module, &child.path)?;
        write_modules(child, &module, depth + 1, &segments, base, code)?;
    }
    writeln!(code, "{indent}}}").unwrap();
    Ok(())
}

/// The module a Route file's fn is called through, so that a fn with the
/// wrong signature is reported against its Route `file`, with the signatures
/// it accepts, rather than only against generated code.
fn write_route_file_check(stem: &str, file: &Path, indent: &str, code: &mut String) {
    // Braces are format placeholders in a diagnostic message.
    let file = path_str(file).replace('{', "{{").replace('}', "}}");
    let article = |name: &str| {
        if name.starts_with(['a', 'e', 'i', 'o', 'u']) {
            "an"
        } else {
            "a"
        }
    };
    // A route.rs has a fn per method, each optional.
    if stem == "route" {
        let methods: Vec<String> = METHODS
            .iter()
            .map(|method| {
                let article = article(method);
                let message = format!("`{file}` has {article} `{method}` fn next.rs can't call");
                format!("{method}: {message:?}")
            })
            .collect();
        writeln!(
            code,
            "{indent}#[cfg(not(next_islands))]\n\
             {indent}::next::server::__private::route_fn!(__next_route, super::Params, {});",
            methods.join(", ")
        )
        .unwrap();
        return;
    }
    let article = article(stem);
    let message = format!("`{file}` has {article} `{stem}` fn next.rs can't call");
    let params = if TAKES_PARAMS.contains(&stem) {
        " super::Params,"
    } else {
        ""
    };
    writeln!(
        code,
        "{indent}#[cfg(not(next_islands))]\n\
         {indent}::next::server::__private::{stem}_fn!(__next_{stem},{params} {message:?});"
    )
    .unwrap();
    // A layout.rs or page.rs may export `metadata` too.
    if TAKES_PARAMS.contains(&stem) {
        let message = format!("`{file}` has a `metadata` fn next.rs can't call");
        writeln!(
            code,
            "{indent}#[cfg(not(next_islands))]\n\
             {indent}::next::server::__private::metadata_fn!(\
             __next_{stem}_metadata, super::Params, {message:?});"
        )
        .unwrap();
    }
}

fn collect_routed(
    folder: &Folder,
    segments: &[Segment],
    module: &[String],
    regions: &[Region],
    routed: &mut Vec<Routed>,
) -> Result<(), String> {
    let mut segments = segments.to_vec();
    match folder.kind {
        Kind::Private => return Ok(()),
        Kind::Static => segments.push(Segment::Static(folder.name.clone())),
        Kind::Root | Kind::Group => {}
        Kind::Param(kind) => {
            let param = Param::new(folder, kind)?;
            if params(&segments).any(|p| p.field == param.field) {
                return Err(format!(
                    "{} repeats the param `{}` of a folder above it; rename one of them",
                    folder.path.display(),
                    param.field
                ));
            }
            segments.push(Segment::Param(param));
        }
    }

    // It replaces the root layout, so only the root of `app/` has one, as
    // in Next.
    if folder.kind != Kind::Root
        && let Some(file) = folder.file("global_error")
    {
        return Err(format!(
            "{} isn't at the root of `app/`; `global_error.rs` replaces the root layout, \
             so it belongs only at `app/global_error.rs`",
            file.display()
        ));
    }

    let mut regions = regions.to_vec();
    let region = Region::new(folder, module, params(&segments).count());
    if region.layout
        || region.error
        || region.loading
        || region.not_found
        || region.forbidden
        || region.unauthorized
    {
        regions.push(region);
    }
    let has_root_layout = regions.iter().any(|r| r.layout);
    // Every boundary renders inside a complete document, as a page does.
    for (stem, what) in [
        ("error", "error page"),
        ("loading", "loading state"),
        ("not_found", "not-found page"),
        ("forbidden", "forbidden page"),
        ("unauthorized", "unauthorized page"),
    ] {
        if let Some(file) = folder.file(stem)
            && !has_root_layout
        {
            return Err(missing_root_layout(file, what));
        }
    }
    // As in Next, a Segment answers its URL with a page or a route handler.
    if let (Some(page), Some(route)) = (folder.file("page"), folder.file("route")) {
        return Err(format!(
            "{} and {} are in one folder; a Segment serves its URL with a page or a route \
             handler, not both, so move one of them",
            page.display(),
            route.display()
        ));
    }
    let last = segments.len().saturating_sub(1);
    let below_catch_all = segments[..last]
        .iter()
        .any(|s| matches!(s, Segment::Param(p) if p.is_catch_all()));
    if let Some(file) = folder.file("page") {
        if !has_root_layout {
            return Err(missing_root_layout(file, "page"));
        }
        if below_catch_all {
            return Err(format!(
                "{} is below a catch-all Segment; `[...x]` and `[[...x]]` must be the last \
                 part of a page's URL",
                file.display()
            ));
        }
        let names: Vec<String> = segments.iter().map(|s| s.name().to_owned()).collect();
        let variant = names::variant(&names).ok_or_else(|| {
            format!(
                "can't name a Route for {}: its URL `{}` doesn't start with a letter; \
                 rename its first folder",
                file.display(),
                pattern(&segments)
            )
        })?;
        routed.push(Routed {
            file: file.to_owned(),
            segments: segments.clone(),
            module: child_path(module, "page"),
            regions: regions.clone(),
            serves: Serves::Page { variant },
        });
    }
    // A route handler answers raw HTTP, so it needs no root layout, as in
    // Next.
    if let Some(file) = folder.file("route") {
        if below_catch_all {
            return Err(format!(
                "{} is below a catch-all Segment; `[...x]` and `[[...x]]` must be the last \
                 part of a route handler's URL",
                file.display()
            ));
        }
        routed.push(Routed {
            file: file.to_owned(),
            segments: segments.clone(),
            module: child_path(module, "route"),
            regions: Vec::new(),
            serves: Serves::Handler,
        });
    }

    for child in &folder.folders {
        let child_module = names::module(&child.name).ok_or_else(|| unnamable(&child.path))?;
        let child_module = child_path(module, &child_module);
        collect_routed(child, &segments, &child_module, &regions, routed)?;
    }
    Ok(())
}

impl Region {
    /// The region of `folder`, whose module path is `module` and whose
    /// Segment's `Params` holds `params` of a page's params.
    fn new(folder: &Folder, module: &[String], params: usize) -> Self {
        Self {
            folder: module.to_vec(),
            params,
            layout: folder.file("layout").is_some(),
            error: folder.file("error").is_some(),
            loading: folder.file("loading").is_some(),
            not_found: folder.file("not_found").is_some(),
            forbidden: folder.file("forbidden").is_some(),
            unauthorized: folder.file("unauthorized").is_some(),
        }
    }

    /// The calls that start this region's parts on `parts`, from the inside
    /// out, each given the `children` the one before returned; `params` are
    /// the layout's `Params` fields. With `loading` false, the loading
    /// boundary is left out. With `own`, the region is the page's own
    /// Segment's.
    fn wrap(&self, params: impl Iterator<Item = String>, loading: bool, own: bool) -> Vec<String> {
        let folder = self.folder.join("::");
        let mut calls = Vec::new();
        if self.not_found {
            calls.push(format!(
                "parts.not_found_boundary(\
                 || {folder}::__next_not_found::call({folder}::not_found::not_found), children)"
            ));
        }
        if self.forbidden {
            calls.push(format!(
                "parts.forbidden_boundary(\
                 || {folder}::__next_forbidden::call({folder}::forbidden::forbidden), children)"
            ));
        }
        if self.unauthorized {
            calls.push(format!(
                "parts.unauthorized_boundary(\
                 || {folder}::__next_unauthorized::call({folder}::unauthorized::unauthorized), \
                 children)"
            ));
        }
        if self.loading && loading {
            calls.push(format!(
                "parts.loading_boundary(\
                 {folder}::__next_loading::call({folder}::loading::loading), children)"
            ));
        }
        if self.error {
            calls.push(format!(
                "parts.error_boundary(\
                 |__error| {folder}::__next_error::call({folder}::error::error, __error), \
                 children)"
            ));
        }
        if self.layout {
            let params: Vec<String> = params.collect();
            let layout_params = params_value(&folder, params.iter().cloned());
            let metadata = metadata(&folder, "layout", params_value(&folder, params.into_iter()));
            calls.push(format!(
                "parts.layout({metadata}, {own}, \
                 {folder}::__next_layout::call({folder}::layout::layout, {layout_params}, children))"
            ));
        }
        calls
    }
}

/// The root Segment's region.
fn root_region(root: &Folder) -> Region {
    Region::new(root, &["app".to_owned()], 0)
}

/// A routed folder's `Params`: the params of every Segment from the root
/// down to it. It isn't gated on the Islands build (ADR-0009).
fn write_params(segments: &[Segment], indent: &str, code: &mut String) {
    let doc = format!(
        "The params of `{}`, from the root down to this Segment.",
        pattern(segments)
    );
    writeln!(
        code,
        "{indent}#[doc = {doc:?}]\n\
         {indent}#[derive(Debug, Clone, PartialEq, Eq, Hash)]\n\
         {indent}pub struct Params {{"
    )
    .unwrap();
    for param in params(segments) {
        writeln!(
            code,
            "{indent}    #[doc = {:?}]\n{indent}    pub {}: {},",
            field_doc(param),
            param.field,
            param.ty()
        )
        .unwrap();
    }
    writeln!(code, "{indent}}}").unwrap();
}

/// The `Route` enum. It isn't gated on the Islands build, because `Link`
/// needs it there (ADR-0009).
fn write_route(pages: &[&Routed], base: &Path, code: &mut String) {
    code.push_str(
        "\n/// Every page in the app, one variant each, named from its URL.\n\
         ///\n\
         /// `Display` gives the page's encoded path and [`Route::parse`] goes the other way.\n\
         #[derive(Debug, Clone, PartialEq, Eq, Hash)]\n\
         pub enum Route {\n",
    );
    for page in pages {
        let file = page.file.strip_prefix(base).unwrap_or(&page.file);
        let doc = format!("`{}`, from `{}`.", pattern(&page.segments), path_str(file));
        writeln!(code, "    #[doc = {doc:?}]").unwrap();
        let variant = page.variant().expect("`Route` lists pages");
        if page.params().next().is_none() {
            writeln!(code, "    {variant},").unwrap();
            continue;
        }
        writeln!(code, "    {variant} {{").unwrap();
        for param in page.params() {
            writeln!(
                code,
                "        #[doc = {:?}]\n        {}: {},",
                field_doc(param),
                param.field,
                param.ty()
            )
            .unwrap();
        }
        writeln!(code, "    }},").unwrap();
    }
    code.push_str("}\n\n");

    // One arm per page, in matching order, so the first page that matches
    // wins as in Next.
    let mut arms = String::new();
    for page in pages {
        writeln!(
            arms,
            "            {} => ::core::option::Option::Some(Self::{}{}),",
            arm_pattern(page),
            page.variant().expect("`Route` lists pages"),
            fields(page, captured)
        )
        .unwrap();
    }
    write!(
        code,
        "impl Route {{\n    \
         /// The Route for an encoded request path such as `/about`, or `None` if no page\n    \
         /// serves it. Paths match exactly, as `Display` writes them: `/about/` isn't\n    \
         /// `/about`, and with `trailing_slash` in next.toml, only `/about/` is.\n    \
         /// Params are percent-decoded.\n    \
         pub fn parse(path: &str) -> ::core::option::Option<Self> {{\n        \
         let segments = ::next::server::__private::route_segments(&__NEXT_CONFIG, path)?;\n        \
         let segments: ::std::vec::Vec<&str> =\n            \
         segments.iter().map(::std::string::String::as_str).collect();\n        \
         match segments.as_slice() {{\n{arms}            \
         _ => ::core::option::Option::None,\n        }}\n    }}\n\n    \
         /// This Route with `pairs` as its query string, such as `/search?q=rust`.\n    \
         pub fn query<K: ::core::fmt::Display, V: ::core::fmt::Display>(\n        \
         &self,\n        \
         pairs: impl ::core::iter::IntoIterator<Item = (K, V)>,\n    \
         ) -> ::next::Href {{\n        \
         ::next::server::__private::href(self).query(pairs)\n    }}\n\n    \
         /// This Route with `fragment` as its hash, such as `/docs#install`.\n    \
         pub fn hash(&self, fragment: impl ::core::convert::AsRef<str>) -> ::next::Href {{\n        \
         ::next::server::__private::href(self).hash(fragment)\n    }}\n}}\n\n"
    )
    .unwrap();

    let display = if pages.is_empty() {
        "match *self {}".to_owned()
    } else {
        let mut arms = String::from("match self {\n");
        for page in pages {
            let mut statics = Vec::new();
            let mut rest = None;
            for segment in &page.segments {
                match segment {
                    Segment::Static(name) => statics.push(format!("{name:?}")),
                    Segment::Param(param) if param.is_catch_all() => rest = Some(&param.field),
                    Segment::Param(param) => statics.push(format!("{}.as_str()", param.field)),
                }
            }
            let segments = match rest {
                None => format!("[{}]", statics.join(", ")),
                Some(rest) if statics.is_empty() => {
                    format!("{rest}.iter().map(::std::string::String::as_str)")
                }
                Some(rest) => format!(
                    "[{}].into_iter().chain({rest}.iter().map(::std::string::String::as_str))",
                    statics.join(", ")
                ),
            };
            writeln!(
                arms,
                "            Self::{}{} => ::next::server::__private::write_path(f, &__NEXT_CONFIG, {segments}),",
                page.variant().expect("`Route` lists pages"),
                fields(page, |_| String::new())
            )
            .unwrap();
        }
        arms.push_str("        }");
        arms
    };
    write!(
        code,
        "impl ::core::fmt::Display for Route {{\n    \
         fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {{\n        \
         {display}\n    }}\n}}\n\n\
         impl ::next::server::IntoPath for Route {{\n    \
         fn into_path(self) -> ::std::string::String {{\n        \
         ::std::string::ToString::to_string(&self)\n    }}\n}}\n\n\
         impl ::next::server::IntoPath for &Route {{\n    \
         fn into_path(self) -> ::std::string::String {{\n        \
         ::std::string::ToString::to_string(self)\n    }}\n}}\n\n\
         /// A Route is an `Href` without a query or a hash, so anything that takes\n\
         /// `impl IntoHref`, such as `Link`'s `href` and `Redirect::to`, takes a\n\
         /// Route too.\n\
         impl ::core::convert::From<Route> for ::next::Href {{\n    \
         fn from(route: Route) -> Self {{\n        \
         ::next::server::__private::href(&route)\n    }}\n}}\n\n\
         impl ::core::convert::From<&Route> for ::next::Href {{\n    \
         fn from(route: &Route) -> Self {{\n        \
         ::next::server::__private::href(route)\n    }}\n}}\n\n\
         /// Middleware rewrites and redirects to a Route.\n\
         impl ::core::convert::From<Route> for ::next::middleware::Target {{\n    \
         fn from(route: Route) -> Self {{\n        \
         ::next::server::__private::href(&route).into()\n    }}\n}}\n\n\
         impl ::core::convert::From<&Route> for ::next::middleware::Target {{\n    \
         fn from(route: &Route) -> Self {{\n        \
         ::next::server::__private::href(route).into()\n    }}\n}}\n\n\
         impl ::next::IntoHref for Route {{\n    \
         fn into_href(self) -> ::next::Href {{\n        \
         ::next::server::__private::href(&self)\n    }}\n}}\n\n\
         impl ::next::IntoHref for &Route {{\n    \
         fn into_href(self) -> ::next::Href {{\n        \
         ::next::server::__private::href(self)\n    }}\n}}\n"
    )
    .unwrap();
}

/// The app's entry point, which the Adapters' entry crates and
/// `next_test::app!()` call, and the matcher it routes with: `routed`, the
/// pages and route handlers, in matching order, with the same patterns as
/// `Route::parse`, so the server and `Route` always agree about a page. With
/// `unmatched`, the root Segment's region, a URL nothing matches renders its
/// not_found.rs inside its layout. With `global_error`, the app renders
/// `app/global_error.rs` for a failure no error.rs caught.
fn write_app(
    routed: &[Routed],
    unmatched: Option<&Region>,
    global_error: bool,
    middleware: Option<&Middleware>,
    instrumentation: bool,
    code: &mut String,
) {
    let clone = |param: &Param| {
        format!(
            "{}: ::core::clone::Clone::clone(&{})",
            param.field, param.field
        )
    };
    // One arm per page or route handler, in matching order, so the first
    // that matches wins as in Next.
    let mut find = String::new();
    for routed in routed {
        let value = match routed.variant() {
            Some(variant) => format!(
                "{{
                let route = Route::{variant}{};
                \
                 ::next::server::Matched::Page(::next::server::Page::new(move |parts| \
                 __next_render(route, parts)).with_route({:?}))
            }}",
                fields(routed, captured),
                pattern(&routed.segments)
            ),
            None => {
                let folder = folder(&routed.module);
                let params = routed
                    .params()
                    .map(|param| format!("{}: {}", param.field, captured(param)));
                format!(
                    "::next::server::Matched::RouteHandler({folder}::__next_route::handler({}).with_route({:?}))",
                    params_value(&folder, params),
                    pattern(&routed.segments)
                )
            }
        };
        writeln!(
            find,
            "        {} => ::core::option::Option::Some({value}),",
            arm_pattern(routed)
        )
        .unwrap();
    }
    let mut arms = String::new();
    for page in routed.iter().filter(|r| r.variant().is_some()) {
        let page_folder = folder(&page.module);
        let page_params = params_value(&page_folder, page.params().map(clone));
        let metadata = metadata(
            &page_folder,
            "page",
            params_value(&page_folder, page.params().map(clone)),
        );
        // What middleware returned for the URL renders in place of the page,
        // which then never runs.
        let mut calls = vec![format!(
            "match parts.instead_of_page() {{\n    \
             ::core::option::Option::Some(__children) => __children,\n    \
             ::core::option::Option::None => parts.page({metadata}, \
             {page_folder}::__next_page::call({page_folder}::page::page, {page_params})),\n}}"
        )];
        // Each region wraps the `children` the one below it returned, from
        // the inside out (see `Region`).
        for region in page.regions.iter().rev() {
            let params = page.params().take(region.params).map(clone);
            let own = region.folder.as_slice() == &page.module[..page.module.len() - 1];
            calls.extend(region.wrap(params, true, own));
        }
        writeln!(
            arms,
            "        Route::{}{} => {{\n{}        }}",
            page.variant().expect("only pages render"),
            fields(page, |_| String::new()),
            start(&calls, "            ")
        )
        .unwrap();
    }
    // In place of a page, NotFound for the root not-found boundary to catch.
    // The root loading state is left out: with the page known to be missing,
    // there's nothing to wait for, and the 404 must be in the Shell.
    let unmatched = match unmatched {
        Some(root) => {
            let mut calls = vec!["parts.unmatched()".to_owned()];
            calls.extend(root.wrap(std::iter::empty(), false, false));
            write!(
                code,
                "\n/// Starts what an unmatched URL renders: the root not_found.rs inside\n\
                 /// the root layout, with the root Error boundary around it.\n\
                 #[cfg(not(next_islands))]\n\
                 fn __next_render_unmatched(parts: &mut ::next::server::__private::Parts) -> ::next::Children {{\n\
                 {}}}\n",
                start(&calls, "    ")
            )
            .unwrap();
            "\n    .with_unmatched(|| ::next::server::Page::new(__next_render_unmatched))"
        }
        None => "",
    };
    let global_error = if global_error {
        "\n    .with_global_error(|__error| {\n        \
         app::__next_global_error::call(app::global_error::global_error, __error)\n    \
         })"
    } else {
        ""
    };
    let middleware = match middleware {
        Some(middleware) => {
            let matcher = if middleware.matcher.is_some() {
                "::core::option::Option::Some(middleware::MATCHER)"
            } else {
                "::core::option::Option::None"
            };
            format!(
                "\n    .with_middleware(\n        \
                 |__req| __next_middleware::call(middleware::middleware, __req),\n        \
                 {matcher},\n    )"
            )
        }
        None => String::new(),
    };
    // Each export is optional, so it's found by block-scoped glob shadowing,
    // as `metadata` is (see `metadata`).
    let instrumentation = if instrumentation {
        let found = |hook: &str| {
            format!(
                "{{ #[allow(unused_imports)] use ::next::server::__private::no_instrumentation::*; \
                 {{ #[allow(unused_imports)] use instrumentation::*; {hook} }} }}"
            )
        };
        format!(
            "\n    .with_instrumentation(\n        \
             || __next_init::call({}),\n        \
             |__error, __req, __ctx| __next_on_request_error::call({}, __error, __req, __ctx),\n    )",
            found("init"),
            found("on_request_error")
        )
    } else {
        String::new()
    };
    write!(
        code,
        "\n/// The app's pages. The Adapters' entry crates and `next_test::app!()` call this.\n\
         #[doc(hidden)]\n\
         #[cfg(not(next_islands))]\n\
         pub fn __next_app() -> ::next::App {{\n    \
         ::next::App::new(__next_find)\n    .with_config(__NEXT_CONFIG){unmatched}{global_error}{middleware}{instrumentation}\n}}\n\n\
         /// The page or route handler that serves an encoded request path, matched\n\
         /// in Next's order: static Segments first, then `[x]`, `[...x]` and\n\
         /// `[[...x]]`. Its patterns are `Route::parse`'s, with the route handlers'\n\
         /// among them.\n\
         #[cfg(not(next_islands))]\n\
         fn __next_find(path: &str) -> ::core::option::Option<::next::server::Matched> {{\n    \
         let segments = ::next::server::__private::route_segments(&__NEXT_CONFIG, path)?;\n    \
         let segments: ::std::vec::Vec<&str> =\n        \
         segments.iter().map(::std::string::String::as_str).collect();\n    \
         match segments.as_slice() {{\n{find}        \
         _ => ::core::option::Option::None,\n    }}\n}}\n\n\
         /// Starts a page, then its Segments' regions from the innermost out: each\n\
         /// not-found boundary, loading boundary, Error boundary and layout wraps the\n\
         /// `Children` of the one before, and each layout is given its Segment's\n\
         /// `Params`. They all run concurrently, and so do the page's and layouts'\n\
         /// `metadata` exports.\n\
         #[cfg(not(next_islands))]\n\
         fn __next_render(route: Route, parts: &mut ::next::server::__private::Parts) -> ::next::Children {{\n    \
         match route {{\n{arms}    }}\n}}\n"
    )
    .unwrap();
}

/// The slice pattern, with its guard, that matches the URL segments of
/// `routed`: `["blog", slug]`, or `[rest @ ..] if !rest.is_empty()` for a
/// catch-all.
fn arm_pattern(routed: &Routed) -> String {
    let mut pattern = Vec::new();
    let mut guard = String::new();
    for segment in &routed.segments {
        match segment {
            Segment::Static(name) => pattern.push(format!("{name:?}")),
            Segment::Param(param) if param.is_catch_all() => {
                pattern.push(format!("{} @ ..", param.field));
                if param.kind == ParamKind::CatchAll {
                    guard = format!(" if !{}.is_empty()", param.field);
                }
            }
            Segment::Param(param) => pattern.push(param.field.clone()),
        }
    }
    format!("[{}]{guard}", pattern.join(", "))
}

/// The value of `param`, from what [`arm_pattern`] bound it to.
fn captured(param: &Param) -> String {
    if param.is_catch_all() {
        format!(
            "{}.iter().map(|s| ::std::string::ToString::to_string(*s)).collect()",
            param.field
        )
    } else {
        format!("::std::string::ToString::to_string(*{})", param.field)
    }
}

/// The statements that run each of `calls`, which start a part on `parts`,
/// the first innermost, each given the `children` the one before returned,
/// ending with the outermost's `Children`. Each line starts with `indent`.
fn start(calls: &[String], indent: &str) -> String {
    let (root, inner) = calls.split_last().expect("a page is always started");
    let mut body = String::new();
    for call in inner {
        writeln!(body, "{indent}let children = {call};").unwrap();
    }
    writeln!(body, "{indent}{root}").unwrap();
    body
}

/// The call to the `metadata` export of the `stem` Route file in the folder
/// module `folder`, with its `Params` value `params`: `None` if it has none.
///
/// The export is optional, so it's found by block-scoped glob shadowing
/// (ADR-0004): a glob of the default, `NoMetadata`, in an outer block, then a
/// glob of the Route file's module in an inner one, whose `pub fn metadata`,
/// if it has one, shadows the default. The call is outside both blocks, so
/// nothing the Route file exports can shadow the paths in it.
fn metadata(folder: &str, stem: &str, params: String) -> String {
    format!(
        "{folder}::__next_{stem}_metadata::call({{ \
         #[allow(unused_imports)] use ::next::server::__private::no_metadata::*; \
         {{ #[allow(unused_imports)] use {folder}::{stem}::*; metadata }} }}, {params})"
    )
}

/// The `Params` value of the folder module `folder`, from its `fields`
/// (`name: value`).
fn params_value(folder: &str, fields: impl Iterator<Item = String>) -> String {
    let fields: Vec<String> = fields.collect();
    format!("{folder}::Params {{ {} }}", fields.join(", "))
}

/// The module path of the folder holding the Route file `module`.
fn folder(module: &[String]) -> String {
    module[..module.len() - 1].join("::")
}

/// A page's variant fields as a pattern or struct literal: ` { a, b }`, with
/// `value` giving each field's value (or nothing for shorthand), and nothing
/// for a unit variant.
fn fields(page: &Routed, value: impl Fn(&Param) -> String) -> String {
    let fields: Vec<String> = page
        .params()
        .map(|param| match value(param) {
            v if v.is_empty() => param.field.clone(),
            v => format!("{}: {v}", param.field),
        })
        .collect();
    if fields.is_empty() {
        String::new()
    } else {
        format!(" {{ {} }}", fields.join(", "))
    }
}

/// The params among `segments`.
fn params(segments: &[Segment]) -> impl Iterator<Item = &Param> {
    segments.iter().filter_map(|s| match s {
        Segment::Param(param) => Some(param),
        Segment::Static(_) => None,
    })
}

/// A page's URL as written on disk, for docs and messages: `/blog/[slug]`.
fn pattern(segments: &[Segment]) -> String {
    if segments.is_empty() {
        return "/".to_owned();
    }
    segments.iter().map(|s| format!("/{}", s.name())).collect()
}

fn field_doc(param: &Param) -> String {
    match param.kind {
        ParamKind::Dynamic => format!("The segment `{}` matched.", param.folder),
        ParamKind::CatchAll => format!("The segments `{}` matched: one or more.", param.folder),
        ParamKind::OptionalCatchAll => {
            format!("The segments `{}` matched: possibly none.", param.folder)
        }
    }
}

fn child_path(parent: &[String], name: &str) -> Vec<String> {
    let mut path = parent.to_vec();
    path.push(name.to_owned());
    path
}

/// The error for a Route `file` with no root layout at or above it; `what`
/// names the file's kind, such as `page`.
fn missing_root_layout(file: &Path, what: &str) -> String {
    format!(
        "missing root layout for {}; every {what} needs a `layout.rs` that renders \
         `html` and `body` above it, in `app/` or in its Route group",
        file.display()
    )
}

fn unnamable(path: &Path) -> String {
    format!(
        "can't make a Rust module name from {}; rename it to use letters, digits, `-` or `_`",
        path.display()
    )
}

fn path_str(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn param(kind: ParamKind) -> Segment {
        Segment::Param(Param {
            folder: "[x]".to_owned(),
            field: "x".to_owned(),
            kind,
        })
    }

    // Next rejects `[...x]` and `[[...x]]` as siblings, so no app can show
    // this order through a request; it still decides the generated order.
    #[test]
    fn segments_rank_as_in_next() {
        let ranked = [
            Segment::Static("a".to_owned()),
            Segment::Static("b".to_owned()),
            param(ParamKind::Dynamic),
            param(ParamKind::CatchAll),
            param(ParamKind::OptionalCatchAll),
        ];
        assert!(ranked.windows(2).all(|w| w[0].rank() < w[1].rank()));
    }
}
