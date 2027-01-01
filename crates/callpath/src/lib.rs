//! The table of tools, and one call from who asked to its answer.
//!
//! A door hands over what an agent sent, who it is from and the day. The tool is handed what it needs and nothing wider,
//! and its answer goes back as text of at most a set size. What was asked is used and never kept: nothing here writes
//! it anywhere, and the line for the log is made without it.

pub use lookup::Gets;
use serde_json::{Map, Value as Json};
pub use tools::Keeps;

mod shaped;
mod table;
mod when;
mod who;

pub use table::{Tool, table};
pub use when::{day, stamp};
pub use who::{Caller, neutral_id};

/// How long an answer is at most, in characters, unless the program is told otherwise.
pub const MOST_ANSWER: usize = 40_000;
/// The least that can be set: what has to be said with an answer must fit.
pub const LEAST_ANSWER: usize = 2_000;

/// What a call is served from: the design, what gets a web address, and how long an answer may be.
pub struct Serves<'a> {
    pub design: &'a dyn Keeps,
    pub web: &'a dyn Gets,
    pub most: usize,
}

impl std::fmt::Debug for Serves<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Serves").field("most", &self.most).finish()
    }
}

/// What goes back to the agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub text: String,
    /// The call was refused, or the tool gave no answer: the text says why.
    pub refused: bool,
    /// The answer was longer than the set size, and says what was left out.
    pub cut: bool,
}

fn refused(why: String, most: usize) -> Answer {
    Answer {
        cut: why.chars().count() > most,
        text: why.chars().take(most).collect(),
        refused: true,
    }
}

/// One call of the tool `tool` with `arguments`, on `day` (as 2026-12-31).
pub fn call(
    serves: &Serves<'_>,
    caller: &Caller,
    day: &str,
    tool: &str,
    arguments: &Map<String, Json>,
) -> Answer {
    let most = serves.most.max(LEAST_ANSWER);
    let table = table();
    let Some(entry) = table.iter().find(|t| t.name == tool) else {
        let names: Vec<&str> = table.iter().map(|t| t.name).collect();
        let why = format!(
            "There is no tool of that name here. The tools are: {}.",
            names.join(", ")
        );
        return refused(why, most);
    };
    if !entry.only_reads && !caller.may_write {
        let why =
            format!("`{tool}` writes, and this sign-in may read and not write. Nothing was saved.");
        return refused(why, most);
    }
    match (entry.run)(serves, caller, day, &shaped::asked(arguments)) {
        Ok(shaped) => {
            let (text, cut) = shaped.text(most);
            Answer {
                text,
                cut,
                refused: false,
            }
        }
        Err(why) => refused(why, most),
    }
}

/// The line of the log for one call: the tool, who called by their neutral id, the moment, and whether it was
/// answered. Never what was asked or what was answered. A name that is no tool's is not written either: it is text
/// the caller chose.
pub fn logged(tool: &str, caller: &Caller, at: &str, answer: &Answer) -> String {
    let known = table().into_iter().find(|t| t.name == tool);
    let tool = known.map_or("(no such tool)", |t| t.name);
    let how = if answer.refused {
        "refused"
    } else {
        "answered"
    };
    format!("call tool={tool} who={} at={at} {how}", caller.who())
}
