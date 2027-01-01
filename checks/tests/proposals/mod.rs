//! What `propose_finding` must do, written once against `tools`' own contract. `tools` runs it on `graph`'s stand-in and
//! `checks` on the real one. The registers' answers are the ones `lookup` keeps, and nothing is asked over the web.

use std::cell::RefCell;

use graph::{
    Established, Expect, GraphError, Properties, Rule, Scope, Value, Writer, WriterFacts, props,
};
use kinds::credited;
use lookup::{Answer, Gets};
use tools::{Followed, How, Keeps, NotSaved, Proposed, Strength, follow, propose_finding};

pub trait Holds: Keeps {
    /// A new design under every rule of `kinds`, and one more.
    fn with(rule: Option<Rule>) -> Self;
    /// Whether a batch can be opened now, without waiting.
    fn is_free(&self) -> bool;
}

const ANA: &str = "c-0001";
const BEN: &str = "c-0002";
const DAY: &str = "2026-12-31";
const LATER: &str = "2027-01-31";
const THISTLE: &str = "10.1001/jama.2012.8265";
const RETRACTED: &str = "10.1021/am300292v";

macro_rules! kept {
    ($name:literal) => {
        include_str!(concat!("../../../crates/lookup/answers/", $name))
    };
}

fn by(person: &str) -> WriterFacts {
    WriterFacts {
        writes_for: Some(person.into()),
        established: Established::Gateway {
            name: "a test".into(),
            owners: vec![],
        },
        acting_agent: Some("claude".into()),
    }
}

/// The registers, answering from what is kept. `None` is one that is down.
struct Web<'d> {
    crossref: Option<(u16, String)>,
    /// What a search for the DOI gives, and then the summary.
    pubmed: Option<(String, String)>,
    asked: RefCell<Vec<String>>,
    /// Asked at each address: is the design free to write to?
    free: Option<&'d dyn Fn() -> bool>,
}
impl Gets for Web<'_> {
    fn get(&self, address: &str) -> Result<Answer, String> {
        self.asked.borrow_mut().push(address.into());
        assert!(
            self.free.is_none_or(|free| free()),
            "a batch is open while {address} is asked"
        );
        let pubmed = |search: bool| {
            self.pubmed
                .as_ref()
                .map(|p| (200, if search { p.0.clone() } else { p.1.clone() }))
        };
        let answer = if address.starts_with("https://api.crossref.org/works/") {
            self.crossref.clone()
        } else {
            pubmed(address.contains("/esearch.fcgi"))
        };
        answer
            .map(|(status, body)| Answer { status, body })
            .ok_or_else(|| "it could not be reached".into())
    }
}
fn web(crossref: &str, search: &str, summary: &str) -> Web<'static> {
    Web {
        crossref: Some((200, crossref.into())),
        pubmed: Some((search.into(), summary.into())),
        asked: RefCell::default(),
        free: None,
    }
}
fn thistle() -> Web<'static> {
    web(
        kept!("crossref-milk-thistle.json"),
        kept!("pubmed-search-milk-thistle.json"),
        kept!("pubmed-milk-thistle.json"),
    )
}
fn retracted() -> Web<'static> {
    web(
        kept!("crossref-retracted-2.json"),
        kept!("pubmed-search-retracted-2.json"),
        kept!("pubmed-retracted-2.json"),
    )
}
/// The milk thistle trial, as it would look with this notice against it.
fn thistle_with(kind: &str) -> Web<'static> {
    let doi = format!("\"DOI\": \"{THISTLE}\"");
    let notice = format!(
        r#"{doi}, "updated-by": [{{"DOI": "10.1000/notice", "type": "{kind}", "source": "publisher", "updated": {{"date-parts": [[2020, 5, 6]]}}}}]"#
    );
    let body = kept!("crossref-milk-thistle.json");
    assert!(body.contains(&doi));
    Web {
        crossref: Some((200, body.replacen(&doi, &notice, 1))),
        ..thistle()
    }
}

fn map(p: Properties) -> Value {
    Value::Map(p.into())
}
fn exercise() -> Value {
    map(props! { "type" => "Factor", "name" => "exercise" })
}
fn pressure() -> Value {
    map(props! { "type" => "Outcome", "name" => "systolic blood pressure", "better" => "lower" })
}
/// A whole call.
fn call(doi: &str) -> Properties {
    props! { "doi" => doi, "study_kind" => "randomized_trial", "read" => "full_text", "funder" => "a public body",
    "statement" => "Exercise and systolic blood pressure", "wording" => "changes", "direction" => "lowers",
    "seen_in" => "people", "holds_for" => "2008 to 2010", "who_was_studied" => "adults with high blood pressure",
    "sex_studied" => "both", "age_youngest" => 18i64, "age_oldest" => 75i64, "reported_apart" => "neither",
    "left_out" => "people with heart disease", "given_as" => "supervised training", "setting" => "a sports centre",
    "how_many" => 154i64, "exposure" => "150 minutes a week", "compared_with" => "no training",
    "duration" => "24 weeks", "other_explanations" => "randomized", "effect" => -5.0,
    "about" => exercise(), "on" => pressure() }
}
fn with(mut call: Properties, name: &str, value: impl Into<Value>) -> Properties {
    call.insert(name.into(), value.into());
    call
}
/// The same, about what the first call made.
fn again(call: Properties) -> Properties {
    let id = |id: &str| map(props! { "id" => id });
    with(
        with(call, "about", id("fac:exercise")),
        "on",
        id("out:systolic-blood-pressure"),
    )
}
fn propose(d: &impl Holds, call: &Properties, web: &Web) -> Result<Proposed, NotSaved> {
    propose_finding(call, DAY, web, d, &by(ANA))
}
fn count(d: &impl Holds) -> u64 {
    d.view().count_records(None).unwrap()
}
fn field(d: &impl Holds, kind: &str, id: &str, name: &str) -> String {
    let record = d
        .view()
        .record(kind, id)
        .unwrap()
        .unwrap_or_else(|| panic!("{id} is held"));
    record
        .properties
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .into()
}
fn standing(d: &impl Holds, doi: &str) -> String {
    field(d, "Source", &format!("src:{doi}"), "standing")
}
/// One write as any other tool would make it.
fn write(
    d: &impl Holds,
    person: &str,
    mut go: impl FnMut(&mut dyn Writer, &WriterFacts) -> Result<(), GraphError>,
) -> Result<(), GraphError> {
    let (facts, mut done) = (by(person), Ok(()));
    d.write(&facts, &mut |batch| {
        done = go(batch, &facts);
        done.is_ok()
    })?;
    done
}
/// A second person confirms it, and a claim that rests on it asks for a grade.
fn graded(d: &impl Holds, finding: &str) -> Result<(), GraphError> {
    write(d, BEN, |b, f| {
        let yes = props! { "state" => "accepted", "confirmed_by" => BEN, "confirmed_on" => DAY };
        b.change_record("Finding", finding, credited(yes, f), &[])
            .map(drop)
    })?;
    write(d, ANA, |b, f| {
        let says = props! { "statement" => "Exercise lowers blood pressure", "direction" => "lowers", "proposed_by" => ANA };
        b.put_record("Claim", "clm:a", credited(says, f), Expect::New)?;
        for (link, kind, to) in [
            ("ABOUT", "Factor", "fac:exercise"),
            ("ON", "Outcome", "out:systolic-blood-pressure"),
            ("RESTS_ON", "Finding", finding),
        ] {
            b.put_link(link, "Claim", "clm:a", kind, to, credited(props! {}, f))?;
        }
        Ok(())
    })?;
    write(d, BEN, |b, f| {
        let grade = props! { "grade" => "promising", "agreed_by" => BEN, "agreed_on" => DAY };
        b.change_record("Claim", "clm:a", credited(grade, f), &[])
            .map(drop)
    })
}

