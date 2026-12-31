//! Says which grade the evidence under a claim allows. It is handed what each finding amounts to, reads no record, and
//! uses no module, so the rules of grading can be read, tried and changed here alone.

use std::collections::BTreeSet;

/// Moves when what a grade needs moves.
pub const VERSION: &str = "grading-2";

/// How a finding stands to the claim it is under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    For,
    Against,
    /// Mixed results: it speaks for neither side, and shows that the matter is not settled.
    Neither,
}

/// One finding under a claim, as far as a grade is concerned.
#[derive(Debug, Clone)]
pub struct Evidence {
    pub side: Side,
    /// Accepted, seen in people, not a safety signal, and from a source that is sound.
    pub counts: bool,
    /// Nothing it should say is missing.
    pub complete: bool,
    /// The studies behind it. Two papers on one study name the same one.
    pub studies: Vec<String>,
}

/// What stands under a claim, worked out once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Weight {
    pub findings_for: usize,
    pub findings_against: usize,
    /// Separate studies with a complete finding for the claim.
    pub studies_for: usize,
    /// Findings pull both ways, or are mixed.
    pub disputed: bool,
}

pub fn weigh(evidence: &[Evidence]) -> Weight {
    let counted = || evidence.iter().filter(|e| e.counts);
    let on = |side: Side| counted().filter(|e| e.side == side).count();
    let studies: BTreeSet<&String> = counted()
        .filter(|e| e.side == Side::For && e.complete)
        .flat_map(|e| &e.studies)
        .collect();
    let (findings_for, findings_against) = (on(Side::For), on(Side::Against));
    Weight {
        findings_for,
        findings_against,
        studies_for: studies.len(),
        disputed: (findings_for > 0 && findings_against > 0) || on(Side::Neither) > 0,
    }
}

/// Why this grade is not earned, or nothing.
pub fn refusal(grade: &str, w: &Weight) -> Option<String> {
    let earned = match grade {
        "supported" => w.studies_for >= 2 && !w.disputed,
        "promising" => w.findings_for >= 1,
        "not_supported" => w.findings_against > w.findings_for,
        _ => true,
    };
    let dispute = if w.disputed {
        ", and they disagree"
    } else {
        ""
    };
    (!earned).then(|| {
        format!(
            "`{grade}` is not earned: {} finding(s) for and {} against, in people from sound sources, {} separate complete studies for{dispute}",
            w.findings_for, w.findings_against, w.studies_for
        )
    })
}

/// The grade a claim falls to when its own is no longer earned, or nothing when it still is.
/// Lost support reads untested and never not supported: data that was made up does not show the opposite.
pub fn falls_to(grade: &str, w: &Weight) -> Option<&'static str> {
    refusal(grade, w)?;
    Some(if grade == "supported" && w.findings_for >= 1 {
        "promising"
    } else {
        "untested"
    })
}

/// Whether going from one grade to another needs a second person. Going down does not; anything that says more does.
pub fn needs_agreement(from: &str, to: &str) -> bool {
    !(from == to
        || matches!(to, "untested" | "not_checked")
        || (from == "supported" && to == "promising"))
}
