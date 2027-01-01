//! The record types of the health graph, and the rules of each kind of record. A rule lives with its kind.
//!
//! It is handed whatever registers rules (`graph::RunsRules`), so its tests run on `graph`'s stand-in design.

use std::sync::LazyLock;

use graph::{GraphError, Properties, Reader, Record, RunsRules, Schema, WriterFacts};

mod claim;
mod every;
mod evidence;
mod finding;
mod footing;
mod group;
mod nesting;
mod source;
mod study;

pub use footing::{FOOTING, Footing};
pub use group::{Studied, studied};
pub use nesting::MADE_OF;

pub static HEALTH: LazyLock<Schema> = LazyLock::new(|| {
    let file = ("health.yaml", include_str!("../health.yaml"));
    Schema::read(&[file], &schema::Settings::default()).expect("the schema reads")
});

/// Register every rule. The program seals the set after.
pub fn register(design: &dyn RunsRules) -> Result<(), GraphError> {
    every::register(design)?;
    study::register(design)?;
    source::register(design)?;
    finding::register(design)?;
    nesting::register(design)?;
    claim::register(design)
}

/// These properties with who the write is for and the agent it came through, as every record and link needs them.
/// The rules hold them to the writer's facts, so filling them in by hand cannot name somebody else.
pub fn credited(mut properties: Properties, facts: &WriterFacts) -> Properties {
    for (name, value) in [("by", &facts.writes_for), ("through", &facts.acting_agent)] {
        if let Some(value) = value {
            properties.insert(name.into(), value.as_str().into());
        }
    }
    properties
}

fn refuse(why: impl Into<String>) -> Result<(), GraphError> {
    Err(GraphError::refused(why))
}

fn text<'r>(record: &'r Record, property: &str) -> &'r str {
    record
        .properties
        .get(property)
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim()
}

/// A day, as 2026-12-31.
fn is_day(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let number = |i: usize| parts[i].parse::<u32>().unwrap_or(0);
    parts.len() == 3
        && [4, 2, 2] == [parts[0].len(), parts[1].len(), parts[2].len()]
        && number(0) >= 1800
        && (1..=12).contains(&number(1))
        && (1..=31).contains(&number(2))
}

fn far_ends(
    reader: &(impl Reader + ?Sized),
    id: &str,
    link: &str,
) -> Result<Vec<String>, GraphError> {
    reader
        .links_out(id, Some(link))?
        .map(|l| l.map(|l| l.to))
        .collect()
}

fn near_ends(
    reader: &(impl Reader + ?Sized),
    id: &str,
    link: &str,
) -> Result<Vec<String>, GraphError> {
    reader
        .links_in(id, Some(link))?
        .map(|l| l.map(|l| l.from))
        .collect()
}
