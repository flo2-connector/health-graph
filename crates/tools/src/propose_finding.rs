//! `propose_finding`: look a paper up, and save its source, its study and one finding from it, unreviewed, all or nothing.
//!
//! THE ORDER MATTERS. What can be refused from the call and from what is held is refused first, so nobody is asked for
//! nothing. Then the registers are asked, which takes seconds. Only then is the batch opened: a design has one writer at
//! a time, and nobody waits on somebody else's web request. In the batch it is all read again, since others may have
//! written meanwhile.

use std::fmt;

use graph::{Expect, GraphError, Properties, Reader, Value, Writer, WriterFacts};
use kinds::credited;
use lookup::{Gets, Number, Reading, look_up};

use crate::Keeps;
use crate::paper::{Told, paper};
use crate::standing::{found, not_reached, told};
use crate::thing::{Thing, free_id, thing};

/// What a finding says, as the caller gives it. The first five are needed.
const FINDING: [&str; 23] = [
    "statement",
    "wording",
    "direction",
    "seen_in",
    "holds_for",
    "who_was_studied",
    "sex_studied",
    "age_youngest",
    "age_oldest",
    "ages_not_stated",
    "reported_apart",
    "left_out",
    "studied_in",
    "how_many",
    "exposure",
    "given_as",
    "setting",
    "compared_with",
    "duration",
    "other_explanations",
    "effect",
    "effect_low",
    "effect_high",
];
const NEEDED: usize = 5;
/// The paper by one of its numbers, and what the registers do not say of it.
const PAPER: [&str; 7] = [
    "doi",
    "pubmed_id",
    "study_kind",
    "read",
    "funder",
    "study_name",
    "registration",
];

/// What was saved.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Proposed {
    /// The finding, which waits for somebody else to open the source and confirm it.
    pub finding: String,
    /// The ids of every record made, the finding among them.
    pub made: Vec<String>,
    /// Records already held, and used again.
    pub used: Vec<String>,
    /// The links made that say what a thing is made of or measures, each as `from LINK to`.
    pub linked: Vec<String>,
    /// How the source stands now.
    pub standing: String,
    /// The registers that hold the paper, and the day they were asked.
    pub looked_in: Vec<String>,
    pub day: String,
    /// The registers that did not answer, with why.
    pub not_reached: Vec<String>,
    /// Every notice against the paper, or of a newer version, each in a line.
    pub notices: Vec<String>,
    /// What the finding does not say. While any of it is missing, it cannot help a claim to `supported`.
    pub missing: Vec<String>,
}

/// Why nothing was saved.
#[derive(Debug, Clone, PartialEq)]
pub enum NotSaved {
    /// Something in the call is missing, or is not for the caller to say.
    BadAsk(String),
    /// These hold that name already. Use one, or say it is another thing with `different_from`.
    NameHeld {
        field: String,
        name: String,
        ids: Vec<String>,
    },
    /// The registers answered, and none holds this number.
    NoSuchPaper(String),
    /// No register that answered holds it, and not all answered. This says nothing about the paper.
    CouldNotAsk(String),
    /// The graph refused, in the words of its rule.
    Refused(GraphError),
}

impl From<GraphError> for NotSaved {
    fn from(e: GraphError) -> Self {
        NotSaved::Refused(e)
    }
}

impl fmt::Display for NotSaved {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            NotSaved::BadAsk(why) => write!(f, "{why}.")?,
            NotSaved::NameHeld { field, name, ids } => write!(
                f,
                "`{name}` is held already: {}. Give that `id` under `{field}`, or list it under `different_from` if yours is another thing.",
                ids.join(", ")
            )?,
            NotSaved::NoSuchPaper(number) => write!(
                f,
                "No register holds {number}. Check it against the paper itself."
            )?,
            NotSaved::CouldNotAsk(why) => write!(
                f,
                "The paper could not be looked up ({why}). This does not mean that it does not exist. Try again later."
            )?,
            NotSaved::Refused(e) => write!(f, "{e}.")?,
        }
        f.write_str(" Nothing was saved.")
    }
}

impl std::error::Error for NotSaved {}

