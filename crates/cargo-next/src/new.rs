//! `cargo next new`: scaffold an app from the embedded skeleton template.

use std::path::Path;

use anyhow::{Context as _, Result, bail};

/// The skeleton template's files: (path in the new app, contents).
const SKELETON: &[(&str, &str)] = &[
    (
        "Cargo.toml",
        include_str!("../templates/skeleton/Cargo.toml.tmpl"),
    ),
    (
        "build.rs",
        include_str!("../templates/skeleton/build.rs.tmpl"),
    ),
    (
        "src/lib.rs",
        include_str!("../templates/skeleton/src/lib.rs.tmpl"),
    ),
    (
        "app/layout.rs",
        include_str!("../templates/skeleton/app/layout.rs.tmpl"),
    ),
    (
        "app/page.rs",
        include_str!("../templates/skeleton/app/page.rs.tmpl"),
    ),
    (
        "tests/home.rs",
        include_str!("../templates/skeleton/tests/home.rs.tmpl"),
    ),
    (
        "next.toml",
        include_str!("../templates/skeleton/next.toml.tmpl"),
    ),
    (
        ".gitignore",
        include_str!("../templates/skeleton/gitignore.tmpl"),
    ),
];

/// Crate names an app can't take, because it depends on them.
const RESERVED: &[&str] = &["next", "next-build", "next-test", "next-hyper", "test"];

pub fn run(name: &str, next_path: Option<&Path>) -> Result<()> {
    validate_name(name)?;
    let dir = std::env::current_dir()?.join(name);
    if dir.exists()
        && std::fs::read_dir(&dir)
            .map(|mut d| d.next().is_some())
            .unwrap_or(true)
    {
        bail!(
            "`{}` already exists and isn't empty; pick another name or remove it",
            dir.display()
        );
    }

    let deps = Deps::new(next_path)?;
    for (path, template) in SKELETON {
        let contents = template
            .replace("{{name}}", name)
            .replace("{{next}}", &deps.next)
            .replace("{{next_build}}", &deps.next_build)
            .replace("{{next_test}}", &deps.next_test);
        let file = dir.join(path);
        std::fs::create_dir_all(file.parent().expect("template paths have a parent"))?;
        std::fs::write(&file, contents)
            .with_context(|| format!("couldn't write {}", file.display()))?;
    }

    println!("Created {name}, a next.rs app.\n\nNext:\n  cd {name}\n  cargo next dev");
    Ok(())
}

fn validate_name(name: &str) -> Result<()> {
    let valid = name
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !valid {
        bail!(
            "`{name}` isn't a valid crate name: use letters, digits, `-` and `_`, starting with a letter"
        );
    }
    if RESERVED.contains(&name) {
        bail!("an app can't be named `{name}`, because it depends on a crate of that name");
    }
    Ok(())
}

/// The dependency specs written into the new app's Cargo.toml.
struct Deps {
    next: String,
    next_build: String,
    next_test: String,
}

impl Deps {
    fn new(next_path: Option<&Path>) -> Result<Self> {
        let spec = |krate: &str| -> Result<String> {
            Ok(match next_path {
                None => toml::Value::String(format!("={}", env!("CARGO_PKG_VERSION"))).to_string(),
                Some(root) => {
                    let dir = root.join("crates").join(krate);
                    let dir = dir.canonicalize().with_context(|| {
                        format!(
                            "`{}` isn't a next.rs checkout: {} not found",
                            root.display(),
                            dir.display()
                        )
                    })?;
                    let path = toml::Value::String(dir.to_string_lossy().into_owned());
                    format!("{{ path = {path} }}")
                }
            })
        };
        Ok(Self {
            next: spec("next")?,
            next_build: spec("next-build")?,
            next_test: spec("next-test")?,
        })
    }
}
