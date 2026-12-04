//! Setting cookies: the changes [`Cookies::set`](crate::Cookies::set) and
//! [`Cookies::delete`](crate::Cookies::delete) make during a request, where
//! they're allowed, and the `Set-Cookie` headers they become.

use std::fmt;
use std::sync::{Mutex, MutexGuard};

use cookie::Cookie;
use cookie::time::OffsetDateTime;
use http::header::SET_COOKIE;
use http::{HeaderMap, HeaderValue};

/// The cookies a request has set or deleted so far, one change per name,
/// and whether cookies may be set where the request is now.
///
/// Every request context has one. Route handler dispatch turns setting on
/// while the handler runs (server actions will too), and writes the changes
/// to its response; later Request reads in the request see them.
#[derive(Debug, Default)]
pub(crate) struct CookieChanges(Mutex<State>);

#[derive(Debug, Default)]
struct State {
    /// Whether cookies may be set where the request is now.
    settable: bool,
    /// Each name's last change, in the order the names were first changed.
    changes: Vec<Change>,
}

/// One name's last change.
#[derive(Debug, Clone)]
pub(crate) struct Change {
    /// The cookie, as its `Set-Cookie` header sends it.
    cookie: Cookie<'static>,
    /// The header, checked when the change was made.
    header: HeaderValue,
    /// Whether it deletes the cookie, rather than setting it.
    deleted: bool,
}

impl CookieChanges {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Lets cookies be set, or stops them being set.
    pub fn allow(&self, settable: bool) {
        self.state().settable = settable;
    }

    /// Sets `cookie`, with its path `/` unless it has one, as Next defaults
    /// it, so that a cookie a route handler sets reaches every page.
    pub fn set(&self, mut cookie: Cookie<'static>) -> Result<Change, SetCookieError> {
        if cookie.path().is_none() {
            cookie.set_path("/");
        }
        self.change(cookie, false)
    }

    /// Deletes the cookie `name`: Next sends it empty, expired at the epoch,
    /// with the path `/`.
    pub fn delete(&self, name: &str) -> Result<Change, SetCookieError> {
        let cookie = Cookie::build((name.to_owned(), ""))
            .path("/")
            .expires(OffsetDateTime::UNIX_EPOCH)
            .build();
        self.change(cookie, true)
    }

    /// Records `cookie` as its name's last change, in the place of any
    /// earlier one.
    fn change(&self, cookie: Cookie<'static>, deleted: bool) -> Result<Change, SetCookieError> {
        let mut state = self.state();
        if !state.settable {
            return Err(SetCookieError::NotHere);
        }
        let header = HeaderValue::try_from(cookie.encoded().to_string())
            .map_err(|_| SetCookieError::Invalid(cookie.name().to_owned()))?;
        let change = Change {
            cookie,
            header,
            deleted,
        };
        match state
            .changes
            .iter_mut()
            .find(|c| c.cookie.name() == change.cookie.name())
        {
            Some(earlier) => *earlier = change.clone(),
            None => state.changes.push(change.clone()),
        }
        Ok(change)
    }

    /// Whether no cookie has been set or deleted.
    pub fn is_empty(&self) -> bool {
        self.state().changes.is_empty()
    }

    /// The cookies `sent`, as they are once this request's changes apply.
    pub fn apply(&self, sent: &[Cookie<'static>]) -> Vec<Cookie<'static>> {
        let mut cookies = sent.to_vec();
        for change in &self.state().changes {
            change.apply(&mut cookies);
        }
        cookies
    }

    /// Stops cookies being set, and appends a `Set-Cookie` header for each
    /// change to `headers`, after any already there.
    pub fn finish(&self, headers: &mut HeaderMap) {
        let mut state = self.state();
        state.settable = false;
        for change in &state.changes {
            headers.append(SET_COOKIE, change.header.clone());
        }
    }

    /// Stops cookies being set, and drops the changes made so far, which
    /// are never sent.
    pub fn discard(&self) {
        let mut state = self.state();
        state.settable = false;
        state.changes.clear();
    }
}

impl Change {
    /// Applies this change to `cookies`, as a request would send them: a set
    /// cookie replaces the first of its name, with only its name and value,
    /// and a deleted one is removed.
    pub fn apply(&self, cookies: &mut Vec<Cookie<'static>>) {
        let name = self.cookie.name();
        let first = cookies.iter().position(|c| c.name() == name);
        let mut i = 0;
        cookies.retain(|c| {
            let keep = c.name() != name || (!self.deleted && Some(i) == first);
            i += 1;
            keep
        });
        if self.deleted {
            return;
        }
        let sent = Cookie::new(name.to_owned(), self.cookie.value().to_owned());
        match first {
            Some(first) => cookies[first] = sent,
            None => cookies.push(sent),
        }
    }
}

/// Why a cookie couldn't be set or deleted.
#[derive(Debug)]
pub(crate) enum SetCookieError {
    /// Cookies can't be set where the request is now.
    NotHere,
    /// The cookies of a request's head, which are only what it sent.
    ReadOnly,
    /// A cookie, by name, that can't be written as a header.
    Invalid(String),
}

const WHERE: &str = "cookies can only be set in a route handler or a server action; middleware \
                     sets them with `.cookie(..)` on its outcome";

impl fmt::Display for SetCookieError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotHere => f.write_str(WHERE),
            Self::ReadOnly => write!(
                f,
                "these are the cookies the request sent, which can't change: \
                 set cookies through `next::cookies().await?`; {WHERE}"
            ),
            Self::Invalid(name) => write!(
                f,
                "the cookie `{name}` can't be sent: its domain or path has characters a \
                 `Set-Cookie` header can't hold"
            ),
        }
    }
}

impl std::error::Error for SetCookieError {}
