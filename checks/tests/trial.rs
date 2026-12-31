//! A trial: what the graph holds about eating Psilocybe cubensis, and which of it was studied in men of about 45.
//! It asks about a group in the research and never about a person. Every paper is a real one, read by its abstract
//! only, and the registers' answers are the ones `lookup` keeps: nothing is asked over the web.
//!
//! It shows that the records hold it: the mushroom and what it contains as two things, each finding with its source,
//! the parts of the body nested, and who was studied. And that `follow` shows what follows from eating it, step by
//! step, and says which findings studied the group. Cautions are not built yet.

use std::sync::Arc;
use std::time::Duration;

use graph::{
    Design, Established, GraphError, Identity, OpenMode, Place, Properties, Reader, Settings,
    Value, Writer, WriterFacts, props,
};
use kinds::{Studied, studied};
use lookup::{Answer, Gets};
use tools::{How, Keeps, NotSaved, Proposed, Strength, follow, propose_finding};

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
/// A number recalled wrongly: no register holds it.
const WRONG: &str = "10.1124/dmd.109.029736";

/// Each paper's DOI and PubMed id, and what Crossref, PubMed's search and PubMed said of it.
const PAPERS: [(&str, &str, [&str; 3]); 6] = [
    paper!("10.1002/dta.2950", "33119971", "contains"),
    paper!("10.1124/dmd.109.031138", "20007669", "enzymes"),
    paper!("10.1007/s40262-017-0540-6", "28353056", "kinetics"),
    paper!("10.1038/s41386-019-0324-9", "30685771", "receptor"),
    paper!("10.1007/s00213-003-1640-6", "14615876", "dose"),
    paper!("10.1001/jama.2023.14530", "37651119", "depression"),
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
        ("follow-1, footing-1", before.1)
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
