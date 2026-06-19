use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// TokenBucket
pub(crate) struct TokenBucket {
    tokens: Arc<Tokens>,
    // refiller_handle is wrapped in Option in order to use Option::take() in
    // the Drop impl (uses &mut self).
    refiller_handle: Option<RefillerJoinHandle>,
}

impl TokenBucket {
    pub(crate) fn new(max: u32) -> TokenBucket {
        let tokens = Arc::new(Tokens {
            max,
            tokens: Mutex::new(max),
            tokens_cvar: Condvar::new(),
        });
        let (tx, rx) = mpsc::channel();
        let handle = TokenBucket::spawn_refiller(tokens.clone(), rx);
        let refiller_handle = Some(RefillerJoinHandle { handle, tx });
        TokenBucket {
            tokens,
            refiller_handle,
        }
    }

    fn spawn_refiller(tokens: Arc<Tokens>, shutdown_rx: mpsc::Receiver<()>) -> JoinHandle<()> {
        thread::spawn(move || {
            use mpsc::RecvTimeoutError::*;
            let sleep_duration = Duration::from_secs(1) / tokens.max;
            loop {
                match shutdown_rx.recv_timeout(sleep_duration) {
                    Err(Timeout) => (),
                    Ok(_) | Err(Disconnected) => break,
                }
                tokens.add();
            }
        })
    }

    pub(crate) fn consume_token(&self) {
        self.tokens.consume();
    }
}

impl Drop for TokenBucket {
    fn drop(&mut self) {
        let _ = self.refiller_handle.take().map(|h| {
            drop(h.tx);
            if let Err(e) = h.handle.join() {
                eprintln!("refiller thread panicked: {:?}", e)
            }
        });
    }
}

/// Tokens holds the tokens counter, the max value for the tokens, and the cond var for notifying
/// of added tokens.
struct Tokens {
    max: u32,
    tokens: Mutex<u32>,
    tokens_cvar: Condvar,
}

impl Tokens {
    fn add(&self) {
        let mut tokens = self.tokens.lock().expect("poison");
        if *tokens < self.max {
            *tokens += 1;
            self.tokens_cvar.notify_one();
        }
    }

    fn consume(&self) {
        let mut tokens = self.tokens.lock().expect("poison");
        // wait until there is an available token to consume.
        while *tokens == 0 {
            tokens = self.tokens_cvar.wait(tokens).expect("poison");
        }
        *tokens -= 1;
        // notify another on the way out that there's an available token.
        if *tokens > 0 {
            self.tokens_cvar.notify_one();
        }
    }
}

/// Refiller holds the join handle of the TokenBucket refiller thread,
/// and the channel to signal the thread to stop.
struct RefillerJoinHandle {
    tx: mpsc::Sender<()>,
    handle: JoinHandle<()>,
}
