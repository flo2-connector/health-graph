//! An answer, as an agent reads it: first what has to be said with it, in plain lines, then the rest as JSON.
//!
//! An answer is at most a set number of characters. One that is longer loses the last of its lists, one at a time, and
//! says how many are left out. The lines that have to be said with it are the last thing to be cut.

use std::fmt::Debug;

use graph::{Properties, Value};
use serde_json::{Map, Value as Json, json};
use tools::{Caution, Cautioned, Followed, Found, Held, Looked, Proposed, Shown, Side, Step, Tie};

/// One answer before it is text.
pub(crate) struct Shaped {
    /// What has to be said with any answer made from this.
    pub(crate) told: Vec<String>,
    pub(crate) rest: Map<String, Json>,
    /// The lists that are cut when it is too long, in the order they are cut.
    pub(crate) lists: &'static [&'static str],
}

fn written(told: &[String], notes: &[String], rest: &Map<String, Json>) -> String {
    let mut lines: Vec<&str> = told.iter().chain(notes).map(String::as_str).collect();
    lines.push("");
    format!("{}\n{}", lines.join("\n"), Json::Object(rest.clone()))
}

fn fits(text: &str, most: usize) -> bool {
    text.chars().count() <= most
}

impl Shaped {
    /// The answer as text of at most `most` characters, and whether anything was cut to get there.
    pub(crate) fn text(mut self, most: usize) -> (String, bool) {
        let whole = written(&self.told, &[], &self.rest);
        if fits(&whole, most) {
            return (whole, false);
        }
        let mut notes: Vec<String> = vec![];
        for list in self.lists {
            let held = self.rest[*list].as_array().map_or(0, Vec::len);
            for left in (0..held).rev() {
                if let Some(items) = self.rest[*list].as_array_mut() {
                    items.truncate(left);
                }
                let note = format!(
                    "This answer was cut to fit {most} characters: only the first {left} of {held} under `{list}` are here. Ask for less at a time."
                );
                let with = [&notes[..], std::slice::from_ref(&note)].concat();
                let text = written(&self.told, &with, &self.rest);
                if fits(&text, most) {
                    return (text, true);
                }
                if left == 0 {
                    notes.push(note);
                }
            }
        }
        // Not even its lines fit with the rest: the lines alone, and then as many of their characters as fit.
        let note = format!(
            "This answer was cut to fit {most} characters: only what has to be said with it is here."
        );
        let lines = [&[note][..], &self.told[..]].concat().join("\n");
        (lines.chars().take(most).collect(), true)
    }
}

/// A name written `LikeThis`, as `like_this`.
fn word(name: &impl Debug) -> String {
    let mut word = String::new();
    for c in format!("{name:?}").chars() {
        if c.is_uppercase() && !word.is_empty() {
            word.push('_');
        }
        word.extend(c.to_lowercase());
    }
    word
}

fn value(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(b) => json!(b),
        Value::Int(n) => json!(n),
        Value::Float(n) => json!(n),
        Value::String(s) => json!(s),
        Value::List(items) => items.iter().map(self::value).collect(),
        Value::Map(map) => map
            .iter()
            .map(|(k, v)| (k.clone(), self::value(v)))
            .collect(),
        // A kind of value this was not written for is not guessed at.
        _ => Json::Null,
    }
}

fn properties(properties: &Properties) -> Json {
    let all = properties.iter().map(|(k, v)| (k.clone(), value(v)));
    Json::Object(all.collect())
}

fn object(value: Json) -> Map<String, Json> {
    match value {
        Json::Object(map) => map,
        _ => Map::new(),
    }
}

fn shown(shown: &Shown) -> Json {
    json!({
        "finding": shown.finding, "direction": shown.direction, "seen_in": shown.seen_in, "state": shown.state,
        "source": shown.source, "standing": shown.standing, "sound": shown.sound, "given": shown.given,
        "studied_the_group": shown.studied.as_ref().map(word), "strength": word(&shown.strength),
    })
}

fn step(step: &Step) -> Json {
    json!({
        "from": step.from, "to": step.to, "how": word(&step.how), "strength": word(&step.strength),
        "findings": step.shown.iter().map(shown).collect::<Vec<_>>(),
    })
}

fn looked(looked: &Looked) -> Json {
    json!({
        "rules": looked.rules, "read_at": looked.read_at.get(), "along": looked.along, "steps": looked.steps,
        "findings": looked.findings, "from_doubted_sources": looked.from_doubted_sources,
    })
}

pub(crate) fn followed(followed: Followed) -> Shaped {
    let path = |p: &tools::Path| json!({ "steps": p.steps.iter().map(step).collect::<Vec<_>>(), "weakest": p.weakest });
    let group = followed.for_group.as_ref().map(|g| {
        json!({ "group": g.group, "studied": g.studied, "did_not": g.did_not, "do_not_say": g.do_not_say })
    });
    Shaped {
        rest: object(json!({
            "from": followed.from, "looked": looked(&followed.looked), "cut_short": followed.cut_short,
            "for_group": group, "paths": followed.paths.iter().map(path).collect::<Vec<_>>(),
        })),
        told: followed.told,
        lists: &["paths"],
    }
}

