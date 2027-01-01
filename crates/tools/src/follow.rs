//! `follow`: what the records say follows from one thing, step by step.
//!
//! It is handed a reader and nothing to write with. A path is a lead and never a finding: it is worked out when asked
//! for and kept nowhere, it supports no claim and changes no grade. The group asked for is used and not kept. No amount
//! is worked out along a path, and effects are never added together.

use std::fmt;

use graph::{CommitNumber, GraphError, Properties, Reader, Record, Value};
use kinds::{FOOTING, Footing, MADE_OF, Studied, studied};

/// Changes when what a path is, or how its steps are weighed, changes.
pub const FOLLOW: &str = "follow-1";
/// The links a path runs along. A finding joins what it is about to what it is on.
const FOLLOWED: [&str; 4] = [
    "CONTAINS",
    "PART_OF",
    "MEASURES",
    "a finding's ABOUT and ON",
];
/// How many steps a path has at most, unless fewer are asked for.
const MOST_STEPS: usize = 6;
const MOST_PATHS: usize = 100;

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

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub from: String,
    pub to: String,
    pub how: How,
    /// Every finding that shows it. None for what an outcome measures.
    pub shown: Vec<Shown>,
    /// That of its strongest finding.
    pub strength: Strength,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    pub steps: Vec<Step>,
    /// Which step is the weakest: the first of them, counted from 0.
    pub weakest: usize,
}

/// The findings on the paths, by whether they studied the group asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ForGroup {
    pub group: String,
    pub studied: Vec<String>,
    pub did_not: Vec<String>,
    pub do_not_say: Vec<String>,
}

/// Which rules made an answer, at what moment, and where it looked. An answer is copied out and read later, and what
/// it does not hold is only as wide as this.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Looked {
    /// The rules that made it: this tool's, and those that say how far a finding can be leaned on.
    pub rules: String,
    /// The number of the last write it read. A later write may change the answer.
    pub read_at: CommitNumber,
    /// The links it followed, and no others.
    pub along: Vec<String>,
    /// How many steps from the thing asked about it went, at most.
    pub steps: usize,
    /// How many findings stand on the paths it gives.
    pub findings: usize,
    /// How many of them come from a source that is retracted or questioned, or that nobody has looked up.
    pub from_doubted_sources: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Followed {
    pub from: String,
    pub looked: Looked,
    pub paths: Vec<Path>,
    /// There were more paths, or longer ones, than are given.
    pub cut_short: bool,
    pub for_group: Option<ForGroup>,
    /// What has to be said with any answer made from this.
    pub told: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum NotFollowed {
    /// Something in the call is missing or wrong.
    BadAsk(String),
    /// The graph could not be read.
    Refused(GraphError),
}

impl From<GraphError> for NotFollowed {
    fn from(e: GraphError) -> Self {
        NotFollowed::Refused(e)
    }
}

impl fmt::Display for NotFollowed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            NotFollowed::BadAsk(why) => write!(f, "{why}."),
            NotFollowed::Refused(e) => write!(f, "{e}."),
        }
    }
}

impl std::error::Error for NotFollowed {}

struct Ask {
    from: Record,
    sex: Option<String>,
    age: Option<i64>,
    steps: usize,
}

