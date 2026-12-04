//! `next.toml` as a library: parse a string, then assert on the typed config
//! or on the diagnostic an app developer would read.

use std::collections::BTreeMap;

use next_config::{
    Adapter, AdapterConfig, CacheLife, Config, Dev, HeaderRule, Hyper, RedirectRule, RewriteRule,
    StaleTimes, Vercel, parse,
};

/// The diagnostic `source` gives, as `cargo next` and build.rs print it.
fn error(source: &str) -> String {
    match parse(source) {
        Ok(config) => panic!("parsed: {config:?}"),
        Err(e) => e.to_string(),
    }
}

#[test]
fn an_empty_file_gives_every_default() {
    let config = parse("").unwrap();
    assert_eq!(config, Config::default());
    assert_eq!(config.adapter.name, Adapter::Hyper);
    assert_eq!(config.base_path, None);
    assert!(!config.trailing_slash);
    assert!(!config.agent_feedback);
    assert_eq!(
        config.stale_times,
        StaleTimes {
            dynamic: 0,
            static_: 300
        }
    );
    assert!(config.cache_life.is_empty());
    assert_eq!(config.expire_time, None);
    assert!(config.redirects.is_empty());
    assert!(config.rewrites.is_empty());
    assert!(config.headers.is_empty());
    assert_eq!(
        config.dev,
        Dev {
            host: "localhost".to_owned(),
            port: 3000
        }
    );
    assert_eq!(config.adapter.vercel, Vercel::default());
    assert!(!config.adapter.hyper.compress);
}

#[test]
fn a_missing_file_gives_every_default() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(next_config::load(dir.path()).unwrap(), Config::default());

    std::fs::write(dir.path().join("next.toml"), "trailing_slash = true\n").unwrap();
    assert!(next_config::load(dir.path()).unwrap().trailing_slash);
}

#[test]
fn every_key_parses() {
    let config = parse(
        r#"
adapter = "vercel"
base_path = "/docs"
trailing_slash = true
agent_feedback = true
expire_time = 31536000

[stale_times]
dynamic = 30
static = 180

[cache_life.blog]
revalidate = 3600
expire = 86400

[[redirects]]
source = "/old/:slug"
destination = "/blog/:slug"
permanent = true

[[rewrites]]
source = "/guide/:path*"
destination = "/docs/:path*"

[[headers]]
source = "/:path*"
headers = { "x-frame-options" = "DENY" }

[css]

[dev]
host = "0.0.0.0"
port = 4123
"#,
    )
    .unwrap();
    assert_eq!(
        config,
        Config {
            adapter: AdapterConfig {
                name: Adapter::Vercel,
                ..AdapterConfig::default()
            },
            base_path: Some("/docs".to_owned()),
            trailing_slash: true,
            agent_feedback: true,
            stale_times: StaleTimes {
                dynamic: 30,
                static_: 180
            },
            cache_life: BTreeMap::from([(
                "blog".to_owned(),
                CacheLife {
                    revalidate: Some(3600),
                    expire: Some(86400)
                }
            )]),
            expire_time: Some(31536000),
            redirects: vec![RedirectRule {
                source: "/old/:slug".to_owned(),
                destination: "/blog/:slug".to_owned(),
                permanent: true,
            }],
            rewrites: vec![RewriteRule {
                source: "/guide/:path*".to_owned(),
                destination: "/docs/:path*".to_owned(),
            }],
            headers: vec![HeaderRule {
                source: "/:path*".to_owned(),
                headers: BTreeMap::from([("x-frame-options".to_owned(), "DENY".to_owned())]),
            }],
            css: Default::default(),
            dev: Dev {
                host: "0.0.0.0".to_owned(),
                port: 4123
            },
        }
    );
}

#[test]
fn the_adapter_can_be_a_table_with_each_adapters_options() {
    let config = parse(
        r#"
[adapter]
name = "vercel"

[adapter.vercel]
regions = ["iad1", "fra1"]
max_duration = 60

[adapter.hyper]
compress = true
"#,
    )
    .unwrap();
    assert_eq!(
        config.adapter,
        AdapterConfig {
            name: Adapter::Vercel,
            vercel: Vercel {
                regions: vec!["iad1".to_owned(), "fra1".to_owned()],
                max_duration: Some(60),
            },
            hyper: Hyper { compress: true },
        }
    );

    // Without a name, it's the default Adapter's.
    let config = parse("[adapter.hyper]\ncompress = true\n").unwrap();
    assert_eq!(config.adapter.name, Adapter::Hyper);
    assert!(config.adapter.hyper.compress);

    for name in ["hyper", "vercel", "cloudflare", "static"] {
        let config = parse(&format!("adapter = \"{name}\"\n")).unwrap();
        assert_eq!(config.adapter.name.name(), name);
    }
}

#[test]
fn an_unknown_key_gets_its_place_and_a_did_you_mean() {
    assert_eq!(
        error("trailing_slashes = true\n"),
        "next.toml:1:1: unknown key `trailing_slashes`; did you mean `trailing_slash`?"
    );
    assert_eq!(
        error("[dev]\nhost = \"localhost\"\n  prot = 4000\n"),
        "next.toml:3:3: unknown key `prot`; did you mean `port`?"
    );
    assert_eq!(
        error(
            "[[redirects]]\nsource = \"/a\"\ndestination = \"/b\"\npermanent = true\nparmanent = 1\n"
        ),
        "next.toml:5:1: unknown key `parmanent`; did you mean `permanent`?"
    );
    assert_eq!(
        error("[adapter.vercel]\nregion = [\"iad1\"]\n"),
        "next.toml:2:1: unknown key `region`; did you mean `regions`?"
    );
    assert_eq!(
        error("[stale_times]\nstatik = 1\n"),
        "next.toml:2:1: unknown key `statik`; did you mean `static`?"
    );
}

