//! The cases, written once against `graph`'s contracts. `kinds` runs them on the stand-in design and `checks` on the
//! real one, so the stand-in cannot be kinder than what it stands in for.

use std::sync::Arc;

use graph::{Established, Expect, GraphError, Properties, Reader, Writer, WriterFacts, props};
use kinds::credited;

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

macro_rules! every_case {
    ($design:ty) => {
        cases::every_case!($design:
            the_hamburger_story_never_becomes_a_claim personal_details_are_refused a_write_names_its_person_and_agent
            what_a_finding_says_decides_its_side a_dispute_lowers_the_grade_and_is_told one_paper_and_one_study_count_once
            joined_studies_count_once_when_a_second_person_agrees evidence_is_not_deleted_from_under_a_claim
            one_person_cannot_be_two a_source_nobody_checked_says_so_and_does_not_count wording_and_review_are_held
            a_finding_is_about_what_the_claim_is_about only_the_abstract_read_caps_the_grade
            a_retracted_source_stays_and_its_claims_fall);
    };
    ($design:ty: $($case:ident)*) => { $(#[test] fn $case() { cases::$case::<$design>(); })* };
}
pub(crate) use every_case;
