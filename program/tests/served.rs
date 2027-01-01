//! The program itself, started as a person starts it, on a real store in a folder of its own. The registers stand on
//! this machine and answer what `lookup` keeps of one sound paper: the real ones are never asked.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{Value as Json, json};

/// A folder of this test's own, gone when the test ends.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "health-graph-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        );
        let at = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&at).unwrap();
        Folder(at)
    }
    fn store(&self) -> PathBuf {
        self.0.join("store")
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Answers each request with what `answer` makes of its first line, and says where it stands.
fn serving(answer: impl Fn(&str) -> String + Send + Sync + 'static) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let (mut head, mut byte) = (vec![], [0]);
            while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
                head.push(byte[0]);
            }
            let head = String::from_utf8_lossy(&head).to_string();
            let body = answer(head.lines().next().unwrap_or_default());
            let reply = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(reply.as_bytes());
        }
    });
    at
}

macro_rules! kept {
    ($name:literal) => {
        include_str!(concat!("../../crates/lookup/answers/", $name))
    };
}
/// Crossref and PubMed, standing on this machine.
fn registers() -> String {
    serving(|asked| {
        if asked.contains("/works/") {
            kept!("crossref-milk-thistle.json").into()
        } else if asked.contains("/esearch.fcgi") {
            kept!("pubmed-search-milk-thistle.json").into()
        } else {
            kept!("pubmed-milk-thistle.json").into()
        }
    })
}

/// The program, running.
struct Program {
    child: Child,
    said: BufReader<ChildStderr>,
    to: Option<ChildStdin>,
    from: Option<BufReader<ChildStdout>>,
    asked: u64,
}

fn program(words: &[&str]) -> Command {
    let mut program = Command::new(env!("CARGO_BIN_EXE_health-graph"));
    program.args(words);
    // What a person's own shell holds is not this test's.
    program
        .env_remove("HEALTH_GRAPH_CONTACT")
        .env_remove("HEALTH_GRAPH_PUBMED_KEY");
    program
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    program
}

impl Program {
    fn start(store: &Path, more: &[&str]) -> Program {
        let mut words = vec!["--store", store.to_str().unwrap()];
        words.extend(more);
        let mut child = program(&words).spawn().unwrap();
        let said = BufReader::new(child.stderr.take().unwrap());
        let (to, from) = (child.stdin.take(), child.stdout.take().map(BufReader::new));
        Program {
            child,
            said,
            to,
            from,
            asked: 0,
        }
    }

    /// The next line it wrote to its error output.
    fn says(&mut self) -> String {
        let mut line = String::new();
        self.said.read_line(&mut line).unwrap();
        line.trim_end().to_string()
    }

