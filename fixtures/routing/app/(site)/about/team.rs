//! A helper next to the about page. It isn't a Route file, so it's an ordinary
//! module.

/// Everyone on the team.
pub fn members() -> &'static [&'static str] {
    &["Ada", "Grace"]
}
