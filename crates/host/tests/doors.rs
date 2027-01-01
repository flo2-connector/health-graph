//! The doors, on `graph`'s stand-in: no store and no register is asked. Over the web the test is its own issuer: it
//! makes a key, publishes it on this machine and signs the tokens.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use callpath::{Gets, Keeps, MOST_ANSWER, neutral_id};
use graph::stand_in::{StandInDesign, StandInReader};
use graph::{GraphError, Reader, Settings, Writer, WriterFacts};
use host::{Doors, READY, Served};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{Value as Json, json};
use sign_in::{BearerConfig, ContributorMapping, Verifier};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

struct StandIn(StandInDesign);

impl Keeps for StandIn {
    fn view(&self) -> Arc<dyn Reader> {
        self.0.view()
    }
    fn write(
        &self,
        facts: &WriterFacts,
        write: &mut dyn FnMut(&mut dyn Writer) -> bool,
    ) -> Result<(), GraphError> {
        let mut batch = self.0.batch(Duration::from_secs(5), facts.clone())?;
        if write(&mut batch) {
            batch.commit().map(drop)
        } else {
            Ok(())
        }
    }
}

macro_rules! kept {
    ($name:literal) => {
        include_str!(concat!("../../lookup/answers/", $name))
    };
}
/// The registers, answering what `lookup` keeps of one sound paper. With a gate, the first ask says that it came and
/// waits to be let through.
#[derive(Default)]
struct Kept {
    gate: Option<(
        tokio::sync::mpsc::UnboundedSender<()>,
        Mutex<std::sync::mpsc::Receiver<()>>,
    )>,
    through: AtomicBool,
}
impl Gets for Kept {
    fn get(&self, address: &str) -> Result<lookup::Answer, String> {
        if let Some((came, let_through)) = &self.gate
            && !self.through.swap(true, Ordering::SeqCst)
        {
            came.send(()).unwrap();
            let_through.lock().unwrap().recv().unwrap();
        }
        let body = if address.starts_with("https://api.crossref.org/works/") {
            kept!("crossref-milk-thistle.json")
        } else if address.contains("/esearch.fcgi") {
            kept!("pubmed-search-milk-thistle.json")
        } else {
            kept!("pubmed-milk-thistle.json")
        };
        let body = body.into();
        Ok(lookup::Answer { status: 200, body })
    }
}

/// The doors over a new design, the design itself, and every line they logged.
fn doors(web: Kept) -> (Doors, Arc<StandIn>, Arc<Mutex<Vec<String>>>) {
    let holding = StandInReader::new().with_settings(Settings::new(&kinds::HEALTH));
    let design = StandInDesign::new("health", holding);
    kinds::register(&design).unwrap();
    let (design, lines) = (Arc::new(StandIn(design)), Arc::new(Mutex::new(vec![])));
    let log = lines.clone();
    let served = Served {
        design: design.clone(),
        web: Arc::new(web),
        most: MOST_ANSWER,
        log: Arc::new(move |line| log.lock().unwrap().push(line.to_string())),
    };
    (Doors::new(served), design, lines)
}
fn count(design: &StandIn) -> u64 {
    design.view().count_records(None).unwrap()
}

/// A whole finding, as an agent sends it.
fn exercise() -> Json {
    json!({
        "doi": "10.1001/jama.2012.8265", "study_kind": "randomized_trial", "read": "full_text",
        "funder": "a public body", "statement": "It lowered systolic blood pressure", "wording": "changes",
        "direction": "lowers", "seen_in": "people", "holds_for": "2008 to 2010",
        "who_was_studied": "adults with high blood pressure", "sex_studied": "both", "age_youngest": 18,
        "age_oldest": 75, "reported_apart": "neither", "left_out": "people with heart disease",
        "given_as": "supervised", "setting": "a sports centre", "how_many": 154, "exposure": "150 minutes a week",
        "compared_with": "none of it", "duration": "24 weeks", "other_explanations": "randomized", "effect": -5,
        "about": { "type": "Factor", "name": "exercise" },
        "on": { "type": "Outcome", "name": "systolic blood pressure", "better": "lower" },
    })
}
fn a_call(id: u64, tool: &str, arguments: Json) -> Json {
    json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": tool, "arguments": arguments } })
}
/// The text a tool answered, and whether the call was refused.
fn answered(reply: &Json) -> (String, bool) {
    let result = &reply["result"];
    assert!(result.is_object(), "{reply}");
    let text = result["content"][0]["text"].as_str().unwrap().to_string();
    (text, result["isError"].as_bool().unwrap_or(false))
}
/// What follows the lines that have to be said with an answer.
fn rest(text: &str) -> Json {
    serde_json::from_str(text.split_once("\n\n").unwrap().1).unwrap()
}

