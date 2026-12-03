//! The Test Platform.

use std::collections::HashMap;
use std::time::{Duration, SystemTime};

use next_server::{BoxFuture, Clock, Env, Platform};

/// The instant a [`TestClock`] starts at: 2026-01-01T00:00:00Z.
const START: Duration = Duration::from_secs(1_767_225_600);

/// A clock that stands still unless the test moves it.
#[derive(Debug, Clone)]
pub struct TestClock {
    now: SystemTime,
}

impl Default for TestClock {
    fn default() -> Self {
        Self {
            now: SystemTime::UNIX_EPOCH + START,
        }
    }
}

impl Clock for TestClock {
    fn now(&self) -> SystemTime {
        self.now
    }

    fn sleep(&self, _: Duration) -> BoxFuture<'static, ()> {
        // Sleeps wake when the test advances the clock past them; until the
        // clock can be advanced, they never wake.
        Box::pin(std::future::pending())
    }
}

/// The test environment's variables.
#[derive(Debug, Clone, Default)]
pub struct TestEnv {
    vars: HashMap<String, String>,
}

impl Env for TestEnv {
    fn var(&self, name: &str) -> Option<String> {
        self.vars.get(name).cloned()
    }
}

pub(crate) fn test_platform() -> Platform {
    Platform::builder(TestClock::default(), TestEnv::default()).build()
}