/// `asked` holds what the caller gives, by name. `day` is today, as 2026-12-31.
pub fn propose_finding(
    asked: &Properties,
    day: &str,
    web: &dyn Gets,
    design: &dyn Keeps,
    facts: &WriterFacts,
) -> Result<Proposed, NotSaved> {
    let ask = Ask::read(asked)?;
    if facts.writes_for.is_none() {
        return Err(NotSaved::BadAsk("Nobody is signed in".into()));
    }
    ask.things(&*design.view())?;

    let reading = look_up(&ask.number, day, web);
    if found(&reading).next().is_none() {
        let missed = not_reached(&reading);
        return Err(if missed.is_empty() {
            NotSaved::NoSuchPaper(ask.named())
        } else {
            NotSaved::CouldNotAsk(missed.join("; "))
        });
    }

    let mut done = Err(NotSaved::BadAsk("The design was not written to".into()));
    design.write(facts, &mut |batch| {
        done = ask.save(batch, &reading, facts);
        done.is_ok()
    })?;
    let mut done = done?;
    // What the rules say of it, read as anybody will read it.
    let read = design.view().reading("Finding", &done.finding)?;
    for (name, value) in read.map(|r| r.fields).unwrap_or_default() {
        let value = value.as_str().unwrap_or_default();
        match name.as_str() {
            "source_standing" => done.standing = value.into(),
            "incomplete" => done.missing = value.split(", ").map(Into::into).collect(),
            _ => {}
        }
    }
    Ok(done)
}

#[derive(Debug)]
struct Ask<'a> {
    asked: &'a Properties,
    number: Number,
    told: Told<'a>,
}

impl<'a> Ask<'a> {
    fn read(asked: &'a Properties) -> Result<Self, NotSaved> {
        let bad = |why: String| Err(NotSaved::BadAsk(why));
        for name in asked.keys().map(String::as_str) {
            let from = match name {
                "title" | "year" => "the registers",
                "checked_on" | "checked_against" => "a look in the registers",
                n if n.starts_with("standing") => "a look in the registers",
                "proposed_by" | "confirmed_by" | "confirmed_on" | "by" | "through" => "the sign-in",
                "state" => "the rules: a new finding waits for review",
                "about" | "on" | "amount" => continue,
                n if FINDING.contains(&n) || PAPER.contains(&n) => continue,
                n => return bad(format!("There is no field `{n}` here")),
            };
            return bad(format!(
                "`{name}` is not yours to give. It comes from {from}"
            ));
        }
        let mut texts = [None; PAPER.len()];
        for (text, name) in texts.iter_mut().zip(PAPER) {
            *text = match asked.get(name) {
                None | Some(Value::Null) => None,
                Some(Value::String(s)) => Some(s.trim()).filter(|s| !s.is_empty()),
                Some(_) => return bad(format!("`{name}` is text")),
            };
        }
        let [doi, pubmed_id, kind, read, funder, study_name, registration] = texts;
        let number = match (doi, pubmed_id) {
            (Some(doi), None) => Number::doi(doi),
            (None, Some(id)) => Number::pubmed(id),
            _ => Err("Give the paper's `doi` or its `pubmed_id`, one of the two".into()),
        };
        let empty = |name: &str| match asked.get(name) {
            None | Some(Value::Null) => true,
            Some(value) => value.as_str().is_some_and(|s| s.trim().is_empty()),
        };
        let needed = FINDING[..NEEDED]
            .iter()
            .chain(&["study_kind", "read", "about", "on"]);
        let lacks: Vec<String> = needed
            .filter(|n| empty(n))
            .map(|n| format!("`{n}`"))
            .collect();
        let (true, Some(kind), Some(read)) = (lacks.is_empty(), kind, read) else {
            return bad(format!("The call needs {}", lacks.join(", ")));
        };
        let contains = asked.get("direction").and_then(Value::as_str) == Some("contains");
        match asked.get("amount") {
            None | Some(Value::Null) => {}
            Some(Value::String(_)) if contains => {}
            Some(Value::String(_)) => {
                return bad(
                    "`amount` is how much of one substance another holds, so it goes with the `direction` `contains`".into(),
                );
            }
            Some(_) => return bad("`amount` is text".into()),
        }
        Ok(Ask {
            asked,
            number: number.map_err(NotSaved::BadAsk)?,
            told: Told {
                kind,
                read,
                funder,
                study_name,
                registration,
            },
        })
    }

    fn named(&self) -> String {
        match &self.number {
            Number::Doi(doi) => format!("the DOI {doi}"),
            Number::PubMed(id) => format!("the PubMed id {id}"),
        }
    }

    /// The link that says what a thing is made of, when the finding shows one, and the kind of record it joins.
    fn made_of(&self) -> Option<(&'static str, &'static str)> {
        let way = self.asked.get("direction").and_then(Value::as_str)?;
        let (link, _) = kinds::MADE_OF.iter().find(|(_, w)| *w == way)?;
        Some((
            *link,
            if *link == "CONTAINS" {
                "Substance"
            } else {
                "BodyPart"
            },
        ))
    }

