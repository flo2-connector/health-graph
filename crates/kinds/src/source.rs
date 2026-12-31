//! A source: it can be looked up, it is held once, and its standing says what it is known by.

use graph::{GraphError, Record, Rule, RunsRules, Scope, Writer, WriterFacts, Written};

use crate::{claim, is_day, near_ends, refuse, text};

/// A source counts toward a grade once somebody has looked whether it still stands.
pub fn sound(source: &Record) -> bool {
    matches!(
        text(source, "standing"),
        "good" | "corrected" | "reinstated"
    )
}

fn can_be_looked_up(source: &Record) -> Result<(), GraphError> {
    let (doi, pubmed) = (text(source, "doi"), text(source, "pubmed_id"));
    if !doi.is_empty()
        && !(doi.starts_with("10.") && doi.contains('/') && doi == doi.to_lowercase())
    {
        return refuse(
            "a DOI is written in small letters from its `10.`, with no web address before it",
        );
    }
    if !pubmed.is_empty() && !pubmed.chars().all(|c| c.is_ascii_digit()) {
        return refuse("a PubMed id is a number");
    }
    let official = text(source, "kind") == "official_guidance"
        && text(source, "official_url").starts_with("https://");
    if doi.is_empty() && pubmed.is_empty() && !official {
        return refuse(
            "a source needs a DOI or a PubMed id. A story or an anecdote is not a source",
        );
    }
    Ok(())
}

fn standing_is_known(source: &Record) -> Result<(), GraphError> {
    let given = |p: &str| !text(source, p).is_empty();
    match text(source, "standing") {
        "not_checked" => Ok(()),
        "good" if is_day(text(source, "checked_on")) && given("checked_against") => Ok(()),
        "good" => refuse(
            "`good` says when it was looked for and in which list. Until then it is `not_checked`",
        ),
        _ if !given("standing_reason") || !is_day(text(source, "standing_date")) => {
            refuse("a changed standing needs its reason and its date")
        }
        "questioned" => Ok(()),
        _ if given("standing_notice") => Ok(()),
        other => refuse(format!(
            "`{other}` needs the published notice. Without one, use `questioned`"
        )),
    }
}

/// T6: refuse a second record that holds the same published number.
pub fn held_once(
    batch: &dyn Writer,
    record: &Record,
    properties: &[&str],
) -> Result<(), GraphError> {
    for property in properties {
        let Some(value) = record
            .properties
            .get(*property)
            .filter(|_| !text(record, property).is_empty())
        else {
            continue;
        };
        for other in batch.records_by_property(&record.record_type, property, value)? {
            let other = other?.id;
            if other != record.id {
                return refuse(format!(
                    "{other} already holds this `{property}`. Use it, or it would count twice"
                ));
            }
        }
    }
    Ok(())
}

/// Every claim that rests on a finding from this source.
pub fn grade_again_on(
    batch: &mut dyn Writer,
    source: &str,
    because: &str,
    facts: &WriterFacts,
) -> Result<(), GraphError> {
    for finding in near_ends(&*batch, source, "FROM")? {
        claim::grade_again_on(batch, &finding, because, facts)?;
    }
    Ok(())
}

pub fn register(design: &dyn RunsRules) -> Result<(), GraphError> {
    let rule = Rule::before_record_put(
        "a source can be checked",
        Scope::of("Source"),
        |batch, put| {
            can_be_looked_up(put.record)?;
            standing_is_known(put.record)?;
            held_once(batch, put.record, &["doi", "pubmed_id"])?;
            let another_kind = put
                .before
                .is_some_and(|b| text(b, "kind") != text(put.record, "kind"));
            if another_kind && !near_ends(batch, &put.record.id, "FROM")?.is_empty() {
                return refuse(
                    "findings were accepted by what kind of study this is, so it does not change",
                );
            }
            Ok(())
        },
    );
    design.register_rule(rule.on_import_too())?;
    design.register_rule(Rule::before_record_delete(
        "a source is kept",
        Scope::of("Source"),
        |_, _| refuse("a source is labelled, not deleted, so that nobody adds it again as new"),
    ))?;
    design.register_rule(Rule::after_write(
        "a fallen source",
        Scope::of("Source"),
        |batch, written, facts| {
            if let Written::RecordPut {
                record,
                before: Some(_),
            } = written
            {
                let because = format!("source {} is now {}", record.id, text(record, "standing"));
                grade_again_on(batch, &record.id, &because, facts)?;
            }
            Ok(vec![])
        },
    ))
}
