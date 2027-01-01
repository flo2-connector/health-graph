//! PubMed, by NCBI's E-utilities: a search gives the ids that carry a DOI, and a summary gives the paper. The notices
//! against it are among its `references`, by the way they point: `Retraction in` is about this paper, and `Retraction of`
//! says that this paper is the notice for another.

use serde_json::Value;

use crate::{Gets, Notice, NoticeKind, Paper, Said, date, in_address, one_line};

const AT: &str = "https://eutils.ncbi.nlm.nih.gov/entrez/eutils";
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
/// Other papers that speak of this one or print it again. They change nothing about it.
const NO_NOTICE: [&str; 5] = [
    "Comment in",
    "Summary for patients in",
    "Republished in",
    "Original report in",
    "Reprinted in",
];

pub fn ask_by_doi(doi: &str, web: &dyn Gets) -> Said {
    let ids = match search(doi, web) {
        Ok(ids) => ids,
        Err(why) => return Said::CouldNotAsk(why),
    };
    // A search can bring up others. Only the paper that carries this very DOI is the one.
    for id in ids {
        match ask(&id, web) {
            Said::Found(paper) if paper.doi.as_deref() == Some(doi) => return Said::Found(paper),
            Said::CouldNotAsk(why) => return Said::CouldNotAsk(why),
            _ => {}
        }
    }
    Said::NotHeld
}

pub fn ask(id: &str, web: &dyn Gets) -> Said {
    let read = get(
        &format!(
            "{AT}/esummary.fcgi?db=pubmed&retmode=json&id={}",
            in_address(id)
        ),
        web,
    )
    .and_then(|whole| {
        let record = &whole["result"][id];
        if record["error"].as_str() == Some("cannot get document summary") {
            return Ok(Said::NotHeld);
        }
        if record["uid"].as_str() != Some(id) || !record["error"].is_null() {
            return Err("its answer does not hold the paper asked for".into());
        }
        paper(id, record).map(Said::Found)
    });
    read.unwrap_or_else(Said::CouldNotAsk)
}

fn search(doi: &str, web: &dyn Gets) -> Result<Vec<String>, String> {
    let whole = get(
        &format!(
            "{AT}/esearch.fcgi?db=pubmed&retmode=json&term={}%5Bdoi%5D",
            in_address(doi)
        ),
        web,
    )?;
    let result = &whole["esearchresult"];
    // A search that failed on their side comes as a good answer with an ERROR in it.
    let ids = result["idlist"]
        .as_array()
        .filter(|_| result["ERROR"].is_null())
        .ok_or("its search failed")?;
    let good = |id: &str| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit());
    Ok(ids
        .iter()
        .filter_map(Value::as_str)
        .filter(|id| good(id))
        .take(5)
        .map(Into::into)
        .collect())
}

fn get(address: &str, web: &dyn Gets) -> Result<Value, String> {
    let answer = web.get(address)?;
    if answer.status != 200 {
        return Err(format!("it answered with status {}", answer.status));
    }
    serde_json::from_str(&answer.body).map_err(|_| "its answer cannot be read".into())
}

fn paper(id: &str, record: &Value) -> Result<Paper, String> {
    let list = |field: &str| {
        record[field]
            .as_array()
            .ok_or(format!("its answer has no `{field}`"))
    };
    let doi = list("articleids")?
        .iter()
        .find(|a| a["idtype"] == "doi")
        .and_then(|a| a["value"].as_str());
    let kinds: Vec<String> = list("pubtype")?
        .iter()
        .filter_map(Value::as_str)
        .map(Into::into)
        .collect();
    let mut notices: Vec<Notice> = list("references")?.iter().filter_map(notice).collect();
    // The mark on the paper itself holds also when no notice is named.
    if kinds.iter().any(|k| k == "Retracted Publication")
        && !notices.iter().any(|n| n.kind == NoticeKind::Retraction)
    {
        let said_as = "Retracted Publication".into();
        notices.push(Notice {
            kind: NoticeKind::Retraction,
            said_as,
            date: None,
            doi: None,
            from: "PubMed".into(),
        });
    }
    Ok(Paper {
        title: one_line(record["title"].as_str().unwrap_or_default()),
        year: record["pubdate"]
            .as_str()
            .and_then(|d| d.get(..4))
            .and_then(|y| y.parse().ok()),
        doi: doi.map(|d| d.trim().to_lowercase()),
        pubmed_id: Some(id.into()),
        kinds,
        notices,
    })
}

fn notice(reference: &Value) -> Option<Notice> {
    let said_as = reference["reftype"].as_str()?;
    if !said_as.ends_with(" in") || NO_NOTICE.contains(&said_as) {
        return None;
    }
    let kind = match said_as {
        "Retraction in" => NoticeKind::Retraction,
        "Expression of concern in" => NoticeKind::Concern,
        "Erratum in" => NoticeKind::Correction,
        "Partial retraction in" => NoticeKind::Withdrawal,
        "Update in" => NoticeKind::NewerVersion,
        _ => NoticeKind::Other,
    };
    let place = reference["refsource"].as_str().unwrap_or_default();
    let doi = place
        .split_once("doi: ")
        .and_then(|(_, d)| d.split_whitespace().next());
    Some(Notice {
        kind,
        said_as: said_as.into(),
        date: printed(place),
        doi: doi.map(|d| d.trim_end_matches('.').to_lowercase()),
        from: "PubMed".into(),
    })
}

/// The date in `Lancet. 2010 Feb 6;375(9713):445.`: what stands before the first `;`, after the journal's name.
fn printed(place: &str) -> Option<String> {
    let before = place.split(';').next()?;
    let words: Vec<&str> = before.rsplit(". ").next()?.split_whitespace().collect();
    let mut parts = vec![words.first()?.parse().ok()?];
    if let Some(month) = words
        .get(1)
        .and_then(|m| MONTHS.iter().position(|n| n == m))
    {
        parts.push(month as i64 + 1);
        parts.extend(
            words
                .get(2)
                .and_then(|d| d.parse::<i64>().ok())
                .filter(|d| (1..=31).contains(d)),
        );
    }
    date(&parts)
}
