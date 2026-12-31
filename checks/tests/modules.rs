//! The KPP: the number of modules that cannot be tested alone, which is to be 0. And the layers, as `modules.txt` has them.
//!
//! A module is tested alone when its own tests reach what is below only through a stand-in, or through a plain module.
//! `schema` is plain: data fixed when the program is built. So are `words` and `grading`: functions of what they are
//! handed, which hold nothing and use nothing. The shared modules' own check draws the same line.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// Modules of functions of their arguments alone. One is plain only while it uses no module and keeps nothing.
const PLAIN: [&str; 2] = ["words", "grading"];
/// What opens or is the real `graph` or anything below it.
const REAL: [&str; 7] = [
    "Design::open",
    "Design::from_store",
    "graph::Design",
    "Place::",
    "OpenMode",
    "store::",
    "checks::",
];
const MOST_NOT_ALONE: usize = 0;

fn read(path: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(path))
        .unwrap_or_else(|e| panic!("{path}: {e}"))
}
/// Each file of Rust under a folder, without its comments.
fn code(folder: &str) -> String {
    let at = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(folder);
    let mut all = String::new();
    for entry in fs::read_dir(at).unwrap_or_else(|e| panic!("{folder}: {e}")) {
        let path = entry.unwrap().path();
        assert!(
            !path.is_dir(),
            "{} is a folder this check does not read",
            path.display()
        );
        if path.extension().is_some_and(|e| e == "rs") {
            all.extend(
                fs::read_to_string(path)
                    .unwrap()
                    .lines()
                    .filter(|l| !l.trim_start().starts_with("//"))
                    .map(|l| format!("{l}\n")),
            );
        }
    }
    all
}
fn listed() -> Vec<(String, BTreeSet<String>)> {
    let lines = read("modules.txt");
    let entries = lines
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty());
    entries
        .map(|l| {
            let mut parts = l.split(':').map(str::trim);
            let name = parts.next().unwrap().to_string();
            let uses = parts
                .next()
                .expect("what it uses")
                .split_whitespace()
                .map(Into::into)
                .collect();
            assert!(
                parts.next().is_some_and(|job| !job.is_empty()),
                "{name} says no job"
            );
            (name, uses)
        })
        .collect()
}
/// The sections of a manifest, with the names in each.
fn manifest(module: &str) -> BTreeMap<String, Vec<String>> {
    let mut sections: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut now = String::new();
    for line in read(&format!("crates/{module}/Cargo.toml"))
        .lines()
        .map(str::trim)
    {
        if line.starts_with('[') {
            now = line.trim_matches(['[', ']']).to_string();
        } else if let Some((name, _)) = line.split_once('=').filter(|_| !line.starts_with('#')) {
            let name = name.trim().split('.').next().unwrap().to_string();
            sections.entry(now.clone()).or_default().push(name);
        }
    }
    sections
}
/// Why a module is not tested alone, or nothing. `offers` is its `lib.rs`, where all it offers stands.
fn not_alone(
    module: &str,
    uses: &BTreeSet<String>,
    source: &str,
    offers: &str,
    tests: &str,
) -> Option<String> {
    if !tests.contains("#[test]") && !tests.contains("every_case!") {
        return Some(format!("{module} has no test of its own"));
    }
    if let Some(real) = REAL
        .iter()
        .find(|r| source.contains(**r) || tests.contains(**r))
    {
        return Some(format!("{module} names {real}, which is real"));
    }
    if uses.contains("graph") && !tests.contains("graph::stand_in") {
        return Some(format!("{module} is not tried on the stand-in of `graph`"));
    }
    let offered = offers
        .lines()
        .filter_map(|l| l.strip_prefix("pub fn "))
        .filter_map(|l| l.split(['(', '<']).next());
    offered
        .into_iter()
        .find(|f| !tests.contains(*f))
        .map(|f| format!("{module}::{f} is asked by no test of {module}"))
}

#[test]
fn every_crate_is_on_the_list_and_every_entry_is_a_crate() {
    let crates: BTreeSet<String> =
        fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
    assert_eq!(crates, listed().into_iter().map(|(name, _)| name).collect());
}

#[test]
fn a_module_uses_exactly_what_its_entry_lists_and_only_what_is_below() {
    let mut below: BTreeSet<String> = ["schema", "graph", "store", "views", "search"]
        .map(Into::into)
        .into();
    for (module, uses) in listed() {
        let depends: BTreeSet<String> = manifest(&module)
            .remove("dependencies")
            .unwrap_or_default()
            .into_iter()
            .collect();
        assert_eq!(depends, uses, "{module}");
        assert!(uses.is_subset(&below), "{module} uses something above it");
        below.insert(module);
    }
}

#[test]
fn a_plain_module_uses_nothing_and_keeps_nothing() {
    let listed: BTreeMap<_, _> = listed().into_iter().collect();
    for module in PLAIN {
        assert!(listed[module].is_empty(), "{module} uses a module");
        let source = code(&format!("crates/{module}/src"));
        for holds in [
            "\nstatic ",
            "\npub static ",
            "Mutex",
            "Cell",
            "std::fs",
            "std::net",
            "std::env",
            "std::time",
        ] {
            assert!(
                !source.contains(holds),
                "{module} holds or reads something: {holds}"
            );
        }
    }
}

#[test]
fn no_more_modules_than_the_limit_cannot_be_tested_alone() {
    let mut cannot = vec![];
    for (module, uses) in listed() {
        let mut tests = code(&format!("crates/{module}/tests"));
        if tests.contains("cases/mod.rs") {
            tests += &code("checks/tests/cases");
        }
        cannot.extend(not_alone(
            &module,
            &uses,
            &code(&format!("crates/{module}/src")),
            &read(&format!("crates/{module}/src/lib.rs")),
            &tests,
        ));
    }
    println!("modules_not_testable_alone = {}", cannot.len());
    assert_eq!(cannot.len(), MOST_NOT_ALONE, "{cannot:#?}");
}

#[test]
fn the_stand_in_is_built_for_tests_only() {
    for (module, _) in listed() {
        let manifest = read(&format!("crates/{module}/Cargo.toml"));
        let normal = manifest
            .lines()
            .filter(|l| !l.starts_with('#'))
            .take_while(|l| *l != "[dev-dependencies]")
            .collect::<String>();
        assert!(!normal.contains("stand-in"), "{module}");
    }
}

/// The check itself, on made-up modules it must fault.
#[test]
fn the_check_sees_a_module_that_is_not_alone() {
    let on = |uses: &[&str]| uses.iter().map(|u| u.to_string()).collect::<BTreeSet<_>>();
    let ok = "use graph::stand_in::StandInDesign; #[test] fn t() { ask() }";
    assert_eq!(
        not_alone("m", &on(&["graph"]), "", "pub fn ask() {}", ok),
        None
    );
    assert!(
        not_alone(
            "m",
            &on(&["graph"]),
            "",
            "pub fn ask() {}",
            "#[test] fn t() { ask() }"
        )
        .unwrap()
        .contains("stand-in")
    );
    assert!(
        not_alone("m", &on(&[]), "", "pub fn ask() {}", "")
            .unwrap()
            .contains("no test")
    );
    assert!(
        not_alone(
            "m",
            &on(&["graph"]),
            "",
            "pub fn ask() {}",
            &format!("{ok} Design::open()")
        )
        .unwrap()
        .contains("real")
    );
    assert!(
        not_alone("m", &on(&[]), "", "pub fn ask() {}\npub fn other() {}", ok)
            .unwrap()
            .contains("m::other")
    );
}