    /// One message of the protocol on its input, and the answer on its output.
    fn ask(&mut self, method: &str, params: Json) -> Json {
        self.asked += 1;
        let message =
            json!({ "jsonrpc": "2.0", "id": self.asked, "method": method, "params": params });
        writeln!(self.to.as_mut().unwrap(), "{message}").unwrap();
        let mut line = String::new();
        self.from.as_mut().unwrap().read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line}"))
    }
    fn hello(&mut self) {
        let hello = json!({ "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": { "name": "a-test-agent", "version": "1" } });
        assert_eq!(
            self.ask("initialize", hello)["result"]["serverInfo"]["name"],
            "health-graph"
        );
        let ready = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        writeln!(self.to.as_mut().unwrap(), "{ready}").unwrap();
    }
    /// What a tool answered, and whether it refused.
    fn call(&mut self, tool: &str, arguments: Json) -> (String, bool) {
        answered(&self.ask(
            "tools/call",
            json!({ "name": tool, "arguments": arguments }),
        ))
    }

    /// The agent leaves: the program ends by itself, and says how.
    fn left(mut self) -> (bool, Vec<String>) {
        drop(self.to.take());
        self.ended()
    }
    fn ended(mut self) -> (bool, Vec<String>) {
        let ok = self.child.wait().unwrap().success();
        let rest = self.said.by_ref().lines().map(Result::unwrap).collect();
        (ok, rest)
    }
    fn told_to_stop(&self) {
        let told = Command::new("kill")
            .args(["-TERM", &self.child.id().to_string()])
            .status();
        assert!(told.unwrap().success());
    }
}
impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn answered(reply: &Json) -> (String, bool) {
    let result = &reply["result"];
    assert!(result.is_object(), "{reply}");
    let text = result["content"][0]["text"].as_str().unwrap().to_string();
    (text, result["isError"].as_bool().unwrap_or(false))
}
fn rest(text: &str) -> Json {
    serde_json::from_str(text.split_once("\n\n").unwrap().1).unwrap()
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

#[test]
fn what_is_saved_is_there_when_the_program_is_started_again() {
    let (folder, registers) = (Folder::new(), registers());
    let store = folder.store();
    // Started on a folder that holds no store, it says what to do and makes nothing.
    let (ok, said) = Program::start(&store, &[]).ended();
    assert!(!ok);
    assert!(
        said.concat()
            .contains("A store that is not there yet is made with `--make-new`."),
        "{said:?}"
    );
    assert!(!store.exists());
    // Told to make one, it does, says that it is ready, and saves a finding.
    let mut first = Program::start(
        &store,
        &[
            "--make-new",
            "--who",
            "c-0001",
            "--registers-at",
            &registers,
        ],
    );
    assert_eq!(first.says(), "ready door=stdio");
    first.hello();
    let (text, refused) = first.call("propose_finding", exercise());
    assert!(!refused && text.contains("was saved, unreviewed"), "{text}");
    let finding = rest(&text)["finding"].as_str().unwrap().to_string();
    // The agent leaves, and the program ends cleanly. Its log has the call, and no word of what was asked.
    let (ok, said) = first.left();
    assert!(ok, "{said:?}");
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(
        said[0].starts_with("call tool=propose_finding who=c-0001 at=20")
            && said[0].ends_with("Z answered")
    );
    assert_eq!(said[1], "stopped");
    assert!(!said.concat().contains("exercise"));
    // A store is made in an empty folder only: not where a store is, and not beside anything else.
    let (ok, said) = Program::start(&store, &["--make-new"]).ended();
    assert!(
        !ok && said.concat().contains("the folder holds something already"),
        "{said:?}"
    );
    let other = folder.0.join("other");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("a-note.txt"), "kept").unwrap();
    let (ok, said) = Program::start(&other, &["--make-new"]).ended();
    assert!(
        !ok && said.concat().contains("the folder holds something already"),
        "{said:?}"
    );
    let held: Vec<_> = std::fs::read_dir(&other)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(held, ["a-note.txt"]);
    // Started again, with nobody to write for: what was saved is found, read and followed, and nothing is written.
    let mut second = Program::start(&store, &["--registers-at", &registers]);
    assert_eq!(second.says(), "ready door=stdio");
    second.hello();
    let (text, refused) = second.call("find", json!({ "name": "exercise" }));
    assert!(
        !refused && text.starts_with("1 thing is held here under a name with `exercise` in it."),
        "{text}"
    );
    assert_eq!(rest(&text)["things"][0]["id"], "fac:exercise");
    let (text, _) = second.call("read_record", json!({ "id": finding }));
    let read = rest(&text);
    assert_eq!(read["properties"]["by"], "c-0001");
    assert_eq!(read["properties"]["through"], "a-test-agent");
    assert_eq!(read["properties"]["effect"], -5.0);
    let (text, refused) = second.call("follow", json!({ "from": "fac:exercise" }));
    assert!(!refused && text.contains(&finding), "{text}");
    let (text, refused) = second.call("propose_finding", exercise());
    assert!(refused && text.contains("Nobody is signed in"), "{text}");
    // While it runs, a second program is refused the same store, and the first goes on.
    let (ok, said) = Program::start(&store, &[]).ended();
    assert!(!ok);
    assert!(
        said.concat().contains("is held by another process"),
        "{said:?}"
    );
    let (text, refused) = second.call("find", json!({ "name": "blood pressure" }));
    assert!(
        !refused && text.starts_with("1 thing is held here"),
        "{text}"
    );
    // Told to stop, it stops cleanly.
    second.told_to_stop();
    let (ok, said) = second.ended();
    assert!(ok, "{said:?}");
    assert_eq!(said.last().map(String::as_str), Some("stopped"));
    assert!(said.contains(&"stopping".to_string()));
}

