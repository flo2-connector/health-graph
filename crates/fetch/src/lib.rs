//! Asks Crossref and PubMed over the web, and nobody else.
//!
//! What leaves is the address `lookup` made, which holds a paper's number, with this program's name and the service's own
//! contact address and key when the host sets them. Who asked, and why, is not known here and cannot be sent.
//!
//! IT WAITS for the answer, and for its turn. A host that serves many at once calls it from a thread that may wait, never
//! from an async task: there it panics.

use std::fmt;
use std::io::Read;
use std::sync::{Mutex, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

use lookup::{Answer, Gets};
use reqwest::Url;
use reqwest::blocking::Client;
use reqwest::redirect::Policy;

const CROSSREF: &str = "https://api.crossref.org/works/";
const PUBMED: &str = "https://eutils.ncbi.nlm.nih.gov/entrez/eutils/";
/// How long one answer may take, from the asking to its last byte.
const PATIENCE: Duration = Duration::from_secs(20);
/// Far more than the longest record. More than this is no record.
const MOST_BYTES: usize = 16 << 20;
/// Crossref lets a caller it does not know ask 5 times a second, one at a time (read 2026-12-31).
const CROSSREF_EVERY: Duration = Duration::from_millis(250);
/// PubMed: 3 times a second, or 10 with a key. Asked every 350 ms it refused one in ten on a bad second, and every 500 ms
/// none (tried 2026-12-31): what counts is when a request arrives.
const PUBMED_EVERY: Duration = Duration::from_millis(500);
const PUBMED_EVERY_WITH_KEY: Duration = Duration::from_millis(150);
/// A register that is asked too often says so, and for how long to wait. Longer than this is not waited for.
const LONGEST_WAIT: Duration = Duration::from_secs(5);
const WAIT_IF_NOT_TOLD: Duration = Duration::from_secs(2);
const TOO_OFTEN: u16 = 429;

/// What the service says of itself. The host sets it: neither ever stands in the code, which is public.
#[derive(Clone, Default)]
pub struct Service {
    /// The service's own mail address, never a user's. The registers ask for one, to write to before they block.
    pub contact: Option<String>,
    /// PubMed's key, which is secret.
    pub pubmed_key: Option<String>,
}

impl fmt::Debug for Service {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let set = |s: &Option<String>| if s.is_some() { "set" } else { "not set" };
        write!(
            f,
            "Service {{ contact: {}, pubmed_key: {} }}",
            set(&self.contact),
            set(&self.pubmed_key)
        )
    }
}

#[derive(Debug)]
pub struct Web {
    client: Client,
    service: Service,
    patience: Duration,
    crossref: Line,
    pubmed: Line,
}

/// The way to one register. One request at a time goes down it, and not too soon after the last.
#[derive(Debug)]
struct Line {
    /// How the addresses that `lookup` makes for it start.
    asked_as: &'static str,
    /// Where it is.
    at: String,
    every: Duration,
    last: Mutex<Option<Instant>>,
}

impl Web {
    /// The registers themselves.
    pub fn new(service: Service) -> Result<Web, String> {
        Web::at(service, CROSSREF, PUBMED, PATIENCE)
    }

    /// The same, with the registers standing elsewhere. For tests, which never ask the real ones.
    pub fn at(
        service: Service,
        crossref: &str,
        pubmed: &str,
        patience: Duration,
    ) -> Result<Web, String> {
        let client = Client::builder()
            .user_agent(concat!("health-graph/", env!("CARGO_PKG_VERSION")))
            // An answer that points elsewhere is given back as it is: nobody but the two is asked.
            .redirect(Policy::none())
            .timeout(patience)
            .build()
            .map_err(|_| "the web client cannot be made")?;
        let filled = |s: Option<String>| s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let service = Service {
            contact: filled(service.contact),
            pubmed_key: filled(service.pubmed_key),
        };
        let line = |asked_as, at: &str, every| Line {
            asked_as,
            at: at.into(),
            every,
            last: Mutex::new(None),
        };
        let pubmed_every = if service.pubmed_key.is_some() {
            PUBMED_EVERY_WITH_KEY
        } else {
            PUBMED_EVERY
        };
        Ok(Web {
            client,
            patience,
            crossref: line(CROSSREF, crossref, CROSSREF_EVERY),
            pubmed: line(PUBMED, pubmed, pubmed_every),
            service,
        })
    }