impl Ask {
    fn read(asked: &Properties, reader: &dyn Reader) -> Result<Self, NotFollowed> {
        let bad = |why: String| Err(NotFollowed::BadAsk(why));
        if let Some(odd) = asked
            .keys()
            .find(|k| !["from", "sex", "age", "steps"].contains(&k.as_str()))
        {
            return bad(format!("There is no field `{odd}` here"));
        }
        let Some(id) = asked.get("from").and_then(Value::as_str) else {
            return bad("The call needs `from`: the id of the thing to follow".into());
        };
        let Some(from) = reader.record_by_id(id)?.one() else {
            return bad(format!("`from` names {id}, and nothing has that id"));
        };
        if !["Substance", "Factor", "BodyPart"].contains(&from.record_type.as_str()) {
            return bad("`from` is a Substance, Factor or BodyPart".into());
        }
        let sex = match asked.get("sex") {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) if ["men", "women"].contains(&s.as_str()) => Some(s.clone()),
            Some(_) => return bad("`sex` is `men` or `women`, or left out".into()),
        };
        let whole = |name: &str, most: i64| match asked.get(name) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Int(n)) if (0..=most).contains(n) => Ok(Some(*n)),
            Some(_) => Err(NotFollowed::BadAsk(format!(
                "`{name}` is a whole number from 0 to {most}"
            ))),
        };
        let most = MOST_STEPS as i64;
        let steps = whole("steps", most)?.unwrap_or(most) as usize;
        Ok(Ask {
            from,
            sex,
            age: whole("age", 130)?,
            steps,
        })
    }

    /// The group asked for, in words, when one was.
    fn group(&self) -> Option<String> {
        let who = self.sex.as_deref().unwrap_or("people");
        match (&self.sex, self.age) {
            (None, None) => None,
            (_, None) => Some(who.into()),
            (_, Some(age)) => Some(format!("{who} of about {age}")),
        }
    }
}

fn text<'r>(record: &'r Record, property: &str) -> &'r str {
    let value = record.properties.get(property).and_then(Value::as_str);
    value.unwrap_or_default().trim()
}