#[test]
fn an_unknown_key_with_nothing_close_lists_the_valid_ones() {
    assert_eq!(
        error("[dev]\nwatch = true\n"),
        "next.toml:2:1: unknown key `watch`; expected one of `host`, `port`"
    );
}

#[test]
fn an_unknown_table_is_an_unknown_key() {
    assert_eq!(
        error("[devv]\nport = 1\n"),
        "next.toml:1:2: unknown key `devv`; did you mean `dev`?"
    );
}

#[test]
fn css_takes_no_keys_yet() {
    assert!(parse("[css]\n").is_ok());
    assert_eq!(
        error("[css]\nmodules = true\n"),
        "next.toml:2:1: unknown key `modules`; this table takes no keys yet"
    );
}

#[test]
fn a_wrong_type_gets_its_place() {
    assert_eq!(
        error("trailing_slash = \"yes\"\n"),
        "next.toml:1:18: invalid type: string \"yes\", expected a boolean"
    );
    assert_eq!(
        error("[dev]\nport = \"3000\"\n"),
        "next.toml:2:8: invalid type: string \"3000\", expected u16"
    );
    assert_eq!(
        error("redirects = { source = \"/a\" }\n"),
        "next.toml:1:13: invalid type: map, expected a sequence"
    );
}

#[test]
fn a_bad_value_gets_its_place() {
    assert_eq!(
        error("[dev]\nport = 70000\n"),
        "next.toml:2:8: invalid value: integer `70000`, expected u16"
    );
    assert_eq!(
        error("expire_time = -1\n"),
        "next.toml:1:15: invalid value: integer `-1`, expected u64"
    );
    assert_eq!(
        error("adapter = \"vercell\"\n"),
        "next.toml:1:11: unknown value `vercell`; did you mean `vercel`?"
    );
    assert_eq!(
        error("adapter = \"nginx\"\n"),
        "next.toml:1:11: unknown value `nginx`; expected one of `hyper`, `vercel`, \
         `cloudflare`, `static`"
    );
}

#[test]
fn a_base_path_is_checked_as_next_checks_it() {
    assert_eq!(
        error("base_path = \"docs\"\n"),
        "next.toml:1:13: invalid `base_path` \"docs\": it must start with `/`"
    );
    assert!(error("base_path = \"/docs/\"\n").contains("must not end with `/`"));
    assert!(error("base_path = \"/a/../b\"\n").contains("must not hold `..`"));
    assert!(error("base_path = \"/\"\n").contains("must not end with `/`"));
}

#[test]
fn a_base_path_must_match_the_path_a_browser_sends() {
    for ok in ["/docs", "/my-app/v1.2", "/a_b/~c"] {
        let config = parse(&format!("base_path = {ok:?}\n")).unwrap();
        assert_eq!(config.base_path.as_deref(), Some(ok));
    }
    assert!(error("base_path = \"/a//b\"\n").contains("must not hold `//`"));
    assert!(error("base_path = \"/a/./b\"\n").contains("must not hold `.` as a segment"));
    for bad in ["/my docs", "/docs?x", "/docs#x", "/caf%C3%A9", "/café"] {
        let err = error(&format!("base_path = {bad:?}\n"));
        assert!(
            err.starts_with("next.toml:1:13: invalid `base_path`"),
            "{err}"
        );
        assert!(err.contains("letters, digits and"), "{err}");
    }
}

#[test]
fn a_cache_profile_name_must_be_an_identifier() {
    assert!(parse("[cache_life.blog_posts]\nrevalidate = 1\n").is_ok());
    let err = error("[cache_life.\"blog-posts\"]\nrevalidate = 1\n");
    assert!(err.starts_with("next.toml:1:"), "{err}");
    assert!(
        err.contains("invalid cache profile name `blog-posts`"),
        "{err}"
    );
}

#[test]
fn a_missing_required_key_is_named() {
    let err = error("[[redirects]]\nsource = \"/a\"\ndestination = \"/b\"\n");
    assert!(
        err.starts_with("next.toml:1:1: missing key `permanent`"),
        "{err}"
    );
}

#[test]
fn a_syntax_error_gets_its_place() {
    let err = error("trailing_slash = \n");
    assert!(err.starts_with("next.toml:1:"), "{err}");
    let err = error("[dev\nport = 1\n");
    assert!(err.starts_with("next.toml:1:"), "{err}");
    assert!(!err.contains('\n'), "one line: {err}");
}

#[test]
fn a_key_given_twice_is_an_error() {
    let err = error("trailing_slash = true\ntrailing_slash = false\n");
    assert!(err.starts_with("next.toml:2:"), "{err}");
}

#[test]
fn an_adapter_name_parses_as_next_toml_and_adapter_write_it() {
    for adapter in [
        Adapter::Hyper,
        Adapter::Vercel,
        Adapter::Cloudflare,
        Adapter::Static,
    ] {
        assert_eq!(adapter.name().parse::<Adapter>(), Ok(adapter));
    }
    let err = "vercell".parse::<Adapter>().unwrap_err().to_string();
    assert_eq!(err, "unknown Adapter `vercell`; did you mean `vercel`?");
    let err = "aws".parse::<Adapter>().unwrap_err().to_string();
    assert_eq!(
        err,
        "unknown Adapter `aws`; expected one of `hyper`, `vercel`, `cloudflare`, `static`"
    );
}
