//! Whether a finding studied a group of people, such as men of about 45. This is about the groups in the research:
//! nothing here is kept, and nothing is about whoever asks.

use graph::Record;

use crate::text;

/// What a finding says of a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Studied {
    /// The group was among those studied.
    Yes,
    /// It was not: another sex, other ages, or no people at all.
    No,
    /// The finding does not say which sex or which ages were studied.
    NotSaid,
}

/// `sex` is `men` or `women`, and `age` is in whole years. Either can be left out, and then it is not asked.
pub fn studied(finding: &Record, sex: Option<&str>, age: Option<i64>) -> Studied {
    if text(finding, "seen_in") != "people" {
        return Studied::No;
    }
    let of_sex = match (sex, text(finding, "sex_studied")) {
        (None, _) | (_, "both") => Studied::Yes,
        (_, "" | "not_stated") => Studied::NotSaid,
        (Some(asked), held) if asked == held => Studied::Yes,
        _ => Studied::No,
    };
    let bound = |p: &str| finding.properties.get(p).and_then(|v| v.as_i64());
    let of_age = match (age, bound("age_youngest"), bound("age_oldest")) {
        (None, _, _) => Studied::Yes,
        (_, None, None) => Studied::NotSaid,
        (Some(age), youngest, oldest) => {
            if youngest.is_none_or(|y| y <= age) && oldest.is_none_or(|o| age <= o) {
                Studied::Yes
            } else {
                Studied::No
            }
        }
    };
    match (of_sex, of_age) {
        (Studied::No, _) | (_, Studied::No) => Studied::No,
        (Studied::NotSaid, _) | (_, Studied::NotSaid) => Studied::NotSaid,
        _ => Studied::Yes,
    }
}
