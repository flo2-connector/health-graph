//! A finding: proposed by one person, confirmed by another who opened its source, and not changed after.

use graph::{GraphError, Properties, Record, Rule, RunsRules, Scope, Value, Written};

use crate::evidence::{missing, source_of};
use crate::{claim, far_ends, is_day, refuse, text};

/// What a finding says, without who wrote it last.
fn said(record: &Record) -> Properties {
    let mut properties = record.properties.clone();
    properties.remove("by");
    properties.remove("through");
    properties
}

/// The kind of study limits the wording.
fn wording_fits(finding: &Record, source: &Record) -> Result<(), GraphError> {
    let (kind, wording) = (text(source, "kind"), text(finding, "wording"));
    let tried = [
        "systematic_review",
        "randomized_trial",
        "other_trial",
        "animal_study",
        "lab_study",
    ];
    if wording == "changes" && !tried.contains(&kind) {
        return refuse(format!("a {kind} can say `linked_with`, not `changes`"));
    }
    if kind == "case_report" && wording != "safety_signal" {
        return refuse("a case report is kept only as a safety signal");
    }
    Ok(())
}

pub fn register(design: &dyn RunsRules) -> Result<(), GraphError> {
    design.register_rule(Rule::before_record_put("a finding is reviewed", Scope::of("Finding"), |batch, put| {
        let (finding, signed_in) = (put.record, put.facts.writes_for.as_deref().unwrap_or_default());
        let state = text(finding, "state");
        let Some(before) = put.before else {
            if text(finding, "proposed_by") != signed_in {
                return refuse("`proposed_by` is who is signed in");
            }
            return if state == "unreviewed" { Ok(()) } else { refuse("a new finding starts unreviewed") };
        };
        if text(before, "proposed_by") != text(finding, "proposed_by") {
            return refuse("who proposed a finding does not change");
        }
        if state != "accepted" {
            return Ok(());
        }
        if text(before, "state") == "accepted" {
            return if said(before) == said(finding) {
                Ok(())
            } else {
                refuse("an accepted finding is not reworded. Set it back to unreviewed, and it is checked again")
            };
        }
        // T8: the one who confirms is the one signed in, and is not the one who proposed.
        if text(finding, "confirmed_by") != signed_in {
            return refuse("`confirmed_by` is who is signed in");
        }
        if signed_in == text(finding, "proposed_by") {
            return refuse("somebody other than the proposer has to open the source and confirm it");
        }
        if !is_day(text(finding, "confirmed_on")) {
            return refuse("a confirmation has its date");
        }
        let Some(source) = source_of(batch, &finding.id)? else {
            return refuse("a finding with no source cannot be accepted");
        };
        if far_ends(batch, &finding.id, "ABOUT")?.is_empty() || far_ends(batch, &finding.id, "ON")?.is_empty() {
            return refuse("a finding says what acts (ABOUT) and what it acts on (ON) before it is accepted");
        }
        wording_fits(finding, &source)
    }))?;
    for link in ["FROM", "ABOUT", "ON"] {
        design.register_rule(Rule::before_link_put(
            format!("a settled finding keeps its {link}"),
            Scope::of(link),
            move |batch, put| {
                if text(put.from, "state") == "accepted" {
                    return refuse(
                        "an accepted finding is not changed. Set it back to unreviewed first",
                    );
                }
                let others = far_ends(batch, &put.link.from, link)?;
                if link == "FROM" && others.iter().any(|s| *s != put.link.to) {
                    return refuse(
                        "a finding comes from one source. Another source is another finding",
                    );
                }
                Ok(())
            },
        ))?;
    }
    design.register_rule(Rule::after_write(
        "a changed finding",
        Scope::of("Finding"),
        |batch, written, facts| {
            if let Written::RecordPut {
                record,
                before: Some(_),
            } = written
            {
                claim::grade_again_on(
                    batch,
                    &record.id,
                    &format!("finding {} changed", record.id),
                    facts,
                )?;
            }
            Ok(vec![])
        },
    ))?;
    design.register_rule(Rule::when_read(
        "warnings on a finding",
        Scope::of("Finding"),
        |reader, finding| {
            let Some(source) = source_of(reader, &finding.id)? else {
                return Ok(vec![("warning".into(), Value::from("no source"))]);
            };
            let mut fields = vec![(
                "source_standing".into(),
                Value::from(text(&source, "standing")),
            )];
            let missing = missing(finding, &source);
            if !missing.is_empty() {
                fields.push(("incomplete".into(), Value::from(missing.join(", "))));
            }
            Ok(fields)
        },
    ))
}
