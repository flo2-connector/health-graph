//! The paper itself, as the registers give it, and the source and study kept for it: found, or made.

use graph::{Expect, GraphError, Properties, Reader, Record, Value, Writer, WriterFacts, props};
use kinds::credited;
use lookup::{Number, Reading};

use crate::propose_finding::{NotSaved, Proposed};
use crate::standing::{found, standing};
use crate::thing::free_id;

#[derive(Debug)]
pub struct Paper {
    title: String,
    year: i64,
    doi: Option<String>,
    pubmed_id: Option<String>,
}

/// What the caller says of the paper, which no register does.
#[derive(Debug)]
pub struct Told<'a> {
    pub kind: &'a str,
    pub read: &'a str,
    pub funder: Option<&'a str>,
    pub study_name: Option<&'a str>,
    pub registration: Option<&'a str>,
}

/// Title and year come from the registers and from nobody else.
pub fn paper(asked: &Number, reading: &Reading) -> Result<Paper, NotSaved> {
    let papers = || found(reading).map(|(_, paper)| paper);
    let lacks = |what: &str| {
        NotSaved::BadAsk(format!(
            "no register gives the {what} of this paper, so it cannot be saved"
        ))
    };
    let (doi, pubmed_id) = match asked {
        Number::Doi(doi) => (
            Some(doi.clone()),
            papers().find_map(|p| p.pubmed_id.clone()),
        ),
        Number::PubMed(id) => (papers().find_map(|p| p.doi.clone()), Some(id.clone())),
    };
    Ok(Paper {
        title: papers()
            .map(|p| p.title.clone())
            .find(|t| !t.is_empty())
            .ok_or_else(|| lacks("title"))?,
        year: papers().find_map(|p| p.year).ok_or_else(|| lacks("year"))?,
        doi,
        pubmed_id,
    })
}

impl Paper {
    /// Its number, as the ids of its records have it.
    pub fn number(&self) -> String {
        match (&self.doi, &self.pubmed_id) {
            (Some(doi), _) => doi.clone(),
            (None, id) => format!("pmid-{}", id.as_deref().unwrap_or_default()),
        }
    }

    fn numbers(&self) -> Properties {
        let both = [("doi", &self.doi), ("pubmed_id", &self.pubmed_id)];
        both.into_iter()
            .filter_map(|(k, v)| Some((k.to_string(), Value::from(v.clone()?))))
            .collect()
    }

    fn held(&self, reader: &dyn Reader) -> Result<Option<Record>, GraphError> {
        for (property, number) in &self.numbers() {
            if let Some(source) = reader
                .records_by_property("Source", property, number)?
                .next()
            {
                return source.map(Some);
            }
        }
        Ok(None)
    }

    /// The id of its source, which reports its study.
    pub fn keep(
        &self,
        batch: &mut dyn Writer,
        told: &Told,
        reading: &Reading,
        facts: &WriterFacts,
        done: &mut Proposed,
    ) -> Result<String, NotSaved> {
        let standing = standing(reading);
        let Some(held) = self.held(&*batch)? else {
            let mut source = standing.fields();
            source.extend(self.numbers());
            source.extend(props! { "title" => self.title.as_str(), "year" => self.year, "kind" => told.kind, "read" => told.read });
            source.extend(told.funder.map(|f| ("funder".to_string(), f.into())));
            let id = free_id(&*batch, &format!("src:{}", self.number()))?;
            batch.put_record("Source", &id, credited(source, facts), Expect::New)?;
            done.made.push(id.clone());
            self.keep_study(batch, &id, told, facts, done)?;
            return Ok(id);
        };
        let has = |name: &str| {
            held.properties
                .get(name)
                .and_then(Value::as_str)
                .unwrap_or_default()
        };
        if has("kind") != told.kind {
            return Err(NotSaved::BadAsk(format!(
                "{} is held as `{}`, not `{}`. Open the paper and see which it is",
                held.id,
                has("kind"),
                told.kind
            )));
        }
        let (mut set, gone) = standing.moves(&held).unwrap_or_default();
        set.extend(
            self.numbers()
                .into_iter()
                .filter(|(name, _)| has(name).is_empty()),
        );
        set.extend(
            told.funder
                .filter(|_| has("funder").is_empty())
                .map(|f| ("funder".to_string(), f.into())),
        );
        if !set.is_empty() {
            batch.change_record("Source", &held.id, credited(set, facts), &gone)?;
        }
        done.used.push(held.id.clone());
        self.keep_study(batch, &held.id, told, facts, done)?;
        Ok(held.id)
    }

    /// Ten papers on one study are ten sources and one study: the number in a trial registry says which.
    fn keep_study(
        &self,
        batch: &mut dyn Writer,
        source: &str,
        told: &Told,
        facts: &WriterFacts,
        done: &mut Proposed,
    ) -> Result<(), NotSaved> {
        let reported: Vec<String> = batch
            .links_out(source, Some("REPORTS"))?
            .map(|l| l.map(|l| l.to))
            .collect::<Result<_, _>>()?;
        let by_number = match told.registration {
            Some(number) => batch
                .records_by_property("Study", "registration", &number.into())?
                .next()
                .transpose()?,
            None => None,
        };
        if !reported.is_empty() {
            if told.registration.is_some() && !by_number.is_some_and(|s| reported.contains(&s.id)) {
                return Err(NotSaved::BadAsk(format!(
                    "{source} is held as reporting {}, which does not have that `registration`",
                    reported.join(", ")
                )));
            }
            done.used.extend(reported);
            return Ok(());
        }
        let study = match by_number {
            Some(study) => {
                done.used.push(study.id.clone());
                study.id
            }
            None => {
                let number = told
                    .registration
                    .map_or_else(|| self.number(), str::to_lowercase);
                let id = free_id(&*batch, &format!("std:{number}"))?;
                let mut study = props! { "name" => told.study_name.unwrap_or(&self.title) };
                study.extend(
                    told.registration
                        .map(|r| ("registration".to_string(), r.into())),
                );
                batch.put_record("Study", &id, credited(study, facts), Expect::New)?;
                done.made.push(id.clone());
                id
            }
        };
        batch.put_link(
            "REPORTS",
            "Source",
            source,
            "Study",
            &study,
            credited(props! {}, facts),
        )?;
        Ok(())
    }
}
