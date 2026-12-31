//! The cases, written once against `graph`'s contracts. `kinds` runs them on the stand-in design and `checks` on the
//! real one, so the stand-in cannot be kinder than what it stands in for.

use std::sync::Arc;

use graph::{
    Established, Expect, GraphError, Properties, Reader, Value, Writer, WriterFacts, props,
};
use kinds::{Footing, Studied, credited, studied};

pub trait Holds {
    type Batch: Writer;
    fn new() -> Self;
    fn batch(&self, facts: WriterFacts) -> Self::Batch;
    fn commit(batch: Self::Batch);
    fn view(&self) -> Arc<dyn Reader>;
}

type R = Result<(), GraphError>;
const ANA: &str = "c-0001";
const BEN: &str = "c-0002";
const DAY: &str = "2026-12-31";

pub fn signed_in(person: Option<&str>, agent: Option<&str>) -> WriterFacts {
    WriterFacts {
        writes_for: person.map(Into::into),
        established: Established::Gateway {
            name: "a test".into(),
            owners: vec![],
        },
        acting_agent: agent.map(Into::into),
    }
}

/// One write by one person through one agent, credited as the program would.
fn by<D: Holds>(d: &D, person: &str, write: impl FnOnce(&mut Hand<D::Batch>) -> R) -> R {
    let facts = signed_in(Some(person), Some("claude"));
    let mut hand = Hand {
        batch: d.batch(facts.clone()),
        facts,
    };
    write(&mut hand)?;
    D::commit(hand.batch);
    Ok(())
}
struct Hand<B> {
    batch: B,
    facts: WriterFacts,
}
impl<B: Writer> Hand<B> {
    fn put(&mut self, kind: &str, id: &str, p: Properties) -> R {
        self.batch
            .put_record(kind, id, credited(p, &self.facts), Expect::New)
            .map(drop)
    }
    fn change(&mut self, kind: &str, id: &str, p: Properties) -> R {
        self.batch
            .change_record(kind, id, credited(p, &self.facts), &[])
            .map(drop)
    }
    fn link(&mut self, kind: &str, from: (&str, &str), to: (&str, &str), p: Properties) -> R {
        self.batch
            .put_link(kind, from.0, from.1, to.0, to.1, credited(p, &self.facts))
            .map(drop)
    }
}

fn why(r: R) -> String {
    r.expect_err("must be refused").to_string()
}
fn source(n: usize, kind: &str) -> Properties {
    props! { "title" => "A trial", "kind" => kind, "doi" => format!("10.1000/{n}"), "year" => 2020i64,
    "read" => "full_text", "funder" => "not stated", "standing" => "good", "checked_on" => DAY, "checked_against" => "a list" }
}
fn finding(wording: &str, way: &str) -> Properties {
    props! { "statement" => "Exercise and systolic blood pressure", "wording" => wording, "direction" => way,
    "seen_in" => "people", "proposed_by" => ANA, "holds_for" => "2012 to 2019", "who_was_studied" => "adults with high blood pressure",
    "sex_studied" => "both", "age_youngest" => 18i64, "age_oldest" => 75i64, "reported_apart" => "neither",
    "left_out" => "people with heart disease", "given_as" => "supervised training", "setting" => "a sports centre",
    "how_many" => 200i64, "exposure" => "150 minutes a week", "compared_with" => "no training",
    "duration" => "12 weeks", "other_explanations" => "randomized", "effect" => -5.0 }
}
fn with(mut p: Properties, k: &str, v: &str) -> Properties {
    p.insert(k.into(), v.into());
    p
}
fn yes(person: &str) -> Properties {
    props! { "state" => "accepted", "confirmed_by" => person, "confirmed_on" => DAY }
}
fn things<D: Holds>(d: &D) {
    by(d, ANA, |h| {
        h.put("Factor", "fac:exercise", props! { "name" => "exercise" })?;
        h.put(
            "Outcome",
            "out:bp",
            props! { "name" => "systolic blood pressure", "better" => "lower" },
        )
    })
    .unwrap();
}
/// Source n, its study and its finding, proposed by one.
fn proposed<D: Holds>(d: &D, n: usize, study: &str, kind: &str, f: Properties) {
    let (s, id) = (format!("src:{n}"), format!("fnd:{n}"));
    by(d, ANA, |h| {
        h.put("Source", &s, source(n, kind))?;
        if h.batch.record("Study", study)?.is_none() {
            h.put("Study", study, props! { "name" => study })?;
        }
        h.link("REPORTS", ("Source", &s), ("Study", study), props! {})?;
        h.put("Finding", &id, f)?;
        h.link("FROM", ("Finding", &id), ("Source", &s), props! {})?;
        h.link(
            "ABOUT",
            ("Finding", &id),
            ("Factor", "fac:exercise"),
            props! {},
        )?;
        h.link("ON", ("Finding", &id), ("Outcome", "out:bp"), props! {})
    })
    .unwrap();
}
fn trial<D: Holds>(d: &D, n: usize, study: &str, way: &str) {
    proposed(d, n, study, "randomized_trial", finding("changes", way));
    by(d, BEN, |h| {
        h.change("Finding", &format!("fnd:{n}"), yes(BEN))
    })
    .unwrap();
}
fn claim<D: Holds>(d: &D, under: &[usize]) {
    by(d, ANA, |h| {
        h.put("Claim", "clm:a", props! { "statement" => "Exercise lowers blood pressure", "direction" => "lowers", "proposed_by" => ANA })?;
        h.link("ABOUT", ("Claim", "clm:a"), ("Factor", "fac:exercise"), props! {})?;
        h.link("ON", ("Claim", "clm:a"), ("Outcome", "out:bp"), props! {})
    })
    .unwrap();
    for n in under {
        rest(d, *n).unwrap();
    }
}
fn rest<D: Holds>(d: &D, n: usize) -> R {
    by(d, ANA, |h| {
        h.link(
            "RESTS_ON",
            ("Claim", "clm:a"),
            ("Finding", &format!("fnd:{n}")),
            props! {},
        )
    })
}
fn grade<D: Holds>(d: &D, person: &str, g: &str) -> R {
    by(d, person, |h| {
        h.change(
            "Claim",
            "clm:a",
            props! { "grade" => g, "agreed_by" => person, "agreed_on" => DAY },
        )
    })
}
fn grade_of<D: Holds>(d: &D) -> String {
    d.view()
        .record("Claim", "clm:a")
        .unwrap()
        .unwrap()
        .properties["grade"]
        .as_str()
        .unwrap()
        .into()
}
/// What a reader is told beside a record.
fn told<D: Holds>(d: &D, kind: &str, id: &str) -> String {
    let read = d.view().reading(kind, id).unwrap().unwrap();
    assert!(read.failed_rules.is_empty());
    read.fields
        .iter()
        .map(|(k, v)| format!("{k}={v:?}; "))
        .collect()
}
fn supported<D: Holds>() -> D {
    let d = D::new();
    things(&d);
    trial(&d, 1, "std:a", "lowers");
    trial(&d, 2, "std:b", "lowers");
    claim(&d, &[1, 2]);
    grade(&d, BEN, "supported").unwrap();
    d
}

