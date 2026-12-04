//! [`Metadata`]: what a layout's or page's optional `metadata` export
//! returns, how the metadata of a page's layouts and the page itself is
//! resolved into one, and the tags it puts in the document's `<head>`.
//!
//! Resolution copies Next's: fields merge shallowly from the root layout
//! down to the page, a layout's title template applies to the titles of the
//! Segments below it, an absolute title skips templates, and Open Graph and
//! Twitter fall back to each other and to the title and description.

use std::sync::{Arc, Mutex};

use next_view::Html;

use crate::Href;

/// What a layout.rs or page.rs exports from its optional `metadata` fn: the
/// page's title, description and social tags, which next.rs writes into the
/// document's `<head>`.
///
/// Every field is optional, and a page's layouts and the page itself each
/// set what they like: they're merged from the root layout down, each field
/// a Segment sets replacing the one from above whole.
///
/// ```ignore
/// use next::Metadata;
///
/// pub fn metadata() -> Metadata {
///     Metadata {
///         title: Some("About".into()),
///         description: Some("Who we are.".into()),
///         ..Default::default()
///     }
/// }
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Metadata {
    /// The origin, and optional base path, that `canonical`, the Open Graph
    /// `url` and image paths starting with `/` are made absolute against,
    /// such as `https://acme.com`. Without one, they're written as paths.
    /// A `Route` is already written with the app's `base_path`, so this
    /// shouldn't repeat it.
    pub metadata_base: Option<String>,
    /// The `<title>`: plain, a template for the Segments below with a
    /// default, or absolute. See [`Title`].
    pub title: Option<Title>,
    /// `<meta name="description">`.
    pub description: Option<String>,
    /// `<meta name="application-name">`.
    pub application_name: Option<String>,
    /// `<meta name="author">` and `<link rel="author">`, one each per author.
    pub authors: Option<Vec<Author>>,
    /// `<meta name="keywords">`, joined with commas.
    pub keywords: Option<Vec<String>>,
    /// `<meta name="robots">`. Not-found, forbidden and unauthorized pages
    /// are always `noindex`.
    pub robots: Option<Robots>,
    /// `<link rel="canonical">`, to a page of the app, written absolute
    /// against `metadata_base`: `Some(Route::About.into())`.
    pub canonical: Option<Href>,
    /// The Open Graph tags, `og:*`.
    pub open_graph: Option<OpenGraph>,
    /// The Twitter card tags, `twitter:*`.
    pub twitter: Option<Twitter>,
    /// Any other `<meta name=".." content="..">` tags, as `(name, content)`
    /// pairs. A Segment's pairs replace those of the same name from above,
    /// and add to the rest.
    pub other: Option<Vec<(String, String)>>,
}

/// A page's `<title>`, as [`Metadata::title`] sets it.
///
/// A plain title converts from a string: `Some("About".into())`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Title {
    /// A title, which the nearest template from a layout above fills in.
    Plain(String),
    /// A layout's template for the titles of the Segments below it, with
    /// `%s` where their title goes, and the title used when none of them
    /// sets one. As in Next, it doesn't apply to the page in the layout's
    /// own Segment.
    Template {
        /// The template, such as `"%s | Acme"`.
        template: String,
        /// The title when nothing below sets one, such as `"Acme"`.
        default: String,
    },
    /// A title written as is, which skips the templates above it.
    Absolute(String),
}

impl Title {
    /// A template for the titles below, with `%s` where they go, and the
    /// title used when none of them sets one.
    pub fn template(template: impl Into<String>, default: impl Into<String>) -> Self {
        Self::Template {
            template: template.into(),
            default: default.into(),
        }
    }

    /// A title that skips the templates above it.
    pub fn absolute(title: impl Into<String>) -> Self {
        Self::Absolute(title.into())
    }
}

impl From<&str> for Title {
    fn from(title: &str) -> Self {
        Self::Plain(title.to_owned())
    }
}

impl From<String> for Title {
    fn from(title: String) -> Self {
        Self::Plain(title)
    }
}

/// One of a page's authors.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Author {
    /// `<meta name="author">`.
    pub name: Option<String>,
    /// `<link rel="author">`.
    pub url: Option<String>,
}

/// What `<meta name="robots">` tells search engines.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Robots {
    /// `index` or `noindex`.
    pub index: Option<bool>,
    /// `follow` or `nofollow`.
    pub follow: Option<bool>,
}

