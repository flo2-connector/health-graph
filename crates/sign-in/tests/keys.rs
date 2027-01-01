//! Where the keys come from, asked of an issuer that answers over the network: found by discovery, asked again when a
//! token names a new one, and an issuer that is down is the issuer's fault and not the token's. The old server had no
//! check of this; reflow2 has its own. No provider is asked: the issuer is this test, on this machine.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{Value, json};
use sign_in::{BearerConfig, ContributorMapping, Refusal, Verifier};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const HERE: &str = "https://graph.test/mcp";

struct Signer(&'static str, Ed25519KeyPair);

impl Signer {
    fn new(kid: &'static str) -> Signer {
        let made = Ed25519KeyPair::generate_pkcs8(&ring::rand::SystemRandom::new()).unwrap();
        Signer(kid, Ed25519KeyPair::from_pkcs8(made.as_ref()).unwrap())
    }

    fn published(&self) -> Value {
        json!({ "kty": "OKP", "crv": "Ed25519", "use": "sig", "alg": "EdDSA", "kid": self.0,
            "x": B64.encode(self.1.public_key().as_ref()) })
    }

    fn token(&self, issuer: &str) -> String {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let claims =
            json!({ "iss": issuer, "aud": HERE, "sub": "user_pat", "exp": now.as_secs() + 600 });
        let header = json!({ "alg": "EdDSA", "kid": self.0 });
        let said = [header, claims].map(|part| B64.encode(part.to_string()));
        let said = said.join(".");
        format!("{said}.{}", B64.encode(self.1.sign(said.as_bytes())))
    }
}

/// An issuer on this machine: its keys, and how often they were asked for.
struct Issuer {
    at: String,
    keys: Arc<Mutex<Vec<Value>>>,
    asked: Arc<AtomicUsize>,
}

impl Issuer {
    /// One that says it is `calls_itself`, or what it is.
    async fn start(calls_itself: Option<&str>) -> Issuer {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = format!("http://{}", listener.local_addr().unwrap());
        let (keys, asked) = (Arc::default(), Arc::default());
        let here = Issuer { at, keys, asked };
        let (at, keys, asked) = (here.at.clone(), here.keys.clone(), here.asked.clone());
        let name = calls_itself.unwrap_or(&here.at).to_string();
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = vec![0; 4096];
                let read = stream.read(&mut request).await.unwrap();
                let request = String::from_utf8_lossy(&request[..read]).to_string();
                let body = if request.starts_with("GET /.well-known/openid-configuration") {
                    json!({ "issuer": name, "jwks_uri": format!("{at}/keys") })
                } else if request.starts_with("GET /keys") {
                    asked.fetch_add(1, Ordering::SeqCst);
                    json!({ "keys": *keys.lock().unwrap() })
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
        here
    }

    fn publish(&self, signer: &Signer) {
        self.keys.lock().unwrap().push(signer.published());
    }
}

fn trusting(issuer: &str) -> Arc<Verifier> {
    let mapping = ContributorMapping::new("{sub}", None).unwrap();
    let config = BearerConfig::new(issuer, None, HERE, None, None, &[], &[], mapping).unwrap();
    assert_eq!(config.name, "graph.test", "called by its host's name");
    Verifier::new(config)
}

#[tokio::test]
async fn the_keys_are_found_at_the_issuer_and_a_new_one_is_asked_for_once() {
    let issuer = Issuer::start(None).await;
    let (first, second, never) = (Signer::new("k1"), Signer::new("k2"), Signer::new("k3"));
    issuer.publish(&first);
    let gate = trusting(&issuer.at);
    assert_eq!(gate.warm().await, Ok(1));
    let caller = gate.verify(&first.token(&issuer.at)).await.unwrap();
    assert_eq!(caller.subject.as_deref(), Some("user_pat"));
    assert_eq!(issuer.asked.load(Ordering::SeqCst), 1, "the keys are kept");

    // The issuer changes its key: a token that names the new one is let in at once.
    issuer.publish(&second);
    assert!(gate.verify(&second.token(&issuer.at)).await.is_ok());
    assert_eq!(issuer.asked.load(Ordering::SeqCst), 2);
    // A stream of made-up keys does not make the server ask the issuer each time.
    for _ in 0..5 {
        let refused = gate.verify(&never.token(&issuer.at)).await.unwrap_err();
        assert!(matches!(refused, Refusal::InvalidToken(_)), "{refused:?}");
    }
    assert_eq!(issuer.asked.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn an_issuer_that_does_not_answer_is_not_the_tokens_fault() {
    // An address nothing listens at: bound and let go.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let gone = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let gate = trusting(&gone);
    assert!(gate.warm().await.is_err());
    let refused = gate.verify(&Signer::new("k1").token(&gone)).await;
    let refused = refused.unwrap_err();
    assert!(
        matches!(refused, Refusal::KeysUnavailable(_)),
        "{refused:?}"
    );
    let reply = gate.refusal_response(&refused);
    assert_eq!(reply.status(), 503);
    assert!(reply.headers().contains_key("retry-after"));
    assert!(!reply.headers().contains_key("www-authenticate"));
}

#[tokio::test]
async fn an_issuer_that_calls_itself_something_else_gives_no_keys() {
    let issuer = Issuer::start(Some("https://elsewhere.test")).await;
    issuer.publish(&Signer::new("k1"));
    let why = trusting(&issuer.at).warm().await.unwrap_err();
    assert!(why.contains("elsewhere.test"), "{why}");
    assert_eq!(issuer.asked.load(Ordering::SeqCst), 0);
}