fn side(side: &Side) -> Json {
    json!({
        "thing": side.thing, "strength": word(&side.strength),
        "through": side.through.iter().map(step).collect::<Vec<_>>(),
        "findings": side.shown.iter().map(shown).collect::<Vec<_>>(),
        "say_otherwise": side.otherwise.iter().map(shown).collect::<Vec<_>>(),
    })
}

fn caution(caution: &Caution) -> Json {
    json!({
        "kind": word(&caution.kind), "on": caution.on, "direction": caution.direction, "handled": caution.handled,
        "strength": word(&caution.strength), "says": caution.says,
        "sides": caution.sides.iter().map(side).collect::<Vec<_>>(),
    })
}

pub(crate) fn cautioned(cautioned: Cautioned) -> Shaped {
    Shaped {
        rest: object(json!({
            "asked": cautioned.asked, "looked": looked(&cautioned.looked), "read": cautioned.read,
            "cut_short": cautioned.cut_short,
            "cautions": cautioned.cautions.iter().map(caution).collect::<Vec<_>>(),
        })),
        told: cautioned.told,
        lists: &["cautions"],
    }
}

pub(crate) fn found(found: Found) -> Shaped {
    let thing = |t: &tools::Named| json!({ "id": t.id, "type": t.kind, "name": t.name, "exact": t.exact, "what": t.what });
    Shaped {
        rest: object(json!({
            "asked": found.asked, "rules": found.rules, "read_at": found.read_at.get(), "cut_short": found.cut_short,
            "things": found.things.iter().map(thing).collect::<Vec<_>>(),
        })),
        told: found.told,
        lists: &["things"],
    }
}

fn tie(tie: &Tie) -> Json {
    json!({ "link": tie.link, "other": tie.other, "name": tie.name, "properties": properties(&tie.properties) })
}

pub(crate) fn held(held: Held) -> Shaped {
    let beside: Map<String, Json> = held
        .beside
        .iter()
        .map(|(k, v)| (k.clone(), value(v)))
        .collect();
    Shaped {
        rest: object(json!({
            "id": held.id, "type": held.kind, "rules": held.rules, "read_at": held.read_at.get(),
            "properties": properties(&held.properties), "beside": beside, "rules_that_failed": held.failed,
            "cut_short": held.cut_short,
            "leave_it": held.out.iter().map(tie).collect::<Vec<_>>(),
            "come_to_it": held.into.iter().map(tie).collect::<Vec<_>>(),
        })),
        told: held.told,
        lists: &["come_to_it", "leave_it"],
    }
}

pub(crate) fn proposed(proposed: Proposed) -> Shaped {
    let mut told = vec![
        format!(
            "{} was saved, unreviewed. It waits for somebody else to open the source and confirm it, and helps no claim until then.",
            proposed.finding
        ),
        format!(
            "Its source stands as `{}`, as looked up on {} in: {}.",
            proposed.standing,
            proposed.day,
            proposed.looked_in.join(", ")
        ),
    ];
    if !proposed.not_reached.is_empty() {
        told.push(format!(
            "Not every register answered: {}.",
            proposed.not_reached.join("; ")
        ));
    }
    told.extend(proposed.notices.iter().cloned());
    if !proposed.missing.is_empty() {
        told.push(format!(
            "The finding does not say: {}. While any of that is missing, it cannot help a claim to `supported`.",
            proposed.missing.join(", ")
        ));
    }
    Shaped {
        told,
        rest: object(json!({
            "finding": proposed.finding, "made": proposed.made, "used": proposed.used, "linked": proposed.linked,
            "standing": proposed.standing, "looked_in": proposed.looked_in, "day": proposed.day,
            "not_reached": proposed.not_reached, "notices": proposed.notices, "missing": proposed.missing,
        })),
        lists: &[],
    }
}

