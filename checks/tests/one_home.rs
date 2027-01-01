//! A rule many readers apply has one home (the shared design guide, G4). How far a finding can be leaned on is said in
//! `kinds`, by `Footing`. A tool that reads a finding's state or a source's standing for itself has gone round it, and
//! fails here.

use std::fs;
use std::path::Path;

/// The files of `tools` that write a source's standing or name what a caller may not set, and so spell them.
const WRITERS: [&str; 2] = ["standing.rs", "propose_finding.rs"];
/// What only `kinds` weighs: the two properties, and the values a reader would compare them with.
const WEIGHED: [&str; 7] = [
    "\"state\"",
    "\"standing\"",
    "\"accepted\"",
    "\"rejected\"",
    "\"retracted\"",
    "\"questioned\"",
    "\"not_checked\"",
];

/// What a file reads for itself, outside its comments, or nothing.
fn goes_round(code: &str) -> Option<&'static str> {
    let lines = code.lines().filter(|l| !l.trim_start().starts_with("//"));
    let code = lines.collect::<Vec<_>>().join("\n");
    WEIGHED.into_iter().find(|w| code.contains(w))
}

#[test]
fn no_tool_weighs_a_finding_for_itself() {
    let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/tools/src");
    let mut read = vec![];
    for entry in fs::read_dir(at).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if WRITERS.contains(&name.as_str()) {
            continue;
        }
        let found = goes_round(&fs::read_to_string(&path).unwrap());
        assert_eq!(
            found, None,
            "{name} reads it for itself: ask kinds::Footing"
        );
        read.push(name);
    }
    for tool in ["follow.rs", "cautions.rs", "weighed.rs"] {
        assert!(read.contains(&tool.to_string()), "{tool} in {read:?}");
    }
}

#[test]
fn the_check_sees_a_tool_that_goes_round() {
    let round = "if text(source, \"standing\") == \"good\" {";
    assert_eq!(goes_round(round), Some("\"standing\""));
    assert_eq!(
        goes_round("let gone = state == \"rejected\";"),
        Some("\"rejected\"")
    );
    let asks = "// its \"state\" is said in kinds\nlet footing = Footing::of(reader, finding)?;";
    assert_eq!(goes_round(asks), None);
}
