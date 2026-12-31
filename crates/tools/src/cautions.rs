//! `cautions`: what the records hold against taking two things together.
//!
//! It is handed a reader and nothing to write with. A caution is a lead and no proof that the two interact in people:
//! it is worked out when asked for and kept nowhere, it supports no claim and changes no grade. It follows only what a
//! finding says directly: no effect is carried along a chain, no amount is worked out and nothing is added together.
//! That no caution is found is said as that, with where it looked, and never as a sign that the two are safe together.

use graph::{GraphError, Properties, Reader, Record};
use kinds::FOOTING;

use crate::weighed::{
    Group, How, Looked, NotAnswered, Shown, Step, Strength, bad, name, named, only, steps_from,
};

/// Changes when what a caution is, or how it is weighed, changes.
pub const CAUTIONS: &str = "cautions-1";
/// The links it follows. A finding joins what it is about to what it is on.
const FOLLOWED: [&str; 2] = ["CONTAINS", "a finding's ABOUT and ON"];
/// How far from each of the two it takes what a thing contains and what the body makes of it.
const REACH: usize = 3;
const MOST_CAUTIONS: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// Findings say that both push one thing the same way.
    SameWay,
    /// A finding says that a part or process of the body acts on the one, and another that the other slows or speeds
    /// that part or process: it may change how much of the one stays in the body.
    Handles,
}