/// What an agent sent, as the tools take it.
pub(crate) fn asked(arguments: &Map<String, Json>) -> Properties {
    fn value(json: &Json) -> Value {
        match json {
            Json::Null => Value::Null,
            Json::Bool(b) => Value::Bool(*b),
            Json::Number(n) => match n.as_i64() {
                Some(whole) => Value::Int(whole),
                None => Value::Float(n.as_f64().unwrap_or(f64::NAN)),
            },
            Json::String(s) => Value::String(s.clone()),
            Json::Array(items) => Value::List(items.iter().map(value).collect()),
            Json::Object(map) => {
                Value::Map(map.iter().map(|(k, v)| (k.clone(), value(v))).collect())
            }
        }
    }
    arguments
        .iter()
        .map(|(k, v)| (k.clone(), value(v)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(n: usize) -> Vec<Json> {
        let item = |i: usize| json!(format!("item {i:02} with some more words to it"));
        (0..n).map(item).collect()
    }
    fn shaped() -> Shaped {
        Shaped {
            told: vec!["a line".into()],
            rest: object(json!({ "first": items(20), "second": items(20), "kept": "always" })),
            lists: &["first", "second"],
        }
    }
    fn parts(text: &str) -> (Vec<&str>, Json) {
        let (lines, rest) = text.split_once("\n\n").unwrap();
        (lines.lines().collect(), serde_json::from_str(rest).unwrap())
    }

    #[test]
    fn an_answer_that_fits_is_whole() {
        let (text, cut) = shaped().text(10_000);
        let (lines, rest) = parts(&text);
        assert!(!cut);
        assert_eq!(lines, ["a line"]);
        assert_eq!(
            rest,
            json!({ "first": items(20), "second": items(20), "kept": "always" })
        );
        // It fits when it is exactly as long as it may be, and not when it is one longer.
        let long = text.chars().count();
        assert_eq!(shaped().text(long), (text, false));
        assert!(shaped().text(long - 1).1);
    }

    #[test]
    fn the_first_list_loses_its_last_and_the_answer_says_how_many() {
        let whole = shaped().text(10_000).0.chars().count();
        let (text, cut) = shaped().text(whole - 1);
        let (lines, rest) = parts(&text);
        assert!(cut && text.chars().count() < whole);
        let left = rest["first"].as_array().unwrap().len();
        assert!((1..20).contains(&left));
        assert_eq!(rest["first"], json!(items(left)));
        assert_eq!(rest["second"], json!(items(20)));
        let most = whole - 1;
        let note = format!(
            "This answer was cut to fit {most} characters: only the first {left} of 20 under `first` are here. Ask for less at a time."
        );
        assert_eq!(lines, ["a line", note.as_str()]);
        // No more was cut than had to be: with one more of the list it would not have fit.
        let one_more = written(
            &["a line".into()],
            &[note.replace(
                &format!("first {left} of"),
                &format!("first {} of", left + 1),
            )],
            &object(json!({ "first": items(left + 1), "second": items(20), "kept": "always" })),
        );
        assert!(one_more.chars().count() > most);
    }

    #[test]
    fn the_second_list_is_cut_when_the_first_is_gone_and_both_are_said() {
        let (text, cut) = shaped().text(450);
        let (lines, rest) = parts(&text);
        assert!(cut && text.chars().count() <= 450);
        assert_eq!(rest["first"], json!([]));
        let left = rest["second"].as_array().unwrap().len();
        assert!((1..20).contains(&left));
        assert_eq!(rest["second"], json!(items(left)));
        assert_eq!(rest["kept"], "always");
        assert_eq!(lines.len(), 3);
        assert!(lines[1].contains("only the first 0 of 20 under `first` are here"));
        assert!(lines[2].contains(&format!(
            "only the first {left} of 20 under `second` are here"
        )));
    }

    #[test]
    fn what_has_to_be_said_is_the_last_thing_cut() {
        let said =
            "This answer was cut to fit 100 characters: only what has to be said with it is here.";
        assert_eq!(shaped().text(100), (format!("{said}\na line"), true));
        let (text, cut) = shaped().text(40);
        assert_eq!(
            (text.as_str(), cut),
            ("This answer was cut to fit 40 characters", true)
        );
    }

    #[test]
    fn what_an_agent_sends_is_read_as_the_tools_take_it() {
        let sent = json!({ "a": null, "b": true, "c": 5, "d": -2.5, "e": "text", "f": [1, "two"], "g": { "h": 1 } });
        let asked = asked(sent.as_object().unwrap());
        assert_eq!(asked.get("a"), Some(&Value::Null));
        assert_eq!(asked.get("b"), Some(&Value::Bool(true)));
        assert_eq!(asked.get("c"), Some(&Value::Int(5)));
        assert_eq!(asked.get("d"), Some(&Value::Float(-2.5)));
        assert_eq!(asked.get("e"), Some(&Value::String("text".into())));
        assert_eq!(
            asked.get("f"),
            Some(&Value::List(vec![Value::Int(1), "two".into()]))
        );
        // And what is held goes back as it was sent.
        assert_eq!(properties(&asked), sent);
        assert_eq!(
            word(&"OtherPeople".parse::<Name>().unwrap()),
            "other_people"
        );
    }

    /// A name that prints as it is written, as an enum's does.
    struct Name(String);
    impl std::str::FromStr for Name {
        type Err = ();
        fn from_str(s: &str) -> Result<Self, ()> {
            Ok(Name(s.into()))
        }
    }
    impl Debug for Name {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str(&self.0)
        }
    }
}
