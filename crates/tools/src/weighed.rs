//! What the tools that work an answer out share: one finding as it is shown, a step from one thing to the next, how
//! far each can be leaned on, and what every such answer says of itself.
//!
//! What is so of a finding is said in `kinds`, once. Only the order of the strengths is decided here.

use std::fmt;

use graph::{CommitNumber, GraphError, Properties, Reader, Record, Value};
use kinds::{Footing, MADE_OF, Studied, studied};

/// How far a step can be leaned on, weakest first. A path is as strong as its weakest step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Strength {
    /// Its source is retracted, or the finding was rejected.
    Discredited,
    /// Nothing published stands behind it: what an outcome measures is said with no source.
    NoSource,
    /// What acts was seen in cells only, or measured on the thing itself.
    Cells,
    Animals,
    /// Seen in people, and not shown for the group asked for.
    OtherPeople,
    /// Its source is questioned, or was never checked.
    Doubted,
    /// Nobody has opened the source and confirmed it yet.
    Unconfirmed,
    Confirmed,
}

impl Strength {
    pub fn why(self) -> &'static str {
        match self {
            Strength::Discredited => "its source is retracted, or the finding was rejected",
            Strength::NoSource => "it has no source",
            Strength::Cells => "it was seen in cells only, or measured on the thing itself",
            Strength::Animals => "it was seen in animals only",
            Strength::OtherPeople => "it was seen in people, and not shown for the group asked for",
            Strength::Doubted => "its source is questioned, or was never checked",
            Strength::Unconfirmed => "nobody has confirmed it yet",
            Strength::Confirmed => "a second person confirmed it",
        }
    }
}

/// What joins one thing to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    Contains,
    PartOf,
    /// An outcome is a measure of a part of the body. This link has no source.
    Measures,
    /// A finding says the one acts on the other: each says which way.
    Acts,
}

/// One finding under a step.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub finding: String,
    pub direction: String,
    pub seen_in: String,
    pub state: String,
    pub source: String,
    pub standing: String,
    /// Somebody looked whether its source still stands, and it does.
    pub sound: bool,
    /// The dose, the form and the care around it, as the finding words them.
    pub given: String,
    /// Whether it studied the group asked for, when one was.
    pub studied: Option<Studied>,
    pub strength: Strength,
}

impl Shown {
    /// Whether it says that the one does something to the other. A finding of no effect, or of mixed ones, does not.
    pub fn says_so(&self) -> bool {
        !["no_effect", "mixed"].contains(&self.direction.as_str())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub from: String,
    pub to: String,
    pub how: How,
    /// Every finding on the two things. None for what an outcome measures.
    pub shown: Vec<Shown>,
    /// That of the strongest finding that says it. One that found no effect makes no step stronger.
    pub strength: Strength,
}

impl Step {
    /// Whether anything follows from it. A finding of no effect, or of mixed ones, ends its path.
    pub(crate) fn leads_on(&self) -> bool {
        self.how != How::Acts || self.shown.iter().any(Shown::says_so)
    }

    /// Whether its findings say different things: one a rise and one a fall, or one an effect and one none.
    pub fn at_odds(&self) -> bool {
        let mut ways: Vec<&str> = self.shown.iter().map(|s| s.direction.as_str()).collect();
        ways.sort_unstable();
        ways.dedup();
        // That the one acts on the other is said by a rise and by a fall too.
        if ways.contains(&"raises") != ways.contains(&"lowers") {
            ways.retain(|w| *w != "acts_on");
        }
        ways.len() > 1
    }

    /// The step with only the findings that say it goes one of these ways, when any does.
    pub(crate) fn saying(&self, ways: &[&str]) -> Option<Step> {
        let says = |s: &&Shown| ways.contains(&s.direction.as_str());
        let shown: Vec<Shown> = self.shown.iter().filter(says).cloned().collect();
        let strength = shown.iter().map(|s| s.strength).max()?;
        Some(Step {
            shown,
            strength,
            ..self.clone()
        })
    }