#[test]
fn what_it_is_told_at_the_start_is_refused_in_words() {
    let run = |words: &[&str]| {
        let out = program(words).output().unwrap();
        (
            out.status.code(),
            String::from_utf8(out.stderr).unwrap(),
            String::from_utf8(out.stdout).unwrap(),
        )
    };
    let (code, _, help) = run(&["--help"]);
    assert_eq!(code, Some(0));
    for word in [
        "--store",
        "--make-new",
        "--who",
        "--http-public-url",
        "--http-oidc-issuer",
        "health:write",
        "/readyz",
    ] {
        assert!(help.contains(word), "{word}");
    }
    let refused = |words: &[&str], why: &str| {
        let (code, said, out) = run(words);
        assert_eq!((code, out.as_str()), (Some(2), ""), "{said}");
        assert!(said.contains(why), "{said}");
    };
    refused(&[], "--store is needed");
    refused(&["--store"], "--store needs a value after it.");
    refused(&["--store", "a", "--store", "b"], "--store is given twice.");
    refused(
        &["--store", "a", "--loud"],
        "`--loud` is no word this program knows.",
    );
    refused(
        &["--store", "a", "--answer-size", "100"],
        "--answer-size is a number of characters, 2000 or more.",
    );
    // A person is a neutral id here, and nothing else is taken for one.
    refused(
        &["--store", "a", "--who", "a.person@example.org"],
        "--who is a neutral id",
    );
    refused(&["--store", "a", "--who", "c-12"], "--who is a neutral id");
    refused(
        &["--store", "a", "--http", "127.0.0.1:0"],
        "--http-public-url is needed with --http",
    );
    let web = [
        "--store",
        "a",
        "--http",
        "127.0.0.1:0",
        "--http-public-url",
        "https://example.org/health/mcp",
    ];
    refused(&web, "--http-oidc-issuer is needed with --http");
    refused(
        &[
            &web[..],
            &[
                "--http-oidc-issuer",
                "https://example.org",
                "--who",
                "c-0001",
            ],
        ]
        .concat(),
        "--who means nothing with --http.",
    );
    refused(
        &["--store", "a", "--http-oidc-issuer", "https://example.org"],
        "--http-oidc-issuer means nothing without --http.",
    );
    // None of that made a store.
    assert!(!Path::new("a").exists());
}

// ---- over the web ---------------------------------------------------------------------------------------------

struct Signer(Ed25519KeyPair);

impl Signer {
    fn new() -> Signer {
        let made = Ed25519KeyPair::generate_pkcs8(&ring::rand::SystemRandom::new()).unwrap();
        Signer(Ed25519KeyPair::from_pkcs8(made.as_ref()).unwrap())
    }
    fn published(&self) -> Json {
        json!({ "kty": "OKP", "crv": "Ed25519", "use": "sig", "alg": "EdDSA", "kid": "k1",
            "x": B64.encode(self.0.public_key().as_ref()) })
    }
    fn token(&self, claims: &Json) -> String {
        let header = json!({ "alg": "EdDSA", "kid": "k1" });
        let said = [header.to_string(), claims.to_string()].map(|part| B64.encode(part));
        let said = said.join(".");
        format!("{said}.{}", B64.encode(self.0.sign(said.as_bytes())))
    }
}

