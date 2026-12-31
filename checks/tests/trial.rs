//! A trial: what the graph holds about eating Psilocybe cubensis, and which of it was studied in men of about 45.
//! It asks about a group in the research and never about a person. Every paper is a real one, read by its abstract
//! only, and the registers' answers are the ones `lookup` keeps: nothing is asked over the web.
//!
//! It shows that the records hold it: the mushroom and what it contains as two things, each finding with its source,
//! the parts of the body nested, and who was studied. And that `follow` shows what follows from eating it, step by
//! step, and says which findings studied the group. And that `cautions` sets a second thing beside it: one that
//! findings say pushes the same thing the same way, and one that findings say slows what breaks psilocin down.

use std::sync::Arc;
use std::time::Duration;

use graph::{
    Design, Established, GraphError, Identity, OpenMode, Place, Properties, Reader, Settings,
    Value, Writer, WriterFacts, props,
};
use kinds::{Studied, studied};
use lookup::{Answer, Gets};
use tools::{How, Keeps, Kind, NotSaved, Proposed, Strength, cautions, follow, propose_finding};

struct Real(Design);

impl Keeps for Real {
    fn view(&self) -> Arc<dyn Reader> {
        Arc::new(self.0.view())
    }
    fn write(
        &self,
        facts: &WriterFacts,
        write: &mut dyn FnMut(&mut dyn Writer) -> bool,
    ) -> Result<(), GraphError> {
        let mut batch = self.0.batch(Duration::from_secs(5), facts.clone())?;
        if write(&mut batch) {
            batch.commit().map(drop)
        } else {
            Ok(())
        }
    }
}

macro_rules! kept {
    ($name:literal) => {
        include_str!(concat!("../../crates/lookup/answers/", $name))
    };
}
macro_rules! paper {
    ($doi:literal, $pubmed:literal, $name:literal) => {
        (
            $doi,
            $pubmed,
            [
                include_str!(concat!(
                    "../../crates/lookup/answers/crossref-trial-",
                    $name,
                    ".json"
                )),
                include_str!(concat!(
                    "../../crates/lookup/answers/pubmed-search-trial-",
                    $name,
                    ".json"
                )),
                include_str!(concat!(
                    "../../crates/lookup/answers/pubmed-trial-",
                    $name,
                    ".json"
                )),
            ],
        )
    };
}

const CONTAINS: &str = "10.1002/dta.2950";
const ENZYMES: &str = "10.1124/dmd.109.031138";
const KINETICS: &str = "10.1007/s40262-017-0540-6";
const RECEPTOR: &str = "10.1038/s41386-019-0324-9";
const DOSE: &str = "10.1007/s00213-003-1640-6";
const DEPRESSION: &str = "10.1001/jama.2023.14530";
const CAFFEINE: &str = "10.1042/cs0890475";
const SILYBIN: &str = "10.1124/dmd.32.6.587";
/// A number recalled wrongly: no register holds it.
const WRONG: &str = "10.1124/dmd.109.029736";

/// Each paper's DOI and PubMed id, and what Crossref, PubMed's search and PubMed said of it.
const PAPERS: [(&str, &str, [&str; 3]); 8] = [
    paper!("10.1002/dta.2950", "33119971", "contains"),
    paper!("10.1124/dmd.109.031138", "20007669", "enzymes"),
    paper!("10.1007/s40262-017-0540-6", "28353056", "kinetics"),
    paper!("10.1038/s41386-019-0324-9", "30685771", "receptor"),
    paper!("10.1007/s00213-003-1640-6", "14615876", "dose"),
    paper!("10.1001/jama.2023.14530", "37651119", "depression"),
    paper!("10.1042/cs0890475", "8549061", "caffeine"),
    paper!("10.1124/dmd.32.6.587", "15155549", "silybin"),
];

/// The registers, answering from what is kept.
struct Registers;
impl Gets for Registers {
    fn get(&self, address: &str) -> Result<Answer, String> {
        let crossref = address.starts_with("https://api.crossref.org/works/");
        let search = address.contains("/esearch.fcgi");
        for (doi, pubmed, [work, found, summary]) in PAPERS {
            // The last part of a DOI is written into an address as it is.
            let doi = doi.split_once('/').map_or(doi, |(_, rest)| rest);
            let body = match (crossref, search) {
                (true, _) if address.ends_with(doi) => work,
                (false, true) if address.contains(&format!("{doi}%5Bdoi%5D")) => found,
                (false, false) if address.ends_with(&format!("id={pubmed}")) => summary,
                _ => continue,
            };
            return Ok(Answer {
                status: 200,
                body: body.into(),
            });
        }
        let (status, body) = match crossref {
            true => (404, kept!("crossref-none.txt")),
            false => (200, kept!("pubmed-search-none.json")),
        };
        Ok(Answer {
            status,
            body: body.into(),
        })
    }
}