/// (1) and (2)
pub fn a_paper_nobody_holds_is_refused_and_one_nobody_could_ask_about_is_not_called_that<
    D: Holds,
>() {
    let d = D::with(None);
    let none = || web("", kept!("pubmed-search-none.json"), "");
    let nowhere = || Web {
        crossref: Some((404, kept!("crossref-none.txt").into())),
        ..none()
    };
    let invented = call("10.1000/not-a-real-doi-zzz");
    let refused = propose(&d, &invented, &nowhere()).unwrap_err();
    assert_eq!(
        refused,
        NotSaved::NoSuchPaper("the DOI 10.1000/not-a-real-doi-zzz".into())
    );

    // All down, and one down while the other does not hold it.
    for web in [
        Web {
            crossref: None,
            pubmed: None,
            ..none()
        },
        Web {
            pubmed: None,
            ..nowhere()
        },
        Web {
            crossref: None,
            ..none()
        },
    ] {
        let refused = propose(&d, &invented, &web).unwrap_err();
        assert!(matches!(refused, NotSaved::CouldNotAsk(_)), "{refused:?}");
        let words = refused.to_string();
        assert!(
            words.contains("does not mean that it does not exist")
                && words.contains("Nothing was saved"),
            "{words}"
        );
    }
    assert_eq!(count(&d), 0);
}

/// (3)
pub fn a_retracted_paper_is_saved_as_that_and_raises_no_grade<D: Holds>() {
    let d = D::with(None);
    let done = propose(&d, &call(RETRACTED), &retracted()).unwrap();
    assert_eq!(done.standing, "retracted");
    assert!(
        done.notices.contains(
            &"Retraction Watch: retraction, 2019-07-26, 10.1021/acsami.9b11759".to_string()
        ),
        "{:?}",
        done.notices
    );
    let source = format!("src:{RETRACTED}");
    let kept = |name: &str| field(&d, "Source", &source, name);
    assert_eq!(
        (kept("standing_notice"), kept("standing_date")),
        ("10.1021/acsami.9b11759".into(), "2019-08-07".into())
    );
    assert!(kept("standing_reason").contains("PubMed: Retraction in"));
    assert!(
        graded(&d, &done.finding)
            .unwrap_err()
            .to_string()
            .contains("not earned")
    );
}

/// (4)
pub fn a_sound_paper_reads_good_with_the_day_and_the_lists_and_can_earn_a_grade<D: Holds>() {
    let d = D::with(None);
    let done = propose(&d, &call(THISTLE), &thistle()).unwrap();
    let lists = ["Crossref with Retraction Watch", "PubMed"];
    assert_eq!((done.standing.as_str(), done.day.as_str()), ("good", DAY));
    assert_eq!(done.looked_in, lists);
    assert!(
        done.notices.is_empty() && done.not_reached.is_empty() && done.missing.is_empty(),
        "{done:?}"
    );
    let made = [
        "fac:exercise",
        "out:systolic-blood-pressure",
        &format!("src:{THISTLE}"),
        &format!("std:{THISTLE}"),
        &done.finding,
    ];
    assert_eq!(done.made, made);
    let kept = |name: &str| field(&d, "Source", made[2], name);
    assert_eq!(
        (kept("checked_on"), kept("checked_against")),
        (DAY.into(), lists.join("; "))
    );
    assert_eq!(
        (kept("doi"), kept("pubmed_id")),
        (THISTLE.into(), "22797645".into())
    );
    // From the register, not from the call.
    assert!(kept("title").starts_with("Effect of Silymarin"));
    let year = d
        .view()
        .record("Source", made[2])
        .unwrap()
        .unwrap()
        .properties["year"]
        .clone();
    assert_eq!(year, Value::Int(2012));
    let found = |name: &str| field(&d, "Finding", &done.finding, name);
    assert_eq!(
        (found("state"), found("proposed_by")),
        ("unreviewed".into(), ANA.into())
    );
    graded(&d, &done.finding).unwrap();

    // What it does not say is told.
    let mut thin = again(with(call(RETRACTED), "read", "abstract_only"));
    thin.remove("duration");
    assert_eq!(
        propose(&d, &thin, &retracted()).unwrap().missing,
        ["duration", "full_text"]
    );
}

/// (5)
pub fn a_list_that_could_not_be_asked_leaves_it_not_checked<D: Holds>() {
    let d = D::with(None);
    let half = |web: Web<'static>| Web {
        pubmed: None,
        ..web
    };
    let done = propose(&d, &call(THISTLE), &half(thistle())).unwrap();
    assert_eq!(
        (done.standing.as_str(), done.not_reached),
        (
            "not_checked",
            vec!["PubMed: it could not be reached".to_string()]
        )
    );
    // A correction would count toward a grade, so it waits as well. A retraction stands on one list's word.
    let worse = D::with(None);
    assert_eq!(
        propose(&worse, &call(THISTLE), &half(thistle_with("correction")))
            .unwrap()
            .standing,
        "not_checked"
    );
    assert_eq!(
        propose(&worse, &again(call(RETRACTED)), &half(retracted()))
            .unwrap()
            .standing,
        "retracted"
    );
    // Asked again when all answer, it is filled in, and the old reason goes.
    propose(&d, &again(call(THISTLE)), &thistle()).unwrap();
    assert_eq!(standing(&d, THISTLE), "good");
    assert_eq!(
        field(&d, "Source", &format!("src:{THISTLE}"), "standing_reason"),
        ""
    );
    // And one more bad day takes nothing back.
    propose(&d, &again(call(THISTLE)), &half(thistle())).unwrap();
    assert_eq!(standing(&d, THISTLE), "good");
}

