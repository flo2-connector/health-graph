//! What an agent can call, one file for each tool.
//!
//! A tool is handed what it needs and nothing wider: what gets a web address, a design to read and to write one batch
//! into, the writer's facts and the day. What a record must be is not decided here: the rules in `kinds` hold every
//! write a tool makes, as they hold any other.

use std::sync::Arc;

use graph::{GraphError, Reader, Writer, WriterFacts};

mod cautions;
mod find;
mod follow;
mod paper;
mod propose_finding;
mod read_record;
mod standing;
mod thing;
mod weighed;

pub use cautions::{CAUTIONS, Caution, Cautioned, Kind, Side, cautions};
pub use find::{FIND, Found, Named, find};
pub use follow::{FOLLOW, Followed, ForGroup, Path, follow};
pub use propose_finding::{NotSaved, Proposed, propose_finding};
pub use read_record::{Held, READ, Tie, read_record};
pub use weighed::{How, Looked, NotAnswered, Shown, Step, Strength};

/// A design, as far as a tool is concerned.
pub trait Keeps {
    /// What it holds now. This never waits.
    fn view(&self) -> Arc<dyn Reader>;

    /// Open the one batch, hand it to `write`, and keep all of it when that answers true, or nothing. A design has one
    /// writer at a time, so a tool does whatever takes long before it asks for this.
    fn write(
        &self,
        facts: &WriterFacts,
        write: &mut dyn FnMut(&mut dyn Writer) -> bool,
    ) -> Result<(), GraphError>;
}