    /// What acts, and what it acts on.
    fn things(&self, reader: &dyn Reader) -> Result<[Thing; 2], NotSaved> {
        let find = |field: &str| thing(reader, field, &self.asked[field]);
        let (about, on) = (find("about")?, find("on")?);
        if about.id == on.id {
            return Err(NotSaved::BadAsk(format!(
                "`about` and `on` are both {}",
                about.id
            )));
        }
        if let Some((_, kind)) = self
            .made_of()
            .filter(|(_, k)| [about.kind, on.kind] != [*k, *k])
        {
            return Err(NotSaved::BadAsk(format!(
                "A finding with the `direction` `{}` has a {kind} under `about` and under `on`",
                self.asked["direction"].as_str().unwrap_or_default()
            )));
        }
        Ok([about, on])
    }

    /// Make what is not held, a part before the outcome that measures it, and nothing twice.
    fn keep(
        thing: &Thing,
        batch: &mut dyn Writer,
        facts: &WriterFacts,
        done: &mut Proposed,
    ) -> Result<(), NotSaved> {
        if done.made.contains(&thing.id) || done.used.contains(&thing.id) {
            return Ok(());
        }
        if let Some(part) = &thing.measures {
            Self::keep(part, batch, facts, done)?;
        }
        let Some(make) = &thing.make else {
            done.used.push(thing.id.clone());
            return Ok(());
        };
        batch.put_record(
            thing.kind,
            &thing.id,
            credited(make.clone(), facts),
            Expect::New,
        )?;
        done.made.push(thing.id.clone());
        if let Some(part) = &thing.measures {
            let by = credited(Properties::new(), facts);
            batch.put_link("MEASURES", thing.kind, &thing.id, part.kind, &part.id, by)?;
            done.linked
                .push(format!("{} MEASURES {}", thing.id, part.id));
        }
        Ok(())
    }

    fn save(
        &self,
        batch: &mut dyn Writer,
        reading: &Reading,
        facts: &WriterFacts,
    ) -> Result<Proposed, NotSaved> {
        let things = self.things(&*batch)?;
        let paper = paper(&self.number, reading)?;
        let mut done = Proposed {
            looked_in: found(reading)
                .map(|(register, _)| register.to_string())
                .collect(),
            day: reading.day.clone(),
            not_reached: not_reached(reading),
            notices: found(reading)
                .flat_map(|(_, p)| p.notices.iter().map(told))
                .collect(),
            ..Proposed::default()
        };
        for thing in &things {
            Self::keep(thing, batch, facts, &mut done)?;
        }
        let source = paper.keep(batch, &self.told, reading, facts, &mut done)?;

        let said = self
            .asked
            .iter()
            .filter(|(name, _)| FINDING.contains(&name.as_str()));
        // The size of an effect is a number, and whoever writes -5 for it means what -5.0 means.
        let number = |name: &str, value: &Value| match value {
            Value::Int(whole) if name.starts_with("effect") => Value::Float(*whole as f64),
            other => other.clone(),
        };
        let mut finding: Properties = said
            .map(|(name, value)| (name.clone(), number(name, value)))
            .collect();
        finding.extend(
            facts
                .writes_for
                .as_deref()
                .map(|who| ("proposed_by".to_string(), who.into())),
        );
        let id = free_id(&*batch, &format!("fnd:{}", paper.number()))?;
        batch.put_record("Finding", &id, credited(finding, facts), Expect::New)?;
        let [about, on] = &things;
        for (link, kind, to) in [
            ("FROM", "Source", &source),
            ("ABOUT", about.kind, &about.id),
            ("ON", on.kind, &on.id),
        ] {
            batch.put_link(
                link,
                "Finding",
                &id,
                kind,
                to,
                credited(Properties::new(), facts),
            )?;
        }
        if let Some((link, kind)) = self.made_of() {
            let amount = self.asked.get("amount").filter(|a| !a.is_null());
            if batch.link(link, &about.id, &on.id)?.is_none() {
                let mut says: Properties = [("shown_by".to_string(), id.as_str().into())].into();
                says.extend(amount.map(|a| ("amount".to_string(), a.clone())));
                batch.put_link(link, kind, &about.id, kind, &on.id, credited(says, facts))?;
                done.linked.push(format!("{} {link} {}", about.id, on.id));
            } else if amount.is_some() {
                return Err(NotSaved::BadAsk(format!(
                    "{} {link} {} is held already, with the amount it was given. Leave `amount` out, and this finding is kept beside the one that shows it",
                    about.id, on.id
                )));
            }
        }
        done.made.push(id.clone());
        done.finding = id;
        Ok(done)
    }
}
