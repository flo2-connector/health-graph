//! Crossref: a DOI's record, whose `updated-by` lists the notices against it, the publishers' and Retraction Watch's.

use serde_json::Value;

use crate::{Gets, Notice, NoticeKind, Paper, Said, date, in_address, one_line};

pub fn ask(doi: &str, web: &dyn Gets) -> Said {
    let answer = match web.get(&format!(
        "https://api.crossref.org/works/{}",
        in_address(doi)
    )) {
        Ok(answer) => answer,
        Err(why) => return Said::CouldNotAsk(why),
    };
    match answer.status {
        200 => read(doi, &answer.body).map_or_else(Said::CouldNotAsk, Said::Found),
        // Its own words, so that no other server's 404 passes for them.
        404 if answer.body.trim() == "Resource not found." => Said::NotHeld,
        status => Said::CouldNotAsk(format!("it answered with status {status}")),
    }
}

fn read(doi: &str, body: &str) -> Result<Paper, String> {
    let whole: Value = serde_json::from_str(body).map_err(|_| "its answer cannot be read")?;
    let work = &whole["message"];
    let held = work["DOI"]
        .as_str()
        .ok_or("its answer names no DOI")?
        .to_lowercase();
    if held != doi {
        return Err(format!("it answered about {held}"));
    }
    let title = one_line(work["title"][0].as_str().unwrap_or_default());
    let notices = match &work["updated-by"] {
        Value::Null => vec![],
        Value::Array(all) => all.iter().map(notice).collect(),
        _ => return Err("its list of notices cannot be read".into()),
    };
    Ok(Paper {
        title,
        year: work["published"]["date-parts"][0][0].as_i64(),
        doi: Some(held),
        pubmed_id: None,
        kinds: work["type"].as_str().map(Into::into).into_iter().collect(),
        notices,
    })
}

fn notice(update: &Value) -> Notice {
    let said_as = update["type"]
        .as_str()
        .unwrap_or("a notice of no kind")
        .to_string();
    let parts: Vec<i64> = update["updated"]["date-parts"][0]
        .as_array()
        .into_iter()
        .flatten()
        .map_while(Value::as_i64)
        .collect();
    let from = match update["source"].as_str() {
        Some("retraction-watch") => "Retraction Watch",
        Some("publisher") => "the publisher",
        _ => "Crossref",
    };
    Notice {
        kind: kind(&said_as),
        said_as,
        date: date(&parts),
        doi: update["DOI"].as_str().map(str::to_lowercase),
        from: from.into(),
    }
}

/// Publishers write the kind by hand, and not all alike: 34 spellings on 2026-12-31. One not known here is `Other`, and so
/// is never passed over.
fn kind(said_as: &str) -> NoticeKind {
    match said_as.to_lowercase().replace('-', "_").as_str() {
        "retraction" => NoticeKind::Retraction,
        "expression_of_concern" => NoticeKind::Concern,
        "correction" | "erratum" | "corrigendum" => NoticeKind::Correction,
        "withdrawal" | "removal" | "partial_retraction" => NoticeKind::Withdrawal,
        "new_version" | "new_edition" => NoticeKind::NewerVersion,
        _ => NoticeKind::Other,
    }
}