/// (6)
pub fn what_is_not_the_callers_to_say_is_refused_before_anybody_is_asked<D: Holds>() {
    let d = D::with(None);
    let refused = |call: &Properties| {
        let web = thistle();
        let why = propose(&d, call, &web).unwrap_err().to_string();
        assert!(web.asked.borrow().is_empty(), "{why}");
        why
    };
    for name in [
        "title",
        "year",
        "standing",
        "standing_reason",
        "checked_on",
        "proposed_by",
        "confirmed_by",
        "by",
        "state",
    ] {
        assert!(
            refused(&with(call(THISTLE), name, "good")).contains("not yours to give"),
            "{name}"
        );
    }
    assert!(refused(&with(call(THISTLE), "patient", "x")).contains("no field `patient`"));
    assert!(refused(&with(call(THISTLE), "pubmed_id", "22797645")).contains("one of the two"));
    assert!(refused(&call("a story")).contains("is not a DOI"));
    for name in [
        "statement",
        "wording",
        "direction",
        "seen_in",
        "holds_for",
        "study_kind",
        "read",
        "about",
        "on",
    ] {
        let mut less = call(THISTLE);
        less.remove(name);
        assert!(
            refused(&less).contains(&format!("needs `{name}`")),
            "{name}"
        );
        assert!(
            refused(&with(less, name, " ")).contains(&format!("needs `{name}`")),
            "{name}"
        );
    }
    for (field, given, says) in [
        ("about", pressure(), "is a Substance, Factor, BodyPart"),
        (
            "about",
            map(props! { "id" => "fac:none" }),
            "nothing has that id",
        ),
        (
            "about",
            map(props! { "id" => "fac:none", "name" => "x" }),
            "nothing else",
        ),
        (
            "about",
            map(props! { "type" => "Factor", "name" => "x", "by" => BEN }),
            "the sign-in",
        ),
        (
            "about",
            map(props! { "type" => "Factor" }),
            "needs a `name`",
        ),
        (
            "about",
            map(props! { "type" => "Factor", "name" => "?!" }),
            "with letters",
        ),
        ("on", exercise(), "are both fac:exercise"),
        ("on", "blood pressure".into(), "a `type` and a `name`"),
    ] {
        let why = refused(&with(call(THISTLE), field, given));
        assert!(why.contains(says), "{why}");
    }
    let nobody = propose_finding(
        &call(THISTLE),
        DAY,
        &thistle(),
        &d,
        &WriterFacts::nobody("a test"),
    );
    assert!(
        nobody
            .unwrap_err()
            .to_string()
            .contains("Nobody is signed in")
    );
    // The rules of `kinds` hold what a tool writes, as anything else.
    let personal = propose(
        &d,
        &with(call(THISTLE), "statement", "My mom takes turmeric"),
        &thistle(),
    );
    assert!(matches!(personal, Err(NotSaved::Refused(_))));
    assert_eq!(count(&d), 0);
}

/// (7)
pub fn the_same_paper_twice_is_one_source_and_two_findings<D: Holds>() {
    let d = D::with(None);
    let first = propose(&d, &call(THISTLE), &thistle()).unwrap();
    let mut by_id = again(with(call(THISTLE), "pubmed_id", "22797645"));
    by_id.remove("doi");
    let second = propose(&d, &by_id, &thistle()).unwrap();
    assert_ne!(first.finding, second.finding);
    assert_eq!(second.made, [second.finding.as_str()]);
    assert_eq!(second.used, first.made[..4]);
    for (kind, many) in [("Source", 1), ("Study", 1), ("Finding", 2)] {
        assert_eq!(d.view().count_records(Some(kind)).unwrap(), many, "{kind}");
    }
    // What somebody else said the paper is does not change in passing.
    let other = propose(&d, &with(by_id, "study_kind", "cohort"), &thistle()).unwrap_err();
    assert!(other.to_string().contains("held as `randomized_trial`"));
}

pub fn two_papers_with_one_registry_number_are_one_study<D: Holds>() {
    let d = D::with(None);
    let number = |call| with(call, "registration", "NCT00000000");
    propose(&d, &number(call(THISTLE)), &thistle()).unwrap();
    let second = propose(&d, &number(again(call(RETRACTED))), &retracted()).unwrap();
    assert!(
        second.used.contains(&"std:nct00000000".to_string()),
        "{second:?}"
    );
    assert_eq!(d.view().count_records(Some("Study")).unwrap(), 1);
    let other = with(again(call(THISTLE)), "registration", "NCT99999999");
    assert!(
        propose(&d, &other, &thistle())
            .unwrap_err()
            .to_string()
            .contains("does not have that `registration`")
    );
}

/// (8)
pub fn a_name_already_held_is_offered<D: Holds>() {
    let d = D::with(None);
    propose(&d, &call(THISTLE), &thistle()).unwrap();
    let before = count(&d);
    let named = |more: Properties| {
        let mut thing = props! { "type" => "Factor", "name" => " EXERCISE " };
        thing.extend(more);
        with(again(call(RETRACTED)), "about", map(thing))
    };
    let web = retracted();
    let NotSaved::NameHeld { ids, .. } = propose(&d, &named(props! {}), &web).unwrap_err() else {
        panic!("it is offered")
    };
    assert_eq!((ids, count(&d)), (vec!["fac:exercise".to_string()], before));
    assert!(web.asked.borrow().is_empty());
    // Said to be another thing, it is made beside the first.
    let other = Value::List(vec!["fac:exercise".into()]);
    let done = propose(
        &d,
        &named([("different_from".to_string(), other)].into()),
        &web,
    )
    .unwrap();
    assert!(
        done.made.contains(&"fac:exercise-2".to_string()),
        "{done:?}"
    );
}

/// (9)
pub fn a_refusal_at_the_last_step_leaves_nothing<D: Holds>() {
    let last = Rule::before_link_put("the last write", Scope::of("ON"), |_, _| {
        Err(GraphError::refused("not today"))
    });
    let d = D::with(Some(last));
    assert_eq!(
        propose(&d, &call(THISTLE), &thistle()),
        Err(NotSaved::Refused(GraphError::refused("not today")))
    );
    assert_eq!(count(&d), 0);
}