fn map(p: Properties) -> Value {
    Value::Map(p.into())
}
fn held(id: &str) -> Value {
    map(props! { "id" => id })
}
fn part(name: &str, size: &str) -> Value {
    map(props! { "type" => "BodyPart", "name" => name, "size" => size })
}

const MUSHROOM: &str = "sub:psilocybe-cubensis";
const PSILOCYBIN: &str = "sub:psilocybin";
const PSILOCIN: &str = "sub:psilocin";
const BREAKDOWN: &str = "bod:psilocin-glucuronidation";
const RECEPTORS: &str = "bod:serotonin-2a-receptor";

struct Trial {
    design: Real,
    /// The findings, in the order they were proposed.
    findings: Vec<String>,
}

impl Trial {
    fn propose(&mut self, mut call: Properties, about: Value, on: Value) -> Proposed {
        call.insert("about".into(), about);
        call.insert("on".into(), on);
        call.insert("read".into(), "abstract_only".into());
        let done = self.ask(&call).unwrap_or_else(|why| panic!("{why}"));
        self.findings.push(done.finding.clone());
        done
    }
    fn ask(&self, call: &Properties) -> Result<Proposed, NotSaved> {
        let who = WriterFacts {
            writes_for: Some("c-0001".into()),
            established: Established::Gateway {
                name: "a test".into(),
                owners: vec![],
            },
            acting_agent: Some("claude".into()),
        };
        propose_finding(call, "2026-12-31", &Registers, &self.design, &who)
    }