#[test]
fn doors_with_nothing_under_way_are_idle_and_say_when_they_were_told_to_stop() {
    let (doors, _, lines) = doors(Kept::default());
    let wait = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    assert!(wait.block_on(doors.idle(Duration::from_millis(10))));
    assert!(!doors.is_stopping());
    // Told through any copy of them, they are all told.
    doors.clone().stop();
    assert!(doors.is_stopping());
    wait.block_on(doors.stopped());
    assert!(wait.block_on(doors.idle(Duration::from_millis(10))));
    // Printed, they say how long an answer may be and nothing of what is held.
    assert!(format!("{doors:?}").contains("most: 40000"));
    assert!(lines.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_on_a_persons_own_machine_lists_the_tools_and_calls_them() {
    let (doors, design, lines) = doors(Kept::default());
    let (agent, program) = tokio::io::duplex(1 << 20);
    let (read, write) = tokio::io::split(program);
    let serving = tokio::spawn({
        let doors = doors.clone();
        async move {
            doors
                .on_own_machine(Some("c-0001".into()), read, write)
                .await
        }
    });
    let (from, mut to) = tokio::io::split(agent);
    let mut from = BufReader::new(from).lines();
    let mut say = async |message: Json, answer: bool| {
        to.write_all(format!("{message}\n").as_bytes())
            .await
            .unwrap();
        if !answer {
            return Json::Null;
        }
        let line = from.next_line().await.unwrap().unwrap();
        serde_json::from_str(&line).unwrap()
    };
    let hello = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "a-test-agent", "version": "1" } } });
    let said = say(hello, true).await;
    assert_eq!(said["result"]["serverInfo"]["name"], "health-graph");
    let first = said["result"]["instructions"].as_str().unwrap();
    assert!(first.contains("no proof, and never advice for a person"));
    assert!(first.contains("put nothing of any person into a call"));
    say(
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        false,
    )
    .await;
    // Each tool says what it takes and whether it only reads.
    let listed = say(
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
        true,
    )
    .await;
    let tools = listed["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "find",
            "read_record",
            "follow",
            "cautions",
            "propose_finding"
        ]
    );
    for tool in tools {
        let reads = tool["name"] != "propose_finding";
        assert_eq!(tool["annotations"]["readOnlyHint"], reads, "{tool}");
        assert_eq!(tool["annotations"]["destructiveHint"], false);
        assert_eq!(tool["inputSchema"]["type"], "object");
        assert!(tool["description"].as_str().unwrap().len() > 40);
    }
    // A finding is saved for the neutral id the program was started with, through the agent that said its name.
    let (text, refused) = answered(&say(a_call(3, "propose_finding", exercise()), true).await);
    assert!(!refused, "{text}");
    let finding = rest(&text)["finding"].as_str().unwrap().to_string();
    let (text, _) = answered(&say(a_call(4, "read_record", json!({ "id": finding })), true).await);
    let read = rest(&text);
    assert_eq!(
        (
            read["properties"]["by"].as_str(),
            read["properties"]["through"].as_str()
        ),
        (Some("c-0001"), Some("a-test-agent"))
    );
    // What a tool refuses is an answer that says so, and no fault of the protocol.
    let (text, refused) = answered(&say(a_call(5, "follow", json!({})), true).await);
    assert!(refused && text.contains("The call needs `from`"));
    // One line was written for each call, with no word of what was asked.
    let lines = lines.lock().unwrap().clone();
    assert_eq!(lines.len(), 3);
    assert!(
        lines[0].starts_with("call tool=propose_finding who=c-0001 at=20")
            && lines[0].ends_with("Z answered")
    );
    assert!(
        lines[2].starts_with("call tool=follow who=c-0001 at=20")
            && lines[2].ends_with("Z refused")
    );
    assert!(
        lines
            .iter()
            .all(|l| !l.contains("exercise") && !l.contains(&finding) && l.len() < 90)
    );
    // Told to stop, the door ends, and nothing is under way.
    assert!(!doors.is_stopping());
    doors.stop();
    assert_eq!(serving.await.unwrap(), Ok(()));
    assert!(doors.is_stopping() && doors.idle(Duration::from_secs(5)).await);
    assert!(count(&design) > 0);
}

