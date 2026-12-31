//! Against a small server made here. The real registers are never asked.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use fetch::{Service, Web};
use lookup::{Gets, NoticeKind, Number, Register, Said, look_up};

const CROSSREF: &str = "https://api.crossref.org/works/10.1000%2Fx";
const PUBMED: &str = "https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esummary.fcgi?db=pubmed&id=7";
/// Made up, both.
const CONTACT: &str = "service@example.org";
const KEY: &str = "not-a-real-key";
const PATIENCE: Duration = Duration::from_secs(10);

/// Stands in for both registers, and keeps the head of each request.
struct Server {
    at: String,
    heads: Arc<Mutex<Vec<String>>>,
    /// The most requests that were there at one time.
    most: Arc<AtomicUsize>,
}
fn server(answer: impl Fn(&str, &mut TcpStream) + Send + Sync + 'static) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    let server = Server {
        at,
        heads: Arc::default(),
        most: Arc::default(),
    };
    let (heads, most, now) = (
        server.heads.clone(),
        server.most.clone(),
        Arc::new(AtomicUsize::new(0)),
    );
    let answer = Arc::new(answer);
    thread::spawn(move || {
        for stream in listener.incoming() {
            let (mut stream, heads, most, now, answer) = (
                stream.unwrap(),
                heads.clone(),
                most.clone(),
                now.clone(),
                answer.clone(),
            );
            thread::spawn(move || {
                let (mut head, mut byte) = (vec![], [0]);
                while !head.ends_with(b"\r\n\r\n") {
                    if stream.read(&mut byte).unwrap_or(0) == 0 {
                        return;
                    }
                    head.push(byte[0]);
                }
                let head = String::from_utf8(head).unwrap();
                heads.lock().unwrap().push(head.clone());
                most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                answer(head.split(' ').nth(1).unwrap(), &mut stream);
                now.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
    server
}
/// The whole answer, and the end of the connection.
fn write(stream: &mut TcpStream, status: &str, more: &str, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n{more}\r\n",
        body.len()
    );
    // Whoever has read enough hangs up, and that is no fault of the server's.
    let _ = stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(body));
}
fn says(status: &'static str, more: &'static str, body: &'static [u8]) -> Server {
    server(move |_, stream| write(stream, status, more, body))
}
impl Server {
    fn web(&self, service: Service) -> Web {
        self.patient(service, PATIENCE)
    }
    fn patient(&self, service: Service, patience: Duration) -> Web {
        Web::at(
            service,
            &format!("{}/works/", self.at),
            &format!("{}/entrez/eutils/", self.at),
            patience,
        )
        .unwrap()
    }
    fn heads(&self) -> Vec<String> {
        self.heads.lock().unwrap().clone()
    }
    /// The first line of each request, less its verb and version.
    fn asked(&self) -> Vec<String> {
        self.heads()
            .iter()
            .map(|h| h.split(' ').nth(1).unwrap().to_string())
            .collect()
    }
}
fn known() -> Service {
    Service {
        contact: Some(CONTACT.into()),
        pubmed_key: Some(KEY.into()),
    }
}

/// The two modules together, on answers the registers really gave.
#[test]
fn a_paper_is_looked_up_over_the_web() {
    let server = server(|path, stream| {
        let body = if path.starts_with("/works/") {
            include_str!("../../lookup/answers/crossref-retracted-2.json")
        } else if path.contains("esearch") {
            include_str!("../../lookup/answers/pubmed-search-retracted-2.json")
        } else {
            include_str!("../../lookup/answers/pubmed-retracted-2.json")
        };
        write(stream, "200 OK", "", body.as_bytes());
    });
    let reading = look_up(
        &Number::doi("10.1021/am300292v").unwrap(),
        "2026-12-31",
        &server.web(known()),
    );
    assert_eq!(reading.registers.len(), 2);
    for (register, said) in reading.registers {
        let Said::Found(paper) = said else {
            panic!("{register}: {said:?}")
        };
        assert_eq!(paper.notices[0].kind, NoticeKind::Retraction);
    }
}

#[test]
fn an_answer_is_given_back_as_it_came() {
    let server = says("404 Not Found", "", "Resource not found. é".as_bytes());
    let answer = server.web(Service::default()).get(CROSSREF).unwrap();
    assert_eq!(
        (answer.status, answer.body.as_str()),
        (404, "Resource not found. é")
    );
}

/// Everything that leaves, to the last header.
#[test]
fn nothing_leaves_but_the_number_and_what_the_service_says_of_itself() {
    let server = says("200 OK", "", b"{}");
    let sent = |web: &Web| {
        web.get(CROSSREF).unwrap();
        web.get(PUBMED).unwrap();
    };
    sent(&server.web(Service::default()));
    // A setting left empty is not set.
    sent(&server.web(Service {
        contact: Some(" ".into()),
        pubmed_key: Some(String::new()),
    }));
    sent(&server.web(known()));
    let (crossref, pubmed) = (
        "/works/10.1000%2Fx",
        "/entrez/eutils/esummary.fcgi?db=pubmed&id=7",
    );
    let expected = [
        crossref.to_string(),
        pubmed.to_string(),
        crossref.to_string(),
        pubmed.to_string(),
        // The key goes to PubMed only.
        format!("{crossref}?mailto=service%40example.org"),
        format!("{pubmed}&tool=health-graph&email=service%40example.org&api_key={KEY}"),
    ];
    assert_eq!(server.asked(), expected);
    let host = server.at.strip_prefix("http://").unwrap();
    for head in server.heads() {
        let mut lines: Vec<String> = head
            .trim_end()
            .lines()
            .skip(1)
            .map(str::to_lowercase)
            .collect();
        lines.sort();
        let agent = format!("user-agent: health-graph/{}", env!("CARGO_PKG_VERSION"));
        assert_eq!(
            lines,
            ["accept: */*".to_string(), format!("host: {host}"), agent]
        );
    }
}

#[test]
fn nobody_else_is_asked() {
    let server = says("200 OK", "", b"{}");
    let web = server.web(known());
    for address in [
        "https://example.com/",
        "http://api.crossref.org/works/10.1000%2Fx",
        "https://api.crossref.org/members/1",
        "https://api.crossref.org.example.com/works/x",
        "https://api.crossref.org/works/../members/1",
        "https://api.crossref.org/works/%2e%2e/members/1",
        "https://api.crossref.org/works/x#y",
        "https://eutils.ncbi.nlm.nih.gov/entrez/other",
        "",
    ] {
        assert_eq!(
            web.get(address).unwrap_err(),
            "only Crossref and PubMed are asked",
            "{address}"
        );
    }
    assert_eq!(server.asked(), [""; 0]);
    // An answer that points elsewhere is not followed.
    let elsewhere = says("200 OK", "", b"{}");
    let to = format!("location: {}/works/y\r\n", elsewhere.at);
    let server = self::server(move |_, stream| write(stream, "302 Found", &to, b""));
    assert_eq!(server.web(known()).get(CROSSREF).unwrap().status, 302);
    assert_eq!((server.asked().len(), elsewhere.asked().len()), (1, 0));
}

/// Each of these is `could not ask`, says so within the time set, and does not tell the key.
#[test]
fn a_register_that_fails_is_told_as_that() {
    let short = Duration::from_millis(600);
    let silent = server(|_, _| thread::sleep(Duration::from_secs(5)));
    let slow = server(|_, stream| {
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 1000\r\n\r\n");
        // Each wait is short, and the whole is not.
        while stream.write_all(b" ").is_ok() {
            thread::sleep(Duration::from_millis(100));
        }
    });
    let broken = server(|_, stream| {
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 1000\r\n\r\n{");
    });
    let no_web = server(|_, stream| {
        let _ = stream.write_all(b"hello\r\n\r\n");
    });
    let nobody = {
        let free = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        Server {
            at: format!("http://{free}"),
            heads: Arc::default(),
            most: Arc::default(),
        }
    };
    let endless = says("200 OK", "", vec![b' '; (16 << 20) + 1].leak());
    let no_text = says("200 OK", "", &[0xff, 0xfe]);
    for (server, patience, expected) in [
        (silent, short, "it did not answer in time"),
        (slow, short, "it did not answer in time"),
        (broken, PATIENCE, "its answer broke off"),
        (no_web, PATIENCE, "the request to it failed"),
        (nobody, PATIENCE, "it could not be reached"),
        (endless, PATIENCE, "its answer is too long"),
        (no_text, PATIENCE, "its answer is not text"),
    ] {
        let web = server.patient(known(), patience);
        let start = Instant::now();
        assert_eq!(web.get(PUBMED).unwrap_err(), expected);
        assert!(
            start.elapsed() < Duration::from_secs(4),
            "{expected}: {:?}",
            start.elapsed()
        );
        let reading = look_up(&Number::pubmed("7").unwrap(), "2026-12-31", &web);
        assert_eq!(
            reading.registers,
            [(Register::PubMed, Said::CouldNotAsk(expected.into()))]
        );
    }
}

/// The registers' own limits: so many a second, and one at a time.
#[test]
fn a_register_is_not_asked_too_often() {
    let took = |service: Service, address: &str| {
        let server = says("200 OK", "", b"{}");
        let (web, start) = (server.web(service), Instant::now());
        (0..4).for_each(|_| drop(web.get(address).unwrap()));
        start.elapsed()
    };
    // Four askings have three waits between them.
    assert!(took(Service::default(), PUBMED) >= Duration::from_millis(1500));
    assert!(took(known(), PUBMED) >= Duration::from_millis(450));
    assert!(took(known(), CROSSREF) >= Duration::from_millis(750));

    let server = server(|_, stream| {
        thread::sleep(Duration::from_millis(400));
        write(stream, "200 OK", "", b"{}");
    });
    let web = server.web(known());
    thread::scope(|s| (0..3).for_each(|_| drop(s.spawn(|| web.get(PUBMED).unwrap()))));
    assert_eq!(
        (server.asked().len(), server.most.load(Ordering::SeqCst)),
        (3, 1)
    );
}

/// PubMed does refuse now and then, also a caller who keeps to its limit.
#[test]
fn a_register_that_says_to_wait_is_asked_once_more() {
    let refuses = |times: usize, more: &'static str| {
        let count = AtomicUsize::new(0);
        let server = server(move |_, stream| {
            let refused = count.fetch_add(1, Ordering::SeqCst) < times;
            let (status, more) = if refused {
                ("429 Too Many Requests", more)
            } else {
                ("200 OK", "")
            };
            write(stream, status, more, b"{}");
        });
        let (web, start) = (server.web(Service::default()), Instant::now());
        let status = web.get(PUBMED).unwrap().status;
        (status, server.asked().len(), start.elapsed().as_secs())
    };
    assert_eq!(refuses(1, "retry-after: 1\r\n"), (200, 2, 1));
    // Not told how long.
    assert_eq!(refuses(1, ""), (200, 2, 2));
    // Refused again, it is left at that; and nobody waits a minute.
    assert_eq!(refuses(9, "retry-after: 1\r\n"), (429, 2, 1));
    assert_eq!(refuses(9, "retry-after: 60\r\n"), (429, 1, 0));
}

/// The way to the real registers can be made, encryption and all. Nothing is asked.
#[test]
fn the_real_one_is_made_and_does_not_tell_its_key() {
    let web = Web::new(known()).unwrap();
    let shown = format!("{web:?}");
    assert!(
        shown.contains("pubmed_key: set") && !shown.contains(KEY) && !shown.contains(CONTACT),
        "{shown}"
    );
    assert!(web.get("https://example.com/").is_err());
}