/// The Open Graph tags. Without a title or description, they take the
/// page's, as in Next.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpenGraph {
    /// `og:title`.
    pub title: Option<String>,
    /// `og:description`.
    pub description: Option<String>,
    /// `og:url`, to a page of the app, written absolute against
    /// `metadata_base`: `Some(Route::About.into())`.
    pub url: Option<Href>,
    /// `og:site_name`.
    pub site_name: Option<String>,
    /// `og:locale`, such as `en_US`.
    pub locale: Option<String>,
    /// `og:type`, such as `website` or `article`.
    pub kind: Option<String>,
    /// `og:image`, each with its `og:image:*` tags.
    pub images: Option<Vec<Image>>,
}

/// The Twitter card tags. What they don't set they take from the Open Graph
/// tags, and then from the page's title and description, as in Next.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Twitter {
    /// `twitter:card`. Without one, it's `summary_large_image` if there's an
    /// image and `summary` if not.
    pub card: Option<TwitterCard>,
    /// `twitter:site`, the site's handle.
    pub site: Option<String>,
    /// `twitter:creator`, the author's handle.
    pub creator: Option<String>,
    /// `twitter:title`.
    pub title: Option<String>,
    /// `twitter:description`.
    pub description: Option<String>,
    /// `twitter:image`, each with its `twitter:image:*` tags.
    pub images: Option<Vec<Image>>,
}

/// The kind of Twitter card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TwitterCard {
    /// `summary`.
    Summary,
    /// `summary_large_image`.
    SummaryLargeImage,
    /// `app`.
    App,
    /// `player`.
    Player,
}

impl TwitterCard {
    fn as_str(self) -> &'static str {
        match self {
            Self::Summary => "summary",
            Self::SummaryLargeImage => "summary_large_image",
            Self::App => "app",
            Self::Player => "player",
        }
    }
}

/// An Open Graph or Twitter image. It converts from its URL:
/// `"/og.png".into()`. A URL starting with `/` is written absolute against
/// `metadata_base`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Image {
    /// The image's URL.
    pub url: String,
    /// Its width in pixels.
    pub width: Option<u32>,
    /// Its height in pixels.
    pub height: Option<u32>,
    /// Its alt text.
    pub alt: Option<String>,
}

impl From<&str> for Image {
    fn from(url: &str) -> Self {
        url.to_owned().into()
    }
}

impl From<String> for Image {
    fn from(url: String) -> Self {
        Self {
            url,
            ..Self::default()
        }
    }
}

/// One layout's or the page's `metadata`, as a render collects it.
pub(crate) struct Level {
    /// What its `metadata` returned, once it has; `None` if it has no
    /// `metadata` export, or it failed.
    pub(crate) metadata: Arc<Mutex<Option<Metadata>>>,
    /// Whether its title template applies to the page: only a layout above
    /// the page's own Segment's has one that does.
    pub(crate) template_applies: bool,
}

/// The metadata of a page's layouts and the page, merged.
#[derive(Default)]
struct Resolved {
    title: Option<String>,
    description: Option<String>,
    application_name: Option<String>,
    authors: Option<Vec<Author>>,
    keywords: Option<Vec<String>>,
    robots: Option<Robots>,
    canonical: Option<String>,
    open_graph: Option<ResolvedOpenGraph>,
    twitter: Option<ResolvedTwitter>,
    other: Vec<(String, String)>,
}

/// [`OpenGraph`] with its URLs absolute.
#[derive(Default)]
struct ResolvedOpenGraph {
    title: Option<String>,
    description: Option<String>,
    url: Option<String>,
    site_name: Option<String>,
    locale: Option<String>,
    kind: Option<String>,
    images: Option<Vec<Image>>,
}

/// [`Twitter`] with its URLs absolute.
#[derive(Default)]
struct ResolvedTwitter {
    card: Option<TwitterCard>,
    site: Option<String>,
    creator: Option<String>,
    title: Option<String>,
    description: Option<String>,
    images: Option<Vec<Image>>,
}

/// The tags for the `<head>` of a page whose layouts and page returned
/// `levels`, from the root down: the charset and viewport tags, then the
/// merged metadata, in Next's order. With `noindex`, the page is a
/// not-found, forbidden or unauthorized page, and its robots tag says
/// `noindex` whatever the metadata said.
pub(crate) fn head(levels: impl IntoIterator<Item = (Metadata, bool)>, noindex: bool) -> String {
    let mut resolved = resolve(levels);
    if noindex {
        resolved.robots.get_or_insert_default().index = Some(false);
    }
    write(&resolved)
}