pub fn the_hamburger_story_never_becomes_a_claim<D: Holds>() {
    let d = D::new();
    things(&d);
    let story = props! { "title" => "He ate a hamburger and died of a heart attack", "kind" => "case_report", "year" => 2026i64, "read" => "full_text" };
    assert!(why(by(&d, ANA, |h| h.put("Source", "src:s", story))).contains("not a source"));
    by(&d, ANA, |h| {
        h.put("Finding", "fnd:9", finding("changes", "lowers"))
    })
    .unwrap();
    assert!(why(by(&d, BEN, |h| h.change("Finding", "fnd:9", yes(BEN)))).contains("no source"));
    claim(&d, &[]);
    assert!(why(rest(&d, 9)).contains("accepted findings"));
    assert!(why(grade(&d, BEN, "promising")).contains("not earned"));
    // A real published case report is a safety signal, and earns no grade.
    proposed(
        &d,
        1,
        "std:a",
        "case_report",
        finding("linked_with", "lowers"),
    );
    assert!(why(by(&d, BEN, |h| h.change("Finding", "fnd:1", yes(BEN)))).contains("safety signal"));
    by(&d, ANA, |h| {
        h.change("Finding", "fnd:1", props! { "wording" => "safety_signal" })
    })
    .unwrap();
    by(&d, BEN, |h| h.change("Finding", "fnd:1", yes(BEN))).unwrap();
    rest(&d, 1).unwrap();
    assert!(why(grade(&d, BEN, "promising")).contains("not earned"));
}

pub fn personal_details_are_refused<D: Holds>() {
    let d = D::new();
    let try_it = |id: &str, p: Properties| by(&d, ANA, |h| h.put("Finding", id, p));
    for bad in ["My mom takes turmeric", "Write to a.b@example.com"] {
        assert!(
            why(try_it(
                "fnd:p",
                with(finding("linked_with", "lowers"), "statement", bad)
            ))
            .contains("general finding")
        );
    }
    assert!(
        why(try_it(
            "fnd:p",
            with(finding("linked_with", "lowers"), "patient_name", "x")
        ))
        .contains("no field `patient_name`")
    );
    try_it(
        "fnd:ok",
        with(
            finding("linked_with", "lowers"),
            "statement",
            "Exercise and Parkinson's disease",
        ),
    )
    .unwrap();
}

