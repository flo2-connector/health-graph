use words::{neutral_id, personal};

#[test]
fn personal_wording_is_seen() {
    for bad in [
        "My mom takes turmeric",
        "I took magnesium and slept",
        "Write to a.b@example.com",
        "Call 202-555-0100",
    ] {
        assert!(personal(bad).is_some(), "{bad}");
    }
}

#[test]
fn medical_wording_is_not() {
    for fine in [
        "Exercise and Parkinson's disease",
        "Collagen type I in skin",
        "Mother-to-child transmission",
        "10.1000/631-555",
    ] {
        assert_eq!(personal(fine), None, "{fine}");
    }
}

/// A KNOWN GAP, kept here so that it is not forgotten.
#[test]
fn a_bare_name_gets_through() {
    assert_eq!(personal("Fred has high blood pressure"), None);
}

#[test]
fn a_contributor_is_a_number() {
    assert!(neutral_id("c-0001"));
    for bad in ["fred", "c-12", "c-fred1", ""] {
        assert!(!neutral_id(bad), "{bad}");
    }
}
