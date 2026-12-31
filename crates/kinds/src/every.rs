//! What holds for a record or a link of any kind.

use graph::{Established, GraphError, Properties, Rule, RunsRules, Scope, WriterFacts};

use crate::refuse;

/// T2: every write names a person and the agent it came through, and what is kept is what the sign-in said.
fn credit(properties: &Properties, facts: &WriterFacts) -> Result<(), GraphError> {
    if matches!(
        facts.established,
        Established::Nobody(_) | Established::NotEstablished(_)
    ) {
        return refuse("nobody is signed in, so nothing is saved");
    }
    let Some(person) = facts.writes_for.as_deref().filter(|p| words::neutral_id(p)) else {
        return refuse(
            "a write names who it is for, by a neutral id such as c-0001 and never by a name",
        );
    };
    let Some(agent) = facts
        .acting_agent
        .as_deref()
        .filter(|a| !a.trim().is_empty())
    else {
        return refuse(
            "a write names the agent it came through: `none` for a person's own hand, `unknown` if not known",
        );
    };
    let kept = |name: &str| properties.get(name).and_then(|v| v.as_str());
    if kept("by") != Some(person) || kept("through") != Some(agent) {
        return refuse(
            "`by` and `through` are who is signed in and the agent acting, and nobody else",
        );
    }
    Ok(())
}

pub fn register(design: &dyn RunsRules) -> Result<(), GraphError> {
    design.register_rule(Rule::before_record_put(
        "who wrote it",
        Scope::EveryType,
        |_, put| credit(&put.record.properties, put.facts),
    ))?;
    design.register_rule(Rule::before_link_put(
        "who linked it",
        Scope::EveryType,
        |_, put| credit(&put.link.properties, put.facts),
    ))?;

    // `schema` keeps a field that is not declared. Here it would be a way in for anything.
    let named = Rule::before_record_put("only named fields", Scope::EveryType, |batch, put| {
        let known = batch.schema().record_type(&put.record.record_type);
        let odd = put
            .record
            .properties
            .keys()
            .find(|p| known.is_none_or(|k| !k.properties.contains_key(*p)));
        odd.map_or(Ok(()), |p| refuse(format!("there is no field `{p}` here")))
    });
    design.register_rule(named.on_import_too())?;
    let named = Rule::before_link_put(
        "only named fields on a link",
        Scope::EveryType,
        |batch, put| {
            let known = batch.schema().link_type(&put.link.link_type);
            let odd = put
                .link
                .properties
                .keys()
                .find(|p| known.is_none_or(|k| !k.properties.contains_key(*p)));
            odd.map_or(Ok(()), |p| {
                refuse(format!("there is no field `{p}` on this link"))
            })
        },
    );
    design.register_rule(named.on_import_too())?;

    let personal = Rule::before_record_put("nothing personal", Scope::EveryType, |_, put| {
        for (field, value) in &put.record.properties {
            if let Some(why) = value.as_str().and_then(words::personal) {
                return refuse(format!("`{field}` {why}. Keep the general finding only"));
            }
        }
        Ok(())
    });
    design.register_rule(personal.on_import_too())?;

    // T5: what something rests on is not deleted from under it.
    design.register_rule(Rule::before_record_delete(
        "nothing rests on it",
        Scope::EveryType,
        |batch, record| match batch.links_in(&record.id, None)?.next() {
            Some(link) => {
                let link = link?;
                refuse(format!("{} rests on it, by {}", link.from, link.link_type))
            }
            None => Ok(()),
        },
    ))?;
    for link in ["FROM", "REPORTS", "RESTS_ON", "ABOUT", "ON"] {
        design.register_rule(Rule::before_link_delete(format!("evidence is kept: {link}"), Scope::of(link), |_, _, _| {
            refuse("a link of evidence is kept. Reject the finding or change the source's standing instead")
        }))?;
    }
    Ok(())
}
