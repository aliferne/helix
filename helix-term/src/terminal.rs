//! Requests to run shell commands on the real terminal.
//!
//! Commands are executed by [`crate::application::Application`] after the
//! current event is handled: the terminal is restored, a child process with
//! inherited stdio runs in the foreground, and after it exits the terminal is
//! claimed and redrawn. When no real terminal is available (integration tests,
//! piped stdio or Windows) callers fall back to piped capture instead.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone)]
pub struct TerminalRequest {
    /// Configured shell, e.g. `["sh", "-c"]`.
    pub shell: Vec<String>,
    /// Command to execute with the configured shell, or `None` for an
    /// interactive shell (like Vim's `:sh`).
    pub command: Option<String>,
    /// Data fed to the child's stdin (for `:w !cmd`). `None` inherits the tty.
    pub stdin: Option<String>,
    /// Line printed before running the command, e.g. `:!ls`.
    pub display: String,
    /// Whether to wait for Enter so output stays visible before redrawing.
    pub wait_after_exit: bool,
}

fn queue() -> &'static Mutex<VecDeque<TerminalRequest>> {
    static QUEUE: OnceLock<Mutex<VecDeque<TerminalRequest>>> = OnceLock::new();
    QUEUE.get_or_init(|| Mutex::new(VecDeque::new()))
}

pub fn push(request: TerminalRequest) {
    if let Ok(mut queue) = queue().lock() {
        queue.push_back(request);
    }
}

pub fn take() -> Option<TerminalRequest> {
    queue().lock().ok().and_then(|mut queue| queue.pop_front())
}

pub fn has_pending() -> bool {
    queue()
        .lock()
        .map(|queue| !queue.is_empty())
        .unwrap_or(false)
}

/// Whether shell commands can be handed over to the controlling terminal.
pub fn can_handoff() -> bool {
    #[cfg(all(not(windows), not(feature = "integration")))]
    {
        use std::io::IsTerminal;
        std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
    }
    #[cfg(any(windows, feature = "integration"))]
    {
        false
    }
}