    /// Every paper of the trial, each said as its abstract says it.
    fn run() -> Self {
        let id = Identity::new("health", "Health");
        let design = Design::open(
            Settings::new(&kinds::HEALTH),
            &Place::Memory,
            OpenMode::MakeNew,
            Some(id),
        )
        .unwrap();
        kinds::register(&design).unwrap();
        let mut t = Trial {
            design: Real(design),
            findings: vec![],
        };

        // What the mushroom holds, measured on the mushroom.
        let measured = props! { "doi" => CONTAINS, "study_kind" => "lab_study",
        "statement" => "Fruiting bodies held psilocybin and four related tryptamines: about 1.0 % by weight in the caps and 0.5 % in the stipes, and the amount varied widely between fruiting bodies",
        "wording" => "linked_with", "direction" => "contains", "seen_in" => "the_thing_itself", "holds_for" => "not stated",
        "studied_in" => "freshly cultivated fruiting bodies", "amount" => "tryptamines about 1 % by weight in caps, highly variable" };
        let mushroom = props! { "type" => "Substance", "name" => "Psilocybe cubensis", "kind" => "whole_species", "made_from" => "fruiting body" };
        let psilocybin =
            props! { "type" => "Substance", "name" => "psilocybin", "kind" => "compound" };
        t.propose(measured, map(mushroom), map(psilocybin));

        // What the body makes of it.
        let kinetics = props! { "doi" => KINETICS, "study_kind" => "other_trial", "registration" => "NCT02163707",
        "statement" => "After psilocybin by mouth no psilocybin was found in plasma or urine. Psilocin, its active metabolite, was, with an elimination half-life of about 3 hours",
        "wording" => "changes", "direction" => "raises", "seen_in" => "people", "holds_for" => "not stated",
        "who_was_studied" => "healthy adults", "how_many" => 12i64, "exposure" => "0.3, 0.45 and 0.6 mg/kg",
        "given_as" => "by mouth", "compared_with" => "no comparison group", "duration" => "24 hours after each dose" };
        let psilocin = props! { "type" => "Substance", "name" => "psilocin", "kind" => "compound" };
        t.propose(kinetics, held(PSILOCYBIN), map(psilocin));

        // Where it is broken down: a process, inside two organs.
        let lab = |statement: &str, way: &str, studied_in: &str| {
            props! { "doi" => ENZYMES, "study_kind" => "lab_study", "statement" => statement, "wording" => "linked_with",
            "direction" => way, "seen_in" => "cells", "holds_for" => "not stated", "studied_in" => studied_in }
        };
        let microsomes = "Human liver microsomes and human intestinal microsomes glucuronidated psilocin at a similar rate";
        t.propose(
            lab(microsomes, "part_of", "human liver microsomes"),
            part("psilocin glucuronidation", "process"),
            part("liver", "organ"),
        );
        t.propose(
            lab(microsomes, "part_of", "human intestinal microsomes"),
            held(BREAKDOWN),
            part("small intestine", "organ"),
        );
        let mut enzymes = lab(
            "Of 19 human UGT enzymes, UGT1A10 glucuronidated psilocin most actively. The authors suggest UGT1A10 in the small intestine, and UGT1A9 once psilocin is absorbed",
            "acts_on",
            "recombinant human UGT enzymes",
        );
        enzymes.insert("exposure".into(), "psilocin added in the laboratory".into());
        t.propose(enzymes, held(BREAKDOWN), held(PSILOCIN));

        // Where it acts.
        let scan = |statement: &str, way: &str, wording: &str| {
            props! { "doi" => RECEPTOR, "study_kind" => "other_trial", "statement" => statement, "wording" => wording,
            "direction" => way, "seen_in" => "people", "holds_for" => "not stated", "who_was_studied" => "healthy volunteers",
            "how_many" => 8i64 }
        };
        t.propose(
            scan(
                "Serotonin 2A receptors were measured in the brain by PET",
                "part_of",
                "linked_with",
            ),
            part("serotonin 2A receptor", "molecule"),
            part("brain", "organ"),
        );
        let mut occupancy = scan(
            "A single dose of psilocybin by mouth led to dose-related occupancy of serotonin 2A receptors in the brain, up to 72%",
            "acts_on",
            "changes",
        );
        occupancy.extend(
            props! { "exposure" => "a single dose of 3 to 30 mg", "given_as" => "by mouth" },
        );
        t.propose(occupancy, held(PSILOCYBIN), held(RECEPTORS));

        // What was measured in the body, and on a questionnaire.
        let dose = props! { "doi" => DOSE, "study_kind" => "other_trial",
        "statement" => "Mean arterial blood pressure was moderately elevated only 60 minutes after the highest dose. The ECG and body temperature were not affected at any dose",
        "wording" => "changes", "direction" => "raises", "seen_in" => "people", "holds_for" => "not stated",
        "who_was_studied" => "healthy subjects", "how_many" => 8i64, "exposure" => "45, 115, 215 and 315 micrograms per kg",
        "given_as" => "by mouth", "compared_with" => "placebo" };
        let pressure = props! { "type" => "Outcome", "name" => "mean arterial blood pressure", "unit" => "mm Hg",
        "better" => "depends", "measures" => part("circulation", "system") };
        t.propose(dose, held(PSILOCYBIN), map(pressure));

        let depression = props! { "doi" => DEPRESSION, "study_kind" => "randomized_trial", "registration" => "NCT03866174",
        "statement" => "Depression scores fell more after psilocybin than after niacin from baseline to day 43",
        "wording" => "changes", "direction" => "lowers", "seen_in" => "people", "holds_for" => "2019 to 2022",
        "who_was_studied" => "adults with major depressive disorder", "sex_studied" => "both", "age_youngest" => 21i64,
        "age_oldest" => 65i64, "how_many" => 104i64, "exposure" => "one dose of 25 mg",
        "given_as" => "synthetic psilocybin", "setting" => "with psychological support",
        "compared_with" => "niacin 100 mg, with psychological support", "duration" => "43 days",
        "other_explanations" => "randomized; participants, raters and statisticians blinded", "effect" => -12.3,
        "effect_low" => -17.5, "effect_high" => -7.2 };
        let score = props! { "type" => "Outcome", "name" => "depression score (MADRS)", "unit" => "points",
        "better" => "lower", "no_single_part" => true };
        t.propose(depression, held(PSILOCYBIN), map(score));
        t
    }