/// One request on a connection of its own: the status, and the body.
fn send(
    at: &str,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<&Json>,
) -> (u16, String) {
    let mut stream = TcpStream::connect(at).unwrap();
    let body = body.map(Json::to_string).unwrap_or_default();
    let sign_in = token
        .map(|t| format!("authorization: Bearer {t}\r\n"))
        .unwrap_or_default();
    let request = format!(
        "{method} {path} HTTP/1.1\r\nhost: {at}\r\nconnection: close\r\naccept: application/json, text/event-stream\r\ncontent-type: application/json\r\n{sign_in}content-length: {}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).unwrap();
    let (head, body) = reply.split_once("\r\n\r\n").unwrap_or((&reply, ""));
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    let body = if head.to_lowercase().contains("transfer-encoding: chunked") {
        body.split("\r\n")
            .skip(1)
            .step_by(2)
            .collect::<Vec<_>>()
            .concat()
    } else {
        body.to_string()
    };
    (status, body)
}

#[test]
fn over_the_web_it_says_when_it_is_ready_checks_each_sign_in_and_stops_cleanly() {
    let (folder, registers, signer) = (Folder::new(), registers(), Signer::new());
    let key = signer.published();
    let issuer = serving(move |asked| {
        let here = asked.split(' ').nth(1).unwrap_or_default();
        if here.starts_with("/keys") {
            json!({ "keys": [key] }).to_string()
        } else {
            "{}".into()
        }
    });
    let free = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let (at, address) = (free.to_string(), format!("http://{free}/health/mcp"));
    let keys = format!("{issuer}/keys");
    let words = [
        "--make-new",
        "--registers-at",
        &registers,
        "--http",
        &at,
        "--http-public-url",
        &address,
        "--http-oidc-issuer",
        &issuer,
        "--http-oidc-jwks-uri",
        &keys,
    ];
    let mut program = Program::start(&folder.store(), &words);
    assert_eq!(program.says(), "sign-in keys=1");
    assert_eq!(program.says(), format!("ready door=web at={at}"));
    assert_eq!(
        send(&at, "GET", "/readyz", None, None),
        (200, "ready\n".into())
    );
    // With no sign-in nothing is answered, at the address of the tools or at any other.
    let list = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
    assert_eq!(send(&at, "POST", "/health/mcp", None, Some(&list)).0, 401);
    assert_eq!(send(&at, "POST", "/mcp", None, Some(&list)).0, 401);
    // With one that may write, a finding is saved for a neutral id, on disk.
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let claims = |scope: &str| json!({ "iss": issuer, "aud": address, "sub": "user_2abcDEF", "exp": now + 600, "scope": scope });
    let (read, write) = (
        signer.token(&claims("health:read")),
        signer.token(&claims("health:read health:write")),
    );
    let call = |token: &str, tool: &str, arguments: Json| {
        let message = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": tool, "arguments": arguments } });
        let (status, body) = send(&at, "POST", "/health/mcp", Some(token), Some(&message));
        assert_eq!(status, 200, "{body}");
        let said = body
            .lines()
            .rev()
            .find_map(|l| l.strip_prefix("data: "))
            .unwrap_or(&body);
        answered(&serde_json::from_str(said).unwrap())
    };
    let (status, _) = send(&at, "POST", "/mcp", Some(&read), Some(&list));
    assert_eq!(status, 404);
    // A sign-in without the scope every call needs is refused, whatever else it holds.
    let only_write = signer.token(&claims("health:write"));
    let (status, _) = send(&at, "POST", "/health/mcp", Some(&only_write), Some(&list));
    assert_eq!(status, 403);
    let (text, refused) = call(&read, "propose_finding", exercise());
    assert!(
        refused && text.contains("this sign-in may read and not write"),
        "{text}"
    );
    let (text, refused) = call(&write, "propose_finding", exercise());
    assert!(!refused, "{text}");
    let (text, _) = call(
        &read,
        "read_record",
        json!({ "id": rest(&text)["finding"] }),
    );
    assert_eq!(rest(&text)["properties"]["by"], "c-866983626583577777");
    // Told to stop, it stops cleanly, and its log never held the sign-in or what was asked.
    program.told_to_stop();
    let (ok, said) = program.ended();
    assert!(ok, "{said:?}");
    assert_eq!(said.last().map(String::as_str), Some("stopped"));
    let calls: Vec<&String> = said.iter().filter(|l| l.starts_with("call ")).collect();
    assert_eq!(calls.len(), 3, "{said:?}");
    assert!(
        calls
            .iter()
            .all(|l| l.contains(" who=c-866983626583577777 at=20"))
    );
    assert!(!said.concat().contains("user_2abcDEF") && !said.concat().contains("exercise"));
    // Started again on its own machine, what was saved over the web is there.
    let mut again = Program::start(&folder.store(), &[]);
    assert_eq!(again.says(), "ready door=stdio");
    again.hello();
    let (text, _) = again.call("find", json!({ "name": "exercise" }));
    assert_eq!(rest(&text)["things"][0]["id"], "fac:exercise");
    assert!(again.left().0);
}
