//! Says what the public registers hold of one paper: Crossref, which carries Retraction Watch's list, and PubMed.
//!
//! It is handed what gets a web address, so it opens no connection itself, and what day it is. It has three answers for
//! each register and never mixes them: found, not held, could not ask. It says what a register says and knows nothing of
//! our records: what a notice does to a source is not decided here.

use std::fmt;

mod crossref;
mod pubmed;

/// What came back from a web address.
#[derive(Debug, Clone)]
pub struct Answer {
    pub status: u16,
    pub body: String,
}

/// Gets a web address. The error says why nothing came back. Whoever answers this may add the service's own contact
/// address and key; what is asked here holds a paper's number and nothing else.
pub trait Gets {
    fn get(&self, address: &str) -> Result<Answer, String>;
}

/// The published number of a paper, as registers write it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Number {
    Doi(String),
    PubMed(String),
}

impl Number {
    /// A DOI, with or without `https://doi.org/` or `doi:` before it, in small letters or not.
    pub fn doi(text: &str) -> Result<Number, String> {
        let lower = text.trim().to_lowercase();
        let before = [
            "https://doi.org/",
            "http://doi.org/",
            "https://dx.doi.org/",
            "http://dx.doi.org/",
            "doi:",
        ];
        let doi = before
            .iter()
            .find_map(|b| lower.strip_prefix(b))
            .unwrap_or(&lower)
            .trim();
        let parts = doi.strip_prefix("10.").and_then(|d| d.split_once('/'));
        let good = parts.is_some_and(|(who, what)| {
            !who.is_empty()
                && who.chars().all(|c| c.is_ascii_digit() || c == '.')
                && !what.is_empty()
        });
        if !good || doi.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(format!(
                "`{text}` is not a DOI. One looks like 10.1001/jama.2012.8265"
            ));
        }
        Ok(Number::Doi(doi.into()))
    }
    pub fn pubmed(text: &str) -> Result<Number, String> {
        let id = text.trim();
        if id.is_empty()
            || id.len() > 9
            || id.starts_with('0')
            || !id.chars().all(|c| c.is_ascii_digit())
        {
            return Err(format!(
                "`{text}` is not a PubMed id. One is a number, such as 22797645"
            ));
        }
        Ok(Number::PubMed(id.into()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Register {
    Crossref,
    PubMed,
}

impl fmt::Display for Register {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Register::Crossref => "Crossref with Retraction Watch",
            Register::PubMed => "PubMed",
        })
    }
}

/// What the registers said, and the day they were asked.
#[derive(Debug, Clone)]
pub struct Reading {
    pub day: String,
    /// One for each register that was asked. Crossref goes by DOI only, so it is not asked of a paper with none.
    pub registers: Vec<(Register, Said)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    Found(Paper),
    /// It answered, and does not hold this number. The number may still be good: a register holds its own only.
    NotHeld,
    /// It did not answer, or not in a way that can be read. This says nothing about the paper.
    CouldNotAsk(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paper {
    pub title: String,
    pub year: Option<i64>,
    pub doi: Option<String>,
    pub pubmed_id: Option<String>,
    /// What kinds of publication it is, in the register's words.
    pub kinds: Vec<String>,
    /// What was published against it or in its place, in the register's order.
    pub notices: Vec<Notice>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub kind: NoticeKind,
    /// The kind in the register's own words.
    pub said_as: String,
    /// As far as it is known: 2010-02-06, 2011-11 or 2018.
    pub date: Option<String>,
    /// The notice's own DOI.
    pub doi: Option<String>,
    /// Who says so.
    pub from: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Retraction,
    Concern,
    Correction,
    /// Taken back, whole or in part, by another name than a retraction: a withdrawal, a removal, a partial retraction.
    Withdrawal,
    /// It was brought up to date by a newer one. This says nothing against it.
    NewerVersion,
    /// Anything else. `said_as` says what.
    Other,
}

/// Ask every register that goes by this number. `day` is today, as 2026-12-31.
pub fn look_up(number: &Number, day: &str, web: &dyn Gets) -> Reading {
    let registers = match number {
        Number::Doi(doi) => {
            vec![
                (Register::Crossref, crossref::ask(doi, web)),
                (Register::PubMed, pubmed::ask_by_doi(doi, web)),
            ]
        }
        Number::PubMed(id) => {
            let said = pubmed::ask(id, web);
            let doi = if let Said::Found(paper) = &said {
                paper.doi.clone()
            } else {
                None
            };
            let mut registers = vec![(Register::PubMed, said)];
            registers.extend(doi.map(|d| (Register::Crossref, crossref::ask(&d, web))));
            registers
        }
    };
    Reading {
        day: day.into(),
        registers,
    }
}

/// Text as part of a web address. Everything but letters, digits and `-._~` is written as its bytes, so a number cannot
/// lead anywhere else.
fn in_address(text: &str) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-._~".contains(&b);
    text.bytes()
        .map(|b| {
            if plain(b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// A year, a month and a day, as many as there are.
fn date(parts: &[i64]) -> Option<String> {
    let (year, rest) = parts
        .split_first()
        .filter(|(y, _)| (1000..=9999).contains(*y))?;
    Some(
        rest.iter()
            .take(2)
            .fold(year.to_string(), |d, p| format!("{d}-{p:02}")),
    )
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
