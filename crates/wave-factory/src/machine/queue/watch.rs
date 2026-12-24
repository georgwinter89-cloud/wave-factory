//! A second thread that does something again and again while the first one waits.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

/// How often it looks. What it does then has to be cheap: everybody who waits for a slot has such a thread.
pub const TICK: Duration = Duration::from_millis(100);

/// Ends the thread when it is dropped.
pub struct Watch {
    over: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Watch {
    /// Calls `look` at once and then at every [`TICK`].
    pub fn start(mut look: impl FnMut() + Send + 'static) -> Watch {
        let over = Arc::new(AtomicBool::new(false));
        let seen = over.clone();
        let thread = std::thread::spawn(move || {
            while !seen.load(Ordering::Relaxed) {
                look();
                std::thread::park_timeout(TICK);
            }
        });
        Watch {
            over,
            thread: Some(thread),
        }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.over.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            // Gone before the program starts: a signal must find the thread that passes it on.
            thread.join().expect("it only looks and sleeps");
        }
    }
}