// ---- over the web ---------------------------------------------------------------------------------------------

const READ: &str = "health:read";
const WRITE: &str = "health:write";
/// The subject of a sign-in, as whoever signs people in might write one. It is nobody's.
const SUBJECT: &str = "user_2abcDEF";

struct Signer(&'static str, Ed25519KeyPair);

impl Signer {
    fn new(kid: &'static str) -> Signer {
        let made = Ed25519KeyPair::generate_pkcs8(&ring::rand::SystemRandom::new()).unwrap();
        Signer(kid, Ed25519KeyPair::from_pkcs8(made.as_ref()).unwrap())
    }
    fn published(&self) -> Json {
        json!({ "kty": "OKP", "crv": "Ed25519", "use": "sig", "alg": "EdDSA", "kid": self.0,
            "x": B64.encode(self.1.public_key().as_ref()) })
    }
    fn token(&self, claims: &Json) -> String {
        let header = json!({ "alg": "EdDSA", "kid": self.0 });
        let said = [header.to_string(), claims.to_string()].map(|part| B64.encode(part));
        let said = said.join(".");
        format!("{said}.{}", B64.encode(self.1.sign(said.as_bytes())))
    }
}

/// An issuer on this machine that publishes one key, and where it is.
async fn issuer(key: Json) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    let here = at.clone();
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = vec![0; 4096];
            let read = stream.read(&mut request).await.unwrap();
            let request = String::from_utf8_lossy(&request[..read]).to_string();
            let body = if request.starts_with("GET /.well-known/openid-configuration") {
                json!({ "issuer": here, "jwks_uri": format!("{here}/keys") })
            } else if request.starts_with("GET /keys") {
                json!({ "keys": [key] })
            } else {
                json!({})
            };
            let body = body.to_string();
            let reply = format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(reply.as_bytes()).await.unwrap();
        }
    });
    at
}

/// The program over the web, as a test sees it.
struct Hosted {
    doors: Doors,
    design: Arc<StandIn>,
    lines: Arc<Mutex<Vec<String>>>,
    /// Where it listens, and the address a token is made for.
    at: String,
    address: String,
    issuer: String,
    signer: Signer,
    serving: Mutex<Option<tokio::task::JoinHandle<Result<(), String>>>>,
}

async fn hosted(web: Kept) -> Hosted {
    let signer = Signer::new("k1");
    let issuer = issuer(signer.published()).await;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = listener.local_addr().unwrap().to_string();
    let address = format!("http://{at}/mcp");
    let mapping = ContributorMapping::new("{sub}", None).unwrap();
    let config = BearerConfig::new(
        &issuer,
        None,
        &address,
        None,
        None,
        &[READ.into()],
        &[],
        mapping,
    );
    let config = config.unwrap().with_name("the health graph");
    let gate = Verifier::new(config.with_connect_scopes(&[READ.into(), WRITE.into()]));
    assert_eq!(gate.warm().await, Ok(1));
    let (doors, design, lines) = doors(web);
    let serving = tokio::spawn({
        let doors = doors.clone();
        async move { doors.over_the_web(listener, gate, WRITE).await }
    });
    Hosted {
        doors,
        design,
        lines,
        at,
        address,
        issuer,
        signer,
        serving: Mutex::new(Some(serving)),
    }
}

impl Hosted {
    /// The claims of a sign-in that is good here, with these scopes.
    fn claims(&self, scope: &str) -> Json {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        json!({ "iss": self.issuer, "aud": self.address, "sub": SUBJECT, "exp": now + 600, "scope": scope })
    }
    fn token(&self, scope: &str) -> String {
        self.signer.token(&self.claims(scope))
    }

