//! Who a call is from, as far as the health graph is told: a neutral id and never a name.
//!
//! Over the web a person is the subject of their sign-in, which whoever signs people in chose. It is hashed here, and
//! only the number made of the hash goes on: to the records, as who a write is for, and to the log. The same subject
//! gives the same number each time. It is a pseudonym and no more: whoever holds a subject can work its number out.

use graph::{Established, WriterFacts};
use sha2::{Digest, Sha256};

/// The agent a call came through, when nothing says which.
const UNKNOWN_AGENT: &str = "unknown";
/// How long the name of an agent is at most.
const MOST_AGENT: usize = 40;

/// The neutral id of the subject of a sign-in: `c-` and eighteen digits, taken from the SHA-256 of the subject.
pub fn neutral_id(subject: &str) -> String {
    let hash = Sha256::digest(subject.as_bytes());
    let mut first = [0u8; 8];
    first.copy_from_slice(&hash[..8]);
    format!(
        "c-{:018}",
        u64::from_be_bytes(first) % 1_000_000_000_000_000_000
    )
}

/// Who is calling, and what they may do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    /// Their neutral id, or nobody.
    pub person: Option<String>,
    /// The agent the call came through.
    pub agent: String,
    /// The gate that checked the sign-in, by its name. None on a person's own machine, where the caller says who it is.
    pub gate: Option<String>,
    /// Whether a tool that writes may be called.
    pub may_write: bool,
}

impl Caller {
    /// Over the web: the subject of a sign-in that `gate` checked.
    pub fn signed_in(subject: &str, gate: &str, may_write: bool) -> Caller {
        Caller {
            person: Some(neutral_id(subject)),
            agent: UNKNOWN_AGENT.into(),
            gate: Some(gate.into()),
            may_write,
        }
    }

    /// On a person's own machine: the neutral id the program was started with, if any. Nothing checks it but the
    /// rules, which take a neutral id and nothing else.
    pub fn on_own_machine(person: Option<&str>) -> Caller {
        Caller {
            person: person.map(Into::into),
            agent: UNKNOWN_AGENT.into(),
            gate: None,
            may_write: true,
        }
    }

    /// The same caller, through an agent of this name: the name a program gives itself, such as `claude-code`. It is
    /// text the caller chose and it is kept with what is written, so one that is long, or is more than a program's
    /// name is written with, is not taken, and the agent stays unknown.
    pub fn through(mut self, agent: &str) -> Caller {
        let agent = agent.trim();
        let plain = |c: char| c.is_ascii_alphanumeric() || " ._-/".contains(c);
        if !agent.is_empty() && agent.len() <= MOST_AGENT && agent.chars().all(plain) {
            self.agent = agent.into();
        }
        self
    }

    /// The writer's facts of a call from them.
    pub fn facts(&self) -> WriterFacts {
        let Some(person) = &self.person else {
            return WriterFacts::nobody("no sign-in names anybody");
        };
        let established = match &self.gate {
            Some(name) => Established::Gateway {
                name: name.clone(),
                owners: vec![],
            },
            None => Established::CallerSaid,
        };
        WriterFacts {
            writes_for: Some(person.clone()),
            established,
            acting_agent: Some(self.agent.clone()),
        }
    }

    /// Who the log says called.
    pub fn who(&self) -> &str {
        self.person.as_deref().unwrap_or("nobody")
    }
}
