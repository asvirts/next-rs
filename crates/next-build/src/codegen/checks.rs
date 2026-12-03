//! The checks that stop a build when the pages found under `app/` can't be
//! routed unambiguously, copied from Next's rules where Next has them.

use std::collections::BTreeMap;

use super::{Page, Param, Segment, pattern};
use crate::public::PublicFile;
use crate::scan::ParamKind;

/// Copied from Next: at any one place in the URL, the dynamic Segments of
/// different pages must agree. `[a]` beside `[b]` (or `[...a]` beside
/// `[...b]`) would make the param's name depend on which page matched;
/// `[...a]` beside `[[...b]]` match the same URLs; and a page beside
/// `[[...x]]` serves the URL that `[[...x]]` also matches with no segments.
pub(super) fn check_siblings(pages: &[Page]) -> Result<(), String> {
    /// The first page found under each kind of dynamic Segment at one place.
    #[derive(Default)]
    struct Place<'a> {
        dynamic: Option<(&'a Param, &'a Page)>,
        catch_all: Option<(&'a Param, &'a Page)>,
        optional: Option<(&'a Param, &'a Page)>,
    }

    // Keyed by the URL above the place, as written on disk: once two pages
    // agree on every Segment above, they're at the same place.
    let mut places: BTreeMap<String, Place> = BTreeMap::new();
    for page in pages {
        for (i, segment) in page.segments.iter().enumerate() {
            let Segment::Param(param) = segment else {
                continue;
            };
            let place = places.entry(pattern(&page.segments[..i])).or_default();
            let slot = match param.kind {
                ParamKind::Dynamic => &mut place.dynamic,
                ParamKind::CatchAll => &mut place.catch_all,
                ParamKind::OptionalCatchAll => &mut place.optional,
            };
            match slot {
                Some((other, other_page)) if other.folder != param.folder => {
                    return Err(format!(
                        "{} and {} use different param names (`{}` and `{}`) for the same \
                         dynamic Segment of `{}`; give both folders the same name",
                        other_page.file.display(),
                        page.file.display(),
                        other.folder,
                        param.folder,
                        pattern(&page.segments[..=i]),
                    ));
                }
                Some(_) => {}
                None => *slot = Some((param, page)),
            }
        }
    }

    for (above, place) in &places {
        if let (Some((required, a)), Some((optional, b))) = (place.catch_all, place.optional) {
            return Err(format!(
                "{} and {} put a catch-all (`{}`) and an optional catch-all (`{}`) at the \
                 same place under `{above}`, which match the same URLs; keep one of them",
                a.file.display(),
                b.file.display(),
                required.folder,
                optional.folder,
            ));
        }
        if let Some((optional, b)) = place.optional
            && let Some(a) = pages.iter().find(|p| &pattern(&p.segments) == above)
        {
            return Err(format!(
                "{} and {} both serve `{above}`: a page can't have the same specificity as \
                 an optional catch-all (`{}`), which also matches with no segments; remove \
                 the page or make the folder a catch-all (`[...{}]`)",
                a.file.display(),
                b.file.display(),
                optional.folder,
                optional.field,
            ));
        }
    }
    Ok(())
}

/// Two pages that derive the same `Route` variant can't both exist; neither
/// can two pages at the same URL.
pub(super) fn check_variants(pages: &[Page]) -> Result<(), String> {
    let mut seen: BTreeMap<&str, &Page> = BTreeMap::new();
    for page in pages {
        if let Some(other) = seen.insert(&page.variant, page) {
            let url = pattern(&page.segments);
            return Err(if url == pattern(&other.segments) {
                format!(
                    "{} and {} both serve `{url}`; Route groups add nothing to the URL, \
                     so move or remove one of them",
                    other.file.display(),
                    page.file.display()
                )
            } else {
                format!(
                    "{} and {} both become `Route::{}`; rename a folder so their names differ",
                    other.file.display(),
                    page.file.display(),
                    page.variant
                )
            });
        }
    }
    Ok(())
}

/// A page and a `public/` file at the same URL can't both exist, as in Next:
/// which one a visitor got would depend on the order the server checks them.
/// Only a page with no dynamic Segment has a single URL a file could share.
pub(super) fn check_public(pages: &[Page], public: &[PublicFile]) -> Result<(), String> {
    for page in pages {
        let Some(names) = page
            .segments
            .iter()
            .map(|s| match s {
                Segment::Static(name) => Some(name),
                Segment::Param(_) => None,
            })
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        if let Some(file) = public
            .iter()
            .find(|f| f.segments.iter().eq(names.iter().copied()))
        {
            return Err(format!(
                "{} and {} both serve `{}`; a page and a `public/` file can't share a URL, \
                 so rename or remove one of them",
                page.file.display(),
                file.path.display(),
                pattern(&page.segments)
            ));
        }
    }
    Ok(())
}
