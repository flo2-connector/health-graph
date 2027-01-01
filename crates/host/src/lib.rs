//! The doors an agent comes in by: MCP over a program's input and output on a person's own machine, and over the web at
//! one address.
//!
//! A door speaks the protocol and nothing more. What a tool is, and what a call is answered, is `callpath`'s; who a
//! call over the web is from is `sign-in`'s, whose gate every request passes before anything here runs. A door opens no
//! store: it is handed what `callpath` serves from.
//!
//! WHAT IS ASKED IS KEPT NOWHERE. A call's arguments go to the tool and are dropped; the one line written for a call
//! is `callpath::logged`, which holds no word of them.

use std::sync::Arc;
use std::time::Duration;

use callpath::{Gets, Keeps};
use tokio::sync::RwLock;
use tokio_util::sync::CancellationToken;

mod door;
mod web;

pub use web::READY;

/// How long what is under way at a stop has to answer before a door ends all the same.
const LAST_ANSWERS: Duration = Duration::from_secs(30);

/// What the doors serve from.
pub struct Served {
    pub design: Arc<dyn Keeps + Send + Sync>,
    /// What gets a web address, for the tool that looks a paper up.
    pub web: Arc<dyn Gets + Send + Sync>,
    /// How long an answer is at most, in characters.
    pub most: usize,
    /// Where the line of the log for a call goes.
    pub log: Arc<dyn Fn(&str) + Send + Sync>,
}

impl std::fmt::Debug for Served {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Served").field("most", &self.most).finish()
    }
}

/// The doors of one program. Cloned, they are the same doors.
#[derive(Debug, Clone)]
pub struct Doors {
    served: Arc<Served>,
    /// Held for reading by each call under way, so that whoever takes it for writing has waited for them all.
    under_way: Arc<RwLock<()>>,
    stopping: CancellationToken,
}

impl Doors {
    pub fn new(served: Served) -> Doors {
        Doors {
            served: Arc::new(served),
            under_way: Arc::default(),
            stopping: CancellationToken::new(),
        }
    }

    /// Take no new call from now on. The calls under way go on to their answers.
    pub fn stop(&self) {
        self.stopping.cancel();
    }

    /// Whether the doors were told to stop.
    pub fn is_stopping(&self) -> bool {
        self.stopping.is_cancelled()
    }

    /// Wait until the doors are told to stop.
    pub async fn stopped(&self) {
        self.stopping.cancelled().await;
    }

    /// Wait, for `at_most`, until every call under way has answered, and say whether they all have. After a stop no
    /// call starts, so once this says yes the design is in nobody's hands and can be closed.
    pub async fn idle(&self, at_most: Duration) -> bool {
        tokio::time::timeout(at_most, self.under_way.write())
            .await
            .is_ok()
    }
}