    /// One request, on a connection of its own: the status, the headers in small letters, and the body.
    async fn send(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<&Json>,
    ) -> (u16, String, String) {
        self.send_as(&self.at, method, path, token, body).await
    }

    /// The same, as a browser sends it that was told the program has the name `host`.
    async fn send_as(
        &self,
        host: &str,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<&Json>,
    ) -> (u16, String, String) {
        let mut stream = TcpStream::connect(&self.at).await.unwrap();
        let body = body.map(Json::to_string).unwrap_or_default();
        let sign_in = token
            .map(|t| format!("authorization: Bearer {t}\r\n"))
            .unwrap_or_default();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nhost: {host}\r\nconnection: close\r\naccept: application/json, text/event-stream\r\ncontent-type: application/json\r\n{sign_in}content-length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut reply = vec![];
        stream.read_to_end(&mut reply).await.unwrap();
        let reply = String::from_utf8_lossy(&reply).to_string();
        let (head, body) = reply.split_once("\r\n\r\n").unwrap_or((&reply, ""));
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        let head = head.to_lowercase();
        let body = if head.contains("transfer-encoding: chunked") {
            // Each piece comes after a line with its length.
            let pieces = body.split("\r\n").skip(1).step_by(2);
            pieces.collect::<Vec<_>>().concat()
        } else {
            body.to_string()
        };
        (status, head, body)
    }

    /// One message of the protocol, sent with a sign-in, and what came back for it.
    async fn say(&self, token: &str, message: Json) -> Json {
        let (status, head, body) = self.send("POST", "/mcp", Some(token), Some(&message)).await;
        assert_eq!(status, 200, "{head}\n{body}");
        // Answered as JSON, or as one event that holds it.
        let said = body.lines().rev().find_map(|l| l.strip_prefix("data: "));
        serde_json::from_str(said.unwrap_or(&body)).unwrap_or_else(|e| panic!("{e}: {body}"))
    }

    /// The door ends, soon after it was told to stop.
    async fn ended(&self) -> Result<(), String> {
        let serving = self.serving.lock().unwrap().take().unwrap();
        let soon = tokio::time::timeout(Duration::from_secs(5), serving).await;
        soon.expect("the door did not end").unwrap()
    }

