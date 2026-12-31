//! How far a finding can be leaned on. This is the one home for it: the grade of a claim, a path that a tool follows
//! and whatever is worked out later all ask here, so that a paper that stops counting for one stops for all of them.
//! What each makes of it is its own: a grade counts findings, and a path looks for its weakest step.

use graph::{GraphError, Reader, Record};

use crate::{evidence::source_of, source, text};

/// Changes when what is said here changes, so that an answer can name the rules that made it.
pub const FOOTING: &str = "footing-1";

/// What is so of one finding, for anything that is worked out from it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Footing {
    /// Its source. A finding with none stands on nothing.
    pub source: Option<String>,
    /// How that source stands, as its record says.
    pub standing: String,
    /// Whether the finding waits for review, was accepted or was rejected, as its record says.
    pub state: String,
    /// In cells, in animals, in people, or on the thing itself.
    pub seen_in: String,
    /// It was rejected, or its source is retracted. Nothing is built on it.
    pub discredited: bool,
    /// Somebody looked whether its source still stands, and it does.
    pub sound: bool,
    /// A second person opened the source and confirmed the finding.
    pub confirmed: bool,
    /// It reports harm that somebody noticed: a reason to look, and no measure of anything.
    pub safety_signal: bool,
}

impl Footing {
    pub fn of(reader: &(impl Reader + ?Sized), finding: &Record) -> Result<Self, GraphError> {
        let source = source_of(reader, &finding.id)?;
        Ok(Self::with(finding, source.as_ref()))
    }

    /// For whoever has read the source already.
    pub fn with(finding: &Record, source: Option<&Record>) -> Self {
        let standing = source.map(|s| text(s, "standing")).unwrap_or_default();
        let state = text(finding, "state");
        Footing {
            source: source.map(|s| s.id.clone()),
            standing: standing.into(),
            state: state.into(),
            seen_in: text(finding, "seen_in").into(),
            discredited: state == "rejected" || standing == "retracted",
            sound: source.is_some_and(source::sound),
            confirmed: state == "accepted",
            safety_signal: text(finding, "wording") == "safety_signal",
        }
    }

    /// Whether it counts toward a grade: confirmed, seen in people, measured and not only noticed, and from a source
    /// that is sound.
    pub fn counts(&self) -> bool {
        self.confirmed && self.seen_in == "people" && !self.safety_signal && self.sound
    }
}