/// (10) and (11)
pub fn only_the_number_is_asked_and_no_batch_is_open_meanwhile<D: Holds>() {
    let d = D::with(None);
    let free = || d.is_free();
    let web = Web {
        free: Some(&free),
        ..thistle()
    };
    propose(&d, &call(THISTLE), &web).unwrap();
    let number = "10.1001%2Fjama.2012.8265";
    let ncbi = "https://eutils.ncbi.nlm.nih.gov/entrez/eutils";
    let expected = [
        format!("https://api.crossref.org/works/{number}"),
        format!("{ncbi}/esearch.fcgi?db=pubmed&retmode=json&term={number}%5Bdoi%5D"),
        format!("{ncbi}/esummary.fcgi?db=pubmed&retmode=json&id=22797645"),
    ];
    assert_eq!(*web.asked.borrow(), expected);
}

/// (12)
pub fn a_newer_version_does_not_count_against_a_paper_and_is_named<D: Holds>() {
    let d = D::with(None);
    let web = web(
        kept!("crossref-updated.json"),
        kept!("pubmed-search-updated.json"),
        kept!("pubmed-updated.json"),
    );
    let review = with(
        call("10.1002/14651858.cd003620.pub2"),
        "study_kind",
        "systematic_review",
    );
    let done = propose(&d, &review, &web).unwrap();
    assert_eq!(done.standing, "good");
    assert!(
        done.notices
            .iter()
            .all(|n| n.contains("10.1002/14651858.cd003620.pub3"))
            && done.notices.len() == 2,
        "{:?}",
        done.notices
    );
}

/// (13), and the kinds nobody knows.
pub fn a_paper_taken_back_by_another_name_is_questioned<D: Holds>() {
    for (kind, standing, earns) in [
        ("withdrawal", "questioned", false),
        ("removal", "questioned", false),
        ("partial_retraction", "questioned", false),
        ("expression_of_concern", "questioned", false),
        ("something_new", "not_checked", false),
        ("correction", "corrected", true),
    ] {
        let d = D::with(None);
        let done = propose(&d, &call(THISTLE), &thistle_with(kind)).unwrap();
        assert_eq!(
            (done.standing.as_str(), &done.notices),
            (
                standing,
                &vec![format!("the publisher: {kind}, 2020-05-06, 10.1000/notice")]
            )
        );
        assert_eq!(graded(&d, &done.finding).is_ok(), earns, "{kind}");
    }
}

/// PubMed can mark a paper retracted and name no notice.
pub fn a_retraction_with_no_notice_or_no_day_named_is_kept_all_the_same<D: Holds>() {
    let d = D::with(None);
    let marked = kept!("pubmed-milk-thistle.json").replacen(
        "\"Randomized Controlled Trial\"",
        "\"Retracted Publication\"",
        1,
    );
    let web = Web {
        pubmed: Some((kept!("pubmed-search-milk-thistle.json").into(), marked)),
        ..thistle()
    };
    assert_eq!(
        propose(&d, &call(THISTLE), &web).unwrap().standing,
        "retracted"
    );
    let kept = |name: &str| field(&d, "Source", &format!("src:{THISTLE}"), name);
    assert_eq!(
        (kept("standing_notice"), kept("standing_date")),
        (
            "https://pubmed.ncbi.nlm.nih.gov/22797645/".into(),
            DAY.into()
        )
    );

    // Or give a year alone, which is no day.
    let d = D::with(None);
    let year = thistle_with("retraction");
    let (status, body) = year.crossref.clone().unwrap();
    let web = Web {
        crossref: Some((status, body.replace("[2020, 5, 6]", "[2020]"))),
        ..year
    };
    assert_eq!(
        propose(&d, &call(THISTLE), &web).unwrap().standing,
        "retracted"
    );
    let kept = |name: &str| field(&d, "Source", &format!("src:{THISTLE}"), name);
    assert_eq!(kept("standing_date"), DAY);
    assert_eq!(
        kept("standing_reason"),
        "the publisher: retraction, 2020, 10.1000/notice"
    );
}

/// A later look makes a standing worse, and its claims fall. It lifts none that a person has to judge.
pub fn a_later_look_moves_a_standing_one_way<D: Holds>() {
    let d = D::with(None);
    let done = propose(&d, &call(THISTLE), &thistle()).unwrap();
    graded(&d, &done.finding).unwrap();
    let look = |web: &Web| {
        propose_finding(&again(call(THISTLE)), LATER, web, &d, &by(BEN)).unwrap();
        standing(&d, THISTLE)
    };
    let source = format!("src:{THISTLE}");
    assert_eq!(look(&thistle()), "good");
    assert_eq!(field(&d, "Source", &source, "checked_on"), LATER);
    assert_eq!(look(&thistle_with("retraction")), "retracted");
    assert_eq!(field(&d, "Claim", "clm:a", "grade"), "untested");
    assert_eq!(look(&thistle()), "retracted");
    write(&d, BEN, |b, f| {
        let set =
            props! { "standing" => "reinstated", "standing_reason" => "the journal took it back" };
        b.change_record("Source", &source, credited(set, f), &[])
            .map(drop)
    })
    .unwrap();
    assert_eq!(look(&thistle_with("retraction")), "reinstated");
}

fn id(id: &str) -> Value {
    map(props! { "id" => id })
}
/// A measurement made on the thing itself: what a mushroom holds.
fn measured(doi: &str) -> Properties {
    props! { "doi" => doi, "study_kind" => "lab_study", "read" => "full_text", "funder" => "a public body",
    "statement" => "Dried caps held the compound", "wording" => "linked_with", "direction" => "contains",
    "seen_in" => "the_thing_itself", "holds_for" => "not stated", "studied_in" => "dried caps",
    "amount" => "about 1 % of dry weight",
    "about" => map(props! { "type" => "Substance", "name" => "a mushroom", "kind" => "whole_species" }),
    "on" => map(props! { "type" => "Substance", "name" => "a compound", "kind" => "compound" }) }
}
/// That one part of the body is part of another, as a paper shows it.
fn nested(doi: &str, part: Value, whole: Value) -> Properties {
    props! { "doi" => doi, "study_kind" => "other_trial", "read" => "full_text", "funder" => "a public body",
    "statement" => "The one was found in the other", "wording" => "linked_with", "direction" => "part_of",
    "seen_in" => "people", "holds_for" => "not stated", "who_was_studied" => "healthy adults",
    "about" => part, "on" => whole }
}
fn part(name: &str, size: &str) -> Value {
    map(props! { "type" => "BodyPart", "name" => name, "size" => size })
}

