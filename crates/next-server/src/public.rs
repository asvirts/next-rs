//! Serving the app's `public/` files: Next's filesystem step, which runs
//! before page routing.

use std::path::{Path, PathBuf};

use http::{Response, StatusCode, header};

use crate::route::segments;
use crate::{Body, Files};

/// `public/` files aren't content-hashed, so browsers must check for a new
/// version on every use. The same header Next sends.
const CACHE_CONTROL: &str = "public, max-age=0";

/// The response for the `public/` file at the encoded request `path`, if
/// there is one.
pub(crate) async fn serve(files: &dyn Files, path: &str) -> Option<Response<Body>> {
    let path = file_path(path)?;
    let bytes = files.get(&path).await?;
    Some(
        Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, content_type(&path))
            .header(header::CACHE_CONTROL, CACHE_CONTROL)
            .body(Body::full(bytes))
            .expect("static response parts are valid"),
    )
}

/// The decoded path a [`Files`] Capability is asked for, such as
/// `/docs/read me.txt`. `None` for a path no file can have: `/` itself, an
/// empty segment, and any segment that is `.` or `..` or holds a slash, a
/// backslash or a NUL once decoded, so a request can never climb out of
/// `public/`.
pub(crate) fn file_path(path: &str) -> Option<String> {
    let segments = segments(path)?;
    if segments.is_empty() {
        return None;
    }
    let safe = segments.iter().all(|s| is_safe_segment(s));
    safe.then(|| format!("/{}", segments.join("/")))
}

/// Whether a decoded path segment names something inside its folder: not
/// empty, `.` or `..`, and holding no slash, backslash or NUL.
fn is_safe_segment(segment: &str) -> bool {
    !segment.is_empty() && segment != "." && segment != ".." && !segment.contains(['/', '\\', '\0'])
}

/// The file a [`Files`] Capability that reads the folder `dir` serves at
/// `path`, a decoded path such as `/docs/read me.txt`. `None` for a path
/// that could leave the folder. The core only asks for safe paths, but a
/// Capability that reads a disk checks again rather than rely on it.
///
/// Adapters share this lookup and do their own reading, sync or async.
pub fn file_in_folder(dir: &Path, path: &str) -> Option<PathBuf> {
    let segments: Vec<&str> = path.strip_prefix('/')?.split('/').collect();
    segments
        .iter()
        .all(|s| is_safe_segment(s))
        .then(|| segments.iter().fold(dir.to_owned(), |file, s| file.join(s)))
}

/// The content type for a file, from its extension. Text types are UTF-8.
/// Unknown extensions are served as bytes, as Next does.
fn content_type(path: &str) -> &'static str {
    let name = path.rsplit('/').next().unwrap_or(path);
    let ext = match name.rsplit_once('.') {
        Some((_, ext)) => ext.to_ascii_lowercase(),
        None => return "application/octet-stream",
    };
    match ext.as_str() {
        // Text
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" | "cjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json; charset=utf-8",
        "webmanifest" => "application/manifest+json; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        "md" => "text/markdown; charset=utf-8",
        "csv" => "text/csv; charset=utf-8",
        "xml" => "application/xml; charset=utf-8",
        "rss" => "application/rss+xml; charset=utf-8",
        "atom" => "application/atom+xml; charset=utf-8",
        // Images
        "ico" => "image/x-icon",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        // Fonts
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        // Media
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        // Other
        "pdf" => "application/pdf",
        "wasm" => "application/wasm",
        "zip" => "application/zip",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_paths_are_decoded_and_never_climb_out() {
        assert_eq!(file_path("/robots.txt").as_deref(), Some("/robots.txt"));
        assert_eq!(
            file_path("/docs/read%20me.txt").as_deref(),
            Some("/docs/read me.txt")
        );
        for path in [
            "/",
            "/..",
            "/a/../b",
            "/%2E%2E/x",
            "/a%2Fb",
            "/a%5Cb",
            "/a%00b",
            "/./x",
            "//x",
        ] {
            assert_eq!(file_path(path), None, "{path}");
        }
    }

    #[test]
    fn files_in_a_folder_never_climb_out() {
        let dir = Path::new("public");
        assert_eq!(
            file_in_folder(dir, "/docs/read me.txt"),
            Some(dir.join("docs").join("read me.txt"))
        );
        for path in [
            "",
            "/",
            "robots.txt",
            "/../x",
            "/a/./b",
            "//x",
            "/a\\b",
            "/a\0b",
        ] {
            assert_eq!(file_in_folder(dir, path), None, "{path:?}");
        }
    }

    #[test]
    fn content_types_come_from_the_extension() {
        assert_eq!(content_type("/favicon.ico"), "image/x-icon");
        assert_eq!(content_type("/a/LOGO.SVG"), "image/svg+xml");
        assert_eq!(content_type("/robots.txt"), "text/plain; charset=utf-8");
        assert_eq!(content_type("/LICENSE"), "application/octet-stream");
        assert_eq!(content_type("/.hidden/x.bin"), "application/octet-stream");
    }
}
