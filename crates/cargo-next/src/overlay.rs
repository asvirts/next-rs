//! The dev error overlay: the page `cargo next dev` serves in place of the
//! app while its last build failed or its server crashed.
//!
//! It lists the compiler's errors (message, file and line) or the server's
//! exit status and the end of its output, and loads the dev script, so the
//! tab reloads once a later build succeeds and its server starts.

use std::fmt;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;

/// One compiler error, from cargo's JSON diagnostics.
#[derive(Clone, Debug, PartialEq)]
pub struct Diagnostic {
    /// The error's headline, such as "mismatched types".
    pub message: String,
    /// Where it points: the primary span's file, line and column.
    pub location: Option<Location>,
    /// The compiler's own rendering, with the code it points at.
    pub rendered: Option<String>,
}

/// A position in a source file.
#[derive(Clone, Debug, PartialEq)]
pub struct Location {
    pub file: PathBuf,
    pub line: u64,
    pub column: u64,
}

impl Diagnostic {
    /// Reads a `compiler-message` from cargo's JSON output, if it is an
    /// error (warnings don't fail a build).
    pub fn from_compiler_message(msg: &serde_json::Value) -> Option<Self> {
        let diagnostic = &msg["message"];
        let level = diagnostic["level"].as_str()?;
        if !level.starts_with("error") {
            return None;
        }
        let spans = diagnostic["spans"].as_array();
        let primary = spans.and_then(|spans| {
            spans
                .iter()
                .find(|span| span["is_primary"].as_bool() == Some(true))
        });
        let location = primary.and_then(|span| {
            Some(Location {
                file: PathBuf::from(span["file_name"].as_str()?),
                line: span["line_start"].as_u64()?,
                column: span["column_start"].as_u64()?,
            })
        });
        Some(Self {
            message: diagnostic["message"].as_str()?.to_owned(),
            location,
            rendered: diagnostic["rendered"].as_str().map(str::to_owned),
        })
    }
}

/// Why a build failed: the compiler's errors, and everything cargo printed
/// to stderr. A build script's failure (route codegen's errors among them)
/// reaches only the latter.
#[derive(Debug)]
pub struct BuildFailure {
    pub diagnostics: Vec<Diagnostic>,
    pub stderr: String,
}

impl fmt::Display for BuildFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the build failed")
    }
}

impl std::error::Error for BuildFailure {}

/// A dev server that exited: its exit status and the end of its output.
#[derive(Debug)]
pub struct Crash {
    pub status: ExitStatus,
    /// Whether it exited before it accepted connections.
    pub during_startup: bool,
    /// The last lines it printed to stdout and stderr.
    pub output: String,
}

impl fmt::Display for Crash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let when = if self.during_startup {
            " during startup"
        } else {
            ""
        };
        write!(f, "the dev server exited{when} ({})", self.status)
    }
}

impl std::error::Error for Crash {}

/// What the overlay shows.
#[derive(Debug, PartialEq)]
pub struct Overlay {
    title: &'static str,
    summary: String,
    errors: Vec<Section>,
}

#[derive(Debug, PartialEq)]
struct Section {
    heading: Option<String>,
    message: Option<String>,
    detail: String,
}

impl Overlay {
    /// The overlay for `error`, a failed build or a crashed server of the
    /// app in `app_dir`. Paths in it are shown relative to `app_dir`.
    pub fn new(error: &anyhow::Error, app_dir: &Path) -> Self {
        let relative = |text: &str| relative_to(app_dir, &strip_ansi(text));
        if let Some(failure) = error.downcast_ref::<BuildFailure>() {
            let stderr = strip_ansi(&failure.stderr);
            let errors = if let Some((package, output)) = build_script_error(&stderr) {
                // Route codegen's errors, among others.
                vec![Section {
                    heading: Some(format!("build.rs of `{package}`")),
                    message: None,
                    detail: relative(&output),
                }]
            } else if failure.diagnostics.is_empty() {
                // Cargo itself failed: show what it printed.
                vec![Section {
                    heading: None,
                    message: None,
                    detail: relative(cargo_errors(&stderr)),
                }]
            } else {
                failure
                    .diagnostics
                    .iter()
                    .map(|d| Section {
                        heading: d.location.as_ref().map(|l| {
                            let file = l.file.strip_prefix(app_dir).unwrap_or(&l.file);
                            format!("{}:{}:{}", file.display(), l.line, l.column)
                        }),
                        message: Some(d.message.clone()),
                        detail: d.rendered.as_deref().map(relative).unwrap_or_default(),
                    })
                    .collect()
            };
            Self {
                title: "Failed to compile",
                summary: "The app didn't build. Fix the error and save: this page reloads \
                          once the build succeeds."
                    .to_owned(),
                errors,
            }
        } else if let Some(crash) = error.downcast_ref::<Crash>() {
            Self {
                title: "The dev server crashed",
                summary: format!(
                    "{}. Its last output is below.",
                    capitalize(&crash.to_string())
                ),
                errors: vec![Section {
                    heading: Some(crash.status.to_string()),
                    message: None,
                    detail: relative(&crash.output),
                }],
            }
        } else {
            Self {
                title: "cargo next dev failed",
                summary: relative(&format!("{error:#}")),
                errors: Vec::new(),
            }
        }
    }

