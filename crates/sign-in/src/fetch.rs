//! Fetching a small JSON document over the network: an issuer's discovery document and its published keys.
//!
//! `is_loopback_host` is reflow2's; the rest is a sister program's, on the same HTTP client.

use std::time::Duration;

/// How long an issuer has to answer.
const FETCH_TIMEOUT: Duration = Duration::from_secs(10);

/// EVERY WEB CLIENT A HOST BUILDS STARTS HERE. reqwest is built with no crypto of its own (`rustls-no-provider`): its
/// default would be aws-lc, a second C crypto build beside `ring`, which the gate already uses. So `ring` is installed
/// as rustls's provider first; a client built anywhere else panics. Installing it again does nothing.
pub fn web_client() -> reqwest::ClientBuilder {
    #[expect(
        deprecated,
        reason = "rustls would have aws-lc for its post-quantum keys: the second C build again"
    )]
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
}

pub(crate) fn is_loopback_host(host: &str) -> bool {
    host == "localhost"
        || host.ends_with(".localhost")
        || host == "::1"
        || host
            .parse::<std::net::Ipv4Addr>()
            .is_ok_and(|a| a.is_loopback())
}

/// GET `url` and parse the body as JSON.
pub(crate) async fn get_json(url: &str) -> Result<serde_json::Value, String> {
    let parsed: http::Uri = url.parse().map_err(|_| format!("{url} is not a URL"))?;
    let host = parsed.host().unwrap_or("");
    let host = host.trim_start_matches('[').trim_end_matches(']');
    match parsed.scheme_str() {
        Some("https") => {}
        Some("http") if is_loopback_host(host) => {}
        _ => {
            return Err(format!(
                "{url} is plain http:// on a host that is not this machine; a key set or discovery \
                 document is fetched only over https:// (or from loopback)"
            ));
        }
    }
    let client = web_client()
        .timeout(FETCH_TIMEOUT)
        .build()
        .map_err(|e| format!("building the HTTP client: {e}"))?;
    let reply = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("{url} did not answer: {e}"))?;
    if !reply.status().is_success() {
        return Err(format!("{url} answered {}", reply.status()));
    }
    reply
        .json()
        .await
        .map_err(|e| format!("{url} did not answer with JSON: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_machine_is_loopback() {
        for host in [
            "localhost",
            "app.localhost",
            "127.0.0.1",
            "127.8.9.1",
            "::1",
        ] {
            assert!(is_loopback_host(host), "{host}");
        }
        for host in ["example.org", "10.0.0.5", "localhost.evil.example"] {
            assert!(!is_loopback_host(host), "{host}");
        }
    }

    /// reqwest 0.13 with `rustls-no-provider` builds no TLS client until a crypto provider is
    /// installed; the one builder installs `ring` first, so a client with TLS always builds.
    #[test]
    fn a_web_client_builds_with_ring_as_its_tls_provider() {
        web_client()
            .https_only(true)
            .build()
            .expect("a TLS client builds with ring installed");
        assert!(
            rustls::crypto::CryptoProvider::get_default().is_some(),
            "ring is the installed provider"
        );
    }

    #[tokio::test]
    async fn keys_are_never_fetched_in_the_clear_from_another_machine() {
        let refused = get_json("http://issuer.example/.well-known/jwks.json")
            .await
            .unwrap_err();
        assert!(refused.contains("plain http://"), "{refused}");
    }
}