    /// What the service says of itself to this register. The key goes to the one it belongs to.
    fn said_to(&self, line: &Line) -> Vec<(&str, &str)> {
        let contact = self.service.contact.as_deref();
        if line.asked_as == CROSSREF {
            return contact.map(|c| ("mailto", c)).into_iter().collect();
        }
        let named = contact
            .map(|c| [("tool", "health-graph"), ("email", c)])
            .into_iter()
            .flatten();
        named
            .chain(self.service.pubmed_key.as_deref().map(|k| ("api_key", k)))
            .collect()
    }

    /// One asking, with how long the register says to wait before the next, if it does.
    fn ask(&self, url: Url) -> Result<(Answer, Option<Duration>), String> {
        let until = Instant::now() + self.patience;
        let mut response = self.client.get(url).send().map_err(|e| why(&e))?;
        let status = response.status().as_u16();
        let told = response
            .headers()
            .get("retry-after")
            .and_then(|w| w.to_str().ok());
        let told = told
            .and_then(|w| w.trim().parse().ok())
            .map(Duration::from_secs);
        let (mut body, mut part) = (vec![], [0; 16 << 10]);
        loop {
            // The client's own limit is for each wait, and an answer can come a byte at a time.
            if Instant::now() > until {
                return Err("it did not answer in time".into());
            }
            match response
                .read(&mut part)
                .map_err(|_| "its answer broke off")?
            {
                0 => break,
                n if body.len() + n > MOST_BYTES => return Err("its answer is too long".into()),
                n => body.extend_from_slice(&part[..n]),
            }
        }
        let body = String::from_utf8(body).map_err(|_| "its answer is not text")?;
        Ok((Answer { status, body }, told))
    }
}

impl Gets for Web {
    fn get(&self, address: &str) -> Result<Answer, String> {
        let nobody = || "only Crossref and PubMed are asked".to_string();
        let lines = [&self.crossref, &self.pubmed];
        let (line, rest) = lines
            .into_iter()
            .find_map(|l| Some((l, address.strip_prefix(l.asked_as)?)))
            .ok_or_else(nobody)?;
        let mut url = Url::parse(&format!("{}{rest}", line.at)).map_err(|_| nobody())?;
        // Read again after parsing, which takes `..` as a step up.
        if !url.as_str().starts_with(&line.at) || url.fragment().is_some() {
            return Err(nobody());
        }
        let said = self.said_to(line);
        if !said.is_empty() {
            url.query_pairs_mut().extend_pairs(said);
        }
        let mut last = line.last.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(last) = *last {
            sleep(line.every.saturating_sub(last.elapsed()));
        }
        // The lock is held until the answer is in: one at a time, and all wait when a register says to.
        *last = Some(Instant::now());
        let (answer, told) = self.ask(url.clone())?;
        let wait = told.unwrap_or(WAIT_IF_NOT_TOLD);
        if answer.status != TOO_OFTEN || wait > LONGEST_WAIT {
            return Ok(answer);
        }
        sleep(wait);
        *last = Some(Instant::now());
        // Once more, and no third time.
        self.ask(url).map(|(answer, _)| answer)
    }
}

/// In our own words. The client's hold the address, and the key is in it.
fn why(e: &reqwest::Error) -> String {
    match e {
        e if e.is_timeout() => "it did not answer in time",
        e if e.is_connect() => "it could not be reached",
        _ => "the request to it failed",
    }
    .into()
}