/// T2: every write says who and through what, and what is kept is what the sign-in said.
pub fn a_write_names_its_person_and_agent<D: Holds>() {
    let d = D::new();
    let put = |facts: WriterFacts, p: Properties| -> R {
        d.batch(facts)
            .put_record("Outcome", "out:x", p, Expect::New)
            .map(drop)
    };
    let plain = || props! { "name" => "sleep", "better" => "higher" };
    let full = signed_in(Some(ANA), Some("claude"));
    assert!(
        why(put(WriterFacts::nobody("a test"), credited(plain(), &full)))
            .contains("nobody is signed in")
    );
    let named = signed_in(Some("fred"), Some("claude"));
    assert!(why(put(named.clone(), credited(plain(), &named))).contains("never by a name"));
    let no_agent = signed_in(Some(ANA), None);
    assert!(
        why(put(
            no_agent.clone(),
            with(credited(plain(), &no_agent), "through", "claude")
        ))
        .contains("the agent")
    );
    // Typing somebody else in.
    assert!(
        why(put(full.clone(), with(credited(plain(), &full), "by", BEN))).contains("nobody else")
    );

    by(&d, ANA, |h| h.put("Outcome", "out:x", plain())).unwrap();
    let kept = d
        .view()
        .record("Outcome", "out:x")
        .unwrap()
        .unwrap()
        .properties;
    assert_eq!(
        (kept["by"].as_str(), kept["through"].as_str()),
        (Some(ANA), Some("claude"))
    );
    assert!(
        d.view()
            .stamps("Outcome", "out:x")
            .unwrap()
            .unwrap()
            .created
            .is_some(),
        "when it was recorded"
    );
    // When it holds is asked of every finding.
    let mut p = finding("linked_with", "lowers");
    p.remove("holds_for");
    assert!(why(by(&d, ANA, |h| h.put("Finding", "fnd:1", p))).contains("holds_for"));
}

/// HOLE 1 (T3): findings against a claim carried it to supported.
pub fn what_a_finding_says_decides_its_side<D: Holds>() {
    let d = D::new();
    things(&d);
    for (n, s, way) in [
        (1, "std:a", "raises"),
        (2, "std:b", "raises"),
        (3, "std:c", "no_effect"),
        (4, "std:d", "no_effect"),
    ] {
        trial(&d, n, s, way);
    }
    claim(&d, &[1, 2, 3, 4]);
    assert!(why(grade(&d, BEN, "supported")).contains("0 finding(s) for and 4 against"));
    grade(&d, BEN, "not_supported").unwrap();
}

pub fn a_dispute_lowers_the_grade_and_is_told<D: Holds>() {
    let d = supported::<D>();
    assert!(!told(&d, "Claim", "clm:a").contains("disputed"));
    trial(&d, 3, "std:c", "raises");
    rest(&d, 3).unwrap();
    assert_eq!(grade_of(&d), "promising");
    assert!(told(&d, "Claim", "clm:a").contains("disputed"));
    assert!(why(grade(&d, BEN, "supported")).contains("disagree"));
}

/// HOLE 2 (T6): one paper entered twice counted as two.
pub fn one_paper_and_one_study_count_once<D: Holds>() {
    let d = D::new();
    things(&d);
    trial(&d, 1, "std:a", "lowers");
    assert!(
        why(by(&d, ANA, |h| h.put(
            "Source",
            "src:copy",
            source(1, "randomized_trial")
        )))
        .contains("src:1 already holds")
    );
    let loud = with(source(1, "randomized_trial"), "doi", "10.1000/ABC");
    assert!(why(by(&d, ANA, |h| h.put("Source", "src:copy", loud))).contains("small letters"));
    // A second paper on the same study.
    trial(&d, 2, "std:a", "lowers");
    claim(&d, &[1, 2]);
    assert!(why(grade(&d, BEN, "supported")).contains("1 separate"));
}

pub fn joined_studies_count_once_when_a_second_person_agrees<D: Holds>() {
    let d = supported::<D>();
    let join = |person: &str, p: Properties| {
        by(&d, person, |h| {
            h.link("SAME_AS", ("Study", "std:a"), ("Study", "std:b"), p)
        })
    };
    let first =
        || props! { "why" => "the same registry number in both papers", "proposed_by" => ANA };
    let both = |person: &str| with(with(first(), "confirmed_by", person), "confirmed_on", DAY);
    assert!(why(join(ANA, both(BEN))).contains("somebody else after"));
    join(ANA, first()).unwrap();
    assert_eq!(
        grade_of(&d),
        "supported",
        "a join only proposed changes nothing"
    );
    assert!(why(join(ANA, both(ANA))).contains("other than the proposer"));
    join(BEN, both(BEN)).unwrap();
    assert_eq!(grade_of(&d), "promising");
}