    fn weigh(&mut self) {
        let of = |says_so: bool| {
            let those = self.shown.iter().filter(|s| s.says_so() == says_so);
            those.map(|s| s.strength).max()
        };
        if let Some(strength) = of(true).or(of(false)) {
            self.strength = strength;
        }
    }
}

/// Which rules made an answer, at what moment, and where it looked. An answer is copied out and read later, and what
/// it does not hold is only as wide as this.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Looked {
    /// The rules that made it: the tool's own, and those that say how far a finding can be leaned on.
    pub rules: String,
    /// The number of the last write it read. A later write may change the answer.
    pub read_at: CommitNumber,
    /// The links it followed, and no others.
    pub along: Vec<String>,
    /// How many steps from a thing asked about it went, at most.
    pub steps: usize,
    /// How many findings stand under what it gives.
    pub findings: usize,
    /// How many of them come from a source that is retracted or questioned, or that nobody has looked up.
    pub from_doubted_sources: usize,
}

impl Looked {
    pub(crate) fn of<'s>(
        rules: String,
        read_at: CommitNumber,
        along: &[&str],
        steps: usize,
        shown: impl Iterator<Item = &'s Shown>,
    ) -> Self {
        let mut under: Vec<&Shown> = vec![];
        for shown in shown {
            if !under.iter().any(|s| s.finding == shown.finding) {
                under.push(shown);
            }
        }
        Looked {
            rules,
            read_at,
            along: along.iter().map(|l| l.to_string()).collect(),
            steps,
            findings: under.len(),
            from_doubted_sources: under.iter().filter(|s| !s.sound).count(),
        }
    }

    /// What is said when some of the findings come from a source that cannot be leaned on.
    pub(crate) fn doubted(&self, where_: &str) -> Option<String> {
        (self.from_doubted_sources > 0).then(|| {
            format!(
                "{} of the {} finding(s) {where_} come from a source that is retracted or questioned, or that nobody has looked up.",
                self.from_doubted_sources, self.findings
            )
        })
    }
}

/// Why a tool that only reads gave no answer.
#[derive(Debug, Clone, PartialEq)]
pub enum NotAnswered {
    /// Something in the call is missing or wrong.
    BadAsk(String),
    /// The graph could not be read.
    Refused(GraphError),
}

impl From<GraphError> for NotAnswered {
    fn from(e: GraphError) -> Self {
        NotAnswered::Refused(e)
    }
}

impl fmt::Display for NotAnswered {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            NotAnswered::BadAsk(why) => write!(f, "{why}."),
            NotAnswered::Refused(e) => write!(f, "{e}."),
        }
    }
}

impl std::error::Error for NotAnswered {}

pub(crate) fn bad<T>(why: impl Into<String>) -> Result<T, NotAnswered> {
    Err(NotAnswered::BadAsk(why.into()))
}

/// A call holds these fields and no others.
pub(crate) fn only(asked: &Properties, fields: &[&str]) -> Result<(), NotAnswered> {
    match asked.keys().find(|k| !fields.contains(&k.as_str())) {
        Some(odd) => bad(format!("There is no field `{odd}` here")),
        None => Ok(()),
    }
}

/// The record a field of the call names by its id, when it is one of these types.
pub(crate) fn named(
    asked: &Properties,
    field: &str,
    what_for: &str,
    types: &[&str],
    reader: &dyn Reader,
) -> Result<Record, NotAnswered> {
    let Some(id) = asked.get(field).and_then(Value::as_str) else {
        return bad(format!("The call needs `{field}`: the id of {what_for}"));
    };
    let Some(record) = reader.record_by_id(id)?.one() else {
        return bad(format!("`{field}` names {id}, and nothing has that id"));
    };
    if !types.contains(&record.record_type.as_str()) {
        let (last, first) = types.split_last().unwrap_or((&"", &[]));
        return bad(format!("`{field}` is a {} or {last}", first.join(", ")));
    }
    Ok(record)
}

/// A group in the research to answer for. It is used and never kept.
#[derive(Default)]
pub(crate) struct Group {
    pub(crate) sex: Option<String>,
    pub(crate) age: Option<i64>,
}

impl Group {
    pub(crate) fn asked(&self) -> bool {
        self.sex.is_some() || self.age.is_some()
    }

