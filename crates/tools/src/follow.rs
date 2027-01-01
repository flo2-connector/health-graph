//! `follow`: what the records say follows from one thing, step by step.
//!
//! It is handed a reader and nothing to write with. A path is a lead and never a finding: it is worked out when asked
//! for and kept nowhere, it supports no claim and changes no grade. The group asked for is used and not kept. No amount
//! is worked out along a path, and effects are never added together.

use graph::{GraphError, Properties, Reader, Record, Value};
use kinds::{FOOTING, Studied};

use crate::weighed::{Group, How, Looked, NotAnswered, Step, bad, name, named, only, steps_from};

/// Changes when what a path is, or how its steps are weighed, changes.
pub const FOLLOW: &str = "follow-2";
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

struct Ask {
    from: Record,
    group: Group,
    steps: usize,
}

impl Ask {
    fn read(asked: &Properties, reader: &dyn Reader) -> Result<Self, NotAnswered> {
        only(asked, &["from", "sex", "age", "steps"])?;
        let types = ["Substance", "Factor", "BodyPart"];
        let from = named(asked, "from", "the thing to follow", &types, reader)?;
        let sex = match asked.get("sex") {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) if ["men", "women"].contains(&s.as_str()) => Some(s.clone()),
            Some(_) => return bad("`sex` is `men` or `women`, or left out"),
        };
        let whole = |name: &str, most: i64| match asked.get(name) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Int(n)) if (0..=most).contains(n) => Ok(Some(*n)),
            Some(_) => bad(format!("`{name}` is a whole number from 0 to {most}")),
        };
        let most = MOST_STEPS as i64;
        let steps = whole("steps", most)?.unwrap_or(most) as usize;
        let age = whole("age", 130)?;
        Ok(Ask {
            from,
            group: Group { sex, age },
            steps,
        })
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
        let mut next = steps_from(self.reader, at, &self.ask.group)?;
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
pub fn follow(asked: &Properties, reader: &dyn Reader) -> Result<Followed, NotAnswered> {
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
    let steps = || done.paths.iter().flat_map(|p| &p.steps);
    done.looked = Looked::of(
        format!("{FOLLOW}, {FOOTING}"),
        read_at,
        &FOLLOWED,
        ask.steps,
        steps().flat_map(|s| &s.shown),
    );
    let mut at_odds: Vec<(&str, &str)> = vec![];
    for step in steps().filter(|s| s.at_odds()) {
        let ends = (step.from.as_str(), step.to.as_str());
        if !at_odds.contains(&ends) {
            at_odds.push(ends);
        }
    }
    let at_odds = at_odds.len();
    if done.paths.is_empty() {
        done.told.push(format!(
            "Nothing recorded follows from {asked_about}. It looked along {}, up to {} step(s), in what was held at write {read_at}. That says what is held here, and not that it does nothing.",
            FOLLOWED.join(", "),
            ask.steps
        ));
    }
    done.told.extend(done.looked.doubted("on these paths"));
    if at_odds > 0 {
        done.told.push(format!(
            "On {at_odds} step(s) the findings do not say the same: each says which way, and one that found no effect makes no step stronger."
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
    if let Some(group) = ask.group.words() {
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