/// HOLE 3 (T5): evidence was deleted and the claim still read supported.
pub fn evidence_is_not_deleted_from_under_a_claim<D: Holds>() {
    let d = supported::<D>();
    for (kind, id, says) in [
        ("Finding", "fnd:1", "rests on it"),
        ("Study", "std:a", "rests on it"),
        ("Factor", "fac:exercise", "rests on it"),
        ("Source", "src:1", ""),
    ] {
        assert!(
            why(by(&d, ANA, |h| h.batch.delete_record(kind, id).map(drop))).contains(says),
            "{id}"
        );
    }
    for (link, from, to) in [
        ("RESTS_ON", "clm:a", "fnd:1"),
        ("FROM", "fnd:1", "src:1"),
        ("REPORTS", "src:1", "std:a"),
    ] {
        assert!(
            why(by(&d, ANA, |h| h
                .batch
                .delete_link(link, from, to)
                .map(drop)))
            .contains("evidence is kept"),
            "{link}"
        );
    }
    assert!(told(&d, "Claim", "clm:a").contains("graded_under"));
    // Setting a finding aside is the way, and its claims follow.
    by(&d, ANA, |h| {
        h.change("Finding", "fnd:1", props! { "state" => "rejected" })
    })
    .unwrap();
    assert_eq!(grade_of(&d), "promising");
}

/// HOLE 4 (T8): one writer proposed and confirmed by typing a second id.
pub fn one_person_cannot_be_two<D: Holds>() {
    let d = D::new();
    things(&d);
    proposed(
        &d,
        1,
        "std:a",
        "randomized_trial",
        finding("changes", "lowers"),
    );
    assert!(
        why(by(&d, ANA, |h| h.change("Finding", "fnd:1", yes(BEN))))
            .contains("is who is signed in")
    );
    assert!(
        why(by(&d, ANA, |h| h.change("Finding", "fnd:1", yes(ANA))))
            .contains("other than the proposer")
    );
    let undated = props! { "state" => "accepted", "confirmed_by" => BEN };
    assert!(why(by(&d, BEN, |h| h.change("Finding", "fnd:1", undated))).contains("its date"));
    let for_ben = with(finding("changes", "lowers"), "proposed_by", BEN);
    assert!(
        why(by(&d, ANA, |h| h.put("Finding", "fnd:2", for_ben))).contains("is who is signed in")
    );
    by(&d, BEN, |h| h.change("Finding", "fnd:1", yes(BEN))).unwrap();
    // A claim has the same two hands.
    claim(&d, &[1]);
    assert!(why(grade(&d, ANA, "promising")).contains("other than the proposer"));
    grade(&d, BEN, "promising").unwrap();
    let bolder = props! { "statement" => "Exercise cures high blood pressure" };
    assert!(why(by(&d, ANA, |h| h.change("Claim", "clm:a", bolder))).contains("not reworded"));
}

/// HOLE 5 (T4): a source nobody had checked read as good.
pub fn a_source_nobody_checked_says_so_and_does_not_count<D: Holds>() {
    let d = D::new();
    things(&d);
    let mut bare = source(7, "cohort");
    bare.remove("checked_on");
    assert!(
        why(by(&d, ANA, |h| h.put("Source", "src:7", bare.clone())))
            .contains("when it was looked for")
    );
    bare.remove("standing");
    by(&d, ANA, |h| h.put("Source", "src:7", bare)).unwrap();
    trial(&d, 1, "std:a", "lowers");
    claim(&d, &[1]);
    by(&d, ANA, |h| {
        h.change("Source", "src:1", props! { "standing" => "not_checked" })
    })
    .unwrap();
    assert!(told(&d, "Finding", "fnd:1").contains("not_checked"));
    assert!(told(&d, "Claim", "clm:a").contains("src:1 was never checked for retraction"));
    assert!(why(grade(&d, BEN, "promising")).contains("not earned"));
}

pub fn wording_and_review_are_held<D: Holds>() {
    let d = D::new();
    things(&d);
    proposed(&d, 1, "std:a", "cohort", finding("changes", "lowers"));
    assert!(
        why(by(&d, BEN, |h| h.change("Finding", "fnd:1", yes(BEN))))
            .contains("a cohort can say `linked_with`")
    );
    by(&d, ANA, |h| {
        h.change("Finding", "fnd:1", props! { "wording" => "linked_with" })
    })
    .unwrap();
    by(&d, BEN, |h| h.change("Finding", "fnd:1", yes(BEN))).unwrap();
    assert!(
        why(by(&d, ANA, |h| h.change(
            "Finding",
            "fnd:1",
            props! { "statement" => "It cures everything" }
        )))
        .contains("not reworded")
    );
    assert!(
        why(by(&d, ANA, |h| h.link(
            "ON",
            ("Finding", "fnd:1"),
            ("Factor", "fac:exercise"),
            props! {}
        )))
        .contains("not changed")
    );
    assert!(
        why(by(&d, ANA, |h| h.change(
            "Source",
            "src:1",
            props! { "kind" => "randomized_trial" }
        )))
        .contains("does not change")
    );
    let born = with(finding("linked_with", "lowers"), "state", "accepted");
    assert!(why(by(&d, ANA, |h| h.put("Finding", "fnd:2", born))).contains("starts unreviewed"));
}