    async fn call(&self, token: &str, tool: &str, arguments: Json) -> (String, bool) {
        answered(&self.say(token, a_call(7, tool, arguments)).await)
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn over_the_web_every_call_carries_a_sign_in_that_the_program_checks_itself() {
    let h = hosted(Kept::default()).await;
    let list = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
    // With no sign-in a call is told where to get one, and nothing behind the gate runs.
    let (status, head, _) = h.send("POST", "/mcp", None, Some(&list)).await;
    let document = format!("http://{}/.well-known/oauth-protected-resource/mcp", h.at);
    assert_eq!(status, 401);
    assert!(head.contains("www-authenticate: bearer"), "{head}");
    assert!(
        head.contains(&format!("resource_metadata=\"{document}\"")),
        "{head}"
    );
    // That document says who signs people in, and what to ask for. It is read with no sign-in.
    let (status, _, body) = h
        .send(
            "GET",
            "/.well-known/oauth-protected-resource/mcp",
            None,
            None,
        )
        .await;
    let says: Json = serde_json::from_str(&body).unwrap();
    assert_eq!(status, 200);
    assert_eq!(says["resource"], h.address.as_str());
    assert_eq!(says["authorization_servers"], json!([h.issuer]));
    assert_eq!(says["scopes_supported"], json!([READ, WRITE]));
    // A sign-in that is good is let in.
    let read = h.token(READ);
    let listed = h.say(&read, list.clone()).await;
    assert_eq!(listed["result"]["tools"].as_array().unwrap().len(), 5);
    let hello = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "a-test-agent", "version": "1" } } });
    assert_eq!(
        h.say(&read, hello).await["result"]["serverInfo"]["name"],
        "health-graph"
    );
    // One that is not is refused, each for its own reason: signed by somebody else, made for another address, from
    // another issuer, run out, or without the scope every call needs.
    let refused = async |token: String| h.send("POST", "/mcp", Some(&token), Some(&list)).await;
    let with = |name: &str, value: Json| {
        let mut claims = h.claims(READ);
        claims[name] = value;
        h.signer.token(&claims)
    };
    let (status, head, _) = refused(Signer::new("k1").token(&h.claims(READ))).await;
    assert!(
        status == 401 && head.contains("invalid_token"),
        "{status} {head}"
    );
    for (name, value) in [
        ("aud", json!("https://elsewhere.test/mcp")),
        ("iss", json!("https://elsewhere.test")),
        ("exp", json!(1_000_000_000)),
    ] {
        let (status, head, _) = refused(with(name, value)).await;
        assert!(
            status == 401 && head.contains("invalid_token"),
            "{name}: {status} {head}"
        );
    }
    let (status, head, _) = refused(h.token(WRITE)).await;
    assert!(
        status == 403 && head.contains("insufficient_scope"),
        "{status} {head}"
    );
    let (status, _, _) = refused(h.token("")).await;
    assert_eq!(status, 403);
    // A sign-in in the address is refused, even beside a good one.
    let (status, _, _) = h
        .send(
            "POST",
            &format!("/mcp?access_token={read}"),
            Some(&read),
            Some(&list),
        )
        .await;
    assert_eq!(status, 400);
    // A good sign-in sent to another name than the program's is refused: a page in a browser cannot reach the
    // program by a name of its own making.
    let (status, _, _) = h
        .send_as("elsewhere.test", "POST", "/mcp", Some(&read), Some(&list))
        .await;
    assert_eq!(status, 403);
    // The gate comes first at every address but the one that says the program can serve.
    let (status, _, _) = h.send("POST", "/elsewhere", None, Some(&list)).await;
    assert_eq!(status, 401);
    let (status, _, body) = h.send("POST", "/elsewhere", Some(&read), Some(&list)).await;
    assert_eq!(
        (status, body.as_str()),
        (404, "Nothing is served at this address.\n")
    );
    let (status, _, body) = h.send("GET", READY, None, None).await;
    assert_eq!((status, body.as_str()), (200, "ready\n"));
    assert_eq!(h.send("POST", READY, None, None).await.0, 405);
    assert!(h.lines.lock().unwrap().is_empty());
    assert_eq!(count(&h.design), 0);
    h.doors.stop();
    assert_eq!(h.ended().await, Ok(()));
}

