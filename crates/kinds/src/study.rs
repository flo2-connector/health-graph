//! A study: held once, and joined with its double where it was held twice.

use std::collections::BTreeSet;

use graph::{GraphError, Reader, Rule, RunsRules, Scope, Written};

use crate::source::{grade_again_on, held_once};
use crate::{is_day, near_ends, refuse, text};

/// Every record that is confirmed to be this study, itself among them.
pub fn known_as(
    reader: &(impl Reader + ?Sized),
    study: &str,
) -> Result<BTreeSet<String>, GraphError> {
    let mut known = BTreeSet::from([study.to_string()]);
    let mut to_ask = vec![study.to_string()];
    while let Some(id) = to_ask.pop() {
        let mut others = vec![];
        for link in reader
            .links_out(&id, Some("SAME_AS"))?
            .chain(reader.links_in(&id, Some("SAME_AS"))?)
        {
            let link = link?;
            if link
                .properties
                .get("confirmed_by")
                .is_some_and(|v| v.as_str().is_some_and(|v| !v.is_empty()))
            {
                others.push(if link.from == id { link.to } else { link.from });
            }
        }
        to_ask.extend(others.into_iter().filter(|o| known.insert(o.clone())));
    }
    Ok(known)
}

pub fn register(design: &dyn RunsRules) -> Result<(), GraphError> {
    let rule = Rule::before_record_put("a study is held once", Scope::of("Study"), |batch, put| {
        held_once(batch, put.record, &["registration"])
    });
    design.register_rule(rule.on_import_too())?;
    design.register_rule(Rule::before_link_put("what a paper reports is settled", Scope::of("REPORTS"), |batch, put| {
        for finding in near_ends(batch, &put.link.from, "FROM")? {
            if batch.record("Finding", &finding)?.is_some_and(|f| text(&f, "state") == "accepted") {
                return refuse("a finding from this source is accepted, so which studies it reports does not change");
            }
        }
        Ok(())
    }))?;
    design.register_rule(Rule::before_link_put("one study under two records", Scope::of("SAME_AS"), |batch, put| {
        let given = |p: &str| put.link.properties.get(p).and_then(|v| v.as_str()).unwrap_or_default();
        let signed_in = put.facts.writes_for.as_deref().unwrap_or_default();
        let Some(before) = batch.link("SAME_AS", &put.link.from, &put.link.to)? else {
            if given("proposed_by") != signed_in || !given("confirmed_by").is_empty() {
                return refuse("a join is proposed by who is signed in, and confirmed by somebody else after");
            }
            return Ok(());
        };
        let same = |p: &str| before.properties.get(p) == put.link.properties.get(p);
        if !same("proposed_by") || !same("why") {
            return refuse("who proposed a join, and why, does not change");
        }
        if given("confirmed_by") != signed_in || signed_in == given("proposed_by") || !is_day(given("confirmed_on")) {
            return refuse("somebody other than the proposer, signed in, confirms a join, with the date");
        }
        Ok(())
    }))?;
    design.register_rule(Rule::after_write(
        "studies joined",
        Scope::of("SAME_AS"),
        |batch, written, facts| {
            if let Written::LinkPut { link, .. } = written {
                let because = format!("{} and {} are one study", link.from, link.to);
                for study in known_as(&*batch, &link.from)? {
                    for source in near_ends(&*batch, &study, "REPORTS")? {
                        grade_again_on(batch, &source, &because, facts)?;
                    }
                }
            }
            Ok(vec![])
        },
    ))
}
