//! Says whether a text speaks of a person. It knows nothing of records, and uses no module.
//!
//! A floor, not a guarantee: it cannot know a bare name. "Fred has high blood pressure" gets through, and whoever
//! confirms a finding has to catch it.

/// Why this text may not be kept, or nothing.
pub fn personal(prose: &str) -> Option<&'static str> {
    let lower = prose.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !(c.is_alphanumeric() || "'@.-".contains(c)))
        .map(|w| w.trim_matches(['.', '-', '\'']))
        .filter(|w| !w.is_empty())
        .collect();
    let own = [
        "my", "mine", "myself", "i'm", "i've", "mom", "grandma", "grandpa",
    ];
    if words.iter().any(|w| own.contains(w)) {
        return Some("speaks of the person asking or their family");
    }
    let did = [
        "am", "was", "have", "had", "take", "took", "ate", "feel", "felt", "tried", "use", "used",
    ];
    if words.windows(2).any(|w| w[0] == "i" && did.contains(&w[1])) {
        return Some("speaks of the person asking");
    }
    if words.iter().any(|w| {
        w.split_once('@')
            .is_some_and(|(a, b)| !a.is_empty() && b.contains('.'))
    }) {
        return Some("holds an email address");
    }
    words
        .iter()
        .any(|w| phone(w))
        .then_some("holds a phone number")
}

fn phone(word: &str) -> bool {
    let parts: Vec<&str> = word.split(['-', '.']).collect();
    let lengths: Vec<usize> = parts.iter().map(|p| p.len()).collect();
    lengths == [3, 3, 4] && parts.iter().all(|p| p.chars().all(|c| c.is_ascii_digit()))
}

/// A contributor is a number, never a name: `c-` and at least four digits.
pub fn neutral_id(id: &str) -> bool {
    id.strip_prefix("c-")
        .is_some_and(|n| n.len() >= 4 && n.chars().all(|c| c.is_ascii_digit()))
}