#[tokio::test(flavor = "multi_thread")]
async fn over_the_web_a_person_is_a_neutral_id_and_writing_needs_its_own_scope() {
    let h = hosted(Kept::default()).await;
    // A sign-in that may read finds and reads, and is refused a tool that writes.
    let read = h.token(READ);
    let (text, refused) = h.call(&read, "find", json!({ "name": "exercise" })).await;
    assert!(
        !refused && text.starts_with("Nothing is held here under a name with `exercise` in it.")
    );
    let (text, refused) = h.call(&read, "propose_finding", exercise()).await;
    assert!(refused, "{text}");
    assert_eq!(
        text,
        "`propose_finding` writes, and this sign-in may read and not write. Nothing was saved."
    );
    assert_eq!(count(&h.design), 0);
    // One that may write saves, for the neutral id made of its subject.
    let write = h.token(&format!("{READ} {WRITE}"));
    let (text, refused) = h.call(&write, "propose_finding", exercise()).await;
    assert!(!refused, "{text}");
    let finding = rest(&text)["finding"].as_str().unwrap().to_string();
    let (text, _) = h.call(&read, "read_record", json!({ "id": finding })).await;
    let by = rest(&text)["properties"]["by"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(by, neutral_id(SUBJECT));
    assert!(by.starts_with("c-") && by.len() == 20);
    // The same person is the same id the next time, and another person another.
    let (text, _) = h.call(&write, "propose_finding", exercise()).await;
    assert!(text.contains("is held already"), "{text}");
    let mut other = h.claims(&format!("{READ} {WRITE}"));
    other["sub"] = json!("user_2abcDEG");
    let again = json!({ "id": "fac:exercise" });
    let mut second = exercise();
    (second["about"], second["on"]) = (again, json!({ "id": "out:systolic-blood-pressure" }));
    let (text, refused) = h
        .call(&h.signer.token(&other), "propose_finding", second)
        .await;
    assert!(!refused, "{text}");
    let (text, _) = h
        .call(
            &read,
            "read_record",
            json!({ "id": rest(&text)["finding"] }),
        )
        .await;
    assert_eq!(
        rest(&text)["properties"]["by"],
        neutral_id("user_2abcDEG").as_str()
    );
    // A sign-in that names nobody is no caller.
    let mut nobody = h.claims(&format!("{READ} {WRITE}"));
    nobody.as_object_mut().unwrap().remove("sub");
    let said = h
        .say(
            &h.signer.token(&nobody),
            a_call(9, "find", json!({ "name": "exercise" })),
        )
        .await;
    assert!(
        said["error"]["message"]
            .as_str()
            .unwrap()
            .contains("names nobody"),
        "{said}"
    );
    // The log has one line for each call that reached a tool: the tool, the neutral id, when, and whether. Neither
    // the subject of the sign-in nor any word of what was asked or answered is in it, or in any record.
    let lines = h.lines.lock().unwrap().clone();
    let tools: Vec<&str> = lines.iter().map(|l| l.split(' ').nth(1).unwrap()).collect();
    let expected = [
        "tool=find",
        "tool=propose_finding",
        "tool=propose_finding",
        "tool=read_record",
        "tool=propose_finding",
        "tool=propose_finding",
        "tool=read_record",
    ];
    assert_eq!(tools, expected);
    assert!(lines[1].ends_with("Z refused") && lines[2].ends_with("Z answered"));
    assert!(lines[0].contains(&format!(" who={by} at=20")));
    for line in &lines {
        assert!(
            !line.contains(SUBJECT) && !line.contains("exercise") && !line.contains("fnd:"),
            "{line}"
        );
    }
    for kind in ["Finding", "Source", "Study", "Factor", "Outcome"] {
        for record in h.design.view().records_of_type(kind).unwrap() {
            assert!(!format!("{:?}", record.unwrap()).contains(SUBJECT));
        }
    }
    h.doors.stop();
    assert_eq!(h.ended().await, Ok(()));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stop_lets_the_call_under_way_answer_and_takes_no_new_one() {
    let (came, mut has_come) = tokio::sync::mpsc::unbounded_channel();
    let (let_through, waits) = std::sync::mpsc::channel();
    let web = Kept {
        gate: Some((came, Mutex::new(waits))),
        through: AtomicBool::new(false),
    };
    let h = Arc::new(hosted(web).await);
    let write = h.token(&format!("{READ} {WRITE}"));
    // A call that writes is under way: it is asking the registers.
    let calling = tokio::spawn({
        let (h, write) = (h.clone(), write.clone());
        async move { h.call(&write, "propose_finding", exercise()).await }
    });
    has_come.recv().await.unwrap();
    assert!(h.doors.idle(Duration::from_millis(50)).await.eq(&false));
    // Told to stop, the program takes no new call, and a connection nothing is asked on is ended.
    let mut open = TcpStream::connect(&h.at).await.unwrap();
    h.doors.stop();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(TcpStream::connect(&h.at).await.is_err(), "it still listens");
    assert_eq!(open.read(&mut [0]).await.unwrap(), 0);
    assert!(!h.doors.idle(Duration::from_millis(50)).await);
    assert_eq!(count(&h.design), 0);
    // The call under way goes on to its answer, and what it wrote is kept.
    let_through.send(()).unwrap();
    let (text, refused) = calling.await.unwrap();
    assert!(!refused && text.contains("was saved, unreviewed"), "{text}");
    assert!(h.doors.idle(Duration::from_secs(5)).await);
    assert!(count(&h.design) > 0);
    assert_eq!(h.lines.lock().unwrap().len(), 1);
    assert_eq!(h.ended().await, Ok(()));
}

#[tokio::test(flavor = "multi_thread")]
async fn on_a_persons_own_machine_a_stop_waits_for_the_answer_under_way() {
    let (came, mut has_come) = tokio::sync::mpsc::unbounded_channel();
    let (let_through, waits) = std::sync::mpsc::channel();
    let web = Kept {
        gate: Some((came, Mutex::new(waits))),
        through: AtomicBool::new(false),
    };
    let (doors, design, _) = doors(web);
    let (agent, program) = tokio::io::duplex(1 << 20);
    let (read, write) = tokio::io::split(program);
    let serving = tokio::spawn({
        let doors = doors.clone();
        async move {
            doors
                .on_own_machine(Some("c-0001".into()), read, write)
                .await
        }
    });
    let (from, mut to) = tokio::io::split(agent);
    let mut from = BufReader::new(from).lines();
    let hello = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "a-test-agent", "version": "1" } } });
    let ready = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    let first = a_call(2, "propose_finding", exercise());
    for message in [hello, ready, first] {
        to.write_all(format!("{message}\n").as_bytes())
            .await
            .unwrap();
    }
    from.next_line().await.unwrap().unwrap();
    // A call that writes is under way when the program is told to stop.
    has_come.recv().await.unwrap();
    doors.stop();
    // A call that comes now, or a while later, is read and told so, and nothing is done for it.
    tokio::time::sleep(Duration::from_millis(300)).await;
    let late = a_call(3, "find", json!({ "name": "exercise" }));
    to.write_all(format!("{late}\n").as_bytes()).await.unwrap();
    let told = tokio::time::timeout(Duration::from_secs(5), from.next_line()).await;
    let told = told
        .expect("the late call was not answered")
        .unwrap()
        .unwrap();
    let told: Json = serde_json::from_str(&told).unwrap();
    assert_eq!(told["id"], 3);
    let why = told["error"]["message"].as_str().unwrap();
    assert_eq!(
        why,
        "The program is stopping. Nothing was done: ask again in a moment."
    );
    // The door waits for the one under way for as long as the registers take, which is longer than the library
    // that speaks the protocol would, and its answer reaches the agent.
    tokio::time::sleep(Duration::from_millis(2500)).await;
    assert!(!serving.is_finished());
    assert_eq!(count(&design), 0);
    let_through.send(()).unwrap();
    let answer = tokio::time::timeout(Duration::from_secs(5), from.next_line()).await;
    let answer = answer.expect("the call under way was not answered");
    let answer: Json = serde_json::from_str(&answer.unwrap().unwrap()).unwrap();
    assert_eq!(answer["id"], 2);
    let (text, refused) = answered(&answer);
    assert!(!refused && text.contains("was saved, unreviewed"), "{text}");
    assert!(count(&design) > 0);
    let soon = tokio::time::timeout(Duration::from_secs(5), serving).await;
    assert_eq!(soon.expect("the door did not end").unwrap(), Ok(()));
}

