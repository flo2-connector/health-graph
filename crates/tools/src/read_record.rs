//! `read_record`: one record as it is held, with what its rules say beside it and what it is linked to. Nothing is
//! written.
//!
//! What is told beside a record is worked out by the rules of its kind when it is read, and by nothing here: how the
//! source of a finding stands, and what the finding does not say, are read as anybody reads them.

use graph::{CommitNumber, Link, Properties, Reader, Stream, Value};

use crate::weighed::{NotAnswered, bad, name, only};

/// Changes when what is read with a record changes.
pub const READ: &str = "read-1";
/// How many links are shown on a side at most.
const MOST_LINKS: usize = 100;

/// One link of the record, from its side.
#[derive(Debug, Clone, PartialEq)]
pub struct Tie {
    pub link: String,
    /// The record at the other end, and its name where it has one.
    pub other: String,
    pub name: String,
    pub properties: Properties,
}

/// The record, as held.
#[derive(Debug, Clone, PartialEq)]
pub struct Held {
    pub id: String,
    pub kind: String,
    pub rules: String,
    /// The number of the last write it read.
    pub read_at: CommitNumber,
    pub properties: Properties,
    /// What the rules of its kind say of it, in their order.
    pub beside: Vec<(String, Value)>,
    /// The rules that could not say their part.
    pub failed: Vec<String>,
    /// The links that leave it, and the ones that come to it.
    pub out: Vec<Tie>,
    pub into: Vec<Tie>,
    /// More links were held on a side than are shown.
    pub cut_short: bool,
    /// What has to be said with any answer made from this.
    pub told: Vec<String>,
}

/// Up to the most of a side's links, and whether there were more.
fn ties(
    reader: &dyn Reader,
    links: Stream<'_, Link>,
    far: fn(Link) -> (String, String, Properties),
) -> Result<(Vec<Tie>, bool), NotAnswered> {
    let mut ties = vec![];
    for link in links {
        if ties.len() == MOST_LINKS {
            return Ok((ties, true));
        }
        let (link, other, properties) = far(link?);
        ties.push(Tie {
            name: name(reader, &other)?,
            link,
            other,
            properties,
        });
    }
    Ok((ties, false))
}

/// `asked` holds `id`, the id of any record. Nothing is written.
pub fn read_record(asked: &Properties, reader: &dyn Reader) -> Result<Held, NotAnswered> {
    only(asked, &["id"])?;
    let Some(id) = asked.get("id").and_then(Value::as_str) else {
        return bad("The call needs `id`: the id of the record to read");
    };
    let Some(record) = reader.record_by_id(id)?.one() else {
        return bad(format!("`id` names {id}, and nothing has that id"));
    };
    let reading = reader.reading(&record.record_type, &record.id)?;
    let (beside, failed) = reading
        .map(|r| (r.fields, r.failed_rules))
        .unwrap_or_default();
    let (out, more_out) = ties(reader, reader.links_out(id, None)?, |l| {
        (l.link_type, l.to, l.properties)
    })?;
    let (into, more_in) = ties(reader, reader.links_in(id, None)?, |l| {
        (l.link_type, l.from, l.properties)
    })?;
    let read_at = reader.commit_number();
    let mut told = vec![format!(
        "This is {id} as held at write {read_at}, with what the rules of a {} say beside it.",
        record.record_type
    )];
    if !failed.is_empty() {
        told.push(format!(
            "Not all of what is told beside it could be worked out. These rules did not answer: {}.",
            failed.join(", ")
        ));
    }
    if more_out || more_in {
        told.push(format!(
            "It has more links than are shown: at most {MOST_LINKS} that leave it and {MOST_LINKS} that come to it."
        ));
    }
    Ok(Held {
        id: record.id,
        kind: record.record_type,
        rules: READ.into(),
        read_at,
        properties: record.properties,
        beside,
        failed,
        out,
        into,
        cut_short: more_out || more_in,
        told,
    })
}
