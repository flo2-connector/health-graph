use grading::{Evidence, Side, VERSION, falls_to, needs_agreement, refusal, weigh};

fn e(side: Side, study: &str) -> Evidence {
    Evidence {
        side,
        counts: true,
        complete: true,
        studies: vec![study.into()],
    }
}

#[test]
fn supported_needs_two_studies_and_not_two_papers() {
    let one = weigh(&[e(Side::For, "a"), e(Side::For, "a")]);
    assert!(refusal("supported", &one).unwrap().contains("1 separate"));
    assert_eq!(refusal("promising", &one), None);
    assert_eq!(
        refusal("supported", &weigh(&[e(Side::For, "a"), e(Side::For, "b")])),
        None
    );
}

/// HOLE 1 of 2026-12-31: studies that found the opposite carried a claim to supported.
#[test]
fn findings_against_never_carry_a_claim() {
    let against = weigh(&[e(Side::Against, "a"), e(Side::Against, "b")]);
    assert!(refusal("supported", &against).is_some());
    assert!(refusal("promising", &against).is_some());
    assert_eq!(refusal("not_supported", &against), None);
}

#[test]
fn a_dispute_is_said_and_caps_the_grade() {
    let both = weigh(&[e(Side::For, "a"), e(Side::For, "b"), e(Side::Against, "c")]);
    assert!(both.disputed);
    assert!(refusal("supported", &both).unwrap().contains("disagree"));
    assert_eq!(refusal("promising", &both), None);
    assert!(weigh(&[e(Side::For, "a"), e(Side::Neither, "b")]).disputed);
}

#[test]
fn what_does_not_count_and_what_is_incomplete() {
    let mut a = e(Side::For, "a");
    a.counts = false;
    assert!(refusal("promising", &weigh(&[a])).is_some());
    let mut b = e(Side::For, "b");
    b.complete = false;
    let w = weigh(&[b, e(Side::For, "c")]);
    assert!(refusal("supported", &w).is_some());
    assert_eq!(refusal("promising", &w), None);
}

#[test]
fn lost_support_reads_untested() {
    assert_eq!(falls_to("supported", &weigh(&[])), Some("untested"));
    assert_eq!(falls_to("not_supported", &weigh(&[])), Some("untested"));
    assert_eq!(
        falls_to("not_supported", &weigh(&[e(Side::For, "a")])),
        Some("untested")
    );
    assert_eq!(
        falls_to("supported", &weigh(&[e(Side::For, "a")])),
        Some("promising")
    );
    assert_eq!(falls_to("untested", &weigh(&[])), None);
}

#[test]
fn saying_more_needs_a_second_person_and_saying_less_does_not() {
    for (from, to) in [
        ("untested", "promising"),
        ("promising", "supported"),
        ("untested", "not_supported"),
        ("not_supported", "promising"),
    ] {
        assert!(needs_agreement(from, to), "{from} to {to}");
    }
    for (from, to) in [
        ("supported", "promising"),
        ("promising", "untested"),
        ("supported", "supported"),
    ] {
        assert!(!needs_agreement(from, to), "{from} to {to}");
    }
    assert!(VERSION.starts_with("grading-"));
}