/// Build 2 (a): what a thing contains is a finding with its source, and the link names it.
pub fn what_a_thing_contains_is_saved_as_a_finding_with_its_link<D: Holds>() {
    let d = D::with(None);
    let web = thistle();
    let refused = |call: Properties| propose(&d, &call, &web).unwrap_err().to_string();
    assert!(
        refused(with(call(THISTLE), "amount", "a lot"))
            .contains("goes with the `direction` `contains`")
    );
    assert!(
        refused(with(measured(THISTLE), "about", exercise()))
            .contains("has a Substance under `about` and under `on`")
    );
    assert!(web.asked.borrow().is_empty());

    let done = propose(&d, &measured(THISTLE), &web).unwrap();
    let ends = ["sub:a-mushroom", "sub:a-compound"];
    assert_eq!(done.linked, [format!("{} CONTAINS {}", ends[0], ends[1])]);
    assert!(done.missing.is_empty(), "{done:?}");
    let shown = || {
        let link = d
            .view()
            .link("CONTAINS", ends[0], ends[1])
            .unwrap()
            .unwrap();
        let text = |name: &str| link.properties[name].as_str().unwrap().to_string();
        (text("shown_by"), text("amount"))
    };
    assert_eq!(
        shown(),
        (done.finding.clone(), "about 1 % of dry weight".into())
    );

    // A second paper on the same two is a second finding, and the link stays as it was.
    let second = with(
        with(measured(RETRACTED), "about", id(ends[0])),
        "on",
        id(ends[1]),
    );
    let before = count(&d);
    let why = propose(&d, &second, &retracted()).unwrap_err().to_string();
    assert!(why.contains("is held already, with the amount"), "{why}");
    assert_eq!(count(&d), before);
    let mut second = second;
    second.remove("amount");
    let again = propose(&d, &second, &retracted()).unwrap();
    assert!(
        again.linked.is_empty() && again.finding != done.finding,
        "{again:?}"
    );
    assert_eq!(shown().0, done.finding);
}

/// Build 2 (b): parts of the body are nested, each step with its source, and never in a ring.
pub fn parts_of_the_body_are_nested_with_a_source_and_never_in_a_ring<D: Holds>() {
    let d = D::with(None);
    let call = nested(
        THISTLE,
        part("liver", "organ"),
        part("digestive system", "system"),
    );
    let done = propose(&d, &call, &thistle()).unwrap();
    assert_eq!(done.linked, ["bod:liver PART_OF bod:digestive-system"]);
    assert!(done.missing.is_empty(), "{done:?}");
    // What an organ does is a process inside it.
    let call = nested(RETRACTED, part("making bile", "process"), id("bod:liver"));
    let done = propose(&d, &call, &retracted()).unwrap();
    assert_eq!(done.linked, ["bod:making-bile PART_OF bod:liver"]);
    assert_eq!(done.made[0], "bod:making-bile");

    let before = count(&d);
    let ring = nested(THISTLE, id("bod:digestive-system"), id("bod:making-bile"));
    let why = propose(&d, &ring, &thistle()).unwrap_err().to_string();
    assert!(
        why.contains("holds bod:making-bile already") && why.contains("Nothing was saved"),
        "{why}"
    );
    assert_eq!(count(&d), before);
    assert!(
        d.view()
            .link("PART_OF", "bod:digestive-system", "bod:making-bile")
            .unwrap()
            .is_none()
    );
}

/// Build 2 (c): an outcome names the part of the body it measures, or says that it measures none.
pub fn an_outcome_names_the_part_it_measures<D: Holds>() {
    let d = D::with(None);
    let outcome = |more: Properties| {
        let mut on = props! { "type" => "Outcome", "name" => "systolic blood pressure", "better" => "lower" };
        on.extend(more);
        map(on)
    };
    let web = thistle();
    let refused = |field: &str, thing: Value| {
        let why = propose(&d, &with(call(THISTLE), field, thing), &web)
            .unwrap_err()
            .to_string();
        assert!(web.asked.borrow().is_empty(), "{why}");
        why
    };
    let circulation = || part("circulation", "system");
    let both = props! { "measures" => circulation(), "no_single_part" => true };
    assert!(refused("on", outcome(both)).contains("one or the other"));
    let factor = props! { "type" => "Factor", "name" => "exercise", "measures" => circulation() };
    assert!(refused("about", map(factor)).contains("said of an Outcome"));
    assert!(
        refused("on", outcome(props! { "measures" => exercise() }))
            .contains("`on.measures` is a BodyPart")
    );

    let whole = with(
        call(THISTLE),
        "on",
        outcome(props! { "measures" => circulation() }),
    );
    let done = propose(&d, &whole, &web).unwrap();
    assert_eq!(
        done.linked,
        ["out:systolic-blood-pressure MEASURES bod:circulation"]
    );
    assert_eq!(
        done.made[..3],
        [
            "fac:exercise",
            "bod:circulation",
            "out:systolic-blood-pressure"
        ]
    );

    // A part named twice in one call is made once.
    let rate = props! { "type" => "Outcome", "name" => "heart rate", "better" => "depends", "measures" => part("heart", "organ") };
    let twice = with(
        with(call(RETRACTED), "about", part("heart", "organ")),
        "on",
        map(rate),
    );
    let done = propose(&d, &twice, &retracted()).unwrap();
    assert_eq!(done.made[..2], ["bod:heart", "out:heart-rate"]);
    assert_eq!(done.linked, ["out:heart-rate MEASURES bod:heart"]);

    // A score on a questionnaire measures no single part, and says so. The part is held by now, and is used.
    let score = props! { "type" => "Outcome", "name" => "a questionnaire score", "better" => "lower", "no_single_part" => true };
    let done = propose(
        &d,
        &with(again(call(RETRACTED)), "on", map(score)),
        &retracted(),
    )
    .unwrap();
    assert!(done.linked.is_empty(), "{done:?}");
    let kept = d
        .view()
        .record("Outcome", "out:a-questionnaire-score")
        .unwrap()
        .unwrap();
    assert_eq!(kept.properties["no_single_part"], Value::Bool(true));
}