/// A finding about something else cannot be put under a claim.
pub fn a_finding_is_about_what_the_claim_is_about<D: Holds>() {
    let d = D::new();
    things(&d);
    trial(&d, 1, "std:a", "lowers");
    by(&d, ANA, |h| {
        h.put("Factor", "fac:salt", props! { "name" => "salt" })?;
        h.put("Claim", "clm:b", props! { "statement" => "Salt lowers blood pressure", "direction" => "lowers", "proposed_by" => ANA })?;
        h.link("ABOUT", ("Claim", "clm:b"), ("Factor", "fac:salt"), props! {})?;
        h.link("ON", ("Claim", "clm:b"), ("Outcome", "out:bp"), props! {})
    })
    .unwrap();
    let odd = by(&d, ANA, |h| {
        h.link(
            "RESTS_ON",
            ("Claim", "clm:b"),
            ("Finding", "fnd:1"),
            props! {},
        )
    });
    assert!(why(odd).contains("not about the same thing"));
}

pub fn only_the_abstract_read_caps_the_grade<D: Holds>() {
    let d = supported::<D>();
    by(&d, ANA, |h| {
        h.change("Source", "src:1", props! { "read" => "abstract_only" })
    })
    .unwrap();
    assert_eq!(grade_of(&d), "promising");
    assert!(told(&d, "Finding", "fnd:1").contains("full_text"));
}

pub fn a_retracted_source_stays_and_its_claims_fall<D: Holds>() {
    let d = supported::<D>();
    let fall = || props! { "standing" => "retracted", "standing_reason" => "made-up data", "standing_date" => DAY };
    assert!(why(by(&d, ANA, |h| h.change("Source", "src:1", fall()))).contains("published notice"));
    for (n, left) in [(1, "promising"), (2, "untested")] {
        let p = with(fall(), "standing_notice", "10.1000/notice");
        by(&d, ANA, |h| h.change("Source", &format!("src:{n}"), p)).unwrap();
        assert_eq!(grade_of(&d), left); // and never `not_supported`
    }
    assert!(told(&d, "Claim", "clm:a").contains("src:1 is retracted: made-up data"));
}

/// A finding is asked what its kind of study should say, and no more.
pub fn what_is_missing_fits_the_kind_of_study<D: Holds>() {
    let d = D::new();
    things(&d);
    let mut thin = finding("changes", "lowers");
    for said in [
        "sex_studied",
        "age_youngest",
        "age_oldest",
        "left_out",
        "setting",
    ] {
        thin.remove(said);
    }
    proposed(&d, 1, "std:a", "randomized_trial", thin);
    let change = |id: &str, p: Properties| by(&d, ANA, |h| h.change("Finding", id, p));
    assert!(told(&d, "Finding", "fnd:1").contains("\"sex_studied, ages, left_out, setting\""));
    // That the paper gives none is an answer too.
    change(
        "fnd:1",
        props! { "sex_studied" => "not_stated", "ages_not_stated" => true },
    )
    .unwrap();
    assert!(told(&d, "Finding", "fnd:1").contains("\"left_out, setting\""));

    let lab = props! { "statement" => "An enzyme and a compound", "wording" => "linked_with", "direction" => "acts_on",
    "seen_in" => "cells", "proposed_by" => ANA, "holds_for" => "not stated", "exposure" => "added in the laboratory" };
    proposed(&d, 2, "std:b", "lab_study", lab);
    assert!(told(&d, "Finding", "fnd:2").contains("\"studied_in\""));
    change("fnd:2", props! { "studied_in" => "human liver cells" }).unwrap();
    assert!(!told(&d, "Finding", "fnd:2").contains("incomplete"));

    for (field, value) in [
        ("sex_studied", Value::from("men")),
        ("age_oldest", 40i64.into()),
        ("ages_not_stated", true.into()),
        ("left_out", "children".into()),
    ] {
        let p: Properties = [(field.to_string(), value)].into();
        assert!(
            why(change("fnd:2", p)).contains("is said of people"),
            "{field}"
        );
    }
    assert!(why(change("fnd:1", props! { "studied_in" => "rats" })).contains("`who_was_studied`"));
    assert!(why(change("fnd:1", props! { "age_youngest" => 20i64 })).contains("not both"));
    assert!(
        why(change("fnd:1", props! { "ages_not_stated" => false })).contains("true or left out")
    );
    proposed(
        &d,
        3,
        "std:c",
        "randomized_trial",
        finding("changes", "lowers"),
    );
    assert!(why(change("fnd:3", props! { "age_oldest" => 17i64 })).contains("not above"));
}