    /// The same, and two more things somebody might take beside it, each from a real paper read by its abstract:
    /// caffeine, and silybin, which milk thistle holds. And one enzyme that the laboratory study names.
    fn with_two_more() -> Self {
        let mut t = Trial::run();
        let pressure = t.id_of("mean arterial blood pressure");
        let caffeine = props! { "doi" => CAFFEINE, "study_kind" => "other_trial",
        "statement" => "Lying down, mean arterial pressure rose by 4 mm Hg more after 250 mg of caffeine than after placebo. After six days of regular caffeine the rise was smaller",
        "wording" => "changes", "direction" => "raises", "seen_in" => "people", "holds_for" => "not stated",
        "who_was_studied" => "healthy volunteers", "how_many" => 9i64, "exposure" => "one dose of 250 mg",
        "given_as" => "by mouth", "compared_with" => "placebo" };
        let thing = props! { "type" => "Substance", "name" => "caffeine", "kind" => "compound" };
        t.propose(caffeine, map(thing), held(&pressure));

        let lab = |doi: &str, statement: &str, way: &str, exposure: &str| {
            props! { "doi" => doi, "study_kind" => "lab_study", "statement" => statement, "wording" => "linked_with",
            "direction" => way, "seen_in" => "cells", "holds_for" => "not stated",
            "studied_in" => "recombinant human UGT enzymes", "exposure" => exposure }
        };
        let enzyme = lab(
            ENZYMES,
            "Recombinant human UGT1A9 glucuronidated psilocin, less actively than UGT1A10. The authors suggest that UGT1A9 is the main contributor once psilocin has been absorbed",
            "acts_on",
            "psilocin added in the laboratory",
        );
        t.propose(enzyme, part("UGT1A9", "molecule"), held(PSILOCIN));
        let slowed = lab(
            SILYBIN,
            "Silybin, a constituent of milk thistle, inhibited glucuronidation by recombinant human UGT1A9, with an IC50 of 20 micromolar. It inhibited UGT1A1 far more strongly",
            "lowers",
            "silybin added in the laboratory",
        );
        let thing = props! { "type" => "Substance", "name" => "silybin", "kind" => "compound" };
        let enzyme = t.id_of("UGT1A9");
        t.propose(slowed, map(thing), held(&enzyme));
        t
    }

    /// The id of the one thing with this name.
    fn id_of(&self, name: &str) -> String {
        let view = self.view();
        let mut ids = vec![];
        for kind in ["Substance", "BodyPart", "Outcome"] {
            for record in view.records_of_type(kind).unwrap() {
                let record = record.unwrap();
                if record.properties.get("name").and_then(Value::as_str) == Some(name) {
                    ids.push(record.id);
                }
            }
        }
        assert_eq!(ids.len(), 1, "{name}: {ids:?}");
        ids.remove(0)
    }

    fn view(&self) -> Arc<dyn Reader> {
        self.design.view()
    }
    fn ends(&self, id: &str, link: &str, out: bool) -> Vec<String> {
        let view = self.view();
        let links = if out {
            view.links_out(id, Some(link))
        } else {
            view.links_in(id, Some(link))
        };
        links
            .unwrap()
            .map(|l| l.unwrap())
            .map(|l| if out { l.to } else { l.from })
            .collect()
    }
    fn name(&self, id: &str) -> String {
        let record = self.view().record_by_id(id).unwrap().one().unwrap();
        let name = record.properties.get("name").and_then(Value::as_str);
        name.unwrap_or_default().into()
    }
    /// The names a path passes, for each path.
    fn passed(&self, paths: &[tools::Path]) -> Vec<Vec<String>> {
        let names = |p: &tools::Path| p.steps.iter().map(|s| self.name(&s.to)).collect();
        paths.iter().map(names).collect()
    }
    /// What a reader is told beside a finding: how its source stands, and what it does not say.
    fn told(&self, finding: &str, field: &str) -> String {
        let read = self.view().reading("Finding", finding).unwrap().unwrap();
        let told = read.fields.iter().find(|(name, _)| name == field);
        told.and_then(|(_, v)| v.as_str())
            .unwrap_or_default()
            .into()
    }
}

/// Case 1: the mushroom and what it contains are two things, and each finding says which of the two it studied.
#[test]
fn the_mushroom_and_what_it_contains_are_two_things() {
    let t = Trial::run();
    let link = t
        .view()
        .link("CONTAINS", MUSHROOM, PSILOCYBIN)
        .unwrap()
        .unwrap();
    let shown = link.properties["shown_by"].as_str().unwrap();
    assert_eq!(shown, format!("fnd:{CONTAINS}"));
    assert!(
        link.properties["amount"]
            .as_str()
            .unwrap()
            .contains("highly variable")
    );
    let it = t.view().record("Finding", shown).unwrap().unwrap();
    assert_eq!(it.properties["seen_in"].as_str(), Some("the_thing_itself"));
    // Nothing else was studied on the mushroom: every trial gave the compound.
    assert_eq!(t.ends(MUSHROOM, "ABOUT", false), [shown]);
    assert_eq!(t.ends(PSILOCYBIN, "ABOUT", false).len(), 4);
}

