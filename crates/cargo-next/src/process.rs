//! Stopping the child processes `cargo next` runs.

/// Asks the child process `id` to shut down with SIGTERM, or its whole
/// process group when `group` is set (the child must lead it). Returns
/// whether the signal was sent: never once the child has been reaped, which
/// is when its `id()` is `None`, nor where there are no signals.
pub fn terminate(id: Option<u32>, group: bool) -> bool {
    #[cfg(unix)]
    if let Some(pid) = id.and_then(|id| libc::pid_t::try_from(id).ok()) {
        let target = if group { -pid } else { pid };
        // SAFETY: `kill` has no memory-safety preconditions, and a child
        // that hasn't been reaped still owns its pid and its group's.
        unsafe { libc::kill(target, libc::SIGTERM) };
        return true;
    }
    #[cfg(not(unix))]
    let _ = (id, group);
    false
}