/// Whether a group was among those studied, such as men of about 45.
pub fn a_finding_says_whether_a_group_was_studied<D: Holds>() {
    let d = D::new();
    things(&d);
    let whole = finding("changes", "lowers");
    let mut silent = whole.clone();
    silent.remove("sex_studied");
    silent.remove("age_youngest");
    silent.remove("age_oldest");
    let mut older = whole.clone();
    older.remove("age_oldest");
    let women = with(whole.clone(), "sex_studied", "women");
    let lab = props! { "statement" => "In cells", "wording" => "linked_with", "direction" => "acts_on",
    "seen_in" => "cells", "proposed_by" => ANA, "holds_for" => "not stated" };
    let unsaid = with(whole.clone(), "sex_studied", "not_stated");
    for (n, f) in [whole, silent, older, women, lab, unsaid]
        .into_iter()
        .enumerate()
    {
        proposed(&d, n, "std:a", "randomized_trial", f);
    }
    let asked = |n: usize, sex: Option<&str>, age: Option<i64>| {
        let finding = d
            .view()
            .record("Finding", &format!("fnd:{n}"))
            .unwrap()
            .unwrap();
        studied(&finding, sex, age)
    };
    let men = Some("men");
    // Men and women of 18 to 75.
    assert_eq!(asked(0, men, Some(45)), Studied::Yes);
    assert_eq!(asked(0, men, Some(80)), Studied::No);
    assert_eq!(asked(0, None, Some(17)), Studied::No);
    // It says neither.
    assert_eq!(asked(1, men, Some(45)), Studied::NotSaid);
    assert_eq!(asked(1, men, None), Studied::NotSaid);
    assert_eq!(asked(1, None, None), Studied::Yes);
    assert_eq!(asked(0, None, Some(18)), Studied::Yes);
    assert_eq!(asked(0, None, Some(75)), Studied::Yes);
    assert_eq!(asked(0, None, Some(76)), Studied::No);
    assert_eq!(asked(5, men, None), Studied::NotSaid);
    // Adults of 18 and over.
    assert_eq!(asked(2, Some("women"), Some(90)), Studied::Yes);
    assert_eq!(asked(3, men, Some(45)), Studied::No);
    assert_eq!(asked(3, Some("women"), Some(45)), Studied::Yes);
    // No people at all.
    assert_eq!(asked(4, None, None), Studied::No);
}

