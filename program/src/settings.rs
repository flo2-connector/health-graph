//! What the program is told when it is started.

use std::path::PathBuf;

use callpath::{LEAST_ANSWER, MOST_ANSWER};

pub const HELP: &str = "\
health-graph: the health graph, served to an agent over MCP.

  health-graph --store FOLDER [--make-new] [--who c-NNNN]
  health-graph --store FOLDER [--make-new] --http ADDRESS --http-public-url URL --http-oidc-issuer URL

  --store FOLDER            where the records are kept. One program at a time has it.
  --make-new                make a store in FOLDER, which holds none. Without it the store has to be there.
  --answer-size N           how long an answer is at most, in characters (40000, and no less than 2000).

On a person's own machine it speaks MCP on its input and output:
  --who c-NNNN              the neutral id a finding is saved for: `c-` and at least four digits, never a name.
                            Without it the tools read and nothing is saved.

Over the web it speaks MCP at the path of the public address, and every call carries a sign-in:
  --http ADDRESS            where it listens, as 127.0.0.1:8080. It speaks plain HTTP: what ends TLS stands in front.
  --http-public-url URL     the address agents reach it at, as https://example.org/health/mcp.
  --http-oidc-issuer URL    who signs people in. Its tokens are checked here, each one.
  --http-oidc-audience A    what a token has to be made for, when that is not the public address.
  --http-oidc-jwks-uri URL  where the issuer's keys are, when its own document is not to be asked.
  --http-oidc-jwks-file F   the issuer's keys in a file, when it is never to be asked.
  A sign-in needs the scope `health:read` for any call, and `health:write` as well for a tool that writes.
  GET /readyz says `ready` with no sign-in.

  --registers-at URL        Crossref and PubMed standing elsewhere, for a test. The real ones are asked without it.

The service's own contact address for the registers is read from HEALTH_GRAPH_CONTACT and PubMed's key from
HEALTH_GRAPH_PUBMED_KEY. Neither is ever a person's, and neither is printed.

One line is written to the error output for each call: the tool, the neutral id, when, and whether it was answered.
What was asked is kept nowhere.";

#[derive(Debug)]
pub struct Settings {
    pub store: PathBuf,
    pub make_new: bool,
    pub answer_size: usize,
    pub registers_at: Option<String>,
    pub door: Door,
}

#[derive(Debug)]
pub enum Door {
    OwnMachine {
        who: Option<String>,
    },
    Web {
        listen: String,
        public_url: String,
        issuer: String,
        audience: Option<String>,
        jwks_uri: Option<String>,
        jwks_file: Option<String>,
    },
}

#[derive(Debug)]
pub enum Asked {
    Run(Box<Settings>),
    Help,
}

/// Read what was written after the program's name. What is refused says which word, and why.
pub fn read(mut words: impl Iterator<Item = String>) -> Result<Asked, String> {
    const VALUED: [&str; 10] = [
        "--store",
        "--answer-size",
        "--who",
        "--http",
        "--http-public-url",
        "--http-oidc-issuer",
        "--http-oidc-audience",
        "--http-oidc-jwks-uri",
        "--http-oidc-jwks-file",
        "--registers-at",
    ];
    let mut given: Vec<(String, String)> = vec![];
    let mut make_new = false;
    while let Some(word) = words.next() {
        match word.as_str() {
            "--help" | "-h" => return Ok(Asked::Help),
            "--make-new" => make_new = true,
            name if VALUED.contains(&name) => {
                if given.iter().any(|(n, _)| n == name) {
                    return Err(format!("{name} is given twice."));
                }
                let value = words.next().filter(|v| !v.starts_with("--"));
                let value = value.ok_or_else(|| format!("{name} needs a value after it."))?;
                given.push((word, value));
            }
            other => return Err(format!("`{other}` is no word this program knows.")),
        }
    }
    let mut take = |name: &str| {
        let at = given.iter().position(|(n, _)| n == name)?;
        Some(given.swap_remove(at).1)
    };
    let store = take("--store").ok_or("--store is needed: the folder the records are kept in.")?;
    let answer_size = match take("--answer-size") {
        None => MOST_ANSWER,
        Some(size) => size
            .parse()
            .ok()
            .filter(|n| *n >= LEAST_ANSWER)
            .ok_or_else(|| {
                format!("--answer-size is a number of characters, {LEAST_ANSWER} or more.")
            })?,
    };
    let registers_at = take("--registers-at").map(|at| at.trim_end_matches('/').to_string());
    let door = match take("--http") {
        None => {
            let who = take("--who");
            if who.as_deref().is_some_and(|id| !words::neutral_id(id)) {
                return Err(
                    "--who is a neutral id: `c-` and at least four digits. A name is never given."
                        .into(),
                );
            }
            Door::OwnMachine { who }
        }
        Some(listen) => {
            let mut needed = |name: &str, what: &str| {
                take(name).ok_or_else(|| format!("{name} is needed with --http: {what}."))
            };
            Door::Web {
                listen,
                public_url: needed(
                    "--http-public-url",
                    "the address agents reach the program at",
                )?,
                issuer: needed("--http-oidc-issuer", "who signs people in")?,
                audience: take("--http-oidc-audience"),
                jwks_uri: take("--http-oidc-jwks-uri"),
                jwks_file: take("--http-oidc-jwks-file"),
            }
        }
    };
    // What is left belongs to the other door.
    if let Some((name, _)) = given.first() {
        let other = if name == "--who" { "with" } else { "without" };
        return Err(format!("{name} means nothing {other} --http."));
    }
    Ok(Asked::Run(Box::new(Settings {
        store: store.into(),
        make_new,
        answer_size,
        registers_at,
        door,
    })))
}