fn name(reader: &dyn Reader, id: &str) -> Result<String, GraphError> {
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
    ask: &Ask,
) -> Result<Shown, GraphError> {
    // What is so of the finding is said in `kinds`, once. Only the order of the steps is this tool's.
    let footing = Footing::of(reader, finding)?;
    let seen_in = footing.seen_in.as_str();
    let asked = ask.sex.is_some() || ask.age.is_some();
    let studied = asked.then(|| studied(finding, ask.sex.as_deref(), ask.age));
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
fn steps_from(reader: &dyn Reader, at: &str, ask: &Ask) -> Result<Vec<Step>, GraphError> {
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
            let shown = shown(reader, &finding, how == How::Acts, ask)?;
            match steps.iter_mut().find(|s| s.how == how && s.to == to) {
                Some(step) => {
                    step.strength = step.strength.max(shown.strength);
                    step.shown.push(shown);
                }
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

impl Step {
    /// Whether anything follows from it. A finding of no effect, or of mixed ones, ends its path.
    fn leads_on(&self) -> bool {
        let acts = |s: &Shown| ["raises", "lowers", "acts_on"].contains(&s.direction.as_str());
        self.how != How::Acts || self.shown.iter().any(acts)
    }
}

struct Walk<'a> {
    reader: &'a dyn Reader,
    ask: &'a Ask,
    trail: Vec<Step>,
    done: Followed,
}

impl Walk<'_> {
    fn keep(&mut self) {
        let weakest = (0..self.trail.len()).min_by_key(|i| self.trail[*i].strength);
        self.done.paths.push(Path {
            steps: self.trail.clone(),
            weakest: weakest.unwrap_or_default(),
        });
    }

    fn from(&mut self, at: &str) -> Result<(), GraphError> {
        let been = |to: &str| self.ask.from.id == to || self.trail.iter().any(|s| s.to == to);
        let mut next = steps_from(self.reader, at, self.ask)?;
        next.retain(|step| !been(&step.to));
        if self.trail.len() >= self.ask.steps && !next.is_empty() {
            self.done.cut_short = true;
            next.clear();
        }
        if next.is_empty() && !self.trail.is_empty() {
            self.keep();
        }
        for step in next {
            if self.done.paths.len() >= MOST_PATHS {
                self.done.cut_short = true;
                break;
            }
            let (leads_on, to) = (step.leads_on(), step.to.clone());
            self.trail.push(step);
            if leads_on {
                self.from(&to)?;
            } else {
                self.keep();
            }
            self.trail.pop();
        }
        Ok(())
    }
}

/// `asked` holds `from`, the id of a substance, a factor or a part of the body. `sex` (`men` or `women`) and `age` name
/// a group in the research to answer for, and `steps` how long a path may be. Nothing is written.
pub fn follow(asked: &Properties, reader: &dyn Reader) -> Result<Followed, NotFollowed> {
    let ask = Ask::read(asked, reader)?;
    let read_at = reader.commit_number();
    let done = Followed {
        from: ask.from.id.clone(),
        ..Followed::default()
    };
    let mut walk = Walk {
        reader,
        ask: &ask,
        trail: vec![],
        done,
    };
    walk.from(&ask.from.id)?;
    let mut done = walk.done;

    done.told.push(
        "Each path is a lead and never a finding: it is as strong as its weakest step, it is kept nowhere, and it supports no claim and changes no grade.".into(),
    );
    done.told
        .push("No amount is worked out along a path, and effects are not added together.".into());
    let asked_about = name(reader, &ask.from.id)?;
    // Which rules made this, at what moment, and where it looked.
    let mut on_paths: Vec<&Shown> = vec![];
    for shown in done
        .paths
        .iter()
        .flat_map(|p| &p.steps)
        .flat_map(|s| &s.shown)
    {
        if !on_paths.iter().any(|s| s.finding == shown.finding) {
            on_paths.push(shown);
        }
    }
    done.looked = Looked {
        rules: format!("{FOLLOW}, {FOOTING}"),
        read_at,
        along: FOLLOWED.map(Into::into).to_vec(),
        steps: ask.steps,
        findings: on_paths.len(),
        from_doubted_sources: on_paths.iter().filter(|s| !s.sound).count(),
    };
    if done.paths.is_empty() {
        done.told.push(format!(
            "Nothing recorded follows from {asked_about}. It looked along {}, up to {} step(s), in what was held at write {read_at}. That says what is held here, and not that it does nothing.",
            FOLLOWED.join(", "),
            ask.steps
        ));
    }
    if done.looked.from_doubted_sources > 0 {
        done.told.push(format!(
            "{} of the {} finding(s) on these paths come from a source that is retracted or questioned, or that nobody has looked up.",
            done.looked.from_doubted_sources, done.looked.findings
        ));
    }
    // What was studied on a thing it contains was not studied on the thing asked about.
    let mut held: Vec<&str> = vec![];
    for path in &done.paths {
        let first = &path.steps[0];
        if first.how == How::Contains && path.steps.len() > 1 && !held.contains(&first.to.as_str())
        {
            held.push(&first.to);
        }
    }
    for id in held {
        let link = reader.link("CONTAINS", &ask.from.id, id)?;
        let amount = link
            .as_ref()
            .and_then(|l| l.properties.get("amount"))
            .and_then(Value::as_str);
        let amount = amount.map_or("is not recorded".into(), |a| format!("is recorded as: {a}"));
        let inside = name(reader, id)?;
        done.told.push(format!(
            "What is shown past {inside} was studied on {inside}, which {asked_about} contains, and not on {asked_about} itself: that is not what was studied. How much {inside} it holds {amount}. No dose is worked out from that."
        ));
    }
    if let Some(group) = ask.group() {
        let mut by = ForGroup {
            group,
            ..ForGroup::default()
        };
        for shown in done
            .paths
            .iter()
            .flat_map(|p| &p.steps)
            .flat_map(|s| &s.shown)
        {
            let list = match shown.studied {
                Some(Studied::Yes) => &mut by.studied,
                Some(Studied::No) => &mut by.did_not,
                _ => &mut by.do_not_say,
            };
            if !list.contains(&shown.finding) {
                list.push(shown.finding.clone());
            }
        }
        done.told.push(format!(
            "Asked for {}: {} finding(s) studied that group, {} did not, and {} do not say.",
            by.group,
            by.studied.len(),
            by.did_not.len(),
            by.do_not_say.len()
        ));
        done.for_group = Some(by);
    }
    if done.cut_short {
        done.told
            .push("There were more paths, or longer ones, than are shown.".into());
    }
    Ok(done)
}
