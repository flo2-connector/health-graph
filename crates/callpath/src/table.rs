//! The one table of tools: what each is called, what it is for, what it takes, and whether it only reads. Every door
//! offers the tools from here, so a tool is described once.

use graph::Properties;
use serde_json::{Value as Json, json};

use crate::shaped::{self, Shaped};
use crate::{Caller, Serves};

type Run = fn(&Serves<'_>, &Caller, &str, &Properties) -> Result<Shaped, String>;

/// One tool an agent can call.
#[derive(Debug, Clone)]
pub struct Tool {
    pub name: &'static str,
    /// What it is for, as an agent is told.
    pub what_for: &'static str,
    /// It writes nothing. A tool that writes needs a sign-in that may write.
    pub only_reads: bool,
    takes: fn() -> Json,
    pub(crate) run: Run,
}

impl Tool {
    /// What it takes, as a JSON Schema of an object.
    pub fn takes(&self) -> Json {
        (self.takes)()
    }
}

fn object(properties: Json, required: &[&str]) -> Json {
    json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
}

fn text(description: &str) -> Json {
    json!({ "type": "string", "description": description })
}

fn one_of(values: &[&str], description: &str) -> Json {
    json!({ "type": "string", "enum": values, "description": description })
}

fn whole(least: i64, most: i64, description: &str) -> Json {
    json!({ "type": "integer", "minimum": least, "maximum": most, "description": description })
}

const KINDS: [&str; 4] = ["Substance", "Factor", "BodyPart", "Outcome"];

fn find_takes() -> Json {
    object(
        json!({
            "name": text("The name to look for, or a part of it. Letter case and spacing do not matter."),
            "type": one_of(&KINDS, "Look among things of this kind only."),
        }),
        &["name"],
    )
}

fn read_takes() -> Json {
    object(
        json!({ "id": text("The id of any record, such as sub:psilocybin or a finding's id.") }),
        &["id"],
    )
}

fn follow_takes() -> Json {
    object(
        json!({
            "from": text("The id of a Substance, a Factor or a BodyPart: where to start. `find` gives ids."),
            "sex": one_of(&["men", "women"], "A group in the research to answer for. Never a person."),
            "age": whole(0, 130, "An age in whole years of the group to answer for. Never a person's."),
            "steps": whole(0, 6, "How long a path may be. Left out, it is 6."),
        }),
        &["from"],
    )
}

fn cautions_takes() -> Json {
    object(
        json!({
            "first": text("The id of a Substance or a Factor. `find` gives ids."),
            "second": text("The id of another Substance or Factor."),
        }),
        &["first", "second"],
    )
}

/// A thing a finding is about or acts on: one that is held, by its id, or one to make.
fn thing(what: &str) -> Json {
    json!({
        "type": "object",
        "description": format!(
            "{what} Either {{\"id\": ...}} for a thing that is held (`find` gives ids), or a `type` and a `name` with what is known of it, to make it. A name that is held already is offered back and not made twice."
        ),
        "properties": {
            "id": text("The id of a thing that is held. Then nothing else is given."),
            "type": one_of(&KINDS, "The kind of thing to make."),
            "name": text("Its name: the exact thing studied. An extract and the compound in it are two things."),
            "kind": one_of(
                &["compound", "extract", "whole_species", "nutrient", "food", "medicine", "blend"],
                "For a Substance.",
            ),
            "made_from": text("For a Substance: the species and the part."),
            "size": one_of(&["system", "organ", "tissue", "process", "molecule"], "For a BodyPart."),
            "unit": text("For an Outcome: such as mm Hg."),
            "better": one_of(&["lower", "higher", "depends"], "For an Outcome."),
            "measures": { "type": "object", "description": "For an Outcome: the BodyPart it is a measure of, given as a thing is." },
            "no_single_part": { "type": "boolean", "description": "For an Outcome that measures no one part of the body." },
            "description": text("What it is, in a sentence."),
            "different_from": { "type": "array", "items": { "type": "string" }, "description": "Ids of things held under this name that are not this one." },
        },
    })
}

fn propose_takes() -> Json {
    let number = |description: &str| json!({ "type": "number", "description": description });
    object(
        json!({
            "doi": text("The paper's DOI. Give this or `pubmed_id`, one of the two. It is looked up, and a number no register holds is refused."),
            "pubmed_id": text("The paper's PubMed id."),
            "study_kind": one_of(
                &[
                    "systematic_review", "randomized_trial", "other_trial", "cohort", "case_control", "cross_sectional",
                    "case_report", "animal_study", "lab_study", "official_guidance",
                ],
                "What kind of research the paper is.",
            ),
            "read": one_of(&["abstract_only", "full_text"], "How much of the paper was read to make this finding."),
            "funder": text("Who paid for the research, or `not stated`."),
            "study_name": text("The name of the study, when it has one."),
            "registration": text("Its trial registry number, when it has one."),
            "about": thing("The thing that acts: a Substance, a Factor or a BodyPart."),
            "on": thing("What it acts on."),
            "amount": text("With the direction `contains` only: how much, as the paper gives it."),
            "statement": text("What the paper reports, in one sentence, no more strongly than the paper says it."),
            "wording": one_of(&["linked_with", "changes", "safety_signal"], "`changes` needs a trial or a review. `safety_signal` is harm somebody noticed."),
            "direction": one_of(
                &["raises", "lowers", "no_effect", "mixed", "acts_on", "contains", "part_of"],
                "`contains` and `part_of` say what a thing is made of.",
            ),
            "seen_in": one_of(&["cells", "animals", "people", "the_thing_itself"], "Where it was seen."),
            "holds_for": text("When the research was done, such as 2012 to 2019, or `not stated`."),
            "who_was_studied": text("The group studied. Never an individual."),
            "sex_studied": one_of(&["men", "women", "both", "not_stated"], "Of the people studied."),
            "age_youngest": whole(0, 130, "In whole years, of the people studied."),
            "age_oldest": whole(0, 130, "In whole years."),
            "ages_not_stated": { "type": "boolean", "description": "True when the paper gives no ages." },
            "reported_apart": one_of(
                &["neither", "by_sex", "by_age", "by_sex_and_age", "not_stated"],
                "Whether the paper reports its result for each sex or age group apart.",
            ),
            "left_out": text("Who the study left out, or `not stated`."),
            "studied_in": text("For cells, animals or the thing itself: the cells, the species or the sample."),
            "how_many": whole(1, 100_000_000, "How many were studied."),
            "exposure": text("The dose or amount."),
            "given_as": text("The form it was given in, or `not stated`."),
            "setting": text("The care around it, or `not stated`."),
            "compared_with": text("What it was compared with."),
            "duration": text("For how long."),
            "other_explanations": text("What else could explain it, and what was accounted for."),
            "effect": number("The size of the effect, in the outcome's unit."),
            "effect_low": number("The low end of its interval."),
            "effect_high": number("The high end."),
        }),
        &[
            "about",
            "on",
            "statement",
            "wording",
            "direction",
            "seen_in",
            "holds_for",
        ],
    )
}

fn said<T, E: ToString>(answer: Result<T, E>, shape: fn(T) -> Shaped) -> Result<Shaped, String> {
    answer.map(shape).map_err(|e| e.to_string())
}

/// Every tool, in the order an agent is shown them.
pub fn table() -> Vec<Tool> {
    vec![
        Tool {
            name: "find",
            what_for: "Find the things held under a name: substances, factors of life, parts and processes of the body, and outcomes. It gives the id of each, which the other tools take. Nothing found means that nothing is held here under that name, and not that there is no such thing.",
            only_reads: true,
            takes: find_takes,
            run: |serves, _, _, asked| {
                said(tools::find(asked, &*serves.design.view()), shaped::found)
            },
        },
        Tool {
            name: "read_record",
            what_for: "Read one record as it is held: what it says, what the rules of its kind say beside it (for a finding, how its source stands and what it does not say), and what it is linked to.",
            only_reads: true,
            takes: read_takes,
            run: |serves, _, _, asked| {
                said(
                    tools::read_record(asked, &*serves.design.view()),
                    shaped::held,
                )
            },
        },
        Tool {
            name: "follow",
            what_for: "Follow what the findings held here say follows from one thing, step by step: what it contains, what that acts on, and what is measured there. Each path names its weakest step. It is a lead from research and no proof, and never advice for a person. Say with any answer what the answer tells you has to be said.",
            only_reads: true,
            takes: follow_takes,
            run: |serves, _, _, asked| {
                said(
                    tools::follow(asked, &*serves.design.view()),
                    shaped::followed,
                )
            },
        },
        Tool {
            name: "cautions",
            what_for: "Show the cautions the findings held here raise for two things taken together: both push one thing the same way, or one slows or speeds what the body handles the other with. No caution found never means that the two are safe together. It works out no amount and gives no advice: whoever prescribed a medicine is the one to ask. Say with any answer what the answer tells you has to be said.",
            only_reads: true,
            takes: cautions_takes,
            run: |serves, _, _, asked| {
                said(
                    tools::cautions(asked, &*serves.design.view()),
                    shaped::cautioned,
                )
            },
        },
        Tool {
            name: "propose_finding",
            what_for: "Look a published paper up by its number and save one finding from it, unreviewed, with its source and its study. The registers are asked whether the paper exists and whether it was retracted or corrected. Give what the paper says of a group in the research, and nothing of any person: no name, no condition, no medicine of somebody. Use `find` first, so that a thing already held is given by its id.",
            only_reads: false,
            takes: propose_takes,
            run: |serves, caller, day, asked| {
                let facts = caller.facts();
                let saved = tools::propose_finding(asked, day, serves.web, serves.design, &facts);
                said(saved, shaped::proposed)
            },
        },
    ]
}
