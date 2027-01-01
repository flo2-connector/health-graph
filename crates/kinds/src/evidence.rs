//! What stands under a claim, read from the records and handed to `grading` as what it amounts to.

use std::collections::BTreeSet;

use grading::{Evidence, Side, Weight, weigh};
use graph::{GraphError, Reader, Record};

use crate::{far_ends, nesting, source, study, text};

pub fn source_of(
    reader: &(impl Reader + ?Sized),
    finding: &str,
) -> Result<Option<Record>, GraphError> {
    match far_ends(reader, finding, "FROM")?.first() {
        Some(source) => reader.record("Source", source),
        None => Ok(None),
    }
}

/// What a finding of each kind should say. A laboratory study is not asked how many people it had.
fn asked(finding: &Record) -> &'static [&'static str] {
    if nesting::MADE_OF
        .iter()
        .any(|(_, way)| *way == text(finding, "direction"))
    {
        return match text(finding, "seen_in") {
            "people" => &["who_was_studied"],
            _ => &["studied_in"],
        };
    }
    match text(finding, "seen_in") {
        "people" => &[
            "who_was_studied",
            "sex_studied",
            "ages",
            "reported_apart",
            "left_out",
            "exposure",
            "given_as",
            "setting",
            "compared_with",
            "duration",
            "other_explanations",
            "how_many",
            "effect",
        ],
        "animals" => &[
            "studied_in",
            "exposure",
            "compared_with",
            "duration",
            "how_many",
        ],
        "cells" => &["studied_in", "exposure"],
        _ => &["studied_in"],
    }
}

/// What a finding does not say, of what its kind of study should. Anything missing caps the grade.
/// `ages` is said by an age, or by saying that the paper gives none.
pub fn missing(finding: &Record, source: &Record) -> Vec<&'static str> {
    let has = |p: &str| finding.properties.get(p).is_some_and(|v| !v.is_null());
    let said = |p: &&str| match *p {
        "ages" => has("age_youngest") || has("age_oldest") || has("ages_not_stated"),
        "how_many" | "effect" => has(p),
        p => !text(finding, p).is_empty(),
    };
    let mut missing: Vec<&'static str> = asked(finding)
        .iter()
        .filter(|p| !said(p))
        .copied()
        .collect();
    if text(source, "funder").is_empty() {
        missing.push("funder");
    }
    if text(source, "read") != "full_text" {
        missing.push("full_text");
    }
    missing
}

/// T3: a finding is for a claim or against it by what each says, and never by being put under it.
/// Nothing when it names no direction and the claim does.
fn side(claim: &str, finding: &str) -> Option<Side> {
    Some(match (claim, finding) {
        // What a thing is made of is neither for a claim nor against it.
        (_, "contains" | "part_of") => return None,
        (_, "mixed") => Side::Neither,
        (c, f) if c == f => Side::For,
        ("acts_on", "raises" | "lowers") => Side::For,
        (_, "acts_on") => return None,
        _ => Side::Against,
    })
}

pub fn weight(reader: &(impl Reader + ?Sized), claim: &Record) -> Result<Weight, GraphError> {
    let mut under = vec![];
    for id in far_ends(reader, &claim.id, "RESTS_ON")? {
        let Some(finding) = reader.record("Finding", &id)? else {
            continue;
        };
        let Some(source) = source_of(reader, &id)? else {
            continue;
        };
        let Some(side) = side(text(claim, "direction"), text(&finding, "direction")) else {
            continue;
        };
        // T6: studies confirmed to be one count as one.
        let mut studies = BTreeSet::new();
        for study in far_ends(reader, &source.id, "REPORTS")? {
            studies.extend(study::known_as(reader, &study)?.into_iter().next());
        }
        under.push(Evidence {
            side,
            counts: text(&finding, "state") == "accepted"
                && text(&finding, "seen_in") == "people"
                && text(&finding, "wording") != "safety_signal"
                && source::sound(&source),
            complete: missing(&finding, &source).is_empty(),
            studies: studies.into_iter().collect(),
        });
    }
    Ok(weigh(&under))
}
