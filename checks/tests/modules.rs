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
/// One line of `modules.txt`.
struct Entry {
    name: String,
    /// Agreed, with no crate yet.
    planned: bool,
    uses: BTreeSet<String>,
    /// Libraries that are no module of ours.
    outside: BTreeSet<String>,
}
fn entries(lines: &str) -> Vec<Entry> {
    let entries = lines
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty());
    entries
        .map(|l| {
            let parts: Vec<&str> = l.split(':').map(str::trim).collect();
            let [name, uses, outside, job] = parts[..] else {
                panic!("four parts: {l}")
            };
            assert!(!job.is_empty(), "{name} says no job");
            let words = |part: &str| part.split_whitespace().map(Into::into).collect();
            let planned = name.strip_prefix("planned ").map(str::trim);
            Entry {
                name: planned.unwrap_or(name).into(),
                planned: planned.is_some(),
                uses: words(uses),
                outside: words(outside),
            }
        })
        .collect()
}
fn listed() -> Vec<Entry> {
    entries(&read("modules.txt"))
}
fn built() -> Vec<Entry> {
    listed().into_iter().filter(|e| !e.planned).collect()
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
/// Why an entry does not hold, or nothing. `depends` is what its manifest names, `below` the modules under it, and
/// `modules` every module there is.
fn misfit(
    entry: &Entry,
    depends: Option<&BTreeSet<String>>,
    below: &BTreeSet<String>,
    modules: &BTreeSet<String>,
) -> Option<String> {
    let name = &entry.name;
    if !entry.uses.is_subset(below) {
        return Some(format!("{name} uses something that is no module below it"));
    }
    if let Some(module) = entry.outside.intersection(modules).next() {
        return Some(format!(
            "{name} lists {module} as outside, and it is a module"
        ));
    }
    let lists: BTreeSet<String> = entry.uses.union(&entry.outside).cloned().collect();
    depends
        .filter(|d| **d != lists)
        .map(|d| format!("{name} is built with {d:?} and lists {lists:?}"))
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
fn every_crate_is_on_the_list_and_every_entry_is_a_crate_or_planned() {
    let crates: BTreeSet<String> =
        fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
    assert_eq!(
        crates,
        built().into_iter().map(|e| e.name).collect(),
        "a crate that is there is not `planned`"
    );
    let names: BTreeSet<String> = listed().into_iter().map(|e| e.name).collect();
    assert_eq!(names.len(), listed().len(), "a module is listed once");
}

#[test]
fn a_module_uses_exactly_what_its_entry_lists_and_only_what_is_below() {
    let mut below: BTreeSet<String> = ["schema", "graph", "store", "views", "search"]
        .map(Into::into)
        .into();
    let modules: BTreeSet<String> = below
        .iter()
        .cloned()
        .chain(listed().into_iter().map(|e| e.name))
        .collect();
    for entry in listed() {
        let depends = (!entry.planned).then(|| {
            let mut sections = manifest(&entry.name);
            // Any other table of dependencies would hide one from this check.
            let odd = sections.keys().find(|s| {
                s.contains("dependencies")
                    && !["dependencies", "dev-dependencies"].contains(&s.as_str())
            });
            assert_eq!(odd, None, "{}", entry.name);
            sections
                .remove("dependencies")
                .unwrap_or_default()
                .into_iter()
                .collect()
        });
        assert_eq!(misfit(&entry, depends.as_ref(), &below, &modules), None);
        below.insert(entry.name);
    }
}

#[test]
fn a_plain_module_uses_nothing_and_keeps_nothing() {
    let built: BTreeMap<_, _> = built().into_iter().map(|e| (e.name.clone(), e)).collect();
    for module in PLAIN {
        assert!(
            built[module].uses.is_empty() && built[module].outside.is_empty(),
            "{module} uses something"
        );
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
    for Entry {
        name: module, uses, ..
    } in built()
    {
        let mut tests = code(&format!("crates/{module}/tests"));
        for folder in ["cases", "proposals"] {
            if tests.contains(&format!("{folder}/mod.rs")) {
                tests += &code(&format!("checks/tests/{folder}"));
            }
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
    for Entry { name: module, .. } in built() {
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

/// The same for the list, on made-up entries.
#[test]
fn the_check_sees_an_entry_that_does_not_hold() {
    let on = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<BTreeSet<_>>();
    let (below, modules) = (on(&["low", "graph"]), on(&["low", "graph", "m", "high"]));
    let why = |line: &str, depends: Option<&[&str]>| {
        misfit(
            &entries(line)[0],
            depends.map(on).as_ref(),
            &below,
            &modules,
        )
        .unwrap_or_default()
    };
    assert_eq!(why("m : low : json : a job", Some(&["low", "json"])), "");
    assert!(why("m : low : : a job", Some(&["low", "json"])).contains("is built with"));
    assert!(why("m : low : json : a job", Some(&["low"])).contains("is built with"));
    assert!(why("m : : low : a job", Some(&["low"])).contains("it is a module"));
    // An entry with no crate yet is held to the layers all the same.
    assert!(entries("planned m : low : : a job")[0].planned);
    assert_eq!(why("planned m : low : json : a job", None), "");
    assert!(why("planned m : high : : a job", None).contains("no module below"));
    assert!(why("planned m : : high : a job", None).contains("it is a module"));
}
