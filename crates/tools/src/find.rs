//! `find`: the things held under a name, with their ids. Nothing is written.
//!
//! The other tools take ids, and this is where an agent gets them. A name is compared as `propose_finding` compares
//! it, so what is offered here is what a proposal would be told is held already.

use graph::{CommitNumber, Properties, Reader, Value};

use crate::thing::same_name;
use crate::weighed::{NotAnswered, bad, only, text};

/// Changes when what is found, or the order it comes in, changes.
pub const FIND: &str = "find-1";
/// The kinds of thing that are found by a name.
const KINDS: [&str; 4] = ["Substance", "Factor", "BodyPart", "Outcome"];
/// How many are shown at most.
const MOST_FOUND: usize = 50;

/// One thing held under the name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub id: String,
    pub kind: String,
    pub name: String,
    /// Its name is the one asked for, and does not only hold it.
    pub exact: bool,
    /// What tells it from another of its name: the kind of substance, the size of a part, the unit of an outcome.
    pub what: String,
}

/// What was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The name looked for, as it was compared.
    pub asked: String,
    pub rules: String,
    /// The number of the last write it read.
    pub read_at: CommitNumber,
    /// A name that is exactly the one asked for comes first.
    pub things: Vec<Named>,
    /// More were held than are shown.
    pub cut_short: bool,
    /// What has to be said with any answer made from this.
    pub told: Vec<String>,
}

/// `asked` holds `name`, the name to look for or a part of it, and may hold `type`. Nothing is written.
pub fn find(asked: &Properties, reader: &dyn Reader) -> Result<Found, NotAnswered> {
    only(asked, &["name", "type"])?;
    let name = asked.get("name").and_then(Value::as_str).map(same_name);
    let Some(name) = name.filter(|n| !n.is_empty()) else {
        return bad("The call needs `name`: the name to look for, or a part of it");
    };
    let kinds = match asked.get("type") {
        None | Some(Value::Null) => &KINDS[..],
        Some(kind) => match KINDS.iter().position(|k| kind.as_str() == Some(*k)) {
            Some(at) => &KINDS[at..=at],
            None => return bad("`type` is a Substance, Factor, BodyPart or Outcome"),
        },
    };
    let mut things = vec![];
    for kind in kinds {
        for record in reader.records_of_type(kind)? {
            let record = record?;
            let its = same_name(text(&record, "name"));
            if its.contains(&name) {
                let what = ["kind", "size", "unit"].map(|p| text(&record, p));
                let what = what.iter().find(|w| !w.is_empty()).copied();
                things.push(Named {
                    exact: its == name,
                    what: what.unwrap_or_default().into(),
                    name: text(&record, "name").into(),
                    kind: (*kind).into(),
                    id: record.id,
                });
            }
        }
    }
    things.sort_by(|a, b| (!a.exact, &a.name, &a.id).cmp(&(!b.exact, &b.name, &b.id)));
    let held = things.len();
    things.truncate(MOST_FOUND);
    let read_at = reader.commit_number();
    let mut told = vec![if held == 0 {
        format!(
            "Nothing is held here under a name with `{name}` in it. That says what is held here, and not that there is no such thing."
        )
    } else {
        let things = match held {
            1 => "1 thing is".to_string(),
            more => format!("{more} things are"),
        };
        format!(
            "{things} held here under a name with `{name}` in it. A name that is exactly that comes first."
        )
    }];
    told.push(format!(
        "Only names were read, as they were entered and as held at write {read_at}. A thing entered under another of its names is not found by this one."
    ));
    let same = |a: &&Named| a.exact;
    for kind in kinds {
        let twice = things.iter().filter(same).filter(|t| t.kind == *kind);
        if twice.count() > 1 {
            told.push(format!(
                "More than one {kind} is held under exactly this name. They were entered as different things: read each before one is used."
            ));
        }
    }
    if held > MOST_FOUND {
        told.push(format!(
            "Only the first {MOST_FOUND} are shown. Give more of the name, or a `type`."
        ));
    }
    Ok(Found {
        asked: name,
        rules: FIND.into(),
        read_at,
        things,
        cut_short: held > MOST_FOUND,
        told,
    })
}
