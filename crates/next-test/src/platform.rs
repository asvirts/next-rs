//! The Test Platform.

use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, SystemTime};

use bytes::Bytes;
use next_server::{
    BoxFuture, Clock, Env, Files, Mode, Platform, PlatformBuilder,
    env_files::{self, EnvFiles},
    file_in_folder,
};

/// The instant a [`TestClock`] starts at: 2026-01-01T00:00:00Z.
const START: Duration = Duration::from_secs(1_767_225_600);

/// A Clock that stands still until the test moves it with
/// [`advance`](TestClock::advance).
///
/// A sleep wakes once the clock reaches its deadline, so a test decides when
/// time-dependent code carries on. Clones share one clock, so the handle a
/// test keeps moves the clock its app reads.
#[derive(Debug, Clone)]
pub struct TestClock {
    state: Arc<Mutex<State>>,
}

#[derive(Debug)]
struct State {
    now: SystemTime,
    /// The sleeps still waiting, by id, with their deadline and the waker of
    /// their last poll.
    sleepers: HashMap<u64, (SystemTime, Waker)>,
    next_id: u64,
}

impl TestClock {
    /// A clock at 2026-01-01T00:00:00Z.
    pub fn new() -> Self {
        Self::starting_at(SystemTime::UNIX_EPOCH + START)
    }

    /// A clock at `instant`.
    pub fn starting_at(instant: SystemTime) -> Self {
        Self {
            state: Arc::new(Mutex::new(State {
                now: instant,
                sleepers: HashMap::new(),
                next_id: 0,
            })),
        }
    }

    /// The clock's current time.
    pub fn now(&self) -> SystemTime {
        self.lock().now
    }

    /// Moves the clock forward by `duration` and wakes every sleep whose
    /// deadline it reaches.
    pub fn advance(&self, duration: Duration) {
        let woken: Vec<Waker> = {
            let mut state = self.lock();
            state.now += duration;
            let now = state.now;
            let due: Vec<u64> = state
                .sleepers
                .iter()
                .filter(|(_, (deadline, _))| *deadline <= now)
                .map(|(id, _)| *id)
                .collect();
            due.iter()
                .filter_map(|id| state.sleepers.remove(id))
                .map(|(_, waker)| waker)
                .collect()
        };
        // Wake outside the lock: a waker may poll the sleep straight away.
        woken.into_iter().for_each(Waker::wake);
    }

    /// Moves the clock forward to the earliest deadline of the sleeps still
    /// waiting, and wakes the sleeps it reaches. Returns `false`, and leaves
    /// the clock where it is, if no sleep is waiting.
    pub(crate) fn advance_to_next_sleep(&self) -> bool {
        let wait = {
            let state = self.lock();
            let Some(deadline) = state.sleepers.values().map(|(deadline, _)| *deadline).min()
            else {
                return false;
            };
            deadline.duration_since(state.now).unwrap_or_default()
        };
        self.advance(wait);
        true
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }
}

impl Default for TestClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for TestClock {
    fn now(&self) -> SystemTime {
        TestClock::now(self)
    }

    fn sleep(&self, duration: Duration) -> BoxFuture<'static, ()> {
        let mut state = self.lock();
        let id = state.next_id;
        state.next_id += 1;
        Box::pin(Sleep {
            state: self.state.clone(),
            id,
            deadline: state.now + duration,
        })
    }
}

/// A [`TestClock`] sleep.
struct Sleep {
    state: Arc<Mutex<State>>,
    id: u64,
    deadline: SystemTime,
}

impl Future for Sleep {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let mut state = lock(&self.state);
        if state.now >= self.deadline {
            state.sleepers.remove(&self.id);
            Poll::Ready(())
        } else {
            state
                .sleepers
                .insert(self.id, (self.deadline, cx.waker().clone()));
            Poll::Pending
        }
    }
}

impl Drop for Sleep {
    fn drop(&mut self) {
        lock(&self.state).sleepers.remove(&self.id);
    }
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    // A panic can't leave the state half-updated: nothing that runs under the
    // lock can panic between its writes.
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// The test environment's variables: per-test overrides, then the process
/// environment, then the app's `.env.test.local`, `.env.test` and `.env`, as
/// Next's test mode reads them. Tests never read `.env.local`, so they don't
/// depend on the machine they run on. References in the files, like
/// `${DB_HOST}`, read the overrides and the process environment first, so an
/// override reaches every value built from it.
///
/// The files are read from the app's folder (Cargo's `CARGO_MANIFEST_DIR`,
/// or the current folder) when the `TestEnv` is made. Set a variable for one
/// test with [`set`](TestEnv::set):
///
/// ```ignore
/// let app = next_test::app!(TestApp::builder().env(TestEnv::new().set("GREETING", "hi")));
/// ```
#[derive(Debug, Clone)]
pub struct TestEnv {
    overrides: HashMap<String, String>,
    files: EnvFiles,
}

impl TestEnv {
    /// The test environment of the app in Cargo's `CARGO_MANIFEST_DIR`, or
    /// in the current folder.
    ///
    /// Panics if one of its `.env` files can't be read.
    pub fn new() -> Self {
        let dir = std::env::var_os("CARGO_MANIFEST_DIR")
            .map(PathBuf::from)
            .unwrap_or_default();
        Self::in_dir(&dir)
    }

    /// The test environment of the app in `dir`.
    ///
    /// Panics if one of its `.env` files can't be read.
    pub fn in_dir(dir: &Path) -> Self {
        let files = env_files::load(dir, Mode::Test).unwrap_or_else(|e| panic!("{e}"));
        Self {
            overrides: HashMap::new(),
            files,
        }
    }

    /// Sets `name` to `value` for this environment only, over the process
    /// environment and every file.
    pub fn set(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.overrides.insert(name.into(), value.into());
        self
    }
}

impl Default for TestEnv {
    fn default() -> Self {
        Self::new()
    }
}

impl Env for TestEnv {
    fn var(&self, name: &str) -> Option<String> {
        let real = |name: &str| {
            self.overrides
                .get(name)
                .cloned()
                .or_else(|| std::env::var(name).ok())
        };
        real(name).or_else(|| self.files.var(name, real))
    }
}

/// The Test Platform's Files: a folder (the app's `public/`, for
/// `next_test::app!()`) read from disk on every request, so a test sees the
/// files as they are now. Reads are synchronous, so tests need no runtime
/// with I/O.
#[derive(Debug, Clone)]
pub struct FolderFiles {
    dir: PathBuf,
}

impl FolderFiles {
    /// The files in `dir`, served at the site root.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }
}

impl Files for FolderFiles {
    fn get(&self, path: &str) -> BoxFuture<'_, Option<Bytes>> {
        let bytes = file_in_folder(&self.dir, path).and_then(|file| std::fs::read(file).ok());
        Box::pin(async move { bytes.map(Bytes::from) })
    }
}

/// A fresh Test Platform, as a builder: [`build`](PlatformBuilder::build) it
/// as it is, or swap a slot first. Its Clock is a new [`TestClock`], its Env a
/// new [`TestEnv`], and it has no files.
pub fn test_platform() -> PlatformBuilder {
    Platform::builder(TestClock::new(), TestEnv::new())
}