    /// The group, in words, when one was asked for.
    pub(crate) fn words(&self) -> Option<String> {
        let who = self.sex.as_deref().unwrap_or("people");
        match (&self.sex, self.age) {
            (None, None) => None,
            (_, None) => Some(who.into()),
            (_, Some(age)) => Some(format!("{who} of about {age}")),
        }
    }
}

pub(crate) fn text<'r>(record: &'r Record, property: &str) -> &'r str {
    let value = record.properties.get(property).and_then(Value::as_str);
    value.unwrap_or_default().trim()
}

pub(crate) fn name(reader: &dyn Reader, id: &str) -> Result<String, GraphError> {
    let record = reader.record_by_id(id)?.one();
    let name = record.as_ref().map(|r| text(r, "name")).unwrap_or_default();
    Ok(if name.is_empty() {
        id.into()
    } else {
        name.into()
    })
}

/// One finding, and how far it can be leaned on. `acting` is false for what a thing is made of, which is not asked
/// where it was seen.
fn shown(
    reader: &dyn Reader,
    finding: &Record,
    acting: bool,
    group: &Group,
) -> Result<Shown, GraphError> {
    // What is so of the finding is said in `kinds`, once. Only the order of the steps is decided here.
    let footing = Footing::of(reader, finding)?;
    let seen_in = footing.seen_in.as_str();
    let studied = group
        .asked()
        .then(|| studied(finding, group.sex.as_deref(), group.age));
    let strength = if footing.discredited {
        Strength::Discredited
    } else if footing.source.is_none() {
        Strength::NoSource
    } else if acting && ["cells", "the_thing_itself"].contains(&seen_in) {
        Strength::Cells
    } else if acting && seen_in == "animals" {
        Strength::Animals
    } else if acting && studied.is_some_and(|s| s != Studied::Yes) {
        Strength::OtherPeople
    } else if !footing.sound {
        Strength::Doubted
    } else if !footing.confirmed {
        Strength::Unconfirmed
    } else {
        Strength::Confirmed
    };
    let given: Vec<&str> = ["exposure", "given_as", "setting"]
        .into_iter()
        .map(|p| text(finding, p))
        .filter(|t| !t.is_empty())
        .collect();
    Ok(Shown {
        finding: finding.id.clone(),
        direction: text(finding, "direction").into(),
        given: given.join("; "),
        studied,
        strength,
        sound: footing.sound,
        seen_in: footing.seen_in,
        state: footing.state,
        source: footing.source.unwrap_or_default(),
        standing: footing.standing,
    })
}

/// Every step that leaves a thing, in order of where it leads.
pub(crate) fn steps_from(
    reader: &dyn Reader,
    at: &str,
    group: &Group,
) -> Result<Vec<Step>, GraphError> {
    let mut steps: Vec<Step> = vec![];
    for about in reader.links_in(at, Some("ABOUT"))? {
        // A claim is about a thing too, and is no step.
        let Some(finding) = reader.record("Finding", &about?.from)? else {
            continue;
        };
        // What a thing is made of is a step only while its link is held.
        let way = text(&finding, "direction");
        let link = MADE_OF.iter().find(|(_, w)| *w == way).map(|(l, _)| *l);
        let how = match link {
            Some("CONTAINS") => How::Contains,
            Some(_) => How::PartOf,
            None => How::Acts,
        };
        for on in reader.links_out(&finding.id, Some("ON"))? {
            let to = on?.to;
            if let Some(link) = link
                && reader.link(link, at, &to)?.is_none()
            {
                continue;
            }
            let shown = shown(reader, &finding, how == How::Acts, group)?;
            match steps.iter_mut().find(|s| s.how == how && s.to == to) {
                Some(step) => step.shown.push(shown),
                None => steps.push(Step {
                    from: at.into(),
                    to,
                    how,
                    strength: shown.strength,
                    shown: vec![shown],
                }),
            }
        }
    }
    steps.iter_mut().for_each(Step::weigh);
    for measures in reader.links_out(at, Some("MEASURES"))? {
        steps.push(Step {
            from: at.into(),
            to: measures?.to,
            how: How::Measures,
            shown: vec![],
            strength: Strength::NoSource,
        });
    }
    steps.sort_by(|a, b| a.to.cmp(&b.to));
    Ok(steps)
}