/// Build 2 (d): a finding says who or what was studied in the fields of its kind of study.
pub fn a_finding_says_who_was_studied_in_the_fields_of_its_kind<D: Holds>() {
    let d = D::with(None);
    let mut lab = call(THISTLE);
    for people in [
        "who_was_studied",
        "sex_studied",
        "age_youngest",
        "age_oldest",
        "reported_apart",
        "left_out",
        "given_as",
        "setting",
        "how_many",
        "compared_with",
        "duration",
        "other_explanations",
        "effect",
    ] {
        lab.remove(people);
    }
    lab.extend(
        props! { "study_kind" => "lab_study", "wording" => "linked_with", "seen_in" => "cells" },
    );
    // A laboratory study is asked which cells, and not how many people.
    assert_eq!(
        propose(&d, &lab, &thistle()).unwrap().missing,
        ["studied_in"]
    );
    let lab = again(with(lab, "studied_in", "human liver cells"));
    assert!(propose(&d, &lab, &thistle()).unwrap().missing.is_empty());
    let before = count(&d);
    let why = propose(&d, &with(lab, "sex_studied", "men"), &thistle())
        .unwrap_err()
        .to_string();
    assert!(
        why.contains("is said of people") && why.contains("Nothing was saved"),
        "{why}"
    );
    assert_eq!(count(&d), before);

    let mut thin = again(call(RETRACTED));
    for said in ["sex_studied", "age_youngest", "age_oldest", "setting"] {
        thin.remove(said);
    }
    let done = propose(&d, &thin, &retracted()).unwrap();
    assert_eq!(done.missing, ["sex_studied", "ages", "setting"]);
    let said = with(with(thin, "sex_studied", "men"), "ages_not_stated", true);
    let done = propose(&d, &said, &retracted()).unwrap();
    assert_eq!(done.missing, ["setting"]);
    let kept = d.view().record("Finding", &done.finding).unwrap().unwrap();
    assert_eq!(
        kinds::studied(&kept, Some("men"), None),
        kinds::Studied::Yes
    );
    assert_eq!(
        kinds::studied(&kept, Some("women"), None),
        kinds::Studied::No
    );
    assert_eq!(
        kinds::studied(&kept, Some("men"), Some(45)),
        kinds::Studied::NotSaid
    );
}

/// A mushroom that holds a compound, and what is held about the compound: it lowers blood pressure in people, acts on
/// an enzyme in cells, and has no effect on the liver. The enzyme is part of the liver, and a retracted paper says the
/// liver changes a marker. The ids of the findings, in that order after the first, which is what the mushroom holds.
fn followed_things(d: &impl Holds) -> Vec<String> {
    let lab = |call: Properties, about: &str, on: Value| {
        let call = with(with(call, "about", id(about)), "on", on);
        with(call, "study_kind", "lab_study")
    };
    let pressure = props! { "type" => "Outcome", "name" => "systolic blood pressure", "better" => "lower",
    "measures" => part("circulation", "system") };
    let in_cells = props! { "doi" => THISTLE, "read" => "full_text", "funder" => "a public body",
    "statement" => "The compound and an enzyme", "wording" => "linked_with", "direction" => "acts_on",
    "seen_in" => "cells", "holds_for" => "not stated", "studied_in" => "human liver cells", "exposure" => "added in the laboratory" };
    let marker = props! { "type" => "Outcome", "name" => "a liver marker", "better" => "lower", "no_single_part" => true };
    let compound = "sub:a-compound";
    let calls = [
        (measured(THISTLE), thistle()),
        (lab(call(THISTLE), compound, map(pressure)), thistle()),
        (
            lab(in_cells, compound, part("an enzyme", "molecule")),
            thistle(),
        ),
        (
            lab(
                nested(THISTLE, id("bod:an-enzyme"), part("liver", "organ")),
                "bod:an-enzyme",
                part("liver", "organ"),
            ),
            thistle(),
        ),
        (
            with(
                with(call(RETRACTED), "about", id("bod:liver")),
                "on",
                map(marker),
            ),
            retracted(),
        ),
        (
            with(
                lab(call(THISTLE), compound, id("bod:liver")),
                "direction",
                "no_effect",
            ),
            thistle(),
        ),
    ];
    let done = calls
        .iter()
        .map(|(call, web)| propose(d, call, web).unwrap().finding);
    done.collect()
}
fn asked(d: &impl Holds, ask: Properties) -> Followed {
    follow(&ask, &*d.view()).unwrap()
}
/// A path as the ids it passes, and the strength of each step.
fn passes(path: &tools::Path) -> (Vec<&str>, Vec<Strength>) {
    let ids = path.steps.iter().map(|s| s.to.as_str()).collect();
    (ids, path.steps.iter().map(|s| s.strength).collect())
}

