//! A claim: it rests on accepted findings about the same thing, its grade is earned, and it is graded again when they move.

use graph::{
    GraphError, Reader, RecordPut, Rule, RunsRules, Scope, Value, Writer, WriterFacts, Written,
    props,
};

use crate::evidence::{source_of, weight};
use crate::{credited, far_ends, is_day, near_ends, refuse, text};

pub fn grade_again(
    batch: &mut dyn Writer,
    claim: &str,
    because: &str,
    facts: &WriterFacts,
) -> Result<(), GraphError> {
    let Some(record) = batch.record("Claim", claim)? else {
        return Ok(());
    };
    let Some(grade) = grading::falls_to(text(&record, "grade"), &weight(&*batch, &record)?) else {
        return Ok(());
    };
    let set =
        props! { "grade" => grade, "wording" => "linked_with", "regraded_because" => because };
    batch
        .change_record("Claim", claim, credited(set, facts), &[])
        .map(drop)
}

/// Every claim that rests on this finding.
pub fn grade_again_on(
    batch: &mut dyn Writer,
    finding: &str,
    because: &str,
    facts: &WriterFacts,
) -> Result<(), GraphError> {
    for claim in near_ends(&*batch, finding, "RESTS_ON")? {
        grade_again(batch, &claim, because, facts)?;
    }
    Ok(())
}

/// T8: a claim is proposed by one person, and what it goes on to say is agreed by another, who is signed in.
fn agreed(put: &RecordPut) -> Result<(), GraphError> {
    let (claim, signed_in) = (
        put.record,
        put.facts.writes_for.as_deref().unwrap_or_default(),
    );
    let Some(before) = put.before else {
        if text(claim, "proposed_by") != signed_in {
            return refuse("`proposed_by` is who is signed in");
        }
        let says_little = matches!(text(claim, "grade"), "untested" | "not_checked")
            && text(claim, "agreed_by").is_empty();
        return if says_little {
            Ok(())
        } else {
            refuse("a new claim starts `untested` or `not_checked`")
        };
    };
    let moved = |p: &str| text(before, p) != text(claim, p);
    if moved("proposed_by") {
        return refuse("who proposed a claim does not change");
    }
    let settled = !matches!(text(before, "grade"), "untested" | "not_checked");
    if settled && (moved("statement") || moved("direction")) {
        return refuse("a graded claim is not reworded. Set it back to `untested` first");
    }
    let says_more = grading::needs_agreement(text(before, "grade"), text(claim, "grade"))
        || (moved("wording") && text(claim, "wording") == "causes")
        || (text(claim, "wording") == "causes" && moved("why_causal"));
    if !says_more && !moved("agreed_by") && !moved("agreed_on") {
        return Ok(());
    }
    if text(claim, "agreed_by") != signed_in || signed_in == text(claim, "proposed_by") {
        return refuse(
            "somebody other than the proposer, signed in, has to agree to what a claim says",
        );
    }
    if !is_day(text(claim, "agreed_on")) {
        return refuse("an agreement has its date");
    }
    Ok(())
}

pub fn register(design: &dyn RunsRules) -> Result<(), GraphError> {
    design.register_rule(Rule::before_record_put(
        "a grade is earned",
        Scope::of("Claim"),
        |batch, put| {
            let (claim, grade) = (put.record, text(put.record, "grade"));
            if let Some(why) = grading::refusal(grade, &weight(batch, claim)?) {
                return refuse(why);
            }
            agreed(put)?;
            if text(claim, "wording") == "causes"
                && (grade != "supported" || text(claim, "why_causal").is_empty())
            {
                return refuse(
                    "`causes` needs the grade `supported` and a reason. Until then, `linked_with`",
                );
            }
            Ok(())
        },
    ))?;
    design.register_rule(Rule::before_link_put(
        "a claim rests on what is accepted",
        Scope::of("RESTS_ON"),
        |batch, put| {
            if text(put.to, "state") != "accepted" {
                return refuse("a claim rests only on accepted findings");
            }
            for link in ["ABOUT", "ON"] {
                let (claim, finding) = (
                    far_ends(batch, &put.link.from, link)?,
                    far_ends(batch, &put.link.to, link)?,
                );
                if !claim.iter().any(|end| finding.contains(end)) {
                    return refuse(format!(
                        "the claim and the finding are not about the same thing ({link})"
                    ));
                }
            }
            Ok(())
        },
    ))?;
    for link in ["ABOUT", "ON"] {
        design.register_rule(Rule::before_link_put(format!("a claim with evidence keeps its {link}"), Scope::of(link), |batch, put| {
            if put.from.record_type == "Claim" && !far_ends(batch, &put.link.from, "RESTS_ON")?.is_empty() {
                return refuse("findings were put under this claim for what it is about. Make another claim");
            }
            Ok(())
        }))?;
    }
    // A finding against a claim can lower it on the day it is added.
    design.register_rule(Rule::after_write(
        "new evidence",
        Scope::of("RESTS_ON"),
        |batch, written, facts| {
            if let Written::LinkPut { link, .. } = written {
                grade_again(
                    batch,
                    &link.from,
                    &format!("finding {} was added", link.to),
                    facts,
                )?;
            }
            Ok(vec![])
        },
    ))?;
    design.register_rule(Rule::when_read(
        "warnings on a claim",
        Scope::of("Claim"),
        |reader, claim| {
            let w = weight(reader, claim)?;
            let weighed = format!(
                "{} for, {} against, {} separate complete studies for",
                w.findings_for, w.findings_against, w.studies_for
            );
            let mut fields = vec![
                ("evidence".into(), Value::from(weighed)),
                ("graded_under".into(), Value::from(grading::VERSION)),
            ];
            if w.disputed {
                fields.push(("disputed".into(), Value::Bool(true)));
            }
            let warnings = standings(reader, &claim.id)?;
            if !warnings.is_empty() {
                fields.push(("warning".into(), Value::from(warnings.join("; "))));
            }
            Ok(fields)
        },
    ))
}

/// T4: a source nobody looked up is named as that, and never passes for one that is good.
fn standings(reader: &dyn Reader, claim: &str) -> Result<Vec<String>, GraphError> {
    let mut said = vec![];
    for finding in far_ends(reader, claim, "RESTS_ON")? {
        if let Some(source) = source_of(reader, &finding)? {
            match text(&source, "standing") {
                "good" => {}
                "not_checked" => {
                    said.push(format!("{} was never checked for retraction", source.id))
                }
                other => said.push(format!(
                    "{} is {other}: {}",
                    source.id,
                    text(&source, "standing_reason")
                )),
            }
        }
    }
    Ok(said)
}