/// Case 2: every finding comes from a real paper that was looked up, and a wrong number is refused.
#[test]
fn every_finding_has_a_paper_that_was_looked_up() {
    let t = Trial::run();
    assert_eq!(t.findings.len(), 9);
    for finding in &t.findings {
        let [source] = &t.ends(finding, "FROM", true)[..] else {
            panic!("{finding} has one source")
        };
        let corrected = [RECEPTOR, DEPRESSION]
            .iter()
            .any(|doi| source.ends_with(doi));
        let standing = if corrected { "corrected" } else { "good" };
        assert_eq!(t.told(finding, "source_standing"), standing, "{finding}");
        // Only the abstract was read, and nobody has confirmed it.
        assert!(
            t.told(finding, "incomplete").contains("full_text"),
            "{finding}"
        );
        let kept = t.view().record("Finding", finding).unwrap().unwrap();
        assert_eq!(kept.properties["state"].as_str(), Some("unreviewed"));
    }
    // PubMed lists a correction that Crossref does not.
    let reason = t
        .view()
        .record("Source", &format!("src:{DEPRESSION}"))
        .unwrap()
        .unwrap();
    assert!(
        reason.properties["standing_reason"]
            .as_str()
            .unwrap()
            .starts_with("PubMed: Erratum in")
    );
    assert_eq!(t.view().count_records(Some("Source")).unwrap(), 6);

    let before = t.view().count_records(None).unwrap();
    let wrong = props! { "doi" => WRONG, "study_kind" => "lab_study", "read" => "abstract_only",
    "statement" => "Human UGT enzymes and psilocin", "wording" => "linked_with", "direction" => "acts_on",
    "seen_in" => "cells", "holds_for" => "not stated", "about" => held(BREAKDOWN), "on" => held(PSILOCIN) };
    assert_eq!(
        t.ask(&wrong).unwrap_err(),
        NotSaved::NoSuchPaper(format!("the DOI {WRONG}"))
    );
    assert_eq!(t.view().count_records(None).unwrap(), before);
}

/// Case 3: the parts of the body the findings name are nested, each step with its source, and what breaks psilocin down
/// is a process inside the organs its source names. A measure names its part, or says that it has none.
#[test]
fn the_parts_of_the_body_are_nested_with_their_sources() {
    let t = Trial::run();
    for (part, whole) in [
        (BREAKDOWN, "bod:liver"),
        (BREAKDOWN, "bod:small-intestine"),
        (RECEPTORS, "bod:brain"),
    ] {
        let link = t
            .view()
            .link("PART_OF", part, whole)
            .unwrap()
            .unwrap_or_else(|| panic!("{part} in {whole}"));
        let shown = link.properties["shown_by"].as_str().unwrap();
        assert_eq!(t.ends(shown, "FROM", true).len(), 1, "{shown}");
        assert_eq!(t.ends(shown, "ON", true), [whole]);
    }
    let process = t.view().record("BodyPart", BREAKDOWN).unwrap().unwrap();
    assert_eq!(process.properties["size"].as_str(), Some("process"));
    // A finding says which function is acted on, and not only which organ.
    assert_eq!(t.ends(BREAKDOWN, "ABOUT", false).len(), 3);
    assert_eq!(t.ends(PSILOCIN, "ON", false).len(), 2);

    assert_eq!(
        t.ends("out:mean-arterial-blood-pressure", "MEASURES", true),
        ["bod:circulation"]
    );
    let score = t
        .view()
        .record("Outcome", "out:depression-score-madrs")
        .unwrap()
        .unwrap();
    assert_eq!(score.properties["no_single_part"], Value::Bool(true));
    assert!(t.ends(&score.id, "MEASURES", true).is_empty());
}

