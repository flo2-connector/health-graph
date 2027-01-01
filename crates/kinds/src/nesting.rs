//! What a thing is made of: what a substance contains, what a part of the body is part of, and which part an outcome
//! measures. The first two are each shown by a finding, and so have a source as everything else has.

use graph::{GraphError, Rule, RunsRules, Scope};

use crate::evidence::source_of;
use crate::{far_ends, refuse, text};

/// The links that say what a thing is made of, each with the direction of the finding that shows it.
pub const MADE_OF: [(&str, &str); 2] = [("CONTAINS", "contains"), ("PART_OF", "part_of")];

pub fn register(design: &dyn RunsRules) -> Result<(), GraphError> {
    for (link, way) in MADE_OF {
        design.register_rule(Rule::before_link_put(
            format!("{link} is shown by a finding"),
            Scope::of(link),
            move |batch, put| {
                let shown = put.link.properties.get("shown_by").and_then(|v| v.as_str());
                let finding = match shown {
                    Some(id) => batch.record("Finding", id)?,
                    None => None,
                };
                let Some(finding) = finding else {
                    return refuse(format!(
                        "`shown_by` names the finding that shows it. Nothing is {way} another on nobody's word"
                    ));
                };
                if text(&finding, "direction") != way {
                    return refuse(format!("{} does not say `{way}`", finding.id));
                }
                let ends = |link: &str| far_ends(batch, &finding.id, link);
                if ends("ABOUT")? != [put.link.from.as_str()] || ends("ON")? != [put.link.to.as_str()] {
                    return refuse(format!(
                        "{} is about another pair of things than this link joins",
                        finding.id
                    ));
                }
                if source_of(batch, &finding.id)?.is_none() {
                    return refuse(format!("{} has no source", finding.id));
                }
                Ok(())
            },
        ))?;
    }
    design.register_rule(Rule::before_link_put(
        "nothing is part of itself",
        Scope::of("PART_OF"),
        |batch, put| {
            let (mut wholes, mut seen) = (vec![put.link.to.clone()], vec![]);
            while let Some(whole) = wholes.pop() {
                if whole == put.link.from {
                    return refuse(format!(
                        "{} holds {} already, so it cannot be part of it",
                        put.link.from, put.link.to
                    ));
                }
                if !seen.contains(&whole) {
                    wholes.extend(far_ends(batch, &whole, "PART_OF")?);
                    seen.push(whole);
                }
            }
            Ok(())
        },
    ))?;
    // A finding that shows such a link stays as long as the link does.
    design.register_rule(Rule::before_record_delete(
        "it shows what a thing is made of",
        Scope::of("Finding"),
        |batch, finding| {
            for (link, _) in MADE_OF {
                for about in far_ends(batch, &finding.id, "ABOUT")? {
                    for made in batch.links_out(&about, Some(link))? {
                        let made = made?;
                        let shown = made.properties.get("shown_by").and_then(|v| v.as_str());
                        if shown == Some(finding.id.as_str()) {
                            return refuse(format!(
                                "{} {link} {} is shown by it",
                                made.from, made.to
                            ));
                        }
                    }
                }
            }
            Ok(())
        },
    ))?;

    let none = "it is said to measure no single part of the body";
    design.register_rule(Rule::before_link_put(
        "an outcome of no single part measures none",
        Scope::of("MEASURES"),
        move |_, put| match put
            .from
            .properties
            .get("no_single_part")
            .and_then(|v| v.as_bool())
        {
            Some(true) => refuse(format!("{}: {none}", put.from.id)),
            _ => Ok(()),
        },
    ))?;
    design.register_rule(Rule::before_record_put(
        "an outcome that measures a part does not say it measures none",
        Scope::of("Outcome"),
        move |batch, put| {
            let says = put
                .record
                .properties
                .get("no_single_part")
                .and_then(|v| v.as_bool());
            if says == Some(true) && !far_ends(batch, &put.record.id, "MEASURES")?.is_empty() {
                return refuse(format!(
                    "{} measures a part, so it cannot be that {none}",
                    put.record.id
                ));
            }
            Ok(())
        },
    ))?;
    Ok(())
}