/// What a substance contains, and what a part of the body is part of, is entered with the finding that shows it.
pub fn what_a_thing_is_made_of_is_shown_by_a_finding<D: Holds>() {
    let d = D::new();
    things(&d);
    fn shows<B: Writer>(h: &mut Hand<B>, n: usize, way: &str, kind: &str, ends: [&str; 2]) -> R {
        let (s, id) = (format!("src:{n}"), format!("fnd:{n}"));
        h.put("Source", &s, source(n, "lab_study"))?;
        // A part of the body was found in people, and what a mushroom holds was measured on the mushroom.
        let (seen_in, field, studied) = match way {
            "part_of" => ("people", "who_was_studied", "healthy adults"),
            _ => ("the_thing_itself", "studied_in", "dried samples"),
        };
        let says = props! { "statement" => "One holds the other", "wording" => "linked_with", "direction" => way,
        "seen_in" => seen_in, "proposed_by" => ANA, "holds_for" => "not stated", field => studied };
        h.put("Finding", &id, says)?;
        h.link("FROM", ("Finding", &id), ("Source", &s), props! {})?;
        h.link("ABOUT", ("Finding", &id), (kind, ends[0]), props! {})?;
        h.link("ON", ("Finding", &id), (kind, ends[1]), props! {})
    }
    by(&d, ANA, |h| {
        h.put(
            "Substance",
            "sub:mushroom",
            props! { "name" => "a mushroom", "kind" => "whole_species" },
        )?;
        h.put(
            "Substance",
            "sub:compound",
            props! { "name" => "a compound", "kind" => "compound" },
        )?;
        for (id, size) in [
            ("bod:system", "system"),
            ("bod:organ", "organ"),
            ("bod:process", "process"),
        ] {
            h.put("BodyPart", id, props! { "name" => id, "size" => size })?;
        }
        shows(
            h,
            1,
            "contains",
            "Substance",
            ["sub:mushroom", "sub:compound"],
        )?;
        shows(h, 2, "part_of", "BodyPart", ["bod:organ", "bod:system"])?;
        shows(h, 3, "part_of", "BodyPart", ["bod:process", "bod:organ"])?;
        shows(h, 4, "part_of", "BodyPart", ["bod:system", "bod:process"])?;
        // One that names no source.
        let bare = props! { "statement" => "One holds the other", "wording" => "linked_with", "direction" => "contains",
        "seen_in" => "the_thing_itself", "proposed_by" => ANA, "holds_for" => "not stated" };
        h.put("Finding", "fnd:5", bare)?;
        h.link("ABOUT", ("Finding", "fnd:5"), ("Substance", "sub:mushroom"), props! {})?;
        h.link("ON", ("Finding", "fnd:5"), ("Substance", "sub:compound"), props! {})
    })
    .unwrap();
    let link = |link: &str, kind: &str, ends: [&str; 2], p: Properties| {
        by(&d, ANA, |h| {
            h.link(link, (kind, ends[0]), (kind, ends[1]), p)
        })
    };
    let contains = |ends: [&str; 2], p: Properties| link("CONTAINS", "Substance", ends, p);
    let pair = ["sub:mushroom", "sub:compound"];
    assert!(why(contains(pair, props! { "amount" => "a lot" })).contains("on nobody's word"));
    assert!(why(contains(pair, props! { "shown_by" => "fnd:99" })).contains("on nobody's word"));
    assert!(
        why(contains(pair, props! { "shown_by" => "fnd:2" })).contains("does not say `contains`")
    );
    let shown = props! { "shown_by" => "fnd:1", "amount" => "about 1 % of dry weight" };
    assert!(
        why(contains(["sub:compound", "sub:mushroom"], shown.clone())).contains("another pair")
    );
    contains(pair, shown).unwrap();
    assert!(why(contains(pair, props! { "shown_by" => "fnd:5" })).contains("fnd:5 has no source"));
    // The finding that shows it stays.
    assert!(
        why(by(&d, ANA, |h| h
            .batch
            .delete_record("Finding", "fnd:1")
            .map(drop)))
        .contains("is shown by it")
    );
    // What a thing is made of is neither for a claim nor against it, though it was seen in people.
    by(&d, BEN, |h| h.change("Finding", "fnd:2", yes(BEN))).unwrap();
    by(&d, ANA, |h| {
        let says = props! { "statement" => "The organ acts on the system", "direction" => "acts_on", "proposed_by" => ANA };
        h.put("Claim", "clm:m", says)?;
        h.link("ABOUT", ("Claim", "clm:m"), ("BodyPart", "bod:organ"), props! {})?;
        h.link("ON", ("Claim", "clm:m"), ("BodyPart", "bod:system"), props! {})?;
        h.link("RESTS_ON", ("Claim", "clm:m"), ("Finding", "fnd:2"), props! {})
    })
    .unwrap();
    assert!(told(&d, "Claim", "clm:m").contains("0 for, 0 against"));

    let part = |ends: [&str; 2], n: usize| {
        link(
            "PART_OF",
            "BodyPart",
            ends,
            props! { "shown_by" => format!("fnd:{n}") },
        )
    };
    part(["bod:organ", "bod:system"], 2).unwrap();
    part(["bod:process", "bod:organ"], 3).unwrap();
    assert!(why(part(["bod:system", "bod:process"], 4)).contains("holds bod:process already"));

    // It joins two things of one kind, and is no evidence for a claim.
    let odd = by(&d, ANA, |h| {
        let says = props! { "statement" => "Exercise holds a compound", "wording" => "linked_with", "direction" => "contains",
        "seen_in" => "the_thing_itself", "proposed_by" => ANA, "holds_for" => "not stated" };
        h.put("Finding", "fnd:9", says)?;
        h.link(
            "ABOUT",
            ("Finding", "fnd:9"),
            ("Factor", "fac:exercise"),
            props! {},
        )
    });
    assert!(why(odd).contains("joins two records of type Substance"));
}

/// An outcome names the part of the body it measures, or says that it measures no single part.
pub fn an_outcome_measures_a_part_or_says_it_measures_none<D: Holds>() {
    let d = D::new();
    things(&d);
    by(&d, ANA, |h| {
        h.put("BodyPart", "bod:circulation", props! { "name" => "circulation", "size" => "system" })?;
        let score = props! { "name" => "a questionnaire score", "better" => "lower", "no_single_part" => true };
        h.put("Outcome", "out:score", score)
    })
    .unwrap();
    let measures = |outcome: &str| {
        by(&d, ANA, |h| {
            h.link(
                "MEASURES",
                ("Outcome", outcome),
                ("BodyPart", "bod:circulation"),
                props! {},
            )
        })
    };
    assert!(why(measures("out:score")).contains("no single part"));
    measures("out:bp").unwrap();
    let none = by(&d, ANA, |h| {
        h.change("Outcome", "out:bp", props! { "no_single_part" => true })
    });
    assert!(why(none).contains("measures a part"));
}

