//! On real answers, kept in `answers/`, and on bad ones made up here. No network.

use std::cell::RefCell;

use lookup::{Answer, Gets, Notice, NoticeKind, Number, Paper, Reading, Register, Said, look_up};

const DAY: &str = "2026-12-31";
const CROSSREF: &str = "https://api.crossref.org/works/";
const SEARCH: &str =
    "https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esearch.fcgi?db=pubmed&retmode=json&term=";
const SUMMARY: &str =
    "https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esummary.fcgi?db=pubmed&retmode=json&id=";

/// Answers by how an address starts, and what was asked.
#[derive(Default)]
struct Kept {
    answers: Vec<(&'static str, Result<Answer, String>)>,
    asked: RefCell<Vec<String>>,
}
impl Gets for Kept {
    fn get(&self, address: &str) -> Result<Answer, String> {
        self.asked.borrow_mut().push(address.into());
        let answer = self
            .answers
            .iter()
            .find(|(start, _)| address.starts_with(start));
        answer
            .unwrap_or_else(|| panic!("nobody expected {address}"))
            .1
            .clone()
    }
}
fn with(status: u16, body: &str) -> Result<Answer, String> {
    Ok(Answer {
        status,
        body: body.into(),
    })
}
macro_rules! kept {
    ($name:literal) => {
        with(200, include_str!(concat!("../answers/", $name, ".json")))
    };
}
fn web(
    crossref: Result<Answer, String>,
    search: Result<Answer, String>,
    summary: Result<Answer, String>,
) -> Kept {
    Kept {
        answers: vec![(CROSSREF, crossref), (SEARCH, search), (SUMMARY, summary)],
        ..Kept::default()
    }
}
fn none_at_crossref() -> Result<Answer, String> {
    with(404, include_str!("../answers/crossref-none.txt"))
}
fn doi(text: &str) -> Number {
    Number::doi(text).unwrap()
}
fn said(reading: &Reading, register: Register) -> &Said {
    &reading
        .registers
        .iter()
        .find(|(r, _)| *r == register)
        .expect("it was asked")
        .1
}
fn paper(reading: &Reading, register: Register) -> &Paper {
    match said(reading, register) {
        Said::Found(paper) => paper,
        other => panic!("{register}: {other:?}"),
    }
}
fn could_not(reading: &Reading, register: Register) -> &str {
    match said(reading, register) {
        Said::CouldNotAsk(why) => why,
        other => panic!("{register}: {other:?}"),
    }
}
/// Kind, date and DOI of each notice.
fn short(paper: &Paper) -> Vec<(NoticeKind, &str, &str)> {
    let or = |t: &'static str| move || t;
    paper
        .notices
        .iter()
        .map(|n| {
            (
                n.kind,
                n.date.as_deref().unwrap_or_else(or("")),
                n.doi.as_deref().unwrap_or_else(or("")),
            )
        })
        .collect()
}

#[test]
fn a_retracted_paper_comes_with_its_notices() {
    let web = web(
        kept!("crossref-retracted"),
        kept!("pubmed-search-retracted"),
        kept!("pubmed-retracted"),
    );
    let reading = look_up(&doi("10.1016/S0140-6736(97)11096-0"), DAY, &web);
    assert_eq!(reading.day, DAY);
    let crossref = paper(&reading, Register::Crossref);
    assert_eq!(
        short(crossref),
        [
            (
                NoticeKind::Correction,
                "2004-03-06",
                "10.1016/s0140-6736(04)15715-2"
            ),
            (
                NoticeKind::Retraction,
                "2010-02-06",
                "10.1016/s0140-6736(10)60175-4"
            )
        ]
    );
    assert_eq!(crossref.notices[1].from, "Retraction Watch");
    let pubmed = paper(&reading, Register::PubMed);
    // The two registers do not call the notice of 2004 by the same name, and each is told as it is. A comment is no notice.
    assert_eq!(
        short(pubmed),
        [
            (
                NoticeKind::Retraction,
                "2004-03-06",
                "10.1016/s0140-6736(04)15715-2"
            ),
            (
                NoticeKind::Retraction,
                "2010-02-06",
                "10.1016/s0140-6736(10)60175-4"
            ),
            (
                NoticeKind::Concern,
                "2011-11",
                "10.1097/meg.0b013e328349d184"
            )
        ]
    );
    assert_eq!(
        (pubmed.year, pubmed.pubmed_id.as_deref()),
        (Some(1998), Some("9500320"))
    );

    let web = self::web(
        kept!("crossref-retracted-2"),
        kept!("pubmed-search-retracted-2"),
        kept!("pubmed-retracted-2"),
    );
    let reading = look_up(&doi("10.1021/am300292v"), DAY, &web);
    assert_eq!(
        short(paper(&reading, Register::Crossref)),
        [(
            NoticeKind::Retraction,
            "2019-07-26",
            "10.1021/acsami.9b11759"
        )]
    );
    assert_eq!(
        short(paper(&reading, Register::PubMed)),
        [(
            NoticeKind::Retraction,
            "2019-08-07",
            "10.1021/acsami.9b11759"
        )]
    );
}

#[test]
fn concern_and_a_newer_version_are_told_apart() {
    let web = web(
        kept!("crossref-concern"),
        kept!("pubmed-search-concern"),
        kept!("pubmed-concern"),
    );
    let reading = look_up(&doi("10.1159/000494475"), DAY, &web);
    let kinds = |r| {
        short(paper(&reading, r))
            .into_iter()
            .map(|n| (n.0, n.1))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        kinds(Register::Crossref),
        [
            (NoticeKind::Concern, "2021-04-01"),
            (NoticeKind::Retraction, "2022-04-30")
        ]
    );
    assert_eq!(
        kinds(Register::PubMed),
        [
            (NoticeKind::Concern, "2021"),
            (NoticeKind::Retraction, "2022-04-30")
        ]
    );

    // A review with a newer version: each register says so in its own words.
    let web = self::web(
        kept!("crossref-updated"),
        kept!("pubmed-search-updated"),
        kept!("pubmed-updated"),
    );
    let reading = look_up(&doi("10.1002/14651858.cd003620.pub2"), DAY, &web);
    let newer = |said_as: &str, from: &str| Notice {
        kind: NoticeKind::NewerVersion,
        said_as: said_as.into(),
        date: Some("2007-10-17".into()),
        doi: Some("10.1002/14651858.cd003620.pub3".into()),
        from: from.into(),
    };
    assert_eq!(
        paper(&reading, Register::Crossref).notices,
        [newer("new_version", "the publisher")]
    );
    assert_eq!(
        paper(&reading, Register::PubMed).notices,
        [newer("Update in", "PubMed")]
    );
}

#[test]
fn a_paper_with_no_notice_is_found_with_none() {
    let web = web(
        kept!("crossref-milk-thistle"),
        kept!("pubmed-search-milk-thistle"),
        kept!("pubmed-milk-thistle"),
    );
    let reading = look_up(&doi("10.1001/jama.2012.8265"), DAY, &web);
    for register in [Register::Crossref, Register::PubMed] {
        let paper = paper(&reading, register);
        assert!(
            paper
                .title
                .to_lowercase()
                .starts_with("effect of silymarin (milk thistle)"),
            "{}",
            paper.title
        );
        assert_eq!(
            (paper.year, paper.doi.as_deref()),
            (Some(2012), Some("10.1001/jama.2012.8265"))
        );
        assert_eq!(paper.notices, []);
    }
    assert!(
        paper(&reading, Register::PubMed)
            .kinds
            .contains(&"Randomized Controlled Trial".to_string())
    );
    let web = self::web(
        kept!("crossref-sound"),
        kept!("pubmed-search-sound"),
        kept!("pubmed-sound"),
    );
    let reading = look_up(&doi("10.1136/bjsports-2022-106503"), DAY, &web);
    assert!(
        [Register::Crossref, Register::PubMed]
            .iter()
            .all(|r| paper(&reading, *r).notices.is_empty())
    );
}

#[test]
fn a_pubmed_id_leads_to_both_registers() {
    let web = web(
        kept!("crossref-milk-thistle"),
        Err("not to be searched".into()),
        kept!("pubmed-milk-thistle"),
    );
    let reading = look_up(&Number::pubmed("22797645").unwrap(), DAY, &web);
    assert_eq!(
        paper(&reading, Register::Crossref).title,
        "Effect of Silymarin (Milk Thistle) on Liver Disease in Patients With Chronic Hepatitis C Unsuccessfully Treated With Interferon Therapy"
    );
    assert_eq!(
        paper(&reading, Register::PubMed).pubmed_id.as_deref(),
        Some("22797645")
    );
    // With no paper there is no DOI to ask Crossref about.
    let web = self::web(
        Err("not to be asked".into()),
        Err("not to be searched".into()),
        kept!("pubmed-none"),
    );
    let reading = look_up(&Number::pubmed("999999999").unwrap(), DAY, &web);
    assert_eq!(reading.registers, [(Register::PubMed, Said::NotHeld)]);
}

#[test]
fn an_invented_number_is_held_by_neither() {
    let web = web(
        none_at_crossref(),
        kept!("pubmed-search-none"),
        Err("not to be asked".into()),
    );
    let reading = look_up(&doi("10.1000/not-a-real-doi-zzz"), DAY, &web);
    assert_eq!(
        reading.registers,
        [
            (Register::Crossref, Said::NotHeld),
            (Register::PubMed, Said::NotHeld)
        ]
    );
}

/// The one mistake that must not be made: a register that is down reads as a paper that is not there, or as no notices.
#[test]
fn a_register_that_does_not_answer_says_nothing_about_the_paper() {
    let failed = [
        Err("no connection".to_string()),
        with(500, ""),
        // Reads as "nothing found" to whoever does not look at the status.
        with(503, include_str!("../answers/pubmed-search-none.json")),
        with(429, r#"{"error":"API rate limit exceeded","count":"4"}"#),
        with(200, r#"{"error":"API rate limit exceeded","count":"4"}"#),
        with(404, "<html>404 Not Found</html>"),
        with(404, ""),
        with(200, "<html>Please sign in to this network</html>"),
        with(200, "{}"),
        with(
            200,
            r#"{"esearchresult":{"ERROR":"Search Backend failed","idlist":[]}}"#,
        ),
        with(
            200,
            r#"{"message":{"DOI":"10.1001/jama.2012.8265","updated-by":"soon"}}"#,
        ),
    ];
    for bad in failed {
        let reading = look_up(
            &doi("10.1001/jama.2012.8265"),
            DAY,
            &web(bad.clone(), bad.clone(), bad.clone()),
        );
        assert!(
            !could_not(&reading, Register::Crossref).is_empty()
                && !could_not(&reading, Register::PubMed).is_empty()
        );
        // The search answers, and the summary does not.
        let reading = look_up(
            &doi("10.1001/jama.2012.8265"),
            DAY,
            &web(
                kept!("crossref-milk-thistle"),
                kept!("pubmed-search-milk-thistle"),
                bad,
            ),
        );
        assert!(paper(&reading, Register::Crossref).notices.is_empty());
        could_not(&reading, Register::PubMed);
    }
}

#[test]
fn an_answer_about_another_paper_is_not_taken() {
    let web = web(
        kept!("crossref-sound"),
        kept!("pubmed-search-sound"),
        kept!("pubmed-sound"),
    );
    let reading = look_up(&doi("10.1001/jama.2012.8265"), DAY, &web);
    assert!(could_not(&reading, Register::Crossref).contains("10.1136/bjsports-2022-106503"));
    assert_eq!(said(&reading, Register::PubMed), &Said::NotHeld);
    let reading = look_up(&Number::pubmed("22797645").unwrap(), DAY, &web);
    could_not(&reading, Register::PubMed);
}

/// Publishers' spellings, and a mark on a paper with no notice named.
#[test]
fn a_kind_nobody_knows_is_never_passed_over() {
    let kinds = [
        ("Retraction", NoticeKind::Retraction),
        ("expression-of-concern", NoticeKind::Concern),
        ("erratum", NoticeKind::Correction),
        ("Corrigendum", NoticeKind::Correction),
        ("withdrawal", NoticeKind::Withdrawal),
        ("removal", NoticeKind::Withdrawal),
        ("new_edition", NoticeKind::NewerVersion),
        ("partial_retraction", NoticeKind::Withdrawal),
        ("retracion", NoticeKind::Other),
    ];
    for (word, kind) in kinds {
        let body = format!(
            r#"{{"message":{{"DOI":"10.1000/x","title":["A"],"updated-by":[{{"type":"{word}"}}]}}}}"#
        );
        let reading = look_up(
            &doi("10.1000/x"),
            DAY,
            &web(
                with(200, &body),
                kept!("pubmed-search-none"),
                Err(String::new()),
            ),
        );
        let notice = &paper(&reading, Register::Crossref).notices[0];
        assert_eq!(
            (notice.kind, notice.said_as.as_str(), &notice.date),
            (kind, word, &None)
        );
    }
    let summary = |marks: &str, reference: &str| {
        let body = format!(
            r#"{{"result":{{"7":{{"uid":"7","title":"A","pubdate":"2001","pubtype":[{marks}],"articleids":[],"references":[{reference}]}}}}}}"#
        );
        let reading = look_up(
            &Number::pubmed("7").unwrap(),
            DAY,
            &web(Err(String::new()), Err(String::new()), with(200, &body)),
        );
        paper(&reading, Register::PubMed)
            .notices
            .iter()
            .map(|n| n.kind)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        summary(r#""Retracted Publication""#, ""),
        [NoticeKind::Retraction]
    );
    let pointing = |way: &str| {
        summary(
            "",
            &format!(r#"{{"reftype":"{way}","refsource":"J. 2002"}}"#),
        )
    };
    assert_eq!(pointing("Erratum in"), [NoticeKind::Correction]);
    assert_eq!(pointing("Partial retraction in"), [NoticeKind::Withdrawal]);
    assert_eq!(pointing("Something new in"), [NoticeKind::Other]);
    // This paper is itself the notice, for another.
    assert_eq!(pointing("Retraction of"), []);
}

/// What leaves: the paper's number and nothing else, and it cannot lead anywhere but where it is asked.
#[test]
fn only_the_number_is_asked() {
    let web = web(
        kept!("crossref-retracted"),
        kept!("pubmed-search-retracted"),
        kept!("pubmed-retracted"),
    );
    look_up(&doi("10.1016/s0140-6736(97)11096-0"), DAY, &web);
    let number = "10.1016%2Fs0140-6736%2897%2911096-0";
    assert_eq!(
        *web.asked.borrow(),
        [
            format!("{CROSSREF}{number}"),
            format!("{SEARCH}{number}%5Bdoi%5D"),
            format!("{SUMMARY}9500320")
        ]
    );

    let web = self::web(
        none_at_crossref(),
        kept!("pubmed-search-none"),
        Err(String::new()),
    );
    look_up(&doi("10.1000/../../members?x=1&y#z"), DAY, &web);
    assert_eq!(
        web.asked.borrow()[0],
        format!("{CROSSREF}10.1000%2F..%2F..%2Fmembers%3Fx%3D1%26y%23z")
    );
}

#[test]
fn a_number_is_read_as_people_write_it() {
    let expected = Number::Doi("10.1001/jama.2012.8265".into());
    for text in [
        "10.1001/JAMA.2012.8265",
        " https://doi.org/10.1001/jama.2012.8265 ",
        "doi: 10.1001/jama.2012.8265",
    ] {
        assert_eq!(doi(text), expected);
    }
    for bad in [
        "",
        "10.1001",
        "10.1001/",
        "10./x",
        "10.abc/x",
        "11.1001/x",
        "10.1001/a b",
        "my aunt said so",
        "https://example.com/10.1001/x",
    ] {
        assert!(Number::doi(bad).is_err(), "{bad}");
    }
    assert_eq!(
        Number::pubmed(" 22797645 "),
        Ok(Number::PubMed("22797645".into()))
    );
    for bad in ["", "0", "12a", "PMC3683986", "1234567890"] {
        assert!(Number::pubmed(bad).is_err(), "{bad}");
    }
    assert_eq!(
        Register::Crossref.to_string(),
        "Crossref with Retraction Watch"
    );
}
