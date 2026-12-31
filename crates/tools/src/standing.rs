//! What the registers' notices make of a source's standing. Nobody says a standing: it comes from here.
//!
//! The worst notice in any list decides. A list that could not be asked leaves a paper with nothing worse than a
//! correction `not_checked`; a retraction or a concern that was found stands all the same.

use graph::{Properties, Record, Value, props};
use lookup::{Notice, NoticeKind, Paper, Reading, Register, Said};

/// Every field of a source that a look in the registers sets.
const FIELDS: [&str; 6] = [
    "standing",
    "standing_reason",
    "standing_date",
    "standing_notice",
    "checked_on",
    "checked_against",
];

#[derive(Debug)]
pub struct Standing {
    is: &'static str,
    /// Not looked for in every list, and nothing worse than a correction in the others.
    unasked: bool,
    fields: Properties,
}

/// From good to worst, as a source's `standing` says it.
fn rank(standing: &str) -> usize {
    let order = [
        "good",
        "corrected",
        "not_checked",
        "questioned",
        "retracted",
    ];
    order.iter().position(|s| *s == standing).unwrap_or(2)
}

fn makes_it(kind: NoticeKind) -> &'static str {
    match kind {
        NoticeKind::Retraction => "retracted",
        NoticeKind::Concern | NoticeKind::Withdrawal => "questioned",
        NoticeKind::Correction => "corrected",
        NoticeKind::NewerVersion => "good",
        NoticeKind::Other => "not_checked",
    }
}

/// One notice in a line: who says what, when and where.
pub fn told(notice: &Notice) -> String {
    let parts = [
        Some(&notice.said_as),
        notice.date.as_ref(),
        notice.doi.as_ref(),
    ];
    let parts: Vec<&str> = parts.into_iter().flatten().map(String::as_str).collect();
    format!("{}: {}", notice.from, parts.join(", "))
}

/// The registers that hold the paper, with what they say of it.
pub fn found(reading: &Reading) -> impl Iterator<Item = (Register, &Paper)> {
    reading
        .registers
        .iter()
        .filter_map(|(register, said)| match said {
            Said::Found(paper) => Some((*register, paper)),
            _ => None,
        })
}

/// The registers that did not answer, with why.
pub fn not_reached(reading: &Reading) -> Vec<String> {
    let said = reading
        .registers
        .iter()
        .filter_map(|(register, said)| match said {
            Said::CouldNotAsk(why) => Some(format!("{register}: {why}")),
            _ => None,
        });
    said.collect()
}

/// Asked of a paper that some register holds.
pub fn standing(reading: &Reading) -> Standing {
    let notices: Vec<(&Paper, &Notice)> = found(reading)
        .flat_map(|(_, p)| p.notices.iter().map(move |n| (p, n)))
        .collect();
    let worst = notices
        .iter()
        .map(|(_, n)| makes_it(n.kind))
        .max_by_key(|s| rank(s))
        .unwrap_or("good");
    let missed = not_reached(reading);
    if !missed.is_empty() && rank(worst) < rank("not_checked") {
        let why = format!("not every list could be asked on {}", reading.day);
        return Standing {
            is: "not_checked",
            unasked: true,
            fields: props! { "standing" => "not_checked", "standing_reason" => why },
        };
    }
    let deciding: Vec<_> = notices
        .iter()
        .filter(|(_, n)| makes_it(n.kind) == worst)
        .collect();
    let mut fields = props! { "standing" => worst };
    let mut set = |name: &str, value: String| fields.insert(name.into(), Value::from(value));
    if worst != "not_checked" {
        let lists: Vec<String> = found(reading)
            .map(|(register, _)| register.to_string())
            .collect();
        set("checked_on", reading.day.clone());
        set("checked_against", lists.join("; "));
    }
    if worst != "good" {
        set(
            "standing_reason",
            deciding
                .iter()
                .map(|(_, n)| told(n))
                .collect::<Vec<_>>()
                .join("; "),
        );
        // The latest that names its day. A register can give a month or a year alone, or nothing.
        let whole = |n: &Notice| n.date.clone().filter(|d| d.len() == 10);
        let latest = deciding
            .iter()
            .max_by_key(|(_, n)| (whole(n), n.doi.is_some()));
        if let Some((paper, notice)) = latest.filter(|_| worst != "not_checked") {
            // With no day given it is the day it was seen: the reason above says all the register does.
            set(
                "standing_date",
                whole(notice).unwrap_or_else(|| reading.day.clone()),
            );
            let page = match (&paper.pubmed_id, &paper.doi) {
                (Some(id), _) => format!("https://pubmed.ncbi.nlm.nih.gov/{id}/"),
                (None, Some(doi)) => format!("https://doi.org/{doi}"),
                (None, None) => String::new(),
            };
            set("standing_notice", notice.doi.clone().unwrap_or(page));
        }
    }
    Standing {
        is: worst,
        unasked: false,
        fields,
    }
}

impl Standing {
    pub fn fields(&self) -> Properties {
        self.fields.clone()
    }

    /// What to set and what to take away on a source already held, or nothing. A look can make a standing worse and
    /// fill one in that was not known. It never lifts one: a source somebody questioned, or that was reinstated after
    /// a notice the lists still carry, is for a person to judge.
    pub fn moves(&self, held: &Record) -> Option<(Properties, Vec<String>)> {
        let is = held
            .properties
            .get("standing")
            .and_then(Value::as_str)
            .unwrap_or("not_checked");
        let moves = match is {
            "reinstated" => false,
            _ if self.unasked => false,
            "not_checked" => true,
            _ => rank(self.is) > rank(is) || (self.is == is && is == "good"),
        };
        moves.then(|| {
            let gone = FIELDS
                .iter()
                .filter(|f| !self.fields.contains_key(**f) && held.properties.contains_key(**f));
            (self.fields(), gone.map(|f| f.to_string()).collect())
        })
    }
}