#[tokio::test(flavor = "multi_thread")]
async fn over_the_web_a_call_on_its_way_at_a_stop_is_told_so_and_nothing_is_done() {
    let h = hosted(Kept::default()).await;
    let write = h.token(&format!("{READ} {WRITE}"));
    let body = a_call(4, "propose_finding", exercise()).to_string();
    let head = format!(
        "POST /mcp HTTP/1.1\r\nhost: {}\r\nconnection: close\r\naccept: application/json, text/event-stream\r\ncontent-type: application/json\r\nauthorization: Bearer {write}\r\ncontent-length: {}\r\n\r\n",
        h.at,
        body.len()
    );
    // Half of a call has arrived when the program is told to stop.
    let (first, last) = body.split_at(body.len() / 2);
    let mut stream = TcpStream::connect(&h.at).await.unwrap();
    stream
        .write_all(format!("{head}{first}").as_bytes())
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    h.doors.stop();
    tokio::time::sleep(Duration::from_millis(100)).await;
    stream.write_all(last.as_bytes()).await.unwrap();
    // It is read to its end and answered: that the program is stopping, and that nothing was done.
    let mut reply = vec![];
    stream.read_to_end(&mut reply).await.unwrap();
    let reply = String::from_utf8_lossy(&reply);
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
    let why = "The program is stopping. Nothing was done: ask again in a moment.";
    assert!(reply.contains(why), "{reply}");
    assert_eq!(count(&h.design), 0);
    assert!(h.lines.lock().unwrap().is_empty());
    assert_eq!(h.ended().await, Ok(()));
}