/// One of the two things, in a caution.
#[derive(Debug, Clone, PartialEq)]
pub struct Side {
    /// What the findings are about: the thing asked about, something it contains, or something the body makes of it.
    pub thing: String,
    /// How the thing asked about leads to it. Empty when it is that thing itself.
    pub through: Vec<Step>,
    /// The findings that say it.
    pub shown: Vec<Shown>,
    /// Findings on the same two things that say otherwise: no effect, mixed ones, or the other way.
    pub otherwise: Vec<Shown>,
    /// The weakest of the steps that lead to the thing and of the best finding that says it.
    pub strength: Strength,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Caution {
    pub kind: Kind,
    /// What both push, or the part or process of the body that acts on the one.
    pub on: String,
    /// `raises` or `lowers`: the way both push it, or the way the other pushes what acts on the one.
    pub direction: String,
    /// For `Handles`, which of the two the body handles so: 0 or 1.
    pub handled: Option<usize>,
    /// The two things, in the order asked.
    pub sides: [Side; 2],
    /// That of its weaker side.
    pub strength: Strength,
    /// The caution in words.
    pub says: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cautioned {
    pub asked: [String; 2],
    pub looked: Looked,
    /// The strongest first.
    pub cautions: Vec<Caution>,
    /// How many findings it read for each of the two: about the thing, what it contains and what the body makes of
    /// it, and about what acts on those.
    pub read: [usize; 2],
    /// There were more cautions than are given, or more that a thing leads to than was read.
    pub cut_short: bool,
    /// What has to be said with any answer made from this.
    pub told: Vec<String>,
}

/// A thing one of the two leads to, with what findings say it pushes and what acts on it.
struct Reached {
    thing: String,
    through: Vec<Step>,
    pushes: Vec<Push>,
    handlers: Vec<Push>,
}

/// One thing pushing another one way: `says` holds the findings that say so.
struct Push {
    way: &'static str,
    says: Step,
    otherwise: Vec<Shown>,
}

const WAYS: [&str; 2] = ["raises", "lowers"];

impl Push {
    /// Each way a step is said to go, with the findings that say otherwise beside it.
    fn of(step: &Step, ways: &[&'static str]) -> Vec<Push> {
        let mut pushes = vec![];
        for way in ways {
            let against = |s: &&Shown| !s.says_so() || WAYS.contains(&s.direction.as_str());
            let same = [*way];
            // What acts on a thing is taken whichever way its findings word it.
            let says = match WAYS.contains(way) {
                true => step.saying(&same),
                false => step.saying(&["acts_on", "raises", "lowers"]),
            };
            let Some(says) = says else { continue };
            let otherwise = step.shown.iter().filter(against);
            let otherwise = otherwise.filter(|s| !says.shown.contains(s));
            pushes.push(Push {
                way,
                otherwise: otherwise.cloned().collect(),
                says,
            });
        }
        pushes
    }
}

struct Looking<'a> {
    reader: &'a dyn Reader,
    group: Group,
    /// More lay past what was read.
    further: bool,
    /// The findings read, for the side being read.
    read: Vec<String>,
}

impl Looking<'_> {
    fn note(&mut self, steps: &[Step]) {
        for shown in steps.iter().flat_map(|s| &s.shown) {
            if !self.read.contains(&shown.finding) {
                self.read.push(shown.finding.clone());
            }
        }
    }

    fn is(&self, id: &str, kind: &str) -> Result<bool, GraphError> {
        let record = self.reader.record_by_id(id)?.one();
        Ok(record.is_some_and(|r| r.record_type == kind))
    }

    /// The thing, what it contains, and what a finding says it raises in the body when that is a substance.
    fn reach(&mut self, from: &str) -> Result<Vec<Reached>, GraphError> {
        let mut all: Vec<Reached> = vec![];
        let mut next = vec![(from.to_string(), vec![])];
        while let Some((thing, through)) = next.pop() {
            if all.iter().any(|r| r.thing == thing) {
                continue;
            }
            let steps = steps_from(self.reader, &thing, &self.group)?;
            self.note(&steps);
            let mut pushes = vec![];
            for step in &steps {
                let becomes = match step.how {
                    How::Contains => Some(step.clone()),
                    How::Acts if self.is(&step.to, "Substance")? => step.saying(&["raises"]),
                    _ => None,
                };
                // Only a finding that says a thing acts says which way, so no other step gives a push.
                pushes.extend(Push::of(step, &WAYS));
                let Some(becomes) = becomes else { continue };
                if through.len() >= REACH {
                    self.further = true;
                    continue;
                }
                let mut through: Vec<Step> = through.clone();
                through.push(becomes);
                next.insert(0, (step.to.clone(), through));
            }
            let handlers = self.handlers(&thing)?;
            all.push(Reached {
                thing,
                through,
                pushes,
                handlers,
            });
        }
        Ok(all)
    }

    /// The parts and processes of the body that a finding says act on a thing.
    fn handlers(&mut self, thing: &str) -> Result<Vec<Push>, GraphError> {
        let mut parts: Vec<String> = vec![];
        for on in self.reader.links_in(thing, Some("ON"))? {
            let finding = on?.from;
            for about in self.reader.links_out(&finding, Some("ABOUT"))? {
                let part = about?.to;
                if !parts.contains(&part) && self.is(&part, "BodyPart")? {
                    parts.push(part);
                }
            }
        }
        parts.sort();
        let mut handlers = vec![];
        for part in parts {
            let steps = steps_from(self.reader, &part, &self.group)?;
            let acts: Vec<Step> = steps
                .into_iter()
                .filter(|s| s.how == How::Acts && s.to == thing)
                .collect();
            self.note(&acts);
            handlers.extend(acts.iter().flat_map(|s| Push::of(s, &["acts_on"])));
        }
        Ok(handlers)
    }
}

fn side(reached: &Reached, push: &Push) -> Side {
    let steps = reached.through.iter().chain([&push.says]);
    Side {
        thing: reached.thing.clone(),
        through: reached.through.clone(),
        shown: push.says.shown.clone(),
        otherwise: push.otherwise.clone(),
        strength: steps
            .map(|s| s.strength)
            .min()
            .unwrap_or(Strength::NoSource),
    }
}

/// Every caution between one thing the first leads to and one the second does.
fn between(a: &Reached, b: &Reached) -> Vec<Caution> {
    let mut found = vec![];
    let mut keep = |kind, on: &str, way: &str, handled, sides: [Side; 2]| {
        found.push(Caution {
            kind,
            on: on.into(),
            direction: way.into(),
            handled,
            strength: sides[0].strength.min(sides[1].strength),
            sides,
            says: String::new(),
        });
    };
    for pa in &a.pushes {
        for pb in &b.pushes {
            if pa.says.to == pb.says.to && pa.way == pb.way {
                keep(
                    Kind::SameWay,
                    &pa.says.to,
                    pa.way,
                    None,
                    [side(a, pa), side(b, pb)],
                );
            }
        }
        // What acts on the second, the first slows or speeds.
        for hb in b.handlers.iter().filter(|h| h.says.from == pa.says.to) {
            keep(
                Kind::Handles,
                &pa.says.to,
                pa.way,
                Some(1),
                [side(a, pa), side(b, hb)],
            );
        }
    }
    for pb in &b.pushes {
        for ha in a.handlers.iter().filter(|h| h.says.from == pb.says.to) {
            keep(
                Kind::Handles,
                &pb.says.to,
                pb.way,
                Some(0),
                [side(a, ha), side(b, pb)],
            );
        }
    }
    found
}

/// How one of the two leads to a thing its findings are about, in words.
fn leads(reader: &dyn Reader, through: &[Step]) -> Result<String, GraphError> {
    let mut said = vec![];
    for step in through {
        let (from, to) = (name(reader, &step.from)?, name(reader, &step.to)?);
        said.push(match step.how {
            How::Contains => format!("{from} contains {to}"),
            _ => format!("a finding says that {from} raises {to} in the body"),
        });
    }
    Ok(said.join(", and "))
}

fn thing(asked: &Properties, field: &str, reader: &dyn Reader) -> Result<Record, NotAnswered> {
    let what_for = "one of the two things";
    named(asked, field, what_for, &["Substance", "Factor"], reader)
}

/// `asked` holds `first` and `second`, each the id of a substance or a factor. Nothing is written.
pub fn cautions(asked: &Properties, reader: &dyn Reader) -> Result<Cautioned, NotAnswered> {
    only(asked, &["first", "second"])?;
    let two = [
        thing(asked, "first", reader)?,
        thing(asked, "second", reader)?,
    ];
    if two[0].id == two[1].id {
        return bad("`first` and `second` name one thing, and a caution is between two");
    }
    let read_at = reader.commit_number();
    let mut looking = Looking {
        reader,
        group: Group::default(),
        further: false,
        read: vec![],
    };
    let first = looking.reach(&two[0].id)?;
    let read_first = std::mem::take(&mut looking.read).len();
    let second = looking.reach(&two[1].id)?;
    let mut done = Cautioned {
        asked: [two[0].id.clone(), two[1].id.clone()],
        read: [read_first, looking.read.len()],
        cut_short: looking.further,
        ..Cautioned::default()
    };

    // What one of them contains or becomes is not set against itself.
    let mut shared: Vec<&str> = vec![];
    // Each side holds a thing once, so each shared thing is met once.
    for a in &first {
        for b in &second {
            match a.thing == b.thing {
                true => shared.push(&a.thing),
                false => done.cautions.extend(between(a, b)),
            }
        }
    }
    let order = |c: &Caution| {
        let things = c.sides.clone().map(|s| s.thing);
        (
            std::cmp::Reverse(c.strength),
            c.kind,
            c.on.clone(),
            c.direction.clone(),
            things,
        )
    };
    done.cautions.sort_by_key(order);
    if done.cautions.len() > MOST_CAUTIONS {
        done.cautions.truncate(MOST_CAUTIONS);
        done.cut_short = true;
    }

    let names = [name(reader, &two[0].id)?, name(reader, &two[1].id)?];
    let mut stands_for: Vec<String> = vec![];
    for caution in &mut done.cautions {
        let on = name(reader, &caution.on)?;
        let [a, b] = [0, 1].map(|i| name(reader, &caution.sides[i].thing));
        let (a, b) = (a?, b?);
        let way = caution.direction.trim_end_matches('s');
        let said = match caution.handled {
            None => format!("Findings say that {a} and {b} both {way} {on}."),
            Some(which) => {
                let (handled, other) = if which == 0 { (&a, &b) } else { (&b, &a) };
                format!(
                    "A finding says that {on} acts on {handled}, and another that {other} {way}s {on}: that may change how much {handled} stays in the body."
                )
            }
        };
        caution.says = format!(
            "{said} It is as strong as its weaker side, of which this is so: {}.",
            caution.strength.why()
        );
        for (side, of) in caution.sides.iter().zip(&names) {
            if side.through.is_empty() {
                continue;
            }
            let studied = name(reader, &side.thing)?;
            let line = format!(
                "What is shown for {studied} was studied on {studied}, and not on {of} itself: {}.",
                leads(reader, &side.through)?
            );
            if !stands_for.contains(&line) {
                stands_for.push(line);
            }
        }
    }

    let sides = || done.cautions.iter().flat_map(|c| &c.sides);
    let through = sides().flat_map(|s| &s.through).flat_map(|s| &s.shown);
    let under = sides().flat_map(|s| s.shown.iter().chain(&s.otherwise));
    done.looked = Looked::of(
        format!("{CAUTIONS}, {FOOTING}"),
        read_at,
        &FOLLOWED,
        REACH,
        through.chain(under),
    );

    let [a, b] = &names;
    done.told.push(
        "A caution is a lead and no proof that the two interact in people: it is as strong as the weaker of its two sides, it is kept nowhere, and it supports no claim and changes no grade.".into(),
    );
    done.told.push(
        "No amount is worked out and effects are not added together: a caution does not say how much, or at what dose.".into(),
    );
    done.told.push(
        "Whoever prescribed a medicine is the one to ask about it. Nothing here is advice to change how one is taken.".into(),
    );
    done.told.push(
        "Only what is held here was read, and only what a finding says directly was followed. That nothing more is shown is no proof that there is nothing more.".into(),
    );
    let looked_for = "findings that both push one thing the same way, and a finding that one of them slows or speeds a part or process of the body that acts on the other";
    let among = format!(
        "among {} finding(s) read for {a} and {} for {b}, in what was held at write {read_at}",
        done.read[0], done.read[1]
    );
    done.told.push(match done.cautions.len() {
        0 => format!(
            "No caution was found here for {a} and {b}. It looked for {looked_for}, {among}. That says what is held here, and not that the two are safe together."
        ),
        n => format!(
            "{n} caution(s) were found here for {a} and {b}, the strongest first. It looked for {looked_for}, {among}."
        ),
    });
    done.told
        .extend(done.looked.doubted("under these cautions"));
    done.told.extend(stands_for);
    for id in shared {
        done.told.push(format!(
            "{} is reached from both {a} and {b}: it is one of them, or one contains it, or the body makes it of one. Nothing is set against itself.",
            name(reader, id)?
        ));
    }
    if done.cut_short {
        done.told.push(
            "There were more cautions than are shown, or more that one of the two leads to than was read.".into(),
        );
    }
    Ok(done)
}