/// Build 3 (a): what follows from a thing is shown step by step, and each path names its weakest step.
pub fn a_path_is_followed_step_by_step_and_names_its_weakest_step<D: Holds>() {
    use Strength::{Cells, Confirmed, Discredited, NoSource, Unconfirmed};
    let d = D::with(None);
    let findings = followed_things(&d);
    let (records, commit) = (count(&d), d.view().commit_number());
    let from = "sub:a-mushroom";
    let all = asked(&d, props! { "from" => from });
    assert!(!all.cut_short && all.for_group.is_none(), "{all:?}");
    // The answer says which rules made it, at what moment, and where it looked.
    let looked = &all.looked;
    assert_eq!(
        (looked.rules.as_str(), looked.read_at),
        ("follow-1, footing-1", commit)
    );
    assert_eq!((looked.along.len(), looked.steps), (4, 6));
    // Six findings stand on the paths, and one of them comes from a retracted paper.
    assert_eq!((looked.findings, looked.from_doubted_sources), (6, 1));
    let doubted = "1 of the 6 finding(s) on these paths come from a source that is retracted";
    assert!(all.told.join(" ").contains(doubted), "{:?}", all.told);
    let [by_enzyme, to_liver, to_pressure] = &all.paths[..] else {
        panic!("three paths: {all:?}")
    };
    // Through the enzyme, seen in cells, to what a retracted paper says of the liver.
    let through = [
        "sub:a-compound",
        "bod:an-enzyme",
        "bod:liver",
        "out:a-liver-marker",
    ];
    assert_eq!(
        passes(by_enzyme),
        (
            through.to_vec(),
            vec![Unconfirmed, Cells, Unconfirmed, Discredited]
        )
    );
    assert_eq!(by_enzyme.weakest, 3);
    let hows: Vec<How> = by_enzyme.steps.iter().map(|s| s.how).collect();
    assert_eq!(hows, [How::Contains, How::Acts, How::PartOf, How::Acts]);
    let last = &by_enzyme.steps[3].shown[0];
    assert_eq!(
        (last.finding.as_str(), last.standing.as_str()),
        (findings[4].as_str(), "retracted")
    );
    assert_eq!(last.source, format!("src:{RETRACTED}"));
    // A finding of no effect ends its path: what the liver does is not hung on it.
    assert_eq!(
        passes(to_liver),
        (
            vec!["sub:a-compound", "bod:liver"],
            vec![Unconfirmed, Unconfirmed]
        )
    );
    assert_eq!(
        (
            to_liver.steps[1].shown[0].direction.as_str(),
            to_liver.weakest
        ),
        ("no_effect", 0)
    );
    // What an outcome measures has no source, and is the weakest step.
    let measured = [
        "sub:a-compound",
        "out:systolic-blood-pressure",
        "bod:circulation",
    ];
    assert_eq!(
        passes(to_pressure),
        (measured.to_vec(), vec![Unconfirmed, Unconfirmed, NoSource])
    );
    assert_eq!(
        (to_pressure.steps[2].how, to_pressure.weakest),
        (How::Measures, 2)
    );
    assert!(to_pressure.steps[2].shown.is_empty());
    let given = &to_pressure.steps[1].shown[0].given;
    assert_eq!(
        given,
        "150 minutes a week; supervised training; a sports centre"
    );

    // It was the compound that was studied, and not the mushroom.
    let told = all.told.join(" ");
    assert!(
        told.contains("a lead and never a finding") && told.contains("No amount is worked out"),
        "{told}"
    );
    assert!(
        told.contains(
            "was studied on a compound, which a mushroom contains, and not on a mushroom itself"
        ),
        "{told}"
    );
    assert!(
        told.contains("is recorded as: about 1 % of dry weight"),
        "{told}"
    );
    let direct = asked(&d, props! { "from" => "sub:a-compound" });
    assert!(
        direct.paths.len() == 3 && !direct.told.join(" ").contains("not what was studied"),
        "{direct:?}"
    );

    // Nothing was written by any of it.
    assert_eq!((count(&d), d.view().commit_number()), (records, commit));

    // Once a second person confirms a finding, its step is stronger.
    write(&d, BEN, |b, f| {
        let yes = props! { "state" => "accepted", "confirmed_by" => BEN, "confirmed_on" => DAY };
        b.change_record("Finding", &findings[1], credited(yes, f), &[])
            .map(drop)
    })
    .unwrap();
    let again = asked(&d, props! { "from" => from });
    assert_eq!(
        passes(&again.paths[2]).1,
        [Unconfirmed, Confirmed, NoSource]
    );
    assert!(
        again.looked.read_at > commit,
        "a later write is a later moment"
    );

    // A path can be cut short, and says so.
    let short = asked(&d, props! { "from" => from, "steps" => 1i64 });
    assert!(
        short.cut_short && short.told.join(" ").contains("more paths"),
        "{short:?}"
    );
    assert_eq!(
        short
            .paths
            .iter()
            .map(|p| p.steps.len())
            .collect::<Vec<_>>(),
        [1]
    );
    let nothing = asked(&d, props! { "from" => "bod:circulation" });
    assert!(
        nothing.paths.is_empty() && nothing.told.join(" ").contains("Nothing recorded follows"),
        "{nothing:?}"
    );
    // An answer from absence says where it looked, and that it is no proof of nothing.
    let told = nothing.told.join(" ");
    let where_it_looked = "It looked along CONTAINS, PART_OF, MEASURES, a finding's ABOUT and ON, up to 6 step(s), in what was held at write";
    assert!(
        told.contains(where_it_looked) && told.contains("not that it does nothing"),
        "{told}"
    );
    assert_eq!(
        (nothing.looked.findings, nothing.looked.from_doubted_sources),
        (0, 0)
    );
    assert!(
        !told.contains("come from a source"),
        "nothing extra is said while there is nothing to say"
    );
    assert_eq!((short.looked.steps, short.looked.findings), (1, 1));
    // With nothing shown past the compound, nothing is said of what was studied on it.
    assert!(!short.told.join(" ").contains("not what was studied"));
}

/// Build 3 (b): asked for a group, it says which findings studied it, and a finding counts only where it did.
pub fn an_answer_for_a_group_says_which_findings_studied_it<D: Holds>() {
    use Strength::{Cells, OtherPeople, Unconfirmed};
    let d = D::with(None);
    let findings = followed_things(&d);
    let (records, commit) = (count(&d), d.view().commit_number());
    let men = |age: i64| {
        asked(
            &d,
            props! { "from" => "sub:a-mushroom", "sex" => "men", "age" => age },
        )
    };
    // Men and women of 18 to 75 were studied.
    let of_45 = men(45);
    let by = of_45.for_group.as_ref().unwrap();
    assert_eq!(by.group, "men of about 45");
    assert_eq!(
        by.studied,
        [
            findings[4].clone(),
            findings[5].clone(),
            findings[1].clone()
        ],
        "in the order the paths pass them"
    );
    assert_eq!(by.did_not, [findings[0].clone(), findings[2].clone()]);
    assert_eq!(by.do_not_say, [findings[3].clone()]);
    assert!(of_45.told.join(" ").contains(
        "Asked for men of about 45: 3 finding(s) studied that group, 2 did not, and 1 do not say"
    ));
    assert_eq!(passes(&of_45.paths[2]).1[1], Unconfirmed);
    // Nobody of 80 was.
    let of_80 = men(80);
    assert_eq!(passes(&of_80.paths[2]).1[1], OtherPeople);
    // What the outcome measures has no source, and that is weaker still.
    assert_eq!(of_80.paths[2].weakest, 2);
    assert_eq!(passes(&of_80.paths[1]).1, [Unconfirmed, OtherPeople]);
    assert_eq!(of_80.paths[1].weakest, 1);
    assert_eq!(
        of_80.paths[2].steps[1].shown[0].studied,
        Some(kinds::Studied::No)
    );
    assert_eq!(passes(&of_80.paths[0]).1[1], Cells);
    let women = asked(&d, props! { "from" => "sub:a-mushroom", "sex" => "women" });
    assert_eq!(women.for_group.unwrap().group, "women");
    // The group asked for is kept nowhere.
    assert_eq!((count(&d), d.view().commit_number()), (records, commit));
}

