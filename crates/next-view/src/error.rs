//! `next::Error`: the one error type every page, layout and component can
//! fail with (ADR-0006).

use std::cell::Cell;
use std::error::Error as StdError;
use std::fmt;

thread_local! {
    /// Whether `Display` shows only the digest: set while a production
    /// request is being polled (ADR-0006).
    static REDACTED: Cell<bool> = const { Cell::new(false) };
}

/// Sets whether a [`Error`]'s `Display` shows only its digest on this
/// thread, and returns the previous setting. The server core sets it for
/// each poll of a request, from the request's mode, and restores it after.
#[doc(hidden)]
pub fn __set_redacted(redacted: bool) -> bool {
    REDACTED.with(|r| r.replace(redacted))
}

/// An error a page, layout or component failed with: opaque and boxed, like
/// `anyhow::Error`, and `Send + Sync`.
///
/// `?` converts any [`std::error::Error`] into it, so a component returns
/// [`next::Result<impl View>`](Result) without naming its errors' types.
/// The framework renders a failure as its built-in 500. The original error
/// is still there: [`Error::downcast_ref`] reaches the app's own error types
/// and [`Error::chain`] walks the source chain.
///
/// `{error}` writes the error's own message, `{error:#}` the whole chain on
/// one line (`outer: inner`), and `{error:?}` the message with a
/// `Caused by:` list. Inside a production request, `{error}` and `{error:#}`
/// write only the error's [digest](Error::digest), so printing an error on a
/// page never leaks server details; the framework logs the full error next
/// to the same digest. In dev, in tests and outside a request they write the
/// message. `{error:?}` always writes the full chain.
///
/// Like `anyhow::Error`, it doesn't implement [`std::error::Error`] itself:
/// that is what lets `?` convert every error into it.
pub struct Error {
    inner: Box<dyn StdError + Send + Sync + 'static>,
}

/// `Result<T, next::Error>`: what a fallible page, layout or component
/// returns, as `next::Result<impl View>`.
pub type Result<T, E = Error> = std::result::Result<T, E>;

impl Error {
    /// Wraps an error.
    pub fn new(error: impl StdError + Send + Sync + 'static) -> Self {
        Self {
            inner: Box::new(error),
        }
    }

    /// An error with just a message and no source.
    pub fn msg(message: impl fmt::Display + fmt::Debug + Send + Sync + 'static) -> Self {
        Self::new(Message(message))
    }

    /// Whether the wrapped error is an `E`.
    pub fn is<E: StdError + 'static>(&self) -> bool {
        self.inner.is::<E>()
    }

    /// The wrapped error, if it's an `E`.
    pub fn downcast_ref<E: StdError + 'static>(&self) -> Option<&E> {
        self.inner.downcast_ref()
    }

    /// The wrapped error by value, if it's an `E`; otherwise this error back.
    pub fn downcast<E: StdError + 'static>(self) -> Result<E, Self> {
        match self.inner.downcast() {
            Ok(error) => Ok(*error),
            Err(inner) => Err(Self { inner }),
        }
    }

    /// A short code that ties this error to the server's log without
    /// showing what went wrong: what `{error}` shows in production. Like
    /// Next's, it's a hash of the error, so the same error always gives the
    /// same digest, on every server and across restarts.
    pub fn digest(&self) -> String {
        // 64-bit FNV-1a over the whole chain: stable across Rust releases
        // and machines, unlike `DefaultHasher`.
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for (i, cause) in self.chain().enumerate() {
            let text = if i == 0 {
                cause.to_string()
            } else {
                format!(": {cause}")
            };
            for byte in text.bytes() {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
            }
        }
        // Ten digits or fewer, like Next's digests.
        (hash % 10_000_000_000).to_string()
    }

    /// The wrapped error, then each of its sources in turn.
    pub fn chain(&self) -> impl Iterator<Item = &(dyn StdError + 'static)> {
        let mut next: Option<&(dyn StdError + 'static)> = Some(&*self.inner);
        std::iter::from_fn(move || {
            let current = next?;
            next = current.source();
            Some(current)
        })
    }
}

impl<E: StdError + Send + Sync + 'static> From<E> for Error {
    fn from(error: E) -> Self {
        Self::new(error)
    }
}

impl AsRef<dyn StdError + Send + Sync> for Error {
    fn as_ref(&self) -> &(dyn StdError + Send + Sync + 'static) {
        &*self.inner
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if REDACTED.with(Cell::get) {
            return f.write_str(&self.digest());
        }
        fmt::Display::fmt(&self.inner, f)?;
        if f.alternate() {
            for cause in self.chain().skip(1) {
                write!(f, ": {cause}")?;
            }
        }
        Ok(())
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if f.alternate() {
            return f.debug_tuple("Error").field(&self.inner).finish();
        }
        write!(f, "{}", self.inner)?;
        let causes: Vec<_> = self.chain().skip(1).collect();
        match causes.as_slice() {
            [] => {}
            [cause] => write!(f, "\n\nCaused by:\n    {cause}")?,
            causes => {
                f.write_str("\n\nCaused by:")?;
                for (i, cause) in causes.iter().enumerate() {
                    write!(f, "\n    {i}: {cause}")?;
                }
            }
        }
        Ok(())
    }
}

/// The error [`Error::msg`] wraps.
struct Message<M>(M);

impl<M: fmt::Display> fmt::Display for Message<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl<M: fmt::Debug> fmt::Debug for Message<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl<M: fmt::Display + fmt::Debug> StdError for Message<M> {}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct Outer(std::io::Error);

    impl fmt::Display for Outer {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("outer")
        }
    }

    impl StdError for Outer {
        fn source(&self) -> Option<&(dyn StdError + 'static)> {
            Some(&self.0)
        }
    }

    fn failing() -> Result<()> {
        Err(Outer(std::io::Error::other("inner")))?;
        Ok(())
    }

    #[test]
    fn question_mark_converts_and_keeps_the_chain() {
        let error = failing().unwrap_err();
        assert_eq!(error.to_string(), "outer");
        assert_eq!(format!("{error:#}"), "outer: inner");
        assert_eq!(format!("{error:?}"), "outer\n\nCaused by:\n    inner");
        assert!(error.is::<Outer>());
        assert_eq!(error.chain().count(), 2);
        assert!(error.downcast::<Outer>().is_ok());
    }

    #[test]
    fn redacted_display_shows_only_the_digest_and_debug_the_full_chain() {
        let error = failing().unwrap_err();
        let digest = error.digest();
        assert!(!digest.is_empty() && digest.len() <= 10, "{digest}");
        assert_eq!(digest, failing().unwrap_err().digest());
        assert_ne!(digest, Error::msg("other").digest());

        let previous = __set_redacted(true);
        let (display, alternate, debug) = (
            error.to_string(),
            format!("{error:#}"),
            format!("{error:?}"),
        );
        __set_redacted(previous);
        assert_eq!(display, digest);
        assert_eq!(alternate, digest);
        assert_eq!(debug, "outer\n\nCaused by:\n    inner");
        assert_eq!(error.to_string(), "outer");
    }

    #[test]
    fn a_message_error_has_no_source() {
        let error = Error::msg("plain");
        assert_eq!(format!("{error:#}"), "plain");
        assert_eq!(format!("{error:?}"), "plain");
        assert!(error.downcast_ref::<std::io::Error>().is_none());
    }
}