/// For men of about 45: which findings studied that group, which did not, and which do not say.
#[test]
fn a_search_says_which_findings_studied_men_of_about_45() {
    let t = Trial::run();
    let mut said = [vec![], vec![], vec![]];
    for finding in &t.findings {
        let kept = t.view().record("Finding", finding).unwrap().unwrap();
        let at = match studied(&kept, Some("men"), Some(45)) {
            Studied::Yes => 0,
            Studied::No => 1,
            Studied::NotSaid => 2,
        };
        said[at].push(finding.as_str());
    }
    let [yes, no, not_said] = said;
    // One trial took men and women of 21 to 65. What was done on cells or on the mushroom studied no people.
    assert_eq!(yes, [format!("fnd:{DEPRESSION}")]);
    let cells = [
        format!("fnd:{CONTAINS}"),
        format!("fnd:{ENZYMES}"),
        format!("fnd:{ENZYMES}-2"),
        format!("fnd:{ENZYMES}-3"),
    ];
    assert_eq!(no, cells);
    // The other abstracts do not give sex or age, and that is what is said: not that men of 45 were studied.
    assert_eq!(not_said.len(), 4);
    assert!(
        t.told(not_said[0], "incomplete")
            .contains("sex_studied, ages")
    );
}

/// Cases 4, 5 and 8: asked what eating the mushroom does, each path is shown step by step with its source and where it
/// was seen, the weakest step is named, the answer says which findings studied men of about 45, and nothing is saved.
#[test]
fn what_eating_the_mushroom_does_is_followed_step_by_step() {
    use Strength::{Cells, NoSource, OtherPeople, Unconfirmed};
    let t = Trial::run();
    let view = t.view();
    let before = (view.count_records(None).unwrap(), view.commit_number());
    let strengths = |p: &tools::Path| p.steps.iter().map(|s| s.strength).collect::<Vec<_>>();

    let all = follow(&props! { "from" => MUSHROOM }, &*view).unwrap();
    let passed = [
        vec!["psilocybin", "serotonin 2A receptor", "brain"],
        vec!["psilocybin", "depression score (MADRS)"],
        vec!["psilocybin", "mean arterial blood pressure", "circulation"],
        vec!["psilocybin", "psilocin"],
    ];
    assert_eq!(t.passed(&all.paths), passed);
    assert!(!all.cut_short && all.for_group.is_none());
    // The answer names its rules and its moment, and says where it looked: six findings, each from a paper that was
    // looked up.
    assert_eq!(
        (all.looked.rules.as_str(), all.looked.read_at),
        ("follow-2, footing-1", before.1)
    );
    assert_eq!(
        (all.looked.findings, all.looked.from_doubted_sources),
        (6, 0)
    );
    // Every step but what an outcome measures has a finding, with its source and where it was seen.
    for step in all.paths.iter().flat_map(|p| &p.steps) {
        let sourced = |s: &tools::Shown| s.source.starts_with("src:") && !s.standing.is_empty();
        assert_eq!(step.shown.is_empty(), step.how == How::Measures, "{step:?}");
        assert!(step.shown.iter().all(sourced), "{step:?}");
    }
    let seen = |p: &tools::Path| -> Vec<String> {
        let first = p.steps.iter().filter_map(|s| s.shown.first());
        first.map(|s| s.seen_in.clone()).collect()
    };
    assert_eq!(
        seen(&all.paths[0]),
        ["the_thing_itself", "people", "people"]
    );
    // Nobody has confirmed anything, so every step with a source is as weak as the next: the first is named. What the
    // blood pressure measures has no source at all.
    let weakest: Vec<usize> = all.paths.iter().map(|p| p.weakest).collect();
    assert_eq!(weakest, [0, 0, 2, 0]);
    assert_eq!(
        strengths(&all.paths[2]),
        [Unconfirmed, Unconfirmed, NoSource]
    );

    // It was psilocybin that was studied, in a measured dose, and not the mushroom.
    let told = all.told.join(" ");
    assert!(
        told.contains("was studied on psilocybin, which Psilocybe cubensis contains, and not on Psilocybe cubensis itself"),
        "{told}"
    );
    assert!(
        told.contains("is recorded as: tryptamines about 1 % by weight in caps, highly variable")
    );
    assert!(told.contains("No dose is worked out") && told.contains("a lead and never a finding"));
    let trial = &all.paths[1].steps[1].shown[0];
    assert_eq!(
        trial.given,
        "one dose of 25 mg; synthetic psilocybin; with psychological support"
    );

    // Case 5: for men of about 45, one trial studied them. A step seen in people who are not said to be that group
    // is the weak one.
    let ask = props! { "from" => MUSHROOM, "sex" => "men", "age" => 45i64 };
    let men = follow(&ask, &*view).unwrap();
    let by = men.for_group.as_ref().unwrap();
    assert_eq!(by.group, "men of about 45");
    assert_eq!(by.studied, [t.findings[8].clone()]);
    assert_eq!(by.did_not, [t.findings[0].clone()]);
    assert_eq!(by.do_not_say, [6, 5, 7, 1].map(|i| t.findings[i].clone()));
    assert_eq!(
        strengths(&men.paths[0]),
        [Unconfirmed, OtherPeople, Unconfirmed]
    );
    assert_eq!(strengths(&men.paths[1]), [Unconfirmed, Unconfirmed]);
    assert_eq!(strengths(&men.paths[3]), [Unconfirmed, OtherPeople]);
    let weakest: Vec<usize> = men.paths.iter().map(|p| p.weakest).collect();
    assert_eq!(weakest, [1, 0, 2, 1]);

    // What breaks psilocin down sits in two organs, and acts on psilocin as far as cells show.
    let process = follow(&props! { "from" => BREAKDOWN }, &*view).unwrap();
    let ends = [vec!["liver"], vec!["small intestine"], vec!["psilocin"]];
    assert_eq!(t.passed(&process.paths), ends);
    assert_eq!(strengths(&process.paths[2]), [Cells]);
    assert!(!process.told.join(" ").contains("not what was studied"));

    // Case 8: nothing was saved, and so nothing about whoever asked.
    let view = t.view();
    let after = (view.count_records(None).unwrap(), view.commit_number());
    assert_eq!(after, before);
}