/// Build 3 (d): a step is weighed by where it was seen and how its source stands, by the best finding under it. A ring
/// is walked once, and what a thing is made of is a step only while its link is held.
pub fn a_step_is_weighed_by_where_it_was_seen_and_how_its_source_stands<D: Holds>() {
    use Strength::{Animals, Cells, Confirmed, Discredited, Doubted, NoSource, Unconfirmed};
    let d = D::with(None);
    followed_things(&d);
    let x = "sub:a-compound";
    let lab = |statement: &str, seen_in: &str, about: &str, on: Value| {
        props! { "doi" => THISTLE, "read" => "full_text", "funder" => "a public body", "study_kind" => "lab_study",
        "statement" => statement, "wording" => "linked_with", "direction" => "acts_on", "seen_in" => seen_in,
        "holds_for" => "not stated", "studied_in" => "rats or their cells", "exposure" => "by mouth",
        "about" => id(about), "on" => on }
    };
    // Seen in animals. And the enzyme acts on the compound, which acts on the enzyme: a ring.
    let receptor = lab(
        "The compound and a receptor",
        "animals",
        x,
        part("a receptor", "molecule"),
    );
    propose(&d, &receptor, &thistle()).unwrap();
    let back = lab(
        "An enzyme and the compound",
        "cells",
        "bod:an-enzyme",
        id(x),
    );
    propose(&d, &back, &thistle()).unwrap();
    // A second finding under one step, which a second person confirms.
    let again = with(
        with(call(THISTLE), "about", id(x)),
        "on",
        id("out:systolic-blood-pressure"),
    );
    let again = propose(&d, &with(again, "study_kind", "lab_study"), &thistle()).unwrap();
    write(&d, BEN, |b, f| {
        let yes = props! { "state" => "accepted", "confirmed_by" => BEN, "confirmed_on" => DAY };
        b.change_record("Finding", &again.finding, credited(yes, f), &[])
            .map(drop)
    })
    .unwrap();
    // By hand, as no tool would: a finding with no source, and one of what a thing contains with no link held.
    write(&d, ANA, |b, f| {
        let says = |statement: &str, way: &str, seen_in: &str| {
            let p = props! { "statement" => statement, "wording" => "linked_with", "direction" => way,
            "seen_in" => seen_in, "holds_for" => "not stated", "proposed_by" => ANA };
            credited(p, f)
        };
        let none = || credited(props! {}, f);
        let bare = says("The compound and a liver marker", "raises", "people");
        b.put_record("Finding", "fnd:bare", bare, Expect::New)?;
        b.put_link("ABOUT", "Finding", "fnd:bare", "Substance", x, none())?;
        b.put_link("ON", "Finding", "fnd:bare", "Outcome", "out:a-liver-marker", none())?;
        let loose = says("The compound and a mushroom", "contains", "the_thing_itself");
        b.put_record("Finding", "fnd:loose", loose, Expect::New)?;
        b.put_link("ABOUT", "Finding", "fnd:loose", "Substance", x, none())?;
        b.put_link("ON", "Finding", "fnd:loose", "Substance", "sub:a-mushroom", none()).map(drop)
    })
    .unwrap();

    let all = asked(&d, props! { "from" => x });
    let passed: Vec<_> = all.paths.iter().map(passes).collect();
    let expected = [
        (vec!["bod:a-receptor"], vec![Animals]),
        (
            vec!["bod:an-enzyme", "bod:liver", "out:a-liver-marker"],
            vec![Cells, Unconfirmed, Discredited],
        ),
        (vec!["bod:liver"], vec![Unconfirmed]),
        (vec!["out:a-liver-marker"], vec![NoSource]),
        (
            vec!["out:systolic-blood-pressure", "bod:circulation"],
            vec![Confirmed, NoSource],
        ),
    ];
    assert_eq!(passed, expected);
    assert!(!all.cut_short, "a ring is walked once");
    let bare = &all.paths[3].steps[0].shown[0];
    assert!(bare.source.is_empty() && !bare.sound, "{bare:?}");
    // Two findings under one step: it is as strong as the better of them, and shows both.
    assert_eq!(all.paths[4].steps[0].shown.len(), 2);
    assert_eq!(all.paths[4].weakest, 1);

    // Once nobody can say how its paper stands, a step seen in people is doubted, confirmed or not.
    write(&d, ANA, |b, f| {
        let unknown = credited(props! { "standing" => "not_checked" }, f);
        b.change_record("Source", &format!("src:{THISTLE}"), unknown, &[])
            .map(drop)
    })
    .unwrap();
    let later = asked(&d, props! { "from" => x });
    let strengths: Vec<_> = later.paths.iter().map(|p| passes(p).1).collect();
    let doubted = [
        vec![Animals],
        vec![Cells, Doubted, Discredited],
        vec![Doubted],
        vec![NoSource],
        vec![Doubted, NoSource],
    ];
    assert_eq!(strengths, doubted);
    // Every finding on the paths but none is from a sound source now.
    assert_eq!(later.looked.from_doubted_sources, later.looked.findings);
}

/// Build 3 (c): a call that cannot be answered is refused in words.
pub fn what_is_asked_of_follow_is_checked<D: Holds>() {
    let d = D::with(None);
    followed_things(&d);
    let refused = |ask: Properties| follow(&ask, &*d.view()).unwrap_err().to_string();
    assert!(refused(props! {}).contains("needs `from`"));
    assert!(refused(props! { "from" => "sub:nothing" }).contains("nothing has that id"));
    assert!(
        refused(props! { "from" => "out:a-liver-marker" })
            .contains("is a Substance, Factor or BodyPart")
    );
    let from = |name: &str, value: Value| with(props! { "from" => "sub:a-mushroom" }, name, value);
    assert!(refused(from("sex", "everybody".into())).contains("`men` or `women`"));
    assert!(refused(from("age", 200i64.into())).contains("from 0 to 130"));
    assert!(refused(from("steps", 7i64.into())).contains("from 0 to 6"));
    assert!(refused(from("name", "x".into())).contains("no field `name`"));
}

macro_rules! every_proposal {
    ($design:ty) => {
        proposals::every_proposal!($design:
            a_paper_nobody_holds_is_refused_and_one_nobody_could_ask_about_is_not_called_that
            a_retracted_paper_is_saved_as_that_and_raises_no_grade
            a_sound_paper_reads_good_with_the_day_and_the_lists_and_can_earn_a_grade
            a_list_that_could_not_be_asked_leaves_it_not_checked
            what_is_not_the_callers_to_say_is_refused_before_anybody_is_asked
            the_same_paper_twice_is_one_source_and_two_findings
            two_papers_with_one_registry_number_are_one_study a_name_already_held_is_offered
            a_refusal_at_the_last_step_leaves_nothing only_the_number_is_asked_and_no_batch_is_open_meanwhile
            a_newer_version_does_not_count_against_a_paper_and_is_named
            a_paper_taken_back_by_another_name_is_questioned
            a_retraction_with_no_notice_or_no_day_named_is_kept_all_the_same a_later_look_moves_a_standing_one_way
            what_a_thing_contains_is_saved_as_a_finding_with_its_link
            parts_of_the_body_are_nested_with_a_source_and_never_in_a_ring an_outcome_names_the_part_it_measures
            a_finding_says_who_was_studied_in_the_fields_of_its_kind
            a_path_is_followed_step_by_step_and_names_its_weakest_step
            an_answer_for_a_group_says_which_findings_studied_it what_is_asked_of_follow_is_checked
            a_step_is_weighed_by_where_it_was_seen_and_how_its_source_stands);
    };
    ($design:ty: $($case:ident)*) => { $(#[test] fn $case() { proposals::$case::<$design>(); })* };
}
pub(crate) use every_proposal;