fn resolve(levels: impl IntoIterator<Item = (Metadata, bool)>) -> Resolved {
    let mut out = Resolved::default();
    // The resolved title's template, which applies to the Segments below.
    let mut template = None;
    // The template the next level's title is filled into.
    let mut stashed: Option<String> = None;
    let mut base: Option<String> = None;
    for (metadata, template_applies) in levels {
        let Metadata {
            metadata_base,
            title,
            description,
            application_name,
            authors,
            keywords,
            robots,
            canonical,
            open_graph,
            twitter,
            other,
        } = metadata;
        if metadata_base.is_some() {
            base = metadata_base;
        }
        // URLs are made absolute against the base known where they're set.
        let base = base.as_deref();
        if let Some(title) = title {
            let (absolute, own) = resolve_title(title, stashed.as_deref());
            out.title = Some(absolute);
            template = own;
        }
        replace(&mut out.description, description);
        replace(&mut out.application_name, application_name);
        replace(&mut out.authors, authors);
        replace(&mut out.keywords, keywords);
        replace(&mut out.robots, robots);
        replace(
            &mut out.canonical,
            canonical.map(|href| absolute(base, &href.to_string())),
        );
        replace(
            &mut out.open_graph,
            open_graph.map(|og| ResolvedOpenGraph {
                title: og.title,
                description: og.description,
                url: og.url.map(|href| absolute(base, &href.to_string())),
                site_name: og.site_name,
                locale: og.locale,
                kind: og.kind,
                images: og.images.map(|images| absolute_images(base, images)),
            }),
        );
        replace(
            &mut out.twitter,
            twitter.map(|tw| ResolvedTwitter {
                card: tw.card,
                site: tw.site,
                creator: tw.creator,
                title: tw.title,
                description: tw.description,
                images: tw.images.map(|images| absolute_images(base, images)),
            }),
        );
        for (name, content) in other.into_iter().flatten() {
            match out.other.iter_mut().find(|(n, _)| *n == name) {
                Some(pair) => pair.1 = content,
                None => out.other.push((name, content)),
            }
        }
        // As in Next, the page's own Segment's layout doesn't template the
        // page's title.
        if template_applies {
            stashed.clone_from(&template);
        }
    }
    fill_in_social(&mut out);
    out
}

fn replace<T>(field: &mut Option<T>, value: Option<T>) {
    if value.is_some() {
        *field = value;
    }
}

/// The title `title` resolves to with `template` from above, and the
/// template it sets for the Segments below.
fn resolve_title(title: Title, template: Option<&str>) -> (String, Option<String>) {
    let fill = |title: &str| match template {
        Some(template) => template.replace("%s", title),
        None => title.to_owned(),
    };
    match title {
        Title::Plain(title) => (fill(&title), None),
        Title::Template { template, default } => (fill(&default), Some(template)),
        Title::Absolute(title) => (title, None),
    }
}

/// Open Graph and Twitter fall back as Next's `postProcessMetadata` has
/// them: Twitter takes its title, description and images from Open Graph,
/// and both take a missing title and description from the page's.
fn fill_in_social(out: &mut Resolved) {
    if let Some(og) = &out.open_graph {
        let title = og.title.clone().or_else(|| out.title.clone());
        let description = og.description.clone().or_else(|| out.description.clone());
        let images = og.images.clone();
        if title.is_some() || description.is_some() || images.is_some() {
            let tw = out.twitter.get_or_insert_default();
            if tw.title.is_none() {
                tw.title = title;
            }
            if tw.description.is_none() {
                tw.description = description;
            }
            if tw.images.is_none() {
                tw.images = images;
            }
        }
    }
    if let Some(og) = &mut out.open_graph {
        og.title = og.title.take().or_else(|| out.title.clone());
        og.description = og.description.take().or_else(|| out.description.clone());
    }
    if let Some(tw) = &mut out.twitter {
        tw.title = tw.title.take().or_else(|| out.title.clone());
        tw.description = tw.description.take().or_else(|| out.description.clone());
    }
}

/// `url` written absolute against `base`, if it's a path and there's a base.
/// Only a path is joined: as in Next, the base's own path comes first.
fn absolute(base: Option<&str>, url: &str) -> String {
    match base {
        Some(base) if url.starts_with('/') => format!("{}{url}", base.trim_end_matches('/')),
        _ => url.to_owned(),
    }
}

