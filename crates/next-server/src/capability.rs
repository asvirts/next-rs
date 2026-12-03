//! The Platform and its Capabilities.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use bytes::Bytes;

/// A boxed `Send` future, the return type of every async Capability method.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The time Capability.
pub trait Clock: Send + Sync + 'static {
    /// The current time.
    fn now(&self) -> SystemTime;
    /// A future that completes once `duration` has passed on this clock.
    fn sleep(&self, duration: Duration) -> BoxFuture<'static, ()>;
}

/// The static-files Capability: the app's `public/` files. It gives no general
/// access to a disk.
pub trait Files: Send + Sync + 'static {
    /// The file served at `path`, if there is one: its bytes, or `None` for a
    /// missing file or a folder.
    ///
    /// `path` is the decoded request path, such as `/favicon.ico` or
    /// `/docs/read me.txt`. The server core checks it first: it starts with
    /// `/` and has at least one segment, and no segment is empty, `.` or
    /// `..`, or holds a decoded slash, a backslash or a NUL, so a Capability
    /// that reads a folder never reads outside it.
    fn get(&self, path: &str) -> BoxFuture<'_, Option<Bytes>>;
}

/// The environment-variables-and-secrets Capability.
pub trait Env: Send + Sync + 'static {
    /// The value of the variable `name`, if it's set.
    fn var(&self, name: &str) -> Option<String>;
}

/// A [`Files`] Capability with no files.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoFiles;

impl Files for NoFiles {
    fn get(&self, _: &str) -> BoxFuture<'_, Option<Bytes>> {
        Box::pin(async { None })
    }
}

/// The set of Capabilities an Adapter hands the app for the host it runs on.
///
/// Each Capability is a slot holding an `Arc<dyn Trait>`, so an Adapter fills
/// in its defaults and a test can swap one slot. More slots (DataCache,
/// ResponseCache, Background) arrive with the features that need them; they
/// are added through [`PlatformBuilder`] without breaking existing callers.
#[derive(Clone)]
pub struct Platform {
    clock: Arc<dyn Clock>,
    files: Arc<dyn Files>,
    env: Arc<dyn Env>,
}

impl Platform {
    /// Starts a Platform from the Capabilities every Adapter must provide.
    pub fn builder(clock: impl Clock, env: impl Env) -> PlatformBuilder {
        PlatformBuilder {
            platform: Platform {
                clock: Arc::new(clock),
                files: Arc::new(NoFiles),
                env: Arc::new(env),
            },
        }
    }

    /// The Clock Capability.
    pub fn clock(&self) -> &dyn Clock {
        &*self.clock
    }

    /// The Files Capability.
    pub fn files(&self) -> &dyn Files {
        &*self.files
    }

    /// The Env Capability.
    pub fn env(&self) -> &dyn Env {
        &*self.env
    }
}

impl fmt::Debug for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Platform").finish_non_exhaustive()
    }
}

/// Builds a [`Platform`], one slot at a time.
pub struct PlatformBuilder {
    platform: Platform,
}

impl PlatformBuilder {
    /// Replaces the Clock.
    pub fn clock(mut self, clock: impl Clock) -> Self {
        self.platform.clock = Arc::new(clock);
        self
    }

    /// Replaces the Files Capability. The default has no files.
    pub fn files(mut self, files: impl Files) -> Self {
        self.platform.files = Arc::new(files);
        self
    }

    /// Replaces the Env.
    pub fn env(mut self, env: impl Env) -> Self {
        self.platform.env = Arc::new(env);
        self
    }

    /// Finishes the Platform.
    pub fn build(self) -> Platform {
        self.platform
    }
}