/// Case 6: a second thing that findings say pushes the same thing the same way raises a caution with both findings,
/// and an answer with no caution says that none was found here.
#[test]
fn a_second_thing_that_pushes_the_same_way_raises_a_caution() {
    use Strength::Unconfirmed;
    let t = Trial::with_two_more();
    let view = t.view();
    let before = (view.count_records(None).unwrap(), view.commit_number());
    let caffeine = t.id_of("caffeine");
    let pressure = t.id_of("mean arterial blood pressure");

    let ask = props! { "first" => MUSHROOM, "second" => caffeine.as_str() };
    let done = cautions(&ask, &*view).unwrap();
    let [caution] = &done.cautions[..] else {
        panic!("one caution: {done:?}")
    };
    assert_eq!(
        (
            caution.kind,
            caution.on.as_str(),
            caution.direction.as_str()
        ),
        (Kind::SameWay, pressure.as_str(), "raises")
    );
    assert_eq!(
        caution.says,
        "Findings say that psilocybin and caffeine both raise mean arterial blood pressure. It is as strong as its weaker side, of which this is so: nobody has confirmed it yet."
    );
    // Both findings are shown, each with its paper. It was psilocybin that was studied, and not the mushroom.
    let [mushroom, coffee] = &caution.sides;
    assert_eq!(mushroom.thing, PSILOCYBIN);
    assert_eq!(mushroom.through.len(), 1);
    assert_eq!(mushroom.through[0].how, How::Contains);
    let finding = |side: &tools::Side| {
        side.shown
            .iter()
            .map(|s| s.finding.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(finding(mushroom), [t.findings[7].clone()]);
    assert_eq!(finding(coffee), [t.findings[9].clone()]);
    assert_eq!(mushroom.shown[0].source, format!("src:{DOSE}"));
    assert_eq!(coffee.shown[0].source, format!("src:{CAFFEINE}"));
    assert_eq!(coffee.shown[0].given, "one dose of 250 mg; by mouth");
    assert_eq!(
        (mushroom.strength, coffee.strength, caution.strength),
        (Unconfirmed, Unconfirmed, Unconfirmed)
    );
    let told = done.told.join(" ");
    assert!(
        told.contains("What is shown for psilocybin was studied on psilocybin, and not on Psilocybe cubensis itself: Psilocybe cubensis contains psilocybin."),
        "{told}"
    );
    assert!(told.contains("a lead and no proof that the two interact in people"));
    assert!(told.contains("Whoever prescribed a medicine is the one to ask about it"));
    assert!(told.contains("does not say how much, or at what dose"));
    assert!(told.contains("1 caution(s) were found here for Psilocybe cubensis and caffeine"));
    // The answer names its rules and its moment, and what it stands on: three findings, each from a paper that
    // was looked up.
    assert_eq!(
        (done.looked.rules.as_str(), done.looked.read_at),
        ("cautions-1, footing-1", before.1)
    );
    assert_eq!(
        (done.looked.findings, done.looked.from_doubted_sources),
        (3, 0)
    );

    // Caffeine and silybin share nothing that is held here, and that is all the answer says of them.
    let silybin = t.id_of("silybin");
    let ask = props! { "first" => caffeine.as_str(), "second" => silybin.as_str() };
    let none = cautions(&ask, &*view).unwrap();
    assert!(none.cautions.is_empty() && !none.cut_short, "{none:?}");
    assert_eq!(none.read, [1, 1]);
    let told = none.told.join(" ");
    let found = format!(
        "No caution was found here for caffeine and silybin. It looked for findings that both push one thing the same way, and a finding that one of them slows or speeds a part or process of the body that acts on the other, among 1 finding(s) read for caffeine and 1 for silybin, in what was held at write {}. That says what is held here, and not that the two are safe together.",
        before.1
    );
    assert!(told.contains(&found), "{told}");
    assert!(told.contains("That nothing more is shown is no proof that there is nothing more"));
    assert!(told.contains("Whoever prescribed a medicine is the one to ask about it"));

    // Nothing was saved by asking.
    let view = t.view();
    let after = (view.count_records(None).unwrap(), view.commit_number());
    assert_eq!(after, before);
}

/// Case 7: something that findings say slows what breaks psilocin down raises a caution.
#[test]
fn what_slows_the_breakdown_of_psilocin_raises_a_caution() {
    use Strength::{Cells, Unconfirmed};
    let t = Trial::with_two_more();
    let view = t.view();
    let silybin = t.id_of("silybin");
    let enzyme = t.id_of("UGT1A9");

    let ask = props! { "first" => MUSHROOM, "second" => silybin.as_str() };
    let done = cautions(&ask, &*view).unwrap();
    let [caution] = &done.cautions[..] else {
        panic!("one caution: {done:?}")
    };
    assert_eq!(
        (
            caution.kind,
            caution.on.as_str(),
            caution.direction.as_str()
        ),
        (Kind::Handles, enzyme.as_str(), "lowers")
    );
    assert_eq!(caution.handled, Some(0));
    assert_eq!(
        caution.says,
        "A finding says that UGT1A9 acts on psilocin, and another that silybin lowers UGT1A9: that may change how much psilocin stays in the body. It is as strong as its weaker side, of which this is so: it was seen in cells only, or measured on the thing itself."
    );
    // The mushroom holds psilocybin, and the body makes psilocin of it: each step has its finding.
    let [mushroom, thistle] = &caution.sides;
    assert_eq!(mushroom.thing, PSILOCIN);
    let hows: Vec<How> = mushroom.through.iter().map(|s| s.how).collect();
    assert_eq!(hows, [How::Contains, How::Acts]);
    let through: Vec<&str> = mushroom
        .through
        .iter()
        .map(|s| s.shown[0].finding.as_str())
        .collect();
    assert_eq!(through, [t.findings[0].as_str(), t.findings[1].as_str()]);
    assert_eq!(mushroom.shown[0].finding, t.findings[10]);
    assert_eq!(thistle.shown[0].finding, t.findings[11]);
    assert_eq!(thistle.shown[0].source, format!("src:{SILYBIN}"));
    // Both sides were seen in cells only, and the caution says so.
    assert_eq!(
        (
            mushroom.through[1].strength,
            mushroom.strength,
            thistle.strength,
            caution.strength
        ),
        (Unconfirmed, Cells, Cells, Cells)
    );
    let told = done.told.join(" ");
    assert!(
        told.contains("What is shown for psilocin was studied on psilocin, and not on Psilocybe cubensis itself: Psilocybe cubensis contains psilocybin, and a finding says that psilocybin raises psilocin in the body."),
        "{told}"
    );
    assert_eq!(
        (done.looked.findings, done.looked.from_doubted_sources),
        (4, 0)
    );
    // Asked the other way round, it is the same caution.
    let ask = props! { "first" => silybin.as_str(), "second" => MUSHROOM };
    let turned = cautions(&ask, &*view).unwrap();
    assert_eq!(turned.cautions.len(), 1);
    assert_eq!(turned.cautions[0].handled, Some(1));
    assert_eq!(turned.cautions[0].says, caution.says);
    // No answer says to give a medicine up.
    for line in done.told.iter().chain(&turned.told).chain([&caution.says]) {
        assert!(!line.to_lowercase().contains("stop"), "{line}");
    }
}
