//! What a finding is about, or acts on: a record already held, or one to make. A name that is held is offered and never
//! made again by itself, and a name alone never joins two records.

use graph::{ById, Properties, Reader, Value};

use crate::propose_finding::NotSaved;

/// Each kind of thing, and how its ids start.
const KINDS: [(&str, &str); 4] = [
    ("Substance", "sub"),
    ("Factor", "fac"),
    ("BodyPart", "bod"),
    ("Outcome", "out"),
];

/// Under an outcome: the part of the body it is a measure of.
const MEASURES: &str = "on.measures";

/// The kinds a field takes. An outcome is acted on and does not act, and what an outcome measures is a part of the body.
fn kinds_of(field: &str) -> &'static [(&'static str, &'static str)] {
    match field {
        "on" => &KINDS,
        MEASURES => &KINDS[2..3],
        _ => &KINDS[..3],
    }
}

#[derive(Debug)]
pub struct Thing {
    pub kind: &'static str,
    pub id: String,
    /// What to make it with, when it is not held.
    pub make: Option<Properties>,
    /// For an outcome that is made: the part of the body it measures.
    pub measures: Option<Box<Thing>>,
}

pub(crate) fn same_name(text: &str) -> String {
    text.to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The first of `id`, `id-2`, `id-3` and so on that nothing has.
pub fn free_id(reader: &dyn Reader, id: &str) -> Result<String, NotSaved> {
    let mut n = 1;
    loop {
        let id = if n == 1 {
            id.to_string()
        } else {
            format!("{id}-{n}")
        };
        if reader.record_by_id(&id)? == ById::Absent {
            return Ok(id);
        }
        n += 1;
    }
}

/// `field` is `about`, `on` or `on.measures`: what the caller gave there, and what the refusal calls it.
pub fn thing(reader: &dyn Reader, field: &str, given: &Value) -> Result<Thing, NotSaved> {
    let bad = |why: String| NotSaved::BadAsk(format!("`{field}` {why}"));
    let Value::Map(given) = given else {
        return Err(bad(
            "is an `id`, or a `type` and a `name` with what is known of it".into(),
        ));
    };
    let text = |name: &str| {
        given
            .get(name)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|t| !t.is_empty())
    };
    let allowed = |kind: &str| {
        let kinds = kinds_of(field);
        kinds
            .iter()
            .find(|(k, _)| *k == kind)
            .copied()
            .ok_or_else(|| {
                let names: Vec<&str> = kinds.iter().map(|(k, _)| *k).collect();
                bad(format!("is a {}", names.join(", ")))
            })
    };
    if given.contains_key("id") {
        let id = text("id")
            .filter(|_| given.len() == 1)
            .ok_or_else(|| bad("with an `id` has nothing else".into()))?;
        let held = reader
            .record_by_id(id)?
            .one()
            .ok_or_else(|| bad(format!("names {id}, and nothing has that id")))?;
        return Ok(Thing {
            kind: allowed(&held.record_type)?.0,
            id: held.id,
            make: None,
            measures: None,
        });
    }
    let (kind, prefix) = allowed(text("type").unwrap_or_default())?;
    let name = text("name").ok_or_else(|| bad("needs a `name`".into()))?;
    let other: Vec<&str> = match given.get("different_from") {
        None => vec![],
        Some(Value::List(ids)) => ids.iter().filter_map(Value::as_str).collect(),
        Some(_) => return Err(bad("has a list of ids under `different_from`".into())),
    };
    let mut held = vec![];
    for record in reader.records_of_type(kind)? {
        let record = record?;
        let its = record
            .properties
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if same_name(its) == same_name(name) && !other.contains(&record.id.as_str()) {
            held.push(record.id);
        }
    }
    if !held.is_empty() {
        return Err(NotSaved::NameHeld {
            field: field.into(),
            name: name.into(),
            ids: held,
        });
    }
    let slug: String = same_name(name)
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();
    let slug = slug
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if slug.is_empty() {
        return Err(bad("needs a `name` with letters in it".into()));
    }
    let mut make: Properties = given.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    make.remove("type");
    make.remove("different_from");
    let measures = match make.remove("measures") {
        None => None,
        Some(_) if kind != "Outcome" => {
            return Err(bad("has `measures`, which is said of an Outcome".into()));
        }
        Some(_) if make.get("no_single_part").and_then(Value::as_bool) == Some(true) => {
            return Err(bad(
                "names a part under `measures` and says `no_single_part`. It is one or the other"
                    .into(),
            ));
        }
        Some(part) => Some(Box::new(thing(reader, MEASURES, &part)?)),
    };
    make.insert("name".into(), name.into());
    if let Some(who) = ["by", "through"]
        .into_iter()
        .find(|w| make.contains_key(*w))
    {
        return Err(bad(format!("has `{who}`, which comes from the sign-in")));
    }
    Ok(Thing {
        kind,
        id: free_id(reader, &format!("{prefix}:{slug}"))?,
        make: Some(make),
        measures,
    })
}
