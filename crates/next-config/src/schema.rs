//! `next.toml`'s schema. Every table denies unknown keys, and every key has
//! a default, so an empty file is a valid config.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use serde::de::{self, Deserializer, MapAccess, Visitor};
use serde::{Deserialize, de::value::MapAccessDeserializer};

use crate::diagnostic::did_you_mean;

/// The App config: what `next.toml` says.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Config {
    /// The Adapter `cargo next build` builds for, and its options:
    /// `adapter = "hyper"`, or an `[adapter]` table with `name` and the
    /// `[adapter.vercel]` and `[adapter.hyper]` tables.
    pub adapter: AdapterConfig,
    /// The path the whole app is served under, such as `/docs`: it starts
    /// with `/`, doesn't end with one, and holds no `..`. `None` serves the
    /// app at `/`.
    #[serde(deserialize_with = "base_path")]
    pub base_path: Option<String>,
    /// `true` redirects `/about` to `/about/` and makes every `Route` end in
    /// `/`; `false`, the default, redirects `/about/` to `/about`.
    pub trailing_slash: bool,
    /// Whether coding agents may draft reports about next.rs itself
    /// (ADR-0011). Parsed; its behaviour comes in a later milestone.
    pub agent_feedback: bool,
    /// How long the client router keeps pages, in seconds. Parsed; its
    /// behaviour comes with the client router.
    pub stale_times: StaleTimes,
    /// Custom cache profiles by name, beside Next's built-in ones. Parsed;
    /// their behaviour comes with caching.
    #[serde(deserialize_with = "cache_life")]
    pub cache_life: BTreeMap<String, CacheLife>,
    /// How long, in seconds, a prerendered page may be served stale before
    /// it must be rendered again. Parsed; its behaviour comes with caching.
    pub expire_time: Option<u64>,
    /// URL rules that redirect a path to another, in order.
    pub redirects: Vec<RedirectRule>,
    /// URL rules that show one path's page at another URL, in order.
    pub rewrites: Vec<RewriteRule>,
    /// URL rules that add headers to the responses for matching paths.
    pub headers: Vec<HeaderRule>,
    /// The App stylesheet's options. Reserved: the table is accepted, but it
    /// has no keys until styling arrives (ADR-0018).
    pub css: Css,
    /// `cargo next dev`'s options.
    pub dev: Dev,
}

/// A deployment target next.rs builds for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Adapter {
    /// A self-host server, built on hyper and tokio.
    #[default]
    Hyper,
    /// Vercel's Rust runtime.
    Vercel,
    /// Cloudflare Workers.
    Cloudflare,
    /// Static files only.
    Static,
}

impl Adapter {
    /// The Adapter's name as `next.toml` and `--adapter` write it.
    pub fn name(self) -> &'static str {
        match self {
            Adapter::Hyper => "hyper",
            Adapter::Vercel => "vercel",
            Adapter::Cloudflare => "cloudflare",
            Adapter::Static => "static",
        }
    }
}

impl Adapter {
    /// Every Adapter, in the order they're listed to app developers.
    pub const ALL: [Adapter; 4] = [
        Adapter::Hyper,
        Adapter::Vercel,
        Adapter::Cloudflare,
        Adapter::Static,
    ];
}

impl fmt::Display for Adapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Parses an Adapter's name as `next.toml` and `cargo next build --adapter`
/// write it.
impl FromStr for Adapter {
    type Err = UnknownAdapter;

    fn from_str(name: &str) -> Result<Self, UnknownAdapter> {
        Adapter::ALL
            .into_iter()
            .find(|adapter| adapter.name() == name)
            .ok_or_else(|| UnknownAdapter(name.to_owned()))
    }
}

/// A name that is no Adapter's, from [`Adapter::from_str`]. Its message
/// gets a did-you-mean, as `next.toml`'s diagnostics do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownAdapter(String);

impl fmt::Display for UnknownAdapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names = Adapter::ALL.map(Adapter::name);
        match did_you_mean(&self.0, &names) {
            Some(name) => write!(f, "unknown Adapter `{}`; did you mean `{name}`?", self.0),
            None => {
                let list = names.map(|name| format!("`{name}`")).join(", ");
                write!(f, "unknown Adapter `{}`; expected one of {list}", self.0)
            }
        }
    }
}

impl std::error::Error for UnknownAdapter {}

/// `adapter`: which Adapter, and each Adapter's options.
///
/// TOML can't give one key both a string and a table, so `adapter` is
/// either the Adapter's name, `adapter = "vercel"`, or a table that names it
/// and holds the options:
///
/// ```toml
/// [adapter]
/// name = "vercel"
///
/// [adapter.vercel]
/// regions = ["iad1"]
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AdapterConfig {
    /// The Adapter. `cargo next build --adapter` overrides it.
    pub name: Adapter,
    /// The Vercel Adapter's options.
    pub vercel: Vercel,
    /// The hyper Adapter's options.
    pub hyper: Hyper,
}

/// The table form of `adapter`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AdapterTable {
    #[serde(default)]
    name: Adapter,
    #[serde(default)]
    vercel: Vercel,
    #[serde(default)]
    hyper: Hyper,
}

impl<'de> Deserialize<'de> for AdapterConfig {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct AdapterVisitor;

