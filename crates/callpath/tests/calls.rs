//! One call from who asked to its answer, on `graph`'s stand-in: no store, no web and no door.

use std::sync::Arc;
use std::time::Duration;

use callpath::{
    Answer, Caller, LEAST_ANSWER, MOST_ANSWER, Serves, call, day, logged, neutral_id, stamp, table,
};
use graph::stand_in::{StandInDesign, StandInReader};
use graph::{Established, Expect, GraphError, Reader, Settings, Writer, WriterFacts, props};
use lookup::Gets;
use serde_json::{Value as Json, json};
use tools::Keeps;

struct StandIn(StandInDesign);

impl Keeps for StandIn {
    fn view(&self) -> Arc<dyn Reader> {
        self.0.view()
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
fn design() -> StandIn {
    let holding = StandInReader::new().with_settings(Settings::new(&kinds::HEALTH));
    let d = StandInDesign::new("health", holding);
    kinds::register(&d).unwrap();
    StandIn(d)
}

macro_rules! kept {
    ($name:literal) => {
        include_str!(concat!("../../lookup/answers/", $name))
    };
}
/// The registers, answering what `lookup` keeps of one sound paper.
struct Kept;
impl Gets for Kept {
    fn get(&self, address: &str) -> Result<lookup::Answer, String> {
        let body = if address.starts_with("https://api.crossref.org/works/") {
            kept!("crossref-milk-thistle.json")
        } else if address.contains("/esearch.fcgi") {
            kept!("pubmed-search-milk-thistle.json")
        } else {
            kept!("pubmed-milk-thistle.json")
        };
        let body = body.into();
        Ok(lookup::Answer { status: 200, body })
    }
}
/// The registers, when neither can be reached.
struct Down;
impl Gets for Down {
    fn get(&self, _: &str) -> Result<lookup::Answer, String> {
        Err("it could not be reached".into())
    }
}

const PAPER: &str = "10.1001/jama.2012.8265";
const DAY: &str = "2026-12-31";
/// The subject of a sign-in, as whoever signs people in might write one. It is nobody's.
const SUBJECT: &str = "user_2abcDEF";
const ITS_ID: &str = "c-866983626583577777";
const PRESSURE: &str = "out:systolic-blood-pressure";

fn ana() -> Caller {
    Caller::signed_in(SUBJECT, "the gate", true)
}
fn ask_of(
    d: &StandIn,
    web: &dyn Gets,
    caller: &Caller,
    tool: &str,
    sent: Json,
    most: usize,
) -> Answer {
    let serves = Serves {
        design: d,
        web,
        most,
    };
    call(&serves, caller, DAY, tool, sent.as_object().unwrap())
}
fn ask(d: &StandIn, caller: &Caller, tool: &str, sent: Json) -> Answer {
    ask_of(d, &Kept, caller, tool, sent, MOST_ANSWER)
}
/// The lines that have to be said with an answer, and the rest of it.
fn parts(answer: &Answer) -> (Vec<String>, Json) {
    assert!(!answer.refused, "{}", answer.text);
    let (lines, rest) = answer.text.split_once("\n\n").unwrap();
    let lines = lines.lines().map(Into::into).collect();
    (lines, serde_json::from_str(rest).unwrap())
}
/// A whole finding, as an agent sends it: numbers as an agent writes them.
fn finding(about: Json, on: Json) -> Json {
    json!({
        "doi": PAPER, "study_kind": "randomized_trial", "read": "full_text", "funder": "a public body",
        "statement": "It lowered systolic blood pressure", "wording": "changes", "direction": "lowers",
        "seen_in": "people", "holds_for": "2008 to 2010", "who_was_studied": "adults with high blood pressure",
        "sex_studied": "both", "age_youngest": 18, "age_oldest": 75, "reported_apart": "neither",
        "left_out": "people with heart disease", "given_as": "supervised", "setting": "a sports centre",
        "how_many": 154, "exposure": "150 minutes a week", "compared_with": "none of it", "duration": "24 weeks",
        "other_explanations": "randomized", "effect": -5, "about": about, "on": on,
    })
}
fn exercise() -> Json {
    let pressure =
        json!({ "type": "Outcome", "name": "systolic blood pressure", "better": "lower" });
    finding(json!({ "type": "Factor", "name": "exercise" }), pressure)
}
fn count(d: &StandIn) -> u64 {
    d.view().count_records(None).unwrap()
}

#[test]
fn an_agent_proposes_finds_reads_follows_and_is_cautioned_through_one_table() {
    let d = design();
    let agent = ana().through("an agent");
    // A finding is proposed as an agent sends it, and saved for the neutral id of the sign-in.
    let saved = ask(&d, &agent, "propose_finding", exercise());
    let (said, rest) = parts(&saved);
    let id = rest["finding"].as_str().unwrap().to_string();
    assert_eq!(
        said[0],
        format!(
            "{id} was saved, unreviewed. It waits for somebody else to open the source and confirm it, and helps no claim until then."
        )
    );
    assert!(said[1].starts_with("Its source stands as `good`, as looked up on 2026-12-31 in: "));
    assert!(
        rest["made"]
            .as_array()
            .unwrap()
            .contains(&json!("fac:exercise"))
    );
    assert_eq!(
        (rest["standing"].as_str(), rest["day"].as_str()),
        (Some("good"), Some(DAY))
    );
    // A thing is found by its name, and its id is what the other tools take.
    let (_, found) = parts(&ask(&d, &agent, "find", json!({ "name": "Exercise" })));
    assert_eq!(
        found["things"],
        json!([{ "id": "fac:exercise", "type": "Factor", "name": "exercise", "exact": true, "what": "" }])
    );
    // The record is read with who it is by: the neutral id, and the agent it came through.
    let (said, read) = parts(&ask(&d, &agent, "read_record", json!({ "id": id })));
    assert_eq!(read["properties"]["by"], ITS_ID);
    assert_eq!(read["properties"]["through"], "an agent");
    assert_eq!(read["properties"]["effect"], json!(-5.0));
    assert_eq!(read["beside"]["source_standing"], "good");
    assert_eq!(read["type"], "Finding");
    assert!(said[0].starts_with(&format!("This is {id} as held at write ")));
    let leaves: Vec<&str> = read["leave_it"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["link"].as_str().unwrap())
        .collect();
    assert!(leaves.contains(&"ABOUT") && leaves.contains(&"ON") && leaves.contains(&"FROM"));
    // What follows from it, said with the lines the tool says have to be said.
    let followed = ask(
        &d,
        &agent,
        "follow",
        json!({ "from": "fac:exercise", "sex": "women", "age": 50 }),
    );
    let (said, rest) = parts(&followed);
    let own = tools::follow(
        &props! { "from" => "fac:exercise", "sex" => "women", "age" => 50i64 },
        &*d.view(),
    )
    .unwrap();
    assert_eq!(said, own.told);
    let step = &rest["paths"][0]["steps"][0];
    assert_eq!(
        (step["to"].as_str(), step["how"].as_str()),
        (Some(PRESSURE), Some("acts"))
    );
    assert_eq!(step["strength"], "unconfirmed");
    assert_eq!(step["findings"][0]["finding"], id.as_str());
    assert_eq!(step["findings"][0]["studied_the_group"], "yes");
    assert_eq!(rest["for_group"]["group"], "women of about 50");
    assert_eq!(rest["looked"]["rules"], own.looked.rules.as_str());
    // A second thing that pushes the same way raises a caution.
    let herb = json!({ "type": "Substance", "name": "a herb", "kind": "whole_species" });
    let saved = ask(
        &d,
        &ana(),
        "propose_finding",
        finding(herb, json!({ "id": PRESSURE })),
    );
    assert!(!saved.refused, "{}", saved.text);
    let two = json!({ "first": "fac:exercise", "second": "sub:a-herb" });
    let (said, rest) = parts(&ask(&d, &agent, "cautions", two));
    let own = tools::cautions(
        &props! { "first" => "fac:exercise", "second" => "sub:a-herb" },
        &*d.view(),
    )
    .unwrap();
    assert_eq!(said, own.told);
    let caution = &rest["cautions"][0];
    assert_eq!(
        (caution["kind"].as_str(), caution["on"].as_str()),
        (Some("same_way"), Some(PRESSURE))
    );
    assert_eq!(caution["sides"][1]["thing"], "sub:a-herb");
    assert_eq!(caution["says"], own.cautions[0].says.as_str());
    // A second finding came through no named agent.
    let second = rest["cautions"][0]["sides"][1]["findings"][0]["finding"]
        .as_str()
        .unwrap();
    let (_, read) = parts(&ask(&d, &agent, "read_record", json!({ "id": second })));
    assert_eq!(read["properties"]["through"], "unknown");
    // The subject of the sign-in is in no record.
    for kind in [
        "Finding",
        "Source",
        "Study",
        "Factor",
        "Substance",
        "Outcome",
    ] {
        for record in d.view().records_of_type(kind).unwrap() {
            assert!(!format!("{:?}", record.unwrap()).contains(SUBJECT));
        }
    }
}

#[test]
fn a_tool_that_writes_needs_a_caller_who_may_write() {
    let d = design();
    // A sign-in that may only read is refused before anybody is asked, and can still read.
    let reader = Caller::signed_in(SUBJECT, "the gate", false);
    let refused = ask_of(
        &d,
        &Down,
        &reader,
        "propose_finding",
        exercise(),
        MOST_ANSWER,
    );
    let why =
        "`propose_finding` writes, and this sign-in may read and not write. Nothing was saved.";
    assert_eq!(
        (refused.text.as_str(), refused.refused, refused.cut),
        (why, true, false)
    );
    assert_eq!(count(&d), 0);
    assert!(!ask(&d, &reader, "find", json!({ "name": "exercise" })).refused);
    // Nobody is nobody: on a person's own machine with no id given, nothing is written either.
    let nobody = Caller::on_own_machine(None);
    assert_eq!((nobody.who(), nobody.facts().writes_for), ("nobody", None));
    let refused = ask(&d, &nobody, "propose_finding", exercise());
    assert!(refused.refused && refused.text.contains("Nobody is signed in"));
    // A name is no neutral id, and the rules refuse it.
    let named = Caller::on_own_machine(Some("Ana"));
    let refused = ask(&d, &named, "propose_finding", exercise());
    assert!(
        refused.refused
            && refused
                .text
                .contains("by a neutral id such as c-0001 and never by a name")
    );
    assert_eq!(count(&d), 0);
    // With a neutral id it is saved, as the caller said who it is.
    let own = Caller::on_own_machine(Some("c-0001"));
    assert_eq!(own.facts().established, Established::CallerSaid);
    assert!(!ask(&d, &own, "propose_finding", exercise()).refused);
    let (_, read) = parts(&ask(
        &d,
        &own,
        "read_record",
        json!({ "id": "fac:exercise" }),
    ));
    assert_eq!(read["properties"]["by"], "c-0001");
}

#[test]
fn what_is_refused_goes_back_in_the_words_of_whoever_refused() {
    let d = design();
    let no_tool = ask(&d, &ana(), "delete_everything", json!({}));
    let tools = "There is no tool of that name here. The tools are: find, read_record, follow, cautions, propose_finding.";
    assert_eq!((no_tool.text.as_str(), no_tool.refused), (tools, true));
    let bad = ask(&d, &ana(), "follow", json!({}));
    assert!(
        bad.refused
            && bad
                .text
                .contains("The call needs `from`: the id of the thing to follow")
    );
    let down = ask_of(
        &d,
        &Down,
        &ana(),
        "propose_finding",
        exercise(),
        MOST_ANSWER,
    );
    assert!(down.refused && down.text.contains("could not be looked up"));
    assert!(down.text.ends_with("Nothing was saved."));
    assert_eq!(count(&d), 0);
}

#[test]
fn an_answer_is_no_longer_than_the_set_size_and_says_when_it_was_cut() {
    let d = design();
    let facts = Caller::on_own_machine(Some("c-0001")).facts();
    d.write(&facts, &mut |batch| {
        (1..=40).all(|n| {
            let habit = kinds::credited(props! { "name" => format!("habit {n:02}") }, &facts);
            let id = format!("fac:habit-{n:02}");
            batch.put_record("Factor", &id, habit, Expect::New).is_ok()
        })
    })
    .unwrap();
    let habits = || json!({ "name": "habit" });
    let whole = ask(&d, &ana(), "find", habits());
    let (said, rest) = parts(&whole);
    assert_eq!(
        (
            rest["things"].as_array().unwrap().len(),
            whole.cut,
            said.len()
        ),
        (40, false, 2)
    );
    assert!(whole.text.chars().count() > LEAST_ANSWER);
    // Cut to the least that can be set: it fits, it is still an answer, and it says what is left out.
    let cut = ask_of(&d, &Kept, &ana(), "find", habits(), LEAST_ANSWER);
    assert!(cut.cut && !cut.refused && cut.text.chars().count() <= LEAST_ANSWER);
    let (lines, rest) = parts(&cut);
    let left = rest["things"].as_array().unwrap().len();
    assert!((1..40).contains(&left));
    assert_eq!(
        rest["things"][left - 1]["id"],
        format!("fac:habit-{left:02}")
    );
    assert_eq!(lines[..2], said[..]);
    let note = format!(
        "This answer was cut to fit 2000 characters: only the first {left} of 40 under `things` are here. Ask for less at a time."
    );
    assert_eq!(lines[2..], [note]);
    // A size below the least is the least.
    assert_eq!(ask_of(&d, &Kept, &ana(), "find", habits(), 10), cut);
    // A refusal is no longer than that either.
    let long = "x".repeat(3 * LEAST_ANSWER);
    let refused = ask_of(&d, &Kept, &ana(), "read_record", json!({ "id": long }), 10);
    assert!(refused.refused && refused.cut);
    assert_eq!(refused.text.chars().count(), LEAST_ANSWER);
}

#[test]
fn the_line_of_the_log_holds_the_tool_who_when_and_whether_and_no_word_of_what_was_asked() {
    let d = design();
    let at = stamp(1_798_761_599);
    let asked = json!({ "first": "sub:somebodys-medicine", "second": "sub:a-herb" });
    let answer = ask(&d, &ana(), "cautions", asked);
    assert!(answer.refused);
    let line = logged("cautions", &ana(), &at, &answer);
    assert_eq!(
        line,
        format!("call tool=cautions who={ITS_ID} at=2026-12-31T23:59:59Z refused")
    );
    let found = ask(&d, &ana(), "find", json!({ "name": "somebodys medicine" }));
    assert_eq!(
        logged("find", &ana(), &at, &found),
        format!("call tool=find who={ITS_ID} at=2026-12-31T23:59:59Z answered")
    );
    // The name of a tool that is none is text the caller chose, and is not written.
    let none = ask(
        &d,
        &Caller::on_own_machine(None),
        "somebodys medicine",
        json!({}),
    );
    let line = logged(
        "somebodys medicine",
        &Caller::on_own_machine(None),
        &at,
        &none,
    );
    assert_eq!(
        line,
        "call tool=(no such tool) who=nobody at=2026-12-31T23:59:59Z refused"
    );
    assert!(!none.text.contains("somebodys"));
}

#[test]
fn a_person_is_the_same_neutral_id_each_time_and_never_the_subject_of_their_sign_in() {
    assert_eq!(neutral_id(SUBJECT), ITS_ID);
    assert_eq!(neutral_id(SUBJECT), neutral_id(SUBJECT));
    assert_ne!(neutral_id("user_2abcDEG"), ITS_ID);
    for subject in [
        "",
        "a",
        SUBJECT,
        "somebody@example.org",
        "Ana of the long name",
    ] {
        let id = neutral_id(subject);
        let digits = id.strip_prefix("c-").unwrap();
        assert!(
            digits.len() == 18 && digits.chars().all(|c| c.is_ascii_digit()),
            "{id}"
        );
    }
    let caller = ana();
    assert_eq!((caller.who(), caller.agent.as_str()), (ITS_ID, "unknown"));
    assert_eq!(caller.clone().through("  ").agent, "unknown");
    assert_eq!(caller.clone().through(" claude ").agent, "claude");
    assert_eq!(
        caller.clone().through("Claude Code/2.1_x").agent,
        "Claude Code/2.1_x"
    );
    // A name that is more than a program's name is written with, or longer than one is, is not kept.
    assert_eq!(caller.clone().through("Ana's laptop").agent, "unknown");
    assert_eq!(caller.clone().through("ana@example.org").agent, "unknown");
    assert_eq!(caller.clone().through(&"a".repeat(40)).agent.len(), 40);
    assert_eq!(caller.clone().through(&"a".repeat(41)).agent, "unknown");
    assert!(!format!("{caller:?}").contains(SUBJECT));
    let facts = caller.facts();
    assert_eq!(facts.writes_for.as_deref(), Some(ITS_ID));
    assert_eq!(facts.acting_agent.as_deref(), Some("unknown"));
    let gate = Established::Gateway {
        name: "the gate".into(),
        owners: vec![],
    };
    assert_eq!(facts.established, gate);
    assert!(caller.may_write && !Caller::signed_in(SUBJECT, "the gate", false).may_write);
    assert!(Caller::on_own_machine(None).may_write);
}

#[test]
fn the_day_and_the_moment_are_written_from_a_count_of_seconds() {
    assert_eq!(day(0), "1970-01-01");
    assert_eq!(day(1_798_761_599), "2026-12-31");
    assert_eq!(day(1_798_761_600), "2027-01-01");
    assert_eq!(day(1_835_395_200), "2028-02-29");
    assert_eq!(day(951_914_096), "2000-03-01");
    assert_eq!(stamp(951_914_096), "2000-03-01T12:34:56Z");
    assert_eq!(stamp(0), "1970-01-01T00:00:00Z");
}

#[test]
fn every_tool_says_what_it_is_for_what_it_takes_and_whether_it_only_reads() {
    let d = design();
    let names: Vec<&str> = table().iter().map(|t| t.name).collect();
    assert_eq!(
        names,
        [
            "find",
            "read_record",
            "follow",
            "cautions",
            "propose_finding"
        ]
    );
    for tool in table() {
        assert_eq!(
            tool.only_reads,
            tool.name != "propose_finding",
            "{}",
            tool.name
        );
        assert!(tool.what_for.len() > 40);
        let takes = tool.takes();
        assert_eq!(
            (
                takes["type"].as_str(),
                takes["additionalProperties"].as_bool()
            ),
            (Some("object"), Some(false))
        );
        let fields = takes["properties"].as_object().unwrap();
        for needed in takes["required"].as_array().unwrap() {
            assert!(
                fields.contains_key(needed.as_str().unwrap()),
                "{}: {needed}",
                tool.name
            );
        }
        // Every field it says it takes is one the tool knows, and one it does not say is refused as that.
        for field in fields.keys() {
            let answer = ask_of(
                &d,
                &Down,
                &ana(),
                tool.name,
                json!({ field: "x" }),
                MOST_ANSWER,
            );
            assert!(
                !answer.text.contains("There is no field"),
                "{}: {field}: {}",
                tool.name,
                answer.text
            );
        }
        let odd = ask_of(
            &d,
            &Down,
            &ana(),
            tool.name,
            json!({ "not_a_field": "x" }),
            MOST_ANSWER,
        );
        assert!(
            odd.text.contains("There is no field `not_a_field` here"),
            "{}",
            tool.name
        );
    }
    assert_eq!(count(&d), 0);
}