    /// The overlay as a document. It loads the dev script, from under the
    /// app's `base_path`, so the tab reloads once a later build succeeds.
    pub fn html(&self, base_path: &str) -> String {
        let mut sections = String::new();
        for error in &self.errors {
            sections.push_str("<section>");
            if let Some(heading) = &error.heading {
                sections.push_str(&format!("<h2>{}</h2>", escape(heading)));
            }
            if let Some(message) = &error.message {
                sections.push_str(&format!("<p class=\"message\">{}</p>", escape(message)));
            }
            if !error.detail.is_empty() {
                sections.push_str(&format!("<pre>{}</pre>", escape(&error.detail)));
            }
            sections.push_str("</section>");
        }
        format!(
            "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">\
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
             <title>{title} · next.rs</title><style>{STYLE}</style></head>\
             <body><main><h1>{title}</h1><p>{summary}</p>{sections}</main>\
             {script}</body></html>",
            title = escape(self.title),
            summary = escape(&self.summary),
            script = next_server::dev::script_tag(base_path),
        )
    }

    /// The overlay as plain text, for requests that aren't for a document.
    pub fn text(&self) -> String {
        let mut text = format!("{}\n\n{}\n", self.title, self.summary);
        for error in &self.errors {
            text.push('\n');
            if let Some(heading) = &error.heading {
                text.push_str(&format!("{heading}\n"));
            }
            if let Some(message) = &error.message {
                text.push_str(&format!("{message}\n"));
            }
            if !error.detail.is_empty() {
                text.push_str(&error.detail);
                if !error.detail.ends_with('\n') {
                    text.push('\n');
                }
            }
        }
        text
    }
}

const STYLE: &str = "\
:root{color-scheme:light dark;--bg:#fff;--fg:#111;--muted:#555;--error:#d1242f;--code:#f6f6f6}\
@media (prefers-color-scheme:dark){:root{--bg:#0a0a0a;--fg:#ededed;--muted:#a1a1a1;--error:#ff6166;--code:#171717}}\
body{margin:0;background:var(--bg);color:var(--fg);font:15px/1.5 system-ui,sans-serif}\
main{max-width:960px;margin:0 auto;padding:48px 24px}\
h1{margin:0 0 8px;color:var(--error);font-size:24px}\
h2{margin:0 0 4px;font:600 14px ui-monospace,monospace}\
p{margin:0 0 24px;color:var(--muted)}\
p.message{margin:0 0 8px;color:var(--fg);font-weight:600}\
section{margin:0 0 24px}\
pre{margin:0;padding:16px;overflow:auto;background:var(--code);border-radius:8px;\
font:13px/1.5 ui-monospace,monospace}";

/// The part of cargo's stderr that explains a failure: from its first error
/// on, which skips the `Compiling ..` progress lines.
fn cargo_errors(stderr: &str) -> &str {
    let mut offset = 0;
    for line in stderr.split_inclusive('\n') {
        if strip_ansi(line).starts_with("error") {
            return &stderr[offset..];
        }
        offset += line.len();
    }
    stderr
}

/// The package and the stderr of a build script that failed, from cargo's
/// report of it:
///
/// ```text
/// error: failed to run custom build command for `app v0.1.0 (/path/to/app)`
///
/// Caused by:
///   process didn't exit successfully: `…/build-script-build` (exit status: 1)
///   --- stdout
///   …
///   --- stderr
///   error: …
/// ```
fn build_script_error(stderr: &str) -> Option<(String, String)> {
    const FAILED: &str = "error: failed to run custom build command for `";
    let mut lines = stderr.lines();
    let package = lines.find_map(|line| line.strip_prefix(FAILED))?;
    let package = package.split([' ', '`']).next().unwrap_or(package);
    lines.find(|line| line.trim() == "--- stderr")?;
    let mut output = String::new();
    for line in lines {
        // The report is indented by two spaces; cargo's next message isn't.
        let Some(line) = line.strip_prefix("  ").or(line.is_empty().then_some("")) else {
            break;
        };
        output.push_str(line);
        output.push('\n');
    }
    Some((package.to_owned(), output.trim_end().to_owned()))
}

/// Shows paths inside the app's folder relative to it, as the app's
/// developer thinks of them (`app/page.rs`).
fn relative_to(app_dir: &Path, text: &str) -> String {
    let mut prefix = app_dir.to_string_lossy().into_owned();
    prefix.push(std::path::MAIN_SEPARATOR);
    text.replace(&prefix, "")
}

/// Removes the ANSI escape sequences that colour terminal output.
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        // CSI sequences: ESC [ params, ending in a byte from @ to ~.
        if chars.next() == Some('[') {
            for c in chars.by_ref() {
                if ('@'..='~').contains(&c) {
                    break;
                }
            }
        }
    }
    out
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}
