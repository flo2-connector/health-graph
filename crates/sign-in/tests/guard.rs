//! `sign-in` is machinery any host may put in front of its door: it uses no module of health-graph, says nothing of the
//! health graph, and keeps the terms its code came under.

use std::path::Path;

use sha2::Digest as _;

/// The Apache License 2.0 as this code came with it, by its SHA-256.
const APACHE_2: &str = "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30";

#[test]
fn it_uses_no_module_and_names_none() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert!(!manifest.contains("path ="), "it depends on a module here");
    let depends = manifest.split("[dependencies]").nth(1).unwrap();
    assert!(
        !depends.contains(".workspace"),
        "it depends on a module here"
    );
    for entry in std::fs::read_dir(root.join("src")).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap().to_lowercase();
        for word in ["health", "finding", "caution"] {
            // The code alone: its comments say where it is from, and the checks inside a file name an address.
            let code = text.split("#[cfg(test)]").next().unwrap();
            let code = code.lines().filter(|l| !l.trim_start().starts_with("//"));
            let code = code.collect::<Vec<_>>().join("\n");
            assert!(!code.contains(word), "{}: {word}", path.display());
        }
    }
}

#[test]
fn it_keeps_the_terms_its_code_came_under() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert!(manifest.contains("license = \"Apache-2.0\""));
    let terms = std::fs::read(root.join("LICENSE")).unwrap();
    let hash: String = sha2::Sha256::digest(&terms)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(hash, APACHE_2, "the licence is not the text it came with");
    let from = std::fs::read_to_string(root.join("PROVENANCE.md")).unwrap();
    assert!(from.contains("reflow2"), "it does not say where it is from");
}