fn absolute_images(base: Option<&str>, images: Vec<Image>) -> Vec<Image> {
    images
        .into_iter()
        .map(|image| Image {
            url: absolute(base, &image.url),
            ..image
        })
        .collect()
}

/// The head tags for `metadata`, in Next's order.
fn write(metadata: &Resolved) -> String {
    let mut out = Html::new();
    out.raw(r#"<meta charset="utf-8">"#);
    out.raw(r#"<meta name="viewport" content="width=device-width, initial-scale=1">"#);
    if let Some(title) = &metadata.title {
        out.raw("<title>");
        out.text(title);
        out.raw("</title>");
    }
    meta(
        &mut out,
        "name",
        "description",
        metadata.description.as_deref(),
    );
    meta(
        &mut out,
        "name",
        "application-name",
        metadata.application_name.as_deref(),
    );
    for author in metadata.authors.iter().flatten() {
        link(&mut out, "author", author.url.as_deref());
        meta(&mut out, "name", "author", author.name.as_deref());
    }
    if let Some(keywords) = &metadata.keywords {
        meta(&mut out, "name", "keywords", Some(&keywords.join(",")));
    }
    if let Some(robots) = &metadata.robots {
        let robots: Vec<&str> = [
            robots.index.map(|i| if i { "index" } else { "noindex" }),
            robots.follow.map(|f| if f { "follow" } else { "nofollow" }),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !robots.is_empty() {
            meta(&mut out, "name", "robots", Some(&robots.join(", ")));
        }
    }
    for (name, content) in &metadata.other {
        meta(&mut out, "name", name, Some(content));
    }
    link(&mut out, "canonical", metadata.canonical.as_deref());
    if let Some(og) = &metadata.open_graph {
        let og_meta = |out: &mut Html, name: &str, content: Option<&str>| {
            meta(out, "property", &format!("og:{name}"), content);
        };
        og_meta(&mut out, "title", og.title.as_deref());
        og_meta(&mut out, "description", og.description.as_deref());
        og_meta(&mut out, "url", og.url.as_deref());
        og_meta(&mut out, "site_name", og.site_name.as_deref());
        og_meta(&mut out, "locale", og.locale.as_deref());
        images(&mut out, "property", "og:image", og.images.as_deref());
        og_meta(&mut out, "type", og.kind.as_deref());
    }
    if let Some(tw) = &metadata.twitter {
        let card = tw.card.unwrap_or(match tw.images.as_deref() {
            Some([_, ..]) => TwitterCard::SummaryLargeImage,
            _ => TwitterCard::Summary,
        });
        let tw_meta = |out: &mut Html, name: &str, content: Option<&str>| {
            meta(out, "name", &format!("twitter:{name}"), content);
        };
        tw_meta(&mut out, "card", Some(card.as_str()));
        tw_meta(&mut out, "site", tw.site.as_deref());
        tw_meta(&mut out, "creator", tw.creator.as_deref());
        tw_meta(&mut out, "title", tw.title.as_deref());
        tw_meta(&mut out, "description", tw.description.as_deref());
        images(&mut out, "name", "twitter:image", tw.images.as_deref());
    }
    out.into_string()
}

/// `<meta {attr}="{key}" content="{content}">`, if there's content.
fn meta(out: &mut Html, attr: &str, key: &str, content: Option<&str>) {
    let Some(content) = content else { return };
    out.raw("<meta ");
    out.raw(attr);
    out.raw("=\"");
    out.attr_text(key);
    out.raw("\" content=\"");
    out.attr_text(content);
    out.raw("\">");
}

/// `<link rel="{rel}" href="{href}">`, if there's an href.
fn link(out: &mut Html, rel: &str, href: Option<&str>) {
    let Some(href) = href else { return };
    out.raw("<link rel=\"");
    out.raw(rel);
    out.raw("\" href=\"");
    out.attr_text(href);
    out.raw("\">");
}

/// Each image's tags: `{prefix}` with its URL, then its width, height and
/// alt text.
fn images(out: &mut Html, attr: &str, prefix: &str, images: Option<&[Image]>) {
    for image in images.into_iter().flatten() {
        meta(out, attr, prefix, Some(&image.url));
        let width = image.width.map(|w| w.to_string());
        let height = image.height.map(|h| h.to_string());
        meta(out, attr, &format!("{prefix}:width"), width.as_deref());
        meta(out, attr, &format!("{prefix}:height"), height.as_deref());
        meta(out, attr, &format!("{prefix}:alt"), image.alt.as_deref());
    }
}