/// How far a finding can be leaned on is said in one place, and the grade of a claim asks there too.
pub fn how_far_a_finding_can_be_leaned_on_is_said_in_one_place<D: Holds>() {
    let d = D::new();
    things(&d);
    let lab = props! { "statement" => "In cells", "wording" => "linked_with", "direction" => "acts_on",
    "seen_in" => "cells", "proposed_by" => ANA, "holds_for" => "not stated" };
    let confirm = |n: usize| {
        by(&d, BEN, |h| {
            h.change("Finding", &format!("fnd:{n}"), yes(BEN))
        })
        .unwrap()
    };
    trial(&d, 0, "std:a", "lowers");
    proposed(
        &d,
        1,
        "std:b",
        "randomized_trial",
        finding("changes", "lowers"),
    );
    proposed(&d, 2, "std:c", "randomized_trial", lab);
    confirm(2);
    proposed(
        &d,
        3,
        "std:d",
        "case_report",
        finding("safety_signal", "raises"),
    );
    confirm(3);
    trial(&d, 4, "std:e", "lowers");
    let fall = props! { "standing" => "retracted", "standing_reason" => "made-up data", "standing_date" => DAY,
    "standing_notice" => "10.1000/notice" };
    by(&d, ANA, |h| h.change("Source", "src:4", fall)).unwrap();
    proposed(
        &d,
        5,
        "std:f",
        "randomized_trial",
        finding("changes", "lowers"),
    );
    by(&d, BEN, |h| {
        h.change("Finding", "fnd:5", props! { "state" => "rejected" })
    })
    .unwrap();
    trial(&d, 6, "std:g", "lowers");
    by(&d, ANA, |h| {
        h.change("Source", "src:6", props! { "standing" => "not_checked" })
    })
    .unwrap();

    let record = |n: usize| {
        d.view()
            .record("Finding", &format!("fnd:{n}"))
            .unwrap()
            .unwrap()
    };
    let footing = |n: usize| Footing::of(&*d.view(), &record(n)).unwrap();
    // Confirmed, its source sound, discredited, and whether it counts toward a grade.
    let says = |n: usize| {
        let f = footing(n);
        (f.confirmed, f.sound, f.discredited, f.counts())
    };
    assert_eq!(says(0), (true, true, false, true));
    let whole = footing(0);
    assert_eq!(whole.source.as_deref(), Some("src:0"));
    assert_eq!(
        (
            whole.standing.as_str(),
            whole.state.as_str(),
            whole.seen_in.as_str()
        ),
        ("good", "accepted", "people")
    );
    // Nobody has confirmed it.
    assert_eq!(says(1), (false, true, false, false));
    // Seen in cells: confirmed and sound, and it counts toward no grade.
    assert_eq!(says(2), (true, true, false, false));
    assert_eq!(footing(2).seen_in, "cells");
    // A harm somebody noticed is a reason to look, and no measure.
    assert_eq!(says(3), (true, true, false, false));
    assert!(footing(3).safety_signal && !footing(0).safety_signal);
    // Its source was retracted; it was rejected; nobody looked its source up.
    assert_eq!(says(4), (true, false, true, false));
    assert_eq!(says(5), (false, true, true, false));
    assert_eq!(says(6), (true, false, false, false));
    // With no source it stands on nothing.
    let bare = Footing::with(&record(0), None);
    assert!(bare.source.is_none() && !bare.sound && !bare.counts() && bare.confirmed);
}

macro_rules! every_case {
    ($design:ty) => {
        cases::every_case!($design:
            the_hamburger_story_never_becomes_a_claim personal_details_are_refused a_write_names_its_person_and_agent
            what_a_finding_says_decides_its_side a_dispute_lowers_the_grade_and_is_told one_paper_and_one_study_count_once
            joined_studies_count_once_when_a_second_person_agrees evidence_is_not_deleted_from_under_a_claim
            one_person_cannot_be_two a_source_nobody_checked_says_so_and_does_not_count wording_and_review_are_held
            a_finding_is_about_what_the_claim_is_about only_the_abstract_read_caps_the_grade
            a_retracted_source_stays_and_its_claims_fall what_is_missing_fits_the_kind_of_study
            a_finding_says_whether_a_group_was_studied what_a_thing_is_made_of_is_shown_by_a_finding
            an_outcome_measures_a_part_or_says_it_measures_none
            how_far_a_finding_can_be_leaned_on_is_said_in_one_place);
    };
    ($design:ty: $($case:ident)*) => { $(#[test] fn $case() { cases::$case::<$design>(); })* };
}
pub(crate) use every_case;