        impl<'de> Visitor<'de> for AdapterVisitor {
            type Value = AdapterConfig;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an Adapter's name or an `[adapter]` table")
            }

            fn visit_str<E: de::Error>(self, name: &str) -> Result<AdapterConfig, E> {
                let name = Adapter::deserialize(de::value::StrDeserializer::<E>::new(name))?;
                Ok(AdapterConfig {
                    name,
                    ..AdapterConfig::default()
                })
            }

            fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<AdapterConfig, M::Error> {
                let table = AdapterTable::deserialize(MapAccessDeserializer::new(map))?;
                Ok(AdapterConfig {
                    name: table.name,
                    vercel: table.vercel,
                    hyper: table.hyper,
                })
            }
        }

        deserializer.deserialize_any(AdapterVisitor)
    }
}

/// `[adapter.vercel]`. Parsed; its behaviour comes with the Vercel Adapter.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Vercel {
    /// The regions functions run in, such as `iad1`.
    pub regions: Vec<String>,
    /// The longest a function may run, in seconds.
    pub max_duration: Option<u64>,
}

/// `[adapter.hyper]`. Parsed; its behaviour is a follow-up.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Hyper {
    /// Whether responses are compressed.
    pub compress: bool,
}

/// `[stale_times]`: how long the client router keeps pages, in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct StaleTimes {
    /// For dynamic pages. Next's default is 0.
    pub dynamic: u64,
    /// For static and prefetched pages. Next's default is 300.
    #[serde(rename = "static")]
    pub static_: u64,
}

impl Default for StaleTimes {
    fn default() -> Self {
        Self {
            dynamic: 0,
            static_: 300,
        }
    }
}

/// `[cache_life.<name>]`: a custom cache profile, in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct CacheLife {
    /// How often an entry is refreshed in the background.
    pub revalidate: Option<u64>,
    /// How long an entry may go unrequested before it must be rebuilt.
    pub expire: Option<u64>,
}

/// One `[[redirects]]` rule.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RedirectRule {
    /// The path pattern it matches, such as `/old/:slug`.
    pub source: String,
    /// Where it sends the visitor: an internal path, which may use the
    /// source's params, or an absolute URL.
    pub destination: String,
    /// `true` for a 308, `false` for a 307. Required, as in Next.
    pub permanent: bool,
}

/// One `[[rewrites]]` rule.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RewriteRule {
    /// The path pattern it matches.
    pub source: String,
    /// The internal path whose page it shows.
    pub destination: String,
}

/// One `[[headers]]` rule.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeaderRule {
    /// The path pattern it matches.
    pub source: String,
    /// The headers it adds, by name.
    pub headers: BTreeMap<String, String>,
}

/// `[css]`: reserved for the App stylesheet's options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Css {}

/// `[dev]`: `cargo next dev`'s options. A change to them needs a restart.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Dev {
    /// The host it listens on; `-H` overrides it. The default is `localhost`.
    pub host: String,
    /// The port it listens on; `--port` overrides it. The default is 3000.
    pub port: u16,
}

impl Default for Dev {
    fn default() -> Self {
        Self {
            host: "localhost".to_owned(),
            port: 3000,
        }
    }
}

/// `base_path`, checked as Next checks it. It is also compared with request
/// paths as browsers send them, still encoded, so it may only hold what a
/// path holds unencoded, and no empty or dot segments.
fn base_path<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    let path = String::deserialize(deserializer)?;
    let unencoded = |c: char| c.is_ascii_alphanumeric() || "/-._~!$&'()*+,;=:@".contains(c);
    let problem = if !path.starts_with('/') {
        Some("must start with `/`")
    } else if path.ends_with('/') {
        Some("must not end with `/`; to serve the app at the root, leave `base_path` out")
    } else if path.split('/').any(|segment| segment == "..") {
        Some("must not hold `..`")
    } else if path.contains("//") {
        Some("must not hold `//`")
    } else if path.split('/').any(|segment| segment == ".") {
        Some("must not hold `.` as a segment")
    } else if !path.chars().all(unencoded) {
        Some(
            "may only hold letters, digits and `-._~!$&'()*+,;=:@` between its slashes, so that \
             it matches the path a browser sends",
        )
    } else {
        None
    };
    match problem {
        Some(problem) => Err(de::Error::custom(format!(
            "invalid `base_path` \"{path}\": it {problem}"
        ))),
        None => Ok(Some(path)),
    }
}

/// `[cache_life]`, whose profile names must be identifiers, since
/// `#[cache(life = name)]` will refer to them.
fn cache_life<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<String, CacheLife>, D::Error> {
    let profiles = BTreeMap::<ProfileName, CacheLife>::deserialize(deserializer)?;
    Ok(profiles
        .into_iter()
        .map(|(name, life)| (name.0, life))
        .collect())
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct ProfileName(String);

impl<'de> Deserialize<'de> for ProfileName {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        let mut chars = name.chars();
        let identifier = chars
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
        if identifier {
            Ok(Self(name))
        } else {
            Err(de::Error::custom(format!(
                "invalid cache profile name `{name}`: use letters, digits and `_`, starting \
                 with a letter, so that `#[cache(life = {name})]` can name it"
            )))
        }
    }
}
